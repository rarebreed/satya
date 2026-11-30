//! # `satya-map-art` — Pure 2D Battlemap Renderer, Textures, Sprites, Tokens & Camera Math
//!
//! Zero `web-sys` / `wasm-bindgen` / `wgpu` / `leptos` dependencies. Generates the static
//! `#battlemap-art` SVG layer, FNV-1a cache keys, painted/vector material patterns, painted Style C
//! prop/token sprites, top-down SVG furniture/token glyphs, architectural edge walls, spline/mesh
//! ground surfaces, and pure `BattlemapCamera2d` zoom/pan/continuation math.

pub mod art;
pub mod camera;
pub mod furniture;
pub mod props;
pub mod props_awakened;
pub mod props_facility;
pub mod props_home;
pub mod props_lab_urban;
pub mod props_packs;
pub mod sprites;
pub mod surfaces;
pub(crate) mod svg_prim;
pub mod textures;
pub mod token_sprites;
pub mod tokens;
pub mod walls;

pub use art::*;
pub use camera::*;
pub use furniture::*;
pub use props::*;
pub use sprites::*;
pub use surfaces::*;
pub use textures::*;
pub use token_sprites::*;
pub use tokens::*;
pub use walls::*;
