//! 2D SVG Battlemap DOM Camera Controls and Authoring Guards (`map_2d_camera`).
//!
//! Pure camera math and `can_author_map` live in `satya_map_art::camera`; this module binds them
//! to DOM SVG `viewBox` updates, pointer/wheel events, and `with_state` authoring permissions.

use crate::wasm_client::dom::{get_element, set_display, set_text};
use crate::wasm_client::map_3d::{with_map_ui, with_map_ui_mut};
use crate::wasm_client::map_3d_input::{
    continue_session_map_in_direction, handle_map_point_clicked,
};
use crate::wasm_client::map_3d_wgpu::{current_3d_map_zoom_and_pan, zoom_3d_map_camera_by};
use crate::wasm_client::map_hover_inspect::{satya_hover_map_point, satya_leave_map_hover};
use crate::wasm_client::state::with_state;
use satya_map_art::{
    BUTTON_ZOOM_STEP, CameraDragState, ClientRect2d, DRAG_THRESHOLD_PX, MAX_ZOOM_2D, MIN_ZOOM_2D,
    WHEEL_ZOOM_STEP, active_panned_continuation_dirs_2d, active_panned_continuation_dirs_3d,
    can_author_map,
};
use satya_maps::tactical_map::preview_continuation_tooltip;
use satya_schema::MapContinuationDir;
use wasm_bindgen::prelude::*;

/// Checks whether the local browser user is permitted to continue or edit the active session map.
#[must_use]
pub fn local_user_can_author_map() -> bool {
    with_state(|st| {
        if st.tutorial.active {
            false
        } else if st.session_id.is_none() {
            true
        } else {
            can_author_map(st.self_participant.as_ref(), &st.roster)
        }
    })
}

fn overlay_rect_dims() -> Option<ClientRect2d> {
    let el = get_element("battlemap-overlay")?;
    let r = el.get_bounding_client_rect();
    let (width, height) = (r.width() as f32, r.height() as f32);
    if width > 1.0 && height > 1.0 {
        Some(ClientRect2d {
            left: r.left() as f32,
            top: r.top() as f32,
            width,
            height,
        })
    } else {
        None
    }
}

/// Synchronizes the 2D `viewBox` attributes, `#map-zoom-readout` badge, and edge continuation buttons/tooltips.
pub fn sync_map_camera_and_edge_controls_dom() {
    let rect_aspect = overlay_rect_dims().map(|r| r.width / r.height);
    let can_author = local_user_can_author_map();
    let (zoom_3d, pan_3d) = current_3d_map_zoom_and_pan();

    let (view_box, zoom_pct, battlemap_on, dirs, tooltips) = with_map_ui(|ui| {
        let board = ui.map.board_size_m();
        let vb = ui.camera_2d.view_box_attr(board, ui.map.cell_size_m());
        let zoom_val = if ui.view_battlemap {
            ui.camera_2d.zoom
        } else {
            zoom_3d
        };
        let dirs = if !can_author || ui.continuation_in_flight {
            Vec::new()
        } else if ui.view_battlemap {
            active_panned_continuation_dirs_2d(&ui.camera_2d, &ui.map, rect_aspect)
        } else {
            active_panned_continuation_dirs_3d(pan_3d, &ui.map)
        };
        let tooltips: Vec<(MapContinuationDir, String)> = dirs
            .iter()
            .map(|&d| (d, preview_continuation_tooltip(&ui.map, d)))
            .collect();
        (
            vb,
            (zoom_val * 100.0).round() as i32,
            ui.view_battlemap,
            dirs,
            tooltips,
        )
    });

    if battlemap_on {
        if let Some(art) = get_element("battlemap-art") {
            let _ = art.set_attribute("viewBox", &view_box);
        }
        if let Some(overlay) = get_element("battlemap-overlay") {
            let _ = overlay.set_attribute("viewBox", &view_box);
        }
    }
    set_text("map-zoom-readout", &format!("{zoom_pct}%"));

    for (dir, id) in [
        (MapContinuationDir::North, "btn-map-continue-north"),
        (MapContinuationDir::South, "btn-map-continue-south"),
        (MapContinuationDir::West, "btn-map-continue-west"),
        (MapContinuationDir::East, "btn-map-continue-east"),
    ] {
        let visible = dirs.contains(&dir);
        set_display(id, if visible { "inline-flex" } else { "none" });
        if visible
            && let Some((_, tip)) = tooltips.iter().find(|(d, _)| *d == dir)
            && let Some(el) = get_element(id)
        {
            let _ = el.set_attribute("title", tip);
        }
    }
}

