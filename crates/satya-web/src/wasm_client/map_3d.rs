//! Interactive `1.0m` Tactical Map State, Grid Coordinate Math, LoS/Cover & Gait Reach Overlays,
//! and DOM / Stage Refresh Synchronization (`#notebook-pane-maps`).
//!
//! Companion modules:
//! - [`crate::wasm_client::map_3d_input`] handles click/movement/generation actions and REST sync.
//! - [`crate::wasm_client::map_3d_wgpu`] drives the live `wgpu` 3D Diorama / 2D Ortho canvas
//!   (`#wgpu-map-canvas`) and `.glb` character miniatures.
//! - [`crate::wasm_client::map_2d_art`] renders the illustrated 2D battlemap (`#tabletop-map-svg-fallback`),
//!   which is both the user-selectable `Mode: 2D Battlemap` view and the automatic no-WebGPU fallback.

pub use crate::wasm_client::map_2d_art::*;
pub use crate::wasm_client::map_3d_input::*;
pub use crate::wasm_client::map_3d_wgpu::*;
pub use crate::wasm_client::map_edge_edit::*;
pub use crate::wasm_client::map_editor::*;
pub use crate::wasm_client::map_token_spawner::*;
pub use crate::wasm_client::map_vault::*;
pub use satya_3d_assets::{
    DioramaLightingPreset, DioramaShaderMode, MapInteractionMode, TerrainBrush,
};

use crate::wasm_client::dom::{
    get_element, local_storage_get, local_storage_set,
    set_class, set_display, set_html, set_input_value, set_select_value, set_text,
};
use satya_schema::{GmMapUpdateRequest, MessageVisibility};
use std::cell::RefCell;
use wasm_bindgen::JsCast;

/// Storage key persisting whether the Map tab's left Sector & View drawer is expanded.
const STORAGE_KEY_MAP_CONTROLS_DRAWER_OPEN: &str = "satya.map.controls_drawer_open";

pub use satya_ui_core::map_ui::{
    MapControlsDrawerDomState, TacticalMapUiState, compute_map_controls_drawer_dom_state,
    default_tactical_map_hud_html, default_tactical_map_svg_html, default_tactical_map_tokens_html,
    format_map_floor_switcher_html, format_map_tactical_hud_html,
    format_selectable_token_chips_html, grid_cell_to_world_xz, parse_movement_gait_code,
    parse_saved_map_drawer_open, resolve_token_visual, world_xz_to_grid_cell,
};

thread_local! {
    static MAP_UI_STATE: RefCell<TacticalMapUiState> =
        RefCell::new(TacticalMapUiState::default());
}

pub fn with_map_ui<F, R>(f: F) -> R
where
    F: FnOnce(&TacticalMapUiState) -> R,
{
    MAP_UI_STATE.with(|c| f(&c.borrow()))
}

pub fn with_map_ui_mut<F, R>(f: F) -> R
where
    F: FnOnce(&mut TacticalMapUiState) -> R,
{
    MAP_UI_STATE.with(|c| f(&mut c.borrow_mut()))
}


/// Synchronizes `#map-weapon-select` options with the active Character Sheet's non-stowed firearms
/// (or full catalog when unselected / `show_all_catalog_weapons`), keeping `selected_weapon_id` valid.
pub(crate) fn sync_map_weapon_select_from_sheet() {
    let (catalog, preferred) = crate::wasm_client::state::with_state(|st| {
        let cat = crate::wasm_client::combat_targets::resolve_available_ranged_weapons(
            &st.character_sheet,
            st.combat_workbench.show_all_catalog_weapons,
        );
        (cat, st.combat_workbench.firearm_preset_id.clone())
    });
    let next_id = with_map_ui_mut(|ui| {
        if !catalog.choices.is_empty()
            && !catalog.choices.iter().any(|c| c.id == ui.selected_weapon_id)
        {
            let chosen = if catalog.choices.iter().any(|c| c.id == preferred) {
                preferred
            } else {
                catalog.choices[0].id.clone()
            };
            ui.selected_weapon_id = chosen;
            ui.recompute_overlays();
        }
        ui.selected_weapon_id.clone()
    });
    let options_html =
        crate::wasm_client::combat_targets::format_map_weapon_options_html(&catalog, &next_id);
    set_html("map-weapon-select", &options_html);
    if !next_id.is_empty() {
        set_select_value("map-weapon-select", &next_id);
    }
}

