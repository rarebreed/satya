//! Continuous Tactical Map Click, Token Selection/Movement, Procedural Sector Generation,
//! and Server REST Synchronization (`map_3d_input`).
//!
//! Companion to [`crate::wasm_client::map_3d`], re-exported flatly so all `window.satya*`
//! bindings stay unchanged.

use crate::wasm_client::dom::{fetch_json, input_value, select_value, set_input_value, set_select_value};
use crate::wasm_client::map_3d::{
    apply_incoming_map_update, mark_map_wgpu_dirty, parse_movement_gait_code,
    refresh_map_dom_and_wgpu, resolve_token_visual, with_map_ui, with_map_ui_mut,
};
use crate::wasm_client::state::{CombatTabMode, with_state, with_state_mut};
use satya_engine::ballistics::lookup_firearm_preset;
use satya_maps::tactical_map::{SectorPreset, build_procedural_map_request};
use satya_maps::tactical_map_geom::{TOKEN_PICK_RADIUS_M, resolve_token_destination_cm};
use satya_schema::tactical_map_dto::MapScalePreset;
use satya_schema::{
    GenerateSessionMapRequest, GmMapUpdateRequest, MessageVisibility, MoveMapTokenRequest,
    TokenPlacement, TokenVisualSpec,
};
use wasm_bindgen::prelude::*;

/// Handles clicking a `(gx, gy)` grid cell in either the 2D SVG fallback or JS automation.
#[wasm_bindgen]
pub fn satya_click_map_cell(gx: i32, gy: i32) {
    handle_map_grid_cell_clicked(gx, gy);
}

pub(crate) fn local_user_is_observer_in_session() -> bool {
    with_state(crate::wasm_client::state::SatyaWasmState::is_active_observer)
}

/// Bitmask constants for 8-way compass arrow-key miniature rotation.
pub const ARROW_MASK_UP: u8 = 1 << 0;
pub const ARROW_MASK_RIGHT: u8 = 1 << 1;
pub const ARROW_MASK_DOWN: u8 = 1 << 2;
pub const ARROW_MASK_LEFT: u8 = 1 << 3;

/// Maps `"ArrowUp"` / `"ArrowRight"` / `"ArrowDown"` / `"ArrowLeft"` to a bitmask flag (`0` otherwise).
#[must_use]
pub fn arrow_key_bit(key: &str) -> u8 {
    match key {
        "ArrowUp" => ARROW_MASK_UP,
        "ArrowRight" => ARROW_MASK_RIGHT,
        "ArrowDown" => ARROW_MASK_DOWN,
        "ArrowLeft" => ARROW_MASK_LEFT,
        _ => 0,
    }
}

/// Resolves an 8-way compass heading (`0° = N`, `45° = NE`, ..., `315° = NW`) from held arrow bits.
/// Opposing arrows (`Up + Down`, `Left + Right`) cancel cleanly; zero net direction returns `None`.
#[must_use]
pub fn compass_facing_from_arrow_mask(mask: u8) -> Option<i32> {
    let dy = i32::from((mask & ARROW_MASK_DOWN) != 0) - i32::from((mask & ARROW_MASK_UP) != 0);
    let dx = i32::from((mask & ARROW_MASK_RIGHT) != 0) - i32::from((mask & ARROW_MASK_LEFT) != 0);
    match (dx, dy) {
        (0, -1) => Some(0),
        (1, -1) => Some(45),
        (1, 0) => Some(90),
        (1, 1) => Some(135),
        (0, 1) => Some(180),
        (-1, 1) => Some(225),
        (-1, 0) => Some(270),
        (-1, -1) => Some(315),
        _ => None,
    }
}

/// Computes compass degrees (`0° = North/-y`, `90° = East/+x`) from `origin_m` toward `target_m`,
/// returning `None` inside a `0.04m` deadzone around `origin_m`.
#[must_use]
pub fn facing_deg_toward_point(origin_m: (f32, f32), target_m: (f32, f32)) -> Option<i32> {
    let dx = target_m.0 - origin_m.0;
    let dy = target_m.1 - origin_m.1;
    if !dx.is_finite() || !dy.is_finite() || dx.hypot(dy) < 0.04 {
        return None;
    }
    Some(((dx.atan2(-dy).to_degrees().round() as i32) + 360) % 360)
}

/// Builds a [`MoveMapTokenRequest`] syncing the selected token's current position, visual style,
/// and `facing_deg` without altering its placement.
#[must_use]
pub fn build_selected_token_facing_sync_request(
    ui: &crate::wasm_client::map_3d::TacticalMapUiState,
) -> Option<MoveMapTokenRequest> {
    let sel_id = ui.selected_entity_id.as_ref()?;
    let tok = ui.map.tokens.iter().find(|t| &t.entity_id == sel_id)?;
    let (px_cm, py_cm) = ui.map.token_pos_cm(tok);
    let (preset, color, facing_f) = resolve_token_visual(&ui.map, tok);
    let vis = ui.map.visual_for(sel_id);
    let facing = (facing_f.round() as i32).rem_euclid(360);
    Some(MoveMapTokenRequest {
        entity_id: sel_id.clone(),
        label: Some(tok.label.clone()),
        to_x: tok.x,
        to_y: tok.y,
        to_x_cm: Some(px_cm),
        to_y_cm: Some(py_cm),
        to_floor: None,
        facing_deg: Some(facing),
        model_preset: Some(preset),
        color_hex: Some(color),
        stance_pose: Some(vis.map_or(satya_schema::TokenStanceKind::Standing, |v| v.stance_pose)),
        portrait_url: vis.and_then(|v| v.portrait_url.clone()),
        visibility: Some(tok.visibility),
        remove: false,
    })
}

