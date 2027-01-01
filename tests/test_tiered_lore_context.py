"""Tests for the 4-layer tiered campaign lore context & essay RAG exclusion."""

from __future__ import annotations

from pathlib import Path
from typing import Any
import uuid

from langchain_core.messages import AIMessage, HumanMessage, SystemMessage
import pytest

from satya_py import get_core_rules_cheatsheet
from satya_ml.ai_gm.awakened_systems import (
    _SESSION_CONSPIRACY_LEDGERS,
    peek_session_current_arc,
    reset_awakened_systems_state,
)
from satya_ml.ai_gm.graph import (
    _merge_human_messages,
    build_ai_gm_graph,
    compact_messages_for_supervisor,
)
from satya_ml.ai_gm.lore_context import (
    EPHEMERAL_LORE_CONTEXT_END,
    EPHEMERAL_LORE_CONTEXT_START,
    build_active_arc_and_theater_dossier,
    build_ephemeral_push_rag_digests,
    build_ephemeral_turn_lore_block,
    get_campaign_canon_map,
    resolve_active_theater_id,
    strip_ephemeral_lore_context,
)
from satya_ml.ai_gm.models import SessionLlmConfig
from satya_ml.ai_gm.tools import query_campaign_lore, reset_session_npcs, set_session_characters
from satya_ml.campaign_config import set_campaign_pack_override
from satya_ml.rag.corpus_builder import build_all_knowledge_chunks, build_campaign_lore_chunks

_REPO_ROOT = Path(__file__).resolve().parent.parent


