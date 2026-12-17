"""Multi-provider LLM factory and ephemeral BYOK configuration for the Satya AI GM."""

from __future__ import annotations

from collections.abc import Mapping
from dataclasses import dataclass, field
import ipaddress
import os
import re
import socket
import ssl
from types import MappingProxyType
from typing import Any, Final, Literal
import urllib.parse
from urllib.parse import urlparse

import httpx

from satya_ml.session_store import GM_SESSION_REGISTRY, SessionStore

ProviderName = Literal["ollama", "google_genai", "openai", "anthropic"]

_ORIG_CREATE_DEFAULT_CONTEXT = ssl.create_default_context
_SAFE_MODEL_ID_RE: Final[re.Pattern[str]] = re.compile(r"^[A-Za-z0-9._:/-]{1,128}$")


def validate_model_id(raw_model_id: str) -> str:
    """Validate an LLM `model_id` against safe characters without path traversal segments."""
    cleaned = str(raw_model_id or "").strip()
    if (
        not cleaned
        or ".." in cleaned
        or cleaned.startswith("/")
        or "\\" in cleaned
        or "?" in cleaned
        or "#" in cleaned
        or not _SAFE_MODEL_ID_RE.fullmatch(cleaned)
    ):
        raise ValueError(f"Unsafe model_id {raw_model_id!r}")
    return cleaned


def _harden_ssl_context(
    purpose: ssl.Purpose = ssl.Purpose.SERVER_AUTH,
    *,
    cafile: str | bytes | os.PathLike[Any] | None = None,
    capath: str | bytes | os.PathLike[Any] | None = None,
    cadata: str | bytes | None = None,
) -> ssl.SSLContext:
    """Create an SSLContext enforcing TLS 1.3 minimum and best-effort X25519MLKEM768 key exchange."""
    try:
        ctx = _ORIG_CREATE_DEFAULT_CONTEXT(
            purpose=purpose,
            cafile=cafile,
            capath=capath,
            cadata=cadata,
        )
    except PermissionError:
        env_ca = os.environ.get("SSL_CERT_FILE")
        if cafile is not None and env_ca and os.fspath(cafile) == env_ca:
            ctx = _ORIG_CREATE_DEFAULT_CONTEXT(
                purpose=purpose,
                cafile=None,
                capath=capath,
                cadata=cadata,
            )
        else:
            raise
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


if getattr(ssl.create_default_context, "__name__", "") != "_harden_ssl_context":
    ssl.create_default_context = _harden_ssl_context  # type: ignore[assignment]


def redact_api_key(api_key: str | None) -> str:
    """Return a masked representation of an API key that is safe for logs/diagnostics."""
    if not api_key:
        return "<none>"
    return "[REDACTED_BYOK_KEY]"


@dataclass(frozen=True)
class SessionLlmConfig:
    """Per-session LLM provider configuration for the AI GM."""

    provider: ProviderName = "ollama"
    model_id: str = "gemma4:12b"
    vision_model_id: str | None = "gemma4:12b"
    temperature: float = 0.35
    base_url: str | None = "http://127.0.0.1:11434"
    num_ctx: int = 16384
    num_predict: int = 2048
    reasoning: bool | None = False
    thinking_level: str | None = None
    # Ephemeral BYOK key injected per-turn from satya-signaling memory; excluded from repr().
    api_key: str | None = field(default=None, repr=False)

    def target_model_id(self, *, for_vision: bool = False) -> str:
        """Resolve the effective model identifier for text/tool turns vs. multimodal vision turns."""
        if for_vision and self.vision_model_id:
            return self.vision_model_id
        return self.model_id


_LOOPBACK_HOSTS = frozenset({"127.0.0.1", "localhost", "::1"})
_OFFICIAL_PROVIDER_HOSTS: dict[str, frozenset[str]] = {
    "openai": frozenset({"api.openai.com"}),
    "anthropic": frozenset({"api.anthropic.com"}),
    "google_genai": frozenset({"generativelanguage.googleapis.com"}),
    "ollama": _LOOPBACK_HOSTS,
}


