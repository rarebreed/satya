//! Tactical Map Procedural Sector Generation & Edge/Prop Authoring Handler
//! (`POST /api/sessions/:session_id/map`).
//!
//! Companion module to [`crate::map_handlers`], re-exported flatly so all router bindings
//! stay unchanged.

use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
};
use satya_maps::map_dressing::make_prop;
use satya_maps::tactical_map::{
    MAX_SECTOR_DIM, MIN_SECTOR_DIM, SectorGenOptions, SectorPreset, build_procedural_map_request,
    build_procedural_map_request_with_options, continue_procedural_map, default_starter_vector_map,
};
use satya_maps::tactical_map_geom::{
    place_prop_on_map, remove_prop_at_point, update_prop_on_map_at_index,
};
use satya_maps::tactical_map_ops::{
    edge_in_bounds, ensure_vector_map_ready, find_unblocked_spawn_pos_cm,
    sanitize_and_validate_map, upsert_wall_edge_in_list, validate_surface_geometry,
};
use satya_schema::{
    CanvasEventType, EdgeSide, GenerateSessionMapRequest, GmContextResponse, GmMapUpdateRequest,
    MapWallEdge, MaterialClass, MessageVisibility, Participant, PropKind, SavedMapEventType,
    SavedMapSummary, SessionRole, TacticalTileKind, TokenPlacement, TokenStanceKind,
    TokenVisualSpec, WallEdgeKind, parse_hex_rgb,
};
use satya_session_store::{UserAccount, emit_saved_map_event_to_storage};
use uuid::Uuid;

use crate::api_auth::{ApiError, AuthUser};
use crate::campaign_lore::resolve_pack_defaults;
use crate::map_handlers::{
    MapCommitContext, caller_has_gm_map_authority, commit_and_broadcast_map, filter_map_for_role,
};
use crate::state::SignalingAppState;

struct AuthoringContext<'a> {
    state: &'a SignalingAppState,
    session_id: &'a str,
    user: &'a UserAccount,
    ctx: &'a GmContextResponse,
    caller_part: &'a Participant,
    caller_is_gm_or_solo: bool,
}

async fn finish_map_edit(
    auth_ctx: &AuthoringContext<'_>,
    event_type: CanvasEventType,
    map: GmMapUpdateRequest,
) -> Result<Json<GmMapUpdateRequest>, ApiError> {
    commit_and_broadcast_map(
        auth_ctx.state,
        &MapCommitContext {
            session_id: auth_ctx.session_id,
            session_mode: auth_ctx.ctx.session_mode,
            roster: &auth_ctx.ctx.roster,
            actor: auth_ctx.caller_part,
            canvas_event_type: event_type,
            include_storage_log: true,
        },
        &map,
    )
    .await?;
    Ok(Json(filter_map_for_role(&map, auth_ctx.caller_part.role)))
}

async fn handle_load_map(
    auth_ctx: &AuthoringContext<'_>,
    loaded_box: Box<GmMapUpdateRequest>,
) -> Result<Json<GmMapUpdateRequest>, ApiError> {
    if !auth_ctx.caller_is_gm_or_solo {
        return Err(ApiError::forbidden(
            "Only the Game Master or Solo Host can load a saved battlemap into the session",
        ));
    }
    let mut map = *loaded_box;
    sanitize_and_validate_map(&mut map).map_err(ApiError::bad_request)?;
    if let Ok(map_json) = serde_json::to_string(&map) {
        let now_us = chrono::Utc::now().timestamp_micros();
        let summary = SavedMapSummary::from_map(&map, now_us, now_us);
        emit_saved_map_event_to_storage(
            &auth_ctx.state.storage,
            auth_ctx.state.next_seq(),
            auth_ctx.user,
            SavedMapEventType::MapLoaded,
            &summary,
            &map_json,
            Some(auth_ctx.session_id),
        )
        .await;
    }
    finish_map_edit(auth_ctx, CanvasEventType::MapUpdated, map).await
}

