"""Proactive Scenario Director, Game-Time Pacing & Combat Simulator Modes for the Satya AI GM.

Supports six composable flow modes (`flow_mode`):
- `"hybrid"` (default): Blends non-railroaded plot milestones with weighted probability sampling across 12 TTRPG event sub-routines.
- `"scenario_driven"`: Overarching plot milestones (`planned_beats`) adapted organically to player choices (never railroaded).
- `"free_form"`: Emergent world events sampled from player/GM-tunable probability dials (`event_weights`, `0..=100`).
- `"disabled"`: Scenario Director disabled (zero automatic beats; still tracks passive game time).
- `"melee_combat_sim"`: Close-quarters Melee Combat Simulator (Action Mode referee/adversary; zero story beats).
- `"ranged_combat_sim"`: Ballistic Firefight Ranged Combat Simulator (Action Mode referee/adversary; zero story beats).

Supports two beat pacing modes (`pacing_mode`):
- `"game_time_subjective"` (default): Tracks strict tick time (`0.25s/tick`) in combat and narrative minutes in roleplay, surfacing subjective pacing advisories so the AI GM lands beats at natural dramatic moments.
- `"turn_count"`: Legacy fixed chat-turn interval / per-turn probability gate.
"""

from __future__ import annotations

from collections.abc import Mapping
import json
import random
import re
from types import MappingProxyType
from typing import Any, Final

from satya_py.enums import (
    BeatPacingMode,
    CombatBeatPolicy,
    ScenarioDialId,
    ScenarioFlowMode,
)
from satya_py.schema import schema_default_record

from satya_ml.ai_gm.tool_spec import SessionStore, satya_gm_tool

SECONDS_PER_TICK: Final[float] = 0.25
VALID_FLOW_MODES: Final[frozenset[str]] = frozenset(m.value for m in ScenarioFlowMode)
COMBAT_SIM_FLOW_MODES: Final[frozenset[str]] = frozenset(
    {ScenarioFlowMode.MELEE_COMBAT_SIM.value, ScenarioFlowMode.RANGED_COMBAT_SIM.value}
)
DIRECTOR_DISABLED_FLOW_MODES: Final[frozenset[str]] = frozenset(
    {
        ScenarioFlowMode.DISABLED.value,
        ScenarioFlowMode.MELEE_COMBAT_SIM.value,
        ScenarioFlowMode.RANGED_COMBAT_SIM.value,
    }
)
VALID_PACING_MODES: Final[frozenset[str]] = frozenset(m.value for m in BeatPacingMode)
VALID_COMBAT_BEAT_POLICIES: Final[frozenset[str]] = frozenset(p.value for p in CombatBeatPolicy)
COMBAT_ESCALATION_SLUGS: Final[tuple[str, ...]] = (
    ScenarioDialId.COMBAT_ENCOUNTER.value,
    ScenarioDialId.ENVIRONMENTAL_HAZARD.value,
    ScenarioDialId.TICKING_CLOCK_ESCALATION.value,
)

_FLOW_MODE_ALIASES: Final[Mapping[str, str]] = MappingProxyType(
    {
        "off": ScenarioFlowMode.DISABLED.value,
        "none": ScenarioFlowMode.DISABLED.value,
        "melee_sim": ScenarioFlowMode.MELEE_COMBAT_SIM.value,
        "melee": ScenarioFlowMode.MELEE_COMBAT_SIM.value,
        "ranged_sim": ScenarioFlowMode.RANGED_COMBAT_SIM.value,
        "ranged": ScenarioFlowMode.RANGED_COMBAT_SIM.value,
    }
)

_TIME_EXPR_PATTERNS: Final[tuple[tuple[re.Pattern[str], float], ...]] = (
    (re.compile(r"\b(\d+(?:\.\d+)?)\s*(?:days?|nights?)\b", re.IGNORECASE), 480.0),
    (re.compile(r"\b(\d+(?:\.\d+)?)\s*(?:hrs?|hours?)\b", re.IGNORECASE), 60.0),
    (re.compile(r"\b(\d+(?:\.\d+)?)\s*(?:mins?|minutes?)\b", re.IGNORECASE), 1.0),
)
_PHRASE_MINUTES: Final[tuple[tuple[tuple[str, ...], float], ...]] = (
    (("overnight", "until morning", "until dawn", "sleep through", "rest for the night"), 360.0),
    (("until dusk", "until night", "until dark", "until evening", "half a day"), 180.0),
    (("stake out", "stakeout", "watch the", "drive across", "travel to", "head across town", "commute"), 30.0),
    (("search the", "sweep the", "canvas", "investigate", "patch up", "triage", "treat wounds", "interrogate"), 10.0),
)