/// Updates the selected active-floor miniature's local `facing_deg`, recomputes its FOV cone, and
/// returns a [`MoveMapTokenRequest`] if `facing_deg` changed (or no visual override existed yet).
pub fn set_selected_token_facing_local(
    ui: &mut crate::wasm_client::map_3d::TacticalMapUiState,
    facing_deg: i32,
) -> Option<MoveMapTokenRequest> {
    let sel_id = ui.selected_entity_id.clone()?;
    if ui.map.token_floor(&sel_id) != ui.map.active_floor {
        return None;
    }
    let tok = ui
        .map
        .tokens
        .iter()
        .find(|t| t.entity_id == sel_id)?
        .clone();
    let facing = facing_deg.rem_euclid(360);
    if ui
        .map
        .visual_for(&sel_id)
        .is_some_and(|v| v.facing_deg.rem_euclid(360) == facing)
    {
        return None;
    }
    let (px_cm, py_cm) = ui.map.token_pos_cm(&tok);
    if let Some(vis) = ui
        .map
        .token_visuals
        .iter_mut()
        .find(|v| v.entity_id == sel_id)
    {
        vis.facing_deg = facing;
    } else {
        let (p_default, c_default, _) = resolve_token_visual(&ui.map, &tok);
        let tok_fl = ui.map.token_floor(&sel_id);
        ui.map.token_visuals.push(TokenVisualSpec {
            entity_id: sel_id,
            model_preset: p_default,
            color_hex: c_default,
            facing_deg: facing,
            elevation_cm: ui.map.floor_elevation_cm(tok_fl),
            floor_index: tok_fl,
            stance_pose: satya_schema::TokenStanceKind::Standing,
            portrait_url: None,
            pos_x_cm: Some(px_cm),
            pos_y_cm: Some(py_cm),
        });
    }
    ui.recompute_selected_fov();
    build_selected_token_facing_sync_request(ui)
}

/// Toggles the selected miniature's wall-clipped Field-of-View & awareness cones (`#btn-map-fov-toggle` / `V`).
#[wasm_bindgen]
pub fn satya_toggle_map_fov() {
    let battlemap_on = with_map_ui_mut(|ui| {
        ui.show_fov_overlay = !ui.show_fov_overlay;
        ui.recompute_selected_fov();
        ui.view_battlemap
    });
    crate::wasm_client::map_3d::sync_map_fov_toggle_dom();
    mark_map_wgpu_dirty();
    if battlemap_on {
        crate::wasm_client::map_2d_art_overlay::sync_battlemap_svg_host();
    } else {
        crate::wasm_client::map_3d::refresh_map_wgpu_if_active();
    }
}

fn post_set_active_floor_if_in_session(floor_idx: i32) {
    if !crate::wasm_client::map_2d_camera::local_user_can_author_map() {
        return;
    }
    crate::wasm_client::map_3d::post_session_map_edit(GenerateSessionMapRequest {
        set_active_floor: Some(floor_idx),
        populate_roster_tokens: false,
        ..Default::default()
    });
}

/// Selects a token miniature by `entity_id`, switching active floors if needed, and updates overlays.
#[wasm_bindgen]
pub fn satya_select_map_token(entity_id: String) {
    let mut switched_floor: Option<i32> = None;
    with_map_ui_mut(|ui| {
        if ui.map.tokens.iter().any(|t| t.entity_id == entity_id) {
            ui.selected_entity_id = Some(entity_id.clone());
            let tok_floor = ui.map.token_floor(&entity_id);
            if ui.map.has_multiple_floors()
                && tok_floor != ui.map.active_floor
                && ui.map.switch_active_floor(tok_floor)
            {
                switched_floor = Some(tok_floor);
            }
            ui.recompute_overlays();
        }
    });
    mark_map_wgpu_dirty();
    refresh_map_dom_and_wgpu();
    if let Some(fl) = switched_floor {
        post_set_active_floor_if_in_session(fl);
    }
}

/// Switches the active tactical floor level (`-1` = B1, `0` = 1F, `1` = 2F) and syncs with session.
#[wasm_bindgen]
pub fn satya_select_map_floor(floor_idx: i32) {
    let changed = with_map_ui_mut(|ui| {
        if ui.map.switch_active_floor(floor_idx) {
            ui.recompute_overlays();
            true
        } else {
            false
        }
    });
    if !changed {
        return;
    }
    crate::wasm_client::map_editor::reset_editor_selection_and_drafts(false);
    mark_map_wgpu_dirty();
    refresh_map_dom_and_wgpu();
    post_set_active_floor_if_in_session(floor_idx);
}

