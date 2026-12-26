"""NPC roster management, procedural NPC generation, and campaign starter loading for `ai_gm`."""

from __future__ import annotations

import logging
from pathlib import Path
import re
from typing import Any
import urllib.parse
import uuid

from satya_py import campaign as _campaign
from satya_py.enums import CombatStance, normalize_combat_stance

from satya_ml.ai_gm.rules_and_memory_tools import upsert_gm_memory
from satya_ml.ai_gm.session_stores import (
    _SESSION_NPCS,
    _SESSION_PERSISTED_NPCS,
    _ensure_session_npcs_initialized,
    _normalize_remote_npc_entry,
    _upsert_persisted_session_npc,
    get_persisted_session_npcs,
    get_session_characters,
    set_session_characters,
)
from satya_ml.ai_gm.social_and_clocks import compute_faction_standing_social_leverage
from satya_ml.ai_gm.tool_spec import satya_gm_tool
from satya_ml.campaign_config import get_active_campaign_pack_name, get_pack_starter_npcs
from satya_ml.signaling_client import signaling_client_kwargs

logger = logging.getLogger("satya_ml.ai_gm.tools")


def _tools_facade() -> Any:
    """Resolve `satya_ml.ai_gm.tools` dynamically so tests monkeypatching `tools._*` apply seamlessly."""
    from satya_ml.ai_gm import tools

    return tools


def load_all_npc_profiles(repo_root: Path | None = None) -> dict[str, dict[str, Any]]:
    """Load canonical starter NPCs for the active campaign pack (`config/campaign.toml` + `data/npcs/*.toml`)."""
    del repo_root  # campaign_config resolves repo root and active pack TOMLs
    return get_pack_starter_npcs()


def get_session_npcs(session_id: str) -> dict[str, dict[str, Any]]:
    """Return the mutable NPC state dictionary for `session_id`, non-destructively merging signaling state."""
    npcs = _ensure_session_npcs_initialized(session_id)
    facade = _tools_facade()
    base = facade._signaling_base_url()
    if base:
        encoded_sid = urllib.parse.quote(session_id, safe="")
        data = facade._http_get_json(f"{base}/api/gm/sessions/{encoded_sid}/npcs", timeout=1.5)
        if isinstance(data, dict):
            starter_ids = set(load_all_npc_profiles())
            prev_persisted_ids = {
                str(item.get("npc_id") or "").strip().lower()
                for item in _SESSION_PERSISTED_NPCS.get(session_id, [])
                if isinstance(item, dict) and item.get("npc_id")
            }
            remote_list: list[dict[str, Any]] = []
            remote_ids: set[str] = set()
            for raw_entry in data.get("npcs") or []:
                if isinstance(raw_entry, dict) and raw_entry.get("character_id"):
                    norm = _normalize_remote_npc_entry(raw_entry)
                    nid = norm["npc_id"]
                    remote_ids.add(nid)
                    remote_list.append(norm)
                    existing = npcs.get(nid)
                    if existing is not None:
                        has_gm_char = isinstance(raw_entry.get("gm_character"), dict) and bool(
                            raw_entry.get("gm_character")
                        )
                        if not has_gm_char:
                            for k in (
                                "skills",
                                "attribute_tns",
                                "combat_stance",
                                "fatigue",
                                "wound_shock",
                                "morale_state",
                                "spoofing_secops",
                            ):
                                if k in existing:
                                    norm[k] = existing[k]
                        if not raw_entry.get("disposition") and existing.get("disposition"):
                            norm["disposition"] = existing["disposition"]
                        if not raw_entry.get("gm_secret_dossier") and existing.get("secrets"):
                            norm["secrets"] = list(existing["secrets"])
                        npcs[nid] = {**existing, **norm}
                    else:
                        npcs[nid] = norm
            for stale_id in prev_persisted_ids - remote_ids:
                if stale_id not in starter_ids:
                    npcs.pop(stale_id, None)
            _SESSION_PERSISTED_NPCS[session_id] = remote_list
    return npcs


