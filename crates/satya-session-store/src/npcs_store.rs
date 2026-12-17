//! SQLite persistence and redaction helpers for persistent Session NPCs (`session_npcs`)
//! and their cross-table cascades (`characters`, `session_characters`, `gm_memories`).

use std::collections::HashSet;

use satya_schema::{CharacterSheetRecord, SessionNpcEntry};
use sqlx::{Row, SqlitePool};

use crate::AuthAndSessionManager;
use crate::db::SqliteRowExt;

/// Canonical column projection for `session_npcs` queries.
pub const NPC_SELECT_COLS: &str = "character_id, character_name, callsign_or_role, age_years, public_summary, apparent_condition, gm_secret_dossier, psyche_json, top_skills_json, sheet_json, is_persistent, disposition, faction_id, immediate_agenda, core_drive, dual_psyche_wedge_hint";

/// Inserts or updates a row in `session_npcs` for `(sid, campaign_tag, owner_uid)`.
pub async fn upsert_session_npc_row(
    pool: &SqlitePool,
    sid: &str,
    campaign_tag: &str,
    owner_uid: &str,
    entry: &SessionNpcEntry,
    now_us: i64,
) -> anyhow::Result<()> {
    let psyche_json = serde_json::to_string(&entry.psyche_summary).unwrap_or_default();
    let top_skills_json = serde_json::to_string(&entry.top_skills).unwrap_or_default();
    let sheet_json = entry
        .gm_character
        .as_ref()
        .and_then(|c| serde_json::to_string(c).ok())
        .unwrap_or_default();
    sqlx::query(
        r#"
        INSERT INTO session_npcs (
            character_id, session_id, campaign_tag, owner_user_id,
            character_name, callsign_or_role, age_years, public_summary,
            apparent_condition, gm_secret_dossier, psyche_json, top_skills_json,
            sheet_json, is_persistent, updated_at_us,
            disposition, faction_id, immediate_agenda, core_drive, dual_psyche_wedge_hint
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)
        ON CONFLICT(session_id, character_id) DO UPDATE SET
            campaign_tag = CASE WHEN excluded.campaign_tag != '' THEN excluded.campaign_tag ELSE session_npcs.campaign_tag END,
            character_name = excluded.character_name,
            callsign_or_role = excluded.callsign_or_role,
            age_years = excluded.age_years,
            public_summary = excluded.public_summary,
            apparent_condition = excluded.apparent_condition,
            gm_secret_dossier = excluded.gm_secret_dossier,
            psyche_json = excluded.psyche_json,
            top_skills_json = excluded.top_skills_json,
            sheet_json = CASE WHEN excluded.sheet_json != '' THEN excluded.sheet_json ELSE session_npcs.sheet_json END,
            is_persistent = excluded.is_persistent,
            updated_at_us = excluded.updated_at_us,
            disposition = excluded.disposition,
            faction_id = COALESCE(excluded.faction_id, session_npcs.faction_id),
            immediate_agenda = excluded.immediate_agenda,
            core_drive = COALESCE(excluded.core_drive, session_npcs.core_drive),
            dual_psyche_wedge_hint = COALESCE(excluded.dual_psyche_wedge_hint, session_npcs.dual_psyche_wedge_hint)
        WHERE session_npcs.owner_user_id = excluded.owner_user_id
        "#,
    )
    .bind(&entry.character_id)
    .bind(sid)
    .bind(campaign_tag)
    .bind(owner_uid)
    .bind(&entry.character_name)
    .bind(&entry.callsign_or_role)
    .bind(entry.age_years)
    .bind(&entry.public_summary)
    .bind(&entry.apparent_condition)
    .bind(entry.gm_secret_dossier.as_deref().unwrap_or(""))
    .bind(&psyche_json)
    .bind(&top_skills_json)
    .bind(&sheet_json)
    .bind(i32::from(entry.is_persistent))
    .bind(now_us)
    .bind(&entry.disposition)
    .bind(&entry.faction_id)
    .bind(&entry.immediate_agenda)
    .bind(&entry.core_drive)
    .bind(&entry.dual_psyche_wedge_hint)
    .execute(pool)
    .await?;
    Ok(())
}

