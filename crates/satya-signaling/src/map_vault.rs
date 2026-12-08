//! Saved Battlemap Vault (`SQLite` `saved_maps` + `~/Satya/maps/*.satyamap` local mirror),
//! `.satyamap` JSON bundle export, and map CRUD endpoints (`/api/maps/*`).
//!
//! Pure map sanitization lives in [`satya_maps`] and persistence lives in
//! [`satya_session_store::map_vault_store`].

use std::path::PathBuf;
use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
    response::Response,
};
use satya_schema::{
    DeleteSavedMapResponse, SAVED_MAP_FORMAT_VERSION, SaveMapRequest, SaveMapResponse,
    SavedMapBundle, SavedMapEventType, SavedMapListResponse, SavedMapRecordResponse,
};
use satya_session_store::{
    SlugSeparator, delete_owned_saved_map, emit_saved_map_event_to_storage, list_saved_maps,
    load_owned_saved_map, save_owned_map, slugify,
};

use crate::api_auth::{ApiError, AuthUser, ContentDispositionKind, attachment_response};
use crate::state::SignalingAppState;

fn resolve_local_maps_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("SATYA_LOCAL_MAPS_DIR")
        && !custom.trim().is_empty()
    {
        return PathBuf::from(custom.trim());
    }
    #[cfg(test)]
    {
        std::env::temp_dir().join("satya_test_maps")
    }
    #[cfg(not(test))]
    {
        satya_storage::default_local_satya_maps_dir()
    }
}

/// Lists saved battlemaps owned by the authenticated user (`GET /api/maps`).
pub async fn list_saved_maps_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthUser(user): AuthUser,
) -> Result<Json<SavedMapListResponse>, ApiError> {
    let maps = list_saved_maps(state.auth.db_pool(), &user.user_id).await?;
    Ok(Json(SavedMapListResponse {
        maps,
        local_directory: Some(resolve_local_maps_dir().display().to_string()),
    }))
}

/// Saves or updates a battlemap in SQLite `saved_maps` and mirrors a `.satyamap` bundle (`POST /api/maps`).
pub async fn save_map_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthUser(user): AuthUser,
    Json(req): Json<SaveMapRequest>,
) -> Result<Json<SaveMapResponse>, ApiError> {
    let (is_update, summary, map, map_json, local_file_path) = save_owned_map(
        state.auth.db_pool(),
        &user.user_id,
        req.map,
        req.save_as_new,
    )
    .await?;

    let event_type = if is_update {
        SavedMapEventType::MapUpdated
    } else {
        SavedMapEventType::MapSaved
    };
    emit_saved_map_event_to_storage(
        &state.storage,
        state.next_seq(),
        &user,
        event_type,
        &summary,
        &map_json,
        None,
    )
    .await;

    Ok(Json(SaveMapResponse {
        summary,
        map,
        local_file_path: (!local_file_path.is_empty()).then_some(local_file_path),
    }))
}

/// Fetches a single saved battlemap owned by the authenticated user (`GET /api/maps/:map_id`).
pub async fn get_saved_map_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(map_id): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Json<SavedMapRecordResponse>, ApiError> {
    let (rec, map_json) =
        load_owned_saved_map(state.auth.db_pool(), &user.user_id, &map_id).await?;
    emit_saved_map_event_to_storage(
        &state.storage,
        state.next_seq(),
        &user,
        SavedMapEventType::MapLoaded,
        &rec.summary,
        &map_json,
        None,
    )
    .await;
    Ok(Json(rec))
}

/// Deletes a saved battlemap owned by the authenticated user (`DELETE /api/maps/:map_id`).
pub async fn delete_saved_map_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(map_id): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Json<DeleteSavedMapResponse>, ApiError> {
    let (summary, map_json) =
        delete_owned_saved_map(state.auth.db_pool(), &user.user_id, &map_id).await?;
    emit_saved_map_event_to_storage(
        &state.storage,
        state.next_seq(),
        &user,
        SavedMapEventType::MapDeleted,
        &summary,
        &map_json,
        None,
    )
    .await;
    Ok(Json(DeleteSavedMapResponse {
        deleted: true,
        map_id,
    }))
}

/// Exports a saved battlemap as a portable `.satyamap` JSON bundle (`GET /api/maps/:map_id/export`).
pub async fn export_saved_map_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(map_id): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Response, ApiError> {
    let (rec, map_json) =
        load_owned_saved_map(state.auth.db_pool(), &user.user_id, &map_id).await?;
    let bundle = SavedMapBundle {
        format_version: SAVED_MAP_FORMAT_VERSION,
        saved_at_us: rec.summary.updated_at_us,
        map: rec.map,
    };
    let bytes = serde_json::to_vec_pretty(&bundle).map_err(|err| {
        ApiError::internal(format!("Failed to serialize .satyamap bundle: {err}"))
    })?;

    emit_saved_map_event_to_storage(
        &state.storage,
        state.next_seq(),
        &user,
        SavedMapEventType::MapExported,
        &rec.summary,
        &map_json,
        None,
    )
    .await;

    let slug = slugify(
        &rec.summary.title,
        SlugSeparator::Underscore,
        40,
        "battlemap",
    );
    Ok(attachment_response(
        "application/json; charset=utf-8",
        ContentDispositionKind::Attachment,
        &format!("{slug}.satyamap"),
        bytes,
    ))
}