SCENARIO_DIRECTOR_TASKS: dict[str, dict[str, Any]] = {
    "combat_encounter": {
        "slug": "combat_encounter",
        "title": "Combat & Tactical Ambush",
        "pillars": ["combat", "action", "tactical", "ambush"],
        "default_weight": 20.0,
        "summary": (
            "Outside danger erupts or breaches the scene (hostile patrol intercept, breaching charge, "
            "crossfire, or security lockdown), interrupting passive conversation and demanding immediate positioning."
        ),
        "playbook": (
            "Introduce an immediate, concrete tactical threat that reacts to where the players currently are. "
            "Call `advance_combat_tracker` or `roll_satya_d20_check` for the opening opposition check, and end with "
            "Markdown bullet choices (`- `) for tactical positioning or counter-action."
        ),
        "suggested_tools": ["advance_combat_tracker", "roll_satya_d20_check", "generate_tactical_map"],
    },
    "mysterious_stranger": {
        "slug": "mysterious_stranger",
        "title": "Mysterious Stranger Makes Their Presence Felt",
        "pillars": ["intrigue", "mystery", "espionage", "stranger"],
        "default_weight": 15.0,
        "summary": (
            "A covert informant, shadowy observer, or encrypted tight-beam transmission cuts into the scene—"
            "offering a veiled warning, blackmail leverage, or a sudden clue before vanishing or demanding an answer."
        ),
        "playbook": (
            "Interrupt the current exchange with a covert observation, encrypted comms intercept (`> **[ENCRYPTED INTERCEPT]**`), "
            "or a shadowy figure making contact. Use `lookup_npc_profile` or `whisper_to_player` if only one character notices."
        ),
        "suggested_tools": ["lookup_npc_profile", "whisper_to_player", "upsert_gm_memory"],
    },
    "new_npc_arrives": {
        "slug": "new_npc_arrives",
        "title": "New NPC Arrives & Joins the Scene",
        "pillars": ["social", "npc", "arrival", "intrigue"],
        "default_weight": 15.0,
        "summary": (
            "A new or recurring NPC physically enters the location with their own urgent agenda, interrupting "
            "a stalled conversation and shifting the social dynamic."
        ),
        "playbook": (
            "Bring an NPC into the room with an active goal or urgent news that changes the conversation's trajectory. "
            "Call `lookup_npc_profile` or `generate_npc_from_description` to ground their stats and Psyche traits."
        ),
        "suggested_tools": ["generate_npc_from_description", "lookup_npc_profile", "update_npc_state"],
    },
    "dramatic_revelation": {
        "slug": "dramatic_revelation",
        "title": "Dramatic Revelation or Plot Twist",
        "pillars": ["drama", "dramatic", "twist", "emotional"],
        "default_weight": 15.0,
        "summary": (
            "A sudden plot twist, betrayal, hidden identity reveal, or personal backstory collision raises "
            "the emotional and dramatic stakes of the current scene."
        ),
        "playbook": (
            "Reveal a high-stakes complication, double-cross, or personal connection tied to the campaign premise "
            "or a character's lifepath. Record the twist in `upsert_gm_memory`."
        ),
        "suggested_tools": ["search_gm_memory_and_docs", "lookup_npc_profile", "upsert_gm_memory"],
    },
    "thought_provoking_discussion": {
        "slug": "thought_provoking_discussion",
        "title": "Thought-Provoking Philosophical / Psyche Dilemma",
        "pillars": [
            "thought_provoking_discussion",
            "thought_provoking_discussions",
            "philosophy",
            "psyche",
            "roleplay",
            "dilemma",
        ],
        "default_weight": 10.0,
        "summary": (
            "An NPC or situation confronts the player with a hard ethical, ideological, or existential question "
            "testing their 9 bipolar Psyche traits (`EGO`, `SLF`, `OPN`, `BLG`, `EXT`, `CNF`, `AGG`, `TRS`, `CPS`)."
        ),
        "playbook": (
            "Have an NPC challenge the player's worldview or values with a concrete moral/philosophical question "
            "where there is no easy answer. Inspect `lookup_character_sheet` to tailor the question to their Psyche."
        ),
        "suggested_tools": ["lookup_character_sheet", "lookup_npc_profile", "upsert_gm_memory"],
    },
    "discovery_or_clue": {
        "slug": "discovery_or_clue",
        "title": "Discovery of a Key Clue or Anomaly",
        "pillars": ["investigation", "clue", "lore", "discovery"],
        "default_weight": 10.0,
        "summary": (
            "A physical clue, forensic trace, encrypted USB/NVMe drive, paper notebook, utility log, or overheard secret surfaces in the environment, "
            "opening a fresh investigative lead."
        ),
        "playbook": (
            "Present a tangible environmental clue or data fragment (formatted in a Markdown `> ` blockquote or table) "
            "that points toward a new location, suspect, or mystery."
        ),
        "suggested_tools": ["query_campaign_lore", "whisper_to_player", "upsert_gm_memory"],
    },
    "environmental_hazard": {
        "slug": "environmental_hazard",
        "title": "Environmental Hazard or System Failure",
        "pillars": ["survival", "exploration", "hazard", "environment"],
        "default_weight": 10.0,
        "summary": (
            "The environment turns volatile (substation transformer blowout, rolling blackout, structural failure, "
            "chemical/smoke hazard, or severe weather), requiring immediate Physical or Mental checks."
        ),
        "playbook": (
            "Trigger an external environmental hazard (`> [!WARNING]`) that forces the crew to react immediately "
            "with a Satya `2d20` check (`roll_satya_d20_check`)."
        ),
        "suggested_tools": ["roll_satya_d20_check", "generate_tactical_map", "narrate_to_session"],
    },
    "ticking_clock_escalation": {
        "slug": "ticking_clock_escalation",
        "title": "Ticking Clock & Off-Screen Faction Escalation",
        "pillars": ["pacing", "tension", "urgency", "clock"],
        "default_weight": 10.0,
        "summary": (
            "An off-screen threat or faction countdown visibly advances—reinforcements close in, a courier van prepares "
            "to depart, a warrant clock expires, or an antagonist completes a phase of their plan."
        ),
        "playbook": (
            "Show visible signs that the world is moving forward without waiting on the players: broadcast a dispatch/"
            "emergency alert, faction movement, or countdown update and log it via `upsert_gm_memory`."
        ),
        "suggested_tools": ["upsert_gm_memory", "advance_combat_tracker", "narrate_to_session"],
    },
    "heist_or_infiltration_complication": {
        "slug": "heist_or_infiltration_complication",
        "title": "Heist, Stealth, or Security Complication",
        "pillars": ["stealth", "heist", "infiltration", "complication"],
        "default_weight": 10.0,
        "summary": (
            "A security shift rotates early, an RFID badge reader logs an anomaly, a loud quadrotor sweeps the alley, or a "
            "bystander nearly spots the crew, demanding clever improvisation."
        ),
        "playbook": (
            "Introduce a tense stealth/infiltration wrinkle that rewards quick thinking, gadget use, or social bluffing "
            "before alarms sound."
        ),
        "suggested_tools": ["roll_satya_d20_check", "inspect_tactical_map", "whisper_to_player"],
    },
    "moral_or_faction_dilemma": {
        "slug": "moral_or_faction_dilemma",
        "title": "Competing Faction or Moral Dilemma",
        "pillars": ["politics", "factions", "dilemma", "social"],
        "default_weight": 10.0,
        "summary": (
            "Two rival factions or allies make competing, mutually exclusive demands of the players—helping one "
            "visibly costs standing or safety with the other."
        ),
        "playbook": (
            "Put two NPCs or faction interests in direct tension right now, forcing the players to choose who to back "
            "or attempt a risky compromise."
        ),
        "suggested_tools": ["lookup_npc_profile", "update_npc_state", "upsert_gm_memory"],
    },
    "resource_or_gear_windfall": {
        "slug": "resource_or_gear_windfall",
        "title": "Time-Sensitive Resource, Salvage, or Tactical Windfall",
        "pillars": ["loot", "salvage", "opportunity", "reward"],
        "default_weight": 5.0,
        "summary": (
            "A high-value opportunity appears—an unguarded supply cache, prototype equipment, black-market contact, "
            "or tactical vantage point—if the crew acts before the window closes."
        ),
        "playbook": (
            "Dangle a tempting, time-sensitive reward or tactical advantage that requires a bold detour or skill check to secure."
        ),
        "suggested_tools": ["roll_satya_d20_check", "upsert_gm_memory", "narrate_to_session"],
    },
    "downtime_campfire_moment": {
        "slug": "downtime_campfire_moment",
        "title": "Downtime / Campfire Character Spotlight",
        "pillars": ["bonding", "spotlight", "downtime", "roleplay"],
        "default_weight": 5.0,
        "summary": (
            "A brief quiet beat amidst tension where an ally tends to wounds/fatigue, shares a personal memory, "
            "or asks a character what they are fighting for."
        ),
        "playbook": (
            "Create a grounded, character-driven breathing space where an NPC invites personal reflection, camaraderie, "
            "or recovery before the next storm hits."
        ),
        "suggested_tools": ["lookup_character_sheet", "update_npc_state", "narrate_to_session"],
    },
}

_SESSION_SCENARIO_DIRECTORS: Final[SessionStore[dict[str, Any]]] = SessionStore()


def reset_session_scenario_director(session_id: str | None = None) -> None:
    """Clear in-memory Scenario Director state for `session_id` (or all sessions)."""
    _SESSION_SCENARIO_DIRECTORS.reset(session_id)


def default_event_weights() -> dict[str, float]:
    """Return a fresh copy of the default probability weights for all 12 TTRPG event sub-routines."""
    schema_weights = schema_default_record("ScenarioDirectorConfig").get("event_weights") or {}
    return {
        slug: float(schema_weights.get(slug, spec["default_weight"]))
        for slug, spec in SCENARIO_DIRECTOR_TASKS.items()
    }


def resolve_task_slug(raw_key: str) -> str | None:
    """Map either an exact task slug or a shorthand pillar keyword (e.g. `'combat'`, `'drama'`) to a canonical slug."""
    norm = raw_key.strip().lower().replace("-", "_").replace(" ", "_")
    if not norm:
        return None
    if norm in SCENARIO_DIRECTOR_TASKS:
        return norm
    # Common alias mappings
    alias_map = {
        "combat": "combat_encounter",
        "action": "combat_encounter",
        "intrigue": "mysterious_stranger",
        "stranger": "mysterious_stranger",
        "mystery": "mysterious_stranger",
        "npc": "new_npc_arrives",
        "new_npc": "new_npc_arrives",
        "drama": "dramatic_revelation",
        "dramatic": "dramatic_revelation",
        "twist": "dramatic_revelation",
        "thought_provoking": "thought_provoking_discussion",
        "thought_provoking_discussions": "thought_provoking_discussion",
        "philosophy": "thought_provoking_discussion",
        "clue": "discovery_or_clue",
        "investigation": "discovery_or_clue",
        "hazard": "environmental_hazard",
        "world_event_interruption": "environmental_hazard",
        "clock": "ticking_clock_escalation",
        "pacing": "ticking_clock_escalation",
        "heist": "heist_or_infiltration_complication",
        "stealth": "heist_or_infiltration_complication",
        "faction": "moral_or_faction_dilemma",
        "politics": "moral_or_faction_dilemma",
        "loot": "resource_or_gear_windfall",
        "windfall": "resource_or_gear_windfall",
        "downtime": "downtime_campfire_moment",
        "campfire": "downtime_campfire_moment",
    }
    if norm in alias_map:
        return alias_map[norm]
    for slug, spec in SCENARIO_DIRECTOR_TASKS.items():
        if norm in spec.get("pillars", []):
            return slug
    return None


