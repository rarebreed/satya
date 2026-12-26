//! Campaign management and Request-to-Join SQLite persistence helpers, including atomic
//! `sqlx::Transaction` handling for request approval + campaign session provisioning.

use std::collections::HashMap;

use chrono::Utc;
use satya_schema::{
    AccountRole, CampaignSummary, CodedEnum, JoinRequestKind, JoinRequestRecord, JoinRequestStatus,
    SessionMode, SessionRole,
};
use sqlx::{Row, SqlitePool};
use uuid::Uuid;

use crate::auth::{AuthAndSessionManager, ProtectedSession, UserAccount};
use crate::crypto::hash_secret_async;
use crate::db::{DbEnum, SqliteRowExt};
use crate::error::StoreError;
use crate::portable_bundle::{SlugSeparator, slugify};
use crate::validation::{validate_description, validate_title};

/// Canonical 4-table projection for `session_join_requests` listings and lookups.
pub const JOIN_REQUEST_SELECT_SQL: &str = r#"
    SELECT r.*,
           COALESCE(s.title, r.proposed_session_title) AS session_title,
           s.session_mode,
           c.title AS campaign_title,
           u.username AS owner_username,
           u.display_name AS owner_display_name
    FROM session_join_requests r
    LEFT JOIN saved_sessions s ON s.session_id = r.session_id
    LEFT JOIN campaigns c ON c.campaign_id = r.campaign_id
    LEFT JOIN users u ON u.user_id = r.owner_user_id
"#;

/// Expires any `PENDING` or `APPROVED` join requests whose `expires_at_us <= now_us`.
pub async fn expire_stale_join_requests(pool: &SqlitePool, now_us: i64) {
    let _ = sqlx::query(
        r#"
        UPDATE session_join_requests
        SET status = 'EXPIRED', updated_at_us = ?1
        WHERE status IN ('PENDING', 'APPROVED') AND expires_at_us <= ?1
        "#,
    )
    .bind(now_us)
    .execute(pool)
    .await;
}

/// Counts active `PENDING` incoming requests owned by `owner_user_id` after expiring stale ones.
pub async fn count_pending_incoming_requests(pool: &SqlitePool, owner_user_id: &str) -> usize {
    let now_us = Utc::now().timestamp_micros();
    expire_stale_join_requests(pool, now_us).await;
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM session_join_requests WHERE owner_user_id = ?1 AND status = 'PENDING'",
    )
    .bind(owner_user_id)
    .fetch_one(pool)
    .await
    .unwrap_or(0);
    count.max(0) as usize
}

/// Decodes a [`JoinRequestRecord`] from a joined [`JOIN_REQUEST_SELECT_SQL`] row.
#[must_use]
pub fn decode_join_request_row(
    row: &sqlx::sqlite::SqliteRow,
    include_token: bool,
) -> Option<JoinRequestRecord> {
    let status = row
        .get_enum::<JoinRequestStatus>("status")
        .unwrap_or(JoinRequestStatus::Pending);
    let request_kind = row
        .get_enum::<JoinRequestKind>("request_kind")
        .unwrap_or(JoinRequestKind::JoinSession);
    let proposed_session_mode = row
        .get_opt_nonempty_str("proposed_session_mode")
        .map(|s| SessionMode::from_code_str_or_default(&s));
    let proposed_enable_ai_gm = row.get_bool("proposed_enable_ai_gm", false);
    let approval_token = if include_token && status == JoinRequestStatus::Approved {
        row.try_get::<Option<String>, _>("approval_token")
            .ok()
            .flatten()
    } else {
        None
    };
    Some(JoinRequestRecord {
        request_id: row.try_get("request_id").ok()?,
        request_kind,
        session_id: row.try_get("session_id").ok()?,
        session_title: row.try_get("session_title").ok().flatten(),
        proposed_session_mode,
        proposed_enable_ai_gm,
        campaign_id: row.try_get("campaign_id").ok().flatten(),
        campaign_title: row.try_get("campaign_title").ok().flatten(),
        owner_user_id: row.try_get("owner_user_id").ok()?,
        owner_username: row.try_get("owner_username").unwrap_or_default(),
        owner_display_name: row.try_get("owner_display_name").unwrap_or_default(),
        requester_user_id: row.try_get("requester_user_id").ok()?,
        requester_username: row.try_get("requester_username").unwrap_or_default(),
        requester_display_name: row.try_get("requester_display_name").unwrap_or_default(),
        requested_role: SessionRole::from_code_str_or_default(
            &row.try_get::<String, _>("requested_role")
                .unwrap_or_default(),
        ),
        message: row.try_get("message").ok().flatten(),
        status,
        approval_token,
        decision_note: row.try_get("decision_note").ok().flatten(),
        emailed_offline: row.get_bool("emailed_offline", false),
        created_at_us: row.try_get("created_at_us").unwrap_or(0),
        updated_at_us: row.try_get("updated_at_us").unwrap_or(0),
        expires_at_us: row.try_get("expires_at_us").unwrap_or(0),
    })
}

/// Allocates a unique campaign URL slug under `owner_user_id` (`base`, `base-2` .. `base-50`).
pub async fn allocate_unique_campaign_slug(
    pool: &SqlitePool,
    owner_user_id: &str,
    raw_input: &str,
) -> String {
    let base = slugify(raw_input, SlugSeparator::Hyphen, 48, "campaign");
    let mut candidate = base.clone();
    for suffix in 2..=50 {
        let exists: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM campaigns WHERE owner_user_id = ?1 AND slug = ?2 COLLATE NOCASE",
        )
        .bind(owner_user_id)
        .bind(&candidate)
        .fetch_one(pool)
        .await
        .unwrap_or(0);
        if exists == 0 {
            return candidate;
        }
        candidate = format!("{base}-{suffix}");
    }
    candidate
}

