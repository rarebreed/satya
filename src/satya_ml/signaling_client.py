"""Shared HTTP signaling client, service auth headers, and `config/ai.toml` config loader."""

from __future__ import annotations

import base64
from collections.abc import Iterator
from contextlib import contextmanager
from contextvars import ContextVar
from dataclasses import dataclass
from functools import lru_cache
import logging
import os
from pathlib import Path
import ssl
import sys
import tomllib
from typing import Any, Final
import urllib.parse

import httpx

logger = logging.getLogger(__name__)

_MAX_TLS_CERT_B64_CHARS: Final[int] = 12_288

OFFLINE_SIGNALING_VALUES: Final[frozenset[str]] = frozenset(
    {"", "0", "false", "none", "off", "offline", "disabled"}
)
_OFFLINE_OVERRIDE_VAR: ContextVar[bool | None] = ContextVar(
    "satya_offline_signaling_override", default=None
)
_BRIDGE_OVERRIDE_VAR: ContextVar[tuple[str, str] | None] = ContextVar(
    "satya_agent_bridge_override", default=None
)


@dataclass(frozen=True, slots=True)
class _SignalingTransportHint:
    tls_enabled: bool = False
    port: int | None = None
    leaf_cert_der: bytes | None = None


_TRANSPORT_HINT_VAR: ContextVar[_SignalingTransportHint | None] = ContextVar(
    "satya_signaling_transport_hint", default=None
)


def _parse_bool_hint(value: bool | str | None) -> bool:
    if isinstance(value, bool):
        return value
    if isinstance(value, str):
        return value.strip().lower() in {"1", "true", "yes", "on"}
    return False


def _parse_port_hint(value: int | str | None) -> int | None:
    if isinstance(value, bool) or value is None:
        return None
    try:
        parsed = int(str(value).strip())
    except ValueError:
        return None
    return parsed if 1 <= parsed <= 65535 else None


def _parse_leaf_cert_b64(value: str | None) -> bytes | None:
    if not isinstance(value, str):
        return None
    raw = value.strip()
    if not raw or len(raw) > _MAX_TLS_CERT_B64_CHARS:
        return None
    try:
        decoded = base64.b64decode(raw, validate=True)
    except ValueError:
        return None
    return decoded or None


@contextmanager
def signaling_transport_scope(
    *,
    tls_enabled: bool | str | None = None,
    port: int | str | None = None,
    leaf_cert_b64: str | None = None,
) -> Iterator[None]:
    """Scope authenticated loopback HTTPS transport metadata for signaling callbacks in this turn."""
    parsed_tls = _parse_bool_hint(tls_enabled)
    parsed_port = _parse_port_hint(port)
    parsed_der = _parse_leaf_cert_b64(leaf_cert_b64)
    if not parsed_tls and parsed_port is None and parsed_der is None:
        yield
        return
    tok = _TRANSPORT_HINT_VAR.set(
        _SignalingTransportHint(
            tls_enabled=parsed_tls,
            port=parsed_port,
            leaf_cert_der=parsed_der,
        )
    )
    try:
        yield
    finally:
        _TRANSPORT_HINT_VAR.reset(tok)


@contextmanager
def offline_signaling_scope(enabled: bool = True) -> Iterator[None]:
    """Temporarily force `signaling_base_url()` offline (`""`) for the current execution context."""
    tok = _OFFLINE_OVERRIDE_VAR.set(True if enabled else False)
    try:
        yield
    finally:
        _OFFLINE_OVERRIDE_VAR.reset(tok)


@contextmanager
def signaling_agent_scope(base_url: str, agent_token: str) -> Iterator[None]:
    """Scope outbound signaling HTTP callbacks and bearer auth to a cloud bridge `(base_url, agent_token)`."""
    clean_url = (base_url or "").strip().rstrip("/")
    clean_tok = (agent_token or "").strip()
    if not clean_url or not clean_tok:
        raise ValueError("Both base_url and agent_token are required for signaling_agent_scope")
    tok = _BRIDGE_OVERRIDE_VAR.set((clean_url, clean_tok))
    try:
        yield
    finally:
        _BRIDGE_OVERRIDE_VAR.reset(tok)


def repo_root() -> Path:
    """Return the workspace repository root directory."""
    return Path(__file__).resolve().parent.parent.parent


