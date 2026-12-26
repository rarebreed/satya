"""Shared in-memory per-session state stores and normalization helpers for Satya AI GM."""

from __future__ import annotations

from typing import Any, Final

from satya_py import get_campaign_default_gm_docs
from satya_py.enums import CombatStance, normalize_combat_stance

from satya_ml.ai_gm.tool_spec import SessionStore, run_session_reset_hooks
from satya_ml.campaign_config import get_active_campaign_pack_name, get_pack_starter_npcs

_SESSION_NPCS: Final[SessionStore[dict[str, dict[str, Any]]]] = SessionStore()
_SESSION_MODES: Final[SessionStore[str]] = SessionStore()
_SESSION_HUMAN_GMS: Final[SessionStore[str | None]] = SessionStore()
_SESSION_GM_DOCS: Final[SessionStore[list[dict[str, Any]]]] = SessionStore()
_SESSION_GM_MEMORIES: Final[SessionStore[list[dict[str, Any]]]] = SessionStore()
_SESSION_CHARACTERS: Final[SessionStore[list[dict[str, Any]]]] = SessionStore()
_SESSION_COMBAT_TRACKER: Final[SessionStore[dict[str, Any]]] = SessionStore()
_SESSION_NPC_PACKS: Final[SessionStore[str]] = SessionStore()
_SESSION_PERSISTED_NPCS: Final[SessionStore[list[dict[str, Any]]]] = SessionStore()


def set_session_operating_mode(
    session_id: str,
    mode: str,
    human_gm_user_id: str | None = None,
) -> None:
    """Record the operating mode ('autonomous', 'co_pilot', or 'solo_co_gm') and optional human GM ID."""
    _SESSION_MODES[session_id] = mode
    if human_gm_user_id is None:
        _SESSION_HUMAN_GMS.pop(session_id, None)
    else:
        _SESSION_HUMAN_GMS[session_id] = human_gm_user_id


def get_session_operating_mode(session_id: str) -> str:
    """Return the operating mode ('autonomous', 'co_pilot', or 'solo_co_gm') for a session."""
    return _SESSION_MODES.get(session_id, "autonomous")


def get_session_human_gm(session_id: str) -> str | None:
    """Return the human GM user_id for a co-pilot session, if known."""
    return _SESSION_HUMAN_GMS.get(session_id)


def set_session_gm_docs(session_id: str, docs: list[dict[str, Any]]) -> None:
    """Cache the sanitized `GM_ONLY` documents synced from `GET /api/gm/sessions/:id/context`."""
    _SESSION_GM_DOCS[session_id] = list(docs)


def get_session_gm_docs(
    session_id: str,
    include_campaign_defaults: bool = True,
) -> list[dict[str, Any]]:
    """Return cached `GM_ONLY` documents for `session_id`, appending built-in campaign briefs."""
    docs = list(_SESSION_GM_DOCS.get(session_id, []))
    if not include_campaign_defaults:
        return docs
    seen_ids = {str(d.get("doc_id") or "") for d in docs}
    for default_doc in get_campaign_default_gm_docs(get_active_campaign_pack_name()):
        did = str(default_doc.get("doc_id") or "")
        if did and did not in seen_ids:
            docs.append(dict(default_doc))
            seen_ids.add(did)
    return docs


def set_session_gm_memories(session_id: str, memories: list[dict[str, Any]]) -> None:
    """Cache the persistent `GmMemoryNoteRecord` entries synced from `GET /api/gm/sessions/:id/context`."""
    _SESSION_GM_MEMORIES[session_id] = list(memories)


def get_session_gm_memories(session_id: str) -> list[dict[str, Any]]:
    """Return cached persistent `GmMemoryNoteRecord` entries for `session_id`."""
    return list(_SESSION_GM_MEMORIES.get(session_id, []))


def set_session_characters(session_id: str, characters: list[dict[str, Any]]) -> None:
    """Cache the bound `CharacterSheetRecord` entries synced from `GET /api/gm/sessions/:id/context`."""
    _SESSION_CHARACTERS[session_id] = list(characters)


def get_session_characters(session_id: str) -> list[dict[str, Any]]:
    """Return cached bound `CharacterSheetRecord` entries for `session_id`."""
    return list(_SESSION_CHARACTERS.get(session_id, []))


def set_session_combat_tracker(session_id: str, tracker: dict[str, Any]) -> None:
    """Cache the `CombatTrackerState` synced from `GET /api/gm/sessions/:id/context`."""
    _SESSION_COMBAT_TRACKER[session_id] = dict(tracker)


