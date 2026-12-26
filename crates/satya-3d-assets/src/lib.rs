//! # `satya-3d-assets` — Thin Facade Over [`satya_3d_core`] and [`satya_3d_diorama`]

pub use satya_3d_core::{dice_3d, glb_model, glb_png, math};
pub use satya_3d_diorama::{
    diorama_mesh, dressing_geom, props_awakened, props_extra, props_lab_urban, props_packs,
    surfaces_geom,
};

pub use satya_3d_core::*;
pub use satya_3d_diorama::*;
