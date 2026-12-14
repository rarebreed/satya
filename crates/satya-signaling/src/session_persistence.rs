//! HTTP handlers for current session identity, saved/resumable session listing,
//! and durable session resume (`GET /api/auth/me`, `GET /api/sessions/saved`,
//! `POST /api/sessions/resume`).
//!
//! All SQLite persistence and lazy session rehydration live in
//! [`satya_session_store::session_store`].

use std::sync::Arc;
use std::time::Duration;

use axum::{Json, extract::State};
use satya_schema::{
    AuthSuccessResponse, LifecycleEventType, ResumeSessionRequest, SavedSessionsListResponse,
    SessionEnterResponse, SessionLifecycleEvent, subjects,
};

use crate::api_auth::{ApiError, AuthBearer, AuthTransport, AuthUser};
use crate::rate_limit::RateLimitBucket;
use crate::state::SignalingAppState;

/// Validates the caller's bearer token or session cookie and returns their current [`AuthSuccessResponse`] at
/// `GET /api/auth/me`.
pub async fn auth_me_handler(bearer: AuthBearer) -> Json<AuthSuccessResponse> {
    let auth_token = match bearer.transport {
        AuthTransport::Bearer => bearer.header_value,
        AuthTransport::Cookie => String::new(),
    };
    Json(AuthSuccessResponse {
        auth_token,
        user_id: bearer.user.user_id,
        username: bearer.user.username,
        display_name: bearer.user.display_name,
        account_role: bearer.user.account_role,
        plan_tier: bearer.user.plan_tier,
        email: bearer.user.email,
    })
}

/// Lists saved and resumable sessions for the authenticated user at `GET /api/sessions/saved`.
pub async fn list_saved_sessions_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthUser(user): AuthUser,
) -> Json<SavedSessionsListResponse> {
    let sessions = state.auth.list_saved_sessions_for_user(&user.user_id).await;
    Json(SavedSessionsListResponse { sessions })
}

/// Resumes a saved or active session at `POST /api/sessions/resume`.
pub async fn resume_session_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthUser(user): AuthUser,
    Json(req): Json<ResumeSessionRequest>,
) -> Result<Json<SessionEnterResponse>, ApiError> {
    let resume_limit = state
        .storage
        .config()
        .quotas
        .max_session_resumes_per_user_per_min;
    state
        .rate_limiter
        .enforce(
            RateLimitBucket::SessionResumeUser,
            &user.user_id,
            resume_limit,
            Duration::from_secs(60),
            "Session resume",
        )
        .await?;

    let (join_token, session_mode, self_participant, roster, history) = state
        .auth
        .resume_session(&user, &req)
        .await
        .map_err(|e| ApiError::forbidden(e.to_string()))?;

    if let Ok(meta) = state.storage.registry().build_metadata(
        state.next_seq(),
        subjects::SESSION_LIFECYCLE,
        1,
        &req.session_id,
        session_mode,
    ) {
        let ev = SessionLifecycleEvent {
            metadata: meta,
            lifecycle_type: LifecycleEventType::ParticipantJoined,
            actor: self_participant.clone(),
            target_participant: None,
            password_protected: true,
            roster_snapshot: roster.clone(),
            reason: Some("Participant resumed saved session".to_string()),
        };
        let _ = state.storage.log_session_lifecycle(&ev).await;
    }

    state.broadcast_roster_sync(&req.session_id, &roster).await;
    state
        .ensure_session_ai_players_loaded(&req.session_id)
        .await;

    Ok(Json(SessionEnterResponse {
        session_id: req.session_id,
        session_mode,
        join_token,
        self_participant,
        roster,
        history: Some(history),
    }))
}
