//! Saved Battlemap Vault SQLite persistence (`saved_maps`), sanitization, and `.satyamap` mirror.

use chrono::Utc;
use satya_maps_core::sanitize_and_validate_map;
use satya_schema::{
    GmMapUpdateRequest, SAVED_MAP_FORMAT_VERSION, SavedMapBundle, SavedMapEvent, SavedMapEventType,
    SavedMapRecordResponse, SavedMapSummary, SessionMode, SessionRole, subjects,
};
use satya_storage::EventLogRouter;
use sqlx::{Row, SqlitePool};
use uuid::Uuid;

use crate::auth::UserAccount;
use crate::crypto::sha256_hex;
use crate::db::SqliteRowExt;
use crate::error::StoreError;
use crate::portable_bundle::{LocalBundleKind, write_local_bundle};
use crate::validation::validate_safe_resource_id;

/// Lists saved battlemap summaries owned by `owner_user_id` ordered by `updated_at_us DESC`.
pub async fn list_saved_maps(
    pool: &SqlitePool,
    owner_user_id: &str,
) -> Result<Vec<SavedMapSummary>, StoreError> {
    let rows = sqlx::query(
        r#"
        SELECT map_id, title, theme_preset, grid_width, grid_height, cell_size_cm,
               floor_count, prop_count, wall_count, surface_count, created_at_us, updated_at_us
        FROM saved_maps
        WHERE owner_user_id = ?1
        ORDER BY updated_at_us DESC
        "#,
    )
    .bind(owner_user_id)
    .fetch_all(pool)
    .await?;

    rows.into_iter()
        .map(|r| {
            Ok(SavedMapSummary {
                map_id: r.try_get("map_id")?,
                title: r.try_get("title")?,
                theme_preset: r.try_get("theme_preset").ok().flatten(),
                grid_width: r.try_get("grid_width")?,
                grid_height: r.try_get("grid_height")?,
                cell_size_cm: r.try_get("cell_size_cm")?,
                floor_count: r.try_get::<i64, _>("floor_count")?.max(1) as usize,
                prop_count: r.try_get::<i64, _>("prop_count")?.max(0) as usize,
                wall_count: r.try_get::<i64, _>("wall_count")?.max(0) as usize,
                surface_count: r.try_get::<i64, _>("surface_count")?.max(0) as usize,
                created_at_us: r.try_get("created_at_us")?,
                updated_at_us: r.try_get("updated_at_us")?,
            })
        })
        .collect()
}

/// Loads a saved battlemap owned by `user_id`, returning `(record, raw_map_json)`.
pub async fn load_owned_saved_map(
    pool: &SqlitePool,
    user_id: &str,
    map_id: &str,
) -> Result<(SavedMapRecordResponse, String), StoreError> {
    let row = sqlx::query(
        r#"
        SELECT map_json, created_at_us, updated_at_us
        FROM saved_maps
        WHERE map_id = ?1 AND owner_user_id = ?2
        "#,
    )
    .bind(map_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| StoreError::NotFound(format!("Saved map '{map_id}' not found")))?;

    let map_json: String = row.try_get("map_json")?;
    let created_at_us: i64 = row.try_get("created_at_us")?;
    let updated_at_us: i64 = row.try_get("updated_at_us")?;
    let map = row
        .get_json::<GmMapUpdateRequest>("map_json")
        .ok_or_else(|| StoreError::Validation("Stored map JSON is corrupt".to_string()))?;
    let summary = SavedMapSummary::from_map(&map, created_at_us, updated_at_us);
    Ok((SavedMapRecordResponse { summary, map }, map_json))
}

