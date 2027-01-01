"""Tests for Rust-canonical character loadout digests, categorized skill lookups,
core/combat rules primers, and built-in Awakened setting GM docs."""

from __future__ import annotations

from typing import Any

from langchain_core.messages import AIMessage, HumanMessage, SystemMessage

from satya_py import (
    build_character_equipment_digest,
    build_character_status_digest,
    build_character_summary_digest,
    format_character_compact_index_line,
    get_action_mode_combat_primer,
    get_campaign_default_gm_docs,
    get_campaign_player_setting_guardrails,
    get_core_rules_cheatsheet,
    query_character_skills_digest,
)
from satya_ml.ai_gm.graph import build_ai_gm_graph
from satya_ml.ai_player.graph import build_ai_player_graph
from satya_ml.ai_gm.tools import (
    get_session_gm_docs,
    lookup_character_sheet,
    read_gm_documents,
    roll_satya_d20_check,
    set_session_characters,
    set_session_combat_tracker,
    set_session_gm_docs,
)
from satya_ml.campaign_config import set_campaign_pack_override


def _sample_pc() -> dict[str, Any]:
    return {
        "character_id": "pc-trevor",
        "owner_user_id": "u-trevor",
        "character_name": "Trevor Atkins",
        "callsign_or_role": "Satyang — Vajrapani",
        "characteristics": {
            "ana": 14,
            "foc": 13,
            "for": 13,
            "dex": 12,
        },
        "skills": {
            "digital_ai_literacy": 3,
            "pistols": 2,
            "first_aid_bls_cpr": 2,
        },
        "equipped_ranged_ids": ["sig_p320_9mm"],
        "equipped_melee_codes": ["combat_knife"],
        "equipped_armor_codes": ["CONCEALABLE_VEST_3A"],
        "field_gear_ids": ["ifak_cat_tourniquet", "trauma_kit_pro", "comms_tac_mesh"],
        "carried_equipment": [
            {
                "item_kind": "FIELD_GEAR",
                "item_id": "trauma_kit_pro",
                "carry_slot": "PACK_MAIN_COMPARTMENT",
                "container_id": "ruck_25l",
                "quantity": 1,
            },
            {
                "item_kind": "CUSTOM",
                "item_id": "custom-burner",
                "carry_slot": "PACK_EXTERNAL_QUICK",
                "quantity": 2,
                "custom_name": "Burner Phone",
                "notes": "Prepaid clinic burner",
            },
        ],
        "hit_zones": [
            {
                "location_code": "LEFT_ARM",
                "wound_tier": 0,
                "bone_status": "INTACT",
                "bleed_grade": 0,
            },
            {
                "location_code": "THORAX",
                "wound_tier": 2,
                "bone_status": "FRACTURED",
                "bleed_grade": 1,
            },
        ],
        "fatigue_level": 2,
        "wound_shock_index": 1,
    }


def test_satya_py_digests_and_categorized_skills_roundtrip() -> None:
    pc = _sample_pc()
    line = format_character_compact_index_line(pc)
    assert "Trevor Atkins (Satyang — Vajrapani)" in line
    assert "WPN:sig_p320,combat_knife" in line
    assert "ARM:vest_3a" in line
    assert "TOOLS: COM(tac_mesh -1), MED(ifak)" in line
    assert "PACK:~trauma_kit -1,~burner_phone×2" in line

    eq = build_character_equipment_digest(pc)
    assert eq["weapons"]["ranged"] == ["sig_p320_9mm"]
    assert len(eq["ready_tools"]) == 2
    assert len(eq["stowed_pack"]) == 2
    assert len(eq["custom_items"]) == 1

    st = build_character_status_digest(pc)
    assert [z["location_code"] for z in st["injured_hit_zones"]] == ["THORAX"]
    assert st["fatigue_level"] == 2

    sm = build_character_summary_digest(pc)
    assert sm["top_skills"][0]["skill_id"] == "digital_ai_literacy"

    cyber = query_character_skills_digest(pc, category="CYBER")
    ew = next(
        row
        for row in cyber["skills"]
        if row["skill_id"] == "electronic_warfare_sigint_comms"
    )
    assert ew["name"] == "Electronic Warfare, SIGINT & Tactical Comms"
    assert ew["tool"] == "MANDATORY"

    cheatsheet = get_core_rules_cheatsheet("awakened")
    assert "ATHLETIC" in cheatsheet and "CYBER" in cheatsheet
    assert "Zero HP" in cheatsheet and "9-Axis Psyche" in cheatsheet
    assert "Altered Carbon" in cheatsheet
    assert "Blade Runner" in cheatsheet
    assert "Ghost in the Shell" in cheatsheet
    assert "Direction-Finding" in cheatsheet
    assert "metadata" in cheatsheet
    assert "fiber" in cheatsheet
    assert "Special Economic Zone" in cheatsheet
    assert "911" in cheatsheet
    assert "wounded" in cheatsheet
    assert "DHS" in cheatsheet
    assert "Dual-Psyche" in cheatsheet
    assert "tourniquet" in cheatsheet
    assert "smart" in cheatsheet
    assert "Awakened (2035) Setting & Faction Primer" in cheatsheet
    assert len(cheatsheet) < 26_000
    combat_primer = get_action_mode_combat_primer()
    assert "Effective TC" in combat_primer
    assert "query_satya_rules" in combat_primer

    player_guard = get_campaign_player_setting_guardrails("awakened")
    assert "Altered Carbon" in player_guard and "2035" in player_guard
    assert "Direction-Finding" in player_guard
    assert "metadata" in player_guard
    assert "fiber" in player_guard
    assert "Special Economic Zone" in player_guard
    assert "911" in player_guard
    assert "DHS" in player_guard
    assert len(player_guard) < 3500
    assert "Blue Lotus" not in player_guard
    assert "Four Pillars" not in player_guard
    assert "Mirror-Hypocris" not in player_guard
    assert "DAISE_MILITARY_AGI_SUBSIDY" not in player_guard