def _origin_of(raw_url: str) -> str:
    from urllib.parse import urlparse

    parsed = urlparse((raw_url or "").strip())
    scheme = (parsed.scheme or "").lower()
    netloc = (parsed.netloc or "").lower()
    return f"{scheme}://{netloc}" if scheme and netloc else ""


def _is_custom_non_loopback_base_url(provider: str, base_url: str | None) -> bool:
    raw = str(base_url or "").strip()
    if not raw:
        return False
    from urllib.parse import urlparse

    host = (urlparse(raw).hostname or "").strip().lower()
    if not host:
        return True
    if host in _LOOPBACK_HOSTS:
        return False
    return host not in _OFFICIAL_PROVIDER_HOSTS.get(provider, frozenset())


def _check_ip_safety(ip_obj: ipaddress.IPv4Address | ipaddress.IPv6Address, *, host: str, allow_loopback: bool) -> None:
    if isinstance(ip_obj, ipaddress.IPv6Address) and ip_obj.ipv4_mapped is not None:
        ip_obj = ip_obj.ipv4_mapped
    if (
        ip_obj.is_unspecified
        or ip_obj.is_link_local
        or ip_obj.is_multicast
        or ip_obj.is_reserved
    ):
        raise ValueError(
            f"Untrusted provider base_url host '{host}': link-local/metadata/unspecified/reserved IPs are forbidden"
        )
    if ip_obj.is_private and not (allow_loopback and ip_obj.is_loopback):
        raise ValueError(
            f"Untrusted provider base_url host '{host}': private/internal IP addresses are forbidden"
        )


def _validate_base_url_safety(
    provider: str,
    base_url: str | None,
    *,
    api_key: str | None = None,
) -> tuple[bool, str | None]:
    """Validate `base_url` against SSRF/metadata/untrusted hosts and classify whether it is custom.

    Returns `(is_custom_endpoint, validated_base_url)`.
    """
    raw = str(base_url or "").strip()
    if not raw:
        return False, None

    from satya_ml.signaling_client import load_ai_gm_toml_config

    parsed = urlparse(raw)
    scheme = (parsed.scheme or "").lower()
    if scheme not in {"http", "https"} or parsed.username or parsed.password:
        raise ValueError("Untrusted provider base_url: scheme must be http/https without embedded credentials")

    host = (parsed.hostname or "").strip().lower()
    if not host:
        raise ValueError("Untrusted provider base_url: missing hostname")
    if host not in _LOOPBACK_HOSTS and scheme != "https":
        raise ValueError(f"Untrusted provider base_url '{raw}': non-loopback endpoints must use https://")

    file_cfg = load_ai_gm_toml_config()
    raw_allowlist = file_cfg.get("allowed_provider_base_urls") or []
    allowed_origins = {
        _origin_of(str(u))
        for u in raw_allowlist
        if isinstance(u, str) and u.strip()
    }
    req_origin = _origin_of(raw)

    try:
        ip_obj = ipaddress.ip_address(host)
    except ValueError:
        ip_obj = None

    allow_loopback = host in _LOOPBACK_HOSTS or req_origin in allowed_origins
    if ip_obj is not None:
        _check_ip_safety(ip_obj, host=host, allow_loopback=allow_loopback)

    if provider == "ollama":
        default_ollama_origin = _origin_of(
            str(file_cfg.get("ollama_base_url") or os.environ.get("OLLAMA_HOST") or "http://127.0.0.1:11434")
        )
        if host not in _LOOPBACK_HOSTS and req_origin != default_ollama_origin and req_origin not in allowed_origins:
            raise ValueError(
                f"Untrusted Ollama base_url '{req_origin}': non-loopback Ollama endpoints must be allowlisted in allowed_provider_base_urls"
            )
        if ip_obj is None and host not in _LOOPBACK_HOSTS:
            try:
                for info in socket.getaddrinfo(host, None, type=socket.SOCK_STREAM):
                    resolved_ip = ipaddress.ip_address(str(info[4][0]).split("%", 1)[0])
                    _check_ip_safety(resolved_ip, host=host, allow_loopback=(req_origin in allowed_origins))
            except OSError:
                pass
        return False, raw

    official_hosts = _OFFICIAL_PROVIDER_HOSTS.get(provider, frozenset())
    if scheme == "https" and host in official_hosts:
        return False, raw

    # Non-official endpoints for cloud providers (INCLUDING loopback) are ALWAYS custom so server
    # environment API keys (`OPENAI_API_KEY`, etc.) are never forwarded to untrusted destinations.
    if not (api_key and api_key.strip()):
        raise ValueError("Explicit BYOK api_key is required when using a custom provider base_url")
    if host in _LOOPBACK_HOSTS and req_origin not in allowed_origins:
        raise ValueError(
            f"Untrusted provider base_url '{req_origin}' for provider '{provider}'; loopback endpoints for cloud providers must be allowlisted in allowed_provider_base_urls"
        )
    if host not in _LOOPBACK_HOSTS and req_origin not in allowed_origins:
        raise ValueError(
            f"Untrusted provider base_url '{req_origin}' for provider '{provider}'; add to allowed_provider_base_urls to permit"
        )
    if ip_obj is None and host not in _LOOPBACK_HOSTS:
        try:
            for info in socket.getaddrinfo(host, None, type=socket.SOCK_STREAM):
                resolved_ip = ipaddress.ip_address(str(info[4][0]).split("%", 1)[0])
                _check_ip_safety(resolved_ip, host=host, allow_loopback=False)
        except OSError:
            pass
    return True, raw