/// Finds existing `character_id`s matching `character_name` in `sid` or owner-scoped persistent
/// `campaign_tag`, ordered most-recently-updated first.
pub async fn find_npc_ids_by_name(
    pool: &SqlitePool,
    sid: &str,
    campaign_tag: &str,
    owner_uid: Option<&str>,
    character_name: &str,
) -> Vec<String> {
    if let Some(uid) = owner_uid {
        sqlx::query_scalar::<_, String>(
            r#"
            SELECT character_id FROM session_npcs
            WHERE (session_id = ?1
                   OR (campaign_tag = ?2 COLLATE NOCASE AND is_persistent = 1 AND owner_user_id = ?4))
              AND LOWER(TRIM(character_name)) = LOWER(TRIM(?3))
            ORDER BY updated_at_us DESC
            "#,
        )
        .bind(sid)
        .bind(campaign_tag)
        .bind(character_name)
        .bind(uid)
        .fetch_all(pool)
        .await
        .unwrap_or_default()
    } else {
        sqlx::query_scalar::<_, String>(
            r#"
            SELECT character_id FROM session_npcs
            WHERE session_id = ?1
              AND LOWER(TRIM(character_name)) = LOWER(TRIM(?2))
            ORDER BY updated_at_us DESC
            "#,
        )
        .bind(sid)
        .bind(character_name)
        .fetch_all(pool)
        .await
        .unwrap_or_default()
    }
}

/// Binds a stamped NPC [`CharacterSheetRecord`] into `characters` and `session_characters`
/// (`npc:<character_id>`).
pub async fn upsert_npc_sheet_binding(
    pool: &SqlitePool,
    sid: &str,
    ch: &CharacterSheetRecord,
    now_us: i64,
) -> anyhow::Result<()> {
    let sheet_json = serde_json::to_string(ch)?;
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
        WHERE characters.owner_user_id = excluded.owner_user_id
        "#,
    )
    .bind(&ch.character_id)
    .bind(&ch.owner_user_id)
    .bind(&ch.character_name)
    .bind(ch.version)
    .bind(ch.verification_status.as_str())
    .bind(&ch.content_sha256)
    .bind(&ch.server_signature_hex)
    .bind(&sheet_json)
    .bind(now_us)
    .bind(now_us)
    .execute(pool)
    .await?;

    let npc_slot_user_id = format!("npc:{}", ch.character_id);
    sqlx::query(
        r#"
        INSERT INTO session_characters (session_id, user_id, character_id, updated_at_us)
        VALUES (?1, ?2, ?3, ?4)
        ON CONFLICT(session_id, user_id) DO UPDATE SET
            character_id  = excluded.character_id,
            updated_at_us = excluded.updated_at_us
        "#,
    )
    .bind(sid)
    .bind(&npc_slot_user_id)
    .bind(&ch.character_id)
    .bind(now_us)
    .execute(pool)
    .await?;
    Ok(())
}

/// Fetches a single NPC row `(row_session_id, row_campaign_tag, SessionNpcEntry)` by `character_id`
/// scoped to `sid` (or owner-matched persistent `campaign_tag`) for editing (`can_see_gm = true`).
pub async fn load_npc_row_for_edit(
    pool: &SqlitePool,
    sid: &str,
    owner_uid: Option<&str>,
    character_id: &str,
) -> Option<(String, String, SessionNpcEntry)> {
    let row = if let Some(uid) = owner_uid {
        let sql = format!(
            "SELECT session_id, campaign_tag, {NPC_SELECT_COLS} FROM session_npcs WHERE character_id = ?1 AND (session_id = ?2 OR (campaign_tag = ?2 COLLATE NOCASE AND owner_user_id = ?3)) LIMIT 1"
        );
        sqlx::query(&sql)
            .bind(character_id)
            .bind(sid)
            .bind(uid)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten()?
    } else {
        let sql = format!(
            "SELECT session_id, campaign_tag, {NPC_SELECT_COLS} FROM session_npcs WHERE character_id = ?1 AND session_id = ?2 LIMIT 1"
        );
        sqlx::query(&sql)
            .bind(character_id)
            .bind(sid)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten()?
    };
    let r_sid = row
        .get_opt_nonempty_str("session_id")
        .unwrap_or_else(|| sid.to_string());
    let r_ctag = row
        .get_opt_nonempty_str("campaign_tag")
        .unwrap_or_else(|| sid.to_string());
    Some((r_sid, r_ctag, decode_npc_row(&row, true)))
}

