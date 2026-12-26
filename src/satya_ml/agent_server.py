"""Shared FastAPI server helpers, payload base class, auth verification, LLM resolution, and lock pools."""

from __future__ import annotations

import hmac
import logging
import os
from pathlib import Path
import threading
from typing import Any, Callable, cast

from fastapi import HTTPException
from pydantic import BaseModel, Field

from satya_ml.llm_models import SessionLlmConfig, install_windows_ssl_fallback
from satya_ml.signaling_client import gm_service_token, load_ai_gm_toml_config, repo_root
from satya_ml.telemetry import SatyaContextLogFormatter, SatyaTurnLogBufferHandler

MAX_INTERNAL_BODY_BYTES = 4 * 1024 * 1024


class BodySizeLimitMiddleware:
    """Pure-ASGI middleware rejecting request bodies exceeding `max_body_bytes` with HTTP 413."""

    def __init__(self, app: Any, *, max_body_bytes: int = MAX_INTERNAL_BODY_BYTES) -> None:
        self.app = app
        self.max_body_bytes = max_body_bytes

    async def __call__(self, scope: dict[str, Any], receive: Callable[..., Any], send: Callable[..., Any]) -> None:
        if scope.get("type") != "http":
            await self.app(scope, receive, send)
            return

        for name, val in scope.get("headers") or ():
            if name == b"content-length":
                try:
                    if int(val.decode("ascii")) > self.max_body_bytes:
                        await self._send_413(send)
                        return
                except ValueError:
                    pass

        total_bytes = 0
        too_large = False

        async def _guarded_receive() -> dict[str, Any]:
            nonlocal total_bytes, too_large
            msg = await receive()
            if msg.get("type") == "http.request":
                body = msg.get("body", b"")
                total_bytes += len(body)
                if total_bytes > self.max_body_bytes:
                    too_large = True
                    raise _PayloadTooLargeError()
            return msg

        try:
            await self.app(scope, _guarded_receive, send)
        except _PayloadTooLargeError:
            await self._send_413(send)

    @staticmethod
    async def _send_413(send: Callable[..., Any]) -> None:
        payload = b'{"detail":"Request body exceeds maximum allowed size"}'
        await send(
            {
                "type": "http.response.start",
                "status": 413,
                "headers": [
                    (b"content-type", b"application/json"),
                    (b"content-length", str(len(payload)).encode("ascii")),
                ],
            }
        )
        await send({"type": "http.response.body", "body": payload, "more_body": False})


class _PayloadTooLargeError(Exception):
    """Internal sentinel aborted when streamed request body exceeds `BodySizeLimitMiddleware`."""


class SessionLockPool:
    """Thread-safe key-scoped `threading.Lock` pool for turn serialization."""

    def __init__(self) -> None:
        self._guard = threading.Lock()
        self._locks: dict[str, threading.Lock] = {}

    def acquire_lock(self, key: str) -> threading.Lock:
        """Return or create the per-key `threading.Lock`."""
        with self._guard:
            lock = self._locks.get(key)
            if lock is None:
                lock = threading.Lock()
                self._locks[key] = lock
            return lock


class BaseTurnEventPayload(BaseModel):
    """Shared request fields for both AI GM and AI Player internal FastAPI turn endpoints."""

    session_id: str
    trigger_event_id: str | None = None
    event_id: str | None = None
    content: str | None = None
    roster: list[dict[str, Any]] = Field(default_factory=list)
    provider: str | None = None
    model_id: str | None = None
    vision_model_id: str | None = None
    temperature: float | None = None
    base_url: str | None = None
    thinking_level: str | None = None
    trace_id: str | None = None
    parent_span_id: str | None = None
    lineage_id: str | None = None


def verify_service_auth(
    authorization: str | None,
    *,
    detail: str = "Unauthorized internal bridge token",
) -> None:
    """Validate internal Bearer token against `SATYA_AI_GM_SERVICE_TOKEN` / `config/ai.toml` (fail-closed)."""
    token = gm_service_token().strip()
    if not token:
        raise HTTPException(
            status_code=503,
            detail="Internal bridge token is not configured",
        )
    expected = f"Bearer {token}"
    provided = authorization or ""
    if not hmac.compare_digest(provided.encode("utf-8"), expected.encode("utf-8")):
        raise HTTPException(status_code=401, detail=detail)


def _pick(*values: Any, default: Any) -> Any:
    """Return the first value that is neither `None` nor empty string `""`."""
    return next((v for v in values if v is not None and v != ""), default)