/// Allocates a unique session slug across `saved_sessions` and active `session_join_requests`.
pub async fn allocate_unique_session_id(pool: &SqlitePool, base_raw: &str) -> String {
    let base = slugify(base_raw, SlugSeparator::Hyphen, 48, "session");
    let mut candidate = base.clone();
    for suffix in 2..=50 {
        let sess_exists: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM saved_sessions WHERE session_id = ?1")
                .bind(&candidate)
                .fetch_one(pool)
                .await
                .unwrap_or(0);
        let req_exists: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM session_join_requests WHERE session_id = ?1 AND status IN ('PENDING', 'APPROVED')",
        )
        .bind(&candidate)
        .fetch_one(pool)
        .await
        .unwrap_or(0);
        if sess_exists == 0 && req_exists == 0 {
            return candidate;
        }
        candidate = format!("{base}-{suffix}");
    }
    candidate
}

/// Lists all campaigns owned by `owner_user_id` with per-campaign saved session counts.
pub async fn list_owned_campaigns(pool: &SqlitePool, owner_user_id: &str) -> Vec<CampaignSummary> {
    let rows = sqlx::query(
        r#"
        SELECT c.campaign_id, c.owner_user_id, c.slug, c.title, c.description,
               c.setting_pack, c.is_discoverable, c.is_archived, c.created_at_us, c.updated_at_us,
               (SELECT COUNT(*) FROM saved_sessions s WHERE s.campaign_id = c.campaign_id) AS session_count
        FROM campaigns c
        WHERE c.owner_user_id = ?1
        ORDER BY c.is_archived ASC, c.updated_at_us DESC
        "#,
    )
    .bind(owner_user_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    rows.into_iter()
        .filter_map(|row| {
            let campaign_id: String = row.try_get("campaign_id").ok()?;
            Some(CampaignSummary {
                campaign_id,
                owner_user_id: row.try_get("owner_user_id").unwrap_or_default(),
                slug: row.try_get("slug").unwrap_or_default(),
                title: row.try_get("title").unwrap_or_default(),
                description: row.try_get("description").unwrap_or_default(),
                setting_pack: row
                    .try_get("setting_pack")
                    .unwrap_or_else(|_| "awakened".to_string()),
                is_discoverable: row.get_bool("is_discoverable", true),
                is_archived: row.get_bool("is_archived", false),
                session_count: row.try_get::<i64, _>("session_count").unwrap_or(0).max(0) as usize,
                created_at_us: row.try_get("created_at_us").unwrap_or(0),
                updated_at_us: row.try_get("updated_at_us").unwrap_or(0),
            })
        })
        .collect()
}

/// Lists incoming (`for_owner = true`) or outgoing (`for_owner = false`) join requests for `user_id`.
pub async fn list_join_requests_for_user(
    pool: &SqlitePool,
    user_id: &str,
    for_owner: bool,
) -> Vec<JoinRequestRecord> {
    let now_us = Utc::now().timestamp_micros();
    expire_stale_join_requests(pool, now_us).await;
    let sql = if for_owner {
        format!(
            "{JOIN_REQUEST_SELECT_SQL} WHERE r.owner_user_id = ?1 ORDER BY CASE WHEN r.status = 'PENDING' THEN 0 ELSE 1 END, r.updated_at_us DESC LIMIT 100"
        )
    } else {
        format!(
            "{JOIN_REQUEST_SELECT_SQL} WHERE r.requester_user_id = ?1 ORDER BY r.updated_at_us DESC LIMIT 50"
        )
    };
    let rows = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(user_id)
        .fetch_all(pool)
        .await
        .unwrap_or_default();
    rows.iter()
        .filter_map(|r| decode_join_request_row(r, !for_owner))
        .collect()
}

/// Outcome returned by [`decide_join_request_tx`] containing audit metadata needed by HTTP/WS layers.
#[derive(Debug, Clone)]
pub struct JoinRequestDecisionOutcome {
    /// Updated request record reflecting the new status and (if approved) `approval_token`.
    pub record: JoinRequestRecord,
    /// Session mode of the target/provisioned session.
    pub session_mode: SessionMode,
    /// Resolved owning campaign slug when a new campaign session was provisioned.
    pub provisioned_campaign_slug: Option<String>,
    /// Owner account ID whose pending-request counter should be synced.
    pub owner_user_id: String,
    /// Requester account username.
    pub requester_username: String,
}

/// Atomically approves or denies a `PENDING` join/new-session request inside a single
/// `sqlx::Transaction`, computing any Argon2 session password hash *before* starting the transaction.
///
/// Any quota, archive, or DB failure automatically rolls back the `APPROVED` status update without
/// manual rollback statements.
pub async fn decide_join_request_tx(
    auth: &AuthAndSessionManager,
    decider: &UserAccount,
    request_id: &str,
    approve: bool,
    decision_note_raw: Option<&str>,
) -> Result<JoinRequestDecisionOutcome, StoreError> {
    let rid = request_id.trim();
    let now_us = Utc::now().timestamp_micros();
    let pool = auth.db_pool();
    expire_stale_join_requests(pool, now_us).await;

    let sql = format!("{JOIN_REQUEST_SELECT_SQL} WHERE r.request_id = ?1");
    let row = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(rid)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| StoreError::NotFound(format!("Join request '{rid}' not found")))?;

    let owner_user_id: String = row.try_get("owner_user_id").unwrap_or_default();
    if owner_user_id != decider.user_id && decider.account_role != AccountRole::Admin {
        return Err(StoreError::Forbidden(
            "Only the owning user or Admin can decide this request".to_string(),
        ));
    }

    let current_status = row
        .get_enum::<JoinRequestStatus>("status")
        .unwrap_or(JoinRequestStatus::Pending);
    if current_status != JoinRequestStatus::Pending {
        return Err(StoreError::Conflict(format!(
            "Request is already {}",
            current_status.as_str()
        )));
    }

    let mut updated_record = decode_join_request_row(&row, false)
        .ok_or_else(|| StoreError::Validation("Malformed join request row".to_string()))?;
    let session_id = updated_record.session_id.clone();
    let campaign_id = updated_record.campaign_id.clone();
    let session_mode = row
        .get_opt_nonempty_str("session_mode")
        .or_else(|| {
            updated_record
                .proposed_session_mode
                .map(|m| m.code().to_string())
        })
        .map(|s| SessionMode::from_code_str_or_default(&s))
        .unwrap_or(SessionMode::Ttrpg);

    // Pre-compute Argon2 hash and fetch owner BEFORE opening the SQLite write transaction so the
    // transaction never spans blocking CPU work.
    let precomputed_provision = if approve
        && updated_record.request_kind == JoinRequestKind::CreateSession
    {
        let sid = session_id.trim();
        if sid.is_empty() {
            return Err(StoreError::Validation(
                "session_id cannot be empty".to_string(),
            ));
        }
        if auth.sessions.read().await.contains_key(sid) {
            return Err(StoreError::Validation(format!(
                "Session '{sid}' already exists"
            )));
        }
        let cid = campaign_id.clone().ok_or_else(|| {
            StoreError::Validation("Session creation request is missing campaign_id".to_string())
        })?;
        let owner_acct = auth
            .get_user_by_id(&owner_user_id)
            .await
            .ok_or_else(|| StoreError::NotFound("Campaign owner account not found".to_string()))?;
        let random_pw = format!("satya-aprv-{}", Uuid::new_v4());
        let password_hash = hash_secret_async(random_pw).await?;
        Some((cid, owner_acct, password_hash))
    } else {
        None
    };

    let next_status = if approve {
        JoinRequestStatus::Approved
    } else {
        JoinRequestStatus::Denied
    };
    let approval_token = approve.then(|| format!("aprv_{}", Uuid::new_v4()));
    let grant_ttl_us = (auth.quotas.approval_grant_ttl_hours as i64) * 3_600_000_000;
    let expires_at_us = if approve {
        now_us + grant_ttl_us
    } else {
        row.try_get("expires_at_us").unwrap_or(now_us)
    };
    let decision_note = decision_note_raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(280).collect::<String>());

    let mut tx = pool.begin().await?;
    let claim_res = sqlx::query(
        r#"
        UPDATE session_join_requests
        SET status = ?1, approval_token = ?2, decision_note = ?3, updated_at_us = ?4, expires_at_us = ?5
        WHERE request_id = ?6 AND status = 'PENDING'
        "#,
    )
    .bind(next_status.as_str())
    .bind(&approval_token)
    .bind(&decision_note)
    .bind(now_us)
    .bind(expires_at_us)
    .bind(rid)
    .execute(&mut *tx)
    .await?;

    if claim_res.rows_affected() != 1 {
        return Err(StoreError::Conflict(
            "Request is no longer PENDING".to_string(),
        ));
    }

    let mut provisioned_campaign_slug = None;
    if let Some((cid, owner_acct, password_hash)) = precomputed_provision {
        let camp_row =
            sqlx::query("SELECT slug, is_archived FROM campaigns WHERE campaign_id = ?1")
                .bind(&cid)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or_else(|| {
                    StoreError::NotFound(format!("Campaign '{cid}' no longer exists"))
                })?;
        if camp_row.get_bool("is_archived", false) {
            return Err(StoreError::Validation(
                "Cannot create a session in an archived campaign".to_string(),
            ));
        }
        let campaign_slug: String = camp_row.try_get("slug").unwrap_or_default();

        let existing_sess: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM saved_sessions WHERE session_id = ?1")
                .bind(session_id.trim())
                .fetch_one(&mut *tx)
                .await
                .unwrap_or(0);
        if existing_sess > 0 {
            return Err(StoreError::Validation(format!(
                "Session '{}' already exists",
                session_id.trim()
            )));
        }

        let mult = if owner_acct.account_role == AccountRole::Admin {
            10
        } else {
            1
        };
        let total_limit = auth.quotas.max_total_sessions_per_gm.saturating_mul(mult);
        let total_used: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM saved_sessions WHERE COALESCE(NULLIF(owner_user_id, ''), host_user_id) = ?1",
        )
        .bind(&owner_acct.user_id)
        .fetch_one(&mut *tx)
        .await
        .unwrap_or(0);
        if (total_used.max(0) as usize) >= total_limit {
            return Err(StoreError::QuotaExceeded(format!(
                "Quota exceeded: maximum {total_limit} sessions reached (delete old sessions to reclaim quota)"
            )));
        }

        let per_camp_limit = auth.quotas.max_sessions_per_campaign.saturating_mul(mult);
        let camp_used: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM saved_sessions WHERE campaign_id = ?1")
                .bind(&cid)
                .fetch_one(&mut *tx)
                .await
                .unwrap_or(0);
        if (camp_used.max(0) as usize) >= per_camp_limit {
            return Err(StoreError::QuotaExceeded(format!(
                "Quota exceeded: campaign '{cid}' reached the limit of {per_camp_limit} sessions"
            )));
        }

        let owner_role = match session_mode {
            SessionMode::Ttrpg => SessionRole::Gm,
            SessionMode::Meeting => SessionRole::Host,
        };
        let owner_part = owner_acct.as_participant(owner_role, None);
        let title_opt = updated_record
            .session_title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        let session_obj = ProtectedSession {
            session_id: session_id.trim().to_string(),
            password_hash,
            session_mode,
            host_user_id: owner_acct.user_id.clone(),
            owner_user_id: owner_acct.user_id.clone(),
            campaign_id: Some(cid),
            title: title_opt,
            is_discoverable: true,
            allow_join_requests: true,
            roster: Default::default(),
            ai_gm_vault: None,
            active_map: None,
            gm_documents: Vec::new(),
            campaign_tag: campaign_slug.clone(),
            gm_memories: Vec::new(),
            combat_tracker: Default::default(),
            created_at_us: now_us,
        };

        sqlx::query(
            r#"
            INSERT INTO saved_sessions (
                session_id, password_hash, session_mode, host_user_id, owner_user_id,
                campaign_id, title, is_discoverable, allow_join_requests, campaign_tag,
                enable_ai_gm, ai_provider_json, active_map_json, created_at_us, updated_at_us
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, 1, ?8, ?9, NULL, NULL, ?10, ?10)
            "#,
        )
        .bind(&session_obj.session_id)
        .bind(&session_obj.password_hash)
        .bind(DbEnum(session_obj.session_mode))
        .bind(&session_obj.host_user_id)
        .bind(&session_obj.owner_user_id)
        .bind(&session_obj.campaign_id)
        .bind(&session_obj.title)
        .bind(&session_obj.campaign_tag)
        .bind(i64::from(updated_record.proposed_enable_ai_gm))
        .bind(now_us)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO session_participants (
                session_id, user_id, username, display_name, role, character_id, updated_at_us
            )
            VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6)
            "#,
        )
        .bind(&session_obj.session_id)
        .bind(&owner_part.user_id)
        .bind(&owner_part.username)
        .bind(&owner_part.display_name)
        .bind(DbEnum(owner_part.role))
        .bind(now_us)
        .execute(&mut *tx)
        .await?;

        provisioned_campaign_slug = Some(campaign_slug);
    }

    tx.commit().await?;

    updated_record.status = next_status;
    updated_record.approval_token = approval_token;
    updated_record.decision_note = decision_note;
    updated_record.updated_at_us = now_us;
    updated_record.expires_at_us = expires_at_us;

    let requester_username = updated_record.requester_username.clone();
    Ok(JoinRequestDecisionOutcome {
        record: updated_record,
        session_mode,
        provisioned_campaign_slug,
        owner_user_id,
        requester_username,
    })
}