/// Propagates `is_persistent` across all same-name NPC rows owned by `owner_uid` in `sid` / `campaign_tag`.
pub async fn sync_npc_persistence_by_name(
    pool: &SqlitePool,
    sid: &str,
    owner_uid: Option<&str>,
    character_name: &str,
    is_persistent: bool,
) -> anyhow::Result<()> {
    if let Some(uid) = owner_uid {
        sqlx::query(
            "UPDATE session_npcs SET is_persistent = ?1 WHERE LOWER(TRIM(character_name)) = LOWER(TRIM(?2)) AND (session_id = ?3 OR (campaign_tag = ?3 COLLATE NOCASE AND owner_user_id = ?4))",
        )
        .bind(i32::from(is_persistent))
        .bind(character_name)
        .bind(sid)
        .bind(uid)
        .execute(pool)
        .await?;
    } else {
        sqlx::query(
            "UPDATE session_npcs SET is_persistent = ?1 WHERE LOWER(TRIM(character_name)) = LOWER(TRIM(?2)) AND session_id = ?3",
        )
        .bind(i32::from(is_persistent))
        .bind(character_name)
        .bind(sid)
        .execute(pool)
        .await?;
    }
    Ok(())
}

/// Finds `character_id` plus any same-name duplicate NPC rows in `sid` for cascade deletion.
pub async fn collect_npc_delete_targets(
    pool: &SqlitePool,
    sid: &str,
    owner_uid: Option<&str>,
    character_id: &str,
) -> Vec<String> {
    let mut target_ids = vec![character_id.to_string()];
    let npc_name_opt = if let Some(uid) = owner_uid {
        sqlx::query_scalar::<_, String>(
            "SELECT character_name FROM session_npcs WHERE character_id = ?1 AND (session_id = ?2 OR (campaign_tag = ?2 COLLATE NOCASE AND owner_user_id = ?3)) LIMIT 1",
        )
        .bind(character_id)
        .bind(sid)
        .bind(uid)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
    } else {
        sqlx::query_scalar::<_, String>(
            "SELECT character_name FROM session_npcs WHERE character_id = ?1 AND session_id = ?2 LIMIT 1",
        )
        .bind(character_id)
        .bind(sid)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
    };
    if let Some(npc_name) = npc_name_opt {
        let dup_ids = if let Some(uid) = owner_uid {
            sqlx::query_scalar::<_, String>(
                "SELECT character_id FROM session_npcs WHERE LOWER(TRIM(character_name)) = LOWER(TRIM(?1)) AND (session_id = ?2 OR (campaign_tag = ?2 COLLATE NOCASE AND owner_user_id = ?3))",
            )
            .bind(&npc_name)
            .bind(sid)
            .bind(uid)
            .fetch_all(pool)
            .await
            .unwrap_or_default()
        } else {
            sqlx::query_scalar::<_, String>(
                "SELECT character_id FROM session_npcs WHERE LOWER(TRIM(character_name)) = LOWER(TRIM(?1)) AND session_id = ?2",
            )
            .bind(&npc_name)
            .bind(sid)
            .fetch_all(pool)
            .await
            .unwrap_or_default()
        };
        for id in dup_ids {
            if !target_ids.contains(&id) {
                target_ids.push(id);
            }
        }
    }
    target_ids
}

/// Deletes an NPC record from `session_npcs`, cascades to `session_characters` and orphaned
/// `characters` (`npc_*`), and deletes its companion `mem_<character_id>` GM Memory note.
pub async fn delete_npc_records_by_id(
    auth: &AuthAndSessionManager,
    sid: &str,
    owner_uid: Option<&str>,
    caller_uid: Option<&str>,
    is_gm_service: bool,
    character_id: &str,
) -> bool {
    let pool = auth.db_pool();
    let deleted = if let Some(uid) = owner_uid {
        sqlx::query(
            "DELETE FROM session_npcs WHERE character_id = ?1 AND (session_id = ?2 OR (campaign_tag = ?2 COLLATE NOCASE AND owner_user_id = ?3))",
        )
        .bind(character_id)
        .bind(sid)
        .bind(uid)
        .execute(pool)
        .await
        .map(|r| r.rows_affected() > 0)
        .unwrap_or(false)
    } else {
        sqlx::query("DELETE FROM session_npcs WHERE character_id = ?1 AND session_id = ?2")
            .bind(character_id)
            .bind(sid)
            .execute(pool)
            .await
            .map(|r| r.rows_affected() > 0)
            .unwrap_or(false)
    };
    let _ = sqlx::query(
        "DELETE FROM session_characters WHERE session_id = ?1 AND (user_id = ?2 OR character_id = ?3)",
    )
    .bind(sid)
    .bind(format!("npc:{character_id}"))
    .bind(character_id)
    .execute(pool)
    .await;
    if deleted {
        let _ = sqlx::query(
            "DELETE FROM characters WHERE character_id = ?1 AND character_id LIKE 'npc_%' AND NOT EXISTS(SELECT 1 FROM session_npcs n WHERE n.character_id = ?1)",
        )
        .bind(character_id)
        .execute(pool)
        .await;
    }
    let _ = auth
        .delete_session_gm_memory(
            sid,
            caller_uid,
            is_gm_service,
            &format!("mem_{character_id}"),
        )
        .await;
    deleted
}