/// Moves the currently selected miniature to `floor_idx` (preferring an aligned stairwell landing).
#[wasm_bindgen]
pub fn satya_move_token_to_floor(floor_idx: i32) {
    if local_user_is_observer_in_session() {
        return;
    }
    let can_switch_server_floor = crate::wasm_client::map_2d_camera::local_user_can_author_map();
    let mut move_req: Option<MoveMapTokenRequest> = None;
    with_map_ui_mut(|ui| {
        let Some(sel_id) = ui.selected_entity_id.clone() else {
            return;
        };
        if !ui.map.has_floor(floor_idx) || !ui.map.switch_active_floor(floor_idx) {
            return;
        }
        let Some(prev_tok) = ui
            .map
            .tokens
            .iter()
            .find(|t| t.entity_id == sel_id)
            .cloned()
        else {
            return;
        };
        let (pref_x_cm, pref_y_cm) = ui
            .map
            .props
            .iter()
            .find(|p| p.kind.is_vertical_portal())
            .map(|p| p.center_cm())
            .unwrap_or_else(|| ui.map.token_pos_cm(&prev_tok));
        let (nx_cm, ny_cm) = resolve_token_destination_cm(&ui.map, &sel_id, pref_x_cm, pref_y_cm)
            .unwrap_or((pref_x_cm, pref_y_cm));
        let nx_cell = (nx_cm / 100).clamp(0, ui.map.grid_width - 1);
        let ny_cell = (ny_cm / 100).clamp(0, ui.map.grid_height - 1);
        if let Some(tok) = ui.map.tokens.iter_mut().find(|t| t.entity_id == sel_id) {
            tok.x = nx_cell;
            tok.y = ny_cell;
        }
        ui.map.set_token_pos_cm(&sel_id, nx_cm, ny_cm);
        ui.map.set_token_floor(&sel_id, floor_idx);
        let (preset, color, _) = resolve_token_visual(&ui.map, &prev_tok);
        let existing_portrait = ui
            .map
            .visual_for(&sel_id)
            .and_then(|v| v.portrait_url.clone());
        ui.recompute_overlays();
        move_req = Some(MoveMapTokenRequest {
            entity_id: sel_id,
            label: Some(prev_tok.label),
            to_x: nx_cell,
            to_y: ny_cell,
            to_x_cm: Some(nx_cm),
            to_y_cm: Some(ny_cm),
            to_floor: Some(floor_idx),
            facing_deg: None,
            model_preset: Some(preset),
            color_hex: Some(color),
            stance_pose: None,
            portrait_url: existing_portrait,
            visibility: Some(prev_tok.visibility),
            remove: false,
        });
    });
    if let Some(req) = move_req {
        mark_map_wgpu_dirty();
        refresh_map_dom_and_wgpu();
        if let Some((token, sid)) = crate::wasm_client::map_3d::session_map_auth() {
            let floor_req = GenerateSessionMapRequest {
                set_active_floor: Some(floor_idx),
                populate_roster_tokens: false,
                ..Default::default()
            };
            wasm_bindgen_futures::spawn_local(async move {
                let move_res = fetch_json::<_, GmMapUpdateRequest>(
                    "POST",
                    &format!("/api/sessions/{sid}/map/move"),
                    Some(&token),
                    Some(&req),
                )
                .await;
                if can_switch_server_floor
                    && let Ok(updated) = crate::wasm_client::map_3d::request_session_map_post(
                        &sid, &token, &floor_req,
                    )
                    .await
                {
                    apply_incoming_map_update(&updated);
                    return;
                }
                if let Ok(updated) = move_res {
                    apply_incoming_map_update(&updated);
                }
            });
        }
    }
}