def test_essays_and_comparisons_excluded_from_rag_and_fallback(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    lore_chunks = build_campaign_lore_chunks(_REPO_ROOT)
    assert lore_chunks
    assert not any(
        "06-essays-and-comparisons" in str(chunk.get("source_path") or "")
        for chunk in lore_chunks
    )

    all_chunks = build_all_knowledge_chunks(_REPO_ROOT)
    assert not any(
        "06-essays-and-comparisons" in str(chunk.get("source_path") or "")
        for chunk in all_chunks
    )

    # Also verify query_campaign_lore non-RAG fallback skips 06-essays-and-comparisons/.
    import satya_ml.rag.hybrid_index as hybrid_mod

    def _boom() -> Any:
        raise RuntimeError("force markdown fallback")

    monkeypatch.setattr(hybrid_mod, "get_satya_rag_index", _boom)
    set_campaign_pack_override("awakened")
    try:
        out = query_campaign_lore.invoke(
            {"query": "cyberpunk Altered Carbon Ghost in the Shell comparisons"}
        )
        assert "06-essays-and-comparisons" not in out
        assert "rpg_system_and_setting_comparisons.md" not in out
        assert "genre_beyond_cyberpunk_and_transhumanism.md" not in out
        assert "authors_note_to_researchers_and_future_minds.md" not in out
    finally:
        set_campaign_pack_override(None)


def test_layer1_canon_map_budget_and_coverage() -> None:
    canon_map = get_campaign_canon_map("awakened")
    assert "[AWAKENED CANON MAP & LORE QUERY INDEX]" in canon_map
    assert len(canon_map) < 6_500
    for needle in (
        "Straits Corridor",
        "Pakcik / Guru Razak",
        "Dr. Lin Wei-Jie",
        "Insp. Nurul Huda",
        "Sr. Off. Kenneth Koh",
        "Alex Wen",
        "Kate Springer",
        "Nagarjuna",
        "Landauer",
        "Pax Silica",
    ):
        assert needle in canon_map

    assert get_campaign_canon_map("space_opera") == ""
    assert get_campaign_canon_map("unknown_pack") == ""
    assert len(get_core_rules_cheatsheet("awakened")) < 26_000


def test_layer2_dynamic_arc_and_theater_switching() -> None:
    assert (
        resolve_active_theater_id(
            current_scene="Rainy night outside Guanyin Community Clinic",
            current_arc="ARC_1",
        )
        == "US_ST_JUDE"
    )
    arc1_us = build_active_arc_and_theater_dossier(
        current_arc="ARC_1",
        current_scene="Guanyin Clinic alley",
    )
    assert "ARC 1" in arc1_us
    assert "ANTI-SPOILER LOCK" in arc1_us
    assert "Guanyin Community Clinic" in arc1_us

    assert (
        resolve_active_theater_id(
            current_scene="Morning rush at Bukit Chagar RTS Link terminal in Johor Bahru",
            current_arc="ARC_2",
        )
        == "STRAITS_CORRIDOR"
    )
    straits = build_active_arc_and_theater_dossier(
        current_arc="ARC_3",
        trigger_text="We meet Pakcik Razak after crossing from Singapore.",
    )
    assert "ARC 3" in straits
    assert "STRAITS_CORRIDOR" in straits or "The Straits Corridor" in straits
    assert "Malaysian PDRM Special Branch" in straits
    assert "Singapore ISD" in straits

    assert (
        resolve_active_theater_id(
            current_scene="Sub-basement QPU chiller hall inside Altruist campus",
            current_arc="ARC_2",
        )
        == "CORPORATE_DATACENTER_OR_BLACKSITE"
    )
    corp = build_active_arc_and_theater_dossier(
        current_arc="ARC_2",
        active_map={"title": "Altruist Chiller Hall", "sector_preset": "datacenter"},
    )
    assert "ARC 2" in corp
    assert "ZERO arrest authority" in corp

    for arc in ("ARC_4", "ARC_5"):
        dossier = build_active_arc_and_theater_dossier(current_arc=arc)
        assert arc.replace("_", " ") in dossier


def test_layer3_push_rag_digests_and_arc_gating() -> None:
    assert build_ephemeral_push_rag_digests(trigger_text="pass") == []
    assert build_ephemeral_push_rag_digests(trigger_text="ok") == []
    assert (
        build_ephemeral_push_rag_digests(
            trigger_text="pass",
            current_scene="Guanyin Community Clinic basement",
        )
        == []
    )

    pax_hits = build_ephemeral_push_rag_digests(
        trigger_text="What is Pax Silica and how does ASEAN split over semiconductor fabs?",
        current_arc="ARC_1",
    )
    assert pax_hits
    joined_pax = "\n".join(pax_hits)
    assert "id=campaign_lore:" in joined_pax
    assert "gm_quick_start_brief.md" not in joined_pax
    assert "06-essays-and-comparisons" not in joined_pax

    sci_hits = build_ephemeral_push_rag_digests(
        trigger_text="Explain Nagarjuna tetralemma and Landauer heat in AI 2.0",
        current_arc="ARC_1",
    )
    assert sci_hits
    assert any("ai_minds_and_consciousness.md" in h or "ai_consciousness_synthesis.md" in h for h in sci_hits)

    # Arc 1 blocks Sundaland / Four Pillars on general queries, allows on explicit mention or Arc 3+.
    arc1_general = build_ephemeral_push_rag_digests(
        trigger_text="What happened with the 2029 AI provenance commits and clandestine resistance cells?",
        current_arc="ARC_1",
    )
    assert not any(
        "precursor_sundaland" in h or "satyang_and_four_pillars.md" in h
        for h in arc1_general
    )

    arc1_explicit = build_ephemeral_push_rag_digests(
        trigger_text="Who are Batara Guru and Laho in the Sundaland archive?",
        current_arc="ARC_1",
    )
    assert any("precursor_sundaland" in h for h in arc1_explicit)

    arc3_open = build_ephemeral_push_rag_digests(
        trigger_text="Tell me about Batara Guru and the 2036 lunar lifeline",
        current_arc="ARC_3",
    )
    assert any("precursor_sundaland" in h or "five_arc_chronicle.md" in h for h in arc3_open)


def test_ephemeral_lore_context_stripped_on_prior_turns_and_skipped_on_mechanics_ooc() -> None:
    sid = f"tiered-lore-{uuid.uuid4().hex[:8]}"
    captured_turns: list[tuple[str, list[str]]] = []

    class RecordingModel:
        def bind_tools(self, _tools: list[Any]) -> RecordingModel:
            return self

        def invoke(self, messages: list[Any]) -> AIMessage:
            sys_msg = next((m for m in messages if isinstance(m, SystemMessage)), None)
            human_msgs = [str(m.content) for m in messages if isinstance(m, HumanMessage)]
            captured_turns.append((str(getattr(sys_msg, "content", "")), human_msgs))
            return AIMessage(content="Understood.")

    # Direct compaction check including coalesced HumanMessages.
    ephemeral_1 = build_ephemeral_turn_lore_block(
        campaign_pack="awakened",
        current_arc="ARC_1",
        trigger_text="Who is Pakcik Razak?",
    )
    ephemeral_2 = build_ephemeral_turn_lore_block(
        campaign_pack="awakened",
        current_arc="ARC_1",
        trigger_text="What is Pax Silica?",
    )
    merged_prior = _merge_human_messages(
        HumanMessage(content=f"[GM Vault & Session Index]: Docs\n\n{ephemeral_1}\n\nTurn 1a"),
        HumanMessage(content=f"[GM Vault & Session Index]: Docs\n\n{ephemeral_2}\n\nTurn 1b"),
    )
    compacted = compact_messages_for_supervisor(
        [
            SystemMessage(content="sys"),
            merged_prior,
            AIMessage(content="Reply 1"),
            HumanMessage(content=f"[GM Vault & Session Index]: Docs\n\n{ephemeral_2}\n\nTurn 2"),
        ]
    )
    prior_human = next(m for m in compacted if isinstance(m, HumanMessage))
    current_human = [m for m in compacted if isinstance(m, HumanMessage)][-1]
    assert EPHEMERAL_LORE_CONTEXT_START not in str(prior_human.content)
    assert EPHEMERAL_LORE_CONTEXT_END not in str(prior_human.content)
    assert not str(prior_human.content).startswith("[GM Vault & Session Index]:")
    assert "Turn 1a" in str(prior_human.content) and "Turn 1b" in str(prior_human.content)
    assert EPHEMERAL_LORE_CONTEXT_START in str(current_human.content)
    assert str(current_human.content).startswith("[GM Vault & Session Index]:")
    assert strip_ephemeral_lore_context("plain text") == "plain text"

    set_campaign_pack_override("awakened")
    reset_awakened_systems_state(sid)
    try:
        assert peek_session_current_arc(sid) == "ARC_1"
        assert sid not in _SESSION_CONSPIRACY_LEDGERS

        set_session_characters(
            sid,
            [
                {
                    "character_id": "pc-1",
                    "owner_user_id": "u-1",
                    "character_name": "Mateo Vance",
                    "callsign_or_role": "Investigator",
                    "characteristics": {"ana": 13},
                    "skills": {"digital_ai_literacy": 2},
                }
            ],
        )
        graph = build_ai_gm_graph(
            SessionLlmConfig(provider="ollama", model_id="gemma4:12b"),
            chat_model=RecordingModel(),
            lazy_tool_loading=True,
        )

        # Turn 1: OOC lore question -> SHOULD receive Canon Map + Ephemeral Lore block (Straits Corridor + Razak).
        graph.invoke(
            {
                "session_id": sid,
                "session_mode": "TTRPG",
                "operating_mode": "autonomous",
                "trigger_event": {
                    "event_id": "ev-lore-ooc",
                    "channel_context": "OUT_OF_CHARACTER",
                    "actor": {"user_id": "u-1", "display_name": "Player"},
                    "content": "Who is Pakcik Razak?",
                },
                "tool_invocations": [],
            },
            config={"configurable": {"thread_id": sid}},
        )
        assert sid not in _SESSION_CONSPIRACY_LEDGERS
        sys_1, humans_1 = captured_turns[-1]
        assert "[AWAKENED CANON MAP & LORE QUERY INDEX]" in sys_1
        assert "[GM Vault & Session Index]:" in humans_1[-1]
        assert EPHEMERAL_LORE_CONTEXT_START in humans_1[-1]
        assert "THEATER — The Straits Corridor" in humans_1[-1]
        assert (
            "straits_corridor_singapore_johor.md" in humans_1[-1]
            or "major_and_minor_characters.md" in humans_1[-1]
        )
        assert "Razak" in humans_1[-1]

        # Turn 2: OOC mechanics question -> MUST omit Ephemeral Lore block AND prior turn's block is stripped!
        graph.invoke(
            {
                "session_id": sid,
                "session_mode": "TTRPG",
                "operating_mode": "autonomous",
                "trigger_event": {
                    "event_id": "ev-mech-ooc",
                    "channel_context": "OUT_OF_CHARACTER",
                    "actor": {"user_id": "u-1", "display_name": "Player"},
                    "content": "How does 2d20xN combat work?",
                },
                "tool_invocations": [],
            },
            config={"configurable": {"thread_id": sid}},
        )
        _sys_2, humans_2 = captured_turns[-1]
        assert len(humans_2) >= 2
        assert EPHEMERAL_LORE_CONTEXT_START not in humans_2[0]
        assert not humans_2[0].startswith("[GM Vault & Session Index]:")
        assert EPHEMERAL_LORE_CONTEXT_START not in humans_2[-1]
        assert "[Satya Rules Reference Excerpt]:" in humans_2[-1]
    finally:
        set_session_characters(sid, [])
        reset_session_npcs(sid)
        reset_awakened_systems_state(sid)
        set_campaign_pack_override(None)
