//! # `satya-maps`
//!
//! Thin backward-compatible facade over [`satya_maps_core`] (runtime geometry, LoS/cover,
//! reachability, barrier ballistics, dressing, and map sanitization) and [`satya_maps_gen`]
//! (procedural sector generators, continuation stitching, world graph, and narrative manifest).

pub use satya_maps_core::{
    barrier_ballistics, map_dressing, map_surface_geom, map_surface_queries, map_theme, tactical_map_edges,
    tactical_map_geom, tactical_map_inspect, tactical_map_reach, tactical_map_spatial,
};
pub use satya_maps_gen::{
    map_continuation, map_continuation_ribbons, map_estate_grammars, map_gen_agro_industrial,
    map_gen_awakened, map_gen_civic_retail, map_gen_commercial, map_gen_residential,
    map_gen_restaurants, map_gen_urban_cqb, map_gen_zoning, map_home_floorplan, map_interior_gen,
    map_interior_topologies, map_narrative_manifest, map_outdoor_gen, map_outdoor_natural,
    map_pool_spa_gen, map_restroom_gen, map_room_furnish, map_sector_gen, map_sector_scifi,
    map_urban_grammars, map_world_graph, map_world_transitions, sector_dispatch, tactical_map,
    tactical_map_ops,
};

pub use satya_maps_core::barrier_ballistics::*;
pub use satya_maps_core::map_dressing::*;
pub use satya_maps_core::map_surface_geom::*;
pub use satya_maps_core::map_theme::*;
pub use satya_maps_core::tactical_map::*;
pub use satya_maps_core::tactical_map_geom::*;
pub use satya_maps_core::tactical_map_ops::*;
pub use satya_maps_gen::map_narrative_manifest::*;
pub use satya_maps_gen::sector_dispatch::{
    SectorPresetGenExt, build_procedural_map_request, build_procedural_map_request_with_options,
    generate_procedural_sector, generate_procedural_sector_with_options,
};
