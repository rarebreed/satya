"""Unit tests for the local AI GM outbound WebSocket cloud bridge client."""

from __future__ import annotations

import asyncio
import json

import pytest

from satya_ml.ai_gm.bridge_client import handle_bridge_message, http_to_ws_bridge_url
from satya_ml.signaling_client import gm_service_token, signaling_agent_scope, signaling_base_url


def test_http_to_ws_bridge_url_normalizes_schemes_and_paths() -> None:
    assert http_to_ws_bridge_url("https://app.satya.example") == (
        "https://app.satya.example",
        "wss://app.satya.example/ws/ai-agent",
    )
    assert http_to_ws_bridge_url("http://127.0.0.1:3000/") == (
        "http://127.0.0.1:3000",
        "ws://127.0.0.1:3000/ws/ai-agent",
    )
    assert http_to_ws_bridge_url("wss://app.satya.example/ws/ai-agent") == (
        "https://app.satya.example",
        "wss://app.satya.example/ws/ai-agent",
    )
    with pytest.raises(ValueError):
        http_to_ws_bridge_url("ftp://bad.example")


def test_signaling_agent_scope_overrides_and_restores_context(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("SATYA_SIGNALING_URL", "http://127.0.0.1:3000")
    monkeypatch.setenv("SATYA_AI_GM_SERVICE_TOKEN", "global-dev-tok")

    assert signaling_base_url() == "http://127.0.0.1:3000"
    assert gm_service_token() == "global-dev-tok"

    with signaling_agent_scope("https://cloud.satya.example/", "satya_agent_abc123"):
        assert signaling_base_url() == "https://cloud.satya.example"
        assert gm_service_token() == "satya_agent_abc123"

    assert signaling_base_url() == "http://127.0.0.1:3000"
    assert gm_service_token() == "global-dev-tok"


def test_handle_bridge_message_executes_turn_in_scoped_context_and_returns_ack() -> None:
    observed: dict[str, str] = {}

    def fake_executor(payload: object) -> dict[str, object]:
        observed["url"] = signaling_base_url()
        observed["tok"] = gm_service_token()
        observed["sid"] = str(getattr(payload, "session_id", ""))
        return {"status": "ok", "usage": {"cost_usd": 0.0125}}

    trigger_frame = json.dumps(
        {
            "type": "TURN_TRIGGER",
            "payload": {
                "session_id": "bridge-room-1",
                "trigger_event_id": "ev-99",
                "trigger_kind": "CHAT",
                "context_text": "We search the terminal.",
                "roster": [],
            },
        }
    )

    reply_raw = asyncio.run(
        handle_bridge_message(
            trigger_frame,
            http_base_url="https://cloud.satya.example",
            agent_token="satya_agent_session_secret",
            executor=fake_executor,
        )
    )
    assert reply_raw is not None
    reply = json.loads(reply_raw)
    assert reply == {
        "type": "TURN_ACK",
        "session_id": "bridge-room-1",
        "trigger_event_id": "ev-99",
        "turn_cost_usd": 0.0125,
    }
    assert observed == {
        "url": "https://cloud.satya.example",
        "tok": "satya_agent_session_secret",
        "sid": "bridge-room-1",
    }

    pong_raw = asyncio.run(
        handle_bridge_message(
            json.dumps({"type": "PING"}),
            http_base_url="https://cloud.satya.example",
            agent_token="satya_agent_session_secret",
        )
    )
    assert json.loads(pong_raw or "{}") == {"type": "PONG"}
