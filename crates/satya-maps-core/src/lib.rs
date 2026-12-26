//! # `satya-maps-core`
//!
//! Runtime continuous metric (`f32` m / `i32` cm) battlemap structures, prop/surface geometry,
//! analytical LoS/cover, FOV cones, gait reachability, spatial collision index, and barrier ballistics.

pub mod barrier_ballistics;
pub mod map_dressing;
pub mod map_surface_geom;
pub mod map_surface_queries;
pub mod map_theme;
pub mod tactical_map;
pub mod tactical_map_edges;
pub mod tactical_map_geom;
pub mod tactical_map_inspect;
pub mod tactical_map_ops;
pub mod tactical_map_reach;
pub mod tactical_map_spatial;

pub use barrier_ballistics::*;
pub use map_dressing::*;
pub use map_surface_geom::*;
pub use map_theme::*;
pub use tactical_map::*;
pub use tactical_map_geom::*;
pub use tactical_map_ops::*;
