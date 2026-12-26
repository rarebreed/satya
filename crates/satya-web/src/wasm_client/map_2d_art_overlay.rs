//! # Dynamic Tactical Overlay & DOM Host Sync for the 2D Battlemap (`map_2d_art_overlay`)
//!
//! Companion to [`crate::wasm_client::map_2d_art`]. Formats `#battlemap-overlay` (optional `1.0m`/`5.0m`
//! visual reference grid, continuous gait reach envelope, hover inspection highlight, LoS ray, and tokens),
//! synchronizes `#tabletop-map-svg-fallback` using `data-art-key` cache invalidation, and exposes view-mode
//! and grid-overlay toggles.

use crate::wasm_client::dom::{
    encode_base64_bytes, get_element, local_storage_get, local_storage_set,
    set_button_disabled, set_display, set_select_value, set_text,
};
use crate::wasm_client::map_2d_art::{
    battlemap_art_cache_key, load_persisted_ink_style_pref, load_persisted_texture_mode_pref,
};
use crate::wasm_client::map_3d::{
    TacticalMapUiState, mark_map_wgpu_dirty, refresh_map_wgpu_if_active,
    with_map_ui, with_map_ui_mut,
};
use satya_maps::map_dressing::make_prop_at_cm;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt::Write as _;
use wasm_bindgen::prelude::*;

thread_local! {
    static PORTRAIT_DATA_URI_CACHE: RefCell<HashMap<String, String>> =
        RefCell::new(HashMap::new());
}

fn sniff_raster_mime(mime: &str, bytes: &[u8]) -> Option<&'static str> {
    let m = mime.trim().to_ascii_lowercase();
    if m == "image/png" || bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if m == "image/webp" || (bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP") {
        Some("image/webp")
    } else if m == "image/jpeg" || bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else {
        None
    }
}

/// Caches a raster image as a `data:image/...;base64,...` URI so authenticated `/api/characters/*/assets/*`
/// token portraits render cleanly inside 2D `<svg><image href="..."/></svg>` overlays.
pub fn cache_portrait_data_uri(url: &str, mime: &str, bytes: &[u8]) {
    let trimmed = url.trim();
    if trimmed.is_empty() || bytes.is_empty() {
        return;
    }
    let Some(safe_mime) = sniff_raster_mime(mime, bytes) else {
        return;
    };
    let data_uri = format!("data:{safe_mime};base64,{}", encode_base64_bytes(bytes));
    PORTRAIT_DATA_URI_CACHE.with(|c| {
        c.borrow_mut().insert(trimmed.to_string(), data_uri);
    });
}

fn cached_portrait_data_uri(url: &str) -> Option<String> {
    PORTRAIT_DATA_URI_CACHE.with(|c| c.borrow().get(url.trim()).cloned())
}

const VIEW_PREF_KEY: &str = "satya.map.view_mode";

