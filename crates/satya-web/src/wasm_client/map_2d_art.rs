//! # Illustrated 2D Battlemap Wasm/UI Bridge (`map_2d_art`)
//!
//! Pure 2D battlemap SVG rendering, themes, painted textures, prop/token sprites, walls,
//! surfaces, and camera math live in `satya-map-art`. This module bridges those pure renderers to
//! `TacticalMapUiState`, browser `localStorage` preferences, and `#[wasm_bindgen]` controls.

pub use satya_map_art::*;

pub use crate::wasm_client::map_2d_art_overlay::*;
pub use crate::wasm_client::map_2d_camera::*;

use crate::wasm_client::dom::{local_storage_get, local_storage_set, select_value, set_text};
use crate::wasm_client::map_3d::{TacticalMapUiState, with_map_ui_mut};
use wasm_bindgen::prelude::*;

/// FNV-1a hash over everything the static vector art layer depends on (`wall_edges`, `props`, theme, ink).
#[must_use]
pub fn battlemap_art_cache_key(ui: &TacticalMapUiState) -> String {
    satya_map_art::battlemap_art_cache_key_for_map(&ui.map, ui.ink_style, ui.texture_mode)
}

/// Static illustrated art layer (inner markup of `#battlemap-art`).
#[must_use]
pub fn format_battlemap_art_layer(ui: &TacticalMapUiState) -> String {
    satya_map_art::format_battlemap_art_layer_for_map(&ui.map, ui.ink_style, ui.texture_mode)
}

/// Loads the persisted `localStorage` texture mode (`"painted"` / `"vector"`).
#[must_use]
pub fn load_persisted_texture_mode_pref() -> BattlemapTextureMode {
    local_storage_get(TEXTURE_MODE_PREF_KEY)
        .map(|s| BattlemapTextureMode::from_code_str(&s))
        .unwrap_or_default()
}

/// Toggles between painted Gemini WebP textures and procedural SVG vector patterns (`#btn-map-tex-mode`).
#[wasm_bindgen]
pub fn satya_toggle_battlemap_textures() {
    let next = with_map_ui_mut(|ui| {
        ui.texture_mode = ui.texture_mode.toggled();
        ui.texture_mode
    });
    local_storage_set(TEXTURE_MODE_PREF_KEY, next.as_str());
    set_text("btn-map-tex-mode", next.button_label());
    sync_battlemap_svg_host();
}

/// Loads persisted `localStorage` ink style into UI state when initializing battlemap chrome.
#[must_use]
pub fn load_persisted_ink_style_pref() -> BattlemapInkStyle {
    local_storage_get(INK_STYLE_PREF_KEY)
        .map(|s| BattlemapInkStyle::from_code_str(&s))
        .unwrap_or_default()
}

