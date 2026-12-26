"""MCP & LangChain @tool suite for the Satya AI Game Master (AI GM).

Provides Tier 1 (Satya Core Session & Canvas), Tier 2 (Satya d20 Ruleset & NPC Engine),
and Tier 3 (Campaign Lore & PyLance Retrieval) tools, plus optional external MCP server
loading via `langchain-mcp-adapters`.
"""

from __future__ import annotations

import logging
import random
import re
from collections.abc import Mapping
from typing import Any, Final, cast

logger = logging.getLogger("satya_ml.ai_gm.tools")

from satya_py import (
    build_character_equipment_digest,
    build_character_status_digest,
    build_character_summary_digest,
    format_character_compact_index_line,
    query_character_skills_digest,
)
from satya_py.combat import CharacterTacticalEnvelope
from satya_py.enums import (
    ChannelContext,
    CombatStance,
    MessageVisibility,
    normalize_combat_stance,
)

from satya_ml.llm_models import SessionLlmConfig  # noqa: F401 (installs Windows SSL fallback)

import httpx

from satya_ml.ai_gm.tool_spec import (
    get_builtin_tool_objects,
    satya_gm_tool,
    tool,
)
from satya_ml.telemetry import current_trace_headers, record_emitted_event_id
from satya_ml.signaling_client import (
    OFFLINE_SIGNALING_VALUES as _OFFLINE_SIGNALING_VALUES,
    gm_service_token,
    http_delete_json,
    http_delete_json_detailed,
    http_get_json,
    http_post_json,
    httpx_timeout as _httpx_timeout,
    load_ai_gm_toml_config,
    repo_root as _repo_root,
    service_auth_headers,
    signaling_base_url,
    signaling_client_kwargs,
)


def _signaling_base_url() -> str:
    return signaling_base_url()


def _gm_service_token() -> str:
    return gm_service_token()


def _gm_headers() -> dict[str, str]:
    headers = service_auth_headers()
    headers["Authorization"] = f"Bearer {_gm_service_token()}"
    return headers


def _http_post_json(url: str, payload: dict[str, Any], timeout: float = 2.5) -> dict[str, Any] | None:
    """POST JSON to `url` with GM service headers, returning parsed JSON on 200 OK or None on failure."""
    return http_post_json(url, payload, timeout=timeout)


def _http_get_json(url: str, timeout: float = 2.5) -> dict[str, Any] | None:
    """GET JSON from `url` with GM service headers, returning parsed JSON on 200 OK or None on failure."""
    return http_get_json(url, timeout=timeout)


def _http_delete_json_detailed(
    url: str, timeout: float = 2.5
) -> tuple[dict[str, Any] | None, int | None, str | None]:
    """DELETE at `url` with GM service headers, returning `(parsed_json, status_code, error_body)`."""
    return http_delete_json_detailed(url, timeout=timeout)


def _http_delete_json(url: str, timeout: float = 2.5) -> dict[str, Any] | None:
    """DELETE at `url` with GM service headers, returning parsed JSON on 200 OK or None on failure."""
    return http_delete_json(url, timeout=timeout)


from satya_py import combat as _combat, dice as _dice

from satya_ml.ai_gm.maps import (
    continue_tactical_map,
    ensure_or_sync_procedural_tactical_map_stub,
    generate_tactical_map,
    get_session_map,
    inspect_tactical_map,
    move_map_token,
    register_spatial_clue_pin,
    set_session_map,
    switch_tactical_map_floor,
)
from satya_ml.campaign_config import get_pack_zone_labels

