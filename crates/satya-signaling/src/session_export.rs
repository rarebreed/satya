//! HTTP handlers for Session Transcript Export (`.md` / `.json`) and Portable
//! `.satyasession` Snapshot Export/Import (`GET /api/sessions/:id/transcript`,
//! `GET /api/sessions/:id/export`, `POST /api/sessions/import`).
//!
//! All Axum-free export formatting, snapshot packaging, and SQLite import persistence live
//! in [`satya_session_store::session_export`].

use std::sync::Arc;
use std::time::Duration;

use axum::{
    Json,
    extract::{Path, Query, State},
    http::header,
    response::{IntoResponse, Response},
};
use satya_schema::{
    ImportSessionSnapshotRequest, SessionEnterResponse, SessionSnapshotBundle,
    TranscriptExportFormat,
};
use satya_session_store::AuthAndSessionManager;
use serde::Deserialize;

use crate::api_auth::{ApiError, AuthUser, HostUser};
use crate::rate_limit::RateLimitBucket;
use crate::state::SignalingAppState;

/// Query parameters for `GET /api/sessions/:session_id/transcript`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct TranscriptExportQuery {
    /// Output format: `"json"` (default) or `"md"` / `"markdown"`.
    #[serde(default)]
    pub format: Option<String>,
}

/// Exports a session transcript in `.json` or `.md` format at
/// `GET /api/sessions/:session_id/transcript?format=json|md`.
pub async fn export_session_transcript_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    Query(query): Query<TranscriptExportQuery>,
    AuthUser(user): AuthUser,
) -> Result<Response, ApiError> {
    let transcript = state
        .auth
        .build_session_transcript(&session_id, &user)
        .await?;

    let fmt = query
        .format
        .as_deref()
        .and_then(TranscriptExportFormat::from_code_str)
        .unwrap_or_default();

    match fmt {
        TranscriptExportFormat::Markdown => {
            let md = AuthAndSessionManager::format_session_transcript_markdown(
                &transcript.session_id,
                transcript.session_mode,
                transcript.exported_at_us,
                &transcript.items,
            );
            Ok(([(header::CONTENT_TYPE, "text/markdown; charset=utf-8")], md).into_response())
        }
        TranscriptExportFormat::Json => Ok(Json(transcript).into_response()),
    }
}

/// Exports a portable `.satyasession` JSON snapshot at `GET /api/sessions/:session_id/export`.
pub async fn export_session_snapshot_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Json<SessionSnapshotBundle>, ApiError> {
    let bundle = state
        .auth
        .export_session_snapshot(&session_id, &user)
        .await?;
    Ok(Json(bundle))
}

/// Imports a portable `.satyasession` JSON snapshot at `POST /api/sessions/import`.
pub async fn import_session_snapshot_handler(
    State(state): State<Arc<SignalingAppState>>,
    HostUser(user): HostUser,
    Json(req): Json<ImportSessionSnapshotRequest>,
) -> Result<Json<SessionEnterResponse>, ApiError> {
    let create_limit = state.storage.config().quotas.max_creates_per_user_per_hour;
    state
        .rate_limiter
        .enforce(
            RateLimitBucket::SessionCreateUser,
            &user.user_id,
            create_limit,
            Duration::from_secs(3600),
            "Session creation",
        )
        .await?;

    let (join_token, session_mode, self_participant, roster, history) =
        state.auth.import_session_snapshot(&user, req).await?;

    let sid = history
        .combat_tracker
        .as_ref()
        .map(|c| c.session_id.clone())
        .unwrap_or_default();
    if !sid.is_empty() {
        state.ensure_session_ai_players_loaded(&sid).await;
    }

    Ok(Json(SessionEnterResponse {
        session_id: sid,
        session_mode,
        join_token,
        self_participant,
        roster,
        history: Some(history),
    }))
}