/// Purges all SQLite rows associated with `session_id` (preserving persistent cross-session
/// NPCs/memories flagged `is_persistent = 1`).
pub async fn purge_saved_session_rows(pool: &SqlitePool, session_id: &str) {
    for sql in [
        "DELETE FROM session_join_requests WHERE session_id = ?1",
        "DELETE FROM session_participants WHERE session_id = ?1",
        "DELETE FROM session_characters WHERE session_id = ?1",
        "DELETE FROM session_event_history WHERE session_id = ?1",
        "DELETE FROM session_combat_state WHERE session_id = ?1",
        "DELETE FROM session_world_ledger WHERE session_id = ?1",
        "DELETE FROM session_ai_players WHERE session_id = ?1",
        "DELETE FROM session_npcs WHERE session_id = ?1 AND is_persistent = 0",
        "DELETE FROM gm_documents WHERE session_id = ?1",
        "DELETE FROM gm_memories WHERE session_id = ?1 AND is_persistent = 0",
        "DELETE FROM saved_sessions WHERE session_id = ?1",
    ] {
        let _ = sqlx::query(sql).bind(session_id).execute(pool).await;
    }
}

fn escape_sqlite_like(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '%' => out.push_str("\\%"),
            '_' => out.push_str("\\_"),
            _ => out.push(ch),
        }
    }
    out
}

