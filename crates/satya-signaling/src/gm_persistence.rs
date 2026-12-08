//! HTTP handlers for Persistent GM Memory Notes, Document Persistence Toggles,
//! Satya Count-Up Tick Combat Tracker, and Unified Omnisearch Lookup
//! (`GET /api/sessions/:session_id/lookup`).
//!
//! All SQLite persistence lives in [`satya_session_store::gm_vault`] and unified
//! 8-source search orchestration lives in [`crate::omnisearch`].

use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use satya_schema::{
    CombatTrackerState, GmDocumentRecord, GmMemoryNoteRecord, GmOmnisearchResponse,
    SessionGmMemoriesResponse, ToggleGmDocumentPersistenceRequest, UpdateCombatTrackerRequest,
    UpsertGmMemoryRequest,
};
use satya_session_store::AuthAndSessionManager;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::api_auth::{ApiError, AuthUser, CallerIdentity, SessionAccess, SpoilerShieldQuery};
use crate::map_handlers::broadcast_role_filtered_map;
use crate::omnisearch::{OmnisearchAccess, run_omnisearch};
use crate::state::SignalingAppState;

/// Toggles `is_persistent` on a `GM_ONLY` document at `POST /api/sessions/:session_id/docs/:doc_id/persist`.
pub async fn toggle_session_gm_doc_persistence_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path((session_id, doc_id)): Path<(String, String)>,
    AuthUser(user): AuthUser,
    Json(req): Json<ToggleGmDocumentPersistenceRequest>,
) -> Result<Json<GmDocumentRecord>, ApiError> {
    let (updated_doc, delivery_ids) = state
        .auth
        .toggle_session_gm_document_persistence(
            &session_id,
            &user.user_id,
            &doc_id,
            req.is_persistent,
            req.campaign_tag,
        )
        .await
        .map_err(|e| ApiError::forbidden(e.to_string()))?;

    state
        .send_packet_to_users(
            &session_id,
            &delivery_ids,
            &satya_schema::ServerWsPacket::GmDocumentAdded {
                document: Box::new(updated_doc.clone()),
            },
        )
        .await;

    Ok(Json(updated_doc))
}

/// Lists persistent & session GM memory notes at `GET /api/sessions/:session_id/memories`
/// (and `/api/gm/sessions/:session_id/memories`).
pub async fn list_session_gm_memories_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    Query(shield): Query<SpoilerShieldQuery>,
    caller: CallerIdentity,
) -> Result<Json<SessionGmMemoriesResponse>, ApiError> {
    let uid = caller.human().map(|u| u.user_id.as_str());
    let (campaign_tag, mut memories) = state
        .auth
        .list_session_gm_memories(&session_id, uid, caller.is_ai_service())
        .await
        .map_err(|e| ApiError::forbidden(e.to_string()))?;

    if !caller.is_ai_service() && shield.spoiler_shield {
        let can_see = SessionAccess::resolve(&state, &session_id, &caller)
            .await
            .map(|a| a.can_view_gm_secrets(true))
            .unwrap_or(false);
        if !can_see {
            memories.clear();
        }
    }

    Ok(Json(SessionGmMemoriesResponse {
        session_id,
        campaign_tag,
        memories,
    }))
}

/// Upserts a persistent or session GM memory note at `POST /api/sessions/:session_id/memories`
/// (and `/api/gm/sessions/:session_id/memories`).
pub async fn upsert_session_gm_memory_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    caller: CallerIdentity,
    Json(req): Json<UpsertGmMemoryRequest>,
) -> Result<Json<GmMemoryNoteRecord>, ApiError> {
    let (author_id, author_name) = match caller.human() {
        Some(u) => (u.user_id.clone(), u.display_name.clone()),
        None => (format!("ai-gm-{session_id}"), "Satya AI GM".to_string()),
    };
    let record = state
        .auth
        .upsert_session_gm_memory(
            &session_id,
            &author_id,
            &author_name,
            caller.is_ai_service(),
            req,
        )
        .await
        .map_err(|e| ApiError::bad_request(e.to_string()))?;

    Ok(Json(record))
}

/// Toggles `is_persistent` on a GM memory note at
/// `POST /api/sessions/:session_id/memories/:memory_id/persist`.
pub async fn toggle_session_gm_memory_persistence_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path((session_id, memory_id)): Path<(String, String)>,
    caller: CallerIdentity,
    Json(req): Json<ToggleGmDocumentPersistenceRequest>,
) -> Result<Json<GmMemoryNoteRecord>, ApiError> {
    let uid = caller.human().map(|u| u.user_id.as_str());
    let record = state
        .auth
        .toggle_session_gm_memory_persistence(
            &session_id,
            uid,
            caller.is_ai_service(),
            &memory_id,
            req.is_persistent,
            req.campaign_tag,
        )
        .await
        .map_err(|e| ApiError::forbidden(e.to_string()))?;

    Ok(Json(record))
}

