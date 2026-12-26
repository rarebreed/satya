"""Auto-generated PEP 484 type stubs for the compiled Rust ``satya_py._maps`` PyO3 extension."""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from typing import Any



# ---------------------------------------------------------------------------
# Continuous metric tactical maps, LoS/cover, ballistics, spatial edits & sprite catalogs (`tactical_map_py.rs`)
# ---------------------------------------------------------------------------

def check_tactical_token_collision(
    map_state: Mapping[str, Any] | str,
    x_m: float,
    y_m: float,
    radius_m: float = 0.3,
    floor_index: int | None = None,
) -> bool: ...
def compute_reachable_zone(
    map_state: Mapping[str, Any] | str,
    x_m: float,
    y_m: float,
    spd_eff: int = 10,
    hgt_m: float = 1.75,
    gait_code: str = "COMBAT_GLIDE",
    tick_budget: int = 4,
    floor_index: int | None = None,
    exclude_entity_id: str | None = None,
) -> dict[str, Any]: ...
def continue_procedural_map(
    map_state: Mapping[str, Any] | str,
    direction: str,
    seed: int | None = None,
    preset_override: str | None = None,
) -> dict[str, Any]: ...
def edit_map_feature(
    map_state: Mapping[str, Any] | str,
    action: Mapping[str, Any] | str,
    floor_index: int | None = None,
) -> dict[str, Any]: ...
def evaluate_ballistic_shot(
    map_state: Mapping[str, Any] | str,
    x1_m: float,
    y1_m: float,
    x2_m: float,
    y2_m: float,
    firearm_preset_id: str = "hk416_carbine_556",
    net_successes: int = 0,
    hit_frame_or_stud: bool = False,
    floor_index: int | None = None,
) -> dict[str, Any]: ...
def evaluate_passive_perceptions(
    map_state: Mapping[str, Any] | str,
    moved_entity_id: str,
    observers: Sequence[Any] | str,
    pins: Sequence[Any] | str | None = None,
) -> list[dict[str, Any]]: ...
def evaluate_spatial_blast_and_breach(
    map_state: Mapping[str, Any] | str,
    x_m: float,
    y_m: float,
    ordnance_code: str = "M67_FRAG",
    demolitions_net_successes: int = 0,
    apply_wall_breaches: bool = True,
    floor_index: int | None = None,
) -> dict[str, Any]: ...
def evaluate_tactical_los_and_cover(
    map_state: Mapping[str, Any] | str,
    x1_m: float,
    y1_m: float,
    x2_m: float,
    y2_m: float,
    floor_index: int | None = None,
) -> dict[str, Any]: ...
def evaluate_token_pairs_los_cover(map_state: Mapping[str, Any] | str, points: Sequence[tuple[float, float, int | None]]) -> list[dict[str, Any]]: ...
def extract_narrative_manifest(map_state: Mapping[str, Any] | str) -> dict[str, Any]: ...
def find_clear_token_positions_cm(map_state: Mapping[str, Any] | str, desired_positions_cm: Sequence[tuple[int, int, int | None]]) -> list[tuple[int, int]]: ...
def generate_procedural_sector(
    map_id: str,
    preset_or_theme: str,
    title: str | None = None,
    width: int | None = None,
    height: int | None = None,
    seed: int = 42,
    economic_tier: str | None = None,
    zoning: str | None = None,
    scale: str | None = None,
) -> dict[str, Any]: ...
def infer_sector_preset(text: str, default_preset: str | None = None, remap_scifi: bool = False) -> str: ...
def infer_token_model_preset(label: str, is_hidden: bool = False) -> str: ...
def inspect_tactical_map_point(
    map_state: Mapping[str, Any] | str,
    theme_name: str,
    x_m: float,
    y_m: float,
    floor_index: int | None = None,
) -> dict[str, Any] | None: ...
def list_battlemap_texture_specs() -> list[dict[str, Any]]: ...
def list_non_solid_prop_kinds() -> list[str]: ...
def list_prop_sprite_specs() -> list[dict[str, Any]]: ...
def list_token_sprite_specs() -> list[dict[str, Any]]: ...
def list_wire_enum_codes(enum_name: str) -> list[str]: ...
def list_wire_enum_names() -> list[str]: ...
def normalize_tactical_map(map_state: Mapping[str, Any] | str) -> dict[str, Any]: ...
def render_tactical_map_svg(
    map_state: Mapping[str, Any] | str,
    style: str | None = None,
    floor_index: int | None = None,
) -> str: ...
def resolve_tactical_token_destination_cm(
    map_state: Mapping[str, Any] | str,
    moving_entity_id: str,
    target_x_cm: int,
    target_y_cm: int,
    floor_index: int | None = None,
) -> tuple[int, int]: ...
def sanitize_tactical_map_for_player(map_state: Mapping[str, Any] | str) -> dict[str, Any]: ...
def switch_map_floor(map_state: Mapping[str, Any] | str, target_floor_index: int) -> dict[str, Any]: ...