from satya_ml.ai_gm.session_stores import (
    _SESSION_CHARACTERS,
    _SESSION_COMBAT_TRACKER,
    _SESSION_GM_DOCS,
    _SESSION_GM_MEMORIES,
    _SESSION_HUMAN_GMS,
    _SESSION_MODES,
    _SESSION_NPC_PACKS,
    _SESSION_NPCS,
    _SESSION_PERSISTED_NPCS,
    _ensure_session_npcs_initialized,
    _normalize_remote_npc_entry,
    _upsert_persisted_session_npc,
    get_persisted_session_npcs,
    get_session_characters,
    get_session_combat_tracker,
    get_session_gm_docs,
    get_session_gm_memories,
    get_session_human_gm,
    get_session_operating_mode,
    reset_session_gm_state,
    reset_session_npcs,
    set_session_characters,
    set_session_combat_tracker,
    set_session_gm_docs,
    set_session_gm_memories,
    set_session_operating_mode,
)
from satya_ml.ai_gm.npc_tools import (
    _build_offline_starter_npc_entry,
    _compact_npc_summary,
    _resolve_starter_npc_match,
    generate_npc_from_description,
    get_available_campaign_starter_npcs,
    get_session_npcs,
    load_all_npc_profiles,
    load_campaign_npc,
    lookup_npc_profile,
    update_npc_state,
)
from satya_ml.ai_gm.rules_and_memory_tools import (
    MAX_CAMPAIGN_LORE_COMPACT_CHARS,
    MAX_CAMPAIGN_LORE_FULL_CHARS,
    MAX_RULES_HIT_CHARS,
    _is_campaign_default_id,
    delete_gm_memory,
    format_gm_document_block,
    query_campaign_lore,
    query_satya_rules,
    read_gm_documents,
    search_gm_memory_and_docs,
    upsert_gm_memory,
)

def _match_session_character(chars: list[dict[str, Any]], query_name_or_id: str) -> dict[str, Any] | None:
    q = query_name_or_id.strip().lower()
    if not q:
        return None
    for c in chars:
        cid = str(c.get("character_id") or "").lower()
        cname = str(c.get("character_name") or "").lower()
        crole = str(c.get("callsign_or_role") or "").lower()
        owner = str(c.get("owner_user_id") or "").lower()
        if q in cid or q in cname or q in crole or q in owner:
            return c
    return None


@satya_gm_tool(pack="core", tier="TIER_2_RULESET_ENGINE", ooc_readonly=True)
def lookup_character_sheet(
    character_name_or_id: str = "",
    session_id: str = "default",
    section: str = "",
    category: str = "",
    query: str = "",
) -> dict[str, Any]:
    """Look up a bound PC sheet (`section=''|'summary'|'skills'|'equipment'|'status'|'full'`).

    Pass `section='skills'` with:
    - broad `category` (`ATHLETIC`, `COMBAT`, `TECHNICAL`, `SCIENCE`, `KNOWLEDGE`, `CYBER`,
      `MEDICAL`, `ARTISTIC`, `SOCIAL`, `FIELDCRAFT`) to inspect the character's relevant
      `TRAINED` / `DEFAULT` canonical Satya skills before asking for or rolling a check (NEVER
      ask a player to roll a bare category filter like `'Fieldcraft'` or `'Cyber'`); and/or
    - substring `query` (e.g. `query='surveillance'` or `query='streetwise'`) to answer an OOC
      player question about whether a specific skill applies, inspect rank/tree/prerequisites,
      `base_tn = 31 - C`, and tool prerequisites (pair with `query_satya_rules` if the full
      Rules Book definition is needed).
    """
    chars = get_session_characters(session_id)
    base = _signaling_base_url()
    if not chars and base:
        data = _http_get_json(f"{base}/api/gm/sessions/{session_id}/context", timeout=2.0)
        if isinstance(data, dict):
            chars = list(data.get("session_characters") or [])
            set_session_characters(session_id, chars)

    sec = (section or "").strip().lower()
    cat = (category or "").strip()
    q_filter = (query or "").strip()
    name_q = character_name_or_id.strip()

    if sec == "skills" or (sec == "" and (cat or q_filter)):
        if not chars:
            return {
                "session_id": session_id,
                **dict(query_character_skills_digest(None, category=cat, query=q_filter)),
            }
        if name_q:
            matched = _match_session_character(chars, name_q)
            if matched is None:
                return {
                    "error": f"Character '{character_name_or_id}' not found in session '{session_id}'",
                    "available_characters": [c.get("character_name") or c.get("character_id") for c in chars],
                }
            return {
                "session_id": session_id,
                **dict(query_character_skills_digest(matched, category=cat, query=q_filter)),
            }
        if len(chars) == 1:
            return {
                "session_id": session_id,
                **dict(query_character_skills_digest(chars[0], category=cat, query=q_filter)),
            }
        return {
            "session_id": session_id,
            "character_count": len(chars),
            "characters": [
                dict(query_character_skills_digest(ch, category=cat, query=q_filter))
                for ch in chars
            ],
        }

    if not chars:
        return {
            "session_id": session_id,
            "characters": [],
            "note": f"No player character sheets are currently bound to session '{session_id}'.",
        }

    if not name_q:
        if sec == "equipment":
            return {
                "session_id": session_id,
                "character_count": len(chars),
                "characters": [dict(build_character_equipment_digest(c)) for c in chars],
            }
        if sec == "status":
            return {
                "session_id": session_id,
                "character_count": len(chars),
                "characters": [dict(build_character_status_digest(c)) for c in chars],
            }
        return {
            "session_id": session_id,
            "character_count": len(chars),
            "characters": [
                {
                    "character_id": c.get("character_id"),
                    "character_name": c.get("character_name"),
                    "callsign_or_role": c.get("callsign_or_role"),
                    "owner_user_id": c.get("owner_user_id"),
                    "compact_loadout": format_character_compact_index_line(c),
                    "skills": c.get("skills", {}),
                    "equipped_ranged_ids": c.get("equipped_ranged_ids", []),
                    "equipped_melee_codes": c.get("equipped_melee_codes", []),
                    "equipped_armor_codes": c.get("equipped_armor_codes", []),
                    "field_gear_ids": c.get("field_gear_ids", []),
                    "load_bearing_ids": c.get("load_bearing_ids", []),
                    "carried_equipment": c.get("carried_equipment", []),
                }
                for c in chars
            ],
        }

    matched = _match_session_character(chars, name_q)
    if matched is not None:
        if sec == "equipment":
            return dict(build_character_equipment_digest(matched))
        if sec == "status":
            return dict(build_character_status_digest(matched))
        if sec == "summary":
            return dict(build_character_summary_digest(matched))
        return dict(matched)

    return {
        "error": f"Character '{character_name_or_id}' not found in session '{session_id}'",
        "available_characters": [c.get("character_name") or c.get("character_id") for c in chars],
    }


