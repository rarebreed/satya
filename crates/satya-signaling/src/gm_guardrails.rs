//! Axum HTTP handlers for per-session BYOK AI GM guardrails (`satya-signaling`).

pub use satya_ai_bridge::guardrails::*;

use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
};
use satya_session_store::UserAccount;

use crate::api_auth::{ApiError, AuthUser, CallerIdentity, SessionAccess};
use crate::state::SignalingAppState;

/// Returns current AI GM guardrails & usage counters at `GET /api/sessions/:session_id/gm-config/guardrails`.
pub async fn get_session_gm_guardrails_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Json<AiGmGuardrailsSnapshot>, ApiError> {
    let caller = CallerIdentity::Human(user);
    let _ = SessionAccess::resolve(&state, &session_id, &caller).await?;
    Ok(Json(state.ai_guardrails.get_snapshot(&session_id).await))
}

/// Updates AI GM pause switch, cooldowns, or turn/spend caps at
/// `POST /api/sessions/:session_id/gm-config/guardrails`.
pub async fn update_session_gm_guardrails_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
    Json(req): Json<UpdateAiGmGuardrailsRequest>,
) -> Result<Json<AiGmGuardrailsSnapshot>, ApiError> {
    let _user_ref: &UserAccount = &user;
    SessionAccess::require_ai_orchestrator(
        &state,
        &session_id,
        &user,
        "Only the session GM or host can update AI GM guardrails",
    )
    .await?;
    Ok(Json(
        state.ai_guardrails.update_config(&session_id, req).await,
    ))
}