/// Generates a new procedural continuous vector tactical sector from `#map-preset-select` (syncing if in a session).
#[wasm_bindgen]
pub fn satya_generate_procedural_map() {
    if !crate::wasm_client::map_2d_camera::local_user_can_author_map() {
        return;
    }
    let raw_preset = select_value("map-preset-select");
    let preset = SectorPreset::from_code_str(&raw_preset).unwrap_or_default();
    let raw_scale = select_value("map-scale-select");
    let scale = MapScalePreset::parse_loose(&raw_scale);
    let (w, h) = preset.resolve_scale_dimensions(scale);

    let seed = with_map_ui_mut(|ui| {
        ui.seed_counter = ui.seed_counter.wrapping_add(137);
        let s = ui.seed_counter;
        let mut built = build_procedural_map_request(
            &format!("map-{}-{s}", preset.as_str()),
            preset,
            None,
            w,
            h,
            s,
        );
        // Bind live session roster participants if connected
        let (roster, local_uid, local_sheet_spec) = with_state(|st| {
            let uid = st.user.as_ref().map(|u| u.user_id.clone());
            let spec = (!st.character_sheet.is_unselected()).then(|| {
                st.character_sheet
                    .resolved_miniature_spec("valkyrie_rig", "#38bdf8")
            });
            (st.roster.clone(), uid, spec)
        });
        if !roster.is_empty() {
            built.tokens.clear();
            built.token_visuals.clear();
            let mid_y = built.grid_height / 2;
            for (idx, p) in roster.iter().enumerate() {
                if matches!(
                    p.role,
                    satya_schema::SessionRole::AiGm | satya_schema::SessionRole::Observer
                ) {
                    continue;
                }
                let pref_y_cm =
                    ((mid_y - 2 + (idx as i32) * 2).clamp(1, built.grid_height - 2)) * 100 + 50;
                let (px_cm, py_cm) =
                    resolve_token_destination_cm(&built, &p.user_id, 250, pref_y_cm)
                        .unwrap_or((250, pref_y_cm));
                built.tokens.push(TokenPlacement {
                    entity_id: p.user_id.clone(),
                    label: p.display_name.clone(),
                    x: px_cm / 100,
                    y: py_cm / 100,
                    visibility: MessageVisibility::Public,
                });
                let default_preset = if idx % 2 == 0 {
                    "valkyrie_rig".to_string()
                } else {
                    "recon_mk4".to_string()
                };
                let (model_preset, color_hex, portrait_url) = if local_uid
                    .as_deref()
                    .is_some_and(|u| u == p.user_id)
                    && let Some(spec) = local_sheet_spec.as_ref()
                {
                    spec.clone()
                } else {
                    (default_preset, "#38bdf8".to_string(), None)
                };
                built.token_visuals.push(TokenVisualSpec {
                    entity_id: p.user_id.clone(),
                    model_preset,
                    color_hex,
                    facing_deg: 90,
                    elevation_cm: built.floor_elevation_cm(built.active_floor),
                    floor_index: built.active_floor,
                    stance_pose: satya_schema::TokenStanceKind::Standing,
                    portrait_url,
                    pos_x_cm: Some(px_cm),
                    pos_y_cm: Some(py_cm),
                });
            }
            let npc_pref_x = (built.grid_width - 3) * 100 + 50;
            let npc_pref_y = mid_y * 100 + 50;
            let (nx_cm, ny_cm) =
                resolve_token_destination_cm(&built, "npc-secops-1", npc_pref_x, npc_pref_y)
                    .unwrap_or((npc_pref_x, npc_pref_y));
            built.tokens.push(TokenPlacement {
                entity_id: "npc-secops-1".to_string(),
                label: "SecOps Sentry".to_string(),
                x: nx_cm / 100,
                y: ny_cm / 100,
                visibility: MessageVisibility::Public,
            });
            built.token_visuals.push(TokenVisualSpec {
                entity_id: "npc-secops-1".to_string(),
                model_preset: "secops_sentry".to_string(),
                color_hex: "#f87171".to_string(),
                facing_deg: 270,
                elevation_cm: built.floor_elevation_cm(built.active_floor),
                floor_index: built.active_floor,
                stance_pose: satya_schema::TokenStanceKind::Standing,
                portrait_url: None,
                pos_x_cm: Some(nx_cm),
                pos_y_cm: Some(ny_cm),
            });
        }
        ui.camera_2d.reset_for_board(built.board_size_m());
        ui.pending_stitch_nudge = None;
        ui.continuation_in_flight = false;
        ui.map = built;
        ui.hovered_point_m = None;
        ui.hover_inspection = None;
        ui.recompute_overlays();
        s
    });

    mark_map_wgpu_dirty();
    crate::wasm_client::map_editor::reset_editor_selection_and_drafts(true);
    refresh_map_dom_and_wgpu();
    crate::wasm_client::map_3d_wgpu::reset_3d_map_camera_for_board((w as f32, h as f32));
    post_generate_map_if_in_session(preset.as_str(), seed, w, h, scale);
}

