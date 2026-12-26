//! # `satya-3d-diorama` — Procedural 3D Tactical Diorama, Props & Surfaces
//!
//! Pure 3D geometry builders consuming `satya-3d-core` primitives and `satya-maps-core` schemas/themes
//! with zero `satya-map-art`, `web-sys`, or `wgpu` dependencies.

pub mod diorama_mesh;
pub mod dressing_geom;
pub mod props_awakened;
pub mod props_extra;
pub mod props_lab_urban;
pub mod props_packs;
pub mod surfaces_geom;

pub use diorama_mesh::*;
pub use dressing_geom::*;
pub use props_awakened::*;
pub use props_extra::*;
pub use surfaces_geom::*;
