//! # `satya-3d-core` — Pure 3D Math, WGSL Shaders, `.glb`/PNG Codecs & Polyhedral Dice
//!
//! Zero `satya-maps*`, zero `satya-map-art`, zero `web-sys`/`wgpu`.

pub mod dice_3d;
pub mod glb_model;
pub mod glb_png;
pub mod math;

pub use dice_3d::*;
pub use glb_model::*;
pub use glb_png::*;
pub use math::*;
