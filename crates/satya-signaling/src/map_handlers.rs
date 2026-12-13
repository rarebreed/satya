//! Tactical `1.0m` Map Generation, Token Movement, Wall-Collision Validation, and `GM_ONLY`
//! Visibility Filtering (`GET/POST /api/sessions/:session_id/map`, `POST /api/sessions/:session_id/map/move`).

pub use crate::map_authoring_handlers::*;

use std::collections::HashSet;
use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use satya_maps::map_narrative_manifest::evaluate_passive_movement_perceptions;
use satya_maps::tactical_map::build_procedural_map_request;
use satya_maps::tactical_map_geom::resolve_token_destination_cm;
pub(crate) use satya_maps::tactical_map_ops::{
    ensure_vector_map_ready, find_target_floor_portal_center_cm, is_near_vertical_portal,
};
use satya_schema::{
    CanvasEventType, ChannelContext, CharacterSheetRecord, ChatMessageEvent, GmContextResponse,
    GmMapUpdateRequest, MessageVisibility, MoveMapTokenRequest, Participant, ParticipantKind,
    ServerWsPacket, SessionMode, SessionRole, TabletopCanvasEvent, TokenPlacement, TokenStanceKind,
    TokenVisualSpec, UpdateCombatTrackerRequest, sanitize_portrait_url, subjects,
};
use uuid::Uuid;

use crate::api_auth::{ApiError, AuthUser, CallerIdentity, SpoilerShieldQuery};
use crate::state::SignalingAppState;

/// Returns `true` when `role` is authorized to view `MessageVisibility::GmOnly` map tokens.
#[must_use]
pub fn can_role_see_gm_only_tokens(role: SessionRole) -> bool {
    role.is_gm_or_co_gm()
}

/// Filters `MessageVisibility::GmOnly` tokens (and their `token_visuals`), `GM_ONLY` surveillance nodes,
/// and GM-private `notes` from `map` when `role` is a non-GM player or observer.
#[must_use]
pub fn filter_map_for_role(map: &GmMapUpdateRequest, role: SessionRole) -> GmMapUpdateRequest {
    map.filtered_for_role(role)
}

/// Borrowed session snapshot passed to [`dispatch_passive_movement_whispers`].
pub struct PassiveWhisperContext<'a> {
    pub roster: &'a [Participant],
    pub session_characters: &'a [CharacterSheetRecord],
    pub session_mode: SessionMode,
    pub ai_gm_participant: Option<&'a Participant>,
}

/// Evaluates `satya-maps` passive movement perception checks (`SIG`/`HEA`/`OLF`/`ITU`) triggered by
/// moving `moved_entity_id` and records/delivers private whispers strictly to each observing player
/// (plus any Human GM/Host, never leaking to Observers or uninvolved peers).
pub async fn dispatch_passive_movement_whispers(
    state: &SignalingAppState,
    session_id: &str,
    moved_entity_id: &str,
    map: &GmMapUpdateRequest,
    ctx: &PassiveWhisperContext<'_>,
) {
    let whispers =
        evaluate_passive_movement_perceptions(map, moved_entity_id, ctx.session_characters, &[]);
    if whispers.is_empty() {
        return;
    }
    let default_cfg = &state.storage.config().ai_gm;
    let sender = ctx.ai_gm_participant.cloned().unwrap_or_else(|| {
        Participant::ai_gm(
            session_id,
            &format!(
                "{}/{}",
                default_cfg.default_provider, default_cfg.reasoning_model
            ),
            &default_cfg.persona_id,
        )
    });

    for w in whispers {
        let Some(target) = ctx.roster.iter().find(|p| {
            p.user_id == w.observer_id || p.character_id.as_deref() == Some(w.observer_id.as_str())
        }) else {
            continue;
        };
        if matches!(target.role, SessionRole::Observer | SessionRole::AiGm) {
            continue;
        }
        let mut recipient_ids = vec![target.user_id.clone()];
        for p in ctx.roster {
            if p.role.is_human_gm_or_co_gm() && !recipient_ids.contains(&p.user_id) {
                recipient_ids.push(p.user_id.clone());
            }
        }
        let (recipients, delivery_ids) = SignalingAppState::resolve_message_targets(
            &sender,
            MessageVisibility::Private,
            &recipient_ids,
            ctx.roster,
        );
        let Ok(meta) = state.storage.registry().build_metadata(
            state.next_seq(),
            subjects::CHAT_MESSAGE,
            1,
            session_id,
            ctx.session_mode,
        ) else {
            continue;
        };
        let body = format!("[Passive {}] {}", w.characteristic_code, w.whisper_text);
        let chat_event = ChatMessageEvent {
            metadata: meta,
            message_id: Uuid::now_v7().to_string(),
            sender: sender.clone(),
            visibility: MessageVisibility::Private,
            recipients,
            channel_context: ChannelContext::GmNarration,
            reply_to_message_id: None,
            char_count: body.chars().count() as i32,
            word_count: body.split_whitespace().count() as i32,
            body,
            composition_time_ms: 0,
            is_edited: false,
        };
        state
            .publish_chat_message(session_id, &chat_event, &delivery_ids)
            .await;
    }
}

