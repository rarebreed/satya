//! Character Persistence, `.satyachar` Portable Bundle Export/Import, Anti-Cheat Signing,
//! Multimodal Assets (`PORTRAIT_IMAGE`, `TACTICAL_TOKEN`, `DOSSIER_PDF`, `MODEL_3D_GLB`),
//! and Apache Iggy `character-sheets` Topic Event Publishing (`/api/characters/*`).
//!
//! Cryptographic signing, legality auditing, and SQLite CRUD live in [`satya_session_store::character_store`].

use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, Query, State},
    response::Response,
};
use chrono::Utc;
use satya_schema::{
    AccountRole, BindCharacterSessionRequest, CharacterAssetKind, CharacterEventType,
    CharacterListResponse, CharacterSheetEvent, CharacterSheetRecord, ImportCharacterRequest,
    SaveCharacterRequest, SaveCharacterResponse, UploadCharacterAssetRequest,
};
use satya_session_store::{
    SlugSeparator, UserAccount, emit_and_mirror_character_bundle, insert_character_asset,
    list_owned_characters, load_character_asset, load_character_from_sqlite, slugify,
    upsert_character_in_sqlite, user_shares_session_with_character,
    validation::validate_safe_resource_id,
};
pub use satya_session_store::{
    audit_and_stamp_character_record, base64_decode, base64_encode,
    compute_character_content_sha256, hmac_sha256_hex, sha256_digest,
};
use satya_storage::default_local_satya_characters_dir;
use serde::Deserialize;
use uuid::Uuid;

use crate::api_auth::{
    ApiError, AuthUser, ContentDispositionKind, SafeAssetMime, attachment_response,
};
use crate::state::SignalingAppState;

async fn maybe_bind_and_broadcast_session(
    state: &SignalingAppState,
    user: &UserAccount,
    record: &CharacterSheetRecord,
    session_id_opt: Option<&str>,
    emit_bind_event: bool,
) -> Result<(), ApiError> {
    let Some(sid) = session_id_opt.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(());
    };
    let (_, updated_roster) = state
        .auth
        .bind_character_to_session(
            sid,
            &user.user_id,
            &record.character_id,
            &record.character_name,
        )
        .await
        .map_err(|e| ApiError::forbidden(e.to_string()))?;
    if emit_bind_event {
        let _ = emit_and_mirror_character_bundle(
            &state.storage,
            state.next_seq(),
            user,
            CharacterEventType::CharacterBoundToSession,
            record,
            Some(sid),
        )
        .await;
    }
    state.broadcast_roster_sync(sid, &updated_roster).await;
    Ok(())
}

/// Lists all character sheets owned by the authenticated player (`GET /api/characters`).
pub async fn list_characters_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthUser(user): AuthUser,
) -> Result<Json<CharacterListResponse>, ApiError> {
    let characters = list_owned_characters(state.auth.db_pool(), &user.user_id).await?;
    let local_directory = default_local_satya_characters_dir().display().to_string();
    Ok(Json(CharacterListResponse {
        local_directory,
        characters,
    }))
}

/// Saves or updates a character sheet (`POST /api/characters`).
pub async fn save_character_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthUser(user): AuthUser,
    Json(mut req): Json<SaveCharacterRequest>,
) -> Result<Json<SaveCharacterResponse>, ApiError> {
    if !req.character.character_id.trim().is_empty() {
        validate_safe_resource_id("character_id", &req.character.character_id)
            .map_err(ApiError::bad_request)?;
    }

    let existing = if req.character.character_id.trim().is_empty() {
        None
    } else {
        load_character_from_sqlite(state.auth.db_pool(), &req.character.character_id)
            .await
            .ok()
            .flatten()
    };

    if let Some(prev) = &existing
        && prev.owner_user_id != user.user_id
    {
        return Err(ApiError::forbidden(
            "Cannot overwrite a character owned by another player",
        ));
    }

    let event_type = if let Some(prev) = existing {
        req.character.version = prev.version + 1;
        if req.character.assets.is_empty() && !prev.assets.is_empty() {
            req.character.assets = prev.assets;
        }
        CharacterEventType::CharacterUpdated
    } else {
        if req.character.character_id.trim().is_empty() {
            req.character.character_id = format!("char_{}", Uuid::now_v7());
        }
        req.character.version = 1;
        CharacterEventType::CharacterCreated
    };

    req.character.owner_user_id = user.user_id.clone();
    req.character.updated_at_us = Utc::now().timestamp_micros();
    audit_and_stamp_character_record(&mut req.character, true);

    upsert_character_in_sqlite(state.auth.db_pool(), &req.character).await?;

    let (_, local_file_path, satyachar_base64) = emit_and_mirror_character_bundle(
        &state.storage,
        state.next_seq(),
        &user,
        event_type,
        &req.character,
        req.session_id.as_deref(),
    )
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    if req.bind_to_session {
        let _ = maybe_bind_and_broadcast_session(
            &state,
            &user,
            &req.character,
            req.session_id.as_deref(),
            true,
        )
        .await;
    }

    Ok(Json(SaveCharacterResponse {
        character: req.character,
        local_file_path,
        satyachar_base64,
    }))
}

