//! Tactical Map Procedural Sector Generation & Edge/Prop Authoring Handler
//! (`POST /api/sessions/:session_id/map`).
//!
//! Companion module to [`crate::map_handlers`], re-exported flatly so all router bindings
//! stay unchanged.

use crate::map_handlers::{
    broadcast_role_filtered_map, ensure_vector_map_ready, filter_map_for_role,
    find_unblocked_spawn_pos_cm, log_map_canvas_event,
};
use crate::state::SignalingAppState;
use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
};
use satya_maps::map_dressing::make_prop;
use satya_maps::tactical_map::{
    SectorPreset, build_procedural_map_request, build_procedural_map_request_with_options,
};
use satya_maps::tactical_map_geom::{
    place_prop_on_map, remove_prop_at_point, update_prop_on_map_at_index,
};
use satya_schema::{
    CanvasEventType, EdgeSide, GenerateSessionMapRequest, GmMapUpdateRequest, MapSurfaceFeature,
    MapWallEdge, MaterialClass, MessageVisibility, ParticipantKind, PropKind, SessionRole,
    SurfaceShapeKind, TacticalTileKind, TokenPlacement, TokenVisualSpec, WallEdgeKind,
    parse_hex_rgb,
};
use serde_json::json;
use std::sync::Arc;
use uuid::Uuid;

fn edge_in_bounds(map: &GmMapUpdateRequest, x: i32, y: i32, side: EdgeSide) -> bool {
    match side {
        EdgeSide::North => (0..map.grid_width).contains(&x) && (0..=map.grid_height).contains(&y),
        EdgeSide::West => (0..=map.grid_width).contains(&x) && (0..map.grid_height).contains(&y),
    }
}

fn upsert_wall_edge(edges: &mut Vec<MapWallEdge>, edge: MapWallEdge) {
    if let Some(slot) = edges
        .iter_mut()
        .find(|e| e.x == edge.x && e.y == edge.y && e.side == edge.side)
    {
        *slot = edge;
    } else {
        edges.push(edge);
    }
}

fn validate_surface_geometry(sf: &MapSurfaceFeature) -> Result<(), &'static str> {
    let min_pts = match sf.shape {
        SurfaceShapeKind::Polygon | SurfaceShapeKind::OrganicClosed => 3,
        SurfaceShapeKind::RibbonSpline => 2,
    };
    if sf.points_cm.len() < min_pts {
        return Err("Surface feature has too few control points");
    }
    Ok(())
}

async fn persist_and_broadcast_map(
    state: &Arc<SignalingAppState>,
    session_id: &str,
    ctx: &satya_schema::GmContextResponse,
    caller_part: &satya_schema::Participant,
    map: GmMapUpdateRequest,
) -> axum::response::Response {
    let _ = state
        .auth
        .set_session_active_map(session_id, map.clone())
        .await;
    log_map_canvas_event(
        state,
        session_id,
        ctx.session_mode,
        CanvasEventType::MapUpdated,
        caller_part,
        &map,
    )
    .await;
    broadcast_role_filtered_map(state, session_id, &ctx.roster, &map).await;
    (
        StatusCode::OK,
        Json(filter_map_for_role(&map, caller_part.role)),
    )
        .into_response()
}