/// Switches the 2D SVG battlemap paper/ink filter style (`#map-ink-style-select`).
#[wasm_bindgen]
pub fn satya_set_battlemap_ink_style() {
    let raw = select_value("map-ink-style-select");
    let style = BattlemapInkStyle::from_code_str(&raw);
    with_map_ui_mut(|ui| {
        ui.ink_style = style;
    });
    local_storage_set(INK_STYLE_PREF_KEY, style.as_str());
    sync_battlemap_svg_host();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wasm_client::map_3d::TacticalMapUiState;
    use satya_map_art::token_initials;
    use satya_schema::PropKind;

    #[test]
    fn layered_markup_has_cached_art_and_interactive_overlay() {
        let mut ui = TacticalMapUiState::default();
        let svg = format_tactical_map_svg_markup(&ui);
        assert!(svg.starts_with(r#"<div class="battlemap-stack">"#));
        assert!(svg.contains(r#"id="battlemap-art""#) && svg.contains(r#"id="battlemap-overlay""#));
        assert!(svg.contains(r#"preserveAspectRatio="xMidYMid meet""#));
        assert!(
            svg.contains("window.satyaBattlemapWheel(event.deltaY,event.clientX,event.clientY)")
        );
        assert!(
            svg.contains(
                "window.satyaBattlemapMouseDown(event.button,event.clientX,event.clientY)"
            )
        );
        assert!(
            svg.contains(
                "window.satyaBattlemapMouseMove(event.buttons,event.clientX,event.clientY)"
            )
        );
        assert!(
            svg.contains("window.satyaBattlemapMouseUp(event.button,event.clientX,event.clientY)")
        );
        assert!(svg.contains("window.satyaBattlemapMouseLeave()"));
        assert!(svg.ends_with("</svg></div>"));
        assert_eq!(svg.matches("<svg").count(), 2);
        assert!(
            !svg.contains("onclick=\"window.satyaClickMapCell(0,0)\""),
            "no per-cell handlers"
        );

        let key_a = battlemap_art_cache_key(&ui);
        ui.hovered_point_m = Some((3.4, 3.6));
        ui.show_grid_overlay = false;
        assert_eq!(
            key_a,
            battlemap_art_cache_key(&ui),
            "overlay state must not bust art cache"
        );
        if let Some(p) = ui.map.props.first_mut() {
            p.rotation_deg = (p.rotation_deg + 15) % 360;
        }
        assert_ne!(key_a, battlemap_art_cache_key(&ui));
        assert!(!format_battlemap_overlay_inner(&ui).contains("bmo-grid"));
    }

    #[test]
    fn every_theme_renders_vector_scene_and_props() {
        use satya_maps::map_dressing::make_prop_at_cm;
        let mut ui = TacticalMapUiState::default();
        ui.map.props.push(make_prop_at_cm(
            PropKind::ElevatedCatwalk,
            400,
            400,
            0,
            None,
            1,
        ));
        ui.map
            .props
            .push(make_prop_at_cm(PropKind::HazardSpill, 650, 450, 0, None, 2));
        for t in BATTLEMAP_ART_THEMES {
            ui.map.theme_preset = Some(t.id.to_string());
            let art = format_battlemap_art_layer(&ui);
            assert!(art.contains("url(#bm-floor)"), "{}", t.id);
            assert_eq!(
                art.matches("<g").count(),
                art.matches("</g>").count(),
                "{}",
                t.id
            );
        }
        assert_eq!(token_initials("Sara (Valkyrie)"), "SV");
        assert_eq!(token_initials("--"), "?");
    }

    #[test]
    fn furnished_presets_render_edge_walls_and_multi_cell_props() {
        use satya_maps::tactical_map::{SectorPreset, build_procedural_map_request};
        for preset in SectorPreset::ALL {
            let mut ui = TacticalMapUiState {
                map: build_procedural_map_request("t", preset, None, 20, 14, 42),
                ..Default::default()
            };
            ui.recompute_overlays();
            if preset.has_structural_wall_edges() {
                assert!(
                    !ui.map.wall_edges.is_empty(),
                    "{preset:?}: missing wall_edges"
                );
            }
            assert!(!ui.map.props.is_empty(), "{preset:?}: missing props");
            let art = format_battlemap_art_layer(&ui);
            if preset.has_structural_wall_edges() {
                assert!(
                    art.contains("stroke-linecap=\"square\""),
                    "{preset:?}: merged edge-wall runs"
                );
            }
            assert_eq!(
                art.matches("<g").count(),
                art.matches("</g>").count(),
                "{preset:?}"
            );
            let key = battlemap_art_cache_key(&ui);
            if !ui.map.wall_edges.is_empty() {
                ui.map.wall_edges.pop();
                assert_ne!(
                    key,
                    battlemap_art_cache_key(&ui),
                    "edge edits bust the art cache"
                );
            }
        }
        for preset in [
            SectorPreset::ResidentialApartment,
            SectorPreset::OfficeFloor,
            SectorPreset::CornerBar,
        ] {
            let ui = TacticalMapUiState {
                map: build_procedural_map_request("t", preset, None, 20, 14, 42),
                ..Default::default()
            };
            assert!(
                format_battlemap_art_layer(&ui).contains("#d6ebf5"),
                "{preset:?}: windows"
            );
        }
        for preset in [SectorPreset::WoodedPark, SectorPreset::GardenEstate] {
            let mut ui = TacticalMapUiState {
                map: build_procedural_map_request("t", preset, None, 20, 14, 42),
                ..Default::default()
            };
            ui.recompute_overlays();
            let art = format_battlemap_art_layer(&ui);
            assert!(
                art.contains("url(#bm-paver)"),
                "{preset:?}: merged flagstone paths"
            );
            assert!(
                art.contains("url(#bm-tarmac)"),
                "{preset:?}: merged asphalt road/driveway"
            );
        }
        let creek_ui = TacticalMapUiState {
            map: build_procedural_map_request("tc", SectorPreset::WoodlandCreek, None, 20, 14, 42),
            ..Default::default()
        };
        let creek_art = format_battlemap_art_layer(&creek_ui);
        assert!(creek_art.contains("url(#bm-creek)") && creek_art.contains("url(#bm-leaf-tex)"));
        let ditch_ui = TacticalMapUiState {
            map: build_procedural_map_request("td", SectorPreset::RoadsideDitch, None, 20, 14, 42),
            ..Default::default()
        };
        let ditch_art = format_battlemap_art_layer(&ditch_ui);
        assert!(ditch_art.contains("url(#bm-ditch)") && ditch_art.contains("url(#bm-gravel)"));
    }

    #[test]
    fn phase4_ink_styles_portrait_discs_and_prop_hover_preview() {
        use satya_maps::tactical_map::{SectorPreset, build_procedural_map_request};

        let mut ui = TacticalMapUiState {
            map: build_procedural_map_request(
                "p4",
                SectorPreset::ResidentialApartment,
                None,
                20,
                14,
                42,
            ),
            ..Default::default()
        };
        let key_vellum = battlemap_art_cache_key(&ui);
        for style in BattlemapInkStyle::ALL {
            ui.ink_style = style;
            let art = format_battlemap_art_layer(&ui);
            assert_eq!(
                art.matches("<g").count(),
                art.matches("</g>").count(),
                "{style:?}: balanced <g>"
            );
            if style != BattlemapInkStyle::ModernVellum {
                assert_ne!(
                    battlemap_art_cache_key(&ui),
                    key_vellum,
                    "{style:?} should bust cache"
                );
            }
            if style.uses_color_tint() {
                assert!(
                    art.contains(r#"id="bm-tint""#) && art.contains(r#"filter="url(#bm-tint)""#)
                );
            }
        }
        ui.ink_style = BattlemapInkStyle::CleanVector;
        assert!(format_battlemap_art_layer(&ui).contains(r#"<feOffset dx="0" dy="0"/>"#));

        // Token portrait discs: custom allowlisted portrait URL vs unsafe rejected + preset silhouettes
        if let Some(vis) = ui.map.token_visuals.first_mut() {
            vis.portrait_url = Some("/api/characters/sara/assets/portrait".to_string());
        }
        if let Some(vis) = ui.map.token_visuals.get_mut(1) {
            vis.portrait_url = Some("javascript:alert(1)".to_string());
        }
        let overlay = format_battlemap_overlay_inner(&ui);
        assert!(overlay.contains(r#"<clipPath id="bm-tok-clip-0""#));
        assert!(overlay.contains(r#"href="/api/characters/sara/assets/portrait""#));
        assert!(!overlay.contains("javascript:alert(1)"));

        // Prop brush continuous hover preview
        ui.interaction_mode = crate::wasm_client::map_3d::MapInteractionMode::EditTerrain;
        ui.edit_prop_brush =
            crate::wasm_client::map_3d::TerrainBrush::Prop(satya_schema::PropKind::BarCounter);
        ui.hovered_point_m = Some((5.5, 5.5));
        let brush_ov = format_battlemap_overlay_inner(&ui);
        assert!(brush_ov.contains(r#"stroke-dasharray="7 4""#));
    }

    #[test]
    fn wave6_awakened_spatial_overlays_and_cache_key_invalidation() {
        use satya_maps::tactical_map::{SectorPreset, build_procedural_map_request};

        let mut ui = TacticalMapUiState {
            map: build_procedural_map_request(
                "w6-2d",
                SectorPreset::CorporateServerBunker,
                None,
                22,
                16,
                55,
            ),
            ..Default::default()
        };
        let key_base = battlemap_art_cache_key(&ui);
        let art_base = format_battlemap_art_layer(&ui);
        assert!(art_base.contains("bm-faraday-zone"));
        assert!(art_base.contains("FARADAY -"));
        assert!(art_base.contains("bm-surv-fov"));
        assert!(!art_base.contains("bm-blackout-wash"));
        assert_eq!(
            art_base.matches("<g").count(),
            art_base.matches("</g>").count()
        );

        ui.map.ambient_light_delta_ext = 3;
        let key_blackout = battlemap_art_cache_key(&ui);
        assert_ne!(key_blackout, key_base);
        let art_blackout = format_battlemap_art_layer(&ui);
        assert!(art_blackout.contains("bm-blackout-wash"));

        if let Some(node) = ui.map.surveillance_nodes.first_mut() {
            node.powered = !node.powered;
        }
        let key_powered = battlemap_art_cache_key(&ui);
        assert_ne!(key_powered, key_blackout);
        if let Some(node) = ui.map.surveillance_nodes.first_mut() {
            node.visibility = satya_schema::MessageVisibility::GmOnly;
        }
        assert_ne!(battlemap_art_cache_key(&ui), key_powered);
    }
}