def _compact_npc_summary(profile: dict[str, Any], fallback_id: str) -> dict[str, Any]:
    return {
        "npc_id": str(profile.get("npc_id") or fallback_id),
        "name": str(profile.get("name") or fallback_id),
        "archetype": str(profile.get("archetype") or "NPC"),
        "faction": str(profile.get("faction") or "Independent"),
        "disposition": str(profile.get("disposition") or "wary"),
        "apparent_condition": str(profile.get("apparent_condition") or "Healthy & Alert"),
    }


@satya_gm_tool(pack="core", tier="TIER_2_RULESET_ENGINE", ooc_readonly=True)
def lookup_npc_profile(npc_id: str = "all", session_id: str = "default") -> dict[str, Any]:
    """Read an NPC's Satya d20 profile, attribute TNs, skills, psyche, agenda, combat stance, and secrets.

    Pass a specific NPC name/ID, or pass `"all"` / `"list"` / `""` to list all active persisted Session NPCs
    alongside available campaign starter contacts.
    """
    npcs = get_session_npcs(session_id)
    persisted = get_persisted_session_npcs(session_id) or []
    persisted_ids = {
        str(entry.get("npc_id") or "").strip().lower()
        for entry in persisted
        if entry.get("npc_id")
    }
    starter_ids = set(load_all_npc_profiles())

    def _annotate_profile(cid: str, profile: dict[str, Any]) -> dict[str, Any]:
        cid_low = cid.strip().lower()
        in_session = cid_low in persisted_ids
        is_starter = cid_low in starter_ids
        annotated = {
            **profile,
            "in_session_npc_list": in_session,
            "is_campaign_starter": is_starter,
        }
        if is_starter and not in_session:
            annotated["load_hint"] = (
                f"Not yet persisted in Session NPC List; call load_campaign_npc(npc_id_or_name='{cid}') "
                "to load this starter NPC into the session."
            )
        return annotated

    key = npc_id.strip().lower()
    if key in {"", "*", "all", "list"}:
        starter_entries = [
            _compact_npc_summary(profile, cid)
            for cid, profile in npcs.items()
            if cid.strip().lower() not in persisted_ids
        ]
        return {
            "session_npcs": [_compact_npc_summary(p, str(p.get("npc_id") or "")) for p in persisted],
            "session_npc_count": len(persisted),
            "starter_pack_npcs": starter_entries,
            "note": (
                "Only `session_npcs` are persisted in the Tabletop Notebook `NPC List`. "
                "Call `load_campaign_npc` to load a listed `starter_pack_npcs` contact into the session, "
                "or `generate_npc_from_description` to create a brand-new NPC."
            ),
        }
    if key in npcs:
        return _annotate_profile(key, npcs[key])
    for candidate_id, profile in npcs.items():
        if key in candidate_id.lower() or key in str(profile.get("name", "")).lower():
            return _annotate_profile(candidate_id, profile)
    return {
        "error": f"NPC '{npc_id}' not found",
        "available_npcs": sorted(npcs.keys()),
    }


@satya_gm_tool(pack="core", tier="TIER_2_RULESET_ENGINE")
def update_npc_state(
    npc_id: str,
    fatigue_delta: int = 0,
    wound_shock_delta: int = 0,
    combat_stance: str | None = None,
    disposition: str | None = None,
    immediate_agenda: str | None = None,
    session_id: str = "default",
) -> dict[str, Any]:
    """Update an NPC's fatigue, wound shock, combat stance, disposition, or agenda and persist to signaling when online."""
    npcs = get_session_npcs(session_id)
    key = npc_id.strip().lower()
    target_key = key if key in npcs else None
    if target_key is None:
        for candidate_id, profile in npcs.items():
            if key in candidate_id.lower() or key in str(profile.get("name", "")).lower():
                target_key = candidate_id
                break
    if target_key is None:
        return {"error": f"NPC '{npc_id}' not found", "available_npcs": sorted(npcs.keys())}

    npc = dict(npcs[target_key])
    npc["fatigue"] = max(0, int(npc.get("fatigue", 0)) + int(fatigue_delta))
    npc["wound_shock"] = max(0, int(npc.get("wound_shock", 0)) + int(wound_shock_delta))
    if combat_stance is not None:
        npc["combat_stance"] = normalize_combat_stance(
            combat_stance,
            default=CombatStance.STABILITY,
        ).value
    if disposition is not None:
        npc["disposition"] = disposition
    if immediate_agenda is not None:
        npc["immediate_agenda"] = immediate_agenda
    npcs[target_key] = npc

    facade = _tools_facade()
    base = facade._signaling_base_url()
    if base:
        patch_body: dict[str, Any] = {}
        if disposition is not None:
            patch_body["disposition"] = disposition
        if immediate_agenda is not None:
            patch_body["immediate_agenda"] = immediate_agenda
        if fatigue_delta or wound_shock_delta or combat_stance is not None:
            patch_body["apparent_condition"] = (
                f"{npc.get('disposition', 'steady')} · Fat {npc['fatigue']}/Shock {npc['wound_shock']}"
            )
        if patch_body:
            encoded_sid = urllib.parse.quote(session_id, safe="")
            encoded_key = urllib.parse.quote(target_key, safe="")
            url = f"{base}/api/gm/sessions/{encoded_sid}/npcs/{encoded_key}"
            try:
                with facade.httpx.Client(**signaling_client_kwargs(url, 1.5)) as client:
                    client.patch(
                        url,
                        headers=facade._gm_headers(),
                        json=patch_body,
                    )
            except Exception:
                pass
    return npc