/// Continues the active tactical arena seamlessly past the given cardinal boundary (`NORTH`/`SOUTH`/`EAST`/`WEST`).
pub fn continue_session_map_in_direction(dir: satya_schema::MapContinuationDir) {
    if !crate::wasm_client::map_2d_camera::local_user_can_author_map() {
        return;
    }
    let (auth_token, session_id) = with_state(|st| (st.auth_token.clone(), st.session_id.clone()));
    let has_session = auth_token.is_some()
        && session_id.is_some()
        && !crate::wasm_client::map_3d::is_map_draft_mode();

    let next_action = with_map_ui_mut(|ui| {
        if ui.continuation_in_flight || !satya_maps::tactical_map::can_continue_map(&ui.map, dir) {
            return None;
        }
        ui.seed_counter = ui.seed_counter.wrapping_add(193);
        let seed = ui.seed_counter;
        let preset = ui
            .map
            .theme_preset
            .clone()
            .unwrap_or_else(|| SectorPreset::default().as_str().to_string());
        if has_session {
            ui.continuation_in_flight = true;
            ui.pending_stitch_nudge = Some(dir);
            Some((seed, preset, None))
        } else {
            let outcome =
                satya_maps::tactical_map::continue_procedural_map(&ui.map, dir, Some(seed)).ok()?;
            ui.pending_stitch_nudge = Some(dir);
            Some((seed, preset, Some(outcome.map)))
        }
    });

    let Some((seed, preset, offline_map)) = next_action else {
        return;
    };
    if let Some(stitched) = offline_map {
        apply_incoming_map_update(&stitched);
        return;
    }

    crate::wasm_client::map_2d_camera::sync_map_camera_and_edge_controls_dom();
    let Some((token, sid)) = crate::wasm_client::map_3d::session_map_auth() else {
        return;
    };
    let req = GenerateSessionMapRequest {
        preset,
        seed: Some(seed),
        continue_direction: Some(dir),
        ..Default::default()
    };
    wasm_bindgen_futures::spawn_local(async move {
        match crate::wasm_client::map_3d::request_session_map_post(&sid, &token, &req).await {
            Ok(updated) => apply_incoming_map_update(&updated),
            Err(_) => {
                with_map_ui_mut(|ui| {
                    ui.continuation_in_flight = false;
                    ui.pending_stitch_nudge = None;
                });
                crate::wasm_client::map_2d_camera::sync_map_camera_and_edge_controls_dom();
            }
        }
    });
}

pub(crate) fn post_generate_map_if_in_session(
    preset_code: &str,
    seed: i64,
    grid_width: i32,
    grid_height: i32,
    scale: MapScalePreset,
) {
    crate::wasm_client::map_3d::post_session_map_edit(GenerateSessionMapRequest {
        preset: preset_code.to_string(),
        title: None,
        grid_width,
        grid_height,
        scale: Some(scale),
        cell_size_cm: 100,
        seed: Some(seed),
        populate_roster_tokens: true,
        ..Default::default()
    });
}

pub(crate) fn post_move_token_if_in_session(req: MoveMapTokenRequest) {
    if crate::wasm_client::map_3d::is_map_draft_mode() {
        return;
    }
    let (auth_token, session_id) = with_state(|st| (st.auth_token.clone(), st.session_id.clone()));
    let (Some(token), Some(sid)) = (auth_token, session_id) else {
        return;
    };
    wasm_bindgen_futures::spawn_local(async move {
        if let Ok(updated) = fetch_json::<_, GmMapUpdateRequest>(
            "POST",
            &format!("/api/sessions/{sid}/map/move"),
            Some(&token),
            Some(&req),
        )
        .await
        {
            apply_incoming_map_update(&updated);
        }
    });
}

/// Updates weapon (`#map-weapon-select`), movement gait (`#map-gait-select`), tick budget (`#map-ticks-input`),
/// or click mode (`#map-click-mode`).
#[wasm_bindgen]
pub fn satya_update_map_tactical_controls() {
    let wpn_str = select_value("map-weapon-select");
    let gait_str = select_value("map-gait-select");
    let mode_str = select_value("map-click-mode");
    let ticks = input_value("map-ticks-input")
        .parse::<u32>()
        .unwrap_or(8)
        .clamp(1, 40);
    let synced_wpn = if !wpn_str.is_empty() && lookup_firearm_preset(&wpn_str).is_some() {
        Some(wpn_str.clone())
    } else {
        None
    };
    with_map_ui_mut(|ui| {
        if let Some(ref wpn) = synced_wpn {
            ui.selected_weapon_id = wpn.clone();
        }
        if !gait_str.is_empty() {
            ui.gait = parse_movement_gait_code(&gait_str);
        }
        if !mode_str.is_empty() {
            ui.interaction_mode =
                crate::wasm_client::map_3d::MapInteractionMode::from_slug(&mode_str);
        }
        ui.tick_budget = ticks;
        ui.recompute_overlays();
    });
    if let Some(wpn) = synced_wpn {
        with_state_mut(|st| {
            st.combat_workbench.firearm_preset_id = wpn.clone();
        });
        set_select_value("combat-firearm-preset", &wpn);
        crate::wasm_client::combat_tracker::notify_map_state_changed();
    }
    mark_map_wgpu_dirty();
    refresh_map_dom_and_wgpu();
}

