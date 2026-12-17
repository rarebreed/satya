"""Shared FastAPI server helpers, payload base class, auth verification, LLM resolution, and lock pools."""

from __future__ import annotations

from collections import OrderedDict
import hmac
import re
import threading
from typing import Any, Callable, cast

from fastapi import HTTPException
from pydantic import BaseModel, Field, field_validator

from satya_ml.ai_gm.models import SessionLlmConfig
from satya_ml.signaling_client import gm_service_token, load_ai_gm_toml_config

MAX_INTERNAL_BODY_BYTES = 4 * 1024 * 1024
_SLUG_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$")


def validate_identifier_slug(value: str, field_name: str = "identifier") -> str:
    """Validate path-safe identifiers (`session_id`, `player_user_id`), rejecting traversal and separators."""
    cleaned = str(value or "").strip()
    if not cleaned or ".." in cleaned or not _SLUG_RE.fullmatch(cleaned):
        raise ValueError(
            f"Invalid {field_name}: must match ^[A-Za-z0-9][A-Za-z0-9._-]{{0,127}}$ without '..'"
        )
    return cleaned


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
        response_started = False

        async def _guarded_send(msg: dict[str, Any]) -> None:
            nonlocal response_started
            if msg.get("type") == "http.response.start":
                response_started = True
            await send(msg)

        async def _guarded_receive() -> dict[str, Any]:
            nonlocal total_bytes
            msg = await receive()
            if msg.get("type") == "http.request":
                body = msg.get("body", b"")
                total_bytes += len(body)
                if total_bytes > self.max_body_bytes:
                    raise _PayloadTooLargeError()
            return msg

        try:
            await self.app(scope, _guarded_receive, _guarded_send)
        except _PayloadTooLargeError:
            if not response_started:
                await self._send_413(send)
            else:
                raise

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
    """Thread-safe key-scoped bounded LRU `threading.Lock` pool for turn serialization."""

    def __init__(self, *, max_locks: int = 2048) -> None:
        self._guard = threading.Lock()
        self._max_locks = max(1, int(max_locks))
        self._locks: OrderedDict[str, threading.Lock] = OrderedDict()

    def acquire_lock(self, key: str) -> threading.Lock:
        """Return or create the per-key `threading.Lock`, evicting oldest unlocked entries when full."""
        with self._guard:
            lock = self._locks.get(key)
            if lock is not None:
                self._locks.move_to_end(key)
                return lock
            if len(self._locks) >= self._max_locks:
                for old_key, old_lock in list(self._locks.items()):
                    if not old_lock.locked():
                        self._locks.pop(old_key, None)
                        if len(self._locks) < self._max_locks:
                            break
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

    @field_validator("session_id")
    @classmethod
    def _validate_session_id(cls, value: str) -> str:
        return validate_identifier_slug(value, "session_id")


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


__all__ = [
    "BaseTurnEventPayload",
    "BodySizeLimitMiddleware",
    "SessionLockPool",
    "resolve_turn_llm_config",
    "verify_service_auth",
]