/// Synchronizes all DOM elements inside `#notebook-pane-maps` (pill, token chips, LoS HUD, 2D battlemap,
/// and `wgpu` canvas). In `Mode: 2D Battlemap` the WebGPU diorama is not rendered.
pub fn refresh_map_dom_and_wgpu() {
    ensure_battlemap_view_pref_loaded();
    sync_map_weapon_select_from_sheet();
    let svg_visible = get_element("tabletop-map-svg-fallback")
        .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
        .is_some_and(|h| h.style().get_property_value("display").unwrap_or_default() != "none");

    let (
        pill_txt,
        tokens_html,
        hud_html,
        battlemap_on,
        sel_preset,
        sel_stance,
        sel_color,
        sel_vis,
        sel_wpn,
        edit_on,
        prop_brush,
        prop_rot,
        snap_on,
        inspect_pinned,
        floor_html,
        has_multi_floors,
    ) = with_map_ui(|ui| {
        let (bw_m, bh_m) = ui.map.board_size_m();
        let pill = format!("{} ({bw_m:.0}m × {bh_m:.0}m · Free Metric)", ui.map.title);
        let chips = format_selectable_token_chips_html(&ui.map, ui.selected_entity_id.as_deref());
        let hud = format_map_tactical_hud_html(ui);
        let floor_bar = format_map_floor_switcher_html(&ui.map, ui.selected_entity_id.as_deref());
        let (preset, stance, color, vis_str) = ui
            .selected_entity_id
            .as_deref()
            .and_then(|id| ui.map.tokens.iter().find(|t| t.entity_id == id))
            .map(|tok| {
                let (p, c, _) = resolve_token_visual(&ui.map, tok);
                let norm_s = ui
                    .map
                    .visual_for(&tok.entity_id)
                    .map_or("standing", |v| v.stance_pose.as_wire_str())
                    .to_string();
                let v_str = if tok.visibility == MessageVisibility::GmOnly {
                    "GM_ONLY"
                } else {
                    "PUBLIC"
                };
                (p, norm_s, c, v_str)
            })
            .unwrap_or_else(|| {
                (
                    "civilian_unarmed".to_string(),
                    "standing".to_string(),
                    "#38bdf8".to_string(),
                    "PUBLIC",
                )
            });
        (
            pill,
            chips,
            hud,
            ui.view_battlemap,
            preset,
            stance,
            color,
            vis_str,
            ui.selected_weapon_id.clone(),
            ui.interaction_mode == MapInteractionMode::EditTerrain,
            ui.edit_prop_brush,
            ui.edit_prop_rotation_deg,
            ui.snap_to_half_meter,
            ui.inspect_toggle.pinned,
            floor_bar,
            ui.map.has_multiple_floors(),
        )
    });

    set_text("canvas-map-pill", &pill_txt);
    set_class("canvas-map-pill", "pill pill-active");
    set_display("tabletop-map-placeholder", "none");
    set_html("map-floor-switcher", &floor_html);
    set_display(
        "map-floor-switcher",
        if has_multi_floors { "flex" } else { "none" },
    );
    set_select_value("map-weapon-select", &sel_wpn);
    set_select_value("map-token-model-select", &sel_preset);
    set_select_value("map-token-stance-select", &sel_stance);
    set_input_value("map-token-color", &sel_color);
    set_select_value("map-token-visibility-select", sel_vis);
    set_display(
        "map-prop-brush-wrap",
        if edit_on { "inline-flex" } else { "none" },
    );
    set_select_value("map-prop-brush-select", prop_brush.as_str());
    let show_rot = edit_on && prop_brush.prop_kind().is_some();
    set_display(
        "btn-map-prop-rotate",
        if show_rot { "inline-flex" } else { "none" },
    );
    set_display(
        "map-prop-rot-wrap",
        if show_rot { "inline-flex" } else { "none" },
    );
    set_text("btn-map-prop-rotate", &format!("Rot {prop_rot}°"));
    set_input_value("map-prop-rot-deg", &prop_rot.to_string());
    set_display(
        "btn-map-snap-toggle",
        if edit_on { "inline-flex" } else { "none" },
    );
    set_text(
        "btn-map-snap-toggle",
        if snap_on { "Snap: 0.5m" } else { "Snap: Free" },
    );
    set_text(
        "btn-map-inspect-toggle",
        if inspect_pinned {
            "Inspect: ON [I]"
        } else {
            "Inspect [Alt/I]"
        },
    );
    set_html("tabletop-map-los-hud", &hud_html);
    set_html("tabletop-token-list", &tokens_html);
    sync_map_fov_toggle_dom();
    crate::wasm_client::map_hover_inspect::refresh_inspect_popup_if_visible();

    if battlemap_on || svg_visible {
        sync_battlemap_svg_host();
    }
    if !battlemap_on {
        refresh_map_wgpu_if_active();
    }
    crate::wasm_client::map_2d_camera::sync_map_camera_and_edge_controls_dom();
    crate::wasm_client::map_editor::sync_map_editor_dom();
    crate::wasm_client::map_vault::sync_map_vault_dom();
    sync_map_draft_dom();
    crate::wasm_client::map_token_spawner::sync_map_token_spawner_dom();
    sync_map_controls_drawer_dom();
}


