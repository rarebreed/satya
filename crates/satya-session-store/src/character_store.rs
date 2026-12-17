//! Character Vault SQLite persistence (`characters`, `character_assets`), legality audit +
//! HMAC-SHA256 signing, `.satyachar` bundle framing, and PyLance disk mirroring.

use std::path::PathBuf;
use std::sync::OnceLock;

use argon2::password_hash::rand_core::{OsRng, RngCore};
use chrono::Utc;
use satya_engine_character::verify_character_sheet_legality;
use satya_schema::{
    CharacterAssetKind, CharacterAssetRef, CharacterEventType, CharacterSheetEvent,
    CharacterSheetRecord, CharacterVerificationStatus, SessionMode, SessionRole, subjects,
};
use satya_storage::EventLogRouter;
use sqlx::{Row, SqlitePool};
use uuid::Uuid;

use crate::auth::UserAccount;
use crate::crypto::{base64_encode, ct_eq_str, hmac_sha256_hex, sha256_hex};
use crate::db::SqliteRowExt;
use crate::error::StoreError;
use crate::portable_bundle::{LocalBundleKind, write_local_bundle};

static EPHEMERAL_SIGNING_SECRET: OnceLock<[u8; 32]> = OnceLock::new();
const MIN_CHARACTER_SIGNING_KEY_BYTES: usize = 32;

fn is_cloud_mode_env() -> bool {
    std::env::var("SATYA_CLOUD_MODE")
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
}

fn server_signing_secret() -> Result<(String, Vec<u8>), StoreError> {
    let kid = std::env::var("SATYA_CHARACTER_SIGNING_KEY_ID")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s.len() <= 24 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'))
        .unwrap_or_else(|| "k1".to_string());

    if let Ok(env_secret) = std::env::var("SATYA_CHARACTER_SIGNING_KEY")
        && !env_secret.trim().is_empty()
    {
        let raw = env_secret.trim().as_bytes().to_vec();
        if raw.len() < MIN_CHARACTER_SIGNING_KEY_BYTES {
            if is_cloud_mode_env() {
                return Err(StoreError::Validation(format!(
                    "SATYA_CHARACTER_SIGNING_KEY must be at least {MIN_CHARACTER_SIGNING_KEY_BYTES} bytes in cloud mode"
                )));
            }
            tracing::warn!(
                "SATYA_CHARACTER_SIGNING_KEY is shorter than {MIN_CHARACTER_SIGNING_KEY_BYTES} bytes; use a 256-bit random key in production"
            );
        }
        return Ok((kid, raw));
    }
    if is_cloud_mode_env() && !cfg!(test) {
        return Err(StoreError::Validation(
            "SATYA_CHARACTER_SIGNING_KEY must be configured when SATYA_CLOUD_MODE=1".to_string(),
        ));
    }
    let key = EPHEMERAL_SIGNING_SECRET.get_or_init(|| {
        if !cfg!(test) {
            tracing::warn!(
                "SATYA_CHARACTER_SIGNING_KEY is not set; using an ephemeral per-process CSPRNG signing key (VerifiedOfficial signatures will not verify across server restarts)"
            );
        }
        let mut buf = [0u8; 32];
        OsRng.fill_bytes(&mut buf);
        buf
    });
    Ok((kid, key.to_vec()))
}

fn verify_character_signature(
    provided: &str,
    active_kid: &str,
    active_secret: &[u8],
    content_sha256: &str,
) -> bool {
    let expected_raw_hex = hmac_sha256_hex(active_secret, content_sha256.as_bytes());
    let expected_versioned = format!("v1:{active_kid}:{expected_raw_hex}");
    if ct_eq_str(provided, &expected_versioned) || ct_eq_str(provided, &expected_raw_hex) {
        return true;
    }
    // Check optional previous keys formatted as "kid:secret,..."
    if let Ok(prev_raw) = std::env::var("SATYA_CHARACTER_SIGNING_PREVIOUS_KEYS") {
        for entry in prev_raw.split(',') {
            let entry = entry.trim();
            if entry.is_empty() {
                continue;
            }
            if let Some((pkid, psecret)) = entry.split_once(':')
                && !pkid.trim().is_empty()
                && !psecret.trim().is_empty()
            {
                let prev_hex = hmac_sha256_hex(psecret.trim().as_bytes(), content_sha256.as_bytes());
                let prev_ver = format!("v1:{}:{prev_hex}", pkid.trim());
                if ct_eq_str(provided, &prev_ver) || ct_eq_str(provided, &prev_hex) {
                    return true;
                }
            }
        }
    }
    false
}