/// Optional query parameters for `GET /api/characters/:character_id/export`.
#[derive(Debug, Default, Deserialize)]
pub struct ExportCharacterQuery {
    pub session_id: Option<String>,
}

/// Exports a character sheet as a signed `.satyachar` binary bundle (`GET /api/characters/:character_id/export`).
pub async fn export_character_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthUser(user): AuthUser,
    Path(character_id): Path<String>,
    Query(query): Query<ExportCharacterQuery>,
) -> Result<Response, ApiError> {
    let record = load_character_from_sqlite(state.auth.db_pool(), &character_id)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("Character '{character_id}' not found")))?;

    if record.owner_user_id != user.user_id {
        return Err(ApiError::forbidden(
            "Only the character owner can export this character sheet",
        ));
    }

    let (framed_bytes, _, _) = emit_and_mirror_character_bundle(
        &state.storage,
        state.next_seq(),
        &user,
        CharacterEventType::CharacterExported,
        &record,
        query.session_id.as_deref(),
    )
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    let slug = slugify(
        &record.character_name,
        SlugSeparator::Underscore,
        36,
        "operator",
    );
    Ok(attachment_response(
        "application/octet-stream",
        ContentDispositionKind::Attachment,
        &format!("{slug}.satyachar"),
        framed_bytes,
    ))
}

/// Imports a `.satyachar` binary bundle (`POST /api/characters/import`).
pub async fn import_character_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthUser(user): AuthUser,
    Json(req): Json<ImportCharacterRequest>,
) -> Result<Json<SaveCharacterResponse>, ApiError> {
    let raw_bytes = match base64_decode(&req.satyachar_base64) {
        Ok(b) if !b.is_empty() => b,
        _ => req.satyachar_base64.as_bytes().to_vec(),
    };

    let mut imported_record: CharacterSheetRecord = match state
        .storage
        .registry()
        .decode_framed::<CharacterSheetEvent>(
        &raw_bytes, None,
    ) {
        Ok((_, ev)) => ev.character,
        Err(_) => serde_json::from_slice::<CharacterSheetRecord>(&raw_bytes)
            .map_err(|e| ApiError::bad_request(format!("Invalid .satyachar bundle: {e}")))?,
    };

    if !imported_record.character_id.trim().is_empty()
        && validate_safe_resource_id("character_id", &imported_record.character_id).is_err()
    {
        imported_record.character_id = format!("char_{}", Uuid::now_v7());
    }
    if imported_record.character_id.trim().is_empty()
        || load_character_from_sqlite(state.auth.db_pool(), &imported_record.character_id)
            .await
            .ok()
            .flatten()
            .is_some_and(|existing| existing.owner_user_id != user.user_id)
    {
        imported_record.character_id = format!("char_{}", Uuid::now_v7());
    }
    imported_record.owner_user_id = user.user_id.clone();
    imported_record.updated_at_us = Utc::now().timestamp_micros();

    // Verify signature + satya-engine legality without blindly overwriting a forged signature
    audit_and_stamp_character_record(&mut imported_record, false);
    upsert_character_in_sqlite(state.auth.db_pool(), &imported_record).await?;

    let (_, local_file_path, satyachar_base64) = emit_and_mirror_character_bundle(
        &state.storage,
        state.next_seq(),
        &user,
        CharacterEventType::CharacterImported,
        &imported_record,
        req.session_id.as_deref(),
    )
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    if req.bind_to_session {
        let _ = maybe_bind_and_broadcast_session(
            &state,
            &user,
            &imported_record,
            req.session_id.as_deref(),
            true,
        )
        .await;
    }

    Ok(Json(SaveCharacterResponse {
        character: imported_record,
        local_file_path,
        satyachar_base64,
    }))
}

/// Binds an existing saved character sheet to an active session (`POST /api/characters/:character_id/bind-session`).
pub async fn bind_character_session_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthUser(user): AuthUser,
    Path(character_id): Path<String>,
    Json(req): Json<BindCharacterSessionRequest>,
) -> Result<Json<SaveCharacterResponse>, ApiError> {
    let record = load_character_from_sqlite(state.auth.db_pool(), &character_id)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("Character '{character_id}' not found")))?;

    if record.owner_user_id != user.user_id {
        return Err(ApiError::forbidden(
            "Cannot bind a character owned by another player",
        ));
    }

    maybe_bind_and_broadcast_session(&state, &user, &record, Some(&req.session_id), true).await?;

    Ok(Json(SaveCharacterResponse {
        character: record,
        local_file_path: String::new(),
        satyachar_base64: String::new(),
    }))
}

