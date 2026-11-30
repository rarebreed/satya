//! Synchronized 3D WebGPU (`wgpu`) Polyhedral Dice Wasm/DOM Bridge (`dice_3d`).
//!
//! Pure polyhedral mesh generation, numeral atlas, deterministic physics, camera, and palettes
//! live in `satya_3d_assets::dice_3d`; WebGPU two-pass rendering and canvas interaction live in
//! [`crate::wasm_client::dice_3d_wgpu`].

pub use crate::wasm_client::dice_3d_wgpu::*;
pub use satya_3d_assets::dice_3d::*;