@satya_gm_tool(pack="combat", tier="TIER_1_SATYA_CORE")
def get_combat_tracker_state(session_id: str = "default") -> dict[str, Any]:
    """Read the persistent Satya Count-Up Tick Timeline (`1 Tick = 0.25s`, `1 Window = 20 Ticks = 5.0s`) and combatant readiness for `session_id`."""
    base = _signaling_base_url()
    if base:
        tracker = _http_get_json(f"{base}/api/gm/sessions/{session_id}/combat", timeout=2.0)
        if isinstance(tracker, dict):
            set_session_combat_tracker(session_id, tracker)
            return tracker
    return get_session_combat_tracker(session_id)


def compute_character_tactical_envelope(
    char_sheet: Mapping[str, Any],
) -> CharacterTacticalEnvelope:
    """Compute a character's Satya Tactical Pool (`P_base`, `P_eff`, Neutral `B`, `T_max`, `C_max`, `F_max`, and OODA `starting_tick`) via Rust ``satya_py.combat``."""
    return _combat.compute_character_tactical_envelope(char_sheet)


@satya_gm_tool(pack="combat", tier="TIER_1_SATYA_CORE")
def advance_combat_tracker(
    tick_delta: int | None = 1,
    entity_id: str | None = None,
    active_stance: str | None = None,
    next_action_tick: int | None = None,
    grid_x: int | None = None,
    grid_y: int | None = None,
    zone_label: str | None = None,
    fatigue_level: int | None = None,
    wound_shock: int | None = None,
    combat_mode: str | None = None,
    measure_band: str | None = None,
    ranged_distance_m: int | None = None,
    ranged_cover_mod: int | None = None,
    posture: str | None = None,
    ground_role: str | None = None,
    opening_tier: str | None = None,
    morale_state: str | None = None,
    effective_cuf_n: int | None = None,
    is_unoriented_crisis: bool | None = None,
    active_technique: str | None = None,
    triad_t: int | None = None,
    triad_c: int | None = None,
    triad_f: int | None = None,
    post_action_guard: int | None = None,
    commitment_exposure: int | None = None,
    melee_weapon_id: str | None = None,
    weapon_grip: str | None = None,
    firearm_preset_id: str | None = None,
    ranged_braced: bool | None = None,
    session_id: str = "default",
) -> dict[str, Any]:
    """Advance (or reset when `tick_delta <= 0`) the persistent Satya Count-Up Tick Timeline (`1 Tick = 0.25s`), update table/combatant Combat Tab fields, and sync the stubbed Tactical Map."""
    payload: dict[str, Any] = {
        "tick_delta": int(tick_delta) if tick_delta is not None else None,
        "combat_active": True,
        "entity_id": entity_id,
        "active_stance": active_stance,
        "next_action_tick": int(next_action_tick) if next_action_tick is not None else None,
        "fatigue_level": int(fatigue_level) if fatigue_level is not None else None,
        "wound_shock": int(wound_shock) if wound_shock is not None else None,
        "grid_x": int(grid_x) if grid_x is not None else None,
        "grid_y": int(grid_y) if grid_y is not None else None,
        "zone_label": zone_label,
        "combat_mode": combat_mode,
        "measure_band": measure_band,
        "ranged_distance_m": int(ranged_distance_m) if ranged_distance_m is not None else None,
        "ranged_cover_mod": int(ranged_cover_mod) if ranged_cover_mod is not None else None,
        "posture": posture,
        "ground_role": ground_role,
        "opening_tier": opening_tier,
        "morale_state": morale_state,
        "effective_cuf_n": int(effective_cuf_n) if effective_cuf_n is not None else None,
        "is_unoriented_crisis": bool(is_unoriented_crisis) if is_unoriented_crisis is not None else None,
        "active_technique": active_technique,
        "triad_t": int(triad_t) if triad_t is not None else None,
        "triad_c": int(triad_c) if triad_c is not None else None,
        "triad_f": int(triad_f) if triad_f is not None else None,
        "post_action_guard": int(post_action_guard) if post_action_guard is not None else None,
        "commitment_exposure": int(commitment_exposure) if commitment_exposure is not None else None,
        "melee_weapon_id": melee_weapon_id,
        "weapon_grip": weapon_grip,
        "firearm_preset_id": firearm_preset_id,
        "ranged_braced": bool(ranged_braced) if ranged_braced is not None else None,
    }
    remote_res = _http_post_json(
        f"{_signaling_base_url()}/api/gm/sessions/{session_id}/combat",
        payload,
        timeout=2.5,
    )
    if remote_res is not None:
        set_session_combat_tracker(session_id, remote_res)
        ensure_or_sync_procedural_tactical_map_stub(
            session_id,
            combatants=remote_res.get("combatants", []),
        )
        return remote_res

    from satya_py.schema import apply_combat_tracker_update, schema_default_record

    base_tracker = schema_default_record("CombatTrackerState")
    raw_tracker = get_session_combat_tracker(session_id)
    tracker: dict[str, Any] = {**base_tracker, **raw_tracker}
    if "tick" not in raw_tracker and "current_tick" in raw_tracker:
        tracker["tick"] = raw_tracker["current_tick"]
    hostile_zone, player_zone = get_pack_zone_labels()
    combatants: list[dict[str, Any]] = []
    for c in tracker.get("combatants") or []:
        if not isinstance(c, dict):
            continue
        comb_copy = dict(c)
        comb_copy.setdefault(
            "role_or_faction",
            "NPC" if comb_copy.get("is_npc") else "PLAYER",
        )
        comb_copy.setdefault("display_name", comb_copy.get("entity_id") or "Combatant")
        comb_copy.setdefault("ooda_score", 10)
        comb_copy.setdefault("next_action_tick", max(1, int(tracker.get("tick", 1) or 1)))
        comb_copy.setdefault("fatigue_level", 0)
        comb_copy.setdefault("wound_shock", 0)
        combatants.append(comb_copy)
    if not combatants:
        for idx, ch in enumerate(get_session_characters(session_id)):
            env = compute_character_tactical_envelope(ch)
            combatants.append(
                {
                    "entity_id": ch.get("character_id") or f"pc-{idx + 1}",
                    "display_name": ch.get("character_name") or f"Operative {idx + 1}",
                    "role_or_faction": "PLAYER",
                    "ooda_score": env["ooda"],
                    "next_action_tick": env["starting_tick"],
                    "active_stance": CombatStance.STABILITY.value,
                    "fatigue_level": int(ch.get("fatigue_level", ch.get("fatigue_tier", 0))),
                    "wound_shock": int(
                        ch.get("wound_shock_index", ch.get("wound_shock_tier", 0))
                    ),
                    "grid_x": 3 + (idx * 2),
                    "grid_y": 6,
                    "zone_label": player_zone,
                    "visibility": MessageVisibility.PUBLIC.value,
                }
            )
    tracker["combatants"] = combatants

    patch: dict[str, Any] = {"combat_active": True}
    if tick_delta is not None:
        patch["tick_delta"] = int(tick_delta)
    if combat_mode is not None:
        patch["combat_mode"] = combat_mode
    if measure_band is not None:
        patch["measure_band"] = measure_band
    if ranged_distance_m is not None:
        patch["ranged_distance_m"] = int(ranged_distance_m)
    if ranged_cover_mod is not None:
        patch["ranged_cover_mod"] = int(ranged_cover_mod)

    if entity_id:
        patch["entity_id"] = entity_id
        matched_comb = next(
            (c for c in combatants if c.get("entity_id") == entity_id), None
        )
        norm_stance: str | None = None
        if active_stance is not None:
            try:
                norm_stance = normalize_combat_stance(
                    active_stance, default=CombatStance.STABILITY
                ).value
            except ValueError:
                norm_stance = active_stance
        elif matched_comb is None:
            norm_stance = CombatStance.STABILITY.value
        if norm_stance is not None:
            patch["active_stance"] = norm_stance

        current_tick = int(tracker.get("tick", 1) or 1)
        projected_tick = (
            1
            if (tick_delta is not None and int(tick_delta) <= 0)
            else max(1, current_tick + (int(tick_delta) if tick_delta is not None else 0))
        )
        if next_action_tick is not None:
            patch["next_action_tick"] = max(1, int(next_action_tick))
        elif tick_delta is not None and int(tick_delta) > 0:
            patch["next_action_tick"] = projected_tick + int(tick_delta)
        elif matched_comb is None:
            patch["next_action_tick"] = max(1, projected_tick)

        if matched_comb is None:
            patch["grid_x"] = int(grid_x) if grid_x is not None else 11
            patch["grid_y"] = int(grid_y) if grid_y is not None else 6
            patch["zone_label"] = zone_label or hostile_zone
        else:
            if grid_x is not None:
                patch["grid_x"] = int(grid_x)
            if grid_y is not None:
                patch["grid_y"] = int(grid_y)
            if zone_label is not None:
                patch["zone_label"] = zone_label

        for k, v in (
            ("fatigue_level", int(fatigue_level) if fatigue_level is not None else None),
            ("wound_shock", int(wound_shock) if wound_shock is not None else None),
            ("posture", posture),
            ("ground_role", ground_role),
            ("opening_tier", opening_tier),
            ("morale_state", morale_state),
            ("effective_cuf_n", int(effective_cuf_n) if effective_cuf_n is not None else None),
            (
                "is_unoriented_crisis",
                bool(is_unoriented_crisis) if is_unoriented_crisis is not None else None,
            ),
            ("active_technique", active_technique),
            ("triad_t", int(triad_t) if triad_t is not None else None),
            ("triad_c", int(triad_c) if triad_c is not None else None),
            ("triad_f", int(triad_f) if triad_f is not None else None),
            (
                "post_action_guard",
                int(post_action_guard) if post_action_guard is not None else None,
            ),
            (
                "commitment_exposure",
                int(commitment_exposure) if commitment_exposure is not None else None,
            ),
            ("melee_weapon_id", melee_weapon_id),
            ("weapon_grip", weapon_grip),
            ("firearm_preset_id", firearm_preset_id),
            ("ranged_braced", bool(ranged_braced) if ranged_braced is not None else None),
        ):
            if v is not None:
                patch[k] = v

    tracker = apply_combat_tracker_update(tracker, patch)
    set_session_combat_tracker(session_id, tracker)
    ensure_or_sync_procedural_tactical_map_stub(
        session_id, combatants=tracker.get("combatants", [])
    )
    return tracker