/// Reconciles `#map-controls-drawer`, `#map-controls-sidebar` inert/ARIA, and pull-tab state.
pub fn sync_map_controls_drawer_dom() {
    let open = with_map_ui(|ui| ui.controls_drawer_open);
    let spec = compute_map_controls_drawer_dom_state(open);

    set_class("map-controls-drawer", spec.drawer_class);
    if let Some(aside) = get_element("map-controls-sidebar") {
        if open {
            let _ = aside.remove_attribute("aria-hidden");
            let _ = aside.remove_attribute("inert");
        } else {
            let _ = aside.set_attribute("aria-hidden", "true");
            let _ = aside.set_attribute("inert", "");
        }
    }
    if let Some(tab) = get_element("btn-map-controls-drawer-tab") {
        let _ = tab.set_attribute("aria-expanded", spec.aria_expanded);
        let _ = tab.set_attribute("title", spec.tab_title);
        let _ = tab.set_attribute("aria-label", spec.tab_aria_label);
    }
    set_text("map-controls-drawer-chevron", spec.chevron);
    if let Some(close_btn) = get_element("btn-collapse-map-controls") {
        let _ = close_btn.set_attribute("aria-expanded", spec.aria_expanded);
    }
}

/// Sets the Sector & View slider drawer open/closed, optionally persisting to `localStorage`.
pub fn set_map_controls_drawer_open(open: bool, persist: bool) {
    with_map_ui_mut(|ui| {
        ui.controls_drawer_open = open;
    });
    if persist {
        local_storage_set(
            STORAGE_KEY_MAP_CONTROLS_DRAWER_OPEN,
            if open { "1" } else { "0" },
        );
    }
    sync_map_controls_drawer_dom();
}

/// Restores the user's last Sector & View drawer open/closed preference on startup.
pub fn restore_saved_map_controls_drawer() {
    let raw = local_storage_get(STORAGE_KEY_MAP_CONTROLS_DRAWER_OPEN);
    let open = parse_saved_map_drawer_open(raw.as_deref());
    set_map_controls_drawer_open(open, false);
}

/// Toggles the Map tab's left Sector & View slider drawer (`#map-controls-drawer`).
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn satya_toggle_map_controls_drawer() {
    let next_open = with_map_ui(|ui| !ui.controls_drawer_open);
    set_map_controls_drawer_open(next_open, true);
}