/// Broadcasts `ServerWsPacket::MapUpdated` to connected sockets in `session_id`, delivering the full
/// map to `GM` / `Host` / `AiGm` sockets and stripping `MessageVisibility::GmOnly` tokens for `Player` / `Observer` sockets.
pub async fn broadcast_role_filtered_map(
    state: &SignalingAppState,
    session_id: &str,
    roster: &[Participant],
    map: &GmMapUpdateRequest,
) {
    let gm_ids: HashSet<String> = roster
        .iter()
        .filter(|p| can_role_see_gm_only_tokens(p.role))
        .map(|p| p.user_id.clone())
        .collect();

    let connected_ids: Vec<String> = {
        let guard = state.active_sockets.read().await;
        guard
            .get(session_id)
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default()
    };
    if connected_ids.is_empty() {
        return;
    }

    let (gm_targets, player_targets): (Vec<String>, Vec<String>) = connected_ids
        .into_iter()
        .partition(|uid| gm_ids.contains(uid));

    if !gm_targets.is_empty() {
        state
            .send_packet_to_users(
                session_id,
                &gm_targets,
                &ServerWsPacket::MapUpdated {
                    map: Box::new(map.clone()),
                },
            )
            .await;
    }

    if !player_targets.is_empty() {
        let public_map = filter_map_for_role(map, SessionRole::Player);
        state
            .send_packet_to_users(
                session_id,
                &player_targets,
                &ServerWsPacket::MapUpdated {
                    map: Box::new(public_map),
                },
            )
            .await;
    }
}

pub(crate) async fn log_map_canvas_event(
    state: &SignalingAppState,
    session_id: &str,
    session_mode: SessionMode,
    canvas_event_type: CanvasEventType,
    actor: &Participant,
    map: &GmMapUpdateRequest,
) {
    if let Ok(canvas_meta) = state.storage.registry().build_metadata(
        state.next_seq(),
        subjects::TABLETOP_CANVAS,
        1,
        session_id,
        session_mode,
    ) {
        let ev = TabletopCanvasEvent {
            metadata: canvas_meta,
            canvas_event_type,
            actor: actor.clone(),
            map_id: Some(map.map_id.clone()),
            map_title: Some(map.title.clone()),
            image_url: Some(map.image_url.clone()),
            grid_width: Some(map.grid_width),
            grid_height: Some(map.grid_height),
            token_placements: map.tokens.clone(),
            wgpu_dice_roll: None,
            terrain_notes: map.notes.clone(),
        };
        let _ = state.storage.log_tabletop_canvas(&ev).await;
    }
}

/// Borrowed parameters for [`commit_and_broadcast_map`].
pub(crate) struct MapCommitContext<'a> {
    pub session_id: &'a str,
    pub session_mode: SessionMode,
    pub roster: &'a [Participant],
    pub actor: &'a Participant,
    pub canvas_event_type: CanvasEventType,
    pub include_storage_log: bool,
}

/// Shared persistence, optional `tabletop-canvas` Iggy WAL logging, and role-filtered WebSocket
/// broadcast helper used by map authoring, token movement, and AI spatial endpoints.
pub(crate) async fn commit_and_broadcast_map(
    state: &SignalingAppState,
    commit_ctx: &MapCommitContext<'_>,
    map: &GmMapUpdateRequest,
) -> Result<(), ApiError> {
    let _ = state
        .auth
        .set_session_active_map(commit_ctx.session_id, map.clone())
        .await;
    if commit_ctx.include_storage_log {
        log_map_canvas_event(
            state,
            commit_ctx.session_id,
            commit_ctx.session_mode,
            commit_ctx.canvas_event_type,
            commit_ctx.actor,
            map,
        )
        .await;
    }
    broadcast_role_filtered_map(state, commit_ctx.session_id, commit_ctx.roster, map).await;
    Ok(())
}

