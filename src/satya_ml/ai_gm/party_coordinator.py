"""Multi-player turn readiness barrier (`party_turn_gate_node`) and autonomous NPC action/tick
resolution (`npc_action_resolution_node`) for the Satya LangGraph AI Game Master.

Ensures that:
1. In multi-player sessions (`>= 2` human `PLAYER`s), all active players in a Narrative round
   (or all players tied at the lowest `next_action_tick` in Combat Action Mode) declare their
   actions or rolls before the AI GM invokes the LLM or advances the Scenario Director.
2. Single-player sessions, `OUT_OF_CHARACTER` rules questions, `CO_PILOT` whispers, and
   proactive `SCENARIO_BEAT` triggers bypass the barrier with zero added latency.
3. In Combat Action Mode (`combat_active = true`), NPC combatants whose `next_action_tick` is
   due on the Count-Up Tick Clock automatically execute authoritative Satya `2d20` technique +
   `Tempo / Control / Force` (`T/C/F`) rolls and advance their `next_action_tick`.
"""

from __future__ import annotations

import math
import time
from typing import Any, Final, Literal, TypedDict

from satya_py import awakened as _awakened, maps as _maps
from satya_py.enums import CombatStance, McpServerTier, normalize_combat_stance

from satya_ml.ai_gm.telemetry import build_tool_invocation_record
from satya_ml.ai_gm.tools import (
    advance_combat_tracker,
    get_session_combat_tracker,
    roll_satya_d20_check,
)

_PASS_HOLD_PHRASES: frozenset[str] = frozenset(
    {
        "pass",
        "wait",
        "hold",
        "skip",
        "ready",
        "[pass]",
        "[wait]",
        "[hold]",
        "[ready]",
        "i pass",
        "i wait",
        "i hold",
        "hold action",
        "pass turn",
    }
)

_FORCE_RESOLVE_PHRASES: frozenset[str] = frozenset(
    {
        "!resolve",
        "/resolve",
        "!go",
        "[resolve]",
        "force resolve",
        "!proceed",
    }
)


class QueuedPlayerAction(TypedDict, total=False):
    """Single player's buffered action/roll declaration within an open party turn window."""

    user_id: str
    display_name: str
    action_text: str
    roll_summary: str | None
    is_pass: bool
    target_tick: int | None
    submitted_at_ms: float


class PartyGateDecision(TypedDict):
    """Decision returned by `evaluate_party_turn_gate`."""

    status: Literal["bypass", "waiting", "ready"]
    pending_round_actions: dict[str, dict[str, Any]]
    awaiting_user_ids: list[str]
    awaiting_display_names: list[str]
    waiting_notice_markdown: str
    combined_party_prompt_block: str


def extract_active_human_players(roster: list[dict[str, Any]] | None) -> list[dict[str, Any]]:
    """Return all active player participants (`PLAYER` and `SOLO_GM` with `HUMAN` or `AI_AGENT` kind) from `roster`."""
    if not roster:
        return []
    players: list[dict[str, Any]] = []
    seen_uids: set[str] = set()
    for p in roster:
        if not isinstance(p, dict):
            continue
        uid = str(p.get("user_id") or "").strip()
        if not uid or uid in seen_uids:
            continue
        kind = str(p.get("participant_kind") or "HUMAN").strip().upper()
        role = str(p.get("role") or "PLAYER").strip().upper()
        if role not in {"PLAYER", "SOLO_GM"} or kind not in {"HUMAN", "AI_AGENT"}:
            continue
        seen_uids.add(uid)
        players.append(p)
    return players


extract_active_party_players = extract_active_human_players


def _is_pass_or_hold_text(content: str) -> bool:
    cleaned = content.strip().lower().rstrip(".!")
    return cleaned in _PASS_HOLD_PHRASES


def _is_force_resolve_text(content: str) -> tuple[bool, str]:
    raw = content.strip()
    lower = raw.lower()
    if lower in _FORCE_RESOLVE_PHRASES:
        return True, ""
    for prefix in ("!resolve ", "/resolve ", "!go ", "[resolve] "):
        if lower.startswith(prefix):
            return True, raw[len(prefix) :].strip()
    return False, raw


def _match_player_combatant(
    player: dict[str, Any],
    combatants: list[dict[str, Any]],
) -> dict[str, Any] | None:
    uid = str(player.get("user_id") or "").strip().lower()
    cid = str(player.get("character_id") or "").strip().lower()
    dname = str(player.get("display_name") or player.get("username") or "").strip().lower()
    for c in combatants:
        if not isinstance(c, dict):
            continue
        c_eid = str(c.get("entity_id") or "").strip().lower()
        c_name = str(c.get("display_name") or "").strip().lower()
        if (uid and c_eid == uid) or (cid and c_eid == cid) or (dname and c_name == dname):
            return c
    return None


def _is_npc_combatant(
    combatant: dict[str, Any],
    active_npcs: dict[str, dict[str, Any]],
    active_players: list[dict[str, Any]],
) -> bool:
    if bool(combatant.get("is_npc")):
        return True
    role_fac = str(combatant.get("role_or_faction") or "").strip().upper()
    if role_fac == "NPC":
        return True
    eid = str(combatant.get("entity_id") or "").strip().lower()
    dname = str(combatant.get("display_name") or "").strip().lower()
    for p in active_players:
        p_uid = str(p.get("user_id") or "").strip().lower()
        p_cid = str(p.get("character_id") or "").strip().lower()
        p_name = str(p.get("display_name") or "").strip().lower()
        if eid in {p_uid, p_cid} or (dname and dname == p_name):
            return False
    if eid.startswith(("npc_", "secops_", "hostile_", "enemy_")):
        return True
    if eid in active_npcs:
        return True
    for npc_id, prof in active_npcs.items():
        if eid == npc_id.lower() or (dname and dname == str(prof.get("name") or "").strip().lower()):
            return True
    return False