/// Syncs `#btn-map-fov-toggle` label and highlight state from [`TacticalMapUiState`].
pub fn sync_map_fov_toggle_dom() {
    let (show_fov, ctrl_aim) = with_map_ui(|ui| (ui.fov_toggle.pinned, ui.fov_toggle.hold_active));
    set_text(
        "btn-map-fov-toggle",
        if show_fov {
            "FOV: ON [V]"
        } else if ctrl_aim {
            "FOV: Aim [Ctrl]"
        } else {
            "FOV: Off [V]"
        },
    );
    set_class(
        "btn-map-fov-toggle",
        if show_fov || ctrl_aim {
            "btn btn-sm btn-accent"
        } else {
            "btn btn-sm btn-secondary"
        },
    );
}


/// Ingests an authoritative [`GmMapUpdateRequest`] from `ServerWsPacket::MapUpdated` or REST history.
pub fn apply_incoming_map_update(incoming: &GmMapUpdateRequest) {
    let (old_size, new_size, stitch_dir, nudge, size_changed, new_map_id) = with_map_ui_mut(|ui| {
        let new_map_id = incoming.map_id != ui.map.map_id;
        let old_size = ui.map.board_size_m();
        let new_size = incoming.board_size_m();
        let size_changed =
            incoming.grid_width != ui.map.grid_width || incoming.grid_height != ui.map.grid_height;
        let explicit_nudge = ui.pending_stitch_nudge.take();
        ui.continuation_in_flight = false;
        let stitch_dir = satya_map_art::detect_map_stitch_dir(&ui.map, incoming, explicit_nudge);
        if let Some(dir) = stitch_dir {
            ui.camera_2d
                .adjust_after_stitch(old_size, new_size, dir, explicit_nudge.is_some());
        } else if size_changed {
            ui.camera_2d.reset_for_board(new_size);
        }
        ui.map = incoming.clone();
        ui.recompute_overlays();
        (
            old_size,
            new_size,
            stitch_dir,
            explicit_nudge.is_some(),
            size_changed,
            new_map_id,
        )
    });
    if new_map_id {
        crate::wasm_client::map_editor::reset_editor_selection_and_drafts(true);
    }
    if let Some(dir) = stitch_dir {
        crate::wasm_client::map_3d_wgpu::shift_3d_camera_on_stitch(old_size, new_size, dir, nudge);
    } else if size_changed {
        crate::wasm_client::map_3d_wgpu::reset_3d_map_camera_for_board(new_size);
    }
    mark_map_wgpu_dirty();
    if !incoming.image_url.is_empty()
        && incoming.tiles.is_empty()
        && let Some(img) = get_element("tabletop-map-img")
    {
        let _ = img.set_attribute("src", &incoming.image_url);
    }
    refresh_map_dom_and_wgpu();
    crate::wasm_client::combat_tracker::notify_map_state_changed();
}

/// Returns `true` when the Maps tab is in Local Draft / Preview mode.
#[must_use]
pub fn is_map_draft_mode() -> bool {
    with_map_ui(|ui| ui.draft_mode)
}

/// Synchronizes the Draft Mode toolbar buttons and `#map-draft-banner` visibility/text.
pub fn sync_map_draft_dom() {
    let (draft_on, bg_updated) =
        with_map_ui(|ui| (ui.draft_mode, ui.session_map_updated_while_drafting));
    set_text(
        "btn-map-draft-mode",
        if draft_on {
            "Draft Mode: ON"
        } else {
            "Draft Mode: Off"
        },
    );
    set_class(
        "btn-map-draft-mode",
        if draft_on {
            "btn btn-sm btn-accent"
        } else {
            "btn btn-sm btn-secondary"
        },
    );
    set_display(
        "btn-map-push-draft",
        if draft_on { "inline-flex" } else { "none" },
    );
    set_display(
        "btn-map-return-scene",
        if draft_on { "inline-flex" } else { "none" },
    );
    set_display("map-draft-banner", if draft_on { "flex" } else { "none" });
    set_text(
        "map-draft-banner-text",
        if bg_updated {
            "LOCAL DRAFT PREVIEW — Active session map updated in background (click Return to Active Scene to view)"
        } else {
            "LOCAL DRAFT PREVIEW — Edits, Generate Sector, and Load stay local until pushed"
        },
    );
}

