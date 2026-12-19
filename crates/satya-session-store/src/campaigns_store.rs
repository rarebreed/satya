//! Campaign management and Request-to-Join SQLite persistence helpers, including atomic
//! `sqlx::Transaction` handling for request approval + campaign session provisioning.

use chrono::Utc;
use satya_schema::{
    AccountRole, CampaignSummary, JoinRequestKind, JoinRequestRecord, JoinRequestStatus,
    SessionMode, SessionRole,
};
use sqlx::{Row, SqlitePool};
use uuid::Uuid;

use crate::auth::{AuthAndSessionManager, ProtectedSession, UserAccount};
use crate::crypto::hash_secret_async;
use crate::db::{DbEnum, SqliteRowExt};
use crate::error::StoreError;
use crate::portable_bundle::{SlugSeparator, slugify};
use crate::session_store::{session_mode_from_db, session_role_from_db};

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
        .map(|s| session_mode_from_db(&s));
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
        requested_role: session_role_from_db(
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
        .map(|s| session_mode_from_db(&s))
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