def load_ai_gm_toml_config(root: Path | None = None) -> dict[str, Any]:
    """Load `[ai_gm]` defaults from `config/ai.toml` if present."""
    ai_toml_path = (root or repo_root()) / "config" / "ai.toml"
    if not ai_toml_path.exists():
        return {}
    try:
        raw = tomllib.loads(ai_toml_path.read_text(encoding="utf-8"))
        ai_gm_cfg = raw.get("ai_gm")
        return dict(ai_gm_cfg) if isinstance(ai_gm_cfg, dict) else {}
    except Exception:
        return {}


def signaling_base_url() -> str:
    """Resolve `SATYA_SIGNALING_URL` (`""` when explicitly disabled/offline)."""
    if _OFFLINE_OVERRIDE_VAR.get() is True:
        return ""
    bridge = _BRIDGE_OVERRIDE_VAR.get()
    if bridge is not None:
        return bridge[0]
    raw_env = os.environ.get("SATYA_SIGNALING_URL")
    hint = _TRANSPORT_HINT_VAR.get()
    if raw_env is not None:
        raw = raw_env.strip()
        if raw.lower() in OFFLINE_SIGNALING_VALUES:
            return ""
        if (
            hint is not None
            and hint.tls_enabled
            and raw.startswith("http://")
            and is_loopback_url(raw)
        ):
            raw = f"https://{raw.removeprefix('http://')}"
        return raw.rstrip("/")

    env_tls = bool(
        os.environ.get("SATYA_TLS_CERT", "").strip()
        and os.environ.get("SATYA_TLS_KEY", "").strip()
    )
    use_tls = (hint.tls_enabled if hint is not None else False) or env_tls
    port = hint.port if (hint is not None and hint.port is not None) else None
    if port is None:
        port = _parse_port_hint(os.environ.get("PORT")) or 3000
    scheme = "https" if use_tls else "http"
    return f"{scheme}://127.0.0.1:{port}"


def is_loopback_url(url: str) -> bool:
    """Return `True` if `url` resolves strictly to loopback (`127.0.0.1`, `localhost`, or `::1`)."""
    from urllib.parse import urlparse

    host = (urlparse((url or "").strip()).hostname or "").strip().lower()
    return host in {"127.0.0.1", "localhost", "::1"}


def httpx_timeout(url: str, timeout: float) -> Any:
    """Return an `httpx.Timeout` with fast loopback connect failure detection."""
    if is_loopback_url(url):
        connect_cap = 1.0 if url.startswith("https://") else 0.25
        return httpx.Timeout(timeout, connect=min(timeout, connect_cap))
    return timeout


def encode_path_segment(value: str, *, field_name: str = "segment") -> str:
    """Validate and percent-encode a single URL path segment (rejecting traversal/separators)."""
    cleaned = str(value or "").strip()
    if not cleaned or ".." in cleaned or "/" in cleaned or "\\" in cleaned:
        raise ValueError(f"Unsafe URL path {field_name}: {value!r}")
    return urllib.parse.quote(cleaned, safe="")


def build_signaling_url(
    base_url: str,
    *segments: str,
    query: dict[str, str] | None = None,
) -> str:
    """Construct a signaling URL with strictly encoded path segments and optional query parameters."""
    base = str(base_url or "").strip().rstrip("/")
    if not base:
        return ""
    encoded_segs = [encode_path_segment(seg) for seg in segments]
    url = f"{base}/{'/'.join(encoded_segs)}" if encoded_segs else base
    if query:
        filtered = {k: str(v) for k, v in query.items() if v is not None}
        if filtered:
            url = f"{url}?{urllib.parse.urlencode(filtered)}"
    return url


def _apply_pqc_tls13_policy(ctx: ssl.SSLContext) -> ssl.SSLContext:
    """Enforce TLS 1.3 minimum and PQ-preferred X25519MLKEM768 key exchange when OpenSSL supports it."""
    ctx.minimum_version = ssl.TLSVersion.TLSv1_3
    set_groups = getattr(ctx, "set_groups", None)
    if callable(set_groups):
        for group_spec in ("X25519MLKEM768:X25519", "X25519"):
            try:
                set_groups(group_spec)
                break
            except (ssl.SSLError, ValueError, OSError):
                continue
    return ctx


