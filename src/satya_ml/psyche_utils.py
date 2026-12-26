"""Shared 9-axis Psyche extraction helper for Satya AI GM and AI Player agents."""

from __future__ import annotations

from collections.abc import Mapping
import re
from types import MappingProxyType
from typing import Any, Final

DEFAULT_PSYCHE_SCORES: Final[Mapping[str, int]] = MappingProxyType(
    {
        "opn": 10,
        "slf": 10,
        "blg": 10,
        "agg": 10,
        "ego": 10,
        "cnf": 10,
        "ext": 10,
        "trs": 10,
        "cps": 10,
    }
)

_PSYCHE_SUMMARY_RE: Final[re.Pattern[str]] = re.compile(
    r"\b(OPN|SLF|BLG|AGG|EGO|CNF|EXT|TRS|CPS)(?:\s*[:=]\s*|\s+)(\d+)",
    re.IGNORECASE,
)


def extract_9axis_psyche_scores(
    raw: Mapping[str, Any] | None,
    *,
    container_keys: tuple[str, ...] = ("psyche", "characteristics", "psyche_traits"),
    parse_top_level: bool = True,
    parse_summary: bool = True,
    legacy_signed_traits: bool = False,
) -> dict[str, int]:
    """Extract normalized `1..=20` 9-axis Psyche scores from character or NPC mappings."""
    out = dict(DEFAULT_PSYCHE_SCORES)
    if not isinstance(raw, Mapping):
        return out

    for container_key in container_keys:
        bucket = raw.get(container_key)
        if not isinstance(bucket, Mapping):
            continue
        for k, v in bucket.items():
            lk = str(k).strip().lower()
            if lk not in out or not isinstance(v, (int, float)) or isinstance(v, bool):
                continue
            iv = int(v)
            if (
                legacy_signed_traits
                and container_key == "psyche_traits"
                and -10 <= iv <= 10
                and "characteristics" not in raw
            ):
                out[lk] = max(1, min(20, 10 + iv))
            else:
                out[lk] = max(1, min(20, iv))

    if parse_top_level:
        for k in list(out):
            val = raw.get(k)
            if isinstance(val, (int, float)) and not isinstance(val, bool):
                out[k] = max(1, min(20, int(val)))

    if parse_summary:
        summary = raw.get("psyche_summary")
        if isinstance(summary, list):
            for entry in summary:
                for match in _PSYCHE_SUMMARY_RE.finditer(str(entry)):
                    out[match.group(1).lower()] = max(1, min(20, int(match.group(2))))

    return out
