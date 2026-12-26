//! Embodied Spatial Movement & Strictly Non-GM Public Omnisearch Endpoints for AI Players:
//! - `POST /api/player-ai/sessions/:session_id/map/move`
//! - `POST /api/player-ai/sessions/:session_id/door`
//! - `GET  /api/player-ai/sessions/:session_id/lookup`
//!
//! Enforces strict self-token ownership on map movement and guarantees zero leakage of
//! `GM_ONLY` tokens, GM documents/memories, NPC secret dossiers, or faction secret agendas.

use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use satya_maps::tactical_map_ops::{ensure_vector_map_ready, toggle_door_edge};
use satya_schema::{
    CanvasEventType, EdgeSide, GmMapUpdateRequest, GmOmnisearchResponse, MoveMapTokenRequest,
    PlayerAiDoorRequest, SessionRole, WallEdgeKind,
};
use serde::{Deserialize, Serialize};

use crate::api_auth::{AiServiceAuth, ApiError, CallerIdentity};
use crate::map_handlers::{
    MapCommitContext, TokenMoveRequestContext, commit_and_broadcast_map, execute_token_move,
    filter_map_for_role,
};
use crate::omnisearch::{OmnisearchAccess, run_omnisearch};
use crate::player_ai_api::{PlayerAiContextQuery, default_ai_player_uid};
use crate::state::SignalingAppState;

/// Query parameters for `GET /api/player-ai/sessions/:session_id/lookup`.
#[derive(Debug, Clone, Deserialize)]
pub struct PlayerAiLookupQuery {
    #[serde(default = "default_ai_player_uid")]
    pub user_id: String,
    #[serde(default)]
    pub q: String,
    #[serde(default)]
    pub scope: String,
}

/// Typed response returned by `POST /api/player-ai/sessions/:session_id/door`.
#[derive(Debug, Serialize)]
pub struct PlayerAiDoorToggleResponse {
    pub status: &'static str,
    pub floor_index: i32,
    pub new_kind: WallEdgeKind,
    pub map: GmMapUpdateRequest,
}

/// Moves an AI Player's own character miniature on the active tactical map with continuous wall
/// collision validation and `Player`-filtered broadcasts (`POST /api/player-ai/sessions/:id/map/move`).
///
/// Strictly rejects removing tokens (`remove == true`) or moving another entity's token (`403 Forbidden`).
pub async fn player_ai_move_map_token_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    Query(query): Query<PlayerAiContextQuery>,
    _ai: AiServiceAuth,
    Json(req): Json<MoveMapTokenRequest>,
) -> Result<Json<GmMapUpdateRequest>, ApiError> {
    let sid = session_id.trim();
    let player_uid = query.user_id.trim();

    let (ctx, _) = state
        .auth
        .get_session_gm_context(sid)
        .await
        .ok_or_else(|| ApiError::not_found(format!("Session '{sid}' not found")))?;

    let roster_part = ctx.roster.iter().find(|p| p.user_id == player_uid).cloned();
    let ai_entry_opt = {
        let guard = state.ai_players.read().await;
        guard.get(sid).and_then(|m| m.get(player_uid).cloned())
    };
    let actor = roster_part
        .or_else(|| ai_entry_opt.map(|e| e.participant))
        .ok_or_else(|| {
            ApiError::forbidden(format!(
                "AI Player '{player_uid}' is not enrolled in session '{sid}'"
            ))
        })?;

    let owns_token = req.entity_id == player_uid
        || actor
            .character_id
            .as_deref()
            .is_some_and(|cid| cid == req.entity_id);
    if req.remove || !owns_token {
        return Err(ApiError::forbidden(
            "AI Player may only move its own character miniature",
        ));
    }

    let updated = execute_token_move(
        &state,
        TokenMoveRequestContext {
            session_id: sid,
            ctx: &ctx,
            actor: &actor,
            allow_gm_visibility: false,
            allow_cross_floor_teleport: false,
            response_role: SessionRole::Player,
        },
        req,
    )
    .await?;

    Ok(Json(updated))
}