/// Resolves whether a human roster member holds table-level GM/Solo-host authority on the map.
pub(crate) async fn caller_has_gm_map_authority(
    state: &SignalingAppState,
    session_id: &str,
    roster: &[Participant],
    caller_part: &Participant,
    user_id: &str,
) -> bool {
    if caller_part.role.is_human_gm_or_co_gm() {
        return true;
    }
    let has_human_gm = roster.iter().any(|p| {
        p.participant_kind == ParticipantKind::Human
            && matches!(p.role, SessionRole::Gm | SessionRole::Host)
    });
    let human_player_count = roster
        .iter()
        .filter(|p| p.participant_kind == ParticipantKind::Human && p.role == SessionRole::Player)
        .count();
    let is_session_host = state.auth.is_session_host(session_id, user_id).await;
    !has_human_gm
        && caller_part.role == SessionRole::Player
        && is_session_host
        && human_player_count == 1
}

/// Returns the active role-filtered tactical map at `GET /api/sessions/:session_id/map`.
pub async fn get_session_map_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    Query(shield): Query<SpoilerShieldQuery>,
    caller: CallerIdentity,
) -> Result<Json<GmMapUpdateRequest>, ApiError> {
    let Some((ctx, _)) = state.auth.get_session_gm_context(&session_id).await else {
        return Err(ApiError::not_found(format!(
            "Session '{session_id}' not found"
        )));
    };

    let caller_role = match caller {
        CallerIdentity::AiService => SessionRole::AiGm,
        CallerIdentity::Human(user) => {
            let p = ctx
                .roster
                .iter()
                .find(|p| p.user_id == user.user_id)
                .ok_or_else(|| {
                    ApiError::forbidden("Caller is not an active participant in this session")
                })?;
            if p.role == SessionRole::SoloGm && shield.spoiler_shield {
                SessionRole::Player
            } else {
                p.role
            }
        }
    };

    let active_map = ctx
        .active_map
        .ok_or_else(|| ApiError::not_found("No active tactical map in session"))?;

    Ok(Json(filter_map_for_role(&active_map, caller_role)))
}

/// Actor metadata passed into [`execute_token_move`].
pub(crate) struct TokenMoveRequestContext<'a> {
    pub session_id: &'a str,
    pub ctx: &'a GmContextResponse,
    pub actor: &'a Participant,
    pub allow_gm_visibility: bool,
    pub allow_cross_floor_teleport: bool,
    pub response_role: SessionRole,
}