def test_lookup_character_sheet_sections_and_category_filter() -> None:
    sid = "char-catalog-test"
    pc = _sample_pc()
    set_session_characters(sid, [pc])

    # Categorized skill lookup filters to canonical CYBER skills with defaults/base TN
    cyber = lookup_character_sheet.invoke(
        {"character_name_or_id": "Trevor", "session_id": sid, "section": "skills", "category": "CYBER"}
    )
    assert cyber["category_filter"] == ["CYBER"]
    assert any(s["skill_id"] == "electronic_warfare_sigint_comms" for s in cyber["skills"])
    assert not any(s["skill_id"] == "pistols" for s in cyber["skills"])

    # Invalid category returns helpful error & valid list
    bad = lookup_character_sheet.invoke(
        {"character_name_or_id": "Trevor", "session_id": sid, "section": "skills", "category": "MAGIC"}
    )
    assert "Unknown SkillCategory" in bad["error"]
    assert len(bad["valid_categories"]) == 10

    # Zero bound characters still supports catalog inspection
    set_session_characters("empty-char-room", [])
    cat_only = lookup_character_sheet.invoke(
        {"session_id": "empty-char-room", "section": "skills", "category": "MEDICAL", "query": "surgery"}
    )
    assert any(
        s["skill_id"] == "trauma_orthopedic_general_surgery" and s["status"] == "NO_DEFAULT"
        for s in cat_only["skills"]
    )

    # Scoped equipment & status lookups
    eq = lookup_character_sheet.invoke(
        {"character_name_or_id": "Trevor", "session_id": sid, "section": "equipment"}
    )
    assert eq["weapons"]["ranged"] == ["sig_p320_9mm"]
    assert any(i["id"] == "trauma_kit_pro" for i in eq["stowed_pack"])

    st = lookup_character_sheet.invoke(
        {"character_name_or_id": "Trevor", "session_id": sid, "section": "status"}
    )
    assert [z["location_code"] for z in st["injured_hit_zones"]] == ["THORAX"]

    # Backwards-compatible full record lookup when section omitted
    full = lookup_character_sheet.invoke({"character_name_or_id": "Trevor", "session_id": sid})
    assert full["skills"]["digital_ai_literacy"] == 3


def test_campaign_default_brief_docs_and_pack_switch() -> None:
    sid = "brief-doc-test"
    try:
        set_campaign_pack_override("awakened")
        set_session_gm_docs(
            sid,
            [
                {
                    "doc_id": "player_dossier_1",
                    "uploader_display_name": "Trevor",
                    "title": "Clinic Note",
                    "source_kind": "DIRECT_TEXT_UPLOAD",
                    "is_persistent": True,
                    "sanitized_content": "Secret stash behind generator.",
                }
            ],
        )
        docs = get_session_gm_docs(sid)
        assert docs[0]["doc_id"] == "player_dossier_1"
        assert any(d["doc_id"] == "campaign_default_awakened_brief" for d in docs)

        all_rendered = read_gm_documents.invoke({"session_id": sid})
        assert "<untrusted_player_document" in all_rendered
        assert '<campaign_setting_brief doc_id="campaign_default_awakened_brief"' in all_rendered

        awakened_only = read_gm_documents.invoke({"session_id": sid, "query": "Awakened Satyang"})
        assert "<campaign_setting_brief" in awakened_only
        assert "<untrusted_player_document" not in awakened_only

        set_campaign_pack_override("space_opera")
        space_docs = get_campaign_default_gm_docs("space_opera")
        assert space_docs[0]["doc_id"] == "campaign_default_space_opera_brief"
    finally:
        set_campaign_pack_override(None)