def normalize_event_weights(
    raw_weights: dict[str, Any] | None = None,
    player_desires: list[str] | None = None,
) -> dict[str, float]:
    """Merge user-supplied `event_weights` and `player_desires` into a complete 12-task weight table (`>= 0.0`)."""
    weights = default_event_weights()
    if player_desires:
        # Boost tasks matching explicit player desires
        for desire in player_desires:
            matched = resolve_task_slug(str(desire))
            if matched:
                weights[matched] = max(weights.get(matched, 10.0) * 1.75, 25.0)
    if isinstance(raw_weights, dict):
        for k, v in raw_weights.items():
            matched = resolve_task_slug(str(k))
            if matched is not None:
                try:
                    weights[matched] = max(0.0, float(v))
                except (TypeError, ValueError):
                    pass
    return weights


def compute_normalized_probabilities(weights: dict[str, float]) -> dict[str, float]:
    """Convert non-negative task weights into a normalized probability distribution summing to `1.0`."""
    positive_total = sum(max(0.0, float(v)) for v in weights.values())
    if positive_total <= 0.0:
        return {k: 0.0 for k in SCENARIO_DIRECTOR_TASKS}
    return {
        k: round(max(0.0, float(weights.get(k, 0.0))) / positive_total, 4)
        for k in SCENARIO_DIRECTOR_TASKS
    }


def _load_starter_scenario_defaults() -> tuple[str, list[str], str]:
    from satya_ml.campaign_config import get_active_campaign_pack_name, get_pack_starter_scenario

    active_pack = get_active_campaign_pack_name()
    starter = get_pack_starter_scenario(active_pack)
    premise = str(starter.get("campaign_premise") or "")
    beats = [str(b) for b in (starter.get("planned_beats") or []) if str(b).strip()]
    return premise, beats, active_pack


def _normalize_flow_mode(raw: Any) -> str:
    norm = str(raw or "hybrid").strip().lower().replace("-", "_").replace(" ", "_")
    norm = _FLOW_MODE_ALIASES.get(norm, norm)
    return norm if norm in VALID_FLOW_MODES else "hybrid"


def _default_director_state() -> dict[str, Any]:
    cfg_defaults = schema_default_record("ScenarioDirectorConfig")
    weights = default_event_weights()
    starter_premise, starter_beats, active_pack = _load_starter_scenario_defaults()
    return {
        "flow_mode": str(cfg_defaults.get("flow_mode") or ScenarioFlowMode.HYBRID.value),
        "pacing_mode": str(
            cfg_defaults.get("pacing_mode") or BeatPacingMode.GAME_TIME_SUBJECTIVE.value
        ),
        "narrative_beat_target_minutes": float(
            cfg_defaults.get("narrative_beat_target_minutes") or 20.0
        ),
        "combat_beat_policy": str(
            cfg_defaults.get("combat_beat_policy") or CombatBeatPolicy.PAUSED.value
        ),
        "combat_beat_interval_sec": float(
            cfg_defaults.get("combat_beat_interval_sec") or 60.0
        ),
        "combat_sim_opponent_template": str(
            cfg_defaults.get("combat_sim_opponent_template") or "COMBAT_SOLDIER"
        ),
        "combat_sim_sector_preset": str(cfg_defaults.get("combat_sim_sector_preset") or ""),
        "campaign_premise": starter_premise,
        "player_desires": ["intrigue", "combat", "thought_provoking_discussions"],
        "planned_beats": starter_beats,
        "auto_seeded_starter": bool(starter_premise or starter_beats),
        "seeded_pack": active_pack,
        "event_weights": weights,
        "normalized_probabilities": compute_normalized_probabilities(weights),
        "beat_probability_per_turn": float(
            cfg_defaults.get("beat_probability_per_turn") or 0.35
        ),
        "probability_gate_active": False,
        "beat_interval_turns": int(cfg_defaults.get("beat_interval_turns") or 3),
        "turns_since_last_beat": 0,
        "elapsed_game_seconds": 0.0,
        "narrative_minutes_since_last_beat": 0.0,
        "combat_seconds_since_last_beat": 0.0,
        "last_observed_combat_tick": None,
        "in_world_clock_label": "",
        "last_pacing_readiness": "quiet",
        "completed_beats": [],
        "active_mandate": None,
    }


def get_session_scenario_director(session_id: str) -> dict[str, Any]:
    """Return the Scenario Director state dictionary for `session_id`, initializing defaults if absent."""
    from satya_ml.campaign_config import get_active_campaign_pack_name

    sid = session_id or "default"
    cur = _SESSION_SCENARIO_DIRECTORS.get(sid)
    if cur is None or (
        cur.get("auto_seeded_starter")
        and not cur.get("completed_beats")
        and cur.get("seeded_pack") != get_active_campaign_pack_name()
    ):
        _SESSION_SCENARIO_DIRECTORS[sid] = _default_director_state()
    return dict(_SESSION_SCENARIO_DIRECTORS[sid])


def set_session_scenario_director(session_id: str, state: dict[str, Any]) -> dict[str, Any]:
    """Update and return the Scenario Director state for `session_id`."""
    sid = session_id or "default"
    current = _SESSION_SCENARIO_DIRECTORS.get(sid) or _default_director_state()
    merged = {**current, **state}
    merged["flow_mode"] = _normalize_flow_mode(merged.get("flow_mode", "hybrid"))

    if "pacing_mode" in state and state["pacing_mode"] is not None:
        pm = str(state["pacing_mode"]).strip().lower()
        merged["pacing_mode"] = pm if pm in VALID_PACING_MODES else "game_time_subjective"
    elif (
        ("beat_interval_turns" in state or "beat_probability_per_turn" in state)
        and "narrative_beat_target_minutes" not in state
        and "combat_beat_policy" not in state
        and "combat_beat_interval_sec" not in state
        and "pacing_mode" not in state
    ):
        merged["pacing_mode"] = "turn_count"
    else:
        pm = str(merged.get("pacing_mode", "game_time_subjective")).strip().lower()
        merged["pacing_mode"] = pm if pm in VALID_PACING_MODES else "game_time_subjective"

    cb_policy = str(merged.get("combat_beat_policy", "paused")).strip().lower()
    merged["combat_beat_policy"] = (
        cb_policy if cb_policy in VALID_COMBAT_BEAT_POLICIES else "paused"
    )
    merged["narrative_beat_target_minutes"] = max(
        5.0, min(240.0, float(merged.get("narrative_beat_target_minutes", 20.0) or 20.0))
    )
    merged["combat_beat_interval_sec"] = max(
        10.0, min(600.0, float(merged.get("combat_beat_interval_sec", 60.0) or 60.0))
    )
    merged["beat_interval_turns"] = max(1, int(merged.get("beat_interval_turns", 3)))
    merged["beat_probability_per_turn"] = max(
        0.0, min(1.0, float(merged.get("beat_probability_per_turn", 0.35)))
    )
    merged["probability_gate_active"] = bool(merged.get("probability_gate_active", False))
    merged["elapsed_game_seconds"] = max(0.0, float(merged.get("elapsed_game_seconds", 0.0) or 0.0))
    merged["narrative_minutes_since_last_beat"] = max(
        0.0, float(merged.get("narrative_minutes_since_last_beat", 0.0) or 0.0)
    )
    merged["combat_seconds_since_last_beat"] = max(
        0.0, float(merged.get("combat_seconds_since_last_beat", 0.0) or 0.0)
    )
    weights = normalize_event_weights(
        merged.get("event_weights"),
        merged.get("player_desires"),
    )
    merged["event_weights"] = weights
    merged["normalized_probabilities"] = compute_normalized_probabilities(weights)
    _SESSION_SCENARIO_DIRECTORS[sid] = merged
    return dict(merged)