/// Targets a tactical map token in the Combat tab, auto-selecting Melee (`<= 2.5m`) or
/// Ranged (`> 2.5m`), clearing manual overrides, and switching to the Combat tab.
#[wasm_bindgen]
pub fn satya_target_map_token_in_combat(entity_id: String) {
    let eid = entity_id.trim().to_string();
    if eid.is_empty() {
        return;
    }
    let dist_opt = with_map_ui(|ui| {
        let sel_id = ui.selected_entity_id.as_deref()?;
        let a = ui.map.tokens.iter().find(|t| t.entity_id == sel_id)?;
        let b = ui.map.tokens.iter().find(|t| t.entity_id == eid)?;
        if ui.map.token_floor(sel_id) != ui.map.token_floor(&eid) {
            return None;
        }
        let ap = ui.map.token_pos_m(a);
        let bp = ui.map.token_pos_m(b);
        Some((bp.0 - ap.0).hypot(bp.1 - ap.1))
    });
    let target_mode = if dist_opt.is_some_and(|d| d <= 2.5) {
        CombatTabMode::Melee
    } else {
        CombatTabMode::Ranged
    };
    with_state_mut(|st| {
        st.combat_workbench.primary_target_id = Some(eid.clone());
        st.combat_workbench.ranged_distance_manual_override = false;
        st.combat_workbench.ranged_cover_manual_override = false;
        st.combat_workbench.mode = target_mode;
        match target_mode {
            CombatTabMode::Melee => {
                st.combat_workbench.manual_disengaged_entity_ids.remove(&eid);
                if !st
                    .combat_workbench
                    .engaged_opponent_ids
                    .iter()
                    .any(|x| x == &eid)
                {
                    st.combat_workbench.engaged_opponent_ids.push(eid.clone());
                }
            }
            CombatTabMode::Ranged => {
                st.combat_workbench.manual_unaware_entity_ids.remove(&eid);
                st.combat_workbench.manual_aware_entity_ids.insert(eid.clone());
                if !st
                    .combat_workbench
                    .selected_ranged_target_ids
                    .iter()
                    .any(|x| x == &eid)
                {
                    st.combat_workbench
                        .selected_ranged_target_ids
                        .push(eid.clone());
                }
            }
        }
    });
    crate::wasm_client::notebook::satya_select_notebook_tab("combat".to_string());
    crate::wasm_client::combat_tracker::satya_set_combat_mode(target_mode.as_str().to_string());
}

/// Updates the `.glb` miniature preset or faction hex color of the currently selected map token.
#[wasm_bindgen]
pub fn satya_update_selected_token_visual() {
    if local_user_is_observer_in_session() {
        return;
    }
    let model_preset = select_value("map-token-model-select");
    let stance_raw = select_value("map-token-stance-select");
    let color_hex = input_value("map-token-color");
    let vis_raw = select_value("map-token-visibility-select");
    let can_author = crate::wasm_client::map_2d_camera::local_user_can_author_map();
    let mut sync_req: Option<MoveMapTokenRequest> = None;

    with_map_ui_mut(|ui| {
        let Some(sel_id) = ui.selected_entity_id.clone() else {
            return;
        };
        let Some(tok_idx) = ui.map.tokens.iter().position(|t| t.entity_id == sel_id) else {
            return;
        };
        if can_author && !vis_raw.trim().is_empty() {
            ui.map.tokens[tok_idx].visibility = if vis_raw.trim().eq_ignore_ascii_case("GM_ONLY") {
                MessageVisibility::GmOnly
            } else {
                MessageVisibility::Public
            };
        }
        let tok = ui.map.tokens[tok_idx].clone();
        let p_eff = if model_preset.is_empty() {
            "civilian_unarmed".to_string()
        } else {
            model_preset.clone()
        };
        let stance_eff = satya_schema::TokenStanceKind::from_stance_str(&stance_raw);
        let c_eff = if color_hex.is_empty() {
            "#38bdf8".to_string()
        } else {
            color_hex.clone()
        };
        let mut existing_portrait: Option<String> = None;
        let (px_cm, py_cm) = ui.map.token_pos_cm(&tok);
        if let Some(vis) = ui
            .map
            .token_visuals
            .iter_mut()
            .find(|v| v.entity_id == sel_id)
        {
            vis.model_preset = p_eff.clone();
            vis.color_hex = c_eff.clone();
            vis.stance_pose = stance_eff;
            vis.pos_x_cm = Some(px_cm);
            vis.pos_y_cm = Some(py_cm);
            existing_portrait = vis.portrait_url.clone();
        } else {
            let tok_fl = ui.map.token_floor(&sel_id);
            ui.map.token_visuals.push(TokenVisualSpec {
                entity_id: sel_id.clone(),
                model_preset: p_eff.clone(),
                color_hex: c_eff.clone(),
                facing_deg: 90,
                elevation_cm: ui.map.floor_elevation_cm(tok_fl),
                floor_index: tok_fl,
                stance_pose: stance_eff,
                portrait_url: None,
                pos_x_cm: Some(px_cm),
                pos_y_cm: Some(py_cm),
            });
        }
        sync_req = Some(MoveMapTokenRequest {
            entity_id: sel_id,
            label: Some(tok.label),
            to_x: tok.x,
            to_y: tok.y,
            to_x_cm: Some(px_cm),
            to_y_cm: Some(py_cm),
            to_floor: None,
            facing_deg: None,
            model_preset: Some(p_eff),
            color_hex: Some(c_eff),
            stance_pose: Some(stance_eff),
            portrait_url: existing_portrait,
            visibility: Some(tok.visibility),
            remove: false,
        });
    });

    mark_map_wgpu_dirty();
    refresh_map_dom_and_wgpu();
    if let Some(req) = sync_req {
        post_move_token_if_in_session(req);
    }
}