def get_session_combat_tracker(session_id: str) -> dict[str, Any]:
    """Return cached `CombatTrackerState` for `session_id`, initializing a default Window 1 / Tick 1 state if absent."""
    if session_id not in _SESSION_COMBAT_TRACKER:
        _SESSION_COMBAT_TRACKER[session_id] = {
            "session_id": session_id,
            "combat_active": False,
            "round": 1,
            "tick": 1,
            "combatants": [],
            "updated_at_us": 0,
        }
    return dict(_SESSION_COMBAT_TRACKER[session_id])


def reset_session_npcs(session_id: str | None = None) -> None:
    """Clear cached NPC state, session caches, maps, and all registered GM session state for `session_id` (or all)."""
    run_session_reset_hooks(session_id)


reset_session_gm_state = reset_session_npcs


def get_persisted_session_npcs(session_id: str) -> list[dict[str, Any]] | None:
    """Return the most recent signaling-persisted NPC roster for `session_id`, or `None` if signaling has not been queried."""
    if session_id not in _SESSION_PERSISTED_NPCS:
        return None
    return [dict(item) for item in _SESSION_PERSISTED_NPCS[session_id]]


def _upsert_persisted_session_npc(session_id: str, norm_entry: dict[str, Any]) -> None:
    """Insert or update `norm_entry` in `_SESSION_PERSISTED_NPCS[session_id]`, deduplicating by ID and name."""
    nid = str(norm_entry.get("npc_id") or "").strip().lower()
    name_low = str(norm_entry.get("name") or "").strip().lower()
    existing = list(_SESSION_PERSISTED_NPCS.get(session_id, []))
    filtered = [
        item
        for item in existing
        if str(item.get("npc_id") or "").strip().lower() != nid
        and (not name_low or str(item.get("name") or "").strip().lower() != name_low)
    ]
    _SESSION_PERSISTED_NPCS[session_id] = [dict(norm_entry), *filtered]


def _ensure_session_npcs_initialized(session_id: str) -> dict[str, dict[str, Any]]:
    active_pack = get_active_campaign_pack_name()
    if session_id not in _SESSION_NPCS or _SESSION_NPC_PACKS.get(session_id) != active_pack:
        _SESSION_NPCS[session_id] = get_pack_starter_npcs()
        _SESSION_NPC_PACKS[session_id] = active_pack
    return _SESSION_NPCS[session_id]


def _normalize_remote_npc_entry(entry: dict[str, Any]) -> dict[str, Any]:
    """Convert a signaling `SessionNpcEntry` wire object into the flat AI GM NPC profile shape."""
    cid = str(entry.get("character_id") or entry.get("npc_id") or "").strip().lower()
    gm_char = entry.get("gm_character") if isinstance(entry.get("gm_character"), dict) else {}
    return {
        "npc_id": cid,
        "name": str(entry.get("character_name") or entry.get("name") or cid),
        "archetype": str(entry.get("callsign_or_role") or entry.get("archetype") or "NPC"),
        "faction": str(entry.get("faction_id") or entry.get("faction") or "Independent"),
        "faction_id": entry.get("faction_id") or gm_char.get("faction_id"),
        "faction_archetype": entry.get("faction_archetype") or gm_char.get("faction_archetype"),
        "disposition": str(entry.get("disposition") or "wary"),
        "public_summary": str(entry.get("public_summary") or ""),
        "apparent_condition": str(entry.get("apparent_condition") or "Healthy & Alert"),
        "notes": str(entry.get("public_summary") or ""),
        "secrets": [str(entry["gm_secret_dossier"])] if entry.get("gm_secret_dossier") else [],
        "psyche_summary": list(entry.get("psyche_summary") or []),
        "top_skills": list(entry.get("top_skills") or []),
        "skills": dict(gm_char.get("skills") or {}),
        "attribute_tns": dict(gm_char.get("attribute_tns") or {}),
        "combat_stance": normalize_combat_stance(
            gm_char.get("combat_stance"),
            default=CombatStance.STABILITY,
        ).value,
        "morale_state": str(entry.get("morale_state") or gm_char.get("morale_state") or "steady").lower(),
        "fatigue": int(gm_char.get("fatigue_level", 0) or 0),
        "wound_shock": int(gm_char.get("wound_shock_index", 0) or 0),
        "immediate_agenda": entry.get("immediate_agenda"),
        "core_drive": entry.get("core_drive"),
        "dual_psyche_wedge_hint": entry.get("dual_psyche_wedge_hint"),
        "social_combat_wedge_hint": entry.get("social_combat_wedge_hint") or entry.get("dual_psyche_wedge_hint"),
    }