/// Inserts a new campaign row owned by `owner_user_id` and returns its [`CampaignSummary`].
pub async fn create_campaign_in_db(
    auth: &AuthAndSessionManager,
    owner_user_id: &str,
    slug_hint: Option<&str>,
    title: &str,
    description: &str,
    setting_pack: &str,
    is_discoverable: bool,
) -> Result<CampaignSummary, StoreError> {
    let pool = auth.db_pool();
    let slug = allocate_unique_campaign_slug(pool, owner_user_id, slug_hint.unwrap_or(title)).await;
    let campaign_id = format!("camp_{}", Uuid::now_v7());
    let now_us = Utc::now().timestamp_micros();

    sqlx::query(
        r#"
        INSERT INTO campaigns (
            campaign_id, owner_user_id, slug, title, description,
            setting_pack, is_discoverable, is_archived, created_at_us, updated_at_us
        )
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8, ?9)
        "#,
    )
    .bind(&campaign_id)
    .bind(owner_user_id)
    .bind(&slug)
    .bind(title)
    .bind(description)
    .bind(setting_pack)
    .bind(i64::from(is_discoverable))
    .bind(now_us)
    .bind(now_us)
    .execute(pool)
    .await
    .map_err(|e| StoreError::Validation(format!("Failed to create campaign: {e}")))?;

    Ok(CampaignSummary {
        campaign_id,
        owner_user_id: owner_user_id.to_string(),
        slug,
        title: title.to_string(),
        description: description.to_string(),
        setting_pack: setting_pack.to_string(),
        is_discoverable,
        is_archived: false,
        session_count: 0,
        created_at_us: now_us,
        updated_at_us: now_us,
    })
}

/// Outcome returned by [`update_campaign_in_db`].
pub struct UpdatedCampaignOutcome {
    pub summary: CampaignSummary,
    pub was_archived: bool,
}

/// Updates mutable metadata and discoverability/archive state for `campaign_id`.
pub async fn update_campaign_in_db(
    auth: &AuthAndSessionManager,
    actor: &UserAccount,
    campaign_id: &str,
    title_opt: Option<&str>,
    description_opt: Option<&str>,
    is_discoverable_opt: Option<bool>,
    is_archived_opt: Option<bool>,
) -> Result<UpdatedCampaignOutcome, StoreError> {
    let cid = campaign_id.trim().to_string();
    let pool = auth.db_pool();
    let row = sqlx::query(
        "SELECT owner_user_id, slug, title, description, setting_pack, is_discoverable, is_archived, created_at_us FROM campaigns WHERE campaign_id = ?1",
    )
    .bind(&cid)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| StoreError::NotFound(format!("Campaign '{cid}' not found")))?;

    let owner_user_id: String = row.try_get("owner_user_id").unwrap_or_default();
    if owner_user_id != actor.user_id && actor.account_role != AccountRole::Admin {
        return Err(StoreError::Forbidden(
            "Only the campaign owner or Admin can modify this campaign".to_string(),
        ));
    }

    let slug: String = row.try_get("slug").unwrap_or_default();
    let title = match title_opt.map(str::trim).filter(|s| !s.is_empty()) {
        Some(t) => validate_title("Campaign title", t, 128).map_err(StoreError::Validation)?,
        None => row.try_get("title").unwrap_or_default(),
    };
    let description = match description_opt {
        Some(d) => {
            validate_description("Campaign description", d, 2048).map_err(StoreError::Validation)?
        }
        None => row.try_get("description").unwrap_or_default(),
    };
    let setting_pack: String = row.try_get("setting_pack").unwrap_or_default();
    let is_discoverable = is_discoverable_opt.unwrap_or_else(|| row.get_bool("is_discoverable", true));
    let was_archived = row.get_bool("is_archived", false);
    let is_archived = is_archived_opt.unwrap_or(was_archived);
    let created_at_us: i64 = row.try_get("created_at_us").unwrap_or(0);
    let now_us = Utc::now().timestamp_micros();

    sqlx::query(
        r#"
        UPDATE campaigns
        SET title = ?1, description = ?2, is_discoverable = ?3, is_archived = ?4, updated_at_us = ?5
        WHERE campaign_id = ?6
        "#,
    )
    .bind(&title)
    .bind(&description)
    .bind(i64::from(is_discoverable))
    .bind(i64::from(is_archived))
    .bind(now_us)
    .bind(&cid)
    .execute(pool)
    .await?;

    let session_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM saved_sessions WHERE campaign_id = ?1")
            .bind(&cid)
            .fetch_one(pool)
            .await
            .unwrap_or(0);

    Ok(UpdatedCampaignOutcome {
        summary: CampaignSummary {
            campaign_id: cid,
            owner_user_id,
            slug,
            title,
            description,
            setting_pack,
            is_discoverable,
            is_archived,
            session_count: session_count.max(0) as usize,
            created_at_us,
            updated_at_us: now_us,
        },
        was_archived,
    })
}

