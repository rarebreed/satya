"""Shared LangChain / LangGraph helpers reusable across `ai_gm` and `ai_player`.

Zero imports from `satya_ml.ai_gm` or `satya_ml.ai_player` so both leaf agents can share
`tool`, `extract_ai_message_text`, `count_turn_tool_rounds`, and `report_trajectory_to_rust`
without cross-leaf dependencies or import cycles.
"""

from __future__ import annotations

from collections.abc import Callable, Collection, Sequence
import inspect
from typing import Any

from langchain_core.messages import AIMessage, BaseMessage, HumanMessage

from satya_ml.signaling_client import http_post_json, signaling_base_url

try:
    from langchain_core.tools import tool
except ImportError:  # pragma: no cover

    class _FallbackToolWrapper:
        def __init__(self, fn: Callable[..., Any], args_schema: type[Any] | None = None) -> None:
            self._fn = fn
            self.func = fn
            self.name = getattr(fn, "__name__", "tool")
            self.__doc__ = getattr(fn, "__doc__", "")
            self.description = str(getattr(fn, "__doc__", "") or "")
            self.args_schema = args_schema
            if args_schema is not None and hasattr(args_schema, "model_fields"):
                self.args = {k: {"title": k} for k in args_schema.model_fields}
            else:
                self.args = {p: {"title": p} for p in inspect.signature(fn).parameters}

        def __call__(self, *args: Any, **kwargs: Any) -> Any:
            return self._fn(*args, **kwargs)

        def invoke(self, input_dict: dict[str, Any]) -> Any:
            if self.args_schema is not None and hasattr(self.args_schema, "model_validate"):
                validated = self.args_schema.model_validate(input_dict)
                kwargs = {k: getattr(validated, k) for k in self.args_schema.model_fields}
                return self._fn(**kwargs)
            return self._fn(**input_dict)

    def tool(fn: Any = None, *, args_schema: type[Any] | None = None, **_kwargs: Any) -> Any:
        if fn is None:
            return lambda f: _FallbackToolWrapper(f, args_schema=args_schema)
        return _FallbackToolWrapper(fn, args_schema=args_schema)


def extract_ai_message_text(msg: BaseMessage) -> str:
    """Extract visible text from an `AIMessage`, falling back to `reasoning_content` if `content` is empty."""
    raw = getattr(msg, "content", None)
    if isinstance(raw, str):
        text = raw.strip()
        if text:
            return text
    elif isinstance(raw, list):
        visible_parts: list[str] = []
        thinking_parts: list[str] = []
        for item in raw:
            if isinstance(item, str) and item.strip():
                visible_parts.append(item.strip())
            elif isinstance(item, dict):
                block_type = str(item.get("type") or "").strip().lower()
                if block_type in {"thinking", "reasoning", "thought"}:
                    txt = str(
                        item.get("thinking") or item.get("text") or item.get("content") or ""
                    ).strip()
                    if txt:
                        thinking_parts.append(txt)
                else:
                    txt = str(item.get("text") or item.get("content") or "").strip()
                    if txt:
                        visible_parts.append(txt)
        if visible_parts:
            return "\n".join(visible_parts)
        if thinking_parts:
            return "\n".join(thinking_parts)
    elif raw is not None:
        text = str(raw).strip()
        if text:
            return text

    add_kw = getattr(msg, "additional_kwargs", None)
    if isinstance(add_kw, dict):
        reasoning_txt = str(add_kw.get("reasoning_content") or add_kw.get("thinking") or "").strip()
        if reasoning_txt:
            return reasoning_txt
    return ""


def count_turn_tool_rounds(
    messages: Sequence[BaseMessage],
    *,
    ignored_tool_names: Collection[str] = (),
) -> int:
    """Count non-ignored tool-calling rounds executed since the last `HumanMessage`."""
    rounds = 0
    for msg in reversed(messages):
        if isinstance(msg, HumanMessage):
            break
        if isinstance(msg, AIMessage):
            tcs = getattr(msg, "tool_calls", None) or []
            if any(tc.get("name") not in ignored_tool_names for tc in tcs):
                rounds += 1
    return rounds


def report_trajectory_to_rust(
    session_id: str,
    payload: dict[str, Any],
    *,
    base_url_fn: Callable[[], str] | None = None,
    client_cls: Any | None = None,
) -> None:
    """Emit an `AiGmTrajectoryEvent` to `POST /api/gm/sessions/:id/trajectory` (Topic 8)."""
    base = (base_url_fn or signaling_base_url)()
    if not base:
        return
    http_post_json(
        f"{base}/api/gm/sessions/{session_id}/trajectory",
        payload,
        timeout=2.0,
        record_event_id=False,
        client_cls=client_cls,
    )


__all__ = [
    "count_turn_tool_rounds",
    "extract_ai_message_text",
    "report_trajectory_to_rust",
    "tool",
]