/// Uploads a multimodal asset to a character sheet (`POST /api/characters/:character_id/assets`).
pub async fn upload_character_asset_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthUser(user): AuthUser,
    Path(character_id): Path<String>,
    Json(req): Json<UploadCharacterAssetRequest>,
) -> Result<Json<SaveCharacterResponse>, ApiError> {
    let mut record = load_character_from_sqlite(state.auth.db_pool(), &character_id)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("Character '{character_id}' not found")))?;

    if record.owner_user_id != user.user_id {
        return Err(ApiError::forbidden(
            "Only the character owner can upload assets to this character",
        ));
    }

    let safe_mime = SafeAssetMime::parse(&req.mime_type)
        .ok_or_else(|| ApiError::bad_request("Unsupported or unsafe asset MIME type"))?;

    let blob_data = base64_decode(&req.data_base64)
        .ok()
        .filter(|b| !b.is_empty())
        .ok_or_else(|| ApiError::bad_request("Invalid or empty base64 asset data"))?;

    if !safe_mime.matches_magic_bytes(&blob_data) {
        return Err(ApiError::bad_request(
            "Uploaded asset bytes do not match declared MIME type",
        ));
    }

    if blob_data.len() > 25 * 1024 * 1024 {
        return Err(ApiError::payload_too_large(
            "Character asset exceeds 25 MB limit",
        ));
    }

    let limits = state.auth.effective_limits_for_user(&user);
    if limits.asset_storage_limit_bytes > 0 {
        let used_bytes = state.auth.total_character_asset_bytes(&user.user_id).await;
        if used_bytes.saturating_add(blob_data.len() as u64) > limits.asset_storage_limit_bytes {
            return Err(ApiError::too_many_requests(
                format!(
                    "Character asset storage quota exceeded ({} bytes limit)",
                    limits.asset_storage_limit_bytes
                ),
                None,
            ));
        }
    }

    let asset_size_i64 = blob_data.len() as i64;
    let asset_ref = insert_character_asset(
        state.auth.db_pool(),
        &record.character_id,
        &user.user_id,
        req.asset_kind,
        &req.filename,
        safe_mime.as_str(),
        &blob_data,
    )
    .await?;
    let _ = state
        .auth
        .increment_monthly_usage(&user.user_id, 0, 0, asset_size_i64)
        .await;

    record.assets.push(asset_ref);
    record.version += 1;
    record.updated_at_us = Utc::now().timestamp_micros();
    audit_and_stamp_character_record(&mut record, true);
    let _ = upsert_character_in_sqlite(state.auth.db_pool(), &record).await;

    let (local_file_path, satyachar_base64) = emit_and_mirror_character_bundle(
        &state.storage,
        state.next_seq(),
        &user,
        CharacterEventType::CharacterAssetUploaded,
        &record,
        req.session_id.as_deref(),
    )
    .await
    .map(|(_, path, b64)| (path, b64))
    .unwrap_or_default();

    Ok(Json(SaveCharacterResponse {
        character: record,
        local_file_path,
        satyachar_base64,
    }))
}

/// Serves a multimodal character asset (`GET /api/characters/:character_id/assets/:asset_id`).
pub async fn get_character_asset_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthUser(user): AuthUser,
    Path((character_id, asset_id)): Path<(String, String)>,
) -> Result<Response, ApiError> {
    let asset = load_character_asset(state.auth.db_pool(), &character_id, &asset_id)
        .await?
        .ok_or_else(|| ApiError::not_found("Character asset not found"))?;

    let is_owner_or_admin =
        asset.owner_user_id == user.user_id || user.account_role == AccountRole::Admin;
    let is_session_visual_asset = matches!(
        asset.asset_kind,
        CharacterAssetKind::PortraitImage
            | CharacterAssetKind::TacticalToken
            | CharacterAssetKind::Model3dGlb
    ) && user_shares_session_with_character(
        state.auth.db_pool(),
        &user.user_id,
        &character_id,
    )
    .await;

    if !is_owner_or_admin && !is_session_visual_asset {
        return Err(ApiError::not_found("Character asset not found"));
    }

    let (mime_str, disp_kind) = match SafeAssetMime::parse(&asset.raw_mime_type) {
        Some(safe) if safe.safe_inline() => (safe.as_str(), ContentDispositionKind::Inline),
        Some(safe) => (safe.as_str(), ContentDispositionKind::Attachment),
        None => (
            "application/octet-stream",
            ContentDispositionKind::Attachment,
        ),
    };

    Ok(attachment_response(
        mime_str,
        disp_kind,
        &asset.filename,
        asset.blob_data,
    ))
}