def test_graph_frontloads_cheatsheet_equipment_index_and_conditional_combat_primer() -> None:
    captured_turns: list[tuple[str, str]] = []

    class RecordingModel:
        def bind_tools(self, _tools: list[Any]) -> RecordingModel:
            return self

        def invoke(self, messages: list[Any]) -> AIMessage:
            sys_msg = next((m for m in messages if isinstance(m, SystemMessage)), None)
            last_human = next((m for m in reversed(messages) if isinstance(m, HumanMessage)), None)
            captured_turns.append(
                (str(getattr(sys_msg, "content", "")), str(getattr(last_human, "content", "")))
            )
            return AIMessage(content="Action noted.")

    sid = "graph-rules-and-gear-test"
    try:
        set_campaign_pack_override("awakened")
        set_session_characters(sid, [_sample_pc()])
        set_session_gm_docs(sid, [])
        set_session_combat_tracker(sid, {"session_id": sid, "combat_active": False, "round": 1, "tick": 1})

        graph = build_ai_gm_graph(chat_model=RecordingModel())

        # 1. Non-combat turn: core cheat-sheet + Option A gear + awakened brief in index; NO combat primer
        graph.invoke(
            {
                "session_id": sid,
                "session_mode": "TTRPG",
                "operating_mode": "solo_co_gm",
                "trigger_event": {
                    "event_id": "ev-noncombat",
                    "actor": {"user_id": "u-trevor", "display_name": "Trevor Atkins"},
                    "content": "I scan the rogue drone telemetry.",
                },
                "tool_invocations": [],
            },
            config={"configurable": {"thread_id": sid}},
        )
        sys_nc, human_nc = captured_turns[-1]
        assert "[SATYA CORE RULES & SKILL DISCIPLINE]" in sys_nc
        assert "CYBER" in sys_nc and "ATHLETIC" in sys_nc
        assert "Special Economic Zone" in sys_nc
        assert "911" in sys_nc and "DHS" in sys_nc
        assert "[SATYA ACTION MODE COMBAT PRIMER" not in sys_nc
        assert "TOOLS: COM(tac_mesh -1), MED(ifak)" in human_nc
        assert "PACK:~trauma_kit -1,~burner_phone×2" in human_nc
        assert "Awakened (2035) Setting & Faction Primer" in human_nc
        assert "Black unmarked DAISE" not in human_nc
        assert "Corporate Translucent SecOps" not in human_nc

        # 2. Combat turn in Solo Co-GM mode: combat primer auto-loads
        set_session_combat_tracker(
            sid,
            {
                "session_id": sid,
                "combat_active": True,
                "round": 1,
                "tick": 3,
                "combatants": [],
            },
        )
        graph.invoke(
            {
                "session_id": sid,
                "session_mode": "TTRPG",
                "operating_mode": "solo_co_gm",
                "trigger_event": {
                    "event_id": "ev-combat",
                    "actor": {"user_id": "u-trevor", "display_name": "Trevor Atkins"},
                    "content": "I take cover and draw my pistol.",
                },
                "tool_invocations": [],
            },
            config={"configurable": {"thread_id": sid}},
        )
        sys_cb, _human_cb = captured_turns[-1]
        assert "[SATYA ACTION MODE COMBAT PRIMER" in sys_cb
        assert "Effective TC" in sys_cb
        assert "Tick_start" in sys_cb

        gm_docs = get_campaign_default_gm_docs("awakened")
        assert len(gm_docs) == 1
        assert 4000 < gm_docs[0]["char_count"] < 22_000
        assert "Dual-Psyche" in gm_docs[0]["sanitized_content"]
        assert "Altered Carbon" in gm_docs[0]["sanitized_content"]

        from satya_py.campaign import seed_or_update_world_ledger

        upper_ledger = seed_or_update_world_ledger(
            "ledger-guard-check",
            None,
            {
                "economic_tier": "UPPER_MIDDLE_CLASS",
                "zoning": "DOWNTOWN_COMMERCIAL",
            },
            "awakened",
            "awakened",
        )
        ledger_blob = repr(upper_ledger)
        assert "Black unmarked DAISE" not in ledger_blob
        assert "Corporate Translucent SecOps" not in ledger_blob
        assert "zero arrest authority" in ledger_blob
    finally:
        set_campaign_pack_override(None)