/// Ownership and child-session metadata verified before deleting a campaign.
pub struct DeletedCampaignInfo {
    pub owner_user_id: String,
    pub slug: String,
    pub title: String,
    pub session_ids: Vec<String>,
}

/// Verifies ownership and collects child session IDs before campaign deletion.
pub async fn inspect_campaign_for_delete(
    auth: &AuthAndSessionManager,
    actor: &UserAccount,
    campaign_id: &str,
    force: bool,
) -> Result<DeletedCampaignInfo, StoreError> {
    let cid = campaign_id.trim();
    let pool = auth.db_pool();
    let row =
        sqlx::query("SELECT owner_user_id, slug, title FROM campaigns WHERE campaign_id = ?1")
            .bind(cid)
            .fetch_optional(pool)
            .await?
            .ok_or_else(|| StoreError::NotFound(format!("Campaign '{cid}' not found")))?;

    let owner_user_id: String = row.try_get("owner_user_id").unwrap_or_default();
    let slug: String = row.try_get("slug").unwrap_or_default();
    let title: String = row.try_get("title").unwrap_or_default();

    if owner_user_id != actor.user_id && actor.account_role != AccountRole::Admin {
        return Err(StoreError::Forbidden(
            "Only the campaign owner or Admin can delete this campaign".to_string(),
        ));
    }

    let session_ids: Vec<String> =
        sqlx::query_scalar("SELECT session_id FROM saved_sessions WHERE campaign_id = ?1")
            .bind(cid)
            .fetch_all(pool)
            .await
            .unwrap_or_default();

    if !session_ids.is_empty() && !force {
        return Err(StoreError::Conflict(format!(
            "Campaign '{title}' still contains {} session(s); delete sessions first or pass ?force=true",
            session_ids.len()
        )));
    }

    Ok(DeletedCampaignInfo {
        owner_user_id,
        slug,
        title,
        session_ids,
    })
}

/// Deletes the campaign row `campaign_id` after its sessions have been purged.
pub async fn delete_campaign_row(
    auth: &AuthAndSessionManager,
    campaign_id: &str,
) -> Result<(), StoreError> {
    sqlx::query("DELETE FROM campaigns WHERE campaign_id = ?1")
        .bind(campaign_id.trim())
        .execute(auth.db_pool())
        .await?;
    Ok(())
}

/// Ownership and metadata verified before purging a saved session.
pub struct DeletedSessionInfo {
    pub owner_user_id: String,
    pub campaign_id: Option<String>,
    pub title: Option<String>,
}

/// Verifies ownership/admin rights to delete `session_id` and returns its audit metadata.
pub async fn authorize_session_delete(
    auth: &AuthAndSessionManager,
    actor: &UserAccount,
    session_id: &str,
) -> Result<DeletedSessionInfo, StoreError> {
    let sid = session_id.trim();
    let row = sqlx::query(
        "SELECT COALESCE(NULLIF(owner_user_id, ''), host_user_id) AS owner_user_id, campaign_id, title FROM saved_sessions WHERE session_id = ?1",
    )
    .bind(sid)
    .fetch_optional(auth.db_pool())
    .await?
    .ok_or_else(|| StoreError::NotFound(format!("Session '{sid}' not found")))?;

    let owner_user_id: String = row.try_get("owner_user_id").unwrap_or_default();
    let campaign_id: Option<String> = row.try_get("campaign_id").ok().flatten();
    let title: Option<String> = row.try_get("title").ok().flatten();

    if owner_user_id != actor.user_id && actor.account_role != AccountRole::Admin {
        return Err(StoreError::Forbidden(
            "Only the session owner or Admin can delete this session".to_string(),
        ));
    }

    Ok(DeletedSessionInfo {
        owner_user_id,
        campaign_id,
        title,
    })
}

/// Persisted discoverable campaign summary returned by [`search_directory_in_db`].
pub struct RawDirectoryCampaign {
    pub campaign_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub setting_pack: String,
}

/// Persisted discoverable session summary returned by [`search_directory_in_db`].
pub struct RawDirectorySession {
    pub session_id: String,
    pub session_mode: SessionMode,
    pub campaign_id: Option<String>,
    pub title: Option<String>,
    pub enable_ai_gm: bool,
    pub allow_join_requests: bool,
    pub updated_at_us: i64,
}

/// Matched GM row with discoverable campaigns and sessions returned by [`search_directory_in_db`].
pub struct RawDirectoryGm {
    pub user_id: String,
    pub username: String,
    pub display_name: String,
    pub campaigns: Vec<RawDirectoryCampaign>,
    pub sessions: Vec<RawDirectorySession>,
}

/// Caller's membership and join-request status across saved sessions.
pub struct CallerDirectoryParticipation {
    pub member_sids: Vec<String>,
    pub req_by_sid: HashMap<String, (String, JoinRequestStatus, Option<String>)>,
}