def evaluate_party_turn_gate(
    *,
    session_id: str,
    operating_mode: str,
    roster: list[dict[str, Any]] | None,
    trigger: dict[str, Any] | None,
    pending_round_actions: dict[str, dict[str, Any]] | None,
    combat_tracker: dict[str, Any] | None,
    is_ooc: bool,
    turn_barrier_timeout_sec: float = 120.0,
    now_ms: float | None = None,
) -> PartyGateDecision:
    """Evaluate whether all required players have declared their actions for the current round/tick.

    Returns a `PartyGateDecision` with `status` in `{"bypass", "waiting", "ready"}`.
    """
    current_ms = now_ms if now_ms is not None else (time.time() * 1000.0)
    pending: dict[str, dict[str, Any]] = {
        k: dict(v) for k, v in (pending_round_actions or {}).items() if isinstance(v, dict)
    }
    active_players = extract_active_human_players(roster)

    if not trigger:
        return {
            "status": "bypass",
            "pending_round_actions": pending,
            "awaiting_user_ids": [],
            "awaiting_display_names": [],
            "waiting_notice_markdown": "",
            "combined_party_prompt_block": "",
        }

    trigger_kind = str(trigger.get("trigger_kind") or trigger.get("kind") or "CHAT").strip().upper()
    vis = str(trigger.get("channel") or trigger.get("visibility") or "PUBLIC").strip().upper()
    force_beat = bool(trigger.get("force_scenario_beat")) or trigger_kind == "SCENARIO_BEAT"

    # Immediate bypasses: Co-Pilot mode, OOC/rules queries, proactive Scenario Beats, private whispers,
    # or single-player / zero-player sessions
    if (
        operating_mode == "co_pilot"
        or is_ooc
        or force_beat
        or (vis in {"PRIVATE", "GM_ONLY"} and not bool(trigger.get("queue_in_party_turn")))
        or len(active_players) <= 1
    ):
        awaiting_ids = [
            str(p.get("user_id"))
            for p in active_players
            if str(p.get("user_id")) not in pending
        ]
        awaiting_names = [
            str(p.get("display_name") or p.get("username") or p.get("user_id"))
            for p in active_players
            if str(p.get("user_id")) not in pending
        ]
        return {
            "status": "bypass",
            "pending_round_actions": pending,
            "awaiting_user_ids": awaiting_ids if len(active_players) > 1 else [],
            "awaiting_display_names": awaiting_names if len(active_players) > 1 else [],
            "waiting_notice_markdown": "",
            "combined_party_prompt_block": "",
        }

    actor = trigger.get("actor") or {}
    actor_uid = str(actor.get("user_id") or "").strip()
    actor_name = str(
        actor.get("display_name") or actor.get("username") or actor_uid or "Player"
    ).strip()
    raw_content = str(trigger.get("content") or "").strip()
    roll_summary = str(trigger.get("roll_summary") or "").strip() or None

    is_force_cmd, stripped_content = _is_force_resolve_text(raw_content)
    force_resolve = bool(trigger.get("force_resolve_turn")) or is_force_cmd
    effective_content = stripped_content if is_force_cmd else raw_content
    is_pass = _is_pass_or_hold_text(effective_content) and not roll_summary

    combat_is_active = bool(
        combat_tracker
        and (combat_tracker.get("combat_active") or combat_tracker.get("is_active"))
    )
    combatants = list((combat_tracker or {}).get("combatants") or [])

    # Map each active player to their combatant tick if Combat Action Mode is active
    player_ticks: dict[str, int] = {}
    if combat_is_active and combatants:
        for p in active_players:
            p_uid = str(p.get("user_id") or "")
            matched_c = _match_player_combatant(p, combatants)
            if matched_c is not None:
                player_ticks[p_uid] = int(matched_c.get("next_action_tick", 1))

    # Record or merge the triggering player's declaration if they provided content, a roll, or a pass
    if actor_uid and (effective_content or roll_summary or is_pass or not force_resolve):
        existing = pending.get(actor_uid)
        target_tick = player_ticks.get(actor_uid)
        if existing is not None:
            prev_text = str(existing.get("action_text") or "").strip()
            if effective_content and not is_pass and effective_content not in prev_text:
                merged_text = (
                    f"{prev_text}; {effective_content}" if prev_text else effective_content
                )
            else:
                merged_text = prev_text or effective_content
            merged_roll = roll_summary or existing.get("roll_summary")
            pending[actor_uid] = {
                "user_id": actor_uid,
                "display_name": actor_name,
                "action_text": merged_text,
                "roll_summary": merged_roll,
                "is_pass": bool(existing.get("is_pass") and is_pass and not merged_roll),
                "target_tick": target_tick,
                "submitted_at_ms": float(existing.get("submitted_at_ms") or current_ms),
            }
        elif effective_content or roll_summary or is_pass:
            pending[actor_uid] = {
                "user_id": actor_uid,
                "display_name": actor_name,
                "action_text": "*(holds / passes action)*" if is_pass else effective_content,
                "roll_summary": roll_summary,
                "is_pass": is_pass,
                "target_tick": target_tick,
                "submitted_at_ms": current_ms,
            }

    # Determine which players are required before resolving this beat/tick
    if combat_is_active and player_ticks:
        min_player_tick = min(player_ticks.values())
        required_players = [
            p
            for p in active_players
            if player_ticks.get(str(p.get("user_id") or ""), min_player_tick) <= min_player_tick
        ]
    else:
        min_player_tick = None
        required_players = list(active_players)

    awaiting_players = [
        p for p in required_players if str(p.get("user_id") or "") not in pending
    ]
    awaiting_ids = [str(p.get("user_id") or "") for p in awaiting_players]
    awaiting_names = [
        str(p.get("display_name") or p.get("username") or p.get("user_id"))
        for p in awaiting_players
    ]

    # Check if the round barrier timeout has elapsed
    oldest_ms = min(
        (float(entry.get("submitted_at_ms") or current_ms) for entry in pending.values()),
        default=current_ms,
    )
    timed_out = (
        bool(pending)
        and turn_barrier_timeout_sec > 0
        and (current_ms - oldest_ms) >= (turn_barrier_timeout_sec * 1000.0)
    )

    if awaiting_ids and not force_resolve and not timed_out:
        total_req = len(required_players)
        ready_req = total_req - len(awaiting_ids)
        actor_entry = pending.get(actor_uid) or {}
        action_preview = str(
            actor_entry.get("roll_summary") or actor_entry.get("action_text") or raw_content
        ).strip()
        if len(action_preview) > 140:
            action_preview = action_preview[:137] + "..."
        ready_names = [
            str(pending[ str(p.get("user_id")) ].get("display_name") or p.get("display_name"))
            for p in required_players
            if str(p.get("user_id")) in pending
        ]
        if combat_is_active and min_player_tick is not None:
            actor_tick = player_ticks.get(actor_uid, min_player_tick)
            tick_note = (
                f" *(queued for Tick {actor_tick})*"
                if actor_tick > min_player_tick
                else f" *(Tick {min_player_tick})*"
            )
            notice = (
                f"> **[Action Mode Tick Queue · Tick {min_player_tick} — {ready_req}/{total_req} Ready]**\n"
                f"> Recorded declaration for **{actor_name}**{tick_note}: `{action_preview}`\n"
                f"> - **Ready on Tick {min_player_tick}**: {', '.join(f'**{n}**' for n in ready_names) if ready_names else '*(none yet)*'}\n"
                f"> - **Waiting on**: {', '.join(f'**{n}**' for n in awaiting_names)} "
                f"*(declare your technique/action, roll in the Task Resolution drawer, or type `pass` / `hold`)*"
            )
        else:
            notice = (
                f"> **[Party Turn Queue — {ready_req}/{total_req} Players Ready]**\n"
                f"> Recorded declaration for **{actor_name}**: *{action_preview}*\n"
                f"> - **Ready**: {', '.join(f'**{n}**' for n in ready_names)}\n"
                f"> - **Waiting on**: {', '.join(f'**{n}**' for n in awaiting_names)} "
                f"*(describe what your character does, roll a `2d20` check, or send `pass` / `hold` to proceed)*"
            )
        return {
            "status": "waiting",
            "pending_round_actions": pending,
            "awaiting_user_ids": awaiting_ids,
            "awaiting_display_names": awaiting_names,
            "waiting_notice_markdown": notice,
            "combined_party_prompt_block": "",
        }

    # Barrier is satisfied (all required players declared, or force_resolve / timed_out)!
    # Synthesize the combined party turn block in roster / tick order.
    resolved_uids: set[str] = set()
    declaration_lines: list[str] = []

    ordered_players = list(required_players)
    for p in active_players:
        if p not in ordered_players and str(p.get("user_id") or "") in pending:
            # In Combat Action Mode, only consume higher-tick players if force_resolve is set
            # or if we are in Narrative Mode.
            if not combat_is_active or force_resolve:
                ordered_players.append(p)

    for idx, p in enumerate(ordered_players, start=1):
        p_uid = str(p.get("user_id") or "")
        p_name = str(p.get("display_name") or p.get("username") or p_uid)
        entry = pending.get(p_uid)
        tick_prefix = (
            f" [Tick {player_ticks[p_uid]}]"
            if (combat_is_active and p_uid in player_ticks)
            else ""
        )
        if entry is not None:
            resolved_uids.add(p_uid)
            act_txt = str(entry.get("action_text") or "").strip()
            r_sum = str(entry.get("roll_summary") or "").strip()
            if r_sum and act_txt and r_sum not in act_txt:
                declaration_lines.append(
                    f"{idx}. **{p_name}**{tick_prefix}: {act_txt} | **Roll**: {r_sum}"
                )
            elif r_sum:
                declaration_lines.append(f"{idx}. **{p_name}**{tick_prefix} rolled: {r_sum}")
            else:
                declaration_lines.append(f"{idx}. **{p_name}**{tick_prefix}: {act_txt}")
        else:
            declaration_lines.append(
                f"{idx}. **{p_name}**{tick_prefix}: *(no action declared before turn resolution — holds position)*"
            )

    remaining_pending = {
        uid: data for uid, data in pending.items() if uid not in resolved_uids
    }

    mode_header = (
        f"[COMBINED PARTY TURN DECLARATIONS — Session={session_id} | Action Mode Tick {min_player_tick}]"
        if (combat_is_active and min_player_tick is not None)
        else f"[COMBINED PARTY TURN DECLARATIONS — Session={session_id} | All {len(ordered_players)} Players Ready]"
    )
    combined_block = (
        f"{mode_header}\n"
        "Every active player has declared their action for this beat. Adjudicate and weave ALL of the following player actions together in your response:\n"
        + "\n".join(declaration_lines)
    )

    return {
        "status": "ready",
        "pending_round_actions": remaining_pending,
        "awaiting_user_ids": [],
        "awaiting_display_names": [],
        "waiting_notice_markdown": "",
        "combined_party_prompt_block": combined_block,
    }


