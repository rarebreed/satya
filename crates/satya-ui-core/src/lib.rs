//! # `satya-ui-core` — Pure-Rust SSR/Client UI Domain Models, State & HTML/SVG Formatters
//!
//! Zero `web-sys`, `wasm-bindgen`, `js-sys`, `wgpu`, or `leptos` dependencies. Shared cleanly by
//! both `satya-web-ssr` (native Axum SSR server) and `satya-web` (`wasm32` browser runtime).

pub mod cascade_views;
pub mod character_sheet_equip_diagram;
pub mod character_sheet_equip_views;
pub mod character_sheet_record;
pub mod character_sheet_status_views;
pub mod character_sheet_views;
pub mod character_state;
pub mod chat_cmd;
pub mod combat_targets;
pub mod combat_views;
pub mod equipment_builder_views;
pub mod html;
pub mod map_ui;
pub mod notebook_views;
pub mod options;
pub mod ttrpg_state;
pub mod tutorial_scripts;
pub mod wizard_views_lifepath;
pub mod wizard_views_skills;
pub mod wizard_views_stats;

pub use cascade_views::*;
pub use character_sheet_record::*;
pub use character_sheet_status_views::*;
pub use character_sheet_views::*;
pub use character_state::*;
pub use combat_targets::*;
pub use combat_views::*;
pub use equipment_builder_views::*;
pub use html::*;
pub use map_ui::*;
pub use notebook_views::*;
pub use options::*;
pub use satya_3d_assets::{
    DEFAULT_DICE_PAIR_PALETTE, DioramaLightingPreset, DioramaShaderMode, MapInteractionMode,
    TerrainBrush,
};
pub use satya_map_art::BattlemapInkStyle;
pub use ttrpg_state::*;
pub use tutorial_scripts::*;
pub use wizard_views_lifepath::*;
pub use wizard_views_skills::*;
pub use wizard_views_stats::*;