/// Computes the canonical SHA-256 content hash over a [`CharacterSheetRecord`]
/// (zeroing transient signature, audit, and timestamp fields).
pub fn compute_character_content_sha256(record: &CharacterSheetRecord) -> Result<String, StoreError> {
    let mut canonical = record.clone();
    canonical.verification_status = CharacterVerificationStatus::VerifiedOfficial;
    canonical.sp_budget_valid = true;
    canonical.dag_prereqs_valid = true;
    canonical.audit_violations.clear();
    canonical.content_sha256.clear();
    canonical.server_signature_hex = None;
    canonical.updated_at_us = 0;
    let bytes = serde_json::to_vec(&canonical).map_err(|e| {
        StoreError::Validation(format!("Character sheet contains non-serializable values: {e}"))
    })?;
    Ok(sha256_hex(&bytes))
}

/// Audits a [`CharacterSheetRecord`] using `satya-engine-character` and either:
/// - **Signs** it (`sign_as_official = true`) when saved/created via the server API, or
/// - **Verifies** its existing HMAC signature (`sign_as_official = false`) when imported.
pub fn audit_and_stamp_character_record(record: &mut CharacterSheetRecord, sign_as_official: bool) {
    let report = verify_character_sheet_legality(record);
    record.sp_budget_valid = report.sp_budget_valid;
    record.dag_prereqs_valid = report.dag_prereqs_valid;
    record.audit_violations = report.violations.clone();
    let Ok(content_hash) = compute_character_content_sha256(record) else {
        record.content_sha256.clear();
        record.verification_status = CharacterVerificationStatus::TamperedOrOverBudget;
        record.server_signature_hex = None;
        return;
    };
    record.content_sha256 = content_hash;

    let Ok((kid, secret)) = server_signing_secret() else {
        record.verification_status = if report.is_legal {
            CharacterVerificationStatus::LegalCustom
        } else {
            CharacterVerificationStatus::TamperedOrOverBudget
        };
        record.server_signature_hex = None;
        return;
    };
    let sig_hex = hmac_sha256_hex(&secret, record.content_sha256.as_bytes());
    let expected_sig = format!("v1:{kid}:{sig_hex}");

    if !report.is_legal {
        record.verification_status = CharacterVerificationStatus::TamperedOrOverBudget;
        record.server_signature_hex = None;
    } else if sign_as_official {
        record.verification_status = CharacterVerificationStatus::VerifiedOfficial;
        record.server_signature_hex = Some(expected_sig);
    } else if record
        .server_signature_hex
        .as_deref()
        .is_some_and(|sig| verify_character_signature(sig, &kid, &secret, &record.content_sha256))
    {
        record.verification_status = CharacterVerificationStatus::VerifiedOfficial;
    } else {
        record.verification_status = CharacterVerificationStatus::LegalCustom;
    }
}

/// Strips unsafe path characters from a character asset filename.
#[must_use]
pub fn sanitize_asset_filename(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        .take(80)
        .collect();
    if clean.is_empty() {
        "asset.bin".to_string()
    } else {
        clean
    }
}

