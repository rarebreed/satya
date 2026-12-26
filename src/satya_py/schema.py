"""Apache Avro schema registry, canonical `satya-schema` DTO normalization, validation, and typed contracts."""

from __future__ import annotations

from typing import TypedDict

from satya_py._loader import ensure_extension_loaded

_core = ensure_extension_loaded("_core")
_maps = ensure_extension_loaded("_maps")
_campaign = ensure_extension_loaded("_campaign")

from satya_py._core import (  # noqa: E402
    SchemaRegistry,
    apply_combat_tracker_update,
    is_campaign_default_id,
    list_schema_dto_names,
    load_ai_gm_config,
    normalize_character_sheet_record,
    normalize_combat_stance,
    schema_default_record,
    validate_provider_base_url,
    validate_schema_dto,
)
from satya_py._maps import normalize_tactical_map  # noqa: E402

_ENUM_OWNERS = (_core, _maps, _campaign)


def list_wire_enum_names() -> list[str]:
    """Return the sorted union of canonical wire enum names across `_core`, `_maps`, and `_campaign`."""
    names: set[str] = set()
    for mod in _ENUM_OWNERS:
        names.update(mod.list_wire_enum_names())
    return sorted(names)


def list_wire_enum_codes(enum_name: str) -> list[str]:
    """Resolve canonical wire codes for `enum_name` from `_core`, `_maps`, or `_campaign`."""
    last_err: ValueError | None = None
    for mod in _ENUM_OWNERS:
        try:
            return list(mod.list_wire_enum_codes(enum_name))
        except ValueError as exc:
            last_err = exc
    if last_err is not None:
        raise ValueError(
            f"Unknown wire enum '{enum_name}'; expected one of: {', '.join(list_wire_enum_names())}"
        ) from last_err
    raise ValueError(f"Unknown wire enum '{enum_name}'")


class CharacterCharacteristicsRecordDict(TypedDict):
    """Canonical Python representation matching `satya_schema::CharacterCharacteristicsRecord`."""

    spd: int
    for_stat: int
    dex: int
    kin: int
    hlt: int
    fit: int
    hgt_m: float
    mas_kg: float
    mem: int
    ana: int
    ins: int
    cre: int
    dis: int
    foc: int
    com: int
    pre: int
    elo: int
    sav: int
    bea: int
    wrm: int
    sig: int
    hea: int
    tac: int
    olf: int
    tas: int
    itu: int
    ego: int
    slf: int
    opn: int
    blg: int
    ext: int
    cnf: int
    agg: int
    trs: int
    cps: int


class CharacterAptitudesRecordDict(TypedDict):
    """Canonical Python representation matching `satya_schema::CharacterAptitudesRecord`."""

    apt_qnt: int
    apt_lng: int
    apt_bio: int
    apt_mec: int
    apt_cmp: int
    apt_kin: int
    apt_fin: int
    apt_art: int
    apt_soc: int


class AnatomicalZoneRecordDict(TypedDict):
    """Canonical Python representation matching `satya_schema::AnatomicalZoneRecord`."""

    location_code: str
    wound_tier: int
    bone_status: str
    bleed_grade: int


class CarriedEquipmentRecordDict(TypedDict):
    """Canonical Python representation matching `satya_schema::CarriedEquipmentRecord`."""

    item_kind: str
    item_id: str
    carry_slot: str
    container_id: str | None
    quantity: int
    custom_name: str | None
    custom_mass_grams: int | None
    notes: str | None


class CharacterAssetRefDict(TypedDict):
    """Canonical Python representation matching `satya_schema::CharacterAssetRef`."""

    asset_id: str
    asset_kind: str
    filename: str
    mime_type: str
    sha256_hex: str
    size_bytes: int
    created_at_us: int


class CharacterSheetRecordDict(TypedDict):
    """Canonical Python representation matching `satya_schema::CharacterSheetRecord`."""

    character_id: str
    owner_user_id: str
    version: int
    character_name: str
    callsign_or_role: str
    age_years: int
    origin_label: str
    campaign_sqm: int
    institutional_status: int
    street_cred: int
    debt_tier: int
    operational_heat: int
    granted_access_tags: list[str]
    stage_history: list[str]
    characteristics: CharacterCharacteristicsRecordDict
    aptitudes: CharacterAptitudesRecordDict
    skills: dict[str, int]
    equipped_ranged_ids: list[str]
    equipped_melee_codes: list[str]
    equipped_armor_codes: list[str]
    field_gear_ids: list[str]
    load_bearing_ids: list[str]
    carried_equipment: list[CarriedEquipmentRecordDict]
    hit_zones: list[AnatomicalZoneRecordDict]
    fatigue_level: int
    exertion_marks: int
    wound_shock_index: int
    blood_units_lost: float
    active_status_conditions: list[str]
    morale_state: str
    mental_trauma: str | None
    social_composure_lost: int
    social_wound: str | None
    psyche_drift_marks: int
    notes: str | None
    lifepath_config_json: str | None
    assets: list[CharacterAssetRefDict]
    verification_status: str
    sp_budget_valid: bool
    dag_prereqs_valid: bool
    audit_violations: list[str]
    content_sha256: str
    server_signature_hex: str | None
    updated_at_us: int
    faction_id: str | None
    faction_archetype: str | None
    miniature_preset: str | None
    miniature_color_hex: str | None


__all__ = [
    "AnatomicalZoneRecordDict",
    "CarriedEquipmentRecordDict",
    "CharacterAptitudesRecordDict",
    "CharacterAssetRefDict",
    "CharacterCharacteristicsRecordDict",
    "CharacterSheetRecordDict",
    "SchemaRegistry",
    "apply_combat_tracker_update",
    "is_campaign_default_id",
    "list_schema_dto_names",
    "list_wire_enum_codes",
    "list_wire_enum_names",
    "load_ai_gm_config",
    "normalize_character_sheet_record",
    "normalize_combat_stance",
    "normalize_tactical_map",
    "schema_default_record",
    "validate_provider_base_url",
    "validate_schema_dto",
]
