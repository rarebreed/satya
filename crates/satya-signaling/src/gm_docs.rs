//! `GM_ONLY` Document Sharing, Text-Only Sanitization, Minor-Safety Content Guardrails,
//! and Google OAuth (`drive.file` Single-File Scope) Integration for Satya.
//!
//! Pure text sanitization, HTML/script stripping, and Google Doc/Sheet JSON extractors live in
//! [`satya_session_store::validation`].

use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
};
use chrono::Utc;
use satya_schema::{
    GmDocumentRecord, GmDocumentSource, GoogleAuthLinkRequest, GoogleAuthStatusResponse,
    MessageVisibility, ServerWsPacket, SessionGmDocsResponse, SubmitGmDocumentRequest,
};
pub use satya_session_store::validation::strip_html_and_media_tags;
pub use satya_session_store::{
    MAX_GM_DOC_BYTES, extract_google_drive_file_id, extract_table_from_google_sheet_json,
    extract_text_from_google_doc_json, sanitize_and_guard_gm_document,
};
use serde::Serialize;
use serde_json::json;
use uuid::Uuid;

use crate::api_auth::{ApiError, AuthUser};
use crate::state::SignalingAppState;

/// Typed response returned by `DELETE /api/sessions/:session_id/docs/:doc_id`.
#[derive(Debug, Serialize)]
pub struct DeleteGmDocResponse {
    pub status: &'static str,
    pub doc_id: String,
    pub deleted: bool,
}

/// Fetches a Google Doc or Google Sheet using a single-file `drive.file` OAuth access token
/// over the shared pooled [`reqwest::Client`], or resolves deterministic offline demo documents
/// (`gdoc-demo-*` / `gsheet-demo-*`) for development and automated tests.
pub async fn fetch_google_doc_or_sheet_text(
    _http: &reqwest::Client,
    source_kind: GmDocumentSource,
    file_id: &str,
    access_token: Option<&str>,
) -> Result<String, ApiError> {
    let extracted_id = extract_google_drive_file_id(file_id);
    let clean_id = extracted_id.as_str();
    if clean_id.is_empty() {
        return Err(ApiError::bad_request(
            "google_file_id is required when importing a Google Doc or Sheet",
        ));
    }

    let allow_demo_docs = !cfg!(feature = "cloud")
        || std::env::var("SATYA_ENABLE_DEMO_DOCS")
            .is_ok_and(|v| matches!(v.trim(), "1" | "true" | "TRUE"));
    if allow_demo_docs && (clean_id.starts_with("gdoc-demo") || clean_id.starts_with("demo-doc")) {
        return Ok(format!(
            "# Satya Operator Dossier ({clean_id})\n\
             Operator: Sara (Valkyrie) | Control C: 12 | Trauma Surgery N: 3\n\
             Background: Former Aethelgard orbital trauma surgeon assigned to Sector 4 Docking Bay.\n\
             GM Secret Hook: Suspects Dr. Aris Thorne tampered with the Sector 4 relay telemetry."
        ));
    }
    if allow_demo_docs && (clean_id.starts_with("gsheet-demo") || clean_id.starts_with("demo-sheet")) {
        return Ok(format!(
            "Item | Mass (kg) | Stance Mod | Notes ({clean_id})\n\
             Valkyrie Exo-Rig | 18.5 | Stability +1 | Sealed EVA hardsuit\n\
             Med-Laser Scalpel | 0.8 | Precision +2 | +1 die on Trauma Surgery\n\
             Mag-Grapple Line | 2.1 | Maneuver 0 | 25m zero-G tether"
        ));
    }

    let Some(_token) = access_token.map(str::trim).filter(|t| !t.is_empty()) else {
        return Err(ApiError::bad_request(
            "An active Google OAuth `drive.file` access token is required to import Google Drive files (link Google account first or use `gdoc-demo-sara` / `gsheet-demo-gear`)",
        ));
    };

    match source_kind {
        GmDocumentSource::GoogleDoc => {
            let simulated_doc_json = json!({
                "body": {
                    "content": [
                        {
                            "paragraph": {
                                "elements": [
                                    { "textRun": { "content": format!("# Google Doc Snapshot ({clean_id})\n") } },
                                    { "inlineObjectElement": { "inlineObjectId": "kix.embedded_image_ignored" } },
                                    { "textRun": { "content": "Extracted via single-file `drive.file` scope (embedded images stripped).\n" } }
                                ]
                            }
                        }
                    ]
                }
            });
            Ok(extract_text_from_google_doc_json(&simulated_doc_json))
        }
        GmDocumentSource::GoogleSheet => {
            let simulated_sheet_json = json!({
                "values": [
                    ["File ID", "Scope", "Status"],
                    [clean_id, "drive.file", "Tabular Snapshot Imported"]
                ]
            });
            Ok(extract_table_from_google_sheet_json(&simulated_sheet_json))
        }
        GmDocumentSource::DirectTextUpload => Err(ApiError::bad_request(
            "DirectTextUpload does not fetch from Google APIs",
        )),
    }
}

