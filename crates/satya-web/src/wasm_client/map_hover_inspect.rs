//! Docked Object & Ground Hover Inspector (`[Alt / I]` `#map-hover-tooltip` overlay pane).
//!
//! Translates continuous pointer coordinates `(x_m, y_m)` on either the 2D SVG battlemap or the
//! 3D WebGPU diorama into deterministic [`MapHoverInspection`] metadata (tokens, walls/doors/windows,
//! multi-part vehicles & trees, furniture, floor surfaces, and base ground), displaying a
//! fixed-position docked pop-up pane inside `#tabletop-map-viewport` when Inspect mode is active
//! (`Alt`-hold, `I` hotkey, or `#btn-map-inspect-toggle`) so map layout never jumps or reflows.

use crate::wasm_client::dom::{
    escape_html, get_element, set_class, set_display, set_html, set_text,
};
use crate::wasm_client::dom_tooltip::is_keyboard_typing_target;
use crate::wasm_client::map_2d_art::battlemap_theme_for_preset;
use crate::wasm_client::map_2d_art_overlay::sync_battlemap_svg_host;
use crate::wasm_client::map_3d::{
    TacticalMapUiState, format_map_tactical_hud_html, mark_map_wgpu_dirty,
    refresh_map_wgpu_if_active, sync_map_fov_toggle_dom, with_map_ui, with_map_ui_mut,
};
use crate::wasm_client::map_3d_input::{
    arrow_key_bit, build_selected_token_facing_sync_request, compass_facing_from_arrow_mask,
    facing_deg_toward_point, local_user_is_observer_in_session, post_move_token_if_in_session,
    satya_toggle_map_fov, set_selected_token_facing_local,
};
use satya_maps::tactical_map_geom::{MapHoverCategory, MapHoverInspection, inspect_map_point};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

/// Maps `theme_preset` / battlemap art theme to a player-friendly base ground surface description.
#[must_use]
pub fn ground_surface_label_for_preset(preset: Option<&str>) -> &'static str {
    let theme = battlemap_theme_for_preset(preset);
    match theme.id {
        "modern_interior" => "Oak Hardwood Floor",
        "office_interior" => "Polished Concrete Deck",
        "clinic" => "Antiseptic Vinyl Lab Tile",
        "urban_street" => "Asphalt Roadway & Curb",
        "industrial" | "derelict_industrial" => "Stained Industrial Concrete",
        "bar_interior" => "Weathered Timber Plank Floor",
        "park_grounds" => "Meadow Grass Turf",
        _ => "Brushed Deck Floor",
    }
}

/// Evaluates [`inspect_map_point`] for cursor `(x_m, y_m)` against `ui.map`.
#[must_use]
pub fn compute_hover_inspection(
    ui: &TacticalMapUiState,
    x_m: f32,
    y_m: f32,
) -> Option<MapHoverInspection> {
    let ground_label = ground_surface_label_for_preset(ui.map.theme_preset.as_deref());
    inspect_map_point(&ui.map, ground_label, x_m, y_m)
}

const fn category_badge(cat: MapHoverCategory) -> (&'static str, &'static str) {
    match cat {
        MapHoverCategory::Token => ("TOKEN", "map-hover-badge-token"),
        MapHoverCategory::EdgeBarrier => ("WALL / DOOR", "map-hover-badge-edge"),
        MapHoverCategory::SolidProp => ("OBJECT", "map-hover-badge-prop"),
        MapHoverCategory::SurfaceProp => ("SURFACE", "map-hover-badge-surface"),
        MapHoverCategory::Ground => ("GROUND", "map-hover-badge-ground"),
    }
}