/// Handles an incoming `ServerWsPacket::MapUpdated` frame, buffering it if Draft Mode is active.
pub fn handle_server_session_map_broadcast(incoming: &GmMapUpdateRequest) {
    let buffered = with_map_ui_mut(|ui| ui.buffer_incoming_session_map_if_drafting(incoming));
    if buffered {
        sync_map_draft_dom();
    } else {
        apply_incoming_map_update(incoming);
    }
}

/// Fetches the authoritative active tactical map from `GET /api/sessions/:session_id/map` and renders it.
pub fn sync_session_map_from_server(announce: bool) {
    let (auth_token, session_id, shielded) = crate::wasm_client::state::with_state(|st| {
        (
            st.auth_token.clone(),
            st.session_id.clone(),
            st.solo_spoiler_shield,
        )
    });
    let (Some(token), Some(sid)) = (auth_token, session_id) else {
        if announce {
            crate::wasm_client::chat_and_ttrpg::append_system_notice(
                "Join or resume a session to sync its active tactical map.",
            );
        }
        return;
    };

    #[cfg(target_arch = "wasm32")]
    {
        use crate::wasm_client::dom::fetch_json;
        use wasm_bindgen_futures::spawn_local;

        let url = if shielded {
            format!("/api/sessions/{sid}/map?spoiler_shield=true")
        } else {
            format!("/api/sessions/{sid}/map")
        };
        spawn_local(async move {
            match fetch_json::<(), GmMapUpdateRequest>("GET", &url, Some(&token), None).await {
                Ok(map) => {
                    let title = map.title.clone();
                    let map_id = map.map_id.clone();
                    apply_incoming_map_update(&map);
                    if announce {
                        crate::wasm_client::chat_and_ttrpg::append_system_notice(&format!(
                            "Synced active scene map: {title} ({map_id})"
                        ));
                    }
                }
                Err(err) => {
                    if announce {
                        crate::wasm_client::chat_and_ttrpg::append_system_notice(&format!(
                            "Could not sync session map: {err}"
                        ));
                    }
                }
            }
        });
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (token, sid, shielded, announce);
}

/// Manual button handler for `#btn-map-sync-session` (`Sync Scene Map`).
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn satya_sync_session_map() {
    with_map_ui_mut(|ui| {
        ui.draft_mode = false;
        ui.active_session_map_backup = None;
        ui.session_map_updated_while_drafting = false;
    });
    sync_map_draft_dom();
    sync_session_map_from_server(true);
}

/// Toggles Local Draft / Preview mode so generating, loading, or editing maps does not overwrite the session map.
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn satya_toggle_map_draft_mode() {
    if is_map_draft_mode() {
        satya_return_to_active_scene_map();
        return;
    }
    with_map_ui_mut(|ui| ui.enter_draft_mode());
    sync_map_draft_dom();
    crate::wasm_client::chat_and_ttrpg::append_system_notice(
        "Map Draft Mode enabled — local changes will not overwrite the active session scene.",
    );
}

/// Exits Draft Mode, restores the backed-up scene map, and refreshes from the active session if connected.
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn satya_return_to_active_scene_map() {
    let restored = with_map_ui_mut(|ui| ui.exit_draft_mode_restore_backup());
    if restored {
        crate::wasm_client::map_editor::reset_editor_selection_and_drafts(true);
    }
    mark_map_wgpu_dirty();
    refresh_map_dom_and_wgpu();
    let connected = crate::wasm_client::state::with_state(|st| {
        st.auth_token.is_some() && st.session_id.is_some()
    });
    if connected {
        sync_session_map_from_server(true);
    }
}

/// Returns `(auth_token, session_id)` if currently authenticated inside an active session.
pub(crate) fn session_map_auth() -> Option<(String, String)> {
    crate::wasm_client::state::with_state(|st| {
        Some((st.auth_token.clone()?, st.session_id.clone()?))
    })
}

/// Issues `POST /api/sessions/{sid}/map` with `req`.
pub(crate) async fn request_session_map_post(
    sid: &str,
    token: &str,
    req: &satya_schema::GenerateSessionMapRequest,
) -> Result<GmMapUpdateRequest, String> {
    crate::wasm_client::dom::fetch_json::<_, GmMapUpdateRequest>(
        "POST",
        &format!("/api/sessions/{sid}/map"),
        Some(token),
        Some(req),
    )
    .await
}

/// Posts a session map mutation to `POST /api/sessions/{sid}/map` when online and not in Draft Mode,
/// applying the authoritative server response via [`apply_incoming_map_update`].
pub(crate) fn post_session_map_edit(req: satya_schema::GenerateSessionMapRequest) {
    if is_map_draft_mode() {
        return;
    }
    let Some((token, sid)) = session_map_auth() else {
        return;
    };
    #[cfg(target_arch = "wasm32")]
    {
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(updated) = request_session_map_post(&sid, &token, &req).await {
                apply_incoming_map_update(&updated);
            }
        });
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (token, sid, req);
}