/// Toggles an unlocked door (`DoorClosed` <-> `DoorOpen`) within `2.0m` (`200cm`) of an AI Player's
/// current token position on the same floor (`POST /api/player-ai/sessions/:session_id/door`).
pub async fn player_ai_session_door_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    _ai: AiServiceAuth,
    Json(req): Json<PlayerAiDoorRequest>,
) -> Result<Json<PlayerAiDoorToggleResponse>, ApiError> {
    let sid = session_id.trim();
    state.ensure_session_ai_players_loaded(sid).await;
    let (ctx, _) = state
        .auth
        .get_session_gm_context(sid)
        .await
        .ok_or_else(|| ApiError::not_found(format!("Session '{sid}' not found")))?;

    let uid = req.user_id.trim();
    let actor = state
        .ai_players
        .read()
        .await
        .get(sid)
        .and_then(|m| m.get(uid))
        .map(|e| e.participant.clone())
        .or_else(|| ctx.roster.iter().find(|p| p.user_id == uid).cloned())
        .ok_or_else(|| {
            ApiError::forbidden(format!(
                "AI Player '{uid}' is not a participant in session '{sid}'"
            ))
        })?;

    let mut map = ctx
        .active_map
        .ok_or_else(|| ApiError::conflict("No active tactical map in this session"))?;
    ensure_vector_map_ready(&mut map);

    let tok = map
        .tokens
        .iter()
        .find(|t| t.entity_id == uid)
        .or_else(|| {
            actor
                .character_id
                .as_deref()
                .and_then(|cid| map.tokens.iter().find(|t| t.entity_id == cid))
        })
        .cloned()
        .ok_or_else(|| {
            ApiError::not_found(format!(
                "Token for '{uid}' is not placed on the tactical map"
            ))
        })?;

    let tok_floor = map.token_floor(&tok.entity_id);
    let (tx_cm, ty_cm) = map.token_pos_cm(&tok);
    let cell_cm = map.cell_size_cm.max(25);
    let (ex_cm, ey_cm) = match req.side {
        EdgeSide::North => (
            (req.cell_x * cell_cm + cell_cm / 2) as f32,
            (req.cell_y * cell_cm) as f32,
        ),
        EdgeSide::West => (
            (req.cell_x * cell_cm) as f32,
            (req.cell_y * cell_cm + cell_cm / 2) as f32,
        ),
    };
    if (ex_cm - tx_cm as f32).hypot(ey_cm - ty_cm as f32) > 200.0 {
        return Err(ApiError::bad_request(
            "Target door edge is farther than 2.0m (200cm) from AI Player token",
        ));
    }

    let toggled_kind = toggle_door_edge(&mut map, tok_floor, req.cell_x, req.cell_y, req.side)
        .map_err(ApiError::bad_request)?;

    commit_and_broadcast_map(
        &state,
        &MapCommitContext {
            session_id: sid,
            session_mode: ctx.session_mode,
            roster: &ctx.roster,
            actor: &actor,
            canvas_event_type: CanvasEventType::MapUpdated,
            include_storage_log: true,
        },
        &map,
    )
    .await?;

    Ok(Json(PlayerAiDoorToggleResponse {
        status: "toggled",
        floor_index: tok_floor,
        new_kind: toggled_kind,
        map: filter_map_for_role(&map, SessionRole::Player),
    }))
}

/// Strictly non-GM omnisearch endpoint for AI Players (`GET /api/player-ai/sessions/:id/lookup`).
///
/// Searches public Satya rules chapters, redacted session/starter NPC summaries, and public
/// faction rumors/Operational Heat. Never reads `GmDocument`, `GmMemory`, or `is_gm = true` lore.
pub async fn player_ai_public_lookup_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    Query(query): Query<PlayerAiLookupQuery>,
    _ai: AiServiceAuth,
) -> Result<Json<GmOmnisearchResponse>, ApiError> {
    let sid = session_id.trim();
    if state.auth.get_session_gm_context(sid).await.is_none() {
        return Err(ApiError::not_found(format!("Session '{sid}' not found")));
    }
    let resp = run_omnisearch(
        &state,
        sid,
        &CallerIdentity::AiService,
        OmnisearchAccess::player(),
        &query.q,
        &query.scope,
    )
    .await?;
    Ok(Json(resp))
}