/// Deletes a GM memory note at `DELETE /api/sessions/:session_id/memories/:memory_id`.
pub async fn delete_session_gm_memory_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path((session_id, memory_id)): Path<(String, String)>,
    caller: CallerIdentity,
) -> Result<Json<Value>, ApiError> {
    let uid = caller.human().map(|u| u.user_id.as_str());
    let deleted = state
        .auth
        .delete_session_gm_memory(&session_id, uid, caller.is_ai_service(), &memory_id)
        .await
        .map_err(|e| ApiError::forbidden(e.to_string()))?;

    Ok(Json(json!({
        "status": "ok",
        "memory_id": memory_id,
        "deleted": deleted,
    })))
}

/// Returns the authoritative Satya Count-Up Tick Combat Tracker state at
/// `GET /api/sessions/:session_id/combat` (and `/api/gm/sessions/:session_id/combat`).
pub async fn get_session_combat_tracker_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    Query(shield): Query<SpoilerShieldQuery>,
    caller: CallerIdentity,
) -> Result<Json<CombatTrackerState>, ApiError> {
    let access = SessionAccess::resolve(&state, &session_id, &caller).await?;
    let can_see_gm = access.can_view_gm_secrets(shield.spoiler_shield);

    let tracker = state
        .auth
        .get_session_combat_tracker(&session_id)
        .await
        .ok_or_else(|| ApiError::not_found(format!("Session '{session_id}' not found")))?;
    let active_map = state
        .auth
        .get_session_gm_context(&session_id)
        .await
        .and_then(|(ctx, _)| ctx.active_map);

    Ok(Json(
        AuthAndSessionManager::filter_combat_tracker_for_viewer(
            &tracker,
            active_map.as_ref(),
            can_see_gm,
        ),
    ))
}

/// Advances or updates the authoritative Satya Count-Up Tick Combat Tracker at
/// `POST /api/sessions/:session_id/combat` (and `/api/gm/sessions/:session_id/combat`).
pub async fn update_session_combat_tracker_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    caller: CallerIdentity,
    Json(req): Json<UpdateCombatTrackerRequest>,
) -> Result<Json<CombatTrackerState>, ApiError> {
    let access = SessionAccess::resolve(&state, &session_id, &caller).await?;
    let can_manage = access.can_manage_gm_table;
    let can_see_gm = access.can_view_gm_secrets(false);

    let is_self_condition_sync = !caller.is_ai_service()
        && caller.human().is_some_and(|user| {
            req.entity_id.as_deref() == Some(user.user_id.as_str())
                && (req.fatigue_level.is_some() || req.wound_shock.is_some())
                && req.tick_delta.is_none()
                && req.combat_active.is_none()
                && req.active_stance.is_none()
                && req.next_action_tick.is_none()
                && req.grid_x.is_none()
                && req.grid_y.is_none()
                && req.zone_label.is_none()
        });
    let caller_is_player = is_self_condition_sync
        && access
            .caller_participant
            .as_ref()
            .is_some_and(|p| p.role.is_player_actor());

    if !can_manage && !caller_is_player {
        return Err(ApiError::forbidden(
            "Only the Game Master can update the Combat Tracker",
        ));
    }

    let tracker = state
        .auth
        .update_session_combat_tracker(&session_id, req)
        .await
        .map_err(|e| ApiError::bad_request(e.to_string()))?;

    let ctx_opt = state.auth.get_session_gm_context(&session_id).await;
    let active_map = ctx_opt
        .as_ref()
        .and_then(|(ctx, _)| ctx.active_map.as_ref());
    if can_see_gm
        && let Some((ctx, _)) = ctx_opt.as_ref()
        && let Some(map) = ctx.active_map.as_ref()
    {
        broadcast_role_filtered_map(&state, &session_id, &ctx.roster, map).await;
    }

    Ok(Json(
        AuthAndSessionManager::filter_combat_tracker_for_viewer(&tracker, active_map, can_see_gm),
    ))
}

/// Query parameters for `GET /api/sessions/:session_id/lookup` (and `/api/gm/sessions/:session_id/lookup`).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct GmLookupQueryParams {
    #[serde(default)]
    pub q: String,
    #[serde(default)]
    pub scope: String,
    #[serde(default)]
    pub spoiler_shield: bool,
}

/// Unified GM Omnisearch handler (`GET /api/sessions/:session_id/lookup?q=...&scope=...`)
/// for both Human GM UI lookup and AI GM RAG/MCP tools.
pub async fn gm_omnisearch_lookup_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    Query(params): Query<GmLookupQueryParams>,
    caller: CallerIdentity,
) -> Result<Json<GmOmnisearchResponse>, ApiError> {
    let access = SessionAccess::resolve(&state, &session_id, &caller).await?;
    let omni_access = OmnisearchAccess::from_session_access(&access, params.spoiler_shield);
    let resp = run_omnisearch(
        &state,
        &session_id,
        &caller,
        omni_access,
        &params.q,
        &params.scope,
    )
    .await?;
    Ok(Json(resp))
}