def resolve_turn_llm_config(
    payload: BaseModel,
    *,
    default_temperature: float,
    x_satya_provider_key: str | None = None,
    provider_config: dict[str, Any] | None = None,
) -> tuple[SessionLlmConfig, dict[str, Any]]:
    """Resolve `SessionLlmConfig` from request payload, `provider_config`, and `config/ai.toml`."""
    p_cfg = provider_config or {}
    file_cfg = load_ai_gm_toml_config()
    raw_reasoning = p_cfg["reasoning"] if "reasoning" in p_cfg else file_cfg.get("reasoning", False)
    default_provider = str(file_cfg.get("default_provider") or "ollama")
    resolved_provider = str(
        _pick(
            getattr(payload, "provider", None),
            p_cfg.get("provider"),
            default_provider,
            default="ollama",
        )
    )
    resolved_model_id = str(
        _pick(
            getattr(payload, "model_id", None),
            p_cfg.get("model_id"),
            file_cfg.get("reasoning_model"),
            default="gemma4:12b",
        )
    )
    fallback_vision = (
        file_cfg.get("vision_model")
        if resolved_provider == default_provider
        else resolved_model_id
    )
    resolved_vision_model_id = str(
        _pick(
            getattr(payload, "vision_model_id", None),
            p_cfg.get("vision_model_id"),
            fallback_vision,
            default=resolved_model_id,
        )
    )
    raw_thinking = _pick(
        getattr(payload, "thinking_level", None),
        p_cfg.get("thinking_level"),
        file_cfg.get("thinking_level"),
        default=None,
    )
    default_base_url = (
        file_cfg.get("ollama_base_url") or "http://127.0.0.1:11434"
        if resolved_provider == "ollama"
        else None
    )
    resolved_base_url = _pick(
        getattr(payload, "base_url", None),
        p_cfg.get("base_url"),
        default=default_base_url,
    )
    llm_cfg = SessionLlmConfig(
        provider=cast(Any, resolved_provider),
        model_id=resolved_model_id,
        vision_model_id=resolved_vision_model_id,
        temperature=float(
            _pick(
                getattr(payload, "temperature", None),
                p_cfg.get("temperature"),
                file_cfg.get("temperature"),
                default=default_temperature,
            )
        ),
        base_url=str(resolved_base_url) if resolved_base_url else None,
        num_ctx=int(_pick(p_cfg.get("num_ctx"), file_cfg.get("num_ctx"), default=16384)),
        num_predict=int(
            _pick(p_cfg.get("num_predict"), file_cfg.get("num_predict"), default=2048)
        ),
        reasoning=bool(raw_reasoning) if raw_reasoning is not None else False,
        thinking_level=str(raw_thinking).strip().lower() if raw_thinking else None,
        api_key=x_satya_provider_key if isinstance(x_satya_provider_key, str) else None,
    )
    return llm_cfg, file_cfg


def get_logs_dir(root_override: Path | None = None) -> Path:
    """Return `data/logs/` under the repository root, creating it if needed."""
    root = root_override or repo_root()
    logs_dir = root / "data" / "logs"
    logs_dir.mkdir(parents=True, exist_ok=True)
    return logs_dir


def configure_agent_logging(level_override: str | None = None) -> str:
    """Configure structured console logging, `data/logs/ai-gm.log` persistence, and turn log buffering.

    Precedence:
    1. Explicit `level_override` argument (e.g. from `--log-level` or `--debug`)
    2. `SATYA_AI_GM_LOG_LEVEL` or `LOG_LEVEL` environment variable
    3. `[ai_gm].log_level` in `config/ai.toml` (defaults to `"info"`)
    """
    file_cfg = load_ai_gm_toml_config()
    install_windows_ssl_fallback()
    raw_level = (
        level_override
        or os.environ.get("SATYA_AI_GM_LOG_LEVEL")
        or os.environ.get("LOG_LEVEL")
        or str(file_cfg.get("log_level") or "INFO")
    ).strip().upper()
    numeric_level = getattr(logging, raw_level, logging.INFO)

    satya_logger = logging.getLogger("satya_ml")
    satya_logger.setLevel(min(numeric_level, logging.INFO))
    has_stream = False
    has_file = False
    has_buffer = False
    for h in satya_logger.handlers:
        if isinstance(h, SatyaTurnLogBufferHandler):
            has_buffer = True
        elif isinstance(h, logging.FileHandler):
            has_file = True
            h.setLevel(numeric_level)
            h.setFormatter(SatyaContextLogFormatter())
        elif isinstance(h, logging.StreamHandler):
            has_stream = True
            h.setLevel(numeric_level)
            h.setFormatter(SatyaContextLogFormatter())

    if not has_stream:
        stream_handler = logging.StreamHandler()
        stream_handler.setLevel(numeric_level)
        stream_handler.setFormatter(SatyaContextLogFormatter())
        satya_logger.addHandler(stream_handler)

    if not has_file:
        try:
            ai_gm_log_path = get_logs_dir() / "ai-gm.log"
            file_handler = logging.FileHandler(ai_gm_log_path, encoding="utf-8")
            file_handler.setLevel(numeric_level)
            file_handler.setFormatter(SatyaContextLogFormatter())
            satya_logger.addHandler(file_handler)
        except OSError:
            pass

    if not has_buffer:
        satya_logger.addHandler(SatyaTurnLogBufferHandler())

    satya_logger.propagate = False

    if numeric_level <= logging.DEBUG and os.environ.get("SATYA_HTTPX_DEBUG") != "1":
        # Keep low-level HTTP socket frame noise at INFO unless explicitly requested
        logging.getLogger("httpcore").setLevel(logging.INFO)
        logging.getLogger("httpx").setLevel(logging.INFO)
    return logging.getLevelName(numeric_level).lower()


__all__ = [
    "BaseTurnEventPayload",
    "BodySizeLimitMiddleware",
    "SessionLockPool",
    "configure_agent_logging",
    "get_logs_dir",
    "resolve_turn_llm_config",
    "verify_service_auth",
]
