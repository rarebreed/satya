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
    get_core_rules_cheatsheet,
    query_character_skills_digest,
)
from satya_ml.ai_gm.graph import build_ai_gm_graph
from satya_ml.ai_gm.tools import (
    get_session_gm_docs,
    lookup_character_sheet,
    read_gm_documents,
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
    assert "Awakened (2035) Setting & Faction Primer" in cheatsheet
    combat_primer = get_action_mode_combat_primer()
    assert "Effective TC" in combat_primer
    assert "query_satya_rules" in combat_primer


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
        assert "[SATYA ACTION MODE COMBAT PRIMER" not in sys_nc
        assert "TOOLS: COM(tac_mesh -1), MED(ifak)" in human_nc
        assert "PACK:~trauma_kit -1,~burner_phone×2" in human_nc
        assert "Awakened (2035) Setting & Faction Primer" in human_nc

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
    finally:
        set_campaign_pack_override(None)
