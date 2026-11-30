//! # `satya-3d-assets` — Pure 3D Math, WGSL Shaders, `.glb`/PNG Codecs, Dice & Diorama Meshes
//!
//! Zero `web-sys` / `wasm-bindgen` / `wgpu` runtime / `leptos` dependencies. Houses the shared
//! 3D math, `OrbitOrthoCamera`, `SHARED_GLB_DIORAMA_WGSL` and `DICE_WGSL_SHADER` shader sources
//! (validated offline via `naga`), glTF 2.0 `.glb` + PNG decoders/encoders, procedural polyhedral
//! dice meshes + numeral atlas + deterministic physics, and 3D tactical diorama + prop builders.

pub mod dice_3d;
pub mod diorama_mesh;
pub mod dressing_geom;
pub mod glb_model;
pub mod glb_png;
pub mod math;
pub mod props_awakened;
pub mod props_extra;
pub mod props_lab_urban;
pub mod props_packs;
pub mod surfaces_geom;

pub use dice_3d::*;
pub use diorama_mesh::*;
pub use dressing_geom::*;
pub use glb_model::*;
pub use glb_png::*;
pub use math::*;
pub use props_awakened::*;
pub use props_extra::*;
pub use surfaces_geom::*;