def _safe_combat_stance(raw: Any) -> CombatStance:
    try:
        return normalize_combat_stance(raw, default=CombatStance.STABILITY)
    except ValueError:
        return CombatStance.STABILITY


MELEE_MAX_REACH_M: Final[float] = 2.5
RANGED_TECHNIQUES: Final[frozenset[str]] = frozenset(
    {
        "snap_shot",
        "combat_sighted_shot",
        "deliberate_aimed_shot",
        "suppressive_burst",
        "cover_peek",
    }
)
_MELEE_STANCE_HINTS: Final[frozenset[str]] = frozenset(
    {
        "PROBE",
        "POWER",
        "PARRY",
        "THRUST",
        "PUNCH",
        "CLINCH",
        "SWING",
        "KICK",
        "GRAB",
        "MELEE",
    }
)


def _select_npc_combat_technique_and_triad(
    npc_profile: dict[str, Any],
    combatant: dict[str, Any],
    *,
    combat_mode: str = "",
    distance_m: float | None = None,
) -> tuple[str, str, int, int, int, int, int]:
    """Select `(skill_name, combat_technique, attribute_tn, skill_rank, tempo, control, force)` for an NPC combatant."""
    skills = npc_profile.get("skills") or {}
    attr_tns = npc_profile.get("attribute_tns") or {}
    chars = (npc_profile.get("gm_character") or {}).get("characteristics") or {}
    raw_stance = str(
        combatant.get("active_stance") or npc_profile.get("combat_stance") or ""
    ).upper()
    stance = _safe_combat_stance(raw_stance)

    # Determine best combat skill & rank
    ranged_keys = (
        "small_arms",
        "pistols_handguns",
        "long_guns_rifles_carbines_shotguns",
        "heavy_weapons_ordnance",
    )
    melee_keys = (
        "hand_striking",
        "kicking_full_limb",
        "clinch_and_throws",
        "ground_fighting",
        "trapping_and_counters",
        "armed_melee_weaponry",
        "lethal_cqc",
        "brawling_unarmed_striking",
        "close_combat",
        "grappling_wrestling_clinch",
    )
    best_ranged_skill = "small_arms"
    best_ranged_n = 0
    for rk in ranged_keys:
        if int(skills.get(rk, 0)) > best_ranged_n:
            best_ranged_skill = rk
            best_ranged_n = int(skills[rk])

    best_melee_skill = "close_combat"
    best_melee_n = 0
    for mk in melee_keys:
        if int(skills.get(mk, 0)) > best_melee_n:
            best_melee_skill = mk
            best_melee_n = int(skills[mk])

    dex_c = int(chars.get("dex") or attr_tns.get("DEX") or 12)
    str_c = int(chars.get("for_stat") or attr_tns.get("STR") or 12)

    if stance == CombatStance.RANGED_AIMED or "DEFENSIVE" in raw_stance:
        ranged_choice = (
            best_ranged_skill if best_ranged_n > 0 else "small_arms",
            "combat_sighted_shot",
            dex_c,
            max(1, best_ranged_n) if best_ranged_n > 0 else 2,
            3,
            5,
            3,
        )
    else:
        ranged_choice = (
            best_ranged_skill if best_ranged_n > 0 else "small_arms",
            "snap_shot",
            dex_c,
            max(1, best_ranged_n) if best_ranged_n > 0 else 2,
            4,
            4,
            3,
        )

    melee_c = max(dex_c, str_c)
    if stance == CombatStance.POWER:
        melee_tech, mt, mc, mf = "thrust", 4, 3, 4
    elif stance == CombatStance.STABILITY or "DEFENSIVE" in raw_stance:
        melee_tech, mt, mc, mf = "parry", 3, 5, 3
    else:
        # Default composed melee NPCs open with brisk Measure/Opening probes rather than blind Tick-1 swings.
        melee_tech, mt, mc, mf = "probe", 4, 5, 2
    melee_choice = (
        best_melee_skill if best_melee_n > 0 else "brawling_unarmed_striking",
        melee_tech,
        melee_c,
        max(1, best_melee_n) if best_melee_n > 0 else 2,
        mt,
        mc,
        mf,
    )

    mode_clean = combat_mode.strip().lower()
    if mode_clean == "melee":
        return melee_choice
    if mode_clean == "ranged":
        if distance_m is not None and distance_m <= 1.5 and best_melee_n > best_ranged_n:
            return melee_choice
        return ranged_choice

    stance_head = raw_stance.split(" ", 1)[0].split("(", 1)[0].strip()
    in_melee_reach = distance_m is not None and distance_m <= MELEE_MAX_REACH_M
    if best_melee_n > 0 and (
        best_melee_n > best_ranged_n
        or (in_melee_reach and best_melee_n >= best_ranged_n)
        or (stance_head in _MELEE_STANCE_HINTS and best_melee_n >= best_ranged_n)
    ):
        return melee_choice
    if best_ranged_n > 0:
        return ranged_choice
    if best_melee_n > 0:
        return melee_choice
    if in_melee_reach:
        return melee_choice
    return ranged_choice