def sync_scenario_director_from_memories(
    session_id: str,
    memories: list[dict[str, Any]] | None,
) -> dict[str, Any]:
    """Hydrate the Scenario Director state from a pinned `mem-scenario-director` note in the GM Memory Vault."""
    if not memories:
        return get_session_scenario_director(session_id)
    for m in memories:
        if not isinstance(m, dict):
            continue
        mid = str(m.get("memory_id", ""))
        title = str(m.get("title", ""))
        if (
            mid == "mem-scenario-director"
            or mid.startswith("mem-scenario-director-")
            or title == "Scenario Director & Campaign Pacing Guide"
        ):
            content = str(m.get("content", "")).strip()
            if content.startswith("{"):
                try:
                    parsed = json.loads(content)
                    if isinstance(parsed, dict):
                        return set_session_scenario_director(session_id, parsed)
                except Exception:
                    pass
    return get_session_scenario_director(session_id)


def estimate_narrative_minutes_for_turn(content: str) -> float:
    """Estimate in-game narrative minutes elapsed during a roleplay turn from explicit time cues or action scope."""
    text = str(content or "").strip()
    if not text:
        return 1.5
    explicit_minutes = 0.0
    for pattern, mult in _TIME_EXPR_PATTERNS:
        for match in pattern.finditer(text):
            try:
                explicit_minutes = max(explicit_minutes, float(match.group(1)) * mult)
            except (TypeError, ValueError):
                pass
    if explicit_minutes > 0.0:
        return max(1.0, min(720.0, explicit_minutes))
    low = text.lower()
    for phrases, mins in _PHRASE_MINUTES:
        if any(phrase in low for phrase in phrases):
            return mins
    return 1.5 if len(text) < 120 else 3.0


def compute_pacing_readiness(dir_state: dict[str, Any], *, combat_active: bool) -> str:
    """Classify subjective pacing readiness (`disabled`, `combat_paused`, `quiet`, `simmering`, `ready`, `overdue`)."""
    flow_mode = _normalize_flow_mode(dir_state.get("flow_mode", "hybrid"))
    if flow_mode in DIRECTOR_DISABLED_FLOW_MODES:
        return "disabled"
    if combat_active:
        policy = str(dir_state.get("combat_beat_policy", "paused")).lower()
        if policy != "strict_game_time":
            return "combat_paused"
        interval_sec = max(10.0, float(dir_state.get("combat_beat_interval_sec", 60.0) or 60.0))
        elapsed_sec = float(dir_state.get("combat_seconds_since_last_beat", 0.0) or 0.0)
        ratio = elapsed_sec / interval_sec
        if ratio < 0.5:
            return "quiet"
        if ratio < 1.0:
            return "simmering"
        if ratio < 1.5:
            return "ready"
        return "overdue"
    target_min = max(5.0, float(dir_state.get("narrative_beat_target_minutes", 20.0) or 20.0))
    elapsed_min = float(dir_state.get("narrative_minutes_since_last_beat", 0.0) or 0.0)
    ratio = elapsed_min / target_min
    if ratio < 0.5:
        return "quiet"
    if ratio < 1.0:
        return "simmering"
    if ratio < 2.0:
        return "ready"
    return "overdue"


def record_turn_game_time(
    session_id: str,
    *,
    combat_active: bool,
    current_tick: int | None = None,
    trigger_content: str = "",
) -> dict[str, Any]:
    """Advance the session's strict combat clock (`0.25s/tick`) or narrative game-time clock for the turn."""
    state = get_session_scenario_director(session_id)
    elapsed_total = float(state.get("elapsed_game_seconds", 0.0) or 0.0)
    narrative_mins = float(state.get("narrative_minutes_since_last_beat", 0.0) or 0.0)
    combat_secs = float(state.get("combat_seconds_since_last_beat", 0.0) or 0.0)
    prev_tick = state.get("last_observed_combat_tick")

    if combat_active:
        tick_val = max(0, int(current_tick)) if current_tick is not None else None
        if tick_val is not None and isinstance(prev_tick, int) and tick_val > prev_tick:
            delta_sec = (tick_val - prev_tick) * SECONDS_PER_TICK
            elapsed_total += delta_sec
            combat_secs += delta_sec
        last_tick = tick_val
    else:
        delta_mins = estimate_narrative_minutes_for_turn(trigger_content)
        elapsed_total += delta_mins * 60.0
        narrative_mins += delta_mins
        last_tick = None

    updated = set_session_scenario_director(
        session_id,
        {
            "elapsed_game_seconds": round(elapsed_total, 2),
            "narrative_minutes_since_last_beat": round(narrative_mins, 2),
            "combat_seconds_since_last_beat": round(combat_secs, 2),
            "last_observed_combat_tick": last_tick,
        },
    )
    readiness = compute_pacing_readiness(updated, combat_active=combat_active)
    updated = set_session_scenario_director(session_id, {"last_pacing_readiness": readiness})
    return updated


def _match_task_for_planned_beat(beat_text: str, weights: dict[str, float]) -> str:
    """Infer the best matching task sub-routine for an authored `planned_beat` string."""
    lower = beat_text.lower()
    keyword_map = [
        (["ambush", "attack", "combat", "enforcer", "firefight", "breach", "sentry"], "combat_encounter"),
        (["stranger", "informant", "encrypted", "intercept", "whisper", "shadow"], "mysterious_stranger"),
        (["arrive", "enters", "joins", "envoy", "doctor", "captain"], "new_npc_arrives"),
        (["betray", "reveal", "twist", "secret", "identity"], "dramatic_revelation"),
        (["ethic", "moral", "philosophy", "question", "conscience", "psyche"], "thought_provoking_discussion"),
        (["clue", "evidence", "dossier", "trace", "beacon", "signal", "lab"], "discovery_or_clue"),
        (["hazard", "radiation", "depressur", "airlock", "vent", "collapse", "outage"], "environmental_hazard"),
        (["clock", "countdown", "lockdown", "reinforce", "undock"], "ticking_clock_escalation"),
        (["patrol", "camera", "biometric", "stealth", "heist", "alarm"], "heist_or_infiltration_complication"),
        (["faction", "syndicate", "ultimatum", "rival"], "moral_or_faction_dilemma"),
        (["cache", "salvage", "prototype", "supply", "loot"], "resource_or_gear_windfall"),
        (["rest", "campfire", "downtime", "medical", "bond"], "downtime_campfire_moment"),
    ]
    for keywords, slug in keyword_map:
        if any(kw in lower for kw in keywords) and weights.get(slug, 1.0) > 0.0:
            return slug
    # Fallback to highest-weighted enabled task
    best_slug = max(
        SCENARIO_DIRECTOR_TASKS.keys(),
        key=lambda s: float(weights.get(s, 0.0)),
    )
    return best_slug