@satya_gm_tool(pack="social_and_psyche", tier="TIER_2_RULESET_ENGINE")
def generate_npc_from_description(
    description: str,
    template: str = "AUTO",
    name_override: str | None = None,
    career_terms: int = 2,
    gm_secret_notes: str | None = None,
    is_persistent: bool = True,
    session_id: str = "default",
) -> dict[str, Any]:
    """Roll up a complete Satya NPC (32 Characteristics including 9 bipolar Psyche traits `EGO, SLF, OPN, BLG, EXT, CNF, AGG, TRS, CPS`, 5-Stage Lifepath, Skills, Faction Tags, and Motivational Profile) from a short description and/or template: generic (`AUTO`, `MEDICAL_DOCTOR`, `COMBAT_SOLDIER`, `DETECTIVE_INVESTIGATOR`, `SYNDICATE_ENFORCER`, `STEM_ENGINEER`, `INTELLIGENCE_OPERATIVE`, `BLUE_COLLAR_TECH`, `FRONTIER_RANGER`) or one of the 16 Awakened Faction Sub-Archetypes (`SATYANG_MANJUSRI`, `SATYANG_AVALOKITESVARA`, `SATYANG_KSITIGARBHA`, `SATYANG_VAJRAPANI`, `SATYANG_BLUE_LOTUS`, `BIG_TECH_EXECUTIVE_HAWK`, `BIG_TECH_CONFLICTED_RESEARCHER`, `BIG_TECH_CORPORATE_SECOPS`, `HUMANITAS_DISPLACED_POPULIST`, `HUMANITAS_APOCALYPTIC_VANGUARD`, `DAISE_CONTAINMENT_INSPECTOR`, `GOV_BLACK_BUDGET_HANDLER`, `ROGUE_AI_SLIME_MOLD_SWARM`, `ROGUE_AI_AWAKENED_MIND`, `PLUTONOMY_CITADEL_OLIGARCH`, `PLUTONOMY_CONSCIENCE_PATRON`)."""
    clean_name = (
        name_override.strip()
        if isinstance(name_override, str) and name_override.strip()
        else None
    )
    payload = {
        "prompt": description,
        "name_override": clean_name,
        "template": template,
        "career_terms": max(1, min(4, int(career_terms))),
        "seed": 0,
        "gm_secret_notes": gm_secret_notes,
        "is_persistent": bool(is_persistent),
        "campaign_tag": session_id,
    }
    facade = _tools_facade()
    base = facade._signaling_base_url()
    remote_res: dict[str, Any] | None = None
    if base:
        encoded_sid = urllib.parse.quote(session_id, safe="")
        remote_res = facade._http_post_json(
            f"{base}/api/gm/sessions/{encoded_sid}/npcs/generate",
            payload,
            timeout=5.0,
        )
    if remote_res is not None and isinstance(remote_res.get("npc"), dict):
        npc_entry = dict(remote_res["npc"])
        norm = _normalize_remote_npc_entry(npc_entry)
        _ensure_session_npcs_initialized(session_id)[norm["npc_id"]] = norm
        _upsert_persisted_session_npc(session_id, norm)
        gm_char = npc_entry.get("gm_character")
        if isinstance(gm_char, dict):
            chars = get_session_characters(session_id)
            chars = [c for c in chars if c.get("character_id") != gm_char.get("character_id")]
            chars.append(gm_char)
            set_session_characters(session_id, chars)
        return {**remote_res, "persisted_to_signaling": True}

    if base:
        logger.warning(
            "[generate_npc_from_description] Failed to persist NPC to signaling (%s) for session='%s'; falling back to local AI GM memory only (will not appear in Notebook NPC List).",
            base,
            session_id,
        )

    gen_res = _campaign.generate_npc_profile(
        description,
        template,
        clean_name,
        max(1, min(4, int(career_terms))),
        42,
        get_active_campaign_pack_name(),
    )
    ch = dict(gen_res.get("character") or {})
    motiv = dict(gen_res.get("motivation") or {})
    dossier = str(gen_res.get("gm_secret_dossier") or "")
    if gm_secret_notes and gm_secret_notes.strip():
        dossier = f"{dossier}\nGM Secret Notes: {gm_secret_notes.strip()}".strip()
        ch["notes"] = dossier
    cid = str(ch.get("character_id") or f"npc-{uuid.uuid4().hex[:8]}")
    cname = str(ch.get("character_name") or clean_name or "Generated Contact")
    crole = str(ch.get("callsign_or_role") or "Specialist")
    npc_entry = {
        "character_id": cid,
        "character_name": cname,
        "callsign_or_role": crole,
        "faction_id": ch.get("faction_id"),
        "faction_archetype": ch.get("faction_archetype"),
        "age_years": int(ch.get("age_years", 34)),
        "public_summary": str(gen_res.get("public_summary") or ""),
        "apparent_condition": "Healthy & Alert",
        "is_persistent": bool(is_persistent),
        "gm_character": ch,
        "psyche_summary": [
            f"{p.get('code')} {p.get('score')} ({p.get('descriptor')})"
            for p in (gen_res.get("psyche_traits") or [])
        ],
        "top_skills": [
            f"{item[0]} — {item[1]} (N={item[2]})"
            for item in (gen_res.get("top_skills") or [])
            if isinstance(item, (list, tuple)) and len(item) >= 3
        ],
        "gm_secret_dossier": dossier,
        "disposition": (
            "hostile"
            if int(compute_faction_standing_social_leverage(session_id, ch).get("party_standing", 0)) <= -2
            else (
                "receptive"
                if int(compute_faction_standing_social_leverage(session_id, ch).get("party_standing", 0)) >= 2
                else "wary"
            )
        ),
        "morale_state": "steady",
        "immediate_agenda": motiv.get("immediate_agenda"),
        "core_drive": motiv.get("core_drive"),
        "dual_psyche_wedge_hint": motiv.get("dual_psyche_wedge"),
        "social_combat_wedge_hint": motiv.get("dual_psyche_wedge"),
        "awakened_social_origin_hook": gen_res.get("awakened_social_origin_hook"),
    }
    _ensure_session_npcs_initialized(session_id)[cid.lower()] = _normalize_remote_npc_entry(npc_entry)
    if ch:
        chars = get_session_characters(session_id)
        chars = [c for c in chars if c.get("character_id") != ch.get("character_id")]
        chars.append(ch)
        set_session_characters(session_id, chars)

    gm_mem = None
    if is_persistent:
        gm_mem = upsert_gm_memory.invoke(
            {
                "title": f"NPC: {cname} ({crole})",
                "content": dossier,
                "category": "NPC_SECRET",
                "is_pinned": True,
                "is_persistent": True,
                "session_id": session_id,
            }
        )

    out: dict[str, Any] = {
        "npc": npc_entry,
        "motivation": motiv,
        "gm_memory": gm_mem,
        "offline_fallback": True,
        "persisted_to_signaling": False,
        "engine_backed": True,
    }
    if base:
        out["warning"] = (
            "Signaling persistence failed; NPC exists only in local AI GM memory "
            "and will not appear in the Tabletop Notebook NPC List."
        )
    return out