/// Pushes the active map Cover / Concealment / Overmatch $\Delta_{\text{ext}}$ (`+0` Clear, `+2` Overmatched
/// Furniture, `+3` Concealment, `+4` Low Cover, `+6` High Cover / Penetrable Blind Fire, `+16` Blocked)
/// directly into `#ttrpg-external-mod` in the Center-Bottom `2d20` Task Resolution drawer.
#[wasm_bindgen]
pub fn satya_apply_map_cover_to_roller() {
    let delta_ext = with_map_ui(|ui| {
        ui.last_ballistic
            .as_ref()
            .map(|b| b.effective_delta_ext)
            .or_else(|| ui.last_los.as_ref().map(|l| l.recommended_delta_ext))
            .unwrap_or(0)
            .clamp(-10, 16)
    });
    set_input_value("ttrpg-external-mod", &delta_ext.to_string());
    crate::wasm_client::chat_and_ttrpg::satya_update_cascade_preview();
}

/// Handles clicking a `(gx, gy)` cell center by forwarding into continuous [`handle_map_point_clicked`].
pub fn handle_map_grid_cell_clicked(gx: i32, gy: i32) {
    let (xm, ym) = with_map_ui(|ui| {
        let cell_m = ui.map.cell_size_m().max(0.25);
        ((gx as f32 + 0.5) * cell_m, (gy as f32 + 0.5) * cell_m)
    });
    handle_map_point_clicked(xm, ym);
}

