//! WebAssembly (`wasm32`) Browser Runtime, Event Handlers, and Client HTML Formatters for Satya.
//!
//! One-shot Leptos SSR shell, templates, and stylesheets live in `satya-web-ssr`;
//! pure 2D battlemap art lives in `satya-map-art`; pure 3D math/WGSL/meshes live in `satya-3d-assets`.

pub use satya_ui_core::chat_cmd;
pub mod wasm_client;

#[cfg(test)]
mod tests;