async fn handle_set_active_floor(
    auth_ctx: &AuthoringContext<'_>,
    target_floor: i32,
) -> Result<Json<GmMapUpdateRequest>, ApiError> {
    if !auth_ctx.caller_is_gm_or_solo {
        return Err(ApiError::forbidden(
            "Only the Game Master or Solo Host can switch the session's shared active floor",
        ));
    }
    let mut map = auth_ctx
        .ctx
        .active_map
        .clone()
        .ok_or_else(|| ApiError::conflict("No active map to switch floors on"))?;
    ensure_vector_map_ready(&mut map);
    if !map.switch_active_floor(target_floor) {
        return Err(ApiError::bad_request(format!(
            "Floor {target_floor} does not exist on active map"
        )));
    }
    finish_map_edit(auth_ctx, CanvasEventType::MapUpdated, map).await
}

async fn handle_edit_edge(
    auth_ctx: &AuthoringContext<'_>,
    edge_ref: satya_schema::MapEdgeRef,
    req: &GenerateSessionMapRequest,
) -> Result<Json<GmMapUpdateRequest>, ApiError> {
    let mut map = auth_ctx
        .ctx
        .active_map
        .clone()
        .ok_or_else(|| ApiError::conflict("No active map to edit"))?;
    ensure_vector_map_ready(&mut map);
    if !edge_in_bounds(&map, edge_ref.x, edge_ref.y, edge_ref.side) {
        return Err(ApiError::bad_request("Edge out of grid bounds"));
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
    if !auth_ctx.caller_is_gm_or_solo && !is_door_toggle {
        return Err(ApiError::forbidden(
            "Only the Game Master can paint walls and windows",
        ));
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
    finish_map_edit(auth_ctx, CanvasEventType::MapUpdated, map).await
}

fn has_interactive_authoring_op(req: &GenerateSessionMapRequest) -> bool {
    req.replace_floor_geometry.is_some()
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
        || req.set_ground_tint_hex.is_some()
}

async fn handle_interactive_authoring(
    auth_ctx: &AuthoringContext<'_>,
    req: GenerateSessionMapRequest,
) -> Result<Json<GmMapUpdateRequest>, ApiError> {
    let mut map = auth_ctx
        .ctx
        .active_map
        .clone()
        .ok_or_else(|| ApiError::conflict("No active map to edit"))?;
    if !auth_ctx.caller_is_gm_or_solo {
        return Err(ApiError::forbidden(
            "Only the Game Master can author map geometry, props, and surfaces",
        ));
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
        if snap.wall_edges.len() > 8192 || snap.props.len() > 1024 || snap.surfaces.len() > 1024 {
            return Err(ApiError::bad_request(
                "Floor geometry snapshot exceeds maximum allowed element counts",
            ));
        }
        for e in &snap.wall_edges {
            if !edge_in_bounds(&map, e.x, e.y, e.side) {
                return Err(ApiError::bad_request(
                    "Snapshot wall edge out of grid bounds",
                ));
            }
        }
        for p in &snap.props {
            let (cx_cm, cy_cm) = p.center_cm();
            if cx_cm < 0
                || cy_cm < 0
                || cx_cm > board_w_cm
                || cy_cm > board_h_cm
                || p.w_cells < 1
                || p.h_cells < 1
                || p.w_cells > 64
                || p.h_cells > 64
            {
                return Err(ApiError::bad_request(
                    "Snapshot prop out of grid bounds or invalid size",
                ));
            }
        }
        for sf in &snap.surfaces {
            validate_surface_geometry(sf).map_err(ApiError::bad_request)?;
        }
        map.wall_edges = snap.wall_edges;
        map.props = snap.props;
        map.surfaces = snap.surfaces;
        map.ground_floor_override = snap.ground_floor_override;
        map.ground_tint_rgb = snap.ground_tint_rgb;
        map.sync_active_floor_snapshot();
        return finish_map_edit(auth_ctx, CanvasEventType::MapUpdated, map).await;
    }

    for er in &req.clear_edges {
        if !edge_in_bounds(&map, er.x, er.y, er.side) {
            return Err(ApiError::bad_request("Edge out of grid bounds"));
        }
        map.wall_edges
            .retain(|e| !(e.x == er.x && e.y == er.y && e.side == er.side));
    }
    for edge in req.batch_edges {
        if !edge_in_bounds(&map, edge.x, edge.y, edge.side) {
            return Err(ApiError::bad_request("Edge out of grid bounds"));
        }
        upsert_wall_edge_in_list(&mut map.wall_edges, edge);
    }

    if let Some((cx_cm, cy_cm)) = req.clear_prop_at_cm {
        if cx_cm < 0 || cy_cm < 0 || cx_cm >= board_w_cm || cy_cm >= board_h_cm {
            return Err(ApiError::bad_request(format!(
                "Point ({cx_cm}cm, {cy_cm}cm) out of map bounds"
            )));
        }
        remove_prop_at_point(&mut map.props, cx_cm as f32 / 100.0, cy_cm as f32 / 100.0);
    } else if let Some((cx, cy)) = req.clear_prop_at {
        if cx < 0 || cy < 0 || cx >= map.grid_width || cy >= map.grid_height {
            return Err(ApiError::bad_request(format!(
                "Cell ({cx}, {cy}) out of grid bounds"
            )));
        }
        remove_prop_at_point(&mut map.props, cx as f32 + 0.5, cy as f32 + 0.5);
    }
    if let Some(idx) = req.remove_prop_index {
        if idx >= map.props.len() {
            return Err(ApiError::bad_request("Prop index out of range"));
        }
        map.props.remove(idx);
    }
    if let Some((idx, prop)) = req.update_prop_at_index {
        update_prop_on_map_at_index(
            &mut map.props,
            idx,
            &map.wall_edges,
            &occupied_m,
            (board_w_m, board_h_m),
            prop,
        )
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    }
    if let Some(prop) = req.edit_prop {
        place_prop_on_map(
            &mut map.props,
            &map.wall_edges,
            &occupied_m,
            (board_w_m, board_h_m),
            prop,
        )
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    }

    if let Some(idx) = req.remove_surface_index {
        if idx >= map.surfaces.len() {
            return Err(ApiError::bad_request("Surface index out of range"));
        }
        map.surfaces.remove(idx);
    }
    if let Some((idx, sf)) = req.update_surface_at_index {
        if idx >= map.surfaces.len() {
            return Err(ApiError::bad_request("Surface index out of range"));
        }
        validate_surface_geometry(&sf).map_err(ApiError::bad_request)?;
        map.surfaces[idx] = sf;
    }
    if let Some(sf) = req.add_surface {
        validate_surface_geometry(&sf).map_err(ApiError::bad_request)?;
        map.surfaces.push(sf);
    }

    if let Some(override_key) = req.set_ground_floor_override {
        let trimmed = override_key.trim();
        map.ground_floor_override = (!trimmed.is_empty()).then(|| trimmed.to_string());
    }
    if let Some(tint_hex) = req.set_ground_tint_hex {
        let trimmed = tint_hex.trim();
        if trimmed.is_empty() {
            map.ground_tint_rgb = None;
        } else {
            map.ground_tint_rgb = Some(
                parse_hex_rgb(trimmed)
                    .ok_or_else(|| ApiError::bad_request("Invalid #RRGGBB hex ground tint"))?,
            );
        }
    }

    map.sync_active_floor_snapshot();
    finish_map_edit(auth_ctx, CanvasEventType::MapUpdated, map).await
}

async fn handle_edit_cell(
    auth_ctx: &AuthoringContext<'_>,
    ex: i32,
    ey: i32,
    req: &GenerateSessionMapRequest,
) -> Result<Json<GmMapUpdateRequest>, ApiError> {
    let pack_defaults = resolve_pack_defaults(Some(auth_ctx.state.campaign_pack.as_str()));
    let mut map = auth_ctx.ctx.active_map.clone().unwrap_or_else(|| {
        let p =
            SectorPreset::from_code_str(&req.preset).unwrap_or(pack_defaults.default_sector_preset);
        let (raw_w, raw_h) = req
            .scale
            .map(|s| p.resolve_scale_dimensions(s))
            .unwrap_or((req.grid_width, req.grid_height));
        build_procedural_map_request(
            &format!("map-{}", Uuid::now_v7()),
            p,
            req.title.as_deref(),
            raw_w.clamp(MIN_SECTOR_DIM, MAX_SECTOR_DIM),
            raw_h.clamp(MIN_SECTOR_DIM, MAX_SECTOR_DIM),
            req.seed.unwrap_or(42),
        )
    });
    ensure_vector_map_ready(&mut map);
    if ex < 0 || ey < 0 || ex >= map.grid_width || ey >= map.grid_height {
        return Err(ApiError::bad_request(format!(
            "Cell ({ex}, {ey}) out of grid bounds"
        )));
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
    if !auth_ctx.caller_is_gm_or_solo && !is_door_toggle {
        return Err(ApiError::forbidden(
            "Only the Game Master can paint non-door terrain props",
        ));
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
        if kind == TacticalTileKind::Floor {
            remove_prop_at_point(&mut map.props, ex as f32 + 0.5, ey as f32 + 0.5);
        } else {
            let prop_kind = match kind {
                TacticalTileKind::HalfCover => Some(PropKind::WoodCrate),
                TacticalTileKind::FullWall => Some(PropKind::StructuralPillar),
                TacticalTileKind::HazardZone => Some(PropKind::HazardSpill),
                TacticalTileKind::ElevatedPlatform => Some(PropKind::ElevatedCatwalk),
                _ => None,
            };
            if let Some(pk) = prop_kind {
                let _ = place_prop_on_map(
                    &mut map.props,
                    &map.wall_edges,
                    &occupied_m,
                    (board_w_m, board_h_m),
                    make_prop(pk, ex, ey, 0, None, seed),
                );
            }
        }
    }

    map.sync_active_floor_snapshot();
    finish_map_edit(auth_ctx, CanvasEventType::MapUpdated, map).await
}

async fn handle_continue_map(
    auth_ctx: &AuthoringContext<'_>,
    dir: satya_schema::MapContinuationDir,
    req: &GenerateSessionMapRequest,
) -> Result<Json<GmMapUpdateRequest>, ApiError> {
    if !auth_ctx.caller_is_gm_or_solo {
        return Err(ApiError::forbidden(
            "Only the Game Master can continue the tactical sector while a Human GM leads the session",
        ));
    }
    let mut base_map = auth_ctx.ctx.active_map.clone().unwrap_or_else(|| {
        if req.preset.trim().is_empty() {
            default_starter_vector_map(req.seed.unwrap_or(1337))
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
    let outcome = continue_procedural_map(&base_map, dir, req.seed)
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    finish_map_edit(auth_ctx, CanvasEventType::MapUpdated, outcome.map).await
}

async fn handle_generate_procedural_map(
    auth_ctx: &AuthoringContext<'_>,
    req: &GenerateSessionMapRequest,
) -> Result<Json<GmMapUpdateRequest>, ApiError> {
    if !auth_ctx.caller_is_gm_or_solo {
        return Err(ApiError::forbidden(
            "Only the Game Master can generate a new sector map while a Human GM leads the session",
        ));
    }
    let pack_defaults = resolve_pack_defaults(Some(auth_ctx.state.campaign_pack.as_str()));
    let preset =
        SectorPreset::from_code_str(&req.preset).unwrap_or(pack_defaults.default_sector_preset);
    let (raw_w, raw_h) = req
        .scale
        .map(|s| preset.resolve_scale_dimensions(s))
        .unwrap_or((req.grid_width, req.grid_height));
    let width = raw_w.clamp(MIN_SECTOR_DIM, MAX_SECTOR_DIM);
    let height = raw_h.clamp(MIN_SECTOR_DIM, MAX_SECTOR_DIM);
    let mut map = build_procedural_map_request_with_options(
        &format!("map-{}-{}", preset.as_str(), Uuid::now_v7()),
        preset,
        width,
        height,
        req.seed.unwrap_or(42),
        SectorGenOptions {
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
        for (idx, p) in auth_ctx.ctx.roster.iter().enumerate() {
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
            let bound_sheet = p
                .character_id
                .as_deref()
                .and_then(|cid| {
                    auth_ctx
                        .ctx
                        .session_characters
                        .iter()
                        .find(|c| c.character_id == cid)
                })
                .or_else(|| {
                    auth_ctx
                        .ctx
                        .session_characters
                        .iter()
                        .find(|c| c.owner_user_id == p.user_id)
                });
            let default_preset = if idx % 2 == 0 {
                "valkyrie_rig"
            } else {
                "recon_mk4"
            };
            let (model_preset, color_hex, portrait_url) = bound_sheet.map_or_else(
                || (default_preset.to_string(), "#38bdf8".to_string(), None),
                |sheet| sheet.resolved_miniature_spec(default_preset, "#38bdf8"),
            );
            map.token_visuals.push(TokenVisualSpec {
                entity_id: p.user_id.clone(),
                model_preset,
                color_hex,
                facing_deg: 90,
                elevation_cm: map.floor_elevation_cm(map.active_floor),
                floor_index: map.active_floor,
                stance_pose: TokenStanceKind::Standing,
                portrait_url,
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
            label: pack_defaults.hostile_token_label,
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
            stance_pose: TokenStanceKind::Standing,
            portrait_url: None,
            pos_x_cm: Some(hx_cm),
            pos_y_cm: Some(hy_cm),
        });
    } else if let Some(prev) = auth_ctx.ctx.active_map.as_ref() {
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

    let ev_type = if auth_ctx.ctx.active_map.is_some() {
        CanvasEventType::MapUpdated
    } else {
        CanvasEventType::MapGenerated
    };
    finish_map_edit(auth_ctx, ev_type, map).await
}

/// Generates a procedural `1.0m` tactical sector map or edits/toggles a wall edge, prop, or legacy cell
/// at `POST /api/sessions/:session_id/map`.
pub async fn session_generate_or_edit_map_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
    Json(req): Json<GenerateSessionMapRequest>,
) -> Result<Json<GmMapUpdateRequest>, ApiError> {
    let Some((ctx, _)) = state.auth.get_session_gm_context(&session_id).await else {
        return Err(ApiError::not_found(format!(
            "Session '{session_id}' not found"
        )));
    };
    let caller_part = ctx
        .roster
        .iter()
        .find(|p| p.user_id == user.user_id)
        .cloned()
        .ok_or_else(|| {
            ApiError::forbidden("Caller is not an active participant in this session")
        })?;

    if caller_part.role == SessionRole::Observer {
        return Err(ApiError::forbidden(
            "Observers have read-only spectatorship on the tactical map",
        ));
    }

    let caller_is_gm_or_solo = caller_has_gm_map_authority(
        &state,
        &session_id,
        &ctx.roster,
        &caller_part,
        &user.user_id,
    )
    .await;

    let auth_ctx = AuthoringContext {
        state: &state,
        session_id: &session_id,
        user: &user,
        ctx: &ctx,
        caller_part: &caller_part,
        caller_is_gm_or_solo,
    };

    if let Some(loaded_box) = req.load_map {
        return handle_load_map(&auth_ctx, loaded_box).await;
    }
    if let Some(target_floor) = req.set_active_floor {
        return handle_set_active_floor(&auth_ctx, target_floor).await;
    }
    if let Some(edge_ref) = req.edit_edge {
        return handle_edit_edge(&auth_ctx, edge_ref, &req).await;
    }
    if has_interactive_authoring_op(&req) {
        return handle_interactive_authoring(&auth_ctx, req).await;
    }
    if let (Some(ex), Some(ey)) = (req.edit_cell_x, req.edit_cell_y) {
        return handle_edit_cell(&auth_ctx, ex, ey, &req).await;
    }
    if let Some(dir) = req.continue_direction {
        return handle_continue_map(&auth_ctx, dir, &req).await;
    }
    handle_generate_procedural_map(&auth_ctx, &req).await
}