/// Handles point-and-click at metric `(x_m, y_m)` across `move_or_select`, `measure_los`, and `edit_terrain`.
pub fn handle_map_point_clicked(x_m: f32, y_m: f32) {
    if crate::wasm_client::tutorial::is_tutorial_mode_active() {
        return;
    }
    if !local_user_is_observer_in_session() {
        let spawn_req = with_map_ui_mut(|ui| {
            let pending = ui.pending_token_spawn.take()?;
            let (bw_m, bh_m) = ui.map.board_size_m();
            if !x_m.is_finite()
                || !y_m.is_finite()
                || x_m < 0.0
                || y_m < 0.0
                || x_m >= bw_m
                || y_m >= bh_m
            {
                ui.pending_token_spawn = Some(pending);
                return None;
            }
            Some(crate::wasm_client::map_token_spawner::apply_spawn_token_local(
                ui,
                &pending,
                Some((x_m, y_m)),
            ))
        });
        if let Some(req) = spawn_req {
            mark_map_wgpu_dirty();
            refresh_map_dom_and_wgpu();
            post_move_token_if_in_session(req);
            return;
        }
    }

    let is_edit = with_map_ui(|ui| {
        ui.interaction_mode == crate::wasm_client::map_3d::MapInteractionMode::EditTerrain
    });
    if is_edit {
        crate::wasm_client::map_edge_edit::satya_click_map_point(x_m, y_m);
        return;
    }

    let mut move_req: Option<MoveMapTokenRequest> = None;
    let mut door_sync: Option<(String, satya_schema::MapEdgeRef, satya_schema::WallEdgeKind)> =
        None;

    with_map_ui_mut(|ui| {
        let (bw_m, bh_m) = ui.map.board_size_m();
        if !x_m.is_finite()
            || !y_m.is_finite()
            || x_m < 0.0
            || y_m < 0.0
            || x_m >= bw_m
            || y_m >= bh_m
        {
            return;
        }
        ui.ensure_vector_scene_populated();
        let cell_m = ui.map.cell_size_m().max(0.25);
        let cell = (
            (x_m / cell_m)
                .floor()
                .clamp(0.0, (ui.map.grid_width - 1) as f32) as i32,
            (y_m / cell_m)
                .floor()
                .clamp(0.0, (ui.map.grid_height - 1) as f32) as i32,
        );

        if ui.interaction_mode == crate::wasm_client::map_3d::MapInteractionMode::MeasureLos {
            ui.hovered_point_m = Some((x_m, y_m));
            ui.hovered_cell = Some(cell);
            ui.hover_inspection =
                crate::wasm_client::map_hover_inspect::compute_hover_inspection(ui, x_m, y_m);
            ui.recompute_overlays();
            return;
        }

        // 1. Clicking near an existing token disc selects it
        if let Some((clicked_id, _)) = ui
            .map
            .tokens
            .iter()
            .filter(|t| ui.map.token_floor(&t.entity_id) == ui.map.active_floor)
            .filter_map(|t| {
                let (px, py) = ui.map.token_pos_m(t);
                let d = (px - x_m).hypot(py - y_m);
                (d <= TOKEN_PICK_RADIUS_M).then(|| (t.entity_id.clone(), d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
        {
            ui.selected_entity_id = Some(clicked_id);
            ui.recompute_overlays();
            return;
        }

        if local_user_is_observer_in_session() {
            return;
        }

        // 2. Clicking directly on a DoorClosed/DoorOpen wall edge toggles the door
        if let Some(edge_ref) = crate::wasm_client::map_edge_edit::nearest_edge_at(
            x_m / cell_m,
            y_m / cell_m,
            ui.map.grid_width,
            ui.map.grid_height,
            crate::wasm_client::map_edge_edit::EDGE_PICK_TOLERANCE_CELLS,
        ) && let Some(edge) = ui
            .map
            .wall_edges
            .iter_mut()
            .find(|e| e.x == edge_ref.x && e.y == edge_ref.y && e.side == edge_ref.side)
            && matches!(
                edge.kind,
                satya_schema::WallEdgeKind::DoorClosed | satya_schema::WallEdgeKind::DoorOpen
            )
        {
            edge.kind = if edge.kind == satya_schema::WallEdgeKind::DoorClosed {
                satya_schema::WallEdgeKind::DoorOpen
            } else {
                satya_schema::WallEdgeKind::DoorClosed
            };
            let next_kind = edge.kind;
            ui.recompute_overlays();
            let preset_str = ui
                .map
                .theme_preset
                .clone()
                .unwrap_or_else(|| "orbital_airlock".to_string());
            door_sync = Some((preset_str, edge_ref, next_kind));
            return;
        }

        // 3. Continuous point-and-click movement with body-disc slide/snap around walls & props
        let Some(sel_id) = ui.selected_entity_id.clone() else {
            return;
        };
        let target_x_cm = (x_m * 100.0).round() as i32;
        let target_y_cm = (y_m * 100.0).round() as i32;
        let Ok((nx_cm, ny_cm)) =
            resolve_token_destination_cm(&ui.map, &sel_id, target_x_cm, target_y_cm)
        else {
            return;
        };
        let Some(tok_idx) = ui.map.tokens.iter().position(|t| t.entity_id == sel_id) else {
            return;
        };
        let (old_x_m, old_y_m) = ui.map.token_pos_m(&ui.map.tokens[tok_idx]);
        let dx = nx_cm as f32 / 100.0 - old_x_m;
        let dy = ny_cm as f32 / 100.0 - old_y_m;
        // `0 deg = North (-Z / -dy)`, `90 deg = East (+X)`, `180 deg = South (+Z / +dy)`
        let facing = ((dx.atan2(-dy).to_degrees().round() as i32) + 360) % 360;

        let nx_cell = (nx_cm / 100).clamp(0, ui.map.grid_width - 1);
        let ny_cell = (ny_cm / 100).clamp(0, ui.map.grid_height - 1);
        ui.map.tokens[tok_idx].x = nx_cell;
        ui.map.tokens[tok_idx].y = ny_cell;
        let label = ui.map.tokens[tok_idx].label.clone();
        let vis = ui.map.tokens[tok_idx].visibility;
        let (p_default, c_default, _) = resolve_token_visual(&ui.map, &ui.map.tokens[tok_idx]);
        ui.map.set_token_pos_cm(&sel_id, nx_cm, ny_cm);

        let (preset, color, existing_stance, existing_portrait) = if let Some(v) = ui
            .map
            .token_visuals
            .iter_mut()
            .find(|v| v.entity_id == sel_id)
        {
            v.facing_deg = facing;
            (
                v.model_preset.clone(),
                v.color_hex.clone(),
                v.stance_pose,
                v.portrait_url.clone(),
            )
        } else {
            ui.map.token_visuals.push(TokenVisualSpec {
                entity_id: sel_id.clone(),
                model_preset: p_default.clone(),
                color_hex: c_default.clone(),
                facing_deg: facing,
                elevation_cm: ui.map.floor_elevation_cm(ui.map.active_floor),
                floor_index: ui.map.active_floor,
                stance_pose: satya_schema::TokenStanceKind::Standing,
                portrait_url: None,
                pos_x_cm: Some(nx_cm),
                pos_y_cm: Some(ny_cm),
            });
            (
                p_default,
                c_default,
                satya_schema::TokenStanceKind::Standing,
                None,
            )
        };

        let nm = (nx_cm as f32 / 100.0, ny_cm as f32 / 100.0);
        ui.hovered_point_m = Some(nm);
        ui.hovered_cell = Some((nx_cell, ny_cell));
        ui.hover_inspection =
            crate::wasm_client::map_hover_inspect::compute_hover_inspection(ui, nm.0, nm.1);
        ui.recompute_overlays();
        move_req = Some(MoveMapTokenRequest {
            entity_id: sel_id,
            label: Some(label),
            to_x: nx_cell,
            to_y: ny_cell,
            to_x_cm: Some(nx_cm),
            to_y_cm: Some(ny_cm),
            to_floor: None,
            facing_deg: Some(facing),
            model_preset: Some(preset),
            color_hex: Some(color),
            stance_pose: Some(existing_stance),
            portrait_url: existing_portrait,
            visibility: Some(vis),
            remove: false,
        });
    });

    mark_map_wgpu_dirty();
    refresh_map_dom_and_wgpu();
    crate::wasm_client::combat_tracker::notify_map_state_changed();
    if let Some((preset_code, edge_ref, next_kind)) = door_sync {
        crate::wasm_client::map_edge_edit::post_edge_edit_if_in_session(
            preset_code,
            edge_ref,
            Some(next_kind),
        );
    }
    if let Some(req) = move_req {
        post_move_token_if_in_session(req);
    }
}