def build_gm_chat_model(cfg: SessionLlmConfig, *, for_vision: bool = False) -> Any:
    """Instantiate a LangChain BaseChatModel supporting tool-calling and multimodal inputs."""
    target_model = validate_model_id(cfg.target_model_id(for_vision=for_vision))
    custom_base, validated_base_url = _validate_base_url_safety(
        cfg.provider,
        cfg.base_url,
        api_key=cfg.api_key,
    )

    if cfg.provider == "ollama":
        from langchain_ollama import ChatOllama

        _, env_ollama_url = _validate_base_url_safety(
            "ollama",
            validated_base_url or os.environ.get("OLLAMA_HOST", "http://127.0.0.1:11434"),
        )
        return ChatOllama(
            model=target_model,
            base_url=env_ollama_url or "http://127.0.0.1:11434",
            temperature=cfg.temperature,
            num_ctx=cfg.num_ctx,
            num_predict=cfg.num_predict,
            reasoning=cfg.reasoning,
        )

    if custom_base and not (cfg.api_key and cfg.api_key.strip()):
        raise ValueError("Explicit BYOK api_key is required when using a custom provider base_url")

    if cfg.provider == "google_genai":
        from langchain_google_genai import ChatGoogleGenerativeAI

        api_key = cfg.api_key if custom_base else (
            cfg.api_key
            or os.environ.get("GOOGLE_API_KEY")
            or os.environ.get("GEMINI_API_KEY")
        )
        if not api_key:
            raise ValueError(
                "Missing API key for provider 'google_genai' (set GOOGLE_API_KEY or GEMINI_API_KEY, or pass a session BYOK key)"
            )
        kwargs: dict[str, Any] = {
            "model": target_model,
            "google_api_key": api_key,
            "temperature": cfg.temperature,
        }
        if validated_base_url:
            kwargs["base_url"] = validated_base_url
        if cfg.thinking_level and cfg.thinking_level.strip():
            kwargs["thinking_level"] = cfg.thinking_level.strip().lower()
        return ChatGoogleGenerativeAI(**kwargs)

    if cfg.provider == "openai":
        from langchain_openai import ChatOpenAI

        api_key = cfg.api_key if custom_base else (
            cfg.api_key or os.environ.get("OPENAI_API_KEY")
        )
        if not api_key:
            raise ValueError("Missing API key for provider 'openai'")
        openai_kwargs: dict[str, Any] = {
            "model": target_model,
            "api_key": api_key,
            "temperature": cfg.temperature,
        }
        if validated_base_url:
            openai_kwargs["base_url"] = validated_base_url
        return ChatOpenAI(**openai_kwargs)

    if cfg.provider == "anthropic":
        from langchain_anthropic import ChatAnthropic

        api_key = cfg.api_key if custom_base else (
            cfg.api_key or os.environ.get("ANTHROPIC_API_KEY")
        )
        if not api_key:
            raise ValueError("Missing API key for provider 'anthropic'")
        return ChatAnthropic(
            model_name=target_model,
            anthropic_api_key=api_key,
            temperature=cfg.temperature,
        )

    raise ValueError(f"Unsupported LLM provider: {cfg.provider}")