_HOOK_CATEGORY_TO_DIRECTOR_SLUGS: dict[str, tuple[str, ...]] = {
    "IDENTITY_PSYCHE": ("thought_provoking_discussion", "moral_or_faction_dilemma", "dramatic_revelation"),
    "SKILL_SPOTLIGHT": ("discovery_or_clue", "heist_or_infiltration_complication"),
    "CREDENTIAL_ACCESS": ("heist_or_infiltration_complication", "mysterious_stranger"),
    "OPERATIONAL_HEAT": ("ticking_clock_escalation", "combat_encounter", "heist_or_infiltration_complication"),
    "LIFEPATH_DEBT": ("mysterious_stranger", "dramatic_revelation", "moral_or_faction_dilemma"),
    "CONDITION_STRAIN": ("downtime_campfire_moment", "environmental_hazard"),
    "PARTY_FRICTION": ("moral_or_faction_dilemma", "thought_provoking_discussion"),
    "FACTION_WEDGE": ("moral_or_faction_dilemma", "ticking_clock_escalation", "dramatic_revelation"),
    "HOBBY_CONTACT": ("mysterious_stranger", "thought_provoking_discussion", "downtime_campfire_moment"),
    "FORMATIVE_ANCHOR": ("dramatic_revelation", "moral_or_faction_dilemma", "downtime_campfire_moment"),
}


def _collect_hook_and_manifest_context(
    party_hooks: dict[str, Any] | None,
    narrative_manifest: dict[str, Any] | None,
    world_ledger: dict[str, Any] | None = None,
) -> tuple[set[str], dict[str, dict[str, Any]], dict[str, Any] | None, str, str]:
    """Derive boosted director slugs, per-slug top hooks, tactical zone/exit context, and world-heat summary."""
    boosted_slugs: set[str] = set()
    best_hook_for_slug: dict[str, dict[str, Any]] = {}
    top_hook: dict[str, Any] | None = None

    if isinstance(party_hooks, dict):
        hooks = sorted(
            [dict(h) for h in (party_hooks.get("hooks") or []) if isinstance(h, dict)],
            key=lambda h: float(h.get("salience", 0.0)),
            reverse=True,
        )
        if hooks:
            top_hook = hooks[0]
        for h in hooks:
            cat = str(h.get("category") or "").strip().upper()
            mapped_slugs = list(_HOOK_CATEGORY_TO_DIRECTOR_SLUGS.get(cat, ()))
            for extra in h.get("recommended_director_slugs") or []:
                slug = resolve_task_slug(str(extra))
                if slug:
                    mapped_slugs.append(slug)
            for slug in mapped_slugs:
                boosted_slugs.add(slug)
                best_hook_for_slug.setdefault(slug, h)

        entanglements = sorted(
            [dict(e) for e in (party_hooks.get("party_entanglements") or []) if isinstance(e, dict)],
            key=lambda e: float(e.get("salience", 0.0)),
            reverse=True,
        )
        for ent in entanglements:
            boosted_slugs.add("moral_or_faction_dilemma")
            boosted_slugs.add("thought_provoking_discussion")
            pseudo_card = {
                "category": "PARTY_FRICTION",
                "title": str(ent.get("title") or "Party Friction"),
                "setup": str(ent.get("shared_scene_prompt") or ""),
                "emotional_stake": str(ent.get("tension_axis") or "Competing party values"),
                "salience": float(ent.get("salience", 0.75)),
            }
            best_hook_for_slug.setdefault("moral_or_faction_dilemma", pseudo_card)
            if top_hook is None or float(pseudo_card["salience"]) > float(top_hook.get("salience", 0.0)):
                top_hook = pseudo_card

    manifest_summary = ""
    if isinstance(narrative_manifest, dict) and narrative_manifest:
        zones = [z for z in (narrative_manifest.get("zones") or []) if isinstance(z, dict)]
        exits = [e for e in (narrative_manifest.get("cardinal_exits") or []) if isinstance(e, dict)]
        if len(zones) >= 2:
            boosted_slugs.add("discovery_or_clue")
            boosted_slugs.add("heist_or_infiltration_complication")
        zone_labels = [str(z.get("label") or z.get("category") or "").strip() for z in zones[:4]]
        zone_labels = [z for z in zone_labels if z]
        exit_labels = [
            f"{e.get('direction')}: {e.get('preview_label')}"
            for e in exits[:4]
            if e.get("direction") and e.get("preview_label")
        ]
        parts: list[str] = []
        if zone_labels:
            parts.append(f"Zones: {', '.join(zone_labels)}")
        if exit_labels:
            parts.append(f"Exits: {', '.join(exit_labels)}")
        if not parts and narrative_manifest.get("concise_brief"):
            parts.append(str(narrative_manifest["concise_brief"])[:280])
        manifest_summary = " | ".join(parts)

    world_summary = ""
    if isinstance(world_ledger, dict) and world_ledger:
        heat = int(world_ledger.get("operational_heat", 0) or 0)
        tier_code = str(world_ledger.get("heat_tier_code") or "UNNOTICED")
        econ = str(world_ledger.get("active_economic_tier") or "MiddleClass")
        if heat >= 3:
            boosted_slugs.add("ticking_clock_escalation")
            boosted_slugs.add("heist_or_infiltration_complication")
            boosted_slugs.add("combat_encounter")
        urgent_clocks: list[str] = []
        for clk in world_ledger.get("faction_clocks") or []:
            if not isinstance(clk, dict):
                continue
            prog = int(clk.get("progress", 0) or 0)
            segs = max(1, int(clk.get("segments", 6) or 6))
            if prog >= max(1, segs - 1):
                boosted_slugs.add("ticking_clock_escalation")
                boosted_slugs.add("moral_or_faction_dilemma")
            urgent_clocks.append(f"{clk.get('faction_id')} {prog}/{segs}")
        clocks_str = f" | Clocks: {', '.join(urgent_clocks[:4])}" if urgent_clocks else ""
        world_summary = f"Heat {heat}/10 ({tier_code}, {econ}){clocks_str}"

    return boosted_slugs, best_hook_for_slug, top_hook, manifest_summary, world_summary


def _choose_director_task(
    state: dict[str, Any],
    *,
    task_slug: str = "auto",
    rng_seed: int | None = None,
    party_hooks: dict[str, Any] | None = None,
    narrative_manifest: dict[str, Any] | None = None,
    world_ledger: dict[str, Any] | None = None,
    allowed_slugs: tuple[str, ...] | None = None,
) -> tuple[str, str, str | None, dict[str, Any] | None, str, str]:
    flow_mode = _normalize_flow_mode(state.get("flow_mode", "hybrid"))
    weights: dict[str, float] = dict(state.get("event_weights") or default_event_weights())
    planned_beats: list[str] = list(state.get("planned_beats") or [])
    completed: list[dict[str, Any]] = list(state.get("completed_beats") or [])
    completed_plot_texts = {
        str(b.get("planned_beat_text")) for b in completed if b.get("planned_beat_text")
    }
    remaining_planned = [b for b in planned_beats if b not in completed_plot_texts]
    last_task = str(completed[-1].get("task_slug", "")) if completed else ""

    boosted_slugs, best_hook_for_slug, top_hook, manifest_summary, world_summary = _collect_hook_and_manifest_context(
        party_hooks,
        narrative_manifest,
        world_ledger,
    )

    allowed_set = set(allowed_slugs) if allowed_slugs is not None else None
    explicit = resolve_task_slug(task_slug) if task_slug and task_slug.lower() != "auto" else None
    planned_beat_used: str | None = None
    beat_source = "weighted_probability"

    if explicit is not None and (allowed_set is None or explicit in allowed_set):
        chosen_slug = explicit
        beat_source = "explicit_override"
    elif (
        allowed_set is None
        and remaining_planned
        and (
            flow_mode == "scenario_driven"
            or (flow_mode == "hybrid" and len(completed) % 2 == 0)
        )
    ):
        planned_beat_used = remaining_planned[0]
        chosen_slug = _match_task_for_planned_beat(planned_beat_used, weights)
        beat_source = "planned_plot_milestone"
    else:
        positive_items = [
            (slug, float(w))
            for slug, w in weights.items()
            if slug in SCENARIO_DIRECTOR_TASKS
            and float(w) > 0.0
            and (allowed_set is None or slug in allowed_set)
        ]
        if not positive_items:
            chosen_slug = (
                next((s for s in (allowed_slugs or ()) if s in SCENARIO_DIRECTOR_TASKS), "ticking_clock_escalation")
            )
        elif len(positive_items) == 1:
            chosen_slug = positive_items[0][0]
        else:
            adjusted: list[tuple[str, float]] = []
            for slug, w in positive_items:
                adj_w = w * 0.25 if slug == last_task else w
                if slug in boosted_slugs:
                    adj_w *= 1.25
                adjusted.append((slug, adj_w))
            total_w = sum(w for _, w in adjusted)
            rng = random.Random(rng_seed) if rng_seed is not None else random
            pick = rng.random() * total_w
            acc = 0.0
            chosen_slug = adjusted[-1][0]
            for slug, w in adjusted:
                acc += w
                if pick <= acc:
                    chosen_slug = slug
                    break

    matched_hook = best_hook_for_slug.get(chosen_slug) or top_hook
    return chosen_slug, beat_source, planned_beat_used, matched_hook, manifest_summary, world_summary