/// Publishes the current local draft map to the active session (`POST /api/sessions/:id/map`) and exits Draft Mode.
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn satya_push_draft_map_to_session() {
    if !crate::wasm_client::map_2d_camera::local_user_can_author_map() {
        return;
    }
    let Some((token, sid)) = session_map_auth() else {
        crate::wasm_client::chat_and_ttrpg::append_system_notice(
            "Join a session as GM / Solo GM to push a draft map.",
        );
        return;
    };
    let mut draft = with_map_ui(|ui| ui.map.clone());
    draft.sync_active_floor_snapshot();

    #[cfg(target_arch = "wasm32")]
    {
        use satya_schema::GenerateSessionMapRequest;
        use wasm_bindgen_futures::spawn_local;

        let req = GenerateSessionMapRequest {
            load_map: Some(Box::new(draft)),
            populate_roster_tokens: false,
            ..Default::default()
        };
        spawn_local(async move {
            match request_session_map_post(&sid, &token, &req).await {
                Ok(updated) => {
                    with_map_ui_mut(|ui| {
                        ui.draft_mode = false;
                        ui.active_session_map_backup = None;
                        ui.session_map_updated_while_drafting = false;
                    });
                    apply_incoming_map_update(&updated);
                    crate::wasm_client::chat_and_ttrpg::append_system_notice(
                        "Pushed draft map to active session.",
                    );
                }
                Err(err) => {
                    crate::wasm_client::chat_and_ttrpg::append_system_notice(&format!(
                        "Failed to push draft map to session: {err}"
                    ));
                }
            }
        });
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (token, sid, draft);
}

#[cfg(test)]
mod tests {
    use super::*;
    use satya_maps::tactical_map::{SectorPreset, build_procedural_map_request};
    use satya_maps::tactical_map_geom::resolve_token_destination_cm;

    #[test]
    fn test_world_xz_and_grid_cell_roundtrip_and_svg_hud_formatters() {
        for gy in 0..14 {
            for gx in 0..20 {
                let [wx, wz] = grid_cell_to_world_xz(gx, gy, 20, 14, 1.0);
                assert_eq!(world_xz_to_grid_cell(wx, wz, 20, 14, 1.0), Some((gx, gy)));
            }
        }
        let [wx, wz] = metric_to_world_xz(7.35, 4.18, 20.0, 14.0);
        let round = world_xz_to_metric(wx, wz, 20.0, 14.0).expect("in bounds");
        assert!((round.0 - 7.35).abs() < 1e-4 && (round.1 - 4.18).abs() < 1e-4);

        let mut ui = TacticalMapUiState::default();
        assert!(ui.map.tiles.is_empty());
        let hud = format_map_tactical_hud_html(&ui);
        assert!(hud.contains("Sara (Valkyrie)"));
        let svg = format_tactical_map_svg_markup(&ui);
        assert!(svg.starts_with(r#"<div class="battlemap-stack">"#));
        assert!(svg.ends_with("</svg></div>"));

        // Continuous off-grid point movement
        let sel = ui.selected_entity_id.clone().unwrap();
        let ok = resolve_token_destination_cm(&ui.map, &sel, 263, 418).is_ok();
        assert!(ok, "continuous metric movement should succeed in open deck");

        // Verify weapon-graded barrier HUD across Apartment drywall/furniture & Estate masonry/foliage
        ui.map = build_procedural_map_request(
            "apt",
            SectorPreset::ResidentialApartment,
            None,
            20,
            14,
            42,
        );
        ui.selected_weapon_id = "sig_p320_9mm".to_string();
        ui.recompute_overlays();
        assert!(ui.last_ballistic.is_some());
        let hud_9mm = format_map_tactical_hud_html(&ui);
        ui.selected_weapon_id = "scar_h_762x51".to_string();
        ui.recompute_overlays();
        let hud_762 = format_map_tactical_hud_html(&ui);
        assert_ne!(hud_9mm, hud_762);

        // Verify multi-floor Luxurious Mansion formats #map-floor-switcher & token badges
        let mansion =
            build_procedural_map_request("mansion", SectorPreset::LuxuryMansion, None, 24, 18, 42);
        let sel_id = mansion.tokens.first().map(|t| t.entity_id.as_str());
        let switcher_html = format_map_floor_switcher_html(&mansion, sel_id);
        assert!(
            switcher_html.contains("satyaSelectMapFloor("),
            "{switcher_html}"
        );
        assert!(
            switcher_html.contains("satyaMoveTokenToFloor("),
            "{switcher_html}"
        );
        let chips_html = format_selectable_token_chips_html(&mansion, sel_id);
        assert!(chips_html.contains("[1F]"), "{chips_html}");
    }

    #[test]
    fn test_map_draft_mode_backups_buffers_broadcasts_and_restores() {
        let mut ui = TacticalMapUiState {
            map: build_procedural_map_request(
                "map-fight-1",
                SectorPreset::CommunityClinicAnnex,
                None,
                20,
                14,
                7,
            ),
            ..Default::default()
        };
        assert!(!ui.draft_mode);

        // Entering draft mode snapshots the active scene
        ui.enter_draft_mode();
        assert!(ui.draft_mode);
        assert_eq!(
            ui.active_session_map_backup
                .as_ref()
                .map(|m| m.map_id.as_str()),
            Some("map-fight-1")
        );

        // Local draft replacement does not touch the backup
        ui.map = build_procedural_map_request(
            "map-local-draft",
            SectorPreset::WoodlandCreek,
            None,
            24,
            18,
            99,
        );
        assert_eq!(ui.map.map_id, "map-local-draft");

        // Incoming WS map broadcast updates the backup without overwriting the local draft
        let newer_session_map = build_procedural_map_request(
            "map-fight-2",
            SectorPreset::CorporateServerBunker,
            None,
            20,
            14,
            11,
        );
        assert!(ui.buffer_incoming_session_map_if_drafting(&newer_session_map));
        assert!(ui.session_map_updated_while_drafting);
        assert_eq!(ui.map.map_id, "map-local-draft");

        // Exiting draft mode restores the latest buffered active session map
        assert!(ui.exit_draft_mode_restore_backup());
        assert!(!ui.draft_mode);
        assert!(!ui.session_map_updated_while_drafting);
        assert!(ui.active_session_map_backup.is_none());
        assert_eq!(ui.map.map_id, "map-fight-2");
    }

    #[test]
    fn test_map_controls_drawer_default_persistence_and_dom_state() {
        let ui = TacticalMapUiState::default();
        assert!(!ui.controls_drawer_open);

        assert!(!parse_saved_map_drawer_open(None));
        assert!(!parse_saved_map_drawer_open(Some("0")));
        assert!(!parse_saved_map_drawer_open(Some("false")));
        assert!(parse_saved_map_drawer_open(Some("1")));
        assert!(parse_saved_map_drawer_open(Some("true")));

        let closed = compute_map_controls_drawer_dom_state(false);
        assert_eq!(closed.drawer_class, "map-controls-drawer is-collapsed");
        assert_eq!(closed.chevron, "▸");
        assert_eq!(closed.aria_expanded, "false");

        let open = compute_map_controls_drawer_dom_state(true);
        assert_eq!(open.drawer_class, "map-controls-drawer");
        assert_eq!(open.chevron, "◂");
        assert_eq!(open.aria_expanded, "true");
    }
}
