"""Hybrid Rust/Python Satya TTRPG engine package (`satya_py`).

Synchronizes and exposes the 4 Option B PyO3 extensions (`_core`, `_rules_book`, `_maps`,
`_campaign`) while organizing ergonomic typed domain helpers across:
- `satya_py.dice`
- `satya_py.combat`
- `satya_py.rules`
- `satya_py.maps`
- `satya_py.campaign`
- `satya_py.psyche`
- `satya_py.awakened`
- `satya_py.tech`
- `satya_py.schema`
- `satya_py.enums`
"""

from __future__ import annotations

import sys
from types import ModuleType
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from satya_py._campaign import *  # noqa: F403
    from satya_py._core import *  # noqa: F403
    from satya_py._maps import *  # noqa: F403
    from satya_py._rules_book import *  # noqa: F403

from satya_py._loader import ensure_all_extensions_loaded

_EXTENSIONS = ensure_all_extensions_loaded()
_core = _EXTENSIONS["_core"]
_rules_book = _EXTENSIONS["_rules_book"]
_maps = _EXTENSIONS["_maps"]
_campaign = _EXTENSIONS["_campaign"]

from satya_py import (  # noqa: E402
    awakened,
    campaign,
    combat,
    dice,
    enums,
    maps,
    psyche,
    rules,
    schema,
    tech,
)
from satya_py.rules import get_core_rules_cheatsheet  # noqa: E402
from satya_py.schema import list_wire_enum_codes, list_wire_enum_names  # noqa: E402

# Build an in-memory `satya_py._native` compatibility namespace so legacy callers
# (`from satya_py import _native`) aggregate all 4 Option B extensions without
# ever loading a stale `_native.pyd` locked on Windows.
_native = ModuleType("satya_py._native")
_native.__doc__ = "Unified compatibility namespace aggregating satya_py.{_core,_rules_book,_maps,_campaign}."
_EXPORT_NAMES: set[str] = set()
for _ext_mod in (_core, _rules_book, _maps, _campaign):
    for _attr in dir(_ext_mod):
        if _attr.startswith("_"):
            continue
        _val = getattr(_ext_mod, _attr)
        setattr(_native, _attr, _val)
        globals()[_attr] = _val
        _EXPORT_NAMES.add(_attr)

for _compat_name, _compat_fn in (
    ("get_core_rules_cheatsheet", get_core_rules_cheatsheet),
    ("list_wire_enum_codes", list_wire_enum_codes),
    ("list_wire_enum_names", list_wire_enum_names),
):
    setattr(_native, _compat_name, _compat_fn)
    globals()[_compat_name] = _compat_fn
    _EXPORT_NAMES.add(_compat_name)

_native.__all__ = sorted(_EXPORT_NAMES)  # type: ignore[attr-defined]
sys.modules["satya_py._native"] = _native

_SUBMODULES: tuple[str, ...] = (
    "awakened",
    "campaign",
    "combat",
    "dice",
    "enums",
    "maps",
    "psyche",
    "rules",
    "schema",
    "tech",
)

__all__ = sorted([*_EXPORT_NAMES, *_SUBMODULES])