/// Handles mouse-wheel zoom centered on cursor inside the 2D SVG battlemap.
#[wasm_bindgen]
pub fn satya_battlemap_wheel(delta_y: f32, client_x: f32, client_y: f32) {
    let factor = if delta_y < 0.0 {
        WHEEL_ZOOM_STEP
    } else {
        1.0 / WHEEL_ZOOM_STEP
    };
    let rect = overlay_rect_dims();
    with_map_ui_mut(|ui| {
        let board = ui.map.board_size_m();
        let cell_m = ui.map.cell_size_m();
        if let Some(r) = rect {
            ui.camera_2d
                .zoom_around_client_point(factor, (client_x, client_y), r, board, cell_m);
        } else {
            ui.camera_2d.zoom = (ui.camera_2d.zoom * factor).clamp(MIN_ZOOM_2D, MAX_ZOOM_2D);
        }
    });
    sync_map_camera_and_edge_controls_dom();
}

/// Starts 2D SVG pointer press/drag tracking on `#battlemap-overlay`.
#[wasm_bindgen]
pub fn satya_battlemap_mouse_down(button: i32, client_x: f32, client_y: f32) {
    if !(0..=2).contains(&button) {
        return;
    }
    if button == 0
        && crate::wasm_client::map_editor::is_editor_active()
        && !crate::wasm_client::map_token_spawner::is_token_click_place_armed()
        && let Some(rect) = overlay_rect_dims()
    {
        let metric = with_map_ui(|ui| {
            ui.camera_2d.unproject_client_to_metric(
                client_x,
                client_y,
                rect,
                ui.map.board_size_m(),
                ui.map.cell_size_m(),
            )
        });
        if let Some((mx, my)) = metric {
            crate::wasm_client::map_editor::handle_editor_pointer_down(mx, my);
            return;
        }
    }
    with_map_ui_mut(|ui| {
        ui.camera_2d.drag = Some(CameraDragState {
            moved: false,
            start_client: (client_x, client_y),
            last_client: (client_x, client_y),
        });
        ui.camera_2d.overscroll_px = (0.0, 0.0);
    });
}

/// Handles 2D SVG pointer drag-panning, boundary overscroll continuation, and hover coordinate tracking.
#[wasm_bindgen]
pub fn satya_battlemap_mouse_move(buttons: i32, client_x: f32, client_y: f32) {
    let Some(rect) = overlay_rect_dims() else {
        return;
    };
    let can_author = local_user_can_author_map();
    let (did_pan, overscroll_dir, hover_metric) = with_map_ui_mut(|ui| {
        if ui.camera_2d.drag.is_some() && (buttons & 7) == 0 {
            ui.camera_2d.clear_drag();
        }
        let board = ui.map.board_size_m();
        let cell_m = ui.map.cell_size_m();
        let mut pan_delta = None;
        if let Some(drag) = ui.camera_2d.drag.as_mut() {
            let (sx, sy) = drag.start_client;
            if !drag.moved
                && ((client_x - sx).abs() > DRAG_THRESHOLD_PX
                    || (client_y - sy).abs() > DRAG_THRESHOLD_PX)
            {
                drag.moved = true;
            }
            if drag.moved {
                let (lx, ly) = drag.last_client;
                drag.last_client = (client_x, client_y);
                pan_delta = Some((client_x - lx, client_y - ly));
            }
        }
        if let Some((dx, dy)) = pan_delta {
            let dir =
                ui.camera_2d
                    .pan_by_client_delta(dx, dy, rect.width, rect.height, board, cell_m);
            return (true, dir.filter(|_| can_author), None);
        }
        let metric = ui
            .camera_2d
            .unproject_client_to_metric(client_x, client_y, rect, board, cell_m);
        (false, None, metric)
    });

    if did_pan {
        sync_map_camera_and_edge_controls_dom();
    } else if let Some((fx, fy)) = hover_metric {
        let editor_moved = if (buttons & 1) != 0
            && crate::wasm_client::map_editor::is_editor_active()
            && !crate::wasm_client::map_token_spawner::is_token_click_place_armed()
        {
            crate::wasm_client::map_editor::handle_editor_pointer_move(fx, fy)
        } else {
            false
        };
        if !editor_moved {
            satya_hover_map_point(fx, fy, client_x, client_y);
        }
    }
    if let Some(dir) = overscroll_dir {
        continue_session_map_in_direction(dir);
    }
}