/// Queries matching GMs, their discoverable campaigns/sessions, and caller's participation state.
pub async fn search_directory_in_db(
    auth: &AuthAndSessionManager,
    caller_user_id: &str,
    raw_query: &str,
    is_email_query: bool,
) -> (Vec<RawDirectoryGm>, CallerDirectoryParticipation) {
    let pool = auth.db_pool();
    let gm_rows = if is_email_query {
        sqlx::query(
            r#"
            SELECT user_id, username, display_name
            FROM users
            WHERE email = ?1 COLLATE NOCASE
            LIMIT 5
            "#,
        )
        .bind(raw_query.to_lowercase())
        .fetch_all(pool)
        .await
        .unwrap_or_default()
    } else {
        let handle = raw_query
            .strip_prefix('@')
            .unwrap_or(raw_query)
            .trim()
            .to_lowercase();
        if handle.chars().count() < 3 {
            Vec::new()
        } else {
            let prefix_pat = format!("{}%", escape_sqlite_like(&handle));
            sqlx::query(
                r#"
                SELECT user_id, username, display_name
                FROM users
                WHERE username = ?1 COLLATE NOCASE OR username LIKE ?2 ESCAPE '\' COLLATE NOCASE
                ORDER BY CASE WHEN username = ?1 COLLATE NOCASE THEN 0 ELSE 1 END, username ASC
                LIMIT 10
                "#,
            )
            .bind(&handle)
            .bind(&prefix_pat)
            .fetch_all(pool)
            .await
            .unwrap_or_default()
        }
    };

    let member_sids: Vec<String> =
        sqlx::query_scalar("SELECT session_id FROM session_participants WHERE user_id = ?1")
            .bind(caller_user_id)
            .fetch_all(pool)
            .await
            .unwrap_or_default();

    let caller_reqs = sqlx::query(
        r#"
        SELECT session_id, request_id, status, approval_token
        FROM session_join_requests
        WHERE requester_user_id = ?1
        ORDER BY updated_at_us DESC
        "#,
    )
    .bind(caller_user_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    let mut req_by_sid: HashMap<String, (String, JoinRequestStatus, Option<String>)> =
        HashMap::new();
    for r in caller_reqs {
        let Ok(sid) = r.try_get::<String, _>("session_id") else {
            continue;
        };
        if req_by_sid.contains_key(&sid) {
            continue;
        }
        let req_id: String = r.try_get("request_id").unwrap_or_default();
        let status = r
            .get_enum::<JoinRequestStatus>("status")
            .unwrap_or(JoinRequestStatus::Pending);
        let token = if status == JoinRequestStatus::Approved {
            r.try_get::<Option<String>, _>("approval_token")
                .ok()
                .flatten()
        } else {
            None
        };
        req_by_sid.insert(sid, (req_id, status, token));
    }

    let mut gms = Vec::with_capacity(gm_rows.len());
    for gm_row in gm_rows {
        let Ok(gm_uid) = gm_row.try_get::<String, _>("user_id") else {
            continue;
        };
        let gm_username: String = gm_row.try_get("username").unwrap_or_default();
        let gm_display_name: String = gm_row.try_get("display_name").unwrap_or_default();

        let camp_rows = sqlx::query(
            r#"
            SELECT campaign_id, slug, title, description, setting_pack
            FROM campaigns
            WHERE owner_user_id = ?1 AND is_discoverable = 1 AND is_archived = 0
            ORDER BY updated_at_us DESC
            "#,
        )
        .bind(&gm_uid)
        .fetch_all(pool)
        .await
        .unwrap_or_default();

        let campaigns = camp_rows
            .into_iter()
            .filter_map(|crow| {
                Some(RawDirectoryCampaign {
                    campaign_id: crow.try_get::<String, _>("campaign_id").ok()?,
                    slug: crow.try_get("slug").unwrap_or_default(),
                    title: crow.try_get("title").unwrap_or_default(),
                    description: crow.try_get("description").unwrap_or_default(),
                    setting_pack: crow
                        .try_get("setting_pack")
                        .unwrap_or_else(|_| "awakened".to_string()),
                })
            })
            .collect();

        let sess_rows = sqlx::query(
            r#"
            SELECT session_id, session_mode, campaign_id, title, enable_ai_gm,
                   allow_join_requests, updated_at_us
            FROM saved_sessions
            WHERE COALESCE(NULLIF(owner_user_id, ''), host_user_id) = ?1
              AND is_discoverable = 1
            ORDER BY updated_at_us DESC
            "#,
        )
        .bind(&gm_uid)
        .fetch_all(pool)
        .await
        .unwrap_or_default();

        let sessions = sess_rows
            .into_iter()
            .filter_map(|srow| {
                let session_id = srow.try_get::<String, _>("session_id").ok()?;
                let mode_str: String = srow.try_get("session_mode").unwrap_or_default();
                Some(RawDirectorySession {
                    session_id,
                    session_mode: SessionMode::from_code_str_or_default(&mode_str),
                    campaign_id: srow.get_opt_nonempty_str("campaign_id"),
                    title: srow.get_opt_nonempty_str("title"),
                    enable_ai_gm: srow.get_bool("enable_ai_gm", false),
                    allow_join_requests: srow.get_bool("allow_join_requests", true),
                    updated_at_us: srow.try_get("updated_at_us").unwrap_or(0),
                })
            })
            .collect();

        gms.push(RawDirectoryGm {
            user_id: gm_uid,
            username: gm_username,
            display_name: gm_display_name,
            campaigns,
            sessions,
        });
    }

    (
        gms,
        CallerDirectoryParticipation {
            member_sids,
            req_by_sid,
        },
    )
}

/// Resolved target metadata validated by [`prepare_join_session_request`].
pub struct JoinSessionTarget {
    pub session_mode: SessionMode,
    pub owner_user_id: String,
    pub owner_username: String,
    pub owner_display_name: String,
    pub owner_email: Option<String>,
    pub campaign_id: Option<String>,
    pub campaign_title: Option<String>,
    pub session_title: Option<String>,
}

/// Expires stale join requests and validates target `session_id` eligibility for a join request.
pub async fn prepare_join_session_request(
    auth: &AuthAndSessionManager,
    caller_user_id: &str,
    session_id: &str,
) -> Result<JoinSessionTarget, StoreError> {
    let pool = auth.db_pool();
    let sid = session_id.trim();
    let now_us = Utc::now().timestamp_micros();
    expire_stale_join_requests(pool, now_us).await;

    let sess_row = sqlx::query(
        r#"
        SELECT s.session_mode,
               COALESCE(NULLIF(s.owner_user_id, ''), s.host_user_id) AS owner_user_id,
               s.campaign_id,
               s.title AS session_title,
               s.is_discoverable,
               s.allow_join_requests,
               c.title AS campaign_title,
               u.username AS owner_username,
               u.display_name AS owner_display_name,
               u.email AS owner_email
        FROM saved_sessions s
        LEFT JOIN campaigns c ON c.campaign_id = s.campaign_id
        JOIN users u ON u.user_id = COALESCE(NULLIF(s.owner_user_id, ''), s.host_user_id)
        WHERE s.session_id = ?1
        "#,
    )
    .bind(sid)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| StoreError::NotFound(format!("Session '{sid}' does not exist")))?;

    let session_mode = SessionMode::from_code_str_or_default(
        &sess_row
            .try_get::<String, _>("session_mode")
            .unwrap_or_default(),
    );
    let owner_user_id: String = sess_row.try_get("owner_user_id").unwrap_or_default();
    let owner_username: String = sess_row.try_get("owner_username").unwrap_or_default();
    let owner_display_name: String = sess_row.try_get("owner_display_name").unwrap_or_default();
    let owner_email = sess_row.get_opt_nonempty_str("owner_email");
    let campaign_id: Option<String> = sess_row.try_get("campaign_id").ok().flatten();
    let campaign_title: Option<String> = sess_row.try_get("campaign_title").ok().flatten();
    let session_title: Option<String> = sess_row.try_get("session_title").ok().flatten();
    let is_discoverable = sess_row.get_bool("is_discoverable", true);
    let allow_join_requests = sess_row.get_bool("allow_join_requests", true);

    if !is_discoverable {
        let is_participant: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM session_participants WHERE session_id = ?1 AND user_id = ?2",
        )
        .bind(sid)
        .bind(caller_user_id)
        .fetch_one(pool)
        .await
        .unwrap_or(0);
        if is_participant == 0 {
            return Err(StoreError::Forbidden(
                "This session is private and does not accept join requests".to_string(),
            ));
        }
    }
    if !allow_join_requests {
        return Err(StoreError::Forbidden(
            "This session is invite-password only and does not accept join requests".to_string(),
        ));
    }
    if owner_user_id == caller_user_id {
        return Err(StoreError::Validation(
            "You own this session; resume it directly".to_string(),
        ));
    }

    let already_pending: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM session_join_requests WHERE session_id = ?1 AND requester_user_id = ?2 AND status = 'PENDING'",
    )
    .bind(sid)
    .bind(caller_user_id)
    .fetch_one(pool)
    .await
    .unwrap_or(0);
    if already_pending > 0 {
        return Err(StoreError::Conflict(
            "You already have a pending join request for this session".to_string(),
        ));
    }

    Ok(JoinSessionTarget {
        session_mode,
        owner_user_id,
        owner_username,
        owner_display_name,
        owner_email,
        campaign_id,
        campaign_title,
        session_title,
    })
}