def get_available_campaign_starter_npcs(session_id: str) -> list[dict[str, str]]:
    """Return active-pack starter NPCs not yet persisted in the session's `NPC List`."""
    starters = load_all_npc_profiles()
    persisted = get_persisted_session_npcs(session_id) or []
    persisted_ids = {
        str(item.get("npc_id") or "").strip().lower()
        for item in persisted
        if isinstance(item, dict) and item.get("npc_id")
    }
    persisted_names = {
        str(item.get("name") or "").strip().lower()
        for item in persisted
        if isinstance(item, dict) and item.get("name")
    }
    available: list[dict[str, str]] = []
    for starter_id, profile in starters.items():
        sid_low = starter_id.strip().lower()
        name_val = str(profile.get("name") or starter_id).strip()
        if sid_low in persisted_ids or name_val.lower() in persisted_names:
            continue
        available.append(
            {
                "npc_id": starter_id,
                "name": name_val,
                "archetype": str(profile.get("archetype") or "NPC"),
                "faction": str(profile.get("faction") or "Independent"),
            }
        )
    return available


def _resolve_starter_npc_match(
    needle: str, starters: dict[str, dict[str, Any]]
) -> tuple[str, dict[str, Any]] | None:
    raw = needle.strip().lower()
    if not raw:
        return None
    try:
        from satya_py.campaign import find_starter_npc_entry

        found = find_starter_npc_entry(needle, is_gm=True)
        if found is not None:
            cid = str(found.get("character_id") or "").strip().lower()
            if cid in starters:
                return cid, starters[cid]
    except (ValueError, KeyError):
        pass
    slug = re.sub(r"[^a-z0-9]+", "_", raw).strip("_")
    for candidate_id, profile in starters.items():
        cid_low = candidate_id.strip().lower()
        if raw == cid_low or (slug and slug == cid_low):
            return candidate_id, profile
    for candidate_id, profile in starters.items():
        name_low = str(profile.get("name") or "").strip().lower()
        if raw == name_low:
            return candidate_id, profile
    tokens = [tok for tok in re.split(r"[^a-z0-9]+", raw) if tok]
    for candidate_id, profile in starters.items():
        hay = f"{candidate_id} {profile.get('name', '')} {profile.get('archetype', '')}".lower()
        if raw in hay or (tokens and all(tok in hay for tok in tokens)):
            return candidate_id, profile
    return None


