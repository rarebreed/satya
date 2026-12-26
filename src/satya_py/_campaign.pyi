"""Auto-generated PEP 484 type stubs for the compiled Rust ``satya_py._campaign`` PyO3 extension."""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from typing import Any



# ---------------------------------------------------------------------------
# Motivational hook weaver, procedural/starter NPCs, lore visibility & campaign config (`hooks_and_npc_py.rs`)
# ---------------------------------------------------------------------------

def classify_lore_visibility_tier(rel_path: str, breadcrumb: str = "", content: str = "") -> str: ...
def compile_party_motivational_hooks(
    characters: Sequence[Any] | str,
    scene_context: Mapping[str, Any] | str | None = None,
    pack_id: str | None = None,
) -> dict[str, Any]: ...
def extract_character_lifepath_anchors(character: Mapping[str, Any] | str, index: int = 0) -> dict[str, Any]: ...
def find_starter_npc_entry(
    npc_id_or_name: str,
    npc_toml_path: str | None = None,
    pack_id: str | None = None,
    is_gm: bool = True,
) -> dict[str, Any]: ...
def generate_npc_profile(
    prompt: str,
    template: str | None = None,
    name_override: str | None = None,
    career_terms: int = 2,
    seed: int = 0,
    pack_id: str | None = None,
) -> dict[str, Any]: ...
def get_campaign_default_gm_docs(pack_name: str | None = None) -> list[dict[str, Any]]: ...
def get_campaign_player_setting_guardrails(pack_name: str | None = None) -> str: ...
def get_campaign_setting_hint(pack_name: str | None = None) -> str: ...
def get_embedded_campaign_config() -> dict[str, Any]: ...
def get_lore_visibility_markers() -> dict[str, Any]: ...
def list_wire_enum_codes(enum_name: str) -> list[str]: ...
def list_wire_enum_names() -> list[str]: ...
def load_starter_npc_entries(
    npc_toml_path: str | None = None,
    pack_id: str | None = None,
    is_gm: bool = True,
) -> list[dict[str, Any]]: ...
def resolve_awakened_faction_id(raw: str) -> str | None: ...


# ---------------------------------------------------------------------------
# Awakened AI substrates, L0/L1 cages, conspiracy ledgers, world clocks & tradecraft (`awakened_systems_py.rs`)
# ---------------------------------------------------------------------------

def default_polycrisis_district_state() -> dict[str, Any]: ...
def derive_dissenter_or_proxy_hook(
    faction_code: str | None = None,
    archetype_code: str | None = None,
    prompt: str = "",
    seed: int = 0,
) -> dict[str, Any]: ...
def evaluate_affective_vector_clamping(
    state: Mapping[str, Any] | str,
    mode_code: str,
    target_calm_pct: int = 85,
    quota_pressure_pct: int = 60,
    active_duration_min: float = 30.0,
) -> dict[str, Any]: ...
def evaluate_ambiguous_sentience_read(
    state: Mapping[str, Any] | str,
    psyche: Mapping[str, Any] | str,
    observer_successes: int = 1,
) -> dict[str, Any]: ...
def evaluate_cage_or_hunter_ai(
    state: Mapping[str, Any] | str,
    action_code: str,
    skill_n: int = 3,
    control_c: int = 12,
    roll_params: Mapping[str, Any] | str | None = None,
) -> dict[str, Any]: ...
def evaluate_four_bloc_political_economy(
    district: Mapping[str, Any] | str | None = None,
    trigger_code: str | None = None,
    economic_tier: str = "MIDDLE_CLASS",
    operational_heat: int = 2,
    intensity_pct: int = 60,
) -> dict[str, Any]: ...
def evaluate_polycrisis_grid_step(
    state: Mapping[str, Any] | str | None = None,
    mode_code: str | None = None,
    shard_draw_kw: int = 18,
    economic_tier: str | None = None,
    zoning: str | None = None,
) -> dict[str, Any]: ...
def evaluate_substrate_condition_impact(state: Mapping[str, Any] | str) -> dict[str, Any]: ...
def evaluate_synthetic_substrate_action(
    state: Mapping[str, Any] | str,
    action_code: str,
    intensity_pct: int = 70,
) -> dict[str, Any]: ...
def evaluate_tradecraft_channel(channel_code: str, params: Mapping[str, Any] | str | None = None) -> dict[str, Any]: ...
def seed_or_update_conspiracy_ledger(
    session_id: str,
    current_ledger: Mapping[str, Any] | str | None = None,
    update: Mapping[str, Any] | str | None = None,
) -> dict[str, Any]: ...
def seed_or_update_world_ledger(
    session_id: str,
    current_ledger: Mapping[str, Any] | str | None = None,
    update_req: Mapping[str, Any] | str | None = None,
    pack_id: str | None = None,
    campaign_tag: str | None = None,
) -> dict[str, Any]: ...
def seed_synthetic_substrate_state(entity_id: str, hint: str = "", seed: int = 0) -> dict[str, Any]: ...