# Standard Paid Tier rates in USD per 1M tokens: (input, cached_input, output_incl_thinking).
_MODEL_PRICING_PER_1M_USD: Final[Mapping[str, tuple[float, float, float]]] = MappingProxyType(
    {
        "gemini-4-hydrogen": (1.50, 0.075, 7.50),
        "gemini-4-neon": (3.00, 0.15, 15.00),
        "gemini-4-argon": (4.00, 0.20, 20.00),
        "gemini-4-carbon": (4.00, 0.20, 20.00),
        "gemini-3.8-flash": (0.75, 0.075, 3.75),
        "gemini-3.6-flash": (0.75, 0.075, 3.75),
        "gemini-3.5-flash-lite": (0.10, 0.01, 0.40),
        "gemini-2.5-flash": (0.30, 0.03, 2.50),
        "gemini-2.5-pro": (1.25, 0.125, 10.00),
    }
)

_GOOGLE_AI_STUDIO_USAGE_URL: Final[str] = "https://aistudio.google.com/usage"
_CREDITS_API_NOTE: Final[str] = (
    "Google does not provide a Gemini API endpoint to query remaining Google AI Ultra or Prepay credit balances. "
    "Use the AI Studio Billing dashboard for your authoritative credit balance; figures above are estimated from provider usage_metadata."
)

_SESSION_USAGE_STORE: SessionStore[dict[str, Any]] = SessionStore(registry=GM_SESSION_REGISTRY)


def extract_usage_from_message(msg: Any) -> dict[str, int]:
    """Extract normalized token counts from a LangChain `AIMessage.usage_metadata` payload."""
    raw = getattr(msg, "usage_metadata", None)
    if not isinstance(raw, dict):
        return {
            "input_tokens": 0,
            "cached_tokens": 0,
            "output_tokens": 0,
            "thinking_tokens": 0,
        }
    input_tokens = int(raw.get("input_tokens") or 0)
    output_tokens = int(raw.get("output_tokens") or 0)
    in_details = raw.get("input_token_details")
    out_details = raw.get("output_token_details")
    cached_tokens = int(
        (in_details.get("cache_read") if isinstance(in_details, dict) else None)
        or raw.get("cached_tokens")
        or 0
    )
    thinking_tokens = int(
        (
            (out_details.get("reasoning") or out_details.get("thinking"))
            if isinstance(out_details, dict)
            else None
        )
        or 0
    )
    return {
        "input_tokens": max(0, input_tokens),
        "cached_tokens": max(0, cached_tokens),
        "output_tokens": max(0, output_tokens),
        "thinking_tokens": max(0, thinking_tokens),
    }