/// Resolved campaign metadata validated by [`prepare_campaign_session_request`].
pub struct CampaignSessionRequestTarget {
    pub slug: String,
    pub campaign_title: String,
    pub owner_user_id: String,
    pub owner_username: String,
    pub owner_display_name: String,
    pub owner_email: Option<String>,
}

/// Expires stale join requests and validates `campaign_id` eligibility for a session-creation request.
pub async fn prepare_campaign_session_request(
    auth: &AuthAndSessionManager,
    caller_user_id: &str,
    campaign_id: &str,
) -> Result<CampaignSessionRequestTarget, StoreError> {
    let pool = auth.db_pool();
    let cid = campaign_id.trim();
    let now_us = Utc::now().timestamp_micros();
    expire_stale_join_requests(pool, now_us).await;

    let camp_row = sqlx::query(
        r#"
        SELECT c.campaign_id, c.slug, c.title AS campaign_title,
               c.is_discoverable, c.is_archived, c.owner_user_id,
               u.username AS owner_username,
               u.display_name AS owner_display_name,
               u.email AS owner_email
        FROM campaigns c
        JOIN users u ON u.user_id = c.owner_user_id
        WHERE c.campaign_id = ?1
        "#,
    )
    .bind(cid)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| StoreError::NotFound(format!("Campaign '{cid}' not found")))?;

    let owner_user_id: String = camp_row.try_get("owner_user_id").unwrap_or_default();
    if owner_user_id == caller_user_id {
        return Err(StoreError::Validation(
            "You own this campaign; create the session directly".to_string(),
        ));
    }
    if camp_row.get_bool("is_archived", false) {
        return Err(StoreError::Validation(
            "Cannot request a new session in an archived campaign".to_string(),
        ));
    }
    if !camp_row.get_bool("is_discoverable", true) {
        return Err(StoreError::Forbidden(
            "This campaign is private and does not accept session requests".to_string(),
        ));
    }

    Ok(CampaignSessionRequestTarget {
        slug: camp_row.try_get("slug").unwrap_or_default(),
        campaign_title: camp_row.try_get("campaign_title").unwrap_or_default(),
        owner_user_id,
        owner_username: camp_row.try_get("owner_username").unwrap_or_default(),
        owner_display_name: camp_row.try_get("owner_display_name").unwrap_or_default(),
        owner_email: camp_row.get_opt_nonempty_str("owner_email"),
    })
}

/// Parameters for [`insert_join_request_in_db`].
pub struct InsertJoinRequestParams<'a> {
    pub request_kind: JoinRequestKind,
    pub session_id: &'a str,
    pub session_title: Option<&'a str>,
    pub proposed_session_mode: Option<SessionMode>,
    pub proposed_enable_ai_gm: bool,
    pub campaign_id: Option<&'a str>,
    pub campaign_title: Option<&'a str>,
    pub owner_user_id: &'a str,
    pub owner_username: &'a str,
    pub owner_display_name: &'a str,
    pub requester: &'a UserAccount,
    pub requested_role: SessionRole,
    pub clean_message: Option<&'a str>,
    pub ttl_hours: u64,
}

