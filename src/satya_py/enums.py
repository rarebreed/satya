"""Rust-driven `StrEnum` types synthesized dynamically from `satya_py` Rust wire catalogs."""

from __future__ import annotations

from collections.abc import Mapping
from enum import StrEnum
import re
from types import MappingProxyType
from typing import Any, Final

from satya_py.schema import (
    list_schema_dto_names,
    list_wire_enum_codes,
    list_wire_enum_names,
    normalize_combat_stance as _rust_normalize_combat_stance,
)


def enum_member_key(code: str) -> str:
    """Convert any Rust wire enum code string into a valid PEP-484 enum member identifier."""
    raw = (
        code
        if ("_" in code or code == code.upper() or code == code.lower())
        else re.sub(r"(?<=[a-z0-9])([A-Z])", r"_\1", code)
    )
    key = re.sub(r"[^A-Z0-9_]", "_", raw.upper())
    return f"_{key}" if key[:1].isdigit() else key


def _make_enum(cls_name: str, codes: list[str], doc: str) -> type[StrEnum]:
    enum_factory: Any = StrEnum
    cls: type[StrEnum] = enum_factory(cls_name, {enum_member_key(c): c for c in codes})
    cls.__module__ = __name__
    cls.__doc__ = doc
    return cls


SchemaDtoName: type[StrEnum] = _make_enum(
    "SchemaDtoName",
    list_schema_dto_names(),
    "Canonical `satya-schema` DTO names accepted by `validate_schema_dto`.",
)
WireEnumName: type[StrEnum] = _make_enum(
    "WireEnumName",
    list_wire_enum_names(),
    "Canonical Rust wire/coded enum names accepted by `list_wire_enum_codes`.",
)

_REGISTRY_MAP: dict[str, type[StrEnum]] = {}
for _enum_name in WireEnumName:
    _cls = _make_enum(
        _enum_name.value,
        list_wire_enum_codes(_enum_name.value),
        f"Typed `StrEnum` mirrored from Rust `{_enum_name.value}`.",
    )
    globals()[_enum_name.value] = _cls
    _REGISTRY_MAP[_enum_name.value] = _cls

RUST_ENUM_PARITY_MAP: Final[Mapping[str, type[StrEnum]]] = MappingProxyType(_REGISTRY_MAP)

CombatStance: type[StrEnum] = _REGISTRY_MAP["CombatStance"]


def normalize_combat_stance(
    raw: str | StrEnum | None,
    default: StrEnum = CombatStance("STABILITY"),
) -> StrEnum:
    """Normalize canonical or legacy stance strings into canonical `CombatStance` via Rust."""
    if isinstance(raw, CombatStance):
        return raw
    default_code = default.value if isinstance(default, StrEnum) else str(default)
    raw_arg = raw.value if isinstance(raw, StrEnum) else raw
    return CombatStance(_rust_normalize_combat_stance(raw_arg, default_code))


__all__ = sorted(
    [
        *_REGISTRY_MAP.keys(),
        "RUST_ENUM_PARITY_MAP",
        "SchemaDtoName",
        "WireEnumName",
        "enum_member_key",
        "normalize_combat_stance",
    ]
)