def estimate_usage_cost_usd(
    provider: str,
    model_id: str,
    *,
    input_tokens: int,
    cached_tokens: int = 0,
    output_tokens: int = 0,
) -> float | None:
    """Estimate turn cost in USD from token counts using published standard paid-tier rates."""
    norm_provider = (provider or "").strip().lower()
    if norm_provider == "ollama":
        return 0.0
    clean_model = (model_id or "").strip().lower()
    if clean_model.startswith("models/"):
        clean_model = clean_model[len("models/") :]
    matched_prefix = max(
        (prefix for prefix in _MODEL_PRICING_PER_1M_USD if clean_model.startswith(prefix)),
        key=len,
        default=None,
    )
    if matched_prefix is None:
        return None
    in_rate, cache_rate, out_rate = _MODEL_PRICING_PER_1M_USD[matched_prefix]
    clamped_cached = max(0, min(int(cached_tokens), int(input_tokens)))
    uncached_in = max(0, int(input_tokens) - clamped_cached)
    total_usd = (
        uncached_in * in_rate + clamped_cached * cache_rate + max(0, int(output_tokens)) * out_rate
    ) / 1_000_000.0
    return round(total_usd, 6)


def record_session_turn_usage(
    session_id: str,
    *,
    provider: str,
    model_id: str,
    input_tokens: int,
    cached_tokens: int,
    output_tokens: int,
    thinking_tokens: int,
    llm_calls: int,
    usage_estimated: bool,
) -> dict[str, Any]:
    """Record one completed AI GM turn's token usage and estimated USD spend for `session_id`."""
    turn_cost = estimate_usage_cost_usd(
        provider,
        model_id,
        input_tokens=input_tokens,
        cached_tokens=cached_tokens,
        output_tokens=output_tokens,
    )
    last_turn: dict[str, Any] = {
        "provider": provider,
        "model_id": model_id,
        "input_tokens": int(input_tokens),
        "cached_tokens": int(cached_tokens),
        "output_tokens": int(output_tokens),
        "thinking_tokens": int(thinking_tokens),
        "llm_calls": int(llm_calls),
        "estimated_cost_usd": turn_cost,
        "usage_estimated": bool(usage_estimated),
    }
    existing = _SESSION_USAGE_STORE.get(session_id)
    prev_totals = (existing or {}).get("session_totals") or {}
    prev_cost = prev_totals.get("estimated_cost_usd")
    if turn_cost is None and prev_cost is None:
        new_total_cost: float | None = None
    else:
        new_total_cost = round(float(prev_cost or 0.0) + float(turn_cost or 0.0), 6)
    session_totals: dict[str, Any] = {
        "turns": int(prev_totals.get("turns") or 0) + 1,
        "llm_calls": int(prev_totals.get("llm_calls") or 0) + int(llm_calls),
        "input_tokens": int(prev_totals.get("input_tokens") or 0) + int(input_tokens),
        "cached_tokens": int(prev_totals.get("cached_tokens") or 0) + int(cached_tokens),
        "output_tokens": int(prev_totals.get("output_tokens") or 0) + int(output_tokens),
        "thinking_tokens": int(prev_totals.get("thinking_tokens") or 0) + int(thinking_tokens),
        "estimated_cost_usd": new_total_cost,
    }
    _SESSION_USAGE_STORE[session_id] = {
        "last_turn": last_turn,
        "session_totals": session_totals,
    }
    return last_turn


def get_session_usage_summary(session_id: str) -> dict[str, Any]:
    """Return the last-turn and cumulative session token/spend ledger for `session_id`."""
    entry = _SESSION_USAGE_STORE.get(session_id) or {}
    return {
        "session_id": session_id,
        "last_turn": entry.get("last_turn"),
        "session_totals": entry.get("session_totals")
        or {
            "turns": 0,
            "llm_calls": 0,
            "input_tokens": 0,
            "cached_tokens": 0,
            "output_tokens": 0,
            "thinking_tokens": 0,
            "estimated_cost_usd": 0.0,
        },
        "billing_dashboard_url": _GOOGLE_AI_STUDIO_USAGE_URL,
        "credits_api_supported": False,
        "credits_api_note": _CREDITS_API_NOTE,
    }


def reset_session_usage(session_id: str | None = None) -> None:
    """Clear recorded token/spend ledgers for one session or all sessions."""
    _SESSION_USAGE_STORE.reset(session_id)