@lru_cache(maxsize=8)
def _cached_ssl_context(
    ca_file: str,
    tls_cert_file: str,
    leaf_cert_der: bytes | None,
    loopback: bool,
) -> ssl.SSLContext:
    if loopback and leaf_cert_der:
        ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
        ctx.check_hostname = True
        ctx.verify_mode = ssl.CERT_REQUIRED
        ctx.verify_flags |= ssl.VERIFY_X509_PARTIAL_CHAIN
        ctx.load_verify_locations(cadata=leaf_cert_der)
        return _apply_pqc_tls13_policy(ctx)

    ctx = ssl.create_default_context()
    try:
        import certifi

        certifi_bundle = certifi.where()
        if certifi_bundle and os.path.isfile(certifi_bundle):
            ctx.load_verify_locations(cafile=certifi_bundle)
    except ImportError:
        pass

    if sys.platform == "win32":
        for cert_bytes, encoding_type, trust in ssl.enum_certificates("ROOT"):
            if encoding_type != "x509_asn":
                continue
            if trust is True or (isinstance(trust, set) and "1.3.6.1.5.5.7.3.1" in trust):
                try:
                    ctx.load_verify_locations(cadata=cert_bytes)
                except ssl.SSLError:
                    pass

    if ca_file and os.path.isfile(ca_file):
        ctx.load_verify_locations(cafile=ca_file)

    if loopback and tls_cert_file and os.path.isfile(tls_cert_file):
        ctx.verify_flags |= ssl.VERIFY_X509_PARTIAL_CHAIN
        ctx.load_verify_locations(cafile=tls_cert_file)

    return _apply_pqc_tls13_policy(ctx)


def build_signaling_ssl_context(url: str) -> ssl.SSLContext | None:
    """Build a verified `ssl.SSLContext` for `https://` signaling callbacks, or `None` for plain HTTP."""
    if not url.startswith("https://"):
        return None
    ca_file = os.environ.get("SSL_CERT_FILE", "").strip()
    tls_cert_file = os.environ.get("SATYA_TLS_CERT", "").strip()
    hint = _TRANSPORT_HINT_VAR.get()
    leaf_cert_der = hint.leaf_cert_der if hint is not None else None
    return _cached_ssl_context(ca_file, tls_cert_file, leaf_cert_der, is_loopback_url(url))


def signaling_client_kwargs(url: str, timeout: float) -> dict[str, Any]:
    """Return `httpx.Client` keyword arguments for `url` (including verified SSL context on `https://`)."""
    kwargs: dict[str, Any] = {"timeout": httpx_timeout(url, timeout)}
    ssl_ctx = build_signaling_ssl_context(url)
    if ssl_ctx is not None:
        kwargs["verify"] = ssl_ctx
    return kwargs


def gm_service_token() -> str:
    """Resolve the shared internal GM/Player signaling service bearer token (empty if unconfigured)."""
    bridge = _BRIDGE_OVERRIDE_VAR.get()
    if bridge is not None:
        return bridge[1]
    for env_key in ("SATYA_AI_GM_SERVICE_TOKEN", "SATYA_GM_SERVICE_TOKEN"):
        env_tok = os.environ.get(env_key, "").strip()
        if env_tok:
            return env_tok
    cfg_tok = str(load_ai_gm_toml_config().get("service_token") or "").strip()
    return cfg_tok


def service_auth_headers(*, include_trace: bool = True) -> dict[str, str]:
    """Build standard internal service JSON headers with optional W3C trace context."""
    headers: dict[str, str] = {
        "Authorization": f"Bearer {gm_service_token()}",
        "Content-Type": "application/json",
    }
    if include_trace:
        from satya_ml.ai_gm.telemetry import current_trace_headers

        headers.update(current_trace_headers())
    return headers


def _extract_and_record_event_id(res_dict: dict[str, Any]) -> None:
    meta = res_dict.get("metadata")
    event_id = (
        str(meta["event_id"])
        if isinstance(meta, dict) and meta.get("event_id")
        else (str(res_dict["message_id"]) if res_dict.get("message_id") else "")
    )
    if event_id:
        from satya_ml.ai_gm.telemetry import record_emitted_event_id

        record_emitted_event_id(event_id)