def _resolve_combatant_map_pos(
    combatant: dict[str, Any],
    map_state: dict[str, Any] | None,
) -> tuple[float, float, int] | None:
    if not isinstance(map_state, dict):
        return None
    active_floor = int(map_state.get("active_floor", 0))
    eid = str(combatant.get("entity_id") or "")
    dname = str(combatant.get("display_name") or eid).strip().lower()
    tokens = map_state.get("tokens") or []
    visuals_by_id = {
        str(v.get("entity_id") or ""): v
        for v in (map_state.get("token_visuals") or [])
        if isinstance(v, dict)
    }
    matched_tok: dict[str, Any] | None = None
    for tok in tokens:
        if not isinstance(tok, dict):
            continue
        tid = str(tok.get("entity_id") or tok.get("token_id") or "")
        lbl = str(tok.get("label") or "").strip().lower()
        lbl_base = lbl.split(" [", 1)[0].strip()
        if (eid and tid == eid) or (dname and (lbl == dname or lbl_base == dname)):
            matched_tok = tok
            break
    if matched_tok is not None:
        tid = str(matched_tok.get("entity_id") or matched_tok.get("token_id") or "")
        vis = visuals_by_id.get(tid) or {}
        px_cm = matched_tok.get("pos_x_cm") if matched_tok.get("pos_x_cm") is not None else vis.get("pos_x_cm")
        py_cm = matched_tok.get("pos_y_cm") if matched_tok.get("pos_y_cm") is not None else vis.get("pos_y_cm")
        fl = matched_tok.get("floor_index") if matched_tok.get("floor_index") is not None else vis.get("floor_index")
        floor_idx = int(fl) if fl is not None else active_floor
        if px_cm is not None and py_cm is not None:
            return float(px_cm) / 100.0, float(py_cm) / 100.0, floor_idx
        gx = int(matched_tok.get("grid_x", matched_tok.get("x", 0)) or 0)
        gy = int(matched_tok.get("grid_y", matched_tok.get("y", 0)) or 0)
        return gx + 0.5, gy + 0.5, floor_idx

    gx = combatant.get("grid_x")
    gy = combatant.get("grid_y")
    if gx is not None and gy is not None:
        return int(gx) + 0.5, int(gy) + 0.5, active_floor
    return None


def _evaluate_npc_vs_target_spatial(
    map_state: dict[str, Any] | None,
    npc_comb: dict[str, Any],
    pc_combatants: list[dict[str, Any]],
) -> dict[str, Any]:
    default_out: dict[str, Any] = {
        "evaluated": False,
        "has_los": True,
        "distance_m": None,
        "cover_grade": "CLEAR",
        "recommended_delta_ext": 0,
        "same_floor": True,
        "target": None,
        "npc_pos": None,
        "target_pos": None,
    }
    if not isinstance(map_state, dict) or not pc_combatants:
        return default_out
    npc_pos = _resolve_combatant_map_pos(npc_comb, map_state)
    if npc_pos is None:
        return default_out

    primary_tid = str(npc_comb.get("primary_target_id") or "").strip()
    candidates: list[tuple[int, float, dict[str, Any], tuple[float, float, int]]] = []
    for pc in pc_combatants:
        pc_pos = _resolve_combatant_map_pos(pc, map_state)
        if pc_pos is None:
            continue
        is_primary_pen = 0 if (primary_tid and str(pc.get("entity_id") or "") == primary_tid) else 1
        floor_pen = 0 if pc_pos[2] == npc_pos[2] else 1
        dist_m = math.hypot(pc_pos[0] - npc_pos[0], pc_pos[1] - npc_pos[1])
        candidates.append((is_primary_pen * 10 + floor_pen, dist_m, pc, pc_pos))
    if not candidates:
        return default_out
    candidates.sort(key=lambda item: (item[0], item[1]))
    _, raw_dist_m, target_pc, target_pos = candidates[0]

    if npc_pos[2] != target_pos[2]:
        return {
            "evaluated": True,
            "has_los": False,
            "distance_m": round(raw_dist_m, 2),
            "cover_grade": "DIFFERENT_FLOOR",
            "recommended_delta_ext": 16,
            "same_floor": False,
            "target": target_pc,
            "npc_pos": npc_pos,
            "target_pos": target_pos,
        }

    from satya_ml.ai_gm.maps import _build_rust_map_payload

    try:
        los_res = _maps.evaluate_los_and_cover(
            _build_rust_map_payload(map_state),
            float(npc_pos[0]),
            float(npc_pos[1]),
            float(target_pos[0]),
            float(target_pos[1]),
            floor_index=int(npc_pos[2]),
        )
    except Exception:
        return default_out

    return {
        "evaluated": True,
        "has_los": bool(los_res.get("has_los", True)),
        "distance_m": float(los_res.get("distance_m", raw_dist_m)),
        "cover_grade": str(los_res.get("cover_grade") or "CLEAR"),
        "recommended_delta_ext": int(los_res.get("recommended_delta_ext", 0) or 0),
        "same_floor": True,
        "target": target_pc,
        "npc_pos": npc_pos,
        "target_pos": target_pos,
    }