def _resolve_cloud_key(
    cfg: SessionLlmConfig,
    *,
    custom_base: bool,
    env_vars: tuple[str, ...],
) -> tuple[str | None, Literal["session_byok", "env", "none"]]:
    if cfg.api_key and cfg.api_key.strip():
        return cfg.api_key.strip(), "session_byok"
    if not custom_base:
        for var in env_vars:
            val = os.environ.get(var, "").strip()
            if val:
                return val, "env"
    return None, "none"


def verify_provider_credentials(
    cfg: SessionLlmConfig,
    *,
    client_cls: Any = None,
) -> dict[str, Any]:
    """Perform a zero-token-cost readiness check for `cfg` without logging or echoing raw API keys."""
    http_client_cls = client_cls or httpx.Client
    try:
        custom_base, validated_base_url = _validate_base_url_safety(
            cfg.provider,
            cfg.base_url,
            api_key=cfg.api_key,
        )
    except ValueError as exc:
        return {
            "ok": False,
            "provider": cfg.provider,
            "model_id": cfg.model_id,
            "key_source": "none",
            "detail": str(exc),
        }

    if cfg.provider == "ollama":
        _, raw_ollama_base = _validate_base_url_safety(
            "ollama",
            validated_base_url or os.environ.get("OLLAMA_HOST", "http://127.0.0.1:11434"),
        )
        base = (raw_ollama_base or "http://127.0.0.1:11434").rstrip("/")
        try:
            with http_client_cls(timeout=5.0) as client:
                resp = client.get(f"{base}/api/tags")
        except Exception as exc:
            return {
                "ok": False,
                "provider": cfg.provider,
                "model_id": cfg.model_id,
                "key_source": "local",
                "detail": f"Ollama endpoint unreachable at {base}: {exc}",
            }
        if resp.status_code != 200:
            return {
                "ok": False,
                "provider": cfg.provider,
                "model_id": cfg.model_id,
                "key_source": "local",
                "detail": f"Ollama returned HTTP {resp.status_code} from {base}/api/tags",
            }
        models = resp.json().get("models") or []
        names = {str(m.get("name") or "") for m in models if isinstance(m, dict)}
        has_model = cfg.model_id in names or any(n.split(":")[0] == cfg.model_id for n in names)
        detail = (
            f"Ollama ready at {base}; model '{cfg.model_id}' is installed."
            if has_model
            else f"Ollama reachable at {base}, but model '{cfg.model_id}' was not listed in /api/tags."
        )
        return {
            "ok": has_model,
            "provider": cfg.provider,
            "model_id": cfg.model_id,
            "key_source": "local",
            "detail": detail,
        }

    if cfg.provider == "google_genai":
        api_key, key_source = _resolve_cloud_key(
            cfg,
            custom_base=custom_base,
            env_vars=("GOOGLE_API_KEY", "GEMINI_API_KEY"),
        )
        if not api_key:
            return {
                "ok": False,
                "provider": cfg.provider,
                "model_id": cfg.model_id,
                "key_source": "none",
                "detail": (
                    "Missing Gemini API key. Paste a Google AI Studio Authorization Key in BYOK settings "
                    "or set GEMINI_API_KEY on the AI GM server."
                ),
            }
        base = (validated_base_url or "https://generativelanguage.googleapis.com").rstrip("/")
        clean_model = validate_model_id(cfg.model_id)
        if clean_model.startswith("models/"):
            clean_model = clean_model[len("models/") :]
        encoded_model = urllib.parse.quote(clean_model, safe="")
        try:
            with http_client_cls(timeout=10.0) as client:
                resp = client.get(
                    f"{base}/v1beta/models/{encoded_model}",
                    headers={"x-goog-api-key": api_key},
                )
        except Exception as exc:
            return {
                "ok": False,
                "provider": cfg.provider,
                "model_id": cfg.model_id,
                "key_source": key_source,
                "detail": f"Failed to reach Gemini API at {base}: {exc}",
            }
        if resp.status_code == 200:
            meta = resp.json() if hasattr(resp, "json") else {}
            disp = meta.get("displayName") or clean_model
            in_lim = meta.get("inputTokenLimit")
            ctx_note = f" ({int(in_lim):,} ctx)" if isinstance(in_lim, int) else ""
            return {
                "ok": True,
                "provider": cfg.provider,
                "model_id": clean_model,
                "key_source": key_source,
                "detail": f"Gemini API verified ({key_source}): {disp}{ctx_note}.",
            }
        if resp.status_code in {400, 401, 403}:
            return {
                "ok": False,
                "provider": cfg.provider,
                "model_id": clean_model,
                "key_source": key_source,
                "detail": (
                    f"Gemini API rejected key/request (HTTP {resp.status_code}). "
                    "Ensure you are using a Google AI Studio Authorization Key (unrestricted standard keys are rejected) "
                    "and that your Ultra credits / Cloud Billing project is linked."
                ),
            }
        if resp.status_code == 404:
            return {
                "ok": False,
                "provider": cfg.provider,
                "model_id": clean_model,
                "key_source": key_source,
                "detail": f"Gemini model '{clean_model}' was not found (HTTP 404). Try 'gemini-4-hydrogen' or 'gemini-4-argon'.",
            }
        return {
            "ok": False,
            "provider": cfg.provider,
            "model_id": clean_model,
            "key_source": key_source,
            "detail": f"Gemini API returned HTTP {resp.status_code} during verification.",
        }

    if cfg.provider == "openai":
        api_key, key_source = _resolve_cloud_key(
            cfg,
            custom_base=custom_base,
            env_vars=("OPENAI_API_KEY",),
        )
        if not api_key:
            return {
                "ok": False,
                "provider": cfg.provider,
                "model_id": cfg.model_id,
                "key_source": "none",
                "detail": "Missing OpenAI API key (pass session BYOK key or set OPENAI_API_KEY).",
            }
        base = (validated_base_url or "https://api.openai.com").rstrip("/")
        clean_model = validate_model_id(cfg.model_id)
        encoded_model = urllib.parse.quote(clean_model, safe="")
        try:
            with http_client_cls(timeout=10.0) as client:
                resp = client.get(
                    f"{base}/v1/models/{encoded_model}",
                    headers={"Authorization": f"Bearer {api_key}"},
                )
        except Exception as exc:
            return {
                "ok": False,
                "provider": cfg.provider,
                "model_id": cfg.model_id,
                "key_source": key_source,
                "detail": f"Failed to reach OpenAI endpoint {base}: {exc}",
            }
        ok = resp.status_code == 200
        return {
            "ok": ok,
            "provider": cfg.provider,
            "model_id": cfg.model_id,
            "key_source": key_source,
            "detail": (
                f"OpenAI API verified ({key_source}): {cfg.model_id}."
                if ok
                else f"OpenAI verification returned HTTP {resp.status_code}."
            ),
        }

    if cfg.provider == "anthropic":
        api_key, key_source = _resolve_cloud_key(
            cfg,
            custom_base=custom_base,
            env_vars=("ANTHROPIC_API_KEY",),
        )
        if not api_key:
            return {
                "ok": False,
                "provider": cfg.provider,
                "model_id": cfg.model_id,
                "key_source": "none",
                "detail": "Missing Anthropic API key (pass session BYOK key or set ANTHROPIC_API_KEY).",
            }
        return {
            "ok": True,
            "provider": cfg.provider,
            "model_id": cfg.model_id,
            "key_source": key_source,
            "detail": f"Anthropic key loaded ({key_source}); ready for {cfg.model_id}.",
        }

    return {
        "ok": False,
        "provider": cfg.provider,
        "model_id": cfg.model_id,
        "key_source": "none",
        "detail": f"Unsupported LLM provider: {cfg.provider}",
    }