def preview_scenario_beat_candidates(
    session_id: str,
    *,
    party_hooks: dict[str, Any] | None = None,
    narrative_manifest: dict[str, Any] | None = None,
    world_ledger: dict[str, Any] | None = None,
    allowed_slugs: tuple[str, ...] | None = None,
    limit: int = 2,
) -> list[dict[str, Any]]:
    """Return 1-2 non-mutating weighted candidate beats for a subjective pacing advisory."""
    state = get_session_scenario_director(session_id)
    weights = dict(state.get("event_weights") or default_event_weights())
    allowed_set = set(allowed_slugs) if allowed_slugs is not None else None
    planned_beats: list[str] = list(state.get("planned_beats") or [])
    completed: list[dict[str, Any]] = list(state.get("completed_beats") or [])
    completed_plot = {str(b.get("planned_beat_text")) for b in completed if b.get("planned_beat_text")}
    remaining_planned = [b for b in planned_beats if b not in completed_plot]

    candidates: list[dict[str, Any]] = []
    seen_slugs: set[str] = set()

    if allowed_set is None and remaining_planned and state.get("flow_mode") in {"hybrid", "scenario_driven"}:
        plot_text = remaining_planned[0]
        plot_slug = _match_task_for_planned_beat(plot_text, weights)
        spec = SCENARIO_DIRECTOR_TASKS[plot_slug]
        candidates.append(
            {
                "task_slug": plot_slug,
                "title": spec["title"],
                "summary": f"Plot milestone: \"{plot_text}\" ({spec['summary']})",
                "source": "planned_plot_milestone",
            }
        )
        seen_slugs.add(plot_slug)

    boosted_slugs, best_hook_for_slug, _, _, _ = _collect_hook_and_manifest_context(
        party_hooks, narrative_manifest, world_ledger
    )
    ranked = sorted(
        [
            (
                slug,
                float(w) * (1.25 if slug in boosted_slugs else 1.0),
            )
            for slug, w in weights.items()
            if slug in SCENARIO_DIRECTOR_TASKS
            and float(w) > 0.0
            and slug not in seen_slugs
            and (allowed_set is None or slug in allowed_set)
        ],
        key=lambda item: item[1],
        reverse=True,
    )
    for slug, _ in ranked:
        if len(candidates) >= max(1, limit):
            break
        spec = SCENARIO_DIRECTOR_TASKS[slug]
        hook = best_hook_for_slug.get(slug)
        hook_note = f" [Hook: {hook.get('title')}]" if isinstance(hook, dict) and hook.get("title") else ""
        candidates.append(
            {
                "task_slug": slug,
                "title": spec["title"],
                "summary": f"{spec['summary']}{hook_note}",
                "source": "weighted_dial",
            }
        )
        seen_slugs.add(slug)
    return candidates


def format_game_clock_index_line(dir_state: dict[str, Any], combat_active: bool) -> str:
    """Return a compact game-time summary line for `[GM Vault & Session Index]`."""
    elapsed_sec = float(dir_state.get("elapsed_game_seconds", 0.0) or 0.0)
    clock_lbl = str(dir_state.get("in_world_clock_label") or "").strip()
    prefix = f"{clock_lbl} · " if clock_lbl else ""
    if combat_active:
        c_sec = float(dir_state.get("combat_seconds_since_last_beat", 0.0) or 0.0)
        policy = str(dir_state.get("combat_beat_policy", "paused"))
        return f"Game Clock: {prefix}Combat Strict Time ({c_sec:.1f}s since last beat, policy={policy})"
    n_min = float(dir_state.get("narrative_minutes_since_last_beat", 0.0) or 0.0)
    target = float(dir_state.get("narrative_beat_target_minutes", 20.0) or 20.0)
    readiness = str(dir_state.get("last_pacing_readiness") or "quiet")
    total_mins = int(round(elapsed_sec / 60.0))
    return (
        f"Game Clock: {prefix}{total_mins}m total elapsed · "
        f"{n_min:.1f}m/{target:.0f}m narrative since last beat ({readiness})"
    )


def build_subjective_pacing_advisory(
    dir_state: dict[str, Any],
    candidates: list[dict[str, Any]],
    *,
    combat_active: bool = False,
) -> str:
    """Build a non-railroading subjective pacing advisory prompt block for the AI GM."""
    readiness = str(dir_state.get("last_pacing_readiness") or "ready").upper()
    premise = str(dir_state.get("campaign_premise") or "").strip()
    premise_line = f"\n- Campaign Premise: {premise}" if premise else ""
    cand_lines = "\n".join(
        f"  - `{c['task_slug']}` ({c['title']}): {c['summary']}" for c in candidates
    )
    if not cand_lines:
        cand_lines = "  - `ticking_clock_escalation` (Off-screen faction movement or clock pressure)"
    if combat_active:
        c_sec = float(dir_state.get("combat_seconds_since_last_beat", 0.0) or 0.0)
        interval_sec = float(dir_state.get("combat_beat_interval_sec", 60.0) or 60.0)
        return (
            f"[SCENARIO DIRECTOR COMBAT ESCALATION ADVISORY — readiness={readiness} | "
            f"{c_sec:.1f}s / {interval_sec:.0f}s strict combat time since last beat]{premise_line}\n"
            f"- Combat-Appropriate Candidates:\n{cand_lines}\n"
            "- Subjective Pacing Guidance: Only introduce a tactical complication (reinforcements, hazard, clock tick) "
            "if it organically elevates the current firefight. If you land one, call `trigger_scenario_beat(task_slug=...)` "
            "or `advance_game_clock(mark_beat_landed=True)`."
        )
    n_min = float(dir_state.get("narrative_minutes_since_last_beat", 0.0) or 0.0)
    target = float(dir_state.get("narrative_beat_target_minutes", 20.0) or 20.0)
    return (
        f"[SCENARIO DIRECTOR SUBJECTIVE PACING ADVISORY — readiness={readiness} | "
        f"~{n_min:.1f}m / ~{target:.0f}m narrative game time since last beat]{premise_line}\n"
        f"- Weighted Candidate Beats:\n{cand_lines}\n"
        "- Subjective Pacing Guidance: Beats are NOT locked to chat turn counts. Use your judgment as GM: "
        "if the scene has reached a natural lull, transition, or dramatic hinge, weave in one of the candidates above "
        "(or call `trigger_scenario_beat(task_slug=...)` / `advance_game_clock(mark_beat_landed=True)` to reset the beat clock). "
        "If active player dialogue or tense investigation is still unfolding, hold the beat for a better moment."
    )