/// Formats the detailed object/ground/ballistic card shown in the docked `#map-hover-tooltip` pane.
#[must_use]
pub fn format_map_hover_tooltip_html(ins: &MapHoverInspection) -> String {
    let (badge, cls) = category_badge(ins.category);
    let rot_row = ins
        .rotation_deg
        .map(|d| format!(r#"<div><span class="muted">Facing:</span> {d}°</div>"#))
        .unwrap_or_default();
    let elev_row = if ins.elevation_cm != 0 {
        format!(
            r#"<div><span class="muted">Deck Elevation:</span> +{}cm</div>"#,
            ins.elevation_cm
        )
    } else {
        String::new()
    };
    let acoustic_row = if ins.acoustic_stealth_delta_ext != 0 {
        format!(
            r#"<div><span class="muted">Acoustics:</span> {:+} Δ_ext</div>"#,
            ins.acoustic_stealth_delta_ext
        )
    } else {
        String::new()
    };
    let faraday_row = if ins.in_faraday_zone {
        r#"<div><span class="muted">EM Shielding:</span> Faraday Enclosed</div>"#.to_string()
    } else {
        String::new()
    };
    let light_row = if ins.ambient_light_delta_ext != 0 {
        format!(
            r#"<div><span class="muted">Lighting:</span> {:+} Δ_ext</div>"#,
            ins.ambient_light_delta_ext
        )
    } else {
        String::new()
    };
    format!(
        r#"<div class="map-hover-tip-head"><span class="map-hover-badge {cls}">{badge}</span> <strong>{}</strong> <span class="mono muted">({:.2}m, {:.2}m)</span></div>
<div class="map-hover-tip-sub">{}</div>
<div class="map-hover-tip-grid">
  <div><span class="muted">Material:</span> {}</div>
  <div><span class="muted">Height:</span> {}cm</div>
  <div><span class="muted">Cover / LoS:</span> {}</div>
  {rot_row}
  {elev_row}
  {acoustic_row}
  {faraday_row}
  {light_row}
</div>"#,
        escape_html(&ins.title),
        ins.world_x_m,
        ins.world_y_m,
        escape_html(&ins.subtitle),
        escape_html(&ins.material_label),
        ins.height_cm,
        escape_html(&ins.cover_label),
    )
}

/// Formats the complete docked top-right Inspector pane HTML (`#map-hover-tooltip`) from `ui`,
/// including idle sector guidance when the cursor is not over the map and active weapon ballistics.
#[must_use]
pub fn format_map_inspect_popup_html(ui: &TacticalMapUiState) -> String {
    let foot = if crate::wasm_client::tutorial::is_tutorial_mode_active() {
        "Tutorial Hover Inspect · move cursor over tokens, cover, or walls"
    } else if ui.inspect_mode_pinned {
        "Inspect Pinned [I] · press I or click Inspect to close"
    } else {
        "Holding [Alt] · release Alt to hide"
    };
    let Some(ins) = ui.hover_inspection.as_ref() else {
        let ground = escape_html(ground_surface_label_for_preset(
            ui.map.theme_preset.as_deref(),
        ));
        return format!(
            r#"<div class="map-hover-tip-head"><span class="map-hover-badge map-hover-badge-ground">INSPECT</span> <strong>{ground}</strong></div>
<div class="map-hover-tip-sub">Move pointer over any token, wall, door, prop, or floor spot to inspect material, cover, and ballistics.</div>
<div class="map-hover-tip-foot muted">{foot}</div>"#
        );
    };
    let base = format_map_hover_tooltip_html(ins);
    let bal_row = ui
        .last_ballistic
        .as_ref()
        .map(|b| {
            format!(
                r#"<div class="map-hover-tip-ballistic"><span class="muted">Active Shot vs. Ray:</span> {}</div>"#,
                escape_html(&b.summary_label)
            )
        })
        .unwrap_or_default();
    format!(r#"{base}{bal_row}<div class="map-hover-tip-foot muted">{foot}</div>"#)
}

/// Refreshes the docked Inspector pop-up pane and coordinate readout pill when visible.
pub fn refresh_inspect_popup_if_visible() {
    sync_hover_tooltip_dom();
}

fn sync_hover_tooltip_dom() {
    let (pinned, alt_held, coords_txt, popup_html) = with_map_ui(|ui| {
        let coords = ui
            .hovered_point_m
            .map(|(x, y)| format!("{x:05.2}m, {y:05.2}m"))
            .unwrap_or_else(|| "Hover: --".to_string());
        let visible = ui.inspect_mode_pinned || ui.alt_inspect_held;
        let html = if visible {
            format_map_inspect_popup_html(ui)
        } else {
            String::new()
        };
        (ui.inspect_mode_pinned, ui.alt_inspect_held, coords, html)
    });
    set_text("map-hover-coords-pill", &coords_txt);
    set_text(
        "btn-map-inspect-toggle",
        if pinned {
            "Inspect: ON [I]"
        } else {
            "Inspect [Alt/I]"
        },
    );
    set_class(
        "btn-map-inspect-toggle",
        if pinned || alt_held {
            "btn btn-sm btn-accent"
        } else {
            "btn btn-sm btn-secondary"
        },
    );

    if pinned || alt_held {
        set_html("map-hover-tooltip", &popup_html);
        set_display("map-hover-tooltip", "block");
    } else {
        set_display("map-hover-tooltip", "none");
    }
}

/// Toggles persistent docked Inspect pop-up mode (`#btn-map-inspect-toggle` / `I` key).
#[wasm_bindgen]
pub fn satya_toggle_map_inspect_mode() {
    with_map_ui_mut(|ui| {
        ui.inspect_mode_pinned = !ui.inspect_mode_pinned;
    });
    sync_hover_tooltip_dom();
}

const HOVER_POINT_EPSILON_M: f32 = 0.001;

/// Which UI/render targets need updating after applying a continuous hover point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HoverUpdateOutcome {
    pub hud_dirty: bool,
    pub redraw_2d_overlay: bool,
    pub redraw_3d_wgpu: bool,
}

pub(crate) fn apply_hover_map_point(
    ui: &mut TacticalMapUiState,
    x_m: f32,
    y_m: f32,
    allow_ctrl_aim: bool,
) -> HoverUpdateOutcome {
    let (bw, bh) = ui.map.board_size_m();
    if !x_m.is_finite() || !y_m.is_finite() || x_m < 0.0 || y_m < 0.0 || x_m > bw || y_m > bh {
        let had = ui.hovered_point_m.is_some() || ui.hover_inspection.is_some();
        ui.hovered_point_m = None;
        ui.hovered_cell = None;
        ui.hover_inspection = None;
        if had {
            ui.recompute_hover_los();
            return HoverUpdateOutcome {
                hud_dirty: true,
                redraw_2d_overlay: ui.view_battlemap,
                redraw_3d_wgpu: !ui.view_battlemap,
            };
        }
        return HoverUpdateOutcome {
            hud_dirty: false,
            redraw_2d_overlay: false,
            redraw_3d_wgpu: false,
        };
    }
    let cell_m = ui.map.cell_size_m().max(0.25);
    let cell = (
        (x_m / cell_m)
            .floor()
            .clamp(0.0, (ui.map.grid_width - 1) as f32) as i32,
        (y_m / cell_m)
            .floor()
            .clamp(0.0, (ui.map.grid_height - 1) as f32) as i32,
    );
    let point_moved = ui
        .hovered_point_m
        .is_none_or(|(px, py)| (px - x_m).hypot(py - y_m) >= HOVER_POINT_EPSILON_M);
    let prev_ref = ui.hover_inspection.as_ref().map(|i| i.target_ref.clone());
    let next_ins = compute_hover_inspection(ui, x_m, y_m);
    let next_ref = next_ins.as_ref().map(|i| i.target_ref.clone());
    let ref_changed = prev_ref != next_ref;

    ui.hovered_point_m = Some((x_m, y_m));
    ui.hovered_cell = Some(cell);
    ui.hover_inspection = next_ins;
    let mut aim_changed = false;
    if ui.ctrl_aim_held
        && allow_ctrl_aim
        && let Some(sel_id) = ui.selected_entity_id.as_deref()
        && ui.map.token_floor(sel_id) == ui.map.active_floor
        && let Some(tok) = ui.map.tokens.iter().find(|t| t.entity_id == sel_id)
    {
        let origin_m = ui.map.token_pos_m(tok);
        if let Some(deg) = facing_deg_toward_point(origin_m, (x_m, y_m))
            && set_selected_token_facing_local(ui, deg).is_some()
        {
            ui.ctrl_aim_dirty = true;
            aim_changed = true;
        }
    }
    if point_moved || ref_changed || aim_changed {
        ui.recompute_hover_los();
        HoverUpdateOutcome {
            hud_dirty: true,
            redraw_2d_overlay: ui.view_battlemap,
            redraw_3d_wgpu: !ui.view_battlemap,
        }
    } else {
        HoverUpdateOutcome {
            hud_dirty: false,
            redraw_2d_overlay: false,
            redraw_3d_wgpu: false,
        }
    }
}

/// Updates continuous hover inspection at `(x_m, y_m)`.
#[wasm_bindgen]
pub fn satya_hover_map_point(x_m: f32, y_m: f32, _client_x: f32, _client_y: f32) {
    let allow_ctrl_aim = !crate::wasm_client::map_editor::is_editor_active()
        && !crate::wasm_client::tutorial::is_tutorial_mode_active();
    let outcome = with_map_ui_mut(|ui| apply_hover_map_point(ui, x_m, y_m, allow_ctrl_aim));

    sync_hover_tooltip_dom();
    if outcome.hud_dirty {
        set_html(
            "tabletop-map-los-hud",
            &with_map_ui(format_map_tactical_hud_html),
        );
    }
    if outcome.redraw_2d_overlay {
        sync_battlemap_svg_host();
    }
    if outcome.redraw_3d_wgpu {
        mark_map_wgpu_dirty();
        refresh_map_wgpu_if_active();
    }
}

/// Clears hover reticle & hides the floating inspector tooltip when the pointer exits the map.
#[wasm_bindgen]
pub fn satya_leave_map_hover() {
    let battlemap_on = with_map_ui_mut(|ui| {
        let had = ui.hovered_point_m.is_some() || ui.hover_inspection.is_some();
        ui.hovered_point_m = None;
        ui.hovered_cell = None;
        ui.hover_inspection = None;
        if had {
            ui.recompute_hover_los();
            Some(ui.view_battlemap)
        } else {
            None
        }
    });
    sync_hover_tooltip_dom();
    if let Some(is_2d) = battlemap_on {
        set_html(
            "tabletop-map-los-hud",
            &with_map_ui(format_map_tactical_hud_html),
        );
        if is_2d {
            sync_battlemap_svg_host();
        } else {
            mark_map_wgpu_dirty();
            refresh_map_wgpu_if_active();
        }
    }
}

/// Legacy cell-level hover entrypoint retained for existing callers/tests.
#[wasm_bindgen]
pub fn satya_hover_map_cell(gx: i32, gy: i32) {
    if gx < 0 || gy < 0 {
        satya_leave_map_hover();
        return;
    }
    let (xm, ym) = with_map_ui(|ui| {
        let cell_m = ui.map.cell_size_m().max(0.25);
        ((gx as f32 + 0.5) * cell_m, (gy as f32 + 0.5) * cell_m)
    });
    satya_hover_map_point(xm, ym, 0.0, 0.0);
}

fn is_maps_pane_active() -> bool {
    get_element("notebook-pane-maps")
        .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
        .is_some_and(|h| h.style().get_property_value("display").unwrap_or_default() != "none")
}

fn finish_ctrl_aim_and_sync() {
    let outcome = with_map_ui_mut(|ui| {
        let was_aim = ui.ctrl_aim_held;
        let was_dirty = ui.ctrl_aim_dirty;
        ui.ctrl_aim_held = false;
        ui.ctrl_aim_dirty = false;
        if !was_aim {
            return None;
        }
        let req = if was_dirty {
            build_selected_token_facing_sync_request(ui)
        } else {
            None
        };
        ui.recompute_selected_fov();
        Some((ui.view_battlemap, req))
    });
    let Some((battlemap_on, req)) = outcome else {
        return;
    };
    sync_map_fov_toggle_dom();
    set_html(
        "tabletop-map-los-hud",
        &with_map_ui(format_map_tactical_hud_html),
    );
    refresh_inspect_popup_if_visible();
    mark_map_wgpu_dirty();
    if battlemap_on {
        sync_battlemap_svg_host();
    } else {
        refresh_map_wgpu_if_active();
    }
    if let Some(r) = req {
        post_move_token_if_in_session(r);
    }
}

/// Handles `Alt` hold, `Ctrl`-hold cursor aim, 8-way Arrow compass snap, `V` FOV toggle,
/// `I` inspect toggle, and `R` brush rotation shortcuts while the Map pane is visible.
pub fn handle_map_global_keydown(ev: &web_sys::KeyboardEvent) {
    if ev.default_prevented() || is_keyboard_typing_target(ev) {
        return;
    }
    if ev.key() == "Alt" {
        if is_maps_pane_active() {
            with_map_ui_mut(|ui| ui.alt_inspect_held = true);
            sync_hover_tooltip_dom();
        }
        return;
    }
    if !is_maps_pane_active() {
        return;
    }
    if ev.key() == "Escape" && crate::wasm_client::map_token_spawner::is_token_click_place_armed() {
        ev.prevent_default();
        crate::wasm_client::map_token_spawner::cancel_token_click_place_mode();
        return;
    }
    if crate::wasm_client::map_editor::handle_editor_keydown(ev) {
        return;
    }
    if ev.key() == "Control" {
        if !crate::wasm_client::map_editor::is_editor_active()
            && !local_user_is_observer_in_session()
            && !ev.repeat()
        {
            let battlemap_on = with_map_ui_mut(|ui| {
                ui.ctrl_aim_held = true;
                ui.ctrl_aim_dirty = false;
                if let Some((hx, hy)) = ui.hovered_point_m
                    && let Some(sel_id) = ui.selected_entity_id.as_deref()
                    && ui.map.token_floor(sel_id) == ui.map.active_floor
                    && let Some(tok) = ui.map.tokens.iter().find(|t| t.entity_id == sel_id)
                {
                    let origin_m = ui.map.token_pos_m(tok);
                    if let Some(deg) = facing_deg_toward_point(origin_m, (hx, hy))
                        && set_selected_token_facing_local(ui, deg).is_some()
                    {
                        ui.ctrl_aim_dirty = true;
                    }
                }
                ui.recompute_selected_fov();
                ui.view_battlemap
            });
            sync_map_fov_toggle_dom();
            set_html(
                "tabletop-map-los-hud",
                &with_map_ui(format_map_tactical_hud_html),
            );
            refresh_inspect_popup_if_visible();
            mark_map_wgpu_dirty();
            if battlemap_on {
                sync_battlemap_svg_host();
            } else {
                refresh_map_wgpu_if_active();
            }
        }
        return;
    }
    if ev.ctrl_key() || ev.meta_key() {
        if ev.ctrl_key() {
            let had_aim = with_map_ui_mut(|ui| {
                let prev = ui.ctrl_aim_held;
                ui.ctrl_aim_held = false;
                ui.ctrl_aim_dirty = false;
                if prev {
                    ui.recompute_selected_fov();
                }
                prev
            });
            if had_aim {
                sync_map_fov_toggle_dom();
                mark_map_wgpu_dirty();
                if with_map_ui(|ui| ui.view_battlemap) {
                    sync_battlemap_svg_host();
                } else {
                    refresh_map_wgpu_if_active();
                }
            }
        }
        return;
    }
    let arrow_bit = arrow_key_bit(&ev.key());
    if arrow_bit != 0 {
        if !ev.alt_key()
            && !crate::wasm_client::map_editor::is_editor_active()
            && !local_user_is_observer_in_session()
        {
            let has_sel_on_floor = with_map_ui(|ui| {
                ui.selected_entity_id.as_deref().is_some_and(|id| {
                    ui.map.token_floor(id) == ui.map.active_floor
                        && ui.map.tokens.iter().any(|t| t.entity_id == id)
                })
            });
            if has_sel_on_floor {
                ev.prevent_default();
                let (battlemap_on, sync_req, changed) = with_map_ui_mut(|ui| {
                    ui.held_compass_arrows |= arrow_bit;
                    if ev.repeat() {
                        return (ui.view_battlemap, None, false);
                    }
                    let req = compass_facing_from_arrow_mask(ui.held_compass_arrows)
                        .and_then(|deg| set_selected_token_facing_local(ui, deg));
                    let ch = req.is_some();
                    (ui.view_battlemap, req, ch)
                });
                if changed {
                    set_html(
                        "tabletop-map-los-hud",
                        &with_map_ui(format_map_tactical_hud_html),
                    );
                    refresh_inspect_popup_if_visible();
                    mark_map_wgpu_dirty();
                    if battlemap_on {
                        sync_battlemap_svg_host();
                    } else {
                        refresh_map_wgpu_if_active();
                    }
                    if let Some(req) = sync_req {
                        post_move_token_if_in_session(req);
                    }
                }
            }
        }
        return;
    }
    match ev.key().as_str() {
        "v" | "V" => {
            if !ev.alt_key() && !crate::wasm_client::map_editor::is_editor_active() {
                satya_toggle_map_fov();
            }
        }
        "i" | "I" => {
            satya_toggle_map_inspect_mode();
        }
        "r" | "R" => {
            let delta = if ev.shift_key() { -15 } else { 15 };
            let (is_edit, rot) = with_map_ui_mut(|ui| {
                if ui.interaction_mode
                    != crate::wasm_client::map_3d::MapInteractionMode::EditTerrain
                {
                    return (false, ui.edit_prop_rotation_deg);
                }
                ui.edit_prop_rotation_deg = (ui.edit_prop_rotation_deg + delta).rem_euclid(360);
                (true, ui.edit_prop_rotation_deg)
            });
            if is_edit {
                crate::wasm_client::dom::set_input_value("map-prop-rot-deg", &rot.to_string());
                set_text("btn-map-prop-rotate", &format!("Rot {rot}°"));
                sync_battlemap_svg_host();
            }
        }
        _ => {}
    }
}

/// Releases `Alt`-hold tooltip preview, `Ctrl`-hold cursor aim, and Arrow compass bitmasks cleanly.
pub fn handle_map_global_keyup(ev: &web_sys::KeyboardEvent) {
    if ev.key() == "Alt" {
        let was_held = with_map_ui_mut(|ui| {
            let prev = ui.alt_inspect_held;
            ui.alt_inspect_held = false;
            prev
        });
        if was_held {
            sync_hover_tooltip_dom();
        }
        return;
    }
    if ev.key() == "Control" {
        finish_ctrl_aim_and_sync();
        return;
    }
    let arrow_bit = arrow_key_bit(&ev.key());
    if arrow_bit != 0 {
        with_map_ui_mut(|ui| {
            ui.held_compass_arrows &= !arrow_bit;
        });
    }
}

/// Resets held modifier/arrow keys when the browser window loses focus.
pub fn handle_map_global_blur() {
    let was_alt = with_map_ui_mut(|ui| {
        let prev = ui.alt_inspect_held;
        ui.alt_inspect_held = false;
        ui.held_compass_arrows = 0;
        prev
    });
    if was_alt {
        sync_hover_tooltip_dom();
    }
    finish_ctrl_aim_and_sync();
}

#[cfg(test)]
mod tests {
    use super::*;
    use satya_maps::map_dressing::make_prop_at_cm;
    use satya_schema::{
        EdgeSide, MapWallEdge, MaterialClass, PropKind, TokenPlacement, WallEdgeKind,
    };

    #[test]
    fn hover_inspector_identifies_tokens_walls_car_parts_trees_surfaces_and_ground() {
        let mut ui = TacticalMapUiState::default();
        ui.map.theme_preset = Some("urban_crossroads".to_string());
        ui.map.surfaces.clear();
        ui.map.wall_edges = vec![MapWallEdge {
            x: 4,
            y: 4,
            side: EdgeSide::North,
            kind: WallEdgeKind::Wall,
            material: MaterialClass::Brick,
        }];
        ui.map.props = vec![
            make_prop_at_cm(PropKind::Car, 750, 550, 33, None, 1),
            make_prop_at_cm(PropKind::LargeTree, 1250, 550, 0, None, 2),
            make_prop_at_cm(PropKind::StonePath, 350, 950, 0, None, 3),
        ];
        ui.map.tokens = vec![TokenPlacement {
            entity_id: "pc-vance".to_string(),
            label: "Capt. Vance".to_string(),
            x: 2,
            y: 5,
            visibility: satya_schema::MessageVisibility::Public,
        }];
        ui.map.set_token_pos_cm("pc-vance", 240, 540);

        let tok = compute_hover_inspection(&ui, 2.40, 5.40).expect("token hover");
        assert_eq!(tok.category, MapHoverCategory::Token);
        assert!(tok.title.contains("Capt. Vance"));

        let edge = compute_hover_inspection(&ui, 4.50, 4.02).expect("wall edge hover");
        assert_eq!(edge.category, MapHoverCategory::EdgeBarrier);
        assert_eq!(edge.title, "Brick masonry Wall");

        let eng_rad = 33.0_f32.to_radians();
        let cab_pt = compute_hover_inspection(&ui, 7.50, 5.50).expect("car cabin hover");
        let eng_pt = compute_hover_inspection(
            &ui,
            7.50 - 2.00 * eng_rad.sin(),
            5.50 + 2.00 * eng_rad.cos(),
        )
        .expect("car engine bay hover");
        assert!(eng_pt.title.contains("Engine Block"));
        assert!(eng_pt.material_label.contains("Armor") || eng_pt.subtitle.contains("Engine"));
        assert!(cab_pt.material_label.contains("Vehicle") || cab_pt.cover_label.contains("Cover"));

        let trunk = compute_hover_inspection(&ui, 12.50, 5.50).expect("tree trunk hover");
        assert_eq!(trunk.category, MapHoverCategory::SolidProp);
        let canopy = compute_hover_inspection(&ui, 13.20, 5.50).expect("tree canopy hover");
        assert_eq!(canopy.category, MapHoverCategory::SolidProp);
        assert!(canopy.title.contains("Canopy"));

        let stone = compute_hover_inspection(&ui, 3.50, 9.50).expect("stone path hover");
        assert_eq!(stone.category, MapHoverCategory::SurfaceProp);

        let ground = compute_hover_inspection(&ui, 1.50, 1.50).expect("ground hover");
        assert_eq!(ground.category, MapHoverCategory::Ground);
        assert!(ground.title.contains("Asphalt Roadway"));

        let idle_popup = format_map_inspect_popup_html(&ui);
        assert!(idle_popup.contains("INSPECT") && idle_popup.contains("Asphalt Roadway"));

        ui.hover_inspection = Some(eng_pt.clone());
        let popup = format_map_inspect_popup_html(&ui);
        let tip = format_map_hover_tooltip_html(&eng_pt);
        assert!(popup.contains("OBJECT") && popup.contains("map-hover-badge"));
        assert!(tip.contains("Armor") || tip.contains("Car"));
    }

    #[test]
    fn miniature_rotation_compass_ctrl_aim_fov_svg_and_hud_awareness() {
        use crate::wasm_client::map_2d_art_overlay::format_battlemap_overlay_inner;
        use crate::wasm_client::map_3d_input::{
            ARROW_MASK_DOWN, ARROW_MASK_LEFT, ARROW_MASK_RIGHT, ARROW_MASK_UP, arrow_key_bit,
            compass_facing_from_arrow_mask, facing_deg_toward_point,
            set_selected_token_facing_local,
        };

        // 1. Arrow key bitmask & 8-way compass snap + opposing cancellation
        assert_eq!(arrow_key_bit("ArrowUp"), ARROW_MASK_UP);
        assert_eq!(arrow_key_bit("ArrowRight"), ARROW_MASK_RIGHT);
        assert_eq!(arrow_key_bit("ArrowDown"), ARROW_MASK_DOWN);
        assert_eq!(arrow_key_bit("ArrowLeft"), ARROW_MASK_LEFT);
        assert_eq!(arrow_key_bit("KeyW"), 0);

        assert_eq!(compass_facing_from_arrow_mask(ARROW_MASK_UP), Some(0));
        assert_eq!(
            compass_facing_from_arrow_mask(ARROW_MASK_UP | ARROW_MASK_RIGHT),
            Some(45)
        );
        assert_eq!(compass_facing_from_arrow_mask(ARROW_MASK_RIGHT), Some(90));
        assert_eq!(
            compass_facing_from_arrow_mask(ARROW_MASK_RIGHT | ARROW_MASK_DOWN),
            Some(135)
        );
        assert_eq!(compass_facing_from_arrow_mask(ARROW_MASK_DOWN), Some(180));
        assert_eq!(
            compass_facing_from_arrow_mask(ARROW_MASK_DOWN | ARROW_MASK_LEFT),
            Some(225)
        );
        assert_eq!(compass_facing_from_arrow_mask(ARROW_MASK_LEFT), Some(270));
        assert_eq!(
            compass_facing_from_arrow_mask(ARROW_MASK_LEFT | ARROW_MASK_UP),
            Some(315)
        );
        assert_eq!(
            compass_facing_from_arrow_mask(ARROW_MASK_UP | ARROW_MASK_DOWN),
            None
        );
        assert_eq!(
            compass_facing_from_arrow_mask(ARROW_MASK_LEFT | ARROW_MASK_RIGHT),
            None
        );
        assert_eq!(compass_facing_from_arrow_mask(0), None);

        // 2. Cursor-aim compass degrees + 0.04m deadzone
        assert_eq!(facing_deg_toward_point((5.0, 5.0), (5.01, 5.01)), None);
        assert_eq!(facing_deg_toward_point((5.0, 5.0), (5.0, 2.0)), Some(0));
        assert_eq!(facing_deg_toward_point((5.0, 5.0), (7.0, 3.0)), Some(45));
        assert_eq!(facing_deg_toward_point((5.0, 5.0), (8.0, 5.0)), Some(90));
        assert_eq!(facing_deg_toward_point((5.0, 5.0), (5.0, 8.0)), Some(180));
        assert_eq!(facing_deg_toward_point((5.0, 5.0), (2.0, 5.0)), Some(270));

        // 3. set_selected_token_facing_local + SVG FOV overlay toggle + HUD awareness pills
        let mut ui = TacticalMapUiState::default();
        assert!(!ui.show_fov_overlay);
        assert!(ui.selected_fov.is_none());
        let svg_off = format_battlemap_overlay_inner(&ui);
        assert!(!svg_off.contains("map-token-fov-overlay"));

        ui.show_fov_overlay = true;
        let sync_req = set_selected_token_facing_local(&mut ui, 0)
            .expect("changing facing from 90° to 0° must produce sync request");
        assert_eq!(sync_req.facing_deg, Some(0));
        assert!(ui.selected_fov.is_some());
        assert!(
            set_selected_token_facing_local(&mut ui, 0).is_none(),
            "repeating same facing must no-op"
        );
        let svg_on = format_battlemap_overlay_inner(&ui);
        assert!(svg_on.contains("map-token-fov-overlay"));

        ui.show_fov_overlay = false;
        ui.ctrl_aim_held = true;
        set_selected_token_facing_local(&mut ui, 45);
        let svg_ctrl = format_battlemap_overlay_inner(&ui);
        assert!(svg_ctrl.contains("map-token-fov-overlay"));
        assert!(svg_ctrl.contains("045° NE"));

        let sel_id = ui.selected_entity_id.clone().unwrap();
        let tok = ui
            .map
            .tokens
            .iter()
            .find(|t| t.entity_id == sel_id)
            .unwrap()
            .clone();
        let (ox, oy) = ui.map.token_pos_m(&tok);

        // Front (facing NE 45° -> point at NE)
        ui.hovered_point_m = Some((ox + 3.0, oy - 3.0));
        ui.recompute_overlays();
        let hud_front = format_map_tactical_hud_html(&ui);
        assert!(hud_front.contains("045° NE"), "{hud_front}");
        assert!(hud_front.contains(">Front<"), "{hud_front}");

        // Peripheral (facing NE 45° -> point at SE 135° = 90° off axis)
        ui.hovered_point_m = Some((ox + 2.0, oy + 2.0));
        ui.recompute_overlays();
        let hud_periph = format_map_tactical_hud_html(&ui);
        assert!(hud_periph.contains(">Peripheral<"), "{hud_periph}");

        // Blindspot (facing NE 45° -> point at SW 225° = 180° behind)
        ui.hovered_point_m = Some((ox - 2.0, oy + 2.0));
        ui.recompute_overlays();
        let hud_rear = format_map_tactical_hud_html(&ui);
        assert!(hud_rear.contains(">Blindspot<"), "{hud_rear}");
    }

    #[test]
    fn continuous_hover_tracks_free_floating_los_within_single_grid_cell() {
        use crate::wasm_client::map_2d_art::BATTLEMAP_CELL_PX;
        use crate::wasm_client::map_2d_art_overlay::format_battlemap_overlay_inner;

        let mut ui = TacticalMapUiState {
            interaction_mode: crate::wasm_client::map_3d::MapInteractionMode::MoveOrSelect,
            view_battlemap: true,
            ..Default::default()
        };
        let expected_strips_len = ui.reachable_strips.len();
        assert!(expected_strips_len > 0);

        let first = apply_hover_map_point(&mut ui, 4.05, 5.15, true);
        assert_eq!(
            first,
            HoverUpdateOutcome {
                hud_dirty: true,
                redraw_2d_overlay: true,
                redraw_3d_wgpu: false,
            }
        );
        assert_eq!(ui.hovered_cell, Some((4, 5)));

        // Move within the exact same (4, 5) grid cell in MoveOrSelect mode
        let inside_cell = apply_hover_map_point(&mut ui, 4.62, 5.73, true);
        assert_eq!(
            inside_cell,
            HoverUpdateOutcome {
                hud_dirty: true,
                redraw_2d_overlay: true,
                redraw_3d_wgpu: false,
            }
        );
        assert_eq!(ui.hovered_cell, Some((4, 5)));
        let los = ui.last_los.as_ref().expect("last_los should be present");
        assert!((los.target_m.0 - 4.62).abs() < 1e-4);
        assert!((los.target_m.1 - 5.73).abs() < 1e-4);
        assert_eq!(ui.reachable_strips.len(), expected_strips_len);

        let svg = format_battlemap_overlay_inner(&ui);
        let expected_x2 = format!("x2=\"{:.1}\"", 4.62 * BATTLEMAP_CELL_PX as f32);
        let expected_y2 = format!("y2=\"{:.1}\"", 5.73 * BATTLEMAP_CELL_PX as f32);
        assert!(
            svg.contains(&expected_x2) && svg.contains(&expected_y2),
            "SVG LoS line endpoint must follow sub-cell cursor ({expected_x2}, {expected_y2})"
        );

        // Repeating the identical point must not trigger redundant redraws
        let repeat = apply_hover_map_point(&mut ui, 4.62, 5.73, true);
        assert_eq!(
            repeat,
            HoverUpdateOutcome {
                hud_dirty: false,
                redraw_2d_overlay: false,
                redraw_3d_wgpu: false,
            }
        );

        // 3D Diorama mode must mark wgpu dirty inside the same cell without rebuilding 2D SVG
        ui.view_battlemap = false;
        let inside_3d = apply_hover_map_point(&mut ui, 4.85, 5.90, true);
        assert_eq!(
            inside_3d,
            HoverUpdateOutcome {
                hud_dirty: true,
                redraw_2d_overlay: false,
                redraw_3d_wgpu: true,
            }
        );
        let los_3d = ui.last_los.as_ref().expect("last_los in 3D");
        assert!((los_3d.target_m.0 - 4.85).abs() < 1e-4);
        assert!((los_3d.target_m.1 - 5.90).abs() < 1e-4);

        // Moving out of bounds clears hover and marks 3D wgpu dirty
        let oob = apply_hover_map_point(&mut ui, -1.0, 5.0, true);
        assert_eq!(
            oob,
            HoverUpdateOutcome {
                hud_dirty: true,
                redraw_2d_overlay: false,
                redraw_3d_wgpu: true,
            }
        );
        assert!(ui.hovered_point_m.is_none());
    }
}