/// Validates and applies a [`MoveMapTokenRequest`] (including vertical portals, wall collisions,
/// `TokenVisualSpec`, combat-tracker sync, persistence, broadcast, and passive perception whispers).
pub(crate) async fn execute_token_move(
    state: &SignalingAppState,
    move_ctx: TokenMoveRequestContext<'_>,
    req: MoveMapTokenRequest,
) -> Result<GmMapUpdateRequest, ApiError> {
    let mut map = move_ctx.ctx.active_map.clone().unwrap_or_else(|| {
        build_procedural_map_request(
            &format!("map-{}", Uuid::now_v7()),
            crate::campaign_lore::resolve_pack_defaults(Some(state.campaign_pack.as_str()))
                .default_sector_preset,
            None,
            20,
            14,
            42,
        )
    });
    ensure_vector_map_ready(&mut map);

    if req.remove {
        map.tokens.retain(|t| t.entity_id != req.entity_id);
        map.token_visuals.retain(|v| v.entity_id != req.entity_id);
    } else {
        let (req_x_cm, req_y_cm) = req.target_cm(map.cell_size_cm);
        let (board_w_cm, board_h_cm) = map.board_size_cm();
        let (board_w_m, board_h_m) = map.board_size_m();
        if req_x_cm < 0 || req_y_cm < 0 || req_x_cm >= board_w_cm || req_y_cm >= board_h_cm {
            return Err(ApiError::bad_request(format!(
                "Destination ({req_x_cm}cm, {req_y_cm}cm) is outside the {board_w_m:.1}m x {board_h_m:.1}m tactical map"
            )));
        }
        if let Some(tf) = req.to_floor
            && !map.has_floor(tf)
        {
            return Err(ApiError::bad_request(format!(
                "Floor {tf} does not exist on active map"
            )));
        }

        let existing_pos = map
            .tokens
            .iter()
            .find(|t| t.entity_id == req.entity_id)
            .map(|t| map.token_pos_cm(t));
        let target_floor = if existing_pos.is_some() {
            req.to_floor
                .unwrap_or_else(|| map.token_floor(&req.entity_id))
        } else {
            req.to_floor.unwrap_or(map.active_floor)
        };
        let current_floor = if existing_pos.is_some() {
            map.token_floor(&req.entity_id)
        } else {
            target_floor
        };

        let (final_x_cm, final_y_cm) =
            if target_floor == map.active_floor && target_floor == current_floor {
                resolve_token_destination_cm(&map, &req.entity_id, req_x_cm, req_y_cm)
            } else {
                let mut floor_view = map.clone();
                floor_view.switch_active_floor(target_floor);
                if target_floor != current_floor
                    && let Some((px_cm, py_cm)) =
                        find_target_floor_portal_center_cm(&map, target_floor, (req_x_cm, req_y_cm))
                {
                    let f_cell = floor_view.cell_size_cm.max(25);
                    if let Some(tok) = floor_view
                        .tokens
                        .iter_mut()
                        .find(|t| t.entity_id == req.entity_id)
                    {
                        tok.x = (px_cm / f_cell).clamp(0, (floor_view.grid_width - 1).max(0));
                        tok.y = (py_cm / f_cell).clamp(0, (floor_view.grid_height - 1).max(0));
                    }
                    floor_view.set_token_pos_cm(&req.entity_id, px_cm, py_cm);
                }
                resolve_token_destination_cm(&floor_view, &req.entity_id, req_x_cm, req_y_cm)
            }
            .map_err(|e| ApiError::bad_request(e.to_string()))?;

        if target_floor != current_floor
            && !move_ctx.allow_cross_floor_teleport
            && !is_near_vertical_portal(
                &map,
                current_floor,
                target_floor,
                existing_pos,
                (final_x_cm, final_y_cm),
            )
        {
            return Err(ApiError::bad_request(format!(
                "Cross-floor movement ({current_floor} -> {target_floor}) requires proximity within 2.5m of a stairwell, elevator, ladder, or escalator"
            )));
        }

        let cell_cm = map.cell_size_cm.max(25);
        let final_gx = (final_x_cm / cell_cm).clamp(0, (map.grid_width - 1).max(0));
        let final_gy = (final_y_cm / cell_cm).clamp(0, (map.grid_height - 1).max(0));

        let eff_vis = if move_ctx.allow_gm_visibility {
            req.visibility.unwrap_or(MessageVisibility::Public)
        } else {
            MessageVisibility::Public
        };

        let mut auto_facing = req.facing_deg;
        if let Some((prev_x_cm, prev_y_cm)) = existing_pos {
            if auto_facing.is_none() && (prev_x_cm != final_x_cm || prev_y_cm != final_y_cm) {
                let dx = (final_x_cm - prev_x_cm) as f32;
                let dy = (final_y_cm - prev_y_cm) as f32;
                auto_facing = Some(((dx.atan2(-dy).to_degrees().round() as i32) + 360) % 360);
            }
            if let Some(tok) = map.tokens.iter_mut().find(|t| t.entity_id == req.entity_id) {
                tok.x = final_gx;
                tok.y = final_gy;
                if let Some(lbl) = req
                    .label
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    tok.label = lbl.to_string();
                }
                if !move_ctx.allow_gm_visibility || req.visibility.is_some() {
                    tok.visibility = eff_vis;
                }
            }
        } else {
            let lbl = req
                .label
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| {
                    if req.entity_id == move_ctx.actor.user_id {
                        move_ctx.actor.display_name.as_str()
                    } else {
                        req.entity_id.as_str()
                    }
                })
                .to_string();
            map.tokens.push(TokenPlacement {
                entity_id: req.entity_id.clone(),
                label: lbl,
                x: final_gx,
                y: final_gy,
                visibility: eff_vis,
            });
        }

        let target_elev_cm = map.floor_elevation_cm(target_floor);
        if let Some(vis_spec) = map
            .token_visuals
            .iter_mut()
            .find(|v| v.entity_id == req.entity_id)
        {
            vis_spec.pos_x_cm = Some(final_x_cm);
            vis_spec.pos_y_cm = Some(final_y_cm);
            if req.to_floor.is_some() {
                vis_spec.floor_index = target_floor;
                vis_spec.elevation_cm = target_elev_cm;
            }
            if let Some(f) = auto_facing {
                vis_spec.facing_deg = f.rem_euclid(360);
            }
            if let Some(mp) = req
                .model_preset
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                vis_spec.model_preset = mp.to_string();
            }
            if let Some(ch) = req
                .color_hex
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                vis_spec.color_hex = ch.to_string();
            }
            if let Some(sp) = req.stance_pose {
                vis_spec.stance_pose = sp;
            }
            if let Some(raw_url) = req.portrait_url.as_deref() {
                vis_spec.portrait_url = if raw_url.trim().is_empty() {
                    None
                } else {
                    sanitize_portrait_url(raw_url)
                };
            }
        } else {
            map.token_visuals.push(TokenVisualSpec {
                entity_id: req.entity_id.clone(),
                model_preset: req
                    .model_preset
                    .unwrap_or_else(|| "valkyrie_rig".to_string()),
                color_hex: req.color_hex.unwrap_or_else(|| "#38bdf8".to_string()),
                facing_deg: auto_facing.unwrap_or(90).rem_euclid(360),
                elevation_cm: target_elev_cm,
                floor_index: target_floor,
                stance_pose: req.stance_pose.unwrap_or(TokenStanceKind::Standing),
                portrait_url: req.portrait_url.as_deref().and_then(sanitize_portrait_url),
                pos_x_cm: Some(final_x_cm),
                pos_y_cm: Some(final_y_cm),
            });
        }

        if move_ctx
            .ctx
            .combat_tracker
            .as_ref()
            .is_some_and(|ct| ct.combatants.iter().any(|c| c.entity_id == req.entity_id))
        {
            let _ = state
                .auth
                .update_session_combat_tracker(
                    move_ctx.session_id,
                    UpdateCombatTrackerRequest {
                        tick_delta: None,
                        combat_active: None,
                        entity_id: Some(req.entity_id.clone()),
                        active_stance: None,
                        next_action_tick: None,
                        fatigue_level: None,
                        wound_shock: None,
                        grid_x: Some(final_gx),
                        grid_y: Some(final_gy),
                        zone_label: None,
                    },
                )
                .await;
        }
    }

    commit_and_broadcast_map(
        state,
        &MapCommitContext {
            session_id: move_ctx.session_id,
            session_mode: move_ctx.ctx.session_mode,
            roster: &move_ctx.ctx.roster,
            actor: move_ctx.actor,
            canvas_event_type: CanvasEventType::TokenMoved,
            include_storage_log: true,
        },
        &map,
    )
    .await?;

    if !req.remove {
        dispatch_passive_movement_whispers(
            state,
            move_ctx.session_id,
            &req.entity_id,
            &map,
            &PassiveWhisperContext {
                roster: &move_ctx.ctx.roster,
                session_characters: &move_ctx.ctx.session_characters,
                session_mode: move_ctx.ctx.session_mode,
                ai_gm_participant: move_ctx.ctx.ai_gm_participant.as_ref(),
            },
        )
        .await;
    }

    Ok(filter_map_for_role(&map, move_ctx.response_role))
}