# ============================================================================
# 5.5 Server-Authoritative Mechanics & Multi-Channel Messaging
# ============================================================================


def _local_satya_d20_fallback(
    actor_name: str,
    check_category: str,
    attribute_tn: int,
    skill_rank: int,
    difficulty_mod: int,
    combat_stance: str | None,
    note: str | None,
    internal_mod: int = 0,
    combat_technique: str | None = None,
    tempo_pool: int | None = None,
    control_pool: int | None = None,
    force_pool: int | None = None,
) -> dict[str, Any]:
    """Deterministic Rust-backed local check when ``satya-signaling`` HTTP server is offline."""
    del combat_stance
    rng = random.Random(
        f"{actor_name}:{check_category}:{attribute_tn}:{skill_rank}:{difficulty_mod}:{internal_mod}"
    )
    res = _dice.roll_cascade_local(
        skill_rank=skill_rank,
        control_c=attribute_tn,
        difficulty_mod=difficulty_mod,
        internal_mod=internal_mod,
        carry_mode="markov_step",
        botch_rule="closest_miss",
        rng=rng,
    )
    n_pairs = int(res["skill_level"])
    all_dice = list(res["dice_rolled_d20"])
    return {
        "skill_level": n_pairs,
        "control_c": int(res["control_c"]),
        "attribute_tn": int(res["attribute_tn"]),
        "effective_tn": int(res["effective_tn"]),
        "internal_mod": int(internal_mod),
        "external_mod": int(difficulty_mod),
        "rolled_pairs": [tuple(pair) for pair in res["rolled_pairs"]],
        "dice_rolled_d20": all_dice,
        "successes_counted": int(res["successes_counted"]),
        "signed_margin": int(res["signed_margin"]),
        "margin": int(res["margin"]),
        "degree_of_success": str(res["degree_of_success"]),
        "outcome_tier": str(res["outcome_tier"]),
        "combat_technique": combat_technique,
        "tempo_pool": tempo_pool,
        "control_pool": control_pool,
        "force_pool": force_pool,
        "wgpu_dice": {
            "dice_notation": f"{n_pairs}x2d20",
            "physics_seed": 424242,
            "outcomes": all_dice,
            "visibility": "PUBLIC",
        },
        "note": note,
    }