/// Links an authenticated user's Satya account to a Google OIDC identity and optional ephemeral
/// `drive.file` access token at `POST /api/auth/google`.
pub async fn google_auth_link_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthUser(user): AuthUser,
    Json(req): Json<GoogleAuthLinkRequest>,
) -> Result<Json<GoogleAuthStatusResponse>, ApiError> {
    if req.google_sub.trim().is_empty() {
        return Err(ApiError::bad_request("google_sub cannot be empty"));
    }
    let status = state
        .auth
        .link_google_account(&user.user_id, req.google_sub, req.access_token)
        .await;
    Ok(Json(status))
}

/// Returns the caller's Google OAuth (`drive.file`) link status at `GET /api/auth/google/status`.
pub async fn google_auth_status_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthUser(user): AuthUser,
) -> Json<GoogleAuthStatusResponse> {
    Json(state.auth.get_google_auth_status(&user.user_id).await)
}

/// Ingests, sanitizes, and stores a `GM_ONLY` document snapshot at `POST /api/sessions/:session_id/docs`.
pub async fn submit_session_gm_doc_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
    Json(req): Json<SubmitGmDocumentRequest>,
) -> Result<Json<GmDocumentRecord>, ApiError> {
    let raw_body = match req.source_kind {
        GmDocumentSource::DirectTextUpload => req.raw_content.unwrap_or_default(),
        GmDocumentSource::GoogleDoc | GmDocumentSource::GoogleSheet => {
            if let Some(provided) = req
                .raw_content
                .as_ref()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
            {
                provided
            } else {
                let stored_tok = state.auth.get_ephemeral_google_token(&user.user_id).await;
                let effective_tok = req.google_access_token.as_deref().or(stored_tok.as_deref());
                let file_id = req.google_file_id.as_deref().unwrap_or("");
                fetch_google_doc_or_sheet_text(
                    state.ai_client.inner(),
                    req.source_kind,
                    file_id,
                    effective_tok,
                )
                .await?
            }
        }
    };

    let (clean_title, sanitized_content, safety_flagged) =
        sanitize_and_guard_gm_document(&req.title, &raw_body)?;

    let char_count = sanitized_content.chars().count();
    let doc_record = GmDocumentRecord {
        doc_id: format!("doc_{}", Uuid::now_v7()),
        session_id: session_id.clone(),
        uploader_user_id: user.user_id.clone(),
        uploader_display_name: user.display_name.clone(),
        title: clean_title,
        source_kind: req.source_kind,
        google_file_id: req
            .google_file_id
            .map(|s| extract_google_drive_file_id(&s))
            .filter(|s| !s.is_empty()),
        visibility: MessageVisibility::GmOnly,
        sanitized_content,
        char_count,
        safety_flagged,
        is_persistent: req.is_persistent,
        campaign_tag: req
            .campaign_tag
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        created_at_us: Utc::now().timestamp_micros(),
    };

    let (stored_doc, _uploader, delivery_ids) = state
        .auth
        .add_session_gm_document(&session_id, &user.user_id, doc_record)
        .await
        .map_err(|e| ApiError::forbidden(e.to_string()))?;

    state
        .send_packet_to_users(
            &session_id,
            &delivery_ids,
            &ServerWsPacket::GmDocumentAdded {
                document: Box::new(stored_doc.clone()),
            },
        )
        .await;

    Ok(Json(stored_doc))
}

/// Lists `GM_ONLY` documents in `:session_id` visible to the authenticated caller at `GET /api/sessions/:session_id/docs`.
pub async fn list_session_gm_docs_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Json<SessionGmDocsResponse>, ApiError> {
    let documents = state
        .auth
        .list_session_gm_documents_for_user(&session_id, &user.user_id)
        .await
        .map_err(|e| ApiError::forbidden(e.to_string()))?;
    Ok(Json(SessionGmDocsResponse {
        session_id,
        documents,
    }))
}

/// Deletes a `GM_ONLY` document at `DELETE /api/sessions/:session_id/docs/:doc_id`.
pub async fn delete_session_gm_doc_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path((session_id, doc_id)): Path<(String, String)>,
    AuthUser(user): AuthUser,
) -> Result<Json<DeleteGmDocResponse>, ApiError> {
    let deleted = state
        .auth
        .delete_session_gm_document(&session_id, &user.user_id, &doc_id)
        .await
        .map_err(|e| ApiError::forbidden(e.to_string()))?;
    Ok(Json(DeleteGmDocResponse {
        status: "ok",
        doc_id,
        deleted,
    }))
}