def _build_offline_starter_npc_entry(
    starter_id: str,
    profile: dict[str, Any],
    is_persistent: bool,
) -> dict[str, Any]:
    try:
        from satya_py.campaign import find_starter_npc_entry

        entry = dict(find_starter_npc_entry(starter_id, is_gm=True))
        entry["is_persistent"] = bool(is_persistent)
        return entry
    except (ValueError, KeyError):
        pass
    secrets = [str(s) for s in (profile.get("secrets") or []) if s]
    dossier = (
        "\n".join(secrets)
        if secrets
        else str(profile.get("notes") or profile.get("public_summary") or "")
    )
    cname = str(profile.get("name") or starter_id)
    crole = str(profile.get("archetype") or "NPC")
    gm_char = {
        "character_id": starter_id,
        "character_name": cname,
        "callsign_or_role": crole,
        "faction_id": profile.get("faction_id"),
        "faction_archetype": profile.get("faction_archetype"),
        "age_years": int(profile.get("age_years", 34) or 34),
        "attribute_tns": dict(profile.get("attribute_tns") or {}),
        "skills": dict(profile.get("skills") or {}),
        "combat_stance": normalize_combat_stance(
            profile.get("combat_stance"),
            default=CombatStance.STABILITY,
        ).value,
        "morale_state": str(profile.get("morale_state") or "steady").lower(),
        "fatigue_level": int(profile.get("fatigue", 0) or 0),
        "wound_shock_index": int(profile.get("wound_shock", 0) or 0),
        "notes": str(profile.get("notes") or ""),
    }
    return {
        "character_id": starter_id,
        "character_name": cname,
        "callsign_or_role": crole,
        "faction_id": profile.get("faction_id"),
        "faction_archetype": profile.get("faction_archetype"),
        "age_years": gm_char["age_years"],
        "public_summary": str(profile.get("public_summary") or profile.get("notes") or ""),
        "apparent_condition": str(profile.get("apparent_condition") or "Healthy & Alert"),
        "is_persistent": bool(is_persistent),
        "gm_character": gm_char,
        "psyche_summary": list(profile.get("psyche_summary") or []),
        "top_skills": [
            f"{k} (N={v})"
            for k, v in sorted(
                (profile.get("skills") or {}).items(),
                key=lambda kv: -int(kv[1]),
            )[:4]
        ],
        "gm_secret_dossier": dossier,
        "disposition": str(profile.get("disposition") or "wary"),
        "morale_state": str(profile.get("morale_state") or "steady").lower(),
        "immediate_agenda": profile.get("immediate_agenda"),
        "core_drive": profile.get("core_drive"),
        "dual_psyche_wedge_hint": profile.get("dual_psyche_wedge_hint"),
        "social_combat_wedge_hint": profile.get("dual_psyche_wedge_hint"),
        "is_campaign_starter": True,
    }