def build_combat_simulator_system_prompt(flow_mode: str) -> str:
    """Return the dedicated Action Mode referee/adversary system prompt for Melee or Ranged Combat Simulator."""
    is_ranged = flow_mode == "ranged_combat_sim"
    mode_label = "RANGED FIREFIGHT COMBAT SIMULATOR" if is_ranged else "MELEE COMBAT SIMULATOR"
    focus_rules = (
        "Enforce ballistic range bands, line-of-sight, cover `Delta_ext` (`+2` Light, `+4` Medium, `+6` Heavy), "
        "suppression / `CUF` Shock checks, recoil/reload ticks, and 13-zone ballistic trauma & bleeding."
        if is_ranged
        else "Enforce Combat Posture (`Aggressive` / `Neutral` / `Defensive` / `Disengaging`), "
        "Standing + Ground Measure (`OutOfMeasure`, `OuterEdge`, `Pocket`, `Clinch`, `GroundNeutral`, `GroundAdvantage`, `GroundDominant`), "
        "Effective Reach (`HGT` + `KIN` + Weapon), Openings (*Suki*), Commitment Exposure, and Reflex Counter / Stop-Hit windows."
    )
    return (
        f"[COMBAT SIMULATOR MODE ACTIVE — {mode_label}]\n"
        "You are operating strictly as a Satya Tactical Combat Referee & Hostile Adversary.\n"
        "- Story beats, Scenario Director interruptions, and off-topic campaign lore are DISABLED.\n"
        "- Run every exchange in Count-Up Tick Action Mode (`1 Tick = 0.25s`, `1 Window = 20 Ticks = 5.0s`), "
        "always displaying `> **[ACTION MODE · Window W · Tick T (X.Xs)]**` with combatant ticks, map coordinates, and `T/C/F` pool options.\n"
        f"- {focus_rules}\n"
        "- Resolve every player and hostile attack with authoritative `roll_satya_d20_check` / `resolve_melee_exchange_and_sync` / "
        "`evaluate_ballistic_shot_on_map` and `advance_combat_tracker` tool calls—never invent dice results."
    )


def build_combat_simulator_opening_directive(flow_mode: str, hud_block: str) -> str:
    """Return the opening tactical briefing directive for Melee or Ranged Combat Simulator."""
    mode_label = (
        "Ranged Firefight Combat Simulator"
        if flow_mode == "ranged_combat_sim"
        else "Melee Combat Simulator"
    )
    return (
        f"[COMBAT SIMULATOR OPENING BRIEFING — {mode_label}]\n"
        f"{hud_block}\n"
        "- Present the arena terrain, cover/measure geometry, and hostile adversary cleanly in Markdown.\n"
        "- Do NOT introduce unrelated plot twists or story hooks. Prompt the player directly for their first Action Mode declaration "
        "(Posture/Technique + `Tempo / Control / Force` split, or a roll from `#ttrpg-drawer`)."
    )


def select_next_scenario_beat(
    session_id: str,
    task_slug: str = "auto",
    custom_context: str = "",
    rng_seed: int | None = None,
    party_hooks: dict[str, Any] | None = None,
    narrative_manifest: dict[str, Any] | None = None,
    world_ledger: dict[str, Any] | None = None,
    allowed_slugs: tuple[str, ...] | None = None,
) -> dict[str, Any]:
    """Select the next Scenario Director beat according to `flow_mode`, `planned_beats`, `event_weights`, PC hooks, sector layout, and world heat/clocks.

    - In `"scenario_driven"` mode, prioritizes unconsumed `planned_beats` adapted to player actions without railroading.
    - In `"free_form"` mode, samples purely from the player/GM's `event_weights` probability dials (`w_i > 0`).
    - In `"hybrid"` mode, alternates between unconsumed `planned_beats` and weighted probability sampling.
    """
    state = get_session_scenario_director(session_id)
    flow_mode = _normalize_flow_mode(state.get("flow_mode", "hybrid"))
    completed: list[dict[str, Any]] = list(state.get("completed_beats") or [])
    chosen_slug, beat_source, planned_beat_used, matched_hook, manifest_summary, world_summary = _choose_director_task(
        state,
        task_slug=task_slug,
        rng_seed=rng_seed,
        party_hooks=party_hooks,
        narrative_manifest=narrative_manifest,
        world_ledger=world_ledger,
        allowed_slugs=allowed_slugs,
    )

    spec = SCENARIO_DIRECTOR_TASKS[chosen_slug]
    matched_hook_title = str(matched_hook.get("title") or "").strip() if isinstance(matched_hook, dict) else ""
    premise = str(state.get("campaign_premise") or "").strip()
    anti_railroad_note = (
        "ANTI-RAILROADING RULE: Do NOT invalidate player choices or force them down a predetermined track. "
        "React to what the player just did or said, and adapt HOW and WHERE this event manifests so it collides "
        "organically with their current location and trajectory."
    )
    plot_line = (
        f"\n- Overarching Plot Milestone to Adapt: \"{planned_beat_used}\""
        if planned_beat_used
        else ""
    )
    premise_line = f"\n- Campaign Premise: {premise}" if premise else ""
    custom_line = f"\n- Additional Director Context: {custom_context.strip()}" if custom_context.strip() else ""
    hook_line = ""
    if isinstance(matched_hook, dict) and matched_hook_title:
        hook_line = (
            f"\n- Active PC Motivational Hook to Pull: [{matched_hook.get('category', 'HOOK')}] "
            f"{matched_hook_title} — {str(matched_hook.get('setup') or '').strip()} "
            f"(Stake: {str(matched_hook.get('emotional_stake') or '').strip()})"
        )
    sector_line = (
        f"\n- Tactical Sector Affordances: {manifest_summary}"
        if manifest_summary
        else ""
    )
    world_line = (
        f"\n- World Clocks & Heat: {world_summary}"
        if world_summary
        else ""
    )
    awakened_line = ""
    try:
        from satya_ml.campaign_config import get_active_campaign_pack_name

        if get_active_campaign_pack_name() == "awakened":
            from satya_ml.ai_gm.awakened_systems import format_awakened_systems_for_prompt

            awk_digest = format_awakened_systems_for_prompt(session_id or "default")
            if awk_digest:
                awakened_line = f"\n- Awakened Conspiracy Horizon & Polycrisis Strain: {awk_digest}"
    except Exception:
        pass

    mandate_text = (
        f"[SCENARIO DIRECTOR MANDATE — {spec['title'].upper()} (`{chosen_slug}` | mode=`{flow_mode}` | source=`{beat_source}`)]"
        f"{premise_line}{plot_line}{custom_line}{hook_line}{sector_line}{world_line}{awakened_line}\n"
        f"- World Beat Objective: {spec['summary']}\n"
        f"- Director Playbook: {spec['playbook']}\n"
        f"- Suggested Tools: {', '.join(spec['suggested_tools'])}\n"
        f"- {anti_railroad_note}\n"
        f"- Format your narration in rich Markdown (`**bold**`, `*italics*`, `> ` blockquotes for intercepts/alerts, and `- ` bulleted action hooks)."
    )

    beat_record = {
        "task_slug": chosen_slug,
        "title": spec["title"],
        "flow_mode": flow_mode,
        "beat_source": beat_source,
        "planned_beat_text": planned_beat_used,
        "custom_context": custom_context.strip(),
        "matched_hook_title": matched_hook_title or None,
        "suggested_tools": list(spec["suggested_tools"]),
        "mandate_text": mandate_text,
    }
    completed.append(beat_record)
    state["completed_beats"] = completed
    state["turns_since_last_beat"] = 0
    state["narrative_minutes_since_last_beat"] = 0.0
    state["combat_seconds_since_last_beat"] = 0.0
    state["last_pacing_readiness"] = "quiet"
    state["active_mandate"] = beat_record
    _SESSION_SCENARIO_DIRECTORS[session_id or "default"] = state
    return beat_record