/// Strips GM-only statblock/dossier fields from `entry` when `can_see_gm == false`.
#[must_use]
pub fn redact_npc_entry_for_viewer(
    mut entry: SessionNpcEntry,
    can_see_gm: bool,
) -> SessionNpcEntry {
    if !can_see_gm {
        entry.gm_character = None;
        entry.psyche_summary.clear();
        entry.top_skills.clear();
        entry.gm_secret_dossier = None;
        entry.immediate_agenda = None;
        entry.core_drive = None;
        entry.dual_psyche_wedge_hint = None;
    }
    entry
}

/// Decodes a [`SessionNpcEntry`] from a `session_npcs` SQLite row and applies GM-secret redaction.
#[must_use]
pub fn decode_npc_row(row: &sqlx::sqlite::SqliteRow, can_see_gm: bool) -> SessionNpcEntry {
    let character_id: String = row.try_get("character_id").unwrap_or_default();
    let character_name: String = row.try_get("character_name").unwrap_or_default();
    let callsign_or_role: String = row.try_get("callsign_or_role").unwrap_or_default();
    let age_years: i32 = row.try_get("age_years").unwrap_or(26);
    let public_summary: String = row.try_get("public_summary").unwrap_or_default();
    let apparent_condition: String = row.try_get("apparent_condition").unwrap_or_default();
    let gm_secret_dossier = row.get_opt_nonempty_str("gm_secret_dossier");
    let psyche_summary: Vec<String> = row.get_json("psyche_json").unwrap_or_default();
    let top_skills: Vec<String> = row.get_json("top_skills_json").unwrap_or_default();
    let gm_character: Option<CharacterSheetRecord> = row.get_json("sheet_json");
    let is_persistent = row.get_bool("is_persistent", true);

    redact_npc_entry_for_viewer(
        SessionNpcEntry {
            character_id,
            character_name,
            callsign_or_role,
            age_years,
            public_summary,
            apparent_condition,
            is_persistent,
            gm_character,
            psyche_summary,
            top_skills,
            gm_secret_dossier,
            disposition: row.try_get("disposition").ok().flatten(),
            faction_id: row.try_get("faction_id").ok().flatten(),
            immediate_agenda: row.try_get("immediate_agenda").ok().flatten(),
            core_drive: row.try_get("core_drive").ok().flatten(),
            dual_psyche_wedge_hint: row.try_get("dual_psyche_wedge_hint").ok().flatten(),
        },
        can_see_gm,
    )
}

/// Queries all deduplicated session/campaign NPC rows for `sid`, scoping `campaign_tag`
/// matches to `owner_uid` and applying `can_see_gm` redaction.
pub async fn query_session_npc_rows(
    pool: &SqlitePool,
    sid: &str,
    owner_uid: Option<&str>,
    can_see_gm: bool,
) -> anyhow::Result<Vec<SessionNpcEntry>> {
    let rows = if let Some(uid) = owner_uid {
        let sql = format!(
            "SELECT {NPC_SELECT_COLS} FROM session_npcs WHERE session_id = ?1 OR (campaign_tag = ?1 COLLATE NOCASE AND is_persistent = 1 AND owner_user_id = ?2) ORDER BY updated_at_us DESC"
        );
        sqlx::query(&sql).bind(sid).bind(uid).fetch_all(pool).await?
    } else {
        let sql = format!(
            "SELECT {NPC_SELECT_COLS} FROM session_npcs WHERE session_id = ?1 ORDER BY updated_at_us DESC"
        );
        sqlx::query(&sql).bind(sid).fetch_all(pool).await?
    };

    let mut seen_names = HashSet::new();
    let mut npcs = Vec::with_capacity(rows.len());
    for row in &rows {
        let entry = decode_npc_row(row, can_see_gm);
        let key = entry.character_name.trim().to_ascii_lowercase();
        if key.is_empty() || seen_names.insert(key) {
            npcs.push(entry);
        }
    }
    Ok(npcs)
}