def http_post_json_detailed(
    url: str,
    payload: dict[str, Any],
    timeout: float = 2.5,
    *,
    include_trace: bool = True,
    record_event_id: bool = True,
    client_cls: Any | None = None,
) -> tuple[dict[str, Any] | None, int | None, str | None]:
    """POST JSON to `url`, returning `(parsed_json, status_code, error_body)`."""
    if not url.startswith(("http://", "https://")):
        return None, None, "invalid_url"
    headers = service_auth_headers(include_trace=include_trace)
    eff_client = client_cls or httpx.Client
    try:
        with eff_client(**signaling_client_kwargs(url, timeout)) as client:
            resp = client.post(url, headers=headers, json=payload)
            if resp is None:
                return None, None, None
            if resp.status_code == 200:
                data = dict(resp.json())
                if record_event_id:
                    _extract_and_record_event_id(data)
                return data, 200, None
            return None, int(resp.status_code), (resp.text or f"HTTP {resp.status_code}")[:400]
    except Exception as exc:
        logger.debug("Signaling POST failed for %s: %s: %s", url, type(exc).__name__, exc)
        return None, None, f"{type(exc).__name__}: {exc}"[:400]


def http_post_json(
    url: str,
    payload: dict[str, Any],
    timeout: float = 2.5,
    *,
    include_trace: bool = True,
    record_event_id: bool = True,
    client_cls: Any | None = None,
) -> dict[str, Any] | None:
    """POST JSON to `url`, returning parsed JSON on 200 OK or `None` on error."""
    data, _, _ = http_post_json_detailed(
        url,
        payload,
        timeout=timeout,
        include_trace=include_trace,
        record_event_id=record_event_id,
        client_cls=client_cls,
    )
    return data


def http_get_json(
    url: str,
    timeout: float = 2.5,
    *,
    include_trace: bool = True,
    client_cls: Any | None = None,
) -> dict[str, Any] | None:
    """GET JSON from `url`, returning parsed JSON on 200 OK or `None` on failure."""
    if not url.startswith(("http://", "https://")):
        return None
    headers = service_auth_headers(include_trace=include_trace)
    eff_client = client_cls or httpx.Client
    try:
        with eff_client(**signaling_client_kwargs(url, timeout)) as client:
            resp = client.get(url, headers=headers)
            if resp is not None and resp.status_code == 200:
                return dict(resp.json())
    except Exception as exc:
        logger.debug("Signaling GET failed for %s: %s: %s", url, type(exc).__name__, exc)
        return None
    return None


def http_delete_json_detailed(
    url: str,
    timeout: float = 2.5,
    *,
    include_trace: bool = True,
    client_cls: Any | None = None,
) -> tuple[dict[str, Any] | None, int | None, str | None]:
    """DELETE JSON at `url`, returning `(parsed_json, status_code, error_body)`."""
    if not url.startswith(("http://", "https://")):
        return None, None, "invalid_url"
    headers = service_auth_headers(include_trace=include_trace)
    eff_client = client_cls or httpx.Client
    try:
        with eff_client(**signaling_client_kwargs(url, timeout)) as client:
            resp = client.delete(url, headers=headers)
            if resp is None:
                return None, None, None
            if resp.status_code == 200:
                return dict(resp.json()), 200, None
            return None, int(resp.status_code), (resp.text or f"HTTP {resp.status_code}")[:400]
    except Exception as exc:
        logger.debug("Signaling DELETE failed for %s: %s: %s", url, type(exc).__name__, exc)
        return None, None, f"{type(exc).__name__}: {exc}"[:400]


def http_delete_json(
    url: str,
    timeout: float = 2.5,
    *,
    include_trace: bool = True,
    client_cls: Any | None = None,
) -> dict[str, Any] | None:
    """DELETE `url`, returning parsed JSON on 200 OK or `None` on failure."""
    data, _, _ = http_delete_json_detailed(
        url,
        timeout=timeout,
        include_trace=include_trace,
        client_cls=client_cls,
    )
    return data


__all__ = [
    "OFFLINE_SIGNALING_VALUES",
    "build_signaling_ssl_context",
    "build_signaling_url",
    "encode_path_segment",
    "gm_service_token",
    "http_delete_json",
    "http_delete_json_detailed",
    "http_get_json",
    "http_post_json",
    "http_post_json_detailed",
    "httpx_timeout",
    "is_loopback_url",
    "load_ai_gm_toml_config",
    "offline_signaling_scope",
    "repo_root",
    "service_auth_headers",
    "signaling_base_url",
    "signaling_client_kwargs",
    "signaling_transport_scope",
]