def _pick_npc_reachable_advance_cm(
    map_state: dict[str, Any],
    npc_eid: str,
    npc_pos: tuple[float, float, int],
    target_pos: tuple[float, float, int],
    *,
    prefer_los: bool,
    desired_stop_m: float,
    spd_eff: int = 10,
) -> tuple[int, int, float, bool] | None:
    if npc_pos[2] != target_pos[2]:
        return None
    from satya_ml.ai_gm.maps import _build_rust_map_payload

    rust_map = _build_rust_map_payload(map_state)
    nx, ny, floor_idx = npc_pos
    tx, ty, _ = target_pos
    cur_dist_m = math.hypot(tx - nx, ty - ny)
    try:
        reach = _maps.compute_reachable_zone(
            rust_map,
            float(nx),
            float(ny),
            spd_eff=max(6, int(spd_eff)),
            hgt_m=1.75,
            gait_code="combat_glide_tactical_walk",
            tick_budget=4,
            floor_index=int(floor_idx),
            exclude_entity_id=npc_eid or None,
        )
    except Exception:
        return None

    raw_points: list[tuple[float, float, float]] = []
    for strip in reach.get("strips") or []:
        if not isinstance(strip, dict):
            continue
        step_m = max(0.25, float(strip.get("step_m", 0.5) or 0.5))
        cy = float(strip.get("y_m", 0.0)) + step_m * 0.5
        x0 = float(strip.get("x_min_m", 0.0)) + step_m * 0.5
        x1 = float(strip.get("x_max_m", 0.0)) - step_m * 0.5
        if x1 < x0:
            x1 = x0
        x_proj = min(x1, max(x0, tx))
        for cx in (x0, x_proj, x1):
            d_target = math.hypot(tx - cx, ty - cy)
            if d_target < 0.85:
                continue
            if math.hypot(cx - nx, cy - ny) < 0.25:
                continue
            raw_points.append((d_target, cx, cy))

    if not raw_points:
        return None
    raw_points.sort(key=lambda p: (abs(p[0] - desired_stop_m), p[0]))

    best_los_cand: tuple[float, float, float, float] | None = None
    best_close_cand: tuple[float, float, float, float] | None = None
    eval_limit = 24 if prefer_los else 12
    seen: set[tuple[int, int]] = set()
    checked = 0
    for d_target, cx, cy in raw_points:
        cx_cm = int(round(cx * 100.0))
        cy_cm = int(round(cy * 100.0))
        if (cx_cm, cy_cm) in seen:
            continue
        seen.add((cx_cm, cy_cm))
        if best_close_cand is None and d_target <= cur_dist_m - 0.25:
            best_close_cand = (abs(d_target - desired_stop_m), d_target, cx, cy)
        if checked < eval_limit:
            checked += 1
            try:
                los_res = _maps.evaluate_los_and_cover(
                    rust_map,
                    float(cx),
                    float(cy),
                    float(tx),
                    float(ty),
                    floor_index=int(floor_idx),
                )
                has_los = bool(los_res.get("has_los", False))
            except Exception:
                has_los = False
            if has_los and (
                best_los_cand is None
                or abs(d_target - desired_stop_m) < best_los_cand[0]
            ):
                best_los_cand = (abs(d_target - desired_stop_m), d_target, cx, cy)
                if not prefer_los and abs(d_target - desired_stop_m) <= 0.75:
                    break

    if best_los_cand is not None:
        _, nd, bx, by = best_los_cand
        return int(round(bx * 100.0)), int(round(by * 100.0)), nd, True
    if best_close_cand is not None:
        _, nd, bx, by = best_close_cand
        return int(round(bx * 100.0)), int(round(by * 100.0)), nd, False
    return None


