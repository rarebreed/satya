//! # `satya-maps-gen`
//!
//! Procedural sector generators, multi-floor interior/outdoor/zoning/urban grammars,
//! edge continuation stitching, world sector graph, and sector narrative manifests.

pub use satya_maps_core::{
    barrier_ballistics, map_dressing, map_surface_geom, map_surface_queries, tactical_map_edges,
    tactical_map_geom, tactical_map_inspect, tactical_map_reach, tactical_map_spatial,
};

pub mod tactical_map_ops {
    pub use crate::sector_dispatch::ensure_vector_map_ready;
    pub use satya_maps_core::tactical_map_ops::*;
}

pub mod tactical_map {
    pub use crate::map_continuation::*;
    pub use crate::map_world_graph::{
        NeighborSectorSpec, compute_sector_boundary_profile, preview_continuation_tooltip,
        select_neighbor_sector_transition,
    };
    pub use crate::sector_dispatch::*;
    pub use satya_maps_core::tactical_map::*;
}

pub mod map_continuation;
pub mod map_continuation_ribbons;
pub mod map_estate_grammars;
pub mod map_gen_agro_industrial;
pub mod map_gen_awakened;
pub mod map_gen_civic_retail;
pub mod map_gen_commercial;
pub(crate) mod map_gen_common;
pub mod map_gen_residential;
pub mod map_gen_restaurants;
pub mod map_gen_urban_cqb;
pub mod map_gen_zoning;
pub mod map_home_floorplan;
pub mod map_interior_gen;
pub mod map_interior_topologies;
pub mod map_narrative_manifest;
pub mod map_outdoor_gen;
pub mod map_outdoor_natural;
pub mod map_pool_spa_gen;
pub mod map_restroom_gen;
pub mod map_room_furnish;
pub mod map_sector_gen;
pub mod map_sector_scifi;
pub mod map_urban_grammars;
pub mod map_world_graph;
pub mod map_world_transitions;
pub mod sector_dispatch;

pub use map_narrative_manifest::*;
pub use sector_dispatch::{
    SectorPresetGenExt, build_procedural_map_request, build_procedural_map_request_with_options,
    generate_procedural_sector, generate_procedural_sector_with_options,
};

#[cfg(test)]
mod tests_map_world;
#[cfg(test)]
mod tests_tactical_map;