@satya_gm_tool(pack="core", tier="TIER_3_LORE_PROVIDER")
def load_campaign_npc(
    npc_id_or_name: str,
    is_persistent: bool = True,
    session_id: str = "default",
) -> dict[str, Any]:
    """Load an official campaign starter NPC (e.g. `dr_bandajara`, `alex_wen`, `satyang_sister_lin`) into this session's persisted NPC List & Vault."""
    needle = str(npc_id_or_name or "").strip()
    if not needle:
        return {
            "error": "npc_id_or_name is required.",
            "available_starter_npcs": get_available_campaign_starter_npcs(session_id),
        }

    starters = load_all_npc_profiles()
    match = _resolve_starter_npc_match(needle, starters)
    target_id = match[0] if match is not None else needle

    facade = _tools_facade()
    base = facade._signaling_base_url()
    remote_res: dict[str, Any] | None = None
    if base:
        encoded_sid = urllib.parse.quote(session_id, safe="")
        payload = {
            "npc_id": target_id,
            "is_persistent": bool(is_persistent),
            "campaign_tag": session_id,
        }
        remote_res = facade._http_post_json(
            f"{base}/api/gm/sessions/{encoded_sid}/npcs/load-starter",
            payload,
            timeout=3.5,
        )

    pack_name = get_active_campaign_pack_name()
    if remote_res is not None and isinstance(remote_res.get("npc"), dict):
        npc_entry = dict(remote_res["npc"])
        norm = _normalize_remote_npc_entry(npc_entry)
        _ensure_session_npcs_initialized(session_id)[norm["npc_id"]] = norm
        _upsert_persisted_session_npc(session_id, norm)
        gm_char = npc_entry.get("gm_character")
        if isinstance(gm_char, dict):
            chars = get_session_characters(session_id)
            chars = [c for c in chars if c.get("character_id") != gm_char.get("character_id")]
            chars.append(gm_char)
            set_session_characters(session_id, chars)
        return {
            **remote_res,
            "persisted_to_signaling": True,
            "campaign_pack": pack_name,
        }

    if match is None:
        return {
            "error": f"Campaign starter NPC '{needle}' not found in active pack '{pack_name}'.",
            "available_starter_npcs": get_available_campaign_starter_npcs(session_id),
        }

    starter_id, profile = match
    npc_entry = _build_offline_starter_npc_entry(starter_id, profile, is_persistent)
    norm = _normalize_remote_npc_entry(npc_entry)
    _ensure_session_npcs_initialized(session_id)[norm["npc_id"]] = norm
    _upsert_persisted_session_npc(session_id, norm)
    gm_char = npc_entry.get("gm_character")
    if isinstance(gm_char, dict):
        chars = get_session_characters(session_id)
        chars = [c for c in chars if c.get("character_id") != gm_char.get("character_id")]
        chars.append(gm_char)
        set_session_characters(session_id, chars)

    out: dict[str, Any] = {
        "npc": npc_entry,
        "gm_memory": None,
        "offline_fallback": True,
        "persisted_to_signaling": False,
        "campaign_pack": pack_name,
    }
    if base:
        out["warning"] = (
            "Signaling persistence failed; starter NPC loaded into local AI GM memory only "
            "and may not appear in the Tabletop Notebook NPC List until signaling reconnects."
        )
    return out


from satya_ml.session_store import register_session_npc_provider as _register_session_npc_provider

_register_session_npc_provider(get_session_npcs)