_BARE_SKILL_CATEGORY_NAMES: Final[frozenset[str]] = frozenset(
    {
        "ATHLETIC",
        "COMBAT",
        "TECHNICAL",
        "SCIENCE",
        "KNOWLEDGE",
        "CYBER",
        "MEDICAL",
        "ARTISTIC",
        "SOCIAL",
        "FIELDCRAFT",
    }
)


@satya_gm_tool(pack="core", tier="TIER_1_SATYA_CORE")
def roll_satya_d20_check(
    session_id: str,
    actor_name: str,
    check_category: str = "SKILL_CHECK",
    attribute_tn: int = 12,
    skill_rank: int = 2,
    difficulty_mod: int = 0,
    internal_mod: int = 0,
    carry_mode: str = "markov_step",
    combat_stance: str | None = None,
    combat_technique: str | None = None,
    tempo_pool: int | None = None,
    control_pool: int | None = None,
    force_pool: int | None = None,
    note: str | None = None,
) -> dict[str, Any]:
    """Execute a server-authoritative Satya `2d20xN` cascade check (`check_category` must be an exact canonical Satya skill name or ID from `lookup_character_sheet(section='skills', category=...)`—NEVER a bare SkillCategory filter like `'Fieldcraft'`, `'Cyber'`, or `'Technical'`)."""
    raw_cat = (check_category or "").strip().upper().replace("-", "_").replace(" ", "_")
    if raw_cat in _BARE_SKILL_CATEGORY_NAMES:
        chars = get_session_characters(session_id)
        matched_sheet = _match_session_character(chars, actor_name.strip()) if actor_name.strip() else None
        digest = dict(query_character_skills_digest(matched_sheet, category=raw_cat))
        return {
            "error": (
                f"'{check_category}' is a broad SkillCategory filter, NOT a canonical Satya skill name. "
                f"Re-call `roll_satya_d20_check` using an exact skill `name` or `skill_id` from `matching_skills` "
                f"(or call `lookup_character_sheet(character_name_or_id='{actor_name}', section='skills', category='{raw_cat}')`)."
            ),
            "invalid_category_used_as_skill": raw_cat,
            "character_relevant_skills": list(digest.get("character_relevant_skills") or []),
            "matching_skills": [
                {
                    "skill_id": row.get("skill_id"),
                    "name": row.get("name"),
                    "status": row.get("status"),
                    "effective_n": row.get("effective_n"),
                    "char": row.get("char"),
                    "base_tn": row.get("base_tn"),
                    "tool": row.get("tool"),
                }
                for row in (digest.get("skills") or [])[:10]
            ],
        }
    n_pairs = max(1, min(10, int(skill_rank) if int(skill_rank) > 0 else 1))
    norm_stance = combat_stance
    if combat_stance:
        try:
            norm_stance = normalize_combat_stance(combat_stance).value
        except ValueError:
            norm_stance = combat_stance
    payload = {
        "actor_display_name": actor_name,
        "target_user_ids": [],
        "skill_name": check_category,
        "attribute_tn": int(attribute_tn),
        "pool_size": n_pairs,
        "difficulty_rating": int(difficulty_mod),
        "internal_mod": int(internal_mod),
        "carry_mode": carry_mode,
        "combat_stance": norm_stance,
        "combat_technique": combat_technique,
        "tempo_pool": int(tempo_pool) if tempo_pool is not None else None,
        "control_pool": int(control_pool) if control_pool is not None else None,
        "force_pool": int(force_pool) if force_pool is not None else None,
        "fatigue_level": max(0, int(internal_mod)),
        "wound_shock_index": 0.0,
        "notes": note,
    }
    remote_res = _http_post_json(
        f"{_signaling_base_url()}/api/gm/sessions/{session_id}/roll",
        payload,
        timeout=2.5,
    )
    if remote_res is not None:
        return remote_res

    return _local_satya_d20_fallback(
        actor_name=actor_name,
        check_category=check_category,
        attribute_tn=int(attribute_tn),
        skill_rank=n_pairs,
        difficulty_mod=int(difficulty_mod),
        combat_stance=norm_stance,
        note=note,
        internal_mod=int(internal_mod),
        combat_technique=combat_technique,
        tempo_pool=int(tempo_pool) if tempo_pool is not None else None,
        control_pool=int(control_pool) if control_pool is not None else None,
        force_pool=int(force_pool) if force_pool is not None else None,
    )