fn push_editor_overlay_svg(out: &mut String, ui: &TacticalMapUiState, cf: f32) {
    use crate::wasm_client::map_editor::{
        EditorSelection, EditorTool, SurfaceBrushShape, rasterize_wall_stroke_edges, with_editor,
    };
    with_editor(|ed| {
        if !ed.active {
            return;
        }
        match ed.selection {
            EditorSelection::Prop(idx) => {
                if let Some(p) = ui.map.props.get(idx) {
                    let (pcx, pcy) = p.center_m();
                    let (psw, psh) = p.local_span_m();
                    let (bw, bh) = ((psw * cf) + 8.0, (psh * cf) + 8.0);
                    let arrow_y = -bh * 0.5 - 4.0;
                    let _ = write!(
                        out,
                        r##"<g transform="translate({:.1} {:.1}) rotate({})" pointer-events="none"><rect x="{:.1}" y="{:.1}" width="{bw:.1}" height="{bh:.1}" rx="6" fill="#facc15" fill-opacity=".12" stroke="#facc15" stroke-width="3" stroke-dasharray="8 4"/><polygon points="0,{:.1} -7,{:.1} 7,{:.1}" fill="#facc15" stroke="#0f172a" stroke-width="1.2"/></g>"##,
                        pcx * cf,
                        pcy * cf,
                        p.rotation_deg,
                        -bw * 0.5,
                        -bh * 0.5,
                        arrow_y - 9.0,
                        arrow_y,
                        arrow_y,
                    );
                }
            }
            EditorSelection::Surface(idx) => {
                if let Some(s) = ui.map.surfaces.get(idx)
                    && !s.points_cm.is_empty()
                {
                    let pts: String = s
                        .points_cm
                        .iter()
                        .map(|pt| {
                            format!(
                                "{:.1},{:.1}",
                                (pt.x_cm as f32 / 100.0) * cf,
                                (pt.y_cm as f32 / 100.0) * cf
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(" ");
                    let tag = if s.shape == satya_schema::SurfaceShapeKind::RibbonSpline {
                        "polyline"
                    } else {
                        "polygon"
                    };
                    let _ = write!(
                        out,
                        r##"<{tag} points="{pts}" fill="none" stroke="#c084fc" stroke-width="3.2" stroke-dasharray="9 5" pointer-events="none"/>"##
                    );
                }
            }
            EditorSelection::None => {}
        }

        if ed.tool == EditorTool::AddProp
            && let Some((hx_m, hy_m)) = ui.hovered_point_m
        {
            let (px_m, py_m) = if ed.snap_half_m {
                ((hx_m * 2.0).round() * 0.5, (hy_m * 2.0).round() * 0.5)
            } else {
                (hx_m, hy_m)
            };
            let p = make_prop_at_cm(
                ed.prop.kind,
                (px_m * 100.0).round() as i32,
                (py_m * 100.0).round() as i32,
                ed.prop.rotation_deg,
                None,
                0,
            );
            let (pcx, pcy) = p.center_m();
            let (psw, psh) = p.local_span_m();
            let (bw, bh) = (psw * cf, psh * cf);
            let _ = write!(
                out,
                r##"<g transform="translate({:.1} {:.1}) rotate({})" pointer-events="none"><rect x="{:.1}" y="{:.1}" width="{bw:.1}" height="{bh:.1}" rx="5" fill="#38bdf8" fill-opacity=".20" stroke="#0284c7" stroke-width="2.6" stroke-dasharray="6 4"/></g>"##,
                pcx * cf,
                pcy * cf,
                p.rotation_deg,
                -bw * 0.5,
                -bh * 0.5,
            );
        } else if ed.tool == EditorTool::PaintWall
            && let (Some(st), Some(en)) = (ed.draft.wall_start, ed.draft.wall_cur)
        {
            let cell_m = ui.map.cell_size_m().max(0.25);
            for r in rasterize_wall_stroke_edges(&ui.map, st, en) {
                let (x1, y1, x2, y2) = match r.side {
                    satya_schema::EdgeSide::North => (
                        r.x as f32 * cell_m * cf,
                        r.y as f32 * cell_m * cf,
                        (r.x + 1) as f32 * cell_m * cf,
                        r.y as f32 * cell_m * cf,
                    ),
                    satya_schema::EdgeSide::West => (
                        r.x as f32 * cell_m * cf,
                        r.y as f32 * cell_m * cf,
                        r.x as f32 * cell_m * cf,
                        (r.y + 1) as f32 * cell_m * cf,
                    ),
                };
                let _ = write!(
                    out,
                    r##"<line x1="{x1:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" stroke="#f59e0b" stroke-width="7" stroke-linecap="round" stroke-opacity=".85" pointer-events="none"/>"##
                );
            }
        } else if ed.tool == EditorTool::PaintSurface {
            if ed.surface.shape == SurfaceBrushShape::Rect
                && let (Some(a), Some(b)) =
                    (ed.draft.surface_rect_start_cm, ed.draft.surface_rect_cur_cm)
            {
                let x = (a.0.min(b.0) as f32 / 100.0) * cf;
                let y = (a.1.min(b.1) as f32 / 100.0) * cf;
                let w = ((a.0.max(b.0) - a.0.min(b.0)).max(20) as f32 / 100.0) * cf;
                let h = ((a.1.max(b.1) - a.1.min(b.1)).max(20) as f32 / 100.0) * cf;
                let _ = write!(
                    out,
                    r##"<rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="4" fill="#c084fc" fill-opacity=".22" stroke="#a855f7" stroke-width="3" stroke-dasharray="8 4" pointer-events="none"/>"##
                );
            } else if !ed.draft.surface_draft_pts_cm.is_empty() {
                let pts: String = ed
                    .draft
                    .surface_draft_pts_cm
                    .iter()
                    .map(|pt| {
                        format!(
                            "{:.1},{:.1}",
                            (pt.x_cm as f32 / 100.0) * cf,
                            (pt.y_cm as f32 / 100.0) * cf
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                let _ = write!(
                    out,
                    r##"<polyline points="{pts}" fill="none" stroke="#c084fc" stroke-width="3" stroke-dasharray="6 4" pointer-events="none"/>"##
                );
                for (i, pt) in ed.draft.surface_draft_pts_cm.iter().enumerate() {
                    let (px, py) = ((pt.x_cm as f32 / 100.0) * cf, (pt.y_cm as f32 / 100.0) * cf);
                    let col = if i == 0 { "#facc15" } else { "#c084fc" };
                    let r = if i == 0 { 7.0 } else { 5.0 };
                    let _ = write!(
                        out,
                        r##"<circle cx="{px:.1}" cy="{py:.1}" r="{r:.1}" fill="{col}" stroke="#0f172a" stroke-width="1.5" pointer-events="none"/>"##
                    );
                }
            }
        }
    });
}

/// Dynamic tactical overlay (inner markup of `#battlemap-overlay`) with browser portrait cache and editor overlay.
#[must_use]
pub fn format_battlemap_overlay_inner(ui: &TacticalMapUiState) -> String {
    satya_ui_core::map_ui::format_battlemap_overlay_inner_with(
        ui,
        &cached_portrait_data_uri,
        &push_editor_overlay_svg,
    )
}

/// Full layered battlemap markup for `#tabletop-map-svg-fallback` (with browser portrait cache and editor overlay).
#[must_use]
pub fn format_tactical_map_svg_markup(ui: &TacticalMapUiState) -> String {
    satya_ui_core::map_ui::format_tactical_map_svg_markup_with(
        ui,
        &cached_portrait_data_uri,
        &push_editor_overlay_svg,
    )
}

/// Syncs `#tabletop-map-svg-fallback`, rebuilding the static art only when `data-art-key` changes.
pub fn sync_battlemap_svg_host() {
    let Some(host) = get_element("tabletop-map-svg-fallback") else {
        return;
    };
    let key = with_map_ui(battlemap_art_cache_key);
    let current_key = get_element("battlemap-art").and_then(|e| e.get_attribute("data-art-key"));
    if current_key.as_deref() == Some(key.as_str())
        && let Some(overlay) = get_element("battlemap-overlay")
    {
        overlay.set_inner_html(&with_map_ui(format_battlemap_overlay_inner));
        crate::wasm_client::map_2d_camera::sync_map_camera_and_edge_controls_dom();
        hydrate_authenticated_token_portraits();
        return;
    }
    host.set_inner_html(&with_map_ui(format_tactical_map_svg_markup));
    crate::wasm_client::map_2d_camera::sync_map_camera_and_edge_controls_dom();
    hydrate_authenticated_token_portraits();
}

#[cfg(target_arch = "wasm32")]
fn hydrate_authenticated_token_portraits() {
    let Some(overlay) = get_element("battlemap-overlay") else {
        return;
    };
    let Some(tok) = crate::wasm_client::state::with_state(|st| st.auth_token.clone()) else {
        return;
    };
    let imgs = overlay.get_elements_by_tag_name("image");
    let mut pending_urls: Vec<String> = Vec::new();
    for i in 0..imgs.length() {
        let Some(el) = imgs.item(i) else {
            continue;
        };
        let Some(href) = el.get_attribute("href") else {
            continue;
        };
        if !href.starts_with("/api/characters/") {
            continue;
        }
        if let Some(cached) = cached_portrait_data_uri(&href) {
            let _ = el.set_attribute("href", &cached);
        } else if !pending_urls.contains(&href) {
            pending_urls.push(href);
        }
    }
    if pending_urls.is_empty() {
        return;
    }
    wasm_bindgen_futures::spawn_local(async move {
        let mut updated_any = false;
        for url in pending_urls {
            if let Ok(bytes) = crate::wasm_client::dom::fetch_bytes("GET", &url, Some(&tok)).await
                && let Some(mime) = sniff_raster_mime("", &bytes)
            {
                cache_portrait_data_uri(&url, mime, &bytes);
                updated_any = true;
            }
        }
        if updated_any {
            sync_battlemap_svg_host();
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn hydrate_authenticated_token_portraits() {}

pub(crate) fn apply_battlemap_view_chrome(battlemap_on: bool) {
    set_text(
        "btn-map-view-mode",
        if battlemap_on {
            "Mode: 2D Battlemap"
        } else {
            "Mode: 3D Diorama"
        },
    );
    for id in ["btn-map-toggle-proj", "btn-map-wall-cutaway"] {
        set_button_disabled(id, battlemap_on);
    }
    set_display(
        "btn-map-grid-overlay",
        if battlemap_on { "inline-flex" } else { "none" },
    );
    set_display(
        "btn-map-tex-mode",
        if battlemap_on { "inline-flex" } else { "none" },
    );
    set_display(
        "map-ink-style-wrap",
        if battlemap_on { "inline-flex" } else { "none" },
    );
    for id in ["map-3d-shader-wrap", "map-3d-lighting-wrap"] {
        set_display(id, if battlemap_on { "none" } else { "inline-flex" });
    }
    if battlemap_on {
        let (style, tex_mode) = with_map_ui(|ui| (ui.ink_style, ui.texture_mode));
        set_select_value("map-ink-style-select", style.as_str());
        set_text("btn-map-tex-mode", tex_mode.button_label());
        set_display("wgpu-map-canvas-wrap", "none");
        set_display("tabletop-map-svg-fallback", "block");
    } else {
        set_display("tabletop-map-svg-fallback", "none");
        set_display("wgpu-map-canvas-wrap", "block");
    }
    crate::wasm_client::map_2d_camera::sync_map_camera_and_edge_controls_dom();
}

thread_local! {
    static VIEW_PREF_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Applies the persisted `localStorage` view mode (`"battlemap"` / `"diorama"`), paper/ink style,
/// and painted/vector texture mode once per page load.
pub fn ensure_battlemap_view_pref_loaded() {
    if VIEW_PREF_LOADED.with(|c| c.replace(true)) {
        return;
    }
    let ink = load_persisted_ink_style_pref();
    let tex_mode = load_persisted_texture_mode_pref();
    with_map_ui_mut(|ui| {
        ui.ink_style = ink;
        ui.texture_mode = tex_mode;
    });
    set_select_value("map-ink-style-select", ink.as_str());
    set_text("btn-map-tex-mode", tex_mode.button_label());
    if local_storage_get(VIEW_PREF_KEY).as_deref() == Some("battlemap") {
        with_map_ui_mut(|ui| ui.view_battlemap = true);
        apply_battlemap_view_chrome(true);
    }
}

/// Toggles between the WebGPU 3D diorama and the illustrated 2D battlemap (`#btn-map-view-mode`).
#[wasm_bindgen]
pub fn satya_toggle_battlemap_view() {
    ensure_battlemap_view_pref_loaded();
    let on = with_map_ui_mut(|ui| {
        ui.view_battlemap = !ui.view_battlemap;
        ui.view_battlemap
    });
    local_storage_set(VIEW_PREF_KEY, if on { "battlemap" } else { "diorama" });
    apply_battlemap_view_chrome(on);
    if on {
        sync_battlemap_svg_host();
    } else {
        mark_map_wgpu_dirty();
        refresh_map_wgpu_if_active();
    }
}

/// Toggles the visual `1.0m` / `5.0m` reference grid overlay on the 2D battlemap (`#btn-map-grid-overlay`).
#[wasm_bindgen]
pub fn satya_toggle_battlemap_grid() {
    let on = with_map_ui_mut(|ui| {
        ui.show_grid_overlay = !ui.show_grid_overlay;
        ui.show_grid_overlay
    });
    set_text(
        "btn-map-grid-overlay",
        if on { "Grid: On" } else { "Grid: Off" },
    );
    sync_battlemap_svg_host();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wasm_client::map_2d_art::format_battlemap_art_layer;
    use satya_map_art::BATTLEMAP_CELL_PX;
    use satya_maps::tactical_map::{SectorPreset, build_procedural_map_request};
    use satya_schema::{MessageVisibility, TokenPlacement};

    #[test]
    fn multi_floor_2d_art_cache_key_and_overlay_token_filter() {
        let mut ui = TacticalMapUiState {
            map: build_procedural_map_request(
                "mansion-2d",
                SectorPreset::LuxuryMansion,
                None,
                24,
                18,
                42,
            ),
            ..Default::default()
        };
        assert!(
            ui.map.has_multiple_floors(),
            "LuxuryMansion must have >= 2 floors"
        );
        ui.map.tokens.push(TokenPlacement {
            entity_id: "tok-mansion-1".to_string(),
            label: "Quantum Knight".to_string(),
            x: 4,
            y: 4,
            visibility: MessageVisibility::Public,
        });
        ui.map.set_token_floor("tok-mansion-1", 0);

        let key_1f = battlemap_art_cache_key(&ui);
        let ov_1f = format_battlemap_overlay_inner(&ui);
        assert!(
            ov_1f.contains(">QK<"),
            "1F overlay should render floor-0 token"
        );

        assert!(ui.map.switch_active_floor(1), "switch to 2F must succeed");
        let key_2f = battlemap_art_cache_key(&ui);
        assert_ne!(key_1f, key_2f, "cache key must change on floor switch");
        let ov_2f_before = format_battlemap_overlay_inner(&ui);
        assert!(
            !ov_2f_before.contains(">QK<"),
            "2F overlay must hide floor-0 token"
        );

        ui.map.set_token_floor("tok-mansion-1", 1);
        let ov_2f_after = format_battlemap_overlay_inner(&ui);
        assert!(
            ov_2f_after.contains(">QK<"),
            "2F overlay must show token after moving to floor 1"
        );
    }

    #[test]
    #[ignore]
    fn export_phase4_showcase_svgs() {
        use crate::wasm_client::map_2d_art::{BATTLEMAP_PAD_PX, BattlemapInkStyle};
        use satya_maps::map_dressing::make_prop_at_cm;
        let Ok(out_dir) = std::env::var("SATYA_SVG_PREVIEW_DIR") else {
            return;
        };
        let mut ui = TacticalMapUiState {
            map: build_procedural_map_request(
                "p4-demo",
                SectorPreset::ResidentialApartment,
                None,
                20,
                14,
                42,
            ),
            ..Default::default()
        };
        let occupied: Vec<(f32, f32)> = ui
            .map
            .tokens
            .iter()
            .map(|t| ui.map.token_pos_m(t))
            .collect();
        let (bw_m, bh_m) = ui.map.board_size_m();
        let _ = satya_maps::tactical_map_geom::place_prop_on_map(
            &mut ui.map.props,
            &ui.map.wall_edges,
            &occupied,
            (bw_m, bh_m),
            make_prop_at_cm(satya_schema::PropKind::PoolTable, 1150, 550, 30, None, 7),
        );
        ui.recompute_overlays();
        let (w, h) = (ui.map.grid_width.max(1), ui.map.grid_height.max(1));
        let (tw, th) = (
            w * BATTLEMAP_CELL_PX + 2 * BATTLEMAP_PAD_PX,
            h * BATTLEMAP_CELL_PX + 2 * BATTLEMAP_PAD_PX,
        );
        let vb = format!("-{BATTLEMAP_PAD_PX} -{BATTLEMAP_PAD_PX} {tw} {th}");
        for style in BattlemapInkStyle::ALL {
            ui.ink_style = style;
            let doc = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vb}">{}{}</svg>"#,
                format_battlemap_art_layer(&ui),
                format_battlemap_overlay_inner(&ui),
            );
            let path =
                std::path::Path::new(&out_dir).join(format!("phase4_style_{}.svg", style.as_str()));
            std::fs::write(path, doc).expect("write phase4 svg");
        }
    }
}
