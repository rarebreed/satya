//! Dynamic WebRTC ICE (`STUN` / `TURN`) HTTP endpoint shim (`satya-signaling`).

pub use satya_cloud_integrations::ice::*;

use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
};
use satya_schema::SessionIceServersResponse;

use crate::api_auth::{ApiError, AuthUser, CallerIdentity, SessionAccess};
use crate::state::SignalingAppState;

/// Resolves the effective STUN/TURN ICE configuration for `session_id`, honoring `allow_turn`.
pub async fn resolve_session_ice_servers_with_policy(
    state: &SignalingAppState,
    session_id: &str,
    allow_turn: bool,
) -> SessionIceServersResponse {
    resolve_ice_servers_with_policy(state.ai_client.inner(), session_id, allow_turn).await
}

/// Resolves the effective STUN/TURN ICE configuration for `session_id` without tier gating.
pub async fn resolve_session_ice_servers(
    state: &SignalingAppState,
    session_id: &str,
) -> SessionIceServersResponse {
    resolve_session_ice_servers_with_policy(state, session_id, true).await
}

pub async fn get_session_ice_servers_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Json<SessionIceServersResponse>, ApiError> {
    let caller = CallerIdentity::Human(user.clone());
    let _ = SessionAccess::resolve(&state, &session_id, &caller).await?;
    let owner_opt = match state
        .auth
        .get_saved_session_owner_user_id(&session_id)
        .await
    {
        Some(owner_id) if owner_id != user.user_id => state.auth.get_user_by_id(&owner_id).await,
        _ => None,
    };
    let effective_owner = owner_opt.as_ref().unwrap_or(&user);
    let allow_turn = state
        .auth
        .is_turn_relay_allowed_for_user(effective_owner)
        .await;
    Ok(Json(
        resolve_session_ice_servers_with_policy(&state, &session_id, allow_turn).await,
    ))
}
