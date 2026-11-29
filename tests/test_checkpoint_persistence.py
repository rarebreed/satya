"""Tests for local SQLite LangGraph checkpoint persistence across server restarts."""

from __future__ import annotations

from pathlib import Path
from typing import Any

from langchain_core.messages import AIMessage
import pytest

from satya_ml.ai_gm.graph import build_ai_gm_graph
from satya_ml.ai_gm.models import SessionLlmConfig
from satya_ml.ai_gm.tools import reset_session_npcs
from satya_ml.checkpoint_store import SqliteCheckpointSaver
from satya_ml.signaling_client import offline_signaling_scope


class _EchoTurnModel:
    def __init__(self, reply_prefix: str) -> None:
        self._prefix = reply_prefix

    def bind_tools(self, _tools: Any) -> _EchoTurnModel:
        return self

    def invoke(self, messages: list[Any]) -> AIMessage:
        human_count = sum(1 for m in messages if getattr(m, "type", "") == "human")
        return AIMessage(content=f"{self._prefix} (seen_human={human_count})")


def test_sqlite_checkpoint_saver_survives_restart_for_ai_gm_turns(tmp_path: Path) -> None:
    db_path = tmp_path / "ai_gm_checkpoints.sqlite"
    session_id = "ckpt-restart-session-1"
    reset_session_npcs(session_id)

    with offline_signaling_scope(True):
        saver1 = SqliteCheckpointSaver(db_path)
        graph1 = build_ai_gm_graph(
            SessionLlmConfig(provider="ollama", model_id="test-ckpt"),
            chat_model=_EchoTurnModel("Turn1"),
            checkpointer=saver1,
            lazy_tool_loading=True,
        )
        res1 = graph1.invoke(
            {
                "session_id": session_id,
                "session_mode": "TTRPG",
                "operating_mode": "autonomous",
                "roster": [],
                "trigger_event": {
                    "event_id": "ev-ckpt-1",
                    "trigger_kind": "CHAT",
                    "actor": {"user_id": "u1", "display_name": "Sean"},
                    "channel": "PUBLIC",
                    "content": "First action before restart.",
                },
                "tool_invocations": [],
            },
            config={"configurable": {"thread_id": session_id}},
        )
        assert res1["final_reply"] == "Turn1 (seen_human=1)"
        saver1.close()

        # Simulate full server restart by opening a brand-new SqliteCheckpointSaver on the same file
        saver2 = SqliteCheckpointSaver(db_path)
        try:
            saved_tuple = saver2.get_tuple({"configurable": {"thread_id": session_id}})
            assert saved_tuple is not None
            saved_list = list(saver2.list({"configurable": {"thread_id": session_id}}, limit=5))
            assert len(saved_list) >= 1

            graph2 = build_ai_gm_graph(
                SessionLlmConfig(provider="ollama", model_id="test-ckpt"),
                chat_model=_EchoTurnModel("Turn2"),
                checkpointer=saver2,
                lazy_tool_loading=True,
            )
            res2 = graph2.invoke(
                {
                    "session_id": session_id,
                    "session_mode": "TTRPG",
                    "operating_mode": "autonomous",
                    "roster": [],
                    "trigger_event": {
                        "event_id": "ev-ckpt-2",
                        "trigger_kind": "CHAT",
                        "actor": {"user_id": "u1", "display_name": "Sean"},
                        "channel": "PUBLIC",
                        "content": "Second action after restart.",
                    },
                    "tool_invocations": [],
                },
                config={"configurable": {"thread_id": session_id}},
            )
            # Turn 2 sees both the persisted Turn 1 HumanMessage and Turn 2 HumanMessage
            assert res2["final_reply"] == "Turn2 (seen_human=2)"
        finally:
            saver2.close()


def test_sqlite_checkpoint_saver_breakpoint_resume_and_prefix_delete(tmp_path: Path) -> None:
    db_path = tmp_path / "ai_gm_bp.sqlite"
    session_id = "ckpt-bp-session-1"
    reset_session_npcs(session_id)

    with offline_signaling_scope(True):
        saver1 = SqliteCheckpointSaver(db_path)
        graph1 = build_ai_gm_graph(
            SessionLlmConfig(provider="ollama", model_id="test-bp"),
            chat_model=_EchoTurnModel("AfterPause"),
            checkpointer=saver1,
            lazy_tool_loading=True,
        )
        paused = graph1.invoke(
            {
                "session_id": session_id,
                "session_mode": "TTRPG",
                "operating_mode": "autonomous",
                "roster": [],
                "trigger_event": {
                    "event_id": "ev-bp-1",
                    "trigger_kind": "CHAT",
                    "actor": {"user_id": "u1", "display_name": "Sean"},
                    "channel": "PUBLIC",
                    "content": "Pause before supervisor.",
                },
                "tool_invocations": [],
            },
            config={"configurable": {"thread_id": session_id}},
            interrupt_before=["gm_supervisor_node"],
        )
        assert paused.get("final_reply") is None
        saver1.close()

        saver2 = SqliteCheckpointSaver(db_path)
        try:
            graph2 = build_ai_gm_graph(
                SessionLlmConfig(provider="ollama", model_id="test-bp"),
                chat_model=_EchoTurnModel("AfterPause"),
                checkpointer=saver2,
                lazy_tool_loading=True,
            )
            snap = graph2.get_state({"configurable": {"thread_id": session_id}})
            assert "gm_supervisor_node" in (snap.next or ())

            resumed = graph2.invoke(None, config={"configurable": {"thread_id": session_id}})
            assert resumed["final_reply"] == "AfterPause (seen_human=1)"

            # Prefix deletion clears only matching threads (used by AI Player cleanup)
            saver2.put(
                {"configurable": {"thread_id": f"{session_id}:player:p1", "checkpoint_ns": ""}},
                {"v": 1, "id": "cp-1", "ts": "2026-01-01T00:00:00Z", "channel_values": {}, "channel_versions": {}, "versions_seen": {}},
                {"source": "input", "step": 0, "parents": {}},
                {},
            )
            saver2.delete_threads_with_prefix(f"{session_id}:player:")
            assert saver2.get_tuple({"configurable": {"thread_id": f"{session_id}:player:p1"}}) is None
            assert saver2.get_tuple({"configurable": {"thread_id": session_id}}) is not None

            saver2.delete_thread(session_id)
            assert saver2.get_tuple({"configurable": {"thread_id": session_id}}) is None
        finally:
            saver2.close()