from satya_ml.ai_gm.scenario_director import (
    COMBAT_ESCALATION_SLUGS,
    COMBAT_SIM_FLOW_MODES,
    DIRECTOR_DISABLED_FLOW_MODES,
    SCENARIO_DIRECTOR_TASKS,
    advance_game_clock,
    build_combat_simulator_opening_directive,
    build_combat_simulator_system_prompt,
    build_subjective_pacing_advisory,
    compute_normalized_probabilities,
    configure_scenario_director,
    default_event_weights,
    estimate_narrative_minutes_for_turn,
    format_game_clock_index_line,
    get_session_scenario_director,
    normalize_event_weights,
    preview_scenario_beat_candidates,
    record_turn_game_time,
    resolve_task_slug,
    select_next_scenario_beat,
    set_session_scenario_director,
    sync_scenario_director_from_memories,
    trigger_scenario_beat,
)
from satya_ml.ai_gm.audit_and_first_contact import (
    inspect_synthetic_or_proxy_telemetry,
    verify_forensic_audit_proof,
)
from satya_ml.ai_gm.npc_psyche_combat import evaluate_npc_morale_or_trigger
from satya_ml.ai_gm.social_and_clocks import (
    advance_faction_or_heat_clock,
    compute_faction_standing_social_leverage,
    deliver_social_argument,
    format_world_ledger_for_prompt,
    get_session_world_ledger,
    get_world_clocks_and_heat,
    perform_empathy_read,
    reset_social_and_world_state,
    resolve_psyche_dissonance_or_surge,
    update_session_world_ledger,
)