/// Inserts or updates a signed [`CharacterSheetRecord`] in SQLite `characters`.
pub async fn upsert_character_in_sqlite(
    pool: &SqlitePool,
    record: &CharacterSheetRecord,
) -> Result<(), StoreError> {
    let sheet_json =
        serde_json::to_string(record).map_err(|e| StoreError::Validation(e.to_string()))?;
    sqlx::query(
        r#"
        INSERT INTO characters (
            character_id, owner_user_id, character_name, version,
            verification_status, content_sha256, signature_hex, sheet_json,
            created_at_us, updated_at_us
        )
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
        ON CONFLICT(character_id) DO UPDATE SET
            character_name      = excluded.character_name,
            version             = excluded.version,
            verification_status = excluded.verification_status,
            content_sha256      = excluded.content_sha256,
            signature_hex       = excluded.signature_hex,
            sheet_json          = excluded.sheet_json,
            updated_at_us       = excluded.updated_at_us
        "#,
    )
    .bind(&record.character_id)
    .bind(&record.owner_user_id)
    .bind(&record.character_name)
    .bind(record.version)
    .bind(record.verification_status.as_str())
    .bind(&record.content_sha256)
    .bind(&record.server_signature_hex)
    .bind(&sheet_json)
    .bind(record.updated_at_us)
    .bind(record.updated_at_us)
    .execute(pool)
    .await?;
    Ok(())
}

/// Loads a [`CharacterSheetRecord`] by `character_id` from SQLite `characters`.
pub async fn load_character_from_sqlite(
    pool: &SqlitePool,
    character_id: &str,
) -> Result<Option<CharacterSheetRecord>, StoreError> {
    let row = sqlx::query("SELECT sheet_json FROM characters WHERE character_id = ?1")
        .bind(character_id)
        .fetch_optional(pool)
        .await?;
    let Some(r) = row else {
        return Ok(None);
    };
    Ok(r.get_json::<CharacterSheetRecord>("sheet_json"))
}

/// Lists all character sheets owned by `owner_user_id`, ordered most-recently-updated first.
pub async fn list_owned_characters(
    pool: &SqlitePool,
    owner_user_id: &str,
) -> Result<Vec<CharacterSheetRecord>, StoreError> {
    let rows = sqlx::query(
        "SELECT sheet_json FROM characters WHERE owner_user_id = ?1 ORDER BY updated_at_us DESC",
    )
    .bind(owner_user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .filter_map(|r| r.get_json::<CharacterSheetRecord>("sheet_json"))
        .collect())
}

/// Inserts a binary character asset into `character_assets` and mirrors a PyLance compaction copy
/// (outside test runs).
pub async fn insert_character_asset(
    pool: &SqlitePool,
    character_id: &str,
    owner_user_id: &str,
    asset_kind: CharacterAssetKind,
    raw_filename: &str,
    safe_mime: &str,
    blob_data: &[u8],
) -> Result<CharacterAssetRef, StoreError> {
    let now_us = Utc::now().timestamp_micros();
    let asset_id = format!("asset_{}", Uuid::now_v7());
    let digest_hex = sha256_hex(blob_data);
    let filename = sanitize_asset_filename(raw_filename);

    let asset_ref = CharacterAssetRef {
        asset_id: asset_id.clone(),
        asset_kind,
        filename: filename.clone(),
        mime_type: safe_mime.to_string(),
        sha256_hex: digest_hex,
        size_bytes: blob_data.len() as i64,
        created_at_us: now_us,
    };

    sqlx::query(
        r#"
        INSERT INTO character_assets (
            asset_id, character_id, owner_user_id, asset_kind,
            filename, mime_type, sha256_hex, size_bytes, blob_data, created_at_us
        )
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
        "#,
    )
    .bind(&asset_ref.asset_id)
    .bind(character_id)
    .bind(owner_user_id)
    .bind(asset_ref.asset_kind.as_str())
    .bind(&asset_ref.filename)
    .bind(&asset_ref.mime_type)
    .bind(&asset_ref.sha256_hex)
    .bind(asset_ref.size_bytes)
    .bind(blob_data)
    .bind(asset_ref.created_at_us)
    .execute(pool)
    .await?;

    if !cfg!(test) {
        let assets_dir = PathBuf::from("data").join("characters").join("assets");
        if std::fs::create_dir_all(&assets_dir).is_ok() {
            let _ = std::fs::write(assets_dir.join(format!("{asset_id}_{filename}")), blob_data);
        }
    }

    Ok(asset_ref)
}