/// Validates, sanitizes, and upserts a battlemap into SQLite `saved_maps`, returning
/// `(is_update, summary, normalized_map, canonical_json, local_file_path)`.
pub async fn save_owned_map(
    pool: &SqlitePool,
    owner_user_id: &str,
    mut map: GmMapUpdateRequest,
    save_as_new: bool,
) -> Result<(bool, SavedMapSummary, GmMapUpdateRequest, String, String), StoreError> {
    sanitize_and_validate_map(&mut map).map_err(StoreError::Validation)?;

    let now_us = Utc::now().timestamp_micros();
    let incoming_id = map.map_id.trim().to_string();
    if !incoming_id.is_empty() {
        validate_safe_resource_id("map_id", &incoming_id).map_err(StoreError::Validation)?;
    }
    let is_ephemeral_id =
        incoming_id.is_empty() || incoming_id == "map-default" || incoming_id == "map-starter";

    let mut created_at_us = now_us;
    let (resolved_id, is_update) = if save_as_new || is_ephemeral_id {
        (format!("map_{}", Uuid::now_v7()), false)
    } else {
        match sqlx::query("SELECT owner_user_id, created_at_us FROM saved_maps WHERE map_id = ?1")
            .bind(&incoming_id)
            .fetch_optional(pool)
            .await?
        {
            Some(row) => {
                let owner: String = row.try_get("owner_user_id")?;
                if owner == owner_user_id {
                    created_at_us = row.try_get("created_at_us")?;
                    (incoming_id, true)
                } else {
                    (format!("map_{}", Uuid::now_v7()), false)
                }
            }
            None => (incoming_id, false),
        }
    };

    map.map_id = resolved_id;
    let summary = SavedMapSummary::from_map(&map, created_at_us, now_us);
    let map_json = serde_json::to_string(&map)
        .map_err(|err| StoreError::Validation(format!("Failed to serialize battlemap: {err}")))?;

    sqlx::query(
        r#"
        INSERT INTO saved_maps (
            map_id, owner_user_id, title, theme_preset, grid_width, grid_height, cell_size_cm,
            floor_count, prop_count, wall_count, surface_count, map_json, created_at_us, updated_at_us
        )
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
        ON CONFLICT(map_id) DO UPDATE SET
            title         = excluded.title,
            theme_preset  = excluded.theme_preset,
            grid_width    = excluded.grid_width,
            grid_height   = excluded.grid_height,
            cell_size_cm  = excluded.cell_size_cm,
            floor_count   = excluded.floor_count,
            prop_count    = excluded.prop_count,
            wall_count    = excluded.wall_count,
            surface_count = excluded.surface_count,
            map_json      = excluded.map_json,
            updated_at_us = excluded.updated_at_us
        "#,
    )
    .bind(&summary.map_id)
    .bind(owner_user_id)
    .bind(&summary.title)
    .bind(&summary.theme_preset)
    .bind(summary.grid_width)
    .bind(summary.grid_height)
    .bind(summary.cell_size_cm)
    .bind(summary.floor_count as i64)
    .bind(summary.prop_count as i64)
    .bind(summary.wall_count as i64)
    .bind(summary.surface_count as i64)
    .bind(&map_json)
    .bind(created_at_us)
    .bind(now_us)
    .execute(pool)
    .await?;

    let bundle = SavedMapBundle {
        format_version: SAVED_MAP_FORMAT_VERSION,
        saved_at_us: now_us,
        map: map.clone(),
    };
    let local_file_path = serde_json::to_vec_pretty(&bundle)
        .ok()
        .and_then(|bytes| {
            write_local_bundle(LocalBundleKind::Map, &map.title, &map.map_id, &bytes).ok()
        })
        .map(|p| p.display().to_string())
        .unwrap_or_default();

    Ok((is_update, summary, map, map_json, local_file_path))
}

/// Deletes an owned saved battlemap from SQLite `saved_maps`, returning `(summary, raw_map_json)`.
pub async fn delete_owned_saved_map(
    pool: &SqlitePool,
    owner_user_id: &str,
    map_id: &str,
) -> Result<(SavedMapSummary, String), StoreError> {
    let (rec, map_json) = load_owned_saved_map(pool, owner_user_id, map_id).await?;
    let res = sqlx::query("DELETE FROM saved_maps WHERE map_id = ?1 AND owner_user_id = ?2")
        .bind(map_id)
        .bind(owner_user_id)
        .execute(pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(StoreError::NotFound(format!(
            "Saved map '{map_id}' not found"
        )));
    }
    Ok((rec.summary, map_json))
}

/// Emits a [`SavedMapEvent`] (`v1`) to Apache Iggy topic `saved-maps` without Axum coupling.
pub async fn emit_saved_map_event_to_storage(
    storage: &EventLogRouter,
    seq: i64,
    user: &UserAccount,
    event_type: SavedMapEventType,
    summary: &SavedMapSummary,
    canonical_map_json: &str,
    session_id_opt: Option<&str>,
) {
    let sid = session_id_opt
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("map-vault");
    let Ok(metadata) =
        storage
            .registry()
            .build_metadata(seq, subjects::SAVED_MAP, 1, sid, SessionMode::Ttrpg)
    else {
        return;
    };
    let actor = user.as_participant(SessionRole::Gm, None);
    let include_snapshot = !matches!(event_type, SavedMapEventType::MapDeleted);
    let ev = SavedMapEvent {
        metadata,
        map_event_type: event_type,
        actor,
        map_id: summary.map_id.clone(),
        title: summary.title.clone(),
        grid_width: summary.grid_width,
        grid_height: summary.grid_height,
        cell_size_cm: summary.cell_size_cm,
        theme_preset: summary.theme_preset.clone(),
        floor_count: summary.floor_count as i32,
        prop_count: summary.prop_count as i32,
        wall_count: summary.wall_count as i32,
        surface_count: summary.surface_count as i32,
        content_sha256: sha256_hex(canonical_map_json.as_bytes()),
        map_json: include_snapshot.then(|| canonical_map_json.to_string()),
    };
    let _ = storage.log_saved_map(&ev).await;
}