@satya_gm_tool(pack="core", tier="TIER_1_SATYA_CORE")
def whisper_to_player(session_id: str, target_user_id: str, content: str) -> dict[str, Any]:
    """Send a private `PRIVATE` Markdown message from the AI GM to a single player (`target_user_id`).

    `content` supports full Markdown rendering (`**bold**`, `*italics*`, `> ` blockquotes/alerts, `- ` lists, tables, inline code, and `$...$` math).
    """
    payload = {
        "visibility": MessageVisibility.PRIVATE.value,
        "recipient_user_ids": [target_user_id],
        "channel_context": ChannelContext.GM_NARRATION.value,
        "body": content,
        "model_id": None,
        "speaker_override": None,
    }
    remote_res = _http_post_json(
        f"{_signaling_base_url()}/api/gm/sessions/{session_id}/chat",
        payload,
        timeout=2.5,
    )
    if remote_res is not None:
        return {
            "status": "sent",
            "visibility": MessageVisibility.PRIVATE.value,
            "target_user_id": target_user_id,
        }
    return {
        "status": "queued_local",
        "visibility": MessageVisibility.PRIVATE.value,
        "target_user_id": target_user_id,
        "content": content,
    }


@satya_gm_tool(pack="world_and_director", tier="TIER_1_SATYA_CORE")
def narrate_to_session(
    session_id: str,
    content: str,
    channel: str = ChannelContext.IN_CHARACTER.value,
    is_hidden_cot: bool = False,
) -> dict[str, Any]:
    """Publish AI GM Markdown narration to the session (`PUBLIC` in autonomous mode, or `PRIVATE` to Human GM in co-pilot mode).

    `content` supports full Markdown rendering (`**bold**`, `*italics*`, `> ` blockquotes/alerts for comms intercepts, `- ` bullet lists for player choices, tables, inline code, and `$...$` math).
    """
    mode = get_session_operating_mode(session_id)
    human_gm_id = get_session_human_gm(session_id)
    if mode == "co_pilot" or channel == "GM_WHISPER":
        visibility = MessageVisibility.PRIVATE.value
        recipients = [human_gm_id] if human_gm_id else []
        channel_ctx = ChannelContext.GM_NARRATION.value
    else:
        visibility = MessageVisibility.PUBLIC.value
        recipients = []
        norm_chan = (channel or "").strip().upper()
        if norm_chan == ChannelContext.OUT_OF_CHARACTER.value:
            channel_ctx = ChannelContext.OUT_OF_CHARACTER.value
            content = re.sub(
                r"^\s*\[OUT_OF_CHARACTER[^\]]*\]\s*\n*",
                "",
                content,
                count=1,
                flags=re.IGNORECASE,
            ).strip()
        elif norm_chan == ChannelContext.IN_CHARACTER.value:
            channel_ctx = ChannelContext.IN_CHARACTER.value
        else:
            channel_ctx = ChannelContext.GM_NARRATION.value

    payload = {
        "visibility": visibility,
        "recipient_user_ids": recipients,
        "channel_context": channel_ctx,
        "body": content,
        "model_id": None,
        "speaker_override": None,
    }
    remote_res = _http_post_json(
        f"{_signaling_base_url()}/api/gm/sessions/{session_id}/chat",
        payload,
        timeout=2.5,
    )
    if remote_res is not None:
        return {
            "status": "sent",
            "visibility": visibility,
            "channel": "GM_WHISPER" if mode == "co_pilot" else channel_ctx,
            "content": content,
        }
    return {
        "status": "queued_local",
        "visibility": visibility,
        "channel": "GM_WHISPER" if mode == "co_pilot" else channel_ctx,
        "content": content,
    }


def get_builtin_gm_tools() -> list[Any]:
    """Return the built-in Tier 1 / Tier 2 / Tier 3 Satya AI GM tools derived from `@satya_gm_tool`."""
    return get_builtin_tool_objects()


async def load_mcp_tools(mcp_servers_config: dict[str, dict[str, Any]] | None = None) -> list[Any]:
    """Load tools from external MCP servers via `langchain-mcp-adapters` and combine with built-in tools."""
    tools = list(get_builtin_gm_tools())
    if not mcp_servers_config:
        return tools

    from langchain_mcp_adapters.client import MultiServerMCPClient

    client = MultiServerMCPClient(cast(Any, mcp_servers_config))
    external_tools = await client.get_tools()
    if len(mcp_servers_config) == 1:
        server_id = next(iter(mcp_servers_config))
        for ext_tool in external_tools:
            meta = getattr(ext_tool, "metadata", None)
            if isinstance(meta, dict):
                meta.setdefault("mcp_server_id", server_id)
            elif meta is None:
                try:
                    ext_tool.metadata = {"mcp_server_id": server_id}
                except Exception:
                    pass
    tools.extend(external_tools)
    return tools