/// Stored character binary asset row loaded for HTTP serving.
#[derive(Debug, Clone)]
pub struct LoadedCharacterAsset {
    /// Account ID of the asset owner.
    pub owner_user_id: String,
    /// Asset classification (`PORTRAIT_IMAGE`, `TACTICAL_TOKEN`, `DOSSIER_PDF`, `MODEL_3D_GLB`).
    pub asset_kind: CharacterAssetKind,
    /// Original sanitized MIME type stored at upload time.
    pub raw_mime_type: String,
    /// Original sanitized filename.
    pub filename: String,
    /// Raw asset binary bytes.
    pub blob_data: Vec<u8>,
}

/// Fetches a binary character asset row from `character_assets`.
pub async fn load_character_asset(
    pool: &SqlitePool,
    character_id: &str,
    asset_id: &str,
) -> Result<Option<LoadedCharacterAsset>, StoreError> {
    let row = sqlx::query(
        "SELECT owner_user_id, asset_kind, mime_type, filename, blob_data FROM character_assets WHERE character_id = ?1 AND asset_id = ?2",
    )
    .bind(character_id)
    .bind(asset_id)
    .fetch_optional(pool)
    .await?;
    let Some(r) = row else {
        return Ok(None);
    };
    let kind_raw: String = r.try_get("asset_kind").unwrap_or_default();
    Ok(Some(LoadedCharacterAsset {
        owner_user_id: r.try_get("owner_user_id").unwrap_or_default(),
        asset_kind: CharacterAssetKind::from_code_str(&kind_raw),
        raw_mime_type: r
            .try_get("mime_type")
            .unwrap_or_else(|_| "application/octet-stream".to_string()),
        filename: r
            .try_get("filename")
            .unwrap_or_else(|_| "asset.bin".to_string()),
        blob_data: r.try_get("blob_data").unwrap_or_default(),
    }))
}

/// Returns `true` when `user_id` participates in a session where `character_id` is bound
/// (either via `session_participants.character_id` or `session_characters.character_id`).
pub async fn user_shares_session_with_character(
    pool: &SqlitePool,
    user_id: &str,
    character_id: &str,
) -> bool {
    sqlx::query_scalar::<_, i64>(
        r#"
        SELECT 1
        FROM session_participants viewer
        WHERE viewer.user_id = ?2
          AND (
            EXISTS (
              SELECT 1 FROM session_participants owner_p
              WHERE owner_p.session_id = viewer.session_id AND owner_p.character_id = ?1
            )
            OR EXISTS (
              SELECT 1 FROM session_characters sc
              WHERE sc.session_id = viewer.session_id AND sc.character_id = ?1
            )
          )
        LIMIT 1
        "#,
    )
    .bind(character_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .ok()
    .flatten()
    .is_some()
}

/// Emits a `CharacterSheetEvent` (`v5`) to Apache Iggy topic `character-sheets`, frames `.satyachar`,
/// mirrors it to local disk, and returns `(local_file_path, satyachar_base64)`.
pub async fn emit_and_mirror_character_bundle(
    storage: &EventLogRouter,
    seq: i64,
    user: &UserAccount,
    event_type: CharacterEventType,
    character: &CharacterSheetRecord,
    session_id_opt: Option<&str>,
) -> anyhow::Result<(Vec<u8>, String, String)> {
    let sid = session_id_opt
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("character-vault");
    let meta = storage.registry().build_metadata(
        seq,
        subjects::CHARACTER_SHEET,
        5,
        sid,
        SessionMode::Ttrpg,
    )?;
    let mut actor = user.as_participant(SessionRole::Player, None);
    actor.character_id = Some(character.character_id.clone());

    let ev = CharacterSheetEvent {
        metadata: meta,
        character_event_type: event_type,
        actor,
        character: character.clone(),
    };
    let framed = storage
        .registry()
        .encode_framed(subjects::CHARACTER_SHEET, 5, &ev)?;
    storage.log_character_sheet(&ev).await?;

    let local_file_path = write_local_bundle(
        LocalBundleKind::Character,
        &character.character_name,
        &character.character_id,
        &framed,
    )
    .map(|p| p.display().to_string())
    .unwrap_or_default();
    let satyachar_base64 = base64_encode(&framed);

    Ok((framed, local_file_path, satyachar_base64))
}
