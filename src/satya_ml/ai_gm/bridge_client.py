"""Outbound WebSocket reverse-bridge client connecting a local Python AI GM server to cloud Satya."""

from __future__ import annotations

import asyncio
from collections.abc import Callable
import json
import logging
from typing import Any
from urllib.parse import urlparse, urlunparse

import websockets
from websockets.exceptions import InvalidStatus

from satya_ml.signaling_client import build_signaling_ssl_context, signaling_agent_scope

logger = logging.getLogger("satya_ml.ai_gm.bridge")


def http_to_ws_bridge_url(cloud_url: str) -> tuple[str, str]:
    """Normalize a cloud Satya URL into `(http_base_url, ws_bridge_url)`.

    Examples:
    - `https://app.satya.example` -> `("https://app.satya.example", "wss://app.satya.example/ws/ai-agent")`
    - `wss://app.satya.example/ws/ai-agent` -> `("https://app.satya.example", "wss://app.satya.example/ws/ai-agent")`
    """
    raw = (cloud_url or "").strip().rstrip("/")
    if not raw:
        raise ValueError("cloud_url cannot be empty")
    parsed = urlparse(raw)
    scheme = (parsed.scheme or "").lower()
    if scheme not in {"http", "https", "ws", "wss"} or not parsed.netloc:
        raise ValueError(f"Invalid cloud_url '{cloud_url}'; expected https://... or wss://...")

    http_scheme = "https" if scheme in {"https", "wss"} else "http"
    host = (parsed.hostname or "").strip().lower()
    if http_scheme == "http" and host not in {"127.0.0.1", "::1", "localhost"}:
        raise ValueError(
            f"Insecure non-loopback bridge scheme '{scheme}://' for host '{host}'; use https:// or wss://"
        )
    ws_scheme = "wss" if http_scheme == "https" else "ws"
    base_path = parsed.path.rstrip("/")
    if base_path.endswith("/ws/ai-agent"):
        base_path = base_path[: -len("/ws/ai-agent")]

    http_base = urlunparse((http_scheme, parsed.netloc, base_path, "", "", "")).rstrip("/")
    ws_path = f"{base_path}/ws/ai-agent" if base_path else "/ws/ai-agent"
    ws_url = urlunparse((ws_scheme, parsed.netloc, ws_path, "", "", ""))
    return http_base, ws_url


def _extract_turn_cost_usd(result: dict[str, Any]) -> float:
    usage = result.get("usage")
    if isinstance(usage, dict):
        raw_cost = usage.get("cost_usd")
        if isinstance(raw_cost, (int, float)) and raw_cost > 0:
            return float(raw_cost)
    return 0.0


async def handle_bridge_message(
    raw_text: str,
    *,
    http_base_url: str,
    agent_token: str,
    executor: Callable[[Any], dict[str, Any]] | None = None,
) -> str | None:
    """Process a single JSON frame from `/ws/ai-agent` and return an optional JSON reply frame."""
    try:
        msg = json.loads(raw_text)
    except json.JSONDecodeError:
        logger.warning("Ignoring non-JSON bridge frame")
        return None
    if not isinstance(msg, dict):
        return None

    msg_type = str(msg.get("type") or "").upper()
    if msg_type == "HELLO":
        logger.info(
            "Connected to cloud Satya bridge for session_id=%s (owner=%s)",
            msg.get("session_id"),
            msg.get("owner_user_id"),
        )
        return None

    if msg_type == "PING":
        return json.dumps({"type": "PONG"})

    if msg_type != "TURN_TRIGGER":
        return None

    payload_raw = msg.get("payload")
    if not isinstance(payload_raw, dict):
        return json.dumps({"type": "TURN_ERROR", "detail": "Missing TURN_TRIGGER payload"})

    from satya_ml.ai_gm.server import AiGmTurnEventPayload, _execute_ai_gm_event

    try:
        payload = AiGmTurnEventPayload.model_validate(payload_raw)
    except Exception as exc:
        return json.dumps({"type": "TURN_ERROR", "detail": f"Invalid TURN_TRIGGER payload: {exc}"})

    event_id = payload.trigger_event_id or payload.event_id

    def _run_turn() -> dict[str, Any]:
        with signaling_agent_scope(http_base_url, agent_token):
            if executor is not None:
                return executor(payload)
            return _execute_ai_gm_event(
                payload,
                x_satya_provider_key=None,
                traceparent=None,
                x_satya_lineage_id=event_id,
            )

    try:
        result = await asyncio.to_thread(_run_turn)
    except Exception as exc:
        logger.exception("Local AI GM bridge turn failed for session_id=%s", payload.session_id)
        return json.dumps(
            {
                "type": "TURN_ERROR",
                "session_id": payload.session_id,
                "trigger_event_id": event_id,
                "detail": str(exc),
            }
        )

    return json.dumps(
        {
            "type": "TURN_ACK",
            "session_id": payload.session_id,
            "trigger_event_id": event_id,
            "turn_cost_usd": _extract_turn_cost_usd(result),
        }
    )


async def run_cloud_bridge(
    cloud_url: str,
    agent_token: str,
    *,
    reconnect_base_secs: float = 2.0,
    max_reconnect_secs: float = 30.0,
) -> None:
    """Maintain a persistent outbound `wss://` reverse bridge to cloud Satya."""
    clean_tok = (agent_token or "").strip()
    if not clean_tok:
        raise ValueError("agent_token is required for cloud bridge mode")
    http_base_url, ws_url = http_to_ws_bridge_url(cloud_url)
    ssl_ctx = build_signaling_ssl_context(http_base_url)

    backoff = max(0.5, reconnect_base_secs)
    while True:
        try:
            logger.info("Connecting local AI GM reverse bridge to %s ...", ws_url)
            connect_kwargs: dict[str, Any] = {
                "additional_headers": {"Authorization": f"Bearer {clean_tok}"},
                "max_size": 256 * 1024,
                "ping_interval": 20.0,
                "ping_timeout": 20.0,
            }
            if ssl_ctx is not None:
                connect_kwargs["ssl"] = ssl_ctx

            async with websockets.connect(ws_url, **connect_kwargs) as ws:
                backoff = max(0.5, reconnect_base_secs)
                async for raw_msg in ws:
                    if not isinstance(raw_msg, str):
                        continue
                    reply = await handle_bridge_message(
                        raw_msg,
                        http_base_url=http_base_url,
                        agent_token=clean_tok,
                    )
                    if reply is not None:
                        await ws.send(reply)
        except InvalidStatus as exc:
            status_code = getattr(getattr(exc, "response", None), "status_code", None)
            if status_code in (401, 403):
                logger.error(
                    "Cloud AI GM bridge rejected token (HTTP %s); stopping without retry.",
                    status_code,
                )
                raise SystemExit(1) from exc
            logger.warning("Bridge handshake failed (HTTP %s); retrying in %.1fs", status_code, backoff)
        except asyncio.CancelledError:
            raise
        except Exception as exc:
            logger.warning("Bridge disconnected (%s); reconnecting in %.1fs", exc, backoff)

        await asyncio.sleep(backoff)
        backoff = min(max_reconnect_secs, backoff * 2.0)
