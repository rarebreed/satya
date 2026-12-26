"""Continuous metric tactical maps, LoS/cover, ballistics, and sprite catalogs backed by Rust (`satya_py._maps`)."""

from __future__ import annotations

from satya_py._loader import ensure_extension_loaded

ensure_extension_loaded("_maps")

from satya_py._maps import (  # noqa: E402
    check_tactical_token_collision,
    compute_reachable_zone,
    continue_procedural_map,
    edit_map_feature,
    evaluate_ballistic_shot,
    evaluate_passive_perceptions,
    evaluate_spatial_blast_and_breach,
    evaluate_tactical_los_and_cover,
    evaluate_token_pairs_los_cover,
    extract_narrative_manifest,
    find_clear_token_positions_cm,
    generate_procedural_sector,
    infer_sector_preset,
    infer_token_model_preset,
    inspect_tactical_map_point,
    list_battlemap_texture_specs,
    list_non_solid_prop_kinds,
    list_prop_sprite_specs,
    list_token_sprite_specs,
    normalize_tactical_map,
    render_tactical_map_svg,
    resolve_tactical_token_destination_cm,
    sanitize_tactical_map_for_player,
    switch_map_floor,
)

check_token_collision = check_tactical_token_collision
resolve_token_destination_cm = resolve_tactical_token_destination_cm
evaluate_los_and_cover = evaluate_tactical_los_and_cover
inspect_map_point = inspect_tactical_map_point

__all__ = [
    "check_tactical_token_collision",
    "check_token_collision",
    "compute_reachable_zone",
    "continue_procedural_map",
    "edit_map_feature",
    "evaluate_ballistic_shot",
    "evaluate_los_and_cover",
    "evaluate_passive_perceptions",
    "evaluate_spatial_blast_and_breach",
    "evaluate_tactical_los_and_cover",
    "evaluate_token_pairs_los_cover",
    "extract_narrative_manifest",
    "find_clear_token_positions_cm",
    "generate_procedural_sector",
    "infer_sector_preset",
    "infer_token_model_preset",
    "inspect_map_point",
    "inspect_tactical_map_point",
    "list_battlemap_texture_specs",
    "list_non_solid_prop_kinds",
    "list_prop_sprite_specs",
    "list_token_sprite_specs",
    "normalize_tactical_map",
    "render_tactical_map_svg",
    "resolve_tactical_token_destination_cm",
    "resolve_token_destination_cm",
    "sanitize_tactical_map_for_player",
    "switch_map_floor",
]