/// Generates a procedural `1.0m` tactical sector map or edits/toggles a wall edge, prop, or legacy cell
/// at `POST /api/sessions/:session_id/map`.
pub async fn session_generate_or_edit_map_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<GenerateSessionMapRequest>,
) -> impl IntoResponse {
    let Some(auth_hdr) = headers.get("Authorization").and_then(|h| h.to_str().ok()) else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "Missing Authorization header" })),
        )
            .into_response();
    };
    let Some(user) = state.auth.verify_auth_token(auth_hdr).await else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "Invalid or expired auth token" })),
        )
            .into_response();
    };

    let Some((ctx, _)) = state.auth.get_session_gm_context(&session_id).await else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("Session '{session_id}' not found") })),
        )
            .into_response();
    };
    let Some(caller_part) = ctx
        .roster
        .iter()
        .find(|p| p.user_id == user.user_id)
        .cloned()
    else {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "Caller is not an active participant in this session" })),
        )
            .into_response();
    };

    if caller_part.role == SessionRole::Observer {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "Observers have read-only spectatorship on the tactical map" })),
        )
            .into_response();
    }

    let has_human_gm = ctx.roster.iter().any(|p| {
        p.participant_kind == ParticipantKind::Human
            && matches!(p.role, SessionRole::Gm | SessionRole::Host)
    });
    let human_player_count = ctx
        .roster
        .iter()
        .filter(|p| p.participant_kind == ParticipantKind::Human && p.role == SessionRole::Player)
        .count();
    let is_session_host = state.auth.is_session_host(&session_id, &user.user_id).await;
    let caller_is_gm_or_solo = caller_part.role.is_human_gm_or_co_gm()
        || (!has_human_gm
            && caller_part.role == SessionRole::Player
            && is_session_host
            && human_player_count == 1);

    // Branch A0-Load: Load a complete saved/imported battlemap into the active session
    if let Some(loaded_box) = req.load_map {
        if !caller_is_gm_or_solo {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({ "error": "Only the Game Master or Solo Host can load a saved battlemap into the session" })),
            )
                .into_response();
        }
        let mut map = *loaded_box;
        if let Err(msg) = crate::map_vault::sanitize_and_validate_map(&mut map) {
            return (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response();
        }
        if let Ok(map_json) = serde_json::to_string(&map) {
            let now_us = chrono::Utc::now().timestamp_micros();
            let summary = satya_schema::SavedMapSummary::from_map(&map, now_us, now_us);
            crate::map_vault::emit_saved_map_event(
                &state,
                &caller_part,
                satya_schema::SavedMapEventType::MapLoaded,
                &summary,
                &map_json,
                Some(&session_id),
            )
            .await;
        }
        return persist_and_broadcast_map(&state, &session_id, &ctx, &caller_part, map).await;
    }

    // Branch A0-Floor: Switch active multi-floor level snapshot (`B1` / `1F` / `2F`, ...)
    if let Some(target_floor) = req.set_active_floor {
        if !caller_is_gm_or_solo {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({ "error": "Only the Game Master or Solo Host can switch the session's shared active floor" })),
            )
                .into_response();
        }
        let Some(mut map) = ctx.active_map.clone() else {
            return (
                StatusCode::CONFLICT,
                Json(json!({ "error": "No active map to switch floors on" })),
            )
                .into_response();
        };
        ensure_vector_map_ready(&mut map);
        if !map.switch_active_floor(target_floor) {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": format!("Floor {target_floor} does not exist on active map") })),
            )
                .into_response();
        }
        let _ = state
            .auth
            .set_session_active_map(&session_id, map.clone())
            .await;
        log_map_canvas_event(
            &state,
            &session_id,
            ctx.session_mode,
            CanvasEventType::MapUpdated,
            &caller_part,
            &map,
        )
        .await;
        broadcast_role_filtered_map(&state, &session_id, &ctx.roster, &map).await;
        return (
            StatusCode::OK,
            Json(filter_map_for_role(&map, caller_part.role)),
        )
            .into_response();
    }

    // Branch A0: Single edge-wall edit (door toggle by anyone, or GM wall/window painting)
    if let Some(edge_ref) = req.edit_edge {
        let Some(mut map) = ctx.active_map.clone() else {
            return (
                StatusCode::CONFLICT,
                Json(json!({ "error": "No active map to edit" })),
            )
                .into_response();
        };
        ensure_vector_map_ready(&mut map);
        let in_bounds = match edge_ref.side {
            EdgeSide::North => {
                (0..map.grid_width).contains(&edge_ref.x)
                    && (0..=map.grid_height).contains(&edge_ref.y)
            }
            EdgeSide::West => {
                (0..=map.grid_width).contains(&edge_ref.x)
                    && (0..map.grid_height).contains(&edge_ref.y)
            }
        };
        if !in_bounds {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": "Edge out of grid bounds" })),
            )
                .into_response();
        }
        let existing = map
            .wall_edges
            .iter()
            .position(|e| e.x == edge_ref.x && e.y == edge_ref.y && e.side == edge_ref.side);
        let current_kind = existing.map(|i| map.wall_edges[i].kind);
        let is_door_toggle = !req.clear_edge
            && matches!(
                current_kind,
                Some(WallEdgeKind::DoorClosed | WallEdgeKind::DoorOpen)
            )
            && matches!(
                req.set_edge_kind,
                None | Some(WallEdgeKind::DoorClosed | WallEdgeKind::DoorOpen)
            );
        if !caller_is_gm_or_solo && !is_door_toggle {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({ "error": "Only the Game Master can paint walls and windows" })),
            )
                .into_response();
        }
        let next_kind = if req.clear_edge {
            None
        } else {
            req.set_edge_kind.or(match current_kind {
                Some(WallEdgeKind::DoorClosed) => Some(WallEdgeKind::DoorOpen),
                Some(WallEdgeKind::DoorOpen) => Some(WallEdgeKind::DoorClosed),
                other => other,
            })
        };
        match (existing, next_kind) {
            (Some(i), Some(kind)) => {
                map.wall_edges[i].kind = kind;
                if let Some(mat) = req.set_edge_material {
                    map.wall_edges[i].material = mat;
                }
            }
            (Some(i), None) => {
                map.wall_edges.remove(i);
            }
            (None, Some(kind)) => map.wall_edges.push(MapWallEdge {
                x: edge_ref.x,
                y: edge_ref.y,
                side: edge_ref.side,
                kind,
                material: req
                    .set_edge_material
                    .unwrap_or(if kind == WallEdgeKind::Window {
                        MaterialClass::Glass
                    } else {
                        MaterialClass::Drywall
                    }),
            }),
            (None, None) => {}
        }
        map.sync_active_floor_snapshot();
        return persist_and_broadcast_map(&state, &session_id, &ctx, &caller_part, map).await;
    }

    // Branch A0b: GM interactive map authoring (replace_floor_geometry, batch edges, props, surfaces, ground style)
    let has_authoring_op = req.replace_floor_geometry.is_some()
        || !req.batch_edges.is_empty()
        || !req.clear_edges.is_empty()
        || req.edit_prop.is_some()
        || req.update_prop_at_index.is_some()
        || req.remove_prop_index.is_some()
        || req.clear_prop_at.is_some()
        || req.clear_prop_at_cm.is_some()
        || req.add_surface.is_some()
        || req.update_surface_at_index.is_some()
        || req.remove_surface_index.is_some()
        || req.set_ground_floor_override.is_some()
        || req.set_ground_tint_hex.is_some();

    if has_authoring_op {
        let Some(mut map) = ctx.active_map.clone() else {
            return (
                StatusCode::CONFLICT,
                Json(json!({ "error": "No active map to edit" })),
            )
                .into_response();
        };
        if !caller_is_gm_or_solo {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({ "error": "Only the Game Master can author map geometry, props, and surfaces" })),
            )
                .into_response();
        }
        ensure_vector_map_ready(&mut map);
        let (board_w_cm, board_h_cm) = map.board_size_cm();
        let (board_w_m, board_h_m) = map.board_size_m();
        let occupied_m: Vec<(f32, f32)> = map
            .tokens
            .iter()
            .filter(|t| map.token_floor(&t.entity_id) == map.active_floor)
            .map(|t| map.token_pos_m(t))
            .collect();

        if let Some(snap) = req.replace_floor_geometry {
            for e in &snap.wall_edges {
                if !edge_in_bounds(&map, e.x, e.y, e.side) {
                    return (
                        StatusCode::BAD_REQUEST,
                        Json(json!({ "error": "Snapshot wall edge out of grid bounds" })),
                    )
                        .into_response();
                }
            }
            for sf in &snap.surfaces {
                if let Err(msg) = validate_surface_geometry(sf) {
                    return (StatusCode::BAD_REQUEST, Json(json!({ "error": msg })))
                        .into_response();
                }
            }
            map.wall_edges = snap.wall_edges;
            map.props = snap.props;
            map.surfaces = snap.surfaces;
            map.ground_floor_override = snap.ground_floor_override;
            map.ground_tint_rgb = snap.ground_tint_rgb;
            map.sync_active_floor_snapshot();
            return persist_and_broadcast_map(&state, &session_id, &ctx, &caller_part, map).await;
        }

        for er in &req.clear_edges {
            if !edge_in_bounds(&map, er.x, er.y, er.side) {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "Edge out of grid bounds" })),
                )
                    .into_response();
            }
            map.wall_edges
                .retain(|e| !(e.x == er.x && e.y == er.y && e.side == er.side));
        }
        for edge in req.batch_edges {
            if !edge_in_bounds(&map, edge.x, edge.y, edge.side) {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "Edge out of grid bounds" })),
                )
                    .into_response();
            }
            upsert_wall_edge(&mut map.wall_edges, edge);
        }

        if let Some((cx_cm, cy_cm)) = req.clear_prop_at_cm {
            if cx_cm < 0 || cy_cm < 0 || cx_cm >= board_w_cm || cy_cm >= board_h_cm {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": format!("Point ({cx_cm}cm, {cy_cm}cm) out of map bounds") })),
                )
                    .into_response();
            }
            remove_prop_at_point(&mut map.props, cx_cm as f32 / 100.0, cy_cm as f32 / 100.0);
        } else if let Some((cx, cy)) = req.clear_prop_at {
            if cx < 0 || cy < 0 || cx >= map.grid_width || cy >= map.grid_height {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": format!("Cell ({cx}, {cy}) out of grid bounds") })),
                )
                    .into_response();
            }
            remove_prop_at_point(&mut map.props, cx as f32 + 0.5, cy as f32 + 0.5);
        }
        if let Some(idx) = req.remove_prop_index {
            if idx >= map.props.len() {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "Prop index out of range" })),
                )
                    .into_response();
            }
            map.props.remove(idx);
        }
        if let Some((idx, prop)) = req.update_prop_at_index
            && let Err(msg) = update_prop_on_map_at_index(
                &mut map.props,
                idx,
                &map.wall_edges,
                &occupied_m,
                (board_w_m, board_h_m),
                prop,
            )
        {
            return (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response();
        }
        if let Some(prop) = req.edit_prop
            && let Err(msg) = place_prop_on_map(
                &mut map.props,
                &map.wall_edges,
                &occupied_m,
                (board_w_m, board_h_m),
                prop,
            )
        {
            return (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response();
        }

        if let Some(idx) = req.remove_surface_index {
            if idx >= map.surfaces.len() {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "Surface index out of range" })),
                )
                    .into_response();
            }
            map.surfaces.remove(idx);
        }
        if let Some((idx, sf)) = req.update_surface_at_index {
            if idx >= map.surfaces.len() {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "Surface index out of range" })),
                )
                    .into_response();
            }
            if let Err(msg) = validate_surface_geometry(&sf) {
                return (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response();
            }
            map.surfaces[idx] = sf;
        }
        if let Some(sf) = req.add_surface {
            if let Err(msg) = validate_surface_geometry(&sf) {
                return (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response();
            }
            map.surfaces.push(sf);
        }

        if let Some(override_key) = req.set_ground_floor_override {
            let trimmed = override_key.trim();
            map.ground_floor_override = if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            };
        }
        if let Some(tint_hex) = req.set_ground_tint_hex {
            let trimmed = tint_hex.trim();
            if trimmed.is_empty() {
                map.ground_tint_rgb = None;
            } else if let Some(rgb) = parse_hex_rgb(trimmed) {
                map.ground_tint_rgb = Some(rgb);
            } else {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "Invalid #RRGGBB hex ground tint" })),
                )
                    .into_response();
            }
        }

        map.sync_active_floor_snapshot();
        return persist_and_broadcast_map(&state, &session_id, &ctx, &caller_part, map).await;
    }

    // Branch A: Single-cell edit (door toggle or terrain paint)
    if let (Some(ex), Some(ey)) = (req.edit_cell_x, req.edit_cell_y) {
        let mut map = ctx.active_map.clone().unwrap_or_else(|| {
            let p = SectorPreset::from_code_str(&req.preset).unwrap_or_else(|| {
                crate::campaign_lore::resolve_pack_defaults(None).default_sector_preset
            });
            let (raw_w, raw_h) = req
                .scale
                .map(|s| p.resolve_scale_dimensions(s))
                .unwrap_or((req.grid_width, req.grid_height));
            build_procedural_map_request(
                &format!("map-{}", Uuid::now_v7()),
                p,
                req.title.as_deref(),
                raw_w.clamp(
                    satya_maps::tactical_map::MIN_SECTOR_DIM,
                    satya_maps::tactical_map::MAX_SECTOR_DIM,
                ),
                raw_h.clamp(
                    satya_maps::tactical_map::MIN_SECTOR_DIM,
                    satya_maps::tactical_map::MAX_SECTOR_DIM,
                ),
                req.seed.unwrap_or(42),
            )
        });
        ensure_vector_map_ready(&mut map);
        if ex < 0 || ey < 0 || ex >= map.grid_width || ey >= map.grid_height {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": format!("Cell ({ex}, {ey}) out of grid bounds") })),
            )
                .into_response();
        }
        let adjacent_door = map.wall_edges.iter().position(|e| {
            matches!(e.kind, WallEdgeKind::DoorClosed | WallEdgeKind::DoorOpen)
                && ((e.side == EdgeSide::North && e.x == ex && (e.y == ey || e.y == ey + 1))
                    || (e.side == EdgeSide::West && (e.x == ex || e.x == ex + 1) && e.y == ey))
        });
        let is_door_toggle = adjacent_door.is_some()
            && matches!(
                req.set_tile_kind,
                None | Some(TacticalTileKind::DoorClosed | TacticalTileKind::DoorOpen)
            );
        if !caller_is_gm_or_solo && !is_door_toggle {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({ "error": "Only the Game Master can paint non-door terrain props" })),
            )
                .into_response();
        }
        if let Some(door_idx) = adjacent_door
            && matches!(
                req.set_tile_kind,
                None | Some(TacticalTileKind::DoorClosed | TacticalTileKind::DoorOpen)
            )
        {
            map.wall_edges[door_idx].kind = match req.set_tile_kind {
                Some(TacticalTileKind::DoorClosed) => WallEdgeKind::DoorClosed,
                Some(TacticalTileKind::DoorOpen) => WallEdgeKind::DoorOpen,
                _ => match map.wall_edges[door_idx].kind {
                    WallEdgeKind::DoorClosed => WallEdgeKind::DoorOpen,
                    WallEdgeKind::DoorOpen => WallEdgeKind::DoorClosed,
                    other => other,
                },
            };
        } else if let Some(kind) = req.set_tile_kind {
            let (board_w_m, board_h_m) = map.board_size_m();
            let occupied_m: Vec<(f32, f32)> = map
                .tokens
                .iter()
                .filter(|t| map.token_floor(&t.entity_id) == map.active_floor)
                .map(|t| map.token_pos_m(t))
                .collect();
            let seed = (ex * 73 + ey * 139) as u32;
            match kind {
                TacticalTileKind::Floor => {
                    remove_prop_at_point(&mut map.props, ex as f32 + 0.5, ey as f32 + 0.5);
                }
                TacticalTileKind::HalfCover => {
                    let _ = place_prop_on_map(
                        &mut map.props,
                        &map.wall_edges,
                        &occupied_m,
                        (board_w_m, board_h_m),
                        make_prop(PropKind::WoodCrate, ex, ey, 0, None, seed),
                    );
                }
                TacticalTileKind::FullWall => {
                    let _ = place_prop_on_map(
                        &mut map.props,
                        &map.wall_edges,
                        &occupied_m,
                        (board_w_m, board_h_m),
                        make_prop(PropKind::StructuralPillar, ex, ey, 0, None, seed),
                    );
                }
                TacticalTileKind::HazardZone => {
                    let _ = place_prop_on_map(
                        &mut map.props,
                        &map.wall_edges,
                        &occupied_m,
                        (board_w_m, board_h_m),
                        make_prop(PropKind::HazardSpill, ex, ey, 0, None, seed),
                    );
                }
                TacticalTileKind::ElevatedPlatform => {
                    let _ = place_prop_on_map(
                        &mut map.props,
                        &map.wall_edges,
                        &occupied_m,
                        (board_w_m, board_h_m),
                        make_prop(PropKind::ElevatedCatwalk, ex, ey, 0, None, seed),
                    );
                }
                _ => {}
            }
        }
        map.sync_active_floor_snapshot();
        let _ = state
            .auth
            .set_session_active_map(&session_id, map.clone())
            .await;

        log_map_canvas_event(
            &state,
            &session_id,
            ctx.session_mode,
            CanvasEventType::MapUpdated,
            &caller_part,
            &map,
        )
        .await;
        broadcast_role_filtered_map(&state, &session_id, &ctx.roster, &map).await;
        return (
            StatusCode::OK,
            Json(filter_map_for_role(&map, caller_part.role)),
        )
            .into_response();
    }

    // Branch B2: Seamless edge-matched procedural continuation stitching onto active map
    if let Some(dir) = req.continue_direction {
        if !caller_is_gm_or_solo {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({ "error": "Only the Game Master can continue the tactical sector while a Human GM leads the session" })),
            )
                .into_response();
        }
        let mut base_map = ctx.active_map.clone().unwrap_or_else(|| {
            if req.preset.trim().is_empty() {
                satya_maps::tactical_map::default_starter_vector_map(req.seed.unwrap_or(1337))
            } else {
                let preset = SectorPreset::from_code_str(&req.preset).unwrap_or_default();
                build_procedural_map_request(
                    &format!("map-{}", preset.as_str()),
                    preset,
                    req.title.as_deref(),
                    satya_maps::tactical_map::CONTINUATION_STRIP_W,
                    satya_maps::tactical_map::CONTINUATION_STRIP_H,
                    req.seed.unwrap_or(1337),
                )
            }
        });
        ensure_vector_map_ready(&mut base_map);
        if base_map.theme_preset.is_none() && !req.preset.trim().is_empty() {
            base_map.theme_preset = Some(req.preset.clone());
        }
        let map = match satya_maps::tactical_map::continue_procedural_map(&base_map, dir, req.seed)
        {
            Ok(outcome) => outcome.map,
            Err(err) => {
                return (StatusCode::BAD_REQUEST, Json(json!({ "error": err }))).into_response();
            }
        };

        let _ = state
            .auth
            .set_session_active_map(&session_id, map.clone())
            .await;

        log_map_canvas_event(
            &state,
            &session_id,
            ctx.session_mode,
            CanvasEventType::MapUpdated,
            &caller_part,
            &map,
        )
        .await;

        broadcast_role_filtered_map(&state, &session_id, &ctx.roster, &map).await;
        return (
            StatusCode::OK,
            Json(filter_map_for_role(&map, caller_part.role)),
        )
            .into_response();
    }

    // Branch B: Full procedural `1.0m` sector generation
    if !caller_is_gm_or_solo {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "Only the Game Master can generate a new sector map while a Human GM leads the session" })),
        )
            .into_response();
    }

    let preset = SectorPreset::from_code_str(&req.preset)
        .unwrap_or_else(|| crate::campaign_lore::resolve_pack_defaults(None).default_sector_preset);
    let (raw_w, raw_h) = req
        .scale
        .map(|s| preset.resolve_scale_dimensions(s))
        .unwrap_or((req.grid_width, req.grid_height));
    let width = raw_w.clamp(
        satya_maps::tactical_map::MIN_SECTOR_DIM,
        satya_maps::tactical_map::MAX_SECTOR_DIM,
    );
    let height = raw_h.clamp(
        satya_maps::tactical_map::MIN_SECTOR_DIM,
        satya_maps::tactical_map::MAX_SECTOR_DIM,
    );
    let seed = req.seed.unwrap_or(42);
    let mut map = build_procedural_map_request_with_options(
        &format!("map-{}-{}", preset.as_str(), Uuid::now_v7()),
        preset,
        width,
        height,
        seed,
        satya_maps::tactical_map::SectorGenOptions {
            title_override: req.title.as_deref(),
            economic_tier: req.economic_tier,
            zoning: req.zoning,
        },
    );
    map.cell_size_cm = req.cell_size_cm.clamp(50, 250);
    let cell_cm = map.cell_size_cm;

    if req.populate_roster_tokens {
        map.tokens.clear();
        map.token_visuals.clear();
        let mut occupied_m: Vec<(f32, f32)> = Vec::new();
        let mid_y = height / 2;
        for (idx, p) in ctx.roster.iter().enumerate() {
            if p.role == SessionRole::AiGm || p.role == SessionRole::Observer {
                continue;
            }
            let pref_y = (mid_y - 2 + (idx as i32) * 2).clamp(1, height - 2);
            let (sx_cm, sy_cm) = find_unblocked_spawn_pos_cm(
                &map,
                2 * cell_cm + cell_cm / 2,
                pref_y * cell_cm + cell_cm / 2,
                &occupied_m,
            );
            occupied_m.push((sx_cm as f32 / 100.0, sy_cm as f32 / 100.0));
            map.tokens.push(TokenPlacement {
                entity_id: p.user_id.clone(),
                label: p.display_name.clone(),
                x: (sx_cm / cell_cm).clamp(0, width - 1),
                y: (sy_cm / cell_cm).clamp(0, height - 1),
                visibility: MessageVisibility::Public,
            });
            map.token_visuals.push(TokenVisualSpec {
                entity_id: p.user_id.clone(),
                model_preset: if idx % 2 == 0 {
                    "valkyrie_rig".to_string()
                } else {
                    "recon_mk4".to_string()
                },
                color_hex: "#38bdf8".to_string(),
                facing_deg: 90,
                elevation_cm: map.floor_elevation_cm(map.active_floor),
                floor_index: map.active_floor,
                stance_pose: "aimed".to_string(),
                portrait_url: None,
                pos_x_cm: Some(sx_cm),
                pos_y_cm: Some(sy_cm),
            });
        }
        let (hx_cm, hy_cm) = find_unblocked_spawn_pos_cm(
            &map,
            (width - 3) * cell_cm + cell_cm / 2,
            mid_y * cell_cm + cell_cm / 2,
            &occupied_m,
        );
        map.tokens.push(TokenPlacement {
            entity_id: "npc-secops-1".to_string(),
            label: crate::campaign_lore::resolve_pack_defaults(None).hostile_token_label,
            x: (hx_cm / cell_cm).clamp(0, width - 1),
            y: (hy_cm / cell_cm).clamp(0, height - 1),
            visibility: MessageVisibility::Public,
        });
        map.token_visuals.push(TokenVisualSpec {
            entity_id: "npc-secops-1".to_string(),
            model_preset: "secops_sentry".to_string(),
            color_hex: "#f87171".to_string(),
            facing_deg: 270,
            elevation_cm: map.floor_elevation_cm(map.active_floor),
            floor_index: map.active_floor,
            stance_pose: "aimed".to_string(),
            portrait_url: None,
            pos_x_cm: Some(hx_cm),
            pos_y_cm: Some(hy_cm),
        });
    } else if let Some(prev) = ctx.active_map.as_ref() {
        let mut occupied_m: Vec<(f32, f32)> = Vec::new();
        map.token_visuals = prev.token_visuals.clone();
        for mut tok in prev.tokens.clone() {
            let (px_cm, py_cm) = prev.token_pos_cm(&tok);
            let (nx_cm, ny_cm) = find_unblocked_spawn_pos_cm(&map, px_cm, py_cm, &occupied_m);
            occupied_m.push((nx_cm as f32 / 100.0, ny_cm as f32 / 100.0));
            tok.x = (nx_cm / cell_cm).clamp(0, width - 1);
            tok.y = (ny_cm / cell_cm).clamp(0, height - 1);
            let tid = tok.entity_id.clone();
            map.tokens.push(tok);
            map.set_token_pos_cm(&tid, nx_cm, ny_cm);
        }
    }

    let _ = state
        .auth
        .set_session_active_map(&session_id, map.clone())
        .await;

    log_map_canvas_event(
        &state,
        &session_id,
        ctx.session_mode,
        if ctx.active_map.is_some() {
            CanvasEventType::MapUpdated
        } else {
            CanvasEventType::MapGenerated
        },
        &caller_part,
        &map,
    )
    .await;

    broadcast_role_filtered_map(&state, &session_id, &ctx.roster, &map).await;
    (
        StatusCode::OK,
        Json(filter_map_for_role(&map, caller_part.role)),
    )
        .into_response()
}