def execute_ready_npc_actions(
    *,
    session_id: str,
    operating_mode: str,
    roster: list[dict[str, Any]] | None,
    combat_tracker: dict[str, Any] | None,
    active_npcs: dict[str, dict[str, Any]] | None,
    is_ooc: bool,
    trigger: dict[str, Any] | None = None,
    max_npc_actions_per_turn: int = 3,
    flow_mode: str = "",
) -> dict[str, Any]:
    """Execute autonomous NPC actions on the Count-Up Tick Clock (Action Mode) or build the Scene NPC Reaction directive.

    Returns a dictionary containing:
    - `npc_turn_summaries`: list of structured NPC action/roll dicts
    - `npc_prompt_block`: Markdown/prompt directive injected for `gm_supervisor_node`
    - `combat_tracker`: updated `CombatTrackerState` dict
    - `tool_invocations`: list of `McpToolInvocationRecord`-compatible dicts for trajectory telemetry
    """
    tracker = dict(combat_tracker or get_session_combat_tracker(session_id) or {})
    npcs = dict(active_npcs or {})
    trig = trigger or {}
    trigger_kind = str(trig.get("trigger_kind") or trig.get("kind") or "CHAT").strip().upper()
    is_scenario_beat_init = trigger_kind == "SCENARIO_BEAT" or bool(trig.get("force_scenario_beat"))

    if operating_mode == "co_pilot" or is_ooc or is_scenario_beat_init:
        return {
            "npc_turn_summaries": [],
            "npc_prompt_block": "",
            "combat_tracker": tracker,
            "tool_invocations": [],
        }

    active_players = extract_active_human_players(roster)
    combat_is_active = bool(tracker.get("combat_active") or tracker.get("is_active"))

    if combat_is_active:
        combatants = list(tracker.get("combatants") or [])
        npc_combatants = [
            c
            for c in combatants
            if isinstance(c, dict) and _is_npc_combatant(c, npcs, active_players)
        ]
        pc_combatants = [
            c
            for c in combatants
            if isinstance(c, dict) and not _is_npc_combatant(c, npcs, active_players)
        ]
        if not npc_combatants:
            return {
                "npc_turn_summaries": [],
                "npc_prompt_block": "",
                "combat_tracker": tracker,
                "tool_invocations": [],
            }

        current_tick = max(1, int(tracker.get("tick", tracker.get("current_tick", 1))))
        min_pc_tick = min(
            (int(c.get("next_action_tick", current_tick)) for c in pc_combatants),
            default=current_tick,
        )
        horizon_tick = max(current_tick, min_pc_tick)

        ready_npcs = [
            c for c in npc_combatants if int(c.get("next_action_tick", 1)) <= horizon_tick
        ]
        ready_npcs.sort(
            key=lambda c: (int(c.get("next_action_tick", 1)), -int(c.get("ooda_score", 10)))
        )

        summaries: list[dict[str, Any]] = []
        invocations: list[dict[str, Any]] = []
        summary_lines: list[str] = []

        from satya_ml.ai_gm.maps import get_session_map, move_map_token

        resolved_flow = flow_mode.strip().lower()
        if not resolved_flow:
            try:
                from satya_ml.ai_gm.scenario_director import get_session_scenario_director

                resolved_flow = str(get_session_scenario_director(session_id).get("flow_mode") or "").strip().lower()
            except Exception:
                resolved_flow = ""
        table_ctx = tracker.get("table") if isinstance(tracker.get("table"), dict) else {}
        table_mode = str(
            tracker.get("combat_mode") or table_ctx.get("combat_mode") or ""
        ).strip().lower()
        if resolved_flow == "melee_combat_sim" or table_mode == "melee":
            effective_combat_mode = "melee"
        elif resolved_flow == "ranged_combat_sim" or table_mode == "ranged":
            effective_combat_mode = "ranged"
        else:
            effective_combat_mode = ""

        map_state = get_session_map(session_id)

        for npc_comb in ready_npcs[: max(1, max_npc_actions_per_turn)]:
            eid = str(npc_comb.get("entity_id") or "npc_combatant")
            dname = str(npc_comb.get("display_name") or eid)
            act_tick = max(1, int(npc_comb.get("next_action_tick", current_tick)))
            fatigue = int(npc_comb.get("fatigue_level", npc_comb.get("fatigue_tier", 0)))

            # Match profile in `active_npcs`
            matched_prof: dict[str, Any] = {}
            if eid in npcs:
                matched_prof = npcs[eid]
            else:
                for cand_id, prof in npcs.items():
                    if (
                        eid.lower() in cand_id.lower()
                        or dname.lower() in str(prof.get("name") or "").lower()
                    ):
                        matched_prof = prof
                        break

            from satya_ml.ai_gm.npc_psyche_combat import modulate_npc_combat_selection

            spatial = _evaluate_npc_vs_target_spatial(map_state, npc_comb, pc_combatants)
            base_selection = _select_npc_combat_technique_and_triad(
                matched_prof,
                npc_comb,
                combat_mode=effective_combat_mode,
                distance_m=spatial["distance_m"],
            )
            base_technique = base_selection[1]
            is_ranged_tech = base_technique in RANGED_TECHNIQUES
            skill_name, technique, control_c, skill_n, t_pool, c_pool, f_pool, psyche_meta = (
                modulate_npc_combat_selection(matched_prof, base_selection)
            )
            base_tc = 6
            neutral_b = 3
            substrate_note = ""
            substrate_disabled = False
            sub_eff_tc_delta = 0
            sub_int_mod = 0
            npc_disp_low = str(matched_prof.get("disposition") or "").lower()
            is_hunter_defected = bool(matched_prof.get("spoofing_secops")) or npc_disp_low in {
                "defected_ally",
                "spoofing_secops_sensors",
            }
            if is_hunter_defected:
                substrate_disabled = True
                substrate_note = f"HUNTER_AI_{npc_disp_low.upper() or 'DEFECTED'}"
            else:
                try:
                    from satya_ml.ai_gm.awakened_systems import _SESSION_SYNTHETIC_SUBSTRATES

                    sub_st = _SESSION_SYNTHETIC_SUBSTRATES.get((session_id or "default", eid.lower()))
                    if isinstance(sub_st, dict):
                        impact = _awakened.evaluate_substrate_condition_impact(sub_st)["condition_impact"]
                        if impact.get("is_unconscious"):
                            substrate_disabled = True
                            substrate_note = "LITHIUM_BATTERY_DEPLETED"
                        else:
                            sub_int_mod = int(impact.get("delta_int", 0))
                            sub_eff_tc_delta = int(
                                round(base_tc * float(impact.get("action_time_factor_delta", 0.0)))
                            )
                            substrate_note = f"SUBSTRATE={str(sub_st.get('metabolic_mode') or '')}"
                except Exception:
                    pass

            eff_tc = max(2, base_tc - max(0, (t_pool - neutral_b) // 2) + sub_eff_tc_delta)
            next_tick = act_tick + eff_tc
            moved_gx: int | None = None
            moved_gy: int | None = None
            movement_note = ""

            t0 = time.perf_counter()
            roll_res: dict[str, Any]
            if substrate_disabled:
                roll_res = {
                    "degree_of_success": substrate_note,
                    "successes_counted": 0,
                    "signed_margin": 0,
                    "effective_tn": max(2, 31 - control_c),
                    "rolled_pairs": [],
                    "non_attack_action": True,
                }
            elif psyche_meta["retreat_or_surrender"]:
                roll_res = {
                    "degree_of_success": "DISENGAGED_DEFENSIVELY",
                    "successes_counted": 0,
                    "signed_margin": 0,
                    "effective_tn": 31 - control_c,
                    "rolled_pairs": [],
                    "non_attack_action": True,
                }
            elif spatial["evaluated"] and not spatial["has_los"]:
                eff_tc = 4
                next_tick = act_tick + eff_tc
                chars = (matched_prof.get("gm_character") or {}).get("characteristics") or {}
                spd_eff = int(chars.get("spd") or 10)
                advance = (
                    _pick_npc_reachable_advance_cm(
                        map_state,
                        eid,
                        spatial["npc_pos"],
                        spatial["target_pos"],
                        prefer_los=True,
                        desired_stop_m=1.5 if not is_ranged_tech else 6.0,
                        spd_eff=spd_eff,
                    )
                    if map_state is not None and spatial["npc_pos"] and spatial["target_pos"]
                    else None
                )
                if advance is not None:
                    dest_x_cm, dest_y_cm, new_dist_m, new_has_los = advance
                    mv_res = move_map_token.invoke(
                        {
                            "session_id": session_id,
                            "token_id": eid,
                            "to_x_cm": dest_x_cm,
                            "to_y_cm": dest_y_cm,
                        }
                    )
                    if isinstance(mv_res, dict) and not mv_res.get("error"):
                        map_state = mv_res
                        moved_gx = dest_x_cm // 100
                        moved_gy = dest_y_cm // 100
                        los_txt = "clear LoS" if new_has_los else "closing around cover"
                        movement_note = (
                            f"Blocked LoS (`{spatial['cover_grade']}`) prevented firing/striking; "
                            f"advanced to `({moved_gx}, {moved_gy})` ({new_dist_m:.1f}m, {los_txt})."
                        )
                        roll_res = {
                            "degree_of_success": "REPOSITIONED_FOR_LOS",
                            "successes_counted": 0,
                            "signed_margin": 0,
                            "effective_tn": 31 - control_c,
                            "rolled_pairs": [],
                            "non_attack_action": True,
                        }
                    else:
                        movement_note = (
                            f"Blocked LoS (`{spatial['cover_grade']}`); held position with no sightline to target."
                        )
                        roll_res = {
                            "degree_of_success": "NO_LOS_HOLD_POSITION",
                            "successes_counted": 0,
                            "signed_margin": 0,
                            "effective_tn": 31 - control_c,
                            "rolled_pairs": [],
                            "non_attack_action": True,
                        }
                else:
                    movement_note = (
                        f"Blocked LoS (`{spatial['cover_grade']}`); held position with no sightline to target."
                    )
                    roll_res = {
                        "degree_of_success": "NO_LOS_HOLD_POSITION",
                        "successes_counted": 0,
                        "signed_margin": 0,
                        "effective_tn": 31 - control_c,
                        "rolled_pairs": [],
                        "non_attack_action": True,
                    }
            elif (
                spatial["evaluated"]
                and not is_ranged_tech
                and spatial["distance_m"] is not None
                and float(spatial["distance_m"]) > MELEE_MAX_REACH_M
            ):
                eff_tc = 4
                next_tick = act_tick + eff_tc
                old_dist_m = float(spatial["distance_m"])
                chars = (matched_prof.get("gm_character") or {}).get("characteristics") or {}
                spd_eff = int(chars.get("spd") or 10)
                advance = (
                    _pick_npc_reachable_advance_cm(
                        map_state,
                        eid,
                        spatial["npc_pos"],
                        spatial["target_pos"],
                        prefer_los=False,
                        desired_stop_m=1.5,
                        spd_eff=spd_eff,
                    )
                    if map_state is not None and spatial["npc_pos"] and spatial["target_pos"]
                    else None
                )
                if advance is not None:
                    dest_x_cm, dest_y_cm, new_dist_m, _ = advance
                    mv_res = move_map_token.invoke(
                        {
                            "session_id": session_id,
                            "token_id": eid,
                            "to_x_cm": dest_x_cm,
                            "to_y_cm": dest_y_cm,
                        }
                    )
                    if isinstance(mv_res, dict) and not mv_res.get("error"):
                        map_state = mv_res
                        moved_gx = dest_x_cm // 100
                        moved_gy = dest_y_cm // 100
                        movement_note = (
                            f"Out of melee reach (`{old_dist_m:.1f}m > {MELEE_MAX_REACH_M:.1f}m`); "
                            f"closed distance to `({moved_gx}, {moved_gy})` (`{new_dist_m:.1f}m`)."
                        )
                        roll_res = {
                            "degree_of_success": "CLOSED_DISTANCE_FOR_MELEE",
                            "successes_counted": 0,
                            "signed_margin": 0,
                            "effective_tn": 31 - control_c,
                            "rolled_pairs": [],
                            "non_attack_action": True,
                        }
                    else:
                        movement_note = (
                            f"Out of melee reach (`{old_dist_m:.1f}m > {MELEE_MAX_REACH_M:.1f}m`); held guard."
                        )
                        roll_res = {
                            "degree_of_success": "HELD_POSITION_OUT_OF_REACH",
                            "successes_counted": 0,
                            "signed_margin": 0,
                            "effective_tn": 31 - control_c,
                            "rolled_pairs": [],
                            "non_attack_action": True,
                        }
                else:
                    movement_note = (
                        f"Out of melee reach (`{old_dist_m:.1f}m > {MELEE_MAX_REACH_M:.1f}m`); held guard."
                    )
                    roll_res = {
                        "degree_of_success": "HELD_POSITION_OUT_OF_REACH",
                        "successes_counted": 0,
                        "signed_margin": 0,
                        "effective_tn": 31 - control_c,
                        "rolled_pairs": [],
                        "non_attack_action": True,
                    }
            else:
                cover_diff = int(spatial["recommended_delta_ext"]) if is_ranged_tech else 0
                roll_args = {
                    "session_id": session_id,
                    "actor_name": dname,
                    "check_category": skill_name,
                    "attribute_tn": control_c,
                    "skill_rank": skill_n,
                    "difficulty_mod": cover_diff,
                    "internal_mod": fatigue + sub_int_mod,
                    "combat_technique": technique,
                    "tempo_pool": t_pool,
                    "control_pool": c_pool,
                    "force_pool": f_pool,
                    "note": (
                        f"Autonomous NPC Action Mode turn at Tick {act_tick}"
                        + (" [NON-LETHAL RESTRAINT]" if psyche_meta["non_lethal_restraint"] else "")
                        + (f" [{substrate_note}]" if substrate_note else "")
                    ),
                }
                roll_res = roll_satya_d20_check.invoke(roll_args)
            dur_ms = int(max(1.0, (time.perf_counter() - t0) * 1000.0))

            stance_str = (
                f"{technique.upper()} (T{t_pool}/C{c_pool}/F{f_pool}, "
                f"MORALE={psyche_meta['morale_state'].upper()})"
            )
            tick_advance = max(0, act_tick - current_tick)
            tracker_args: dict[str, Any] = {
                "tick_delta": tick_advance if tick_advance > 0 else 1,
                "entity_id": eid,
                "active_stance": stance_str,
                "next_action_tick": next_tick,
                "session_id": session_id,
            }
            if moved_gx is not None and moved_gy is not None:
                tracker_args["grid_x"] = moved_gx
                tracker_args["grid_y"] = moved_gy
            tracker = advance_combat_tracker.invoke(tracker_args)
            current_tick = max(1, int(tracker.get("tick", tracker.get("current_tick", act_tick))))

            deg = str(
                roll_res.get("degree_of_success")
                or roll_res.get("outcome_tier")
                or "RESOLVED"
            )
            succ = int(roll_res.get("successes_counted", 0))
            margin = int(roll_res.get("signed_margin", roll_res.get("margin", 0)))
            tn_eff = int(roll_res.get("effective_tn", 31 - control_c))
            pairs = roll_res.get("rolled_pairs") or roll_res.get("dice_rolled_d20") or []

            npc_summary = {
                "entity_id": eid,
                "display_name": dname,
                "acted_on_tick": act_tick,
                "next_action_tick": next_tick,
                "effective_tc": eff_tc,
                "skill_name": skill_name,
                "combat_technique": technique,
                "triad": {"tempo": t_pool, "control": c_pool, "force": f_pool},
                "effective_tn": tn_eff,
                "rolled_pairs": pairs,
                "successes_counted": succ,
                "signed_margin": margin,
                "degree_of_success": deg,
                "morale_state": psyche_meta["morale_state"],
                "retreat_or_surrender": psyche_meta["retreat_or_surrender"],
                "non_lethal_restraint": psyche_meta["non_lethal_restraint"],
                "trs": psyche_meta["trs"],
                "cps": psyche_meta["cps"],
            }
            summaries.append(npc_summary)
            morale_upper = psyche_meta["morale_state"].upper()
            if psyche_meta["retreat_or_surrender"]:
                summary_lines.append(
                    f"- **{dname}** (`{eid}`) acted on **Tick {act_tick}** — Morale `{morale_upper}` triggered defensive disengagement (`{technique}`, no attack roll, Triad `T={t_pool}/C={c_pool}/F={f_pool}`, `Effective TC = {eff_tc} ticks` -> `NextTick = {next_tick}`)."
                )
            elif movement_note:
                summary_lines.append(
                    f"- **{dname}** (`{eid}`) acted on **Tick {act_tick}** — **{deg}**: {movement_note} (`Effective TC = {eff_tc} ticks` -> `NextTick = {next_tick}`)."
                )
            else:
                restraint_note = f", Non-Lethal Restraint (`CPS={psyche_meta['cps']}`)" if psyche_meta["non_lethal_restraint"] else ""
                summary_lines.append(
                    f"- **{dname}** (`{eid}`) acted on **Tick {act_tick}** using `{technique}` "
                    f"(`{skill_name}` N={skill_n}, C={control_c}, Triad `T={t_pool}/C={c_pool}/F={f_pool}`, Morale `{morale_upper}`{restraint_note}, `Effective TC = {eff_tc} ticks` -> `NextTick = {next_tick}`): "
                    f"rolled `{pairs}` vs `TN_eff = {tn_eff}` -> **{deg}** (`{succ}` successes, signed margin `{margin:+d}`)."
                )
            tool_used = (
                "move_map_token"
                if moved_gx is not None and moved_gy is not None
                else (
                    "advance_combat_tracker"
                    if roll_res.get("non_attack_action")
                    else "roll_satya_d20_check"
                )
            )
            invocations.append(
                build_tool_invocation_record(
                    {
                        "mcp_tier": McpServerTier.TIER_1_SATYA_CORE.value,
                        "server_id": "satya-core",
                        "tool_name": tool_used,
                        "arguments_json": f'{{"actor_name": "{dname}", "combat_technique": "{technique}", "triad": "T{t_pool}/C{c_pool}/F{f_pool}", "morale": "{morale_upper}"}}',
                        "result_summary_json": f"{deg} (successes={succ}, margin={margin:+d}, next_tick={next_tick})",
                        "is_error": False,
                        "duration_ms": dur_ms,
                        "arguments_redacted": f'{{"actor_name": "{dname}", "combat_technique": "{technique}"}}',
                        "result_summary": f"{deg} (successes={succ}, margin={margin:+d})",
                    },
                    step_index=len(invocations),
                    include_legacy_aliases=True,
                )
            )

        if not summary_lines:
            return {
                "npc_turn_summaries": [],
                "npc_prompt_block": "",
                "combat_tracker": tracker,
                "tool_invocations": [],
            }

        prompt_block = (
            "[NPC ACTION MODE RESOLUTION — Server-Authoritative Count-Up Tick Rolls]\n"
            "The following NPC combatants reached their `Next Action Tick` on the Count-Up Clock and executed their techniques. "
            "Weave these exact dice outcomes and updated `NextTick` values into your Action Mode narration "
            "(explicitly reflecting Melee Posture, Standing/Ground Measure, Effective Reach, Openings, and any Reflex Counter windows):\n"
            + "\n".join(summary_lines)
        )
        return {
            "npc_turn_summaries": summaries,
            "npc_prompt_block": prompt_block,
            "combat_tracker": tracker,
            "tool_invocations": invocations,
        }

    # Narrative / Scene Mode (`combat_active == False`): build active NPC reaction directive
    if not npcs:
        return {
            "npc_turn_summaries": [],
            "npc_prompt_block": "",
            "combat_tracker": tracker,
            "tool_invocations": [],
        }

    from satya_ml.ai_gm.npc_psyche_combat import format_npc_psyche_combat_tag
    from satya_ml.ai_gm.social_and_clocks import compute_faction_standing_social_leverage

    npc_roster_lines: list[str] = []
    for npc_id, prof in list(npcs.items())[:5]:
        name = str(prof.get("name") or npc_id)
        arch = str(prof.get("archetype") or "NPC")
        disp = str(prof.get("disposition") or "neutral")
        stance = _safe_combat_stance(prof.get("combat_stance")).value
        fat = int(prof.get("fatigue", 0))
        ws = int(prof.get("wound_shock", 0))
        skills_str = ", ".join(f"{k}:{v}" for k, v in list((prof.get("skills") or {}).items())[:3])
        standing = int(compute_faction_standing_social_leverage(session_id, prof).get("party_standing", 0))
        psyche_tag = format_npc_psyche_combat_tag(prof, standing)
        npc_roster_lines.append(
            f"- **{name}** (`{npc_id}`, {arch}) — Disposition: `{disp}`, Stance: `{stance}`, "
            f"Fatigue: `{fat}`, Wound Shock: `{ws}`, Top Skills: `{skills_str}`, {psyche_tag}"
        )

    narrative_directive = (
        "[SCENE NPC REACTION & INTENT DIRECTIVE]:\n"
        "Available NPCs in session state (have any NPC present in the current scene actively react to the players' actions, "
        "pursue their own agenda, and call `roll_satya_d20_check` / `update_npc_state` if an NPC contests a player or takes an uncertain action):\n"
        + "\n".join(npc_roster_lines)
    )
    return {
        "npc_turn_summaries": [],
        "npc_prompt_block": narrative_directive,
        "combat_tracker": tracker,
        "tool_invocations": [],
    }