/// Moves, spawns, recolors, or removes a miniature token at `POST /api/sessions/:session_id/map/move`,
/// enforcing grid bounds, wall/closed-door occupancy rules, and player vs. GM token ownership.
pub async fn session_move_map_token_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
    Json(req): Json<MoveMapTokenRequest>,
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
            "Observers are in read-only spectator mode and cannot move tokens",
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
    let owns_token = req.entity_id == user.user_id
        || caller_part
            .character_id
            .as_deref()
            .is_some_and(|cid| cid == req.entity_id);

    if !caller_is_gm_or_solo && !owns_token {
        return Err(ApiError::forbidden(
            "Players may only move their own character miniature while a Human GM leads the session",
        ));
    }
    if req.remove && !caller_is_gm_or_solo {
        return Err(ApiError::forbidden(
            "Only the Game Master can remove miniatures from the map",
        ));
    }

    let updated = execute_token_move(
        &state,
        TokenMoveRequestContext {
            session_id: &session_id,
            ctx: &ctx,
            actor: &caller_part,
            allow_gm_visibility: can_role_see_gm_only_tokens(caller_part.role),
            allow_cross_floor_teleport: caller_part.role.is_human_gm_or_co_gm(),
            response_role: caller_part.role,
        },
        req,
    )
    .await?;

    Ok(Json(updated))
}