/// Persists a `PENDING` join or campaign-session request in `session_join_requests`.
pub async fn insert_join_request_in_db(
    auth: &AuthAndSessionManager,
    p: InsertJoinRequestParams<'_>,
) -> Result<JoinRequestRecord, StoreError> {
    let now_us = Utc::now().timestamp_micros();
    let request_id = format!("jreq_{}", Uuid::now_v7());
    let expires_at_us = now_us + (p.ttl_hours as i64) * 3_600_000_000;
    let proposed_mode_db = p.proposed_session_mode.map(|m| m.code());

    if let Err(e) = sqlx::query(
        r#"
        INSERT INTO session_join_requests (
            request_id, request_kind, session_id, proposed_session_title,
            proposed_session_mode, proposed_enable_ai_gm, campaign_id, owner_user_id,
            requester_user_id, requester_username, requester_display_name,
            requested_role, message, status, approval_token, decision_note,
            emailed_offline, created_at_us, updated_at_us, expires_at_us
        )
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 'PENDING', NULL, NULL, 0, ?14, ?15, ?16)
        "#,
    )
    .bind(&request_id)
    .bind(DbEnum(p.request_kind))
    .bind(p.session_id)
    .bind(p.session_title)
    .bind(proposed_mode_db)
    .bind(i64::from(p.proposed_enable_ai_gm))
    .bind(p.campaign_id)
    .bind(p.owner_user_id)
    .bind(&p.requester.user_id)
    .bind(&p.requester.username)
    .bind(&p.requester.display_name)
    .bind(p.requested_role.code())
    .bind(p.clean_message)
    .bind(now_us)
    .bind(now_us)
    .bind(expires_at_us)
    .execute(auth.db_pool())
    .await
    {
        if e.to_string().contains("UNIQUE constraint failed") {
            return Err(StoreError::Conflict(
                "You already have a pending join request for this session".to_string(),
            ));
        }
        return Err(StoreError::Internal(anyhow::anyhow!(
            "Failed to persist request: {e}"
        )));
    }

    Ok(JoinRequestRecord {
        request_id,
        request_kind: p.request_kind,
        session_id: p.session_id.to_string(),
        session_title: p.session_title.map(ToOwned::to_owned),
        proposed_session_mode: p.proposed_session_mode,
        proposed_enable_ai_gm: p.proposed_enable_ai_gm,
        campaign_id: p.campaign_id.map(ToOwned::to_owned),
        campaign_title: p.campaign_title.map(ToOwned::to_owned),
        owner_user_id: p.owner_user_id.to_string(),
        owner_username: p.owner_username.to_string(),
        owner_display_name: p.owner_display_name.to_string(),
        requester_user_id: p.requester.user_id.clone(),
        requester_username: p.requester.username.clone(),
        requester_display_name: p.requester.display_name.clone(),
        requested_role: p.requested_role,
        message: p.clean_message.map(ToOwned::to_owned),
        status: JoinRequestStatus::Pending,
        approval_token: None,
        decision_note: None,
        emailed_offline: false,
        created_at_us: now_us,
        updated_at_us: now_us,
        expires_at_us,
    })
}

/// Marks `emailed_offline = 1` on `session_join_requests` for `request_id`.
pub async fn mark_join_request_emailed_offline(auth: &AuthAndSessionManager, request_id: &str) {
    let _ = sqlx::query("UPDATE session_join_requests SET emailed_offline = 1 WHERE request_id = ?1")
        .bind(request_id)
        .execute(auth.db_pool())
        .await;
}

/// Audit metadata returned by [`cancel_join_request_in_db`].
pub struct CancelledJoinRequestInfo {
    pub session_id: String,
    pub owner_user_id: String,
    pub campaign_id: Option<String>,
    pub requested_role: SessionRole,
}

/// Cancels a caller-owned `PENDING` join request in SQLite and returns its audit metadata.
pub async fn cancel_join_request_in_db(
    auth: &AuthAndSessionManager,
    actor: &UserAccount,
    request_id: &str,
) -> Result<CancelledJoinRequestInfo, StoreError> {
    let rid = request_id.trim();
    let pool = auth.db_pool();
    let now_us = Utc::now().timestamp_micros();

    let row = sqlx::query(
        "SELECT session_id, campaign_id, owner_user_id, requester_user_id, requested_role, status FROM session_join_requests WHERE request_id = ?1",
    )
    .bind(rid)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| StoreError::NotFound(format!("Join request '{rid}' not found")))?;

    let requester_uid: String = row.try_get("requester_user_id").unwrap_or_default();
    if requester_uid != actor.user_id && actor.account_role != AccountRole::Admin {
        return Err(StoreError::Forbidden(
            "Only the requester can cancel this join request".to_string(),
        ));
    }
    let status = row
        .get_enum::<JoinRequestStatus>("status")
        .unwrap_or(JoinRequestStatus::Pending);
    if status != JoinRequestStatus::Pending {
        return Err(StoreError::Conflict(
            "Only PENDING join requests can be cancelled".to_string(),
        ));
    }

    let cancel_res = sqlx::query(
        "UPDATE session_join_requests SET status = 'CANCELLED', updated_at_us = ?1 WHERE request_id = ?2 AND status = 'PENDING'",
    )
    .bind(now_us)
    .bind(rid)
    .execute(pool)
    .await?;
    if cancel_res.rows_affected() != 1 {
        return Err(StoreError::Conflict(
            "Only PENDING join requests can be cancelled".to_string(),
        ));
    }

    Ok(CancelledJoinRequestInfo {
        session_id: row.try_get("session_id").unwrap_or_default(),
        owner_user_id: row.try_get("owner_user_id").unwrap_or_default(),
        campaign_id: row.try_get("campaign_id").ok().flatten(),
        requested_role: SessionRole::from_code_str_or_default(
            &row.try_get::<String, _>("requested_role")
                .unwrap_or_default(),
        ),
    })
}