/// Finishes 2D SVG pointer interaction and dispatches left-click map action when not dragged.
#[wasm_bindgen]
pub fn satya_battlemap_mouse_up(button: i32, client_x: f32, client_y: f32) {
    if crate::wasm_client::tutorial::is_tutorial_mode_active() {
        with_map_ui_mut(|ui| ui.camera_2d.clear_drag());
        return;
    }
    let rect = overlay_rect_dims();
    if button == 0
        && crate::wasm_client::map_editor::is_editor_active()
        && !crate::wasm_client::map_token_spawner::is_token_click_place_armed()
        && !with_map_ui(|ui| ui.camera_2d.drag.is_some())
    {
        if let Some(r) = rect {
            let metric = with_map_ui(|ui| {
                ui.camera_2d.unproject_client_to_metric(
                    client_x,
                    client_y,
                    r,
                    ui.map.board_size_m(),
                    ui.map.cell_size_m(),
                )
            });
            if let Some((fx, fy)) = metric {
                crate::wasm_client::map_editor::handle_editor_pointer_up(fx, fy);
            }
        }
        return;
    }
    let click_metric = with_map_ui_mut(|ui| {
        let should_click = button == 0 && !ui.camera_2d.drag.is_some_and(|d| d.moved);
        ui.camera_2d.clear_drag();
        if !should_click {
            return None;
        }
        let r = rect?;
        ui.camera_2d.unproject_client_to_metric(
            client_x,
            client_y,
            r,
            ui.map.board_size_m(),
            ui.map.cell_size_m(),
        )
    });
    if let Some((fx, fy)) = click_metric {
        handle_map_point_clicked(fx, fy);
    }
}

/// Cancels active 2D drag/overscroll state when the pointer leaves `#battlemap-overlay`.
#[wasm_bindgen]
pub fn satya_battlemap_mouse_leave() {
    with_map_ui_mut(|ui| ui.camera_2d.clear_drag());
    satya_leave_map_hover();
}

fn zoom_active_map_by(factor: f32) {
    let battlemap_on = with_map_ui(|ui| ui.view_battlemap);
    if battlemap_on {
        let rect = overlay_rect_dims();
        with_map_ui_mut(|ui| {
            let (board, cell_m) = (ui.map.board_size_m(), ui.map.cell_size_m());
            if let Some(r) = rect {
                ui.camera_2d.zoom_around_client_point(
                    factor,
                    (r.left + r.width * 0.5, r.top + r.height * 0.5),
                    r,
                    board,
                    cell_m,
                );
            } else {
                ui.camera_2d.zoom = (ui.camera_2d.zoom * factor).clamp(MIN_ZOOM_2D, MAX_ZOOM_2D);
            }
        });
    } else {
        zoom_3d_map_camera_by(factor);
    }
    sync_map_camera_and_edge_controls_dom();
}

/// Zooms in on the active tactical map (`#btn-map-zoom-in`).
#[wasm_bindgen]
pub fn satya_zoom_map_in() {
    zoom_active_map_by(BUTTON_ZOOM_STEP);
}

/// Zooms out on the active tactical map (`#btn-map-zoom-out`).
#[wasm_bindgen]
pub fn satya_zoom_map_out() {
    zoom_active_map_by(1.0 / BUTTON_ZOOM_STEP);
}

/// Triggers seamless procedural continuation along a cardinal map boundary (`NORTH`/`SOUTH`/`EAST`/`WEST`).
#[wasm_bindgen]
pub fn satya_continue_map_dir(dir_code: String) {
    if let Some(dir) = MapContinuationDir::from_code_str(&dir_code) {
        continue_session_map_in_direction(dir);
    }
}