@satya_gm_tool(pack="world_and_director", tier="TIER_2_RULESET_ENGINE")
def configure_scenario_director(
    session_id: str,
    campaign_premise: str = "",
    flow_mode: str = "hybrid",
    player_desires: list[str] | None = None,
    planned_beats: list[str] | None = None,
    event_weights: dict[str, float] | None = None,
    beat_probability_per_turn: float | None = None,
    beat_interval_turns: int | None = None,
    pacing_mode: str | None = None,
    narrative_beat_target_minutes: float | None = None,
    combat_beat_policy: str | None = None,
    combat_beat_interval_sec: float | None = None,
    seed_pack_starter: bool = False,
) -> dict[str, Any]:
    """Configure the session's Scenario Director (`flow_mode`, `pacing_mode`, game-time targets, `campaign_premise`, `planned_beats`, and `event_weights`).

    - `flow_mode`: `"hybrid"`, `"scenario_driven"`, `"free_form"`, `"disabled"`, `"melee_combat_sim"`, or `"ranged_combat_sim"`.
    - `pacing_mode`: `"game_time_subjective"` (recommended) or `"turn_count"`.
    - `combat_beat_policy`: `"paused"` (default during combat) or `"strict_game_time"`.
    """
    current = get_session_scenario_director(session_id)
    starter_premise = ""
    starter_beats: list[str] = []
    if seed_pack_starter:
        from satya_ml.campaign_config import get_pack_starter_scenario

        starter = get_pack_starter_scenario()
        starter_premise = str(starter.get("campaign_premise") or "")
        starter_beats = list(starter.get("planned_beats") or [])

    base_weights = (
        dict(current.get("event_weights") or default_event_weights())
        if event_weights is None and player_desires is None
        else default_event_weights()
    )
    if isinstance(event_weights, dict):
        for k, v in event_weights.items():
            slug = resolve_task_slug(str(k))
            if slug is not None:
                try:
                    base_weights[slug] = max(0.0, float(v))
                except (TypeError, ValueError):
                    pass
    prob_gate_active = beat_probability_per_turn is not None
    effective_prob = 0.35 if beat_probability_per_turn is None else float(beat_probability_per_turn)
    custom_premise_only = bool(campaign_premise.strip()) and not seed_pack_starter and planned_beats is None
    resolved_premise = campaign_premise or starter_premise or current.get("campaign_premise", "")
    if planned_beats is not None:
        resolved_beats = list(planned_beats)
    elif seed_pack_starter and starter_beats:
        resolved_beats = list(starter_beats)
    elif custom_premise_only:
        resolved_beats = []
    else:
        resolved_beats = list(current.get("planned_beats", []))
    auto_seeded = (
        False
        if (custom_premise_only or seed_pack_starter or planned_beats is not None)
        else bool(current.get("auto_seeded_starter", False))
    )
    payload: dict[str, Any] = {
        "flow_mode": flow_mode,
        "campaign_premise": resolved_premise,
        "player_desires": player_desires if player_desires is not None else current.get("player_desires", []),
        "planned_beats": resolved_beats,
        "auto_seeded_starter": auto_seeded,
        "event_weights": base_weights,
        "probability_gate_active": prob_gate_active,
    }
    if beat_probability_per_turn is not None:
        payload["beat_probability_per_turn"] = effective_prob
    if beat_interval_turns is not None:
        payload["beat_interval_turns"] = int(beat_interval_turns)
    if pacing_mode is not None:
        payload["pacing_mode"] = pacing_mode
    if narrative_beat_target_minutes is not None:
        payload["narrative_beat_target_minutes"] = float(narrative_beat_target_minutes)
    if combat_beat_policy is not None:
        payload["combat_beat_policy"] = combat_beat_policy
    if combat_beat_interval_sec is not None:
        payload["combat_beat_interval_sec"] = float(combat_beat_interval_sec)

    updated = set_session_scenario_director(session_id, payload)
    return {
        "status": "configured",
        "session_id": session_id,
        "flow_mode": updated["flow_mode"],
        "pacing_mode": updated["pacing_mode"],
        "narrative_beat_target_minutes": updated["narrative_beat_target_minutes"],
        "combat_beat_policy": updated["combat_beat_policy"],
        "combat_beat_interval_sec": updated["combat_beat_interval_sec"],
        "campaign_premise": updated["campaign_premise"],
        "planned_beats": updated["planned_beats"],
        "beat_probability_per_turn": updated["beat_probability_per_turn"],
        "beat_interval_turns": updated["beat_interval_turns"],
        "event_weights": updated["event_weights"],
        "normalized_probabilities": updated["normalized_probabilities"],
    }


@satya_gm_tool(pack="world_and_director", tier="TIER_2_RULESET_ENGINE")
def advance_game_clock(
    session_id: str,
    delta_minutes: float = 0.0,
    clock_label: str = "",
    mark_beat_landed: bool = False,
    beat_summary: str = "",
) -> dict[str, Any]:
    """Advance narrative game time (`delta_minutes`), update `clock_label`, or mark a subjective beat landed to reset the beat clock."""
    state = get_session_scenario_director(session_id)
    mins_added = max(0.0, float(delta_minutes or 0.0))
    elapsed_sec = float(state.get("elapsed_game_seconds", 0.0) or 0.0) + mins_added * 60.0
    narrative_mins = float(state.get("narrative_minutes_since_last_beat", 0.0) or 0.0) + mins_added
    updates: dict[str, Any] = {
        "elapsed_game_seconds": round(elapsed_sec, 2),
        "narrative_minutes_since_last_beat": round(narrative_mins, 2),
    }
    if clock_label.strip():
        updates["in_world_clock_label"] = clock_label.strip()
    if mark_beat_landed:
        completed = list(state.get("completed_beats") or [])
        completed.append(
            {
                "task_slug": "subjective_gm_beat",
                "title": beat_summary.strip() or "Subjective Narrative Beat",
                "flow_mode": state.get("flow_mode", "hybrid"),
                "beat_source": "subjective_gm_discretion",
                "planned_beat_text": None,
                "custom_context": beat_summary.strip(),
            }
        )
        updates.update(
            {
                "completed_beats": completed,
                "turns_since_last_beat": 0,
                "narrative_minutes_since_last_beat": 0.0,
                "combat_seconds_since_last_beat": 0.0,
                "last_pacing_readiness": "quiet",
                "active_mandate": None,
            }
        )
    updated = set_session_scenario_director(session_id, updates)
    readiness = compute_pacing_readiness(updated, combat_active=False)
    updated = set_session_scenario_director(session_id, {"last_pacing_readiness": readiness})
    return {
        "status": "updated",
        "session_id": session_id,
        "elapsed_game_seconds": updated["elapsed_game_seconds"],
        "narrative_minutes_since_last_beat": updated["narrative_minutes_since_last_beat"],
        "in_world_clock_label": updated["in_world_clock_label"],
        "last_pacing_readiness": updated["last_pacing_readiness"],
        "mark_beat_landed": bool(mark_beat_landed),
    }


@satya_gm_tool(pack="world_and_director", tier="TIER_2_RULESET_ENGINE")
def trigger_scenario_beat(
    session_id: str,
    task_slug: str = "auto",
    custom_context: str = "",
) -> dict[str, Any]:
    """Immediately select and trigger a proactive Scenario Director beat (`task_slug="auto"` or one of the 12 TTRPG event sub-routines) to drive the scenario forward."""
    beat = select_next_scenario_beat(
        session_id=session_id,
        task_slug=task_slug,
        custom_context=custom_context,
    )
    return {
        "status": "triggered",
        "session_id": session_id,
        **beat,
    }