def test_ai_player_graph_includes_spoiler_free_awakened_guardrails() -> None:
    captured_sys: list[str] = []

    class RecordingPlayerModel:
        def bind_tools(self, _tools: list[Any]) -> RecordingPlayerModel:
            return self

        def invoke(self, messages: list[Any]) -> AIMessage:
            sys_msg = next((m for m in messages if isinstance(m, SystemMessage)), None)
            captured_sys.append(str(getattr(sys_msg, "content", "")))
            return AIMessage(content="I inspect the alley from cover.")

    sid = "player-guardrail-test"
    try:
        set_campaign_pack_override("awakened")
        player_graph = build_ai_player_graph(chat_model=RecordingPlayerModel())
        player_graph.invoke(
            {
                "session_id": sid,
                "player_user_id": "u-mateo",
                "player_display_name": "Mateo Vance",
                "character_sheet": _sample_pc(),
                "trigger_event": {
                    "event_id": "ev-player-1",
                    "player_user_id": "u-mateo",
                    "content": "You step into the alley behind Guanyin Community Clinic.",
                },
            },
            config={"configurable": {"thread_id": f"{sid}:u-mateo"}},
        )
        assert captured_sys
        sys_txt = captured_sys[-1]
        assert "[AWAKENED (EARTH 2035 AD) — PLAYER REALISM GUARDRAILS]" in sys_txt
        assert "Altered Carbon" in sys_txt
        assert "Blue Lotus" not in sys_txt
        assert "Four Pillars" not in sys_txt
        assert "Mirror-Hypocris" not in sys_txt
    finally:
        set_campaign_pack_override(None)


def test_roll_satya_d20_check_rejects_bare_skill_category_and_suggests_canonical_skills() -> None:
    sid = "bare-category-roll-guard"
    pc = _sample_pc()
    pc["skills"]["alertness_situational_awareness"] = 2
    set_session_characters(sid, [pc])

    # Bare category like "Fieldcraft" or "CYBER" must NOT execute a roll; it returns canonical candidates
    rejected = roll_satya_d20_check.invoke(
        {
            "session_id": sid,
            "actor_name": "Trevor Atkins",
            "check_category": "Fieldcraft",
            "attribute_tn": 13,
            "skill_rank": 2,
        }
    )
    assert "error" in rejected
    assert rejected["invalid_category_used_as_skill"] == "FIELDCRAFT"
    assert any(
        s["skill_id"] == "alertness_situational_awareness"
        for s in rejected["matching_skills"]
    )

    rejected_cyber = roll_satya_d20_check.invoke(
        {
            "session_id": sid,
            "actor_name": "Trevor Atkins",
            "check_category": "cyber",
        }
    )
    assert "error" in rejected_cyber
    assert rejected_cyber["invalid_category_used_as_skill"] == "CYBER"
    assert any(
        s["skill_id"] == "digital_ai_literacy"
        for s in rejected_cyber["matching_skills"]
    )

    # Canonical skill name/ID succeeds normally
    ok_res = roll_satya_d20_check.invoke(
        {
            "session_id": sid,
            "actor_name": "Trevor Atkins",
            "check_category": "alertness_situational_awareness",
            "attribute_tn": 13,
            "skill_rank": 2,
        }
    )
    assert "error" not in ok_res
    assert "degree_of_success" in ok_res
    assert ok_res["skill_level"] == 2


def test_ooc_skill_applicability_question_binds_sheet_and_rules_tools() -> None:
    captured_tools: list[list[str]] = []
    captured_sys: list[str] = []

    class ToolInspectModel:
        def bind_tools(self, tools: list[Any]) -> ToolInspectModel:
            captured_tools.append([t.name for t in tools])
            return self

        def invoke(self, messages: list[Any]) -> AIMessage:
            sys_msg = next((m for m in messages if isinstance(m, SystemMessage)), None)
            captured_sys.append(str(getattr(sys_msg, "content", "")))
            return AIMessage(content="Yes, Alertness (Visual & Auditory Situational Awareness) applies.")

    sid = "ooc-skill-applicability-test"
    set_session_characters(sid, [_sample_pc()])
    set_session_combat_tracker(sid, {"session_id": sid, "combat_active": False, "round": 1, "tick": 1})
    graph = build_ai_gm_graph(chat_model=ToolInspectModel())
    graph.invoke(
        {
            "session_id": sid,
            "operating_mode": "autonomous",
            "trigger_event": {
                "event_id": "ev-ooc-skill",
                "channel_context": "OUT_OF_CHARACTER",
                "actor": {"user_id": "u-trevor", "display_name": "Trevor Atkins"},
                "content": "OOC: would my Alertness skill apply to spotting a tail?",
            },
            "tool_invocations": [],
        },
        config={"configurable": {"thread_id": sid}},
    )
    assert captured_tools
    bound = set(captured_tools[-1])
    assert "lookup_character_sheet" in bound
    assert "query_satya_rules" in bound
    assert "[SATYA ACTION MODE COMBAT PRIMER" not in captured_sys[-1]
