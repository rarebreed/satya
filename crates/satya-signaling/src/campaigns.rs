//! GM-owned Campaign management, privacy-preserving GM directory search,
//! Request-to-Join lifecycle (live WebSocket + offline email + user-bound approval grants),
//! and account quota endpoints.
//!
//! Account notification WebSockets live in [`crate::ws_notifications`].

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::Utc;
use satya_schema::{
    AccountQuotaUsage, AccountRole, AccountWsPacket, CampaignDirectoryEvent,
    CampaignDirectoryEventType, CampaignListResponse, CampaignSummary, CancelJoinRequestResponse,
    CreateCampaignRequest, CreateCampaignSessionRequestBody, CreateJoinRequestBody,
    DecideJoinRequestBody, DeleteCampaignResponse, DeleteSessionResponse, DeliveryChannel,
    DirectoryCampaignEntry, DirectoryGmEntry, DirectoryMembershipStatus, DirectorySearchResponse,
    DirectorySessionEntry, JoinRequestKind, JoinRequestRecord, JoinRequestStatus,
    JoinRequestsListResponse, Participant, ServerWsPacket, SessionAccessEvent,
    SessionAccessEventType, SessionMode, SessionRole, UpdateCampaignRequest, subjects,
};
use satya_session_store::{
    DbEnum, JoinRequestDecisionOutcome, SqliteRowExt, UserAccount, allocate_unique_campaign_slug,
    allocate_unique_session_id, decide_join_request_tx, expire_stale_join_requests,
    list_join_requests_for_user, list_owned_campaigns, purge_saved_session_rows,
    session_mode_from_db, session_mode_to_db, session_role_from_db, session_role_to_db, sha256_hex,
    validation::{validate_description, validate_title},
};
use serde::Deserialize;
use sqlx::Row;
use uuid::Uuid;

use crate::api_auth::{ApiError, AuthUser};
use crate::email_notifier::OutboundEmail;
use crate::rate_limit::RateLimitBucket;
use crate::state::SignalingAppState;

fn hash_query_sha256(query: &str) -> String {
    sha256_hex(query.trim().to_lowercase().as_bytes())
}

struct CampaignDirAudit<'a> {
    event_type: CampaignDirectoryEventType,
    actor: Participant,
    owner_user_id: Option<String>,
    campaign_id: Option<String>,
    campaign_title: Option<String>,
    campaign_slug: Option<String>,
    search_query_sha256: Option<String>,
    result_count: i32,
    discoverable: bool,
    scope_session_id: &'a str,
}

async fn emit_campaign_directory_event(state: &SignalingAppState, audit: CampaignDirAudit<'_>) {
    if let Ok(meta) = state.storage.registry().build_metadata(
        state.next_seq(),
        subjects::CAMPAIGN_DIRECTORY,
        1,
        audit.scope_session_id,
        SessionMode::Ttrpg,
    ) {
        let ev = CampaignDirectoryEvent {
            metadata: meta,
            event_type: audit.event_type,
            actor: audit.actor,
            owner_user_id: audit.owner_user_id,
            campaign_id: audit.campaign_id,
            campaign_title: audit.campaign_title,
            campaign_slug: audit.campaign_slug,
            search_query_sha256: audit.search_query_sha256,
            result_count: audit.result_count,
            discoverable: audit.discoverable,
        };
        let _ = state.storage.log_campaign_directory(&ev).await;
    }
}

struct SessionAccessAudit<'a> {
    event_type: SessionAccessEventType,
    actor: Participant,
    target_participant: Option<Participant>,
    session_id: &'a str,
    session_mode: SessionMode,
    request_id: Option<String>,
    campaign_id: Option<String>,
    requested_role: Option<SessionRole>,
    delivery_channel: Option<DeliveryChannel>,
    reason: Option<String>,
}

async fn emit_session_access_event(state: &SignalingAppState, audit: SessionAccessAudit<'_>) {
    if let Ok(meta) = state.storage.registry().build_metadata(
        state.next_seq(),
        subjects::SESSION_ACCESS,
        1,
        audit.session_id,
        audit.session_mode,
    ) {
        let ev = SessionAccessEvent {
            metadata: meta,
            event_type: audit.event_type,
            actor: audit.actor,
            target_participant: audit.target_participant,
            request_id: audit.request_id,
            campaign_id: audit.campaign_id,
            requested_role: audit.requested_role,
            delivery_channel: audit.delivery_channel.map(|ch| ch.as_str().to_string()),
            reason: audit.reason,
        };
        let _ = state.storage.log_session_access(&ev).await;
    }
}

/// Returns the caller's live quota usage and configured limits at `GET /api/auth/quotas`.
pub async fn get_account_quotas_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthUser(user): AuthUser,
) -> Json<AccountQuotaUsage> {
    Json(state.auth.compute_account_quota_usage(&user).await)
}

/// Creates a GM-owned campaign at `POST /api/campaigns` (requires `AccountRole::Gm` or `Admin`).
pub async fn create_campaign_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthUser(user): AuthUser,
    Json(req): Json<CreateCampaignRequest>,
) -> Result<Json<CampaignSummary>, ApiError> {
    let actor = user.as_participant(SessionRole::Gm, None);
    if !user.account_role.can_host_sessions() {
        emit_session_access_event(
            &state,
            SessionAccessAudit {
                event_type: SessionAccessEventType::QuotaRejected,
                actor,
                target_participant: None,
                session_id: "campaigns",
                session_mode: SessionMode::Ttrpg,
                request_id: None,
                campaign_id: None,
                requested_role: None,
                delivery_channel: None,
                reason: Some("USER account role cannot create campaigns".to_string()),
            },
        )
        .await;
        return Err(ApiError::forbidden(
            "GM or Admin account role required to create campaigns",
        ));
    }

    let create_limit = state.storage.config().quotas.max_creates_per_user_per_hour;
    if let Err(err) = state
        .rate_limiter
        .enforce(
            RateLimitBucket::CampaignCreateUser,
            &user.user_id,
            create_limit,
            Duration::from_secs(3600),
            "Campaign creation",
        )
        .await
    {
        emit_session_access_event(
            &state,
            SessionAccessAudit {
                event_type: SessionAccessEventType::RateLimitRejected,
                actor,
                target_participant: None,
                session_id: "campaigns",
                session_mode: SessionMode::Ttrpg,
                request_id: None,
                campaign_id: None,
                requested_role: None,
                delivery_channel: None,
                reason: Some(format!(
                    "Campaign creation rate limit (retry_after={}s)",
                    err.retry_after_secs.unwrap_or(1)
                )),
            },
        )
        .await;
        return Err(err);
    }

    let title = validate_title("Campaign title", &req.title, 128).map_err(ApiError::bad_request)?;
    let description = validate_description("Campaign description", &req.description, 2048)
        .map_err(ApiError::bad_request)?;

    let quota = state.auth.compute_account_quota_usage(&user).await;
    if quota.campaigns_used >= quota.campaigns_limit {
        let msg = format!(
            "Quota exceeded: maximum {} active campaigns per GM reached",
            quota.campaigns_limit
        );
        emit_session_access_event(
            &state,
            SessionAccessAudit {
                event_type: SessionAccessEventType::QuotaRejected,
                actor,
                target_participant: None,
                session_id: "campaigns",
                session_mode: SessionMode::Ttrpg,
                request_id: None,
                campaign_id: None,
                requested_role: None,
                delivery_channel: None,
                reason: Some(msg.clone()),
            },
        )
        .await;
        return Err(ApiError::too_many_requests(msg, None));
    }

    let slug = allocate_unique_campaign_slug(
        state.auth.db_pool(),
        &user.user_id,
        req.slug.as_deref().unwrap_or(&title),
    )
    .await;
    let campaign_id = format!("camp_{}", Uuid::now_v7());
    let setting_pack = req
        .setting_pack
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&state.campaign_pack)
        .to_string();
    if satya_session_store::is_pack_paid_gated(&setting_pack)
        && !state.auth.has_pack_entitlement(&user, &setting_pack).await
    {
        return Err(ApiError::forbidden(format!(
            "Campaign module '{setting_pack}' requires a valid .satyapack license or Guild subscription"
        )));
    }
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
    .bind(&user.user_id)
    .bind(&slug)
    .bind(&title)
    .bind(&description)
    .bind(&setting_pack)
    .bind(i64::from(req.is_discoverable))
    .bind(now_us)
    .bind(now_us)
    .execute(state.auth.db_pool())
    .await
    .map_err(|e| ApiError::bad_request(format!("Failed to create campaign: {e}")))?;

    let summary = CampaignSummary {
        campaign_id: campaign_id.clone(),
        owner_user_id: user.user_id.clone(),
        slug: slug.clone(),
        title: title.clone(),
        description,
        setting_pack,
        is_discoverable: req.is_discoverable,
        is_archived: false,
        session_count: 0,
        created_at_us: now_us,
        updated_at_us: now_us,
    };

    emit_campaign_directory_event(
        &state,
        CampaignDirAudit {
            event_type: CampaignDirectoryEventType::CampaignCreated,
            actor,
            owner_user_id: Some(user.user_id),
            campaign_id: Some(campaign_id),
            campaign_title: Some(title),
            campaign_slug: Some(slug),
            search_query_sha256: None,
            result_count: 1,
            discoverable: req.is_discoverable,
            scope_session_id: "directory",
        },
    )
    .await;

    Ok(Json(summary))
}

/// Lists campaigns owned by the authenticated user at `GET /api/campaigns`.
pub async fn list_my_campaigns_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthUser(user): AuthUser,
) -> Json<CampaignListResponse> {
    let campaigns = list_owned_campaigns(state.auth.db_pool(), &user.user_id).await;
    emit_campaign_directory_event(
        &state,
        CampaignDirAudit {
            event_type: CampaignDirectoryEventType::CampaignsListed,
            actor: user.as_participant(SessionRole::Gm, None),
            owner_user_id: Some(user.user_id),
            campaign_id: None,
            campaign_title: None,
            campaign_slug: None,
            search_query_sha256: None,
            result_count: campaigns.len() as i32,
            discoverable: true,
            scope_session_id: "directory",
        },
    )
    .await;

    Json(CampaignListResponse { campaigns })
}

/// Updates campaign metadata or visibility/archive state at `PATCH /api/campaigns/:campaign_id`.
pub async fn update_campaign_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(campaign_id): Path<String>,
    AuthUser(user): AuthUser,
    Json(req): Json<UpdateCampaignRequest>,
) -> Result<Json<CampaignSummary>, ApiError> {
    let cid = campaign_id.trim().to_string();
    let row = sqlx::query(
        "SELECT owner_user_id, slug, title, description, setting_pack, is_discoverable, is_archived, created_at_us FROM campaigns WHERE campaign_id = ?1",
    )
    .bind(&cid)
    .fetch_optional(state.auth.db_pool())
    .await?
    .ok_or_else(|| ApiError::not_found(format!("Campaign '{cid}' not found")))?;

    let owner_user_id: String = row.try_get("owner_user_id").unwrap_or_default();
    if owner_user_id != user.user_id && user.account_role != AccountRole::Admin {
        return Err(ApiError::forbidden(
            "Only the campaign owner or Admin can modify this campaign",
        ));
    }

    let slug: String = row.try_get("slug").unwrap_or_default();
    let title = match req
        .title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(t) => validate_title("Campaign title", t, 128).map_err(ApiError::bad_request)?,
        None => row.try_get("title").unwrap_or_default(),
    };
    let description = match req.description.as_deref() {
        Some(d) => {
            validate_description("Campaign description", d, 2048).map_err(ApiError::bad_request)?
        }
        None => row.try_get("description").unwrap_or_default(),
    };
    let setting_pack: String = row.try_get("setting_pack").unwrap_or_default();
    let is_discoverable = req
        .is_discoverable
        .unwrap_or_else(|| row.get_bool("is_discoverable", true));
    let was_archived = row.get_bool("is_archived", false);
    let is_archived = req.is_archived.unwrap_or(was_archived);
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
    .execute(state.auth.db_pool())
    .await?;

    let session_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM saved_sessions WHERE campaign_id = ?1")
            .bind(&cid)
            .fetch_one(state.auth.db_pool())
            .await
            .unwrap_or(0);

    let ev_type = if !was_archived && is_archived {
        CampaignDirectoryEventType::CampaignArchived
    } else {
        CampaignDirectoryEventType::CampaignUpdated
    };
    emit_campaign_directory_event(
        &state,
        CampaignDirAudit {
            event_type: ev_type,
            actor: user.as_participant(SessionRole::Gm, None),
            owner_user_id: Some(owner_user_id.clone()),
            campaign_id: Some(cid.clone()),
            campaign_title: Some(title.clone()),
            campaign_slug: Some(slug.clone()),
            search_query_sha256: None,
            result_count: session_count as i32,
            discoverable: is_discoverable,
            scope_session_id: "directory",
        },
    )
    .await;

    Ok(Json(CampaignSummary {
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
    }))
}

/// Query parameters for `DELETE /api/campaigns/:campaign_id`.
#[derive(Debug, Default, Deserialize)]
pub struct DeleteCampaignQuery {
    /// When `true`, deletes child sessions belonging to the campaign as well.
    #[serde(default)]
    pub force: bool,
}

async fn purge_session_records(state: &SignalingAppState, sid: &str) {
    state.auth.sessions.write().await.remove(sid);
    state
        .auth
        .join_tokens
        .write()
        .await
        .retain(|_, claims| claims.session_id != sid);
    state.active_sockets.write().await.remove(sid);
    state.ai_players.write().await.remove(sid);
    state.ai_rally_counters.write().await.remove(sid);
    let _ = state.ai_agent_bridge.revoke_session(sid).await;
    state.ai_guardrails.clear_session(sid).await;
    purge_saved_session_rows(state.auth.db_pool(), sid).await;
}

/// Deletes a GM-owned campaign (and optionally its sessions when `?force=true`) at `DELETE /api/campaigns/:campaign_id`.
pub async fn delete_campaign_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(campaign_id): Path<String>,
    Query(params): Query<DeleteCampaignQuery>,
    AuthUser(user): AuthUser,
) -> Result<Json<DeleteCampaignResponse>, ApiError> {
    let cid = campaign_id.trim().to_string();
    let row =
        sqlx::query("SELECT owner_user_id, slug, title FROM campaigns WHERE campaign_id = ?1")
            .bind(&cid)
            .fetch_optional(state.auth.db_pool())
            .await?
            .ok_or_else(|| ApiError::not_found(format!("Campaign '{cid}' not found")))?;

    let owner_user_id: String = row.try_get("owner_user_id").unwrap_or_default();
    let slug: String = row.try_get("slug").unwrap_or_default();
    let title: String = row.try_get("title").unwrap_or_default();

    if owner_user_id != user.user_id && user.account_role != AccountRole::Admin {
        return Err(ApiError::forbidden(
            "Only the campaign owner or Admin can delete this campaign",
        ));
    }

    let session_ids: Vec<String> =
        sqlx::query_scalar("SELECT session_id FROM saved_sessions WHERE campaign_id = ?1")
            .bind(&cid)
            .fetch_all(state.auth.db_pool())
            .await
            .unwrap_or_default();

    if !session_ids.is_empty() && !params.force {
        return Err(ApiError::conflict(format!(
            "Campaign '{title}' still contains {} session(s); delete sessions first or pass ?force=true",
            session_ids.len()
        )));
    }

    for sid in &session_ids {
        purge_session_records(&state, sid).await;
    }
    sqlx::query("DELETE FROM campaigns WHERE campaign_id = ?1")
        .bind(&cid)
        .execute(state.auth.db_pool())
        .await?;

    emit_campaign_directory_event(
        &state,
        CampaignDirAudit {
            event_type: CampaignDirectoryEventType::CampaignDeleted,
            actor: user.as_participant(SessionRole::Gm, None),
            owner_user_id: Some(owner_user_id),
            campaign_id: Some(cid.clone()),
            campaign_title: Some(title),
            campaign_slug: Some(slug),
            search_query_sha256: None,
            result_count: session_ids.len() as i32,
            discoverable: false,
            scope_session_id: "directory",
        },
    )
    .await;

    Ok(Json(DeleteCampaignResponse {
        status: "deleted".to_string(),
        campaign_id: cid,
        deleted_sessions: session_ids.len(),
    }))
}

/// Deletes an owned saved session to reclaim GM quota at `DELETE /api/sessions/:session_id`.
pub async fn delete_session_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Json<DeleteSessionResponse>, ApiError> {
    let sid = session_id.trim().to_string();
    let row = sqlx::query(
        "SELECT COALESCE(NULLIF(owner_user_id, ''), host_user_id) AS owner_user_id, campaign_id, title FROM saved_sessions WHERE session_id = ?1",
    )
    .bind(&sid)
    .fetch_optional(state.auth.db_pool())
    .await?
    .ok_or_else(|| ApiError::not_found(format!("Session '{sid}' not found")))?;

    let owner_user_id: String = row.try_get("owner_user_id").unwrap_or_default();
    let campaign_id: Option<String> = row.try_get("campaign_id").ok().flatten();
    let title: Option<String> = row.try_get("title").ok().flatten();

    if owner_user_id != user.user_id && user.account_role != AccountRole::Admin {
        return Err(ApiError::forbidden(
            "Only the session owner or Admin can delete this session",
        ));
    }

    purge_session_records(&state, &sid).await;

    emit_campaign_directory_event(
        &state,
        CampaignDirAudit {
            event_type: CampaignDirectoryEventType::SessionDeleted,
            actor: user.as_participant(SessionRole::Gm, None),
            owner_user_id: Some(owner_user_id),
            campaign_id,
            campaign_title: title,
            campaign_slug: None,
            search_query_sha256: None,
            result_count: 1,
            discoverable: false,
            scope_session_id: &sid,
        },
    )
    .await;

    Ok(Json(DeleteSessionResponse {
        status: "deleted".to_string(),
        session_id: sid,
    }))
}

/// Query parameters for `GET /api/directory/search`.
#[derive(Debug, Default, Deserialize)]
pub struct DirectorySearchQuery {
    /// GM's exact email address OR `@username` handle (exact or prefix).
    #[serde(default)]
    pub q: String,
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

/// Privacy-preserving user/campaign directory search at `GET /api/directory/search?q=...`.
pub async fn search_gm_directory_handler(
    State(state): State<Arc<SignalingAppState>>,
    Query(params): Query<DirectorySearchQuery>,
    AuthUser(user): AuthUser,
) -> Result<Json<DirectorySearchResponse>, ApiError> {
    let search_limit = state
        .storage
        .config()
        .quotas
        .max_directory_searches_per_user_per_min;
    if let Err(err) = state
        .rate_limiter
        .enforce(
            RateLimitBucket::DirectorySearchUser,
            &user.user_id,
            search_limit,
            Duration::from_secs(60),
            "Directory search",
        )
        .await
    {
        emit_session_access_event(
            &state,
            SessionAccessAudit {
                event_type: SessionAccessEventType::RateLimitRejected,
                actor: user.as_participant(SessionRole::Player, None),
                target_participant: None,
                session_id: "directory",
                session_mode: SessionMode::Ttrpg,
                request_id: None,
                campaign_id: None,
                requested_role: None,
                delivery_channel: None,
                reason: Some(format!(
                    "Directory search rate limit (retry_after={}s)",
                    err.retry_after_secs.unwrap_or(1)
                )),
            },
        )
        .await;
        return Err(err);
    }

    let now_us = Utc::now().timestamp_micros();
    expire_stale_join_requests(state.auth.db_pool(), now_us).await;

    let raw_query = params.q.trim().to_string();
    if raw_query.is_empty() {
        return Ok(Json(DirectorySearchResponse {
            query: raw_query,
            gms: Vec::new(),
        }));
    }

    let is_email_query = raw_query.contains('@') && !raw_query.starts_with('@');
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
        .fetch_all(state.auth.db_pool())
        .await
        .unwrap_or_default()
    } else {
        let handle = raw_query
            .strip_prefix('@')
            .unwrap_or(&raw_query)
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
            .fetch_all(state.auth.db_pool())
            .await
            .unwrap_or_default()
        }
    };

    let member_sids: Vec<String> =
        sqlx::query_scalar("SELECT session_id FROM session_participants WHERE user_id = ?1")
            .bind(&user.user_id)
            .fetch_all(state.auth.db_pool())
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
    .bind(&user.user_id)
    .fetch_all(state.auth.db_pool())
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

    let active_guard = state.auth.sessions.read().await;
    let mut gms = Vec::with_capacity(gm_rows.len());
    let mut total_sessions = 0usize;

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
        .fetch_all(state.auth.db_pool())
        .await
        .unwrap_or_default();

        let mut camp_map: HashMap<String, DirectoryCampaignEntry> = HashMap::new();
        let mut camp_order = Vec::with_capacity(camp_rows.len());
        for crow in camp_rows {
            let Ok(cid) = crow.try_get::<String, _>("campaign_id") else {
                continue;
            };
            camp_order.push(cid.clone());
            camp_map.insert(
                cid.clone(),
                DirectoryCampaignEntry {
                    campaign_id: Some(cid),
                    slug: crow.try_get("slug").unwrap_or_default(),
                    title: crow.try_get("title").unwrap_or_default(),
                    description: crow.try_get("description").unwrap_or_default(),
                    setting_pack: crow
                        .try_get("setting_pack")
                        .unwrap_or_else(|_| "awakened".to_string()),
                    sessions: Vec::new(),
                },
            );
        }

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
        .fetch_all(state.auth.db_pool())
        .await
        .unwrap_or_default();

        let mut uncategorized_sessions = Vec::new();
        for srow in sess_rows {
            let Ok(sid) = srow.try_get::<String, _>("session_id") else {
                continue;
            };
            let mode_str: String = srow.try_get("session_mode").unwrap_or_default();
            let cid_opt = srow.get_opt_nonempty_str("campaign_id");
            let title_opt = srow.get_opt_nonempty_str("title");
            let has_ai_gm = srow.get_bool("enable_ai_gm", false);
            let allow_join_requests = srow.get_bool("allow_join_requests", true);
            let updated_at_us: i64 = srow.try_get("updated_at_us").unwrap_or(0);

            let active_human_count = active_guard
                .get(&sid)
                .map(|s| {
                    s.roster
                        .values()
                        .filter(|p| p.participant_kind == satya_schema::ParticipantKind::Human)
                        .count()
                })
                .unwrap_or(0);

            let (membership_status, caller_request_id, approval_token) = if gm_uid == user.user_id {
                (DirectoryMembershipStatus::Owner, None, None)
            } else if member_sids.iter().any(|m| m == &sid) {
                (DirectoryMembershipStatus::Member, None, None)
            } else if let Some((req_id, status, tok)) = req_by_sid.get(&sid) {
                match status {
                    JoinRequestStatus::Pending => (
                        DirectoryMembershipStatus::PendingRequest,
                        Some(req_id.clone()),
                        None,
                    ),
                    JoinRequestStatus::Approved => (
                        DirectoryMembershipStatus::ApprovedReady,
                        Some(req_id.clone()),
                        tok.clone(),
                    ),
                    JoinRequestStatus::Denied => (
                        DirectoryMembershipStatus::Denied,
                        Some(req_id.clone()),
                        None,
                    ),
                    _ => (DirectoryMembershipStatus::None, None, None),
                }
            } else {
                (DirectoryMembershipStatus::None, None, None)
            };

            let entry = DirectorySessionEntry {
                session_id: sid,
                title: title_opt,
                session_mode: session_mode_from_db(&mode_str),
                has_ai_gm,
                is_live: active_human_count > 0,
                active_human_count,
                allow_join_requests,
                caller_membership_status: membership_status,
                caller_request_id,
                approval_token,
                updated_at_us,
            };

            if let Some(cid) = cid_opt.as_ref().and_then(|c| camp_map.get_mut(c)) {
                cid.sessions.push(entry);
                total_sessions += 1;
            } else if cid_opt.is_none() {
                uncategorized_sessions.push(entry);
                total_sessions += 1;
            }
        }

        let mut campaigns: Vec<DirectoryCampaignEntry> = camp_order
            .into_iter()
            .filter_map(|cid| camp_map.remove(&cid))
            .collect();
        if !uncategorized_sessions.is_empty() {
            campaigns.push(DirectoryCampaignEntry {
                campaign_id: None,
                slug: "uncategorized".to_string(),
                title: "Standalone Sessions".to_string(),
                description: "Sessions not assigned to a campaign".to_string(),
                setting_pack: state.campaign_pack.clone(),
                sessions: uncategorized_sessions,
            });
        }

        if gm_uid != user.user_id && campaigns.is_empty() {
            continue;
        }

        let is_online = state.is_user_online(&gm_uid).await;
        gms.push(DirectoryGmEntry {
            user_id: gm_uid,
            username: gm_username,
            display_name: gm_display_name,
            is_online,
            campaigns,
        });
    }
    drop(active_guard);

    emit_campaign_directory_event(
        &state,
        CampaignDirAudit {
            event_type: CampaignDirectoryEventType::DirectorySearched,
            actor: user.as_participant(SessionRole::Player, None),
            owner_user_id: None,
            campaign_id: None,
            campaign_title: None,
            campaign_slug: None,
            search_query_sha256: Some(hash_query_sha256(&raw_query)),
            result_count: total_sessions as i32,
            discoverable: true,
            scope_session_id: "directory",
        },
    )
    .await;

    let safe_query = if is_email_query {
        "[email lookup]".to_string()
    } else {
        raw_query
    };

    Ok(Json(DirectorySearchResponse {
        query: safe_query,
        gms,
    }))
}

struct AccessRequestDraft {
    request_kind: JoinRequestKind,
    session_id: String,
    session_title: Option<String>,
    proposed_session_mode: Option<SessionMode>,
    proposed_enable_ai_gm: bool,
    session_mode: SessionMode,
    campaign_id: Option<String>,
    campaign_title: Option<String>,
    owner_user_id: String,
    owner_username: String,
    owner_display_name: String,
    owner_email: Option<String>,
    requested_role: SessionRole,
    clean_message: Option<String>,
}

fn validate_requested_member_role(role: SessionRole) -> Result<(), ApiError> {
    if matches!(
        role,
        SessionRole::Gm | SessionRole::Host | SessionRole::AiGm | SessionRole::SoloGm
    ) {
        return Err(ApiError::bad_request(
            "Requests may only request PLAYER, PARTICIPANT, or OBSERVER roles",
        ));
    }
    Ok(())
}

async fn check_join_request_rate_and_quota(
    state: &SignalingAppState,
    user: &UserAccount,
    actor: &Participant,
    sid: &str,
    session_mode: SessionMode,
    campaign_id: Option<String>,
    requested_role: SessionRole,
) -> Result<(), ApiError> {
    let jr_rate = state
        .storage
        .config()
        .quotas
        .max_join_requests_per_user_per_hour;
    if let Err(err) = state
        .rate_limiter
        .enforce(
            RateLimitBucket::JoinRequestUser,
            &user.user_id,
            jr_rate,
            Duration::from_secs(3600),
            "Join request",
        )
        .await
    {
        emit_session_access_event(
            state,
            SessionAccessAudit {
                event_type: SessionAccessEventType::RateLimitRejected,
                actor: actor.clone(),
                target_participant: None,
                session_id: sid,
                session_mode,
                request_id: None,
                campaign_id: campaign_id.clone(),
                requested_role: Some(requested_role),
                delivery_channel: None,
                reason: Some(format!(
                    "Join request rate limit (retry_after={}s)",
                    err.retry_after_secs.unwrap_or(1)
                )),
            },
        )
        .await;
        return Err(err);
    }

    let quota = state.auth.compute_account_quota_usage(user).await;
    if quota.pending_requests_used >= quota.pending_requests_limit {
        let msg = format!(
            "Quota exceeded: maximum {} pending join requests allowed",
            quota.pending_requests_limit
        );
        emit_session_access_event(
            state,
            SessionAccessAudit {
                event_type: SessionAccessEventType::QuotaRejected,
                actor: actor.clone(),
                target_participant: None,
                session_id: sid,
                session_mode,
                request_id: None,
                campaign_id,
                requested_role: Some(requested_role),
                delivery_channel: None,
                reason: Some(msg.clone()),
            },
        )
        .await;
        return Err(ApiError::too_many_requests(msg, None));
    }
    Ok(())
}

async fn persist_and_notify_access_request(
    state: &SignalingAppState,
    user: &UserAccount,
    actor: Participant,
    draft: AccessRequestDraft,
) -> Result<Json<JoinRequestRecord>, ApiError> {
    let now_us = Utc::now().timestamp_micros();
    let request_id = format!("jreq_{}", Uuid::now_v7());
    let ttl_us = (state.storage.config().quotas.join_request_ttl_hours as i64) * 3_600_000_000;
    let expires_at_us = now_us + ttl_us;

    let gm_online = state.is_user_online(&draft.owner_user_id).await;
    let mut emailed_offline = false;
    let proposed_mode_db = draft.proposed_session_mode.map(session_mode_to_db);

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
    .bind(DbEnum(draft.request_kind))
    .bind(&draft.session_id)
    .bind(&draft.session_title)
    .bind(proposed_mode_db)
    .bind(i64::from(draft.proposed_enable_ai_gm))
    .bind(&draft.campaign_id)
    .bind(&draft.owner_user_id)
    .bind(&user.user_id)
    .bind(&user.username)
    .bind(&user.display_name)
    .bind(session_role_to_db(draft.requested_role))
    .bind(&draft.clean_message)
    .bind(now_us)
    .bind(now_us)
    .bind(expires_at_us)
    .execute(state.auth.db_pool())
    .await
    {
        if e.to_string().contains("UNIQUE constraint failed") {
            return Err(ApiError::conflict(
                "You already have a pending join request for this session",
            ));
        }
        return Err(ApiError::internal(format!("Failed to persist request: {e}")));
    }

    let target_gm = Participant::human(
        &draft.owner_user_id,
        &draft.owner_username,
        &draft.owner_display_name,
        SessionRole::Gm,
    );
    let delivery_channel = if gm_online {
        DeliveryChannel::LiveWs
    } else if draft.owner_email.is_some() {
        DeliveryChannel::Email
    } else {
        DeliveryChannel::InboxOnly
    };

    emit_session_access_event(
        state,
        SessionAccessAudit {
            event_type: SessionAccessEventType::JoinRequestCreated,
            actor,
            target_participant: Some(target_gm.clone()),
            session_id: &draft.session_id,
            session_mode: draft.session_mode,
            request_id: Some(request_id.clone()),
            campaign_id: draft.campaign_id.clone(),
            requested_role: Some(draft.requested_role),
            delivery_channel: Some(delivery_channel),
            reason: draft.clean_message.clone(),
        },
    )
    .await;

    let mut resp_record = JoinRequestRecord {
        request_id: request_id.clone(),
        request_kind: draft.request_kind,
        session_id: draft.session_id.clone(),
        session_title: draft.session_title.clone(),
        proposed_session_mode: draft.proposed_session_mode,
        proposed_enable_ai_gm: draft.proposed_enable_ai_gm,
        campaign_id: draft.campaign_id.clone(),
        campaign_title: draft.campaign_title.clone(),
        owner_user_id: draft.owner_user_id.clone(),
        owner_username: draft.owner_username.clone(),
        owner_display_name: draft.owner_display_name.clone(),
        requester_user_id: user.user_id.clone(),
        requester_username: user.username.clone(),
        requester_display_name: user.display_name.clone(),
        requested_role: draft.requested_role,
        message: draft.clean_message.clone(),
        status: JoinRequestStatus::Pending,
        approval_token: None,
        decision_note: None,
        emailed_offline: false,
        created_at_us: now_us,
        updated_at_us: now_us,
        expires_at_us,
    };

    if gm_online {
        state
            .send_account_notification(
                &draft.owner_user_id,
                &AccountWsPacket::JoinRequestReceived {
                    request: Box::new(resp_record.clone()),
                },
            )
            .await;
        state
            .send_user_live_session_packet(
                &draft.owner_user_id,
                &ServerWsPacket::JoinRequestNotification {
                    request: Box::new(resp_record.clone()),
                },
            )
            .await;
        state.push_pending_count_sync(&draft.owner_user_id).await;
    } else if let Some(to_email) = draft.owner_email {
        let app_url = state
            .storage
            .config()
            .email
            .public_app_url
            .trim_end_matches('/');
        let camp_label = draft
            .campaign_title
            .as_deref()
            .unwrap_or("Standalone Session");
        let note_line = draft
            .clean_message
            .as_deref()
            .map(|m| format!("\nMessage: {m}"))
            .unwrap_or_default();
        let (subject, action_desc) = match draft.request_kind {
            JoinRequestKind::CreateSession => {
                let title_disp = draft.session_title.as_deref().unwrap_or(&draft.session_id);
                (
                    format!(
                        "[Satya] New session request '{title_disp}' from {} (@{})",
                        user.display_name, user.username
                    ),
                    format!(
                        "requested a new session '{title_disp}' ({}) in your campaign '{camp_label}'",
                        draft.session_id
                    ),
                )
            }
            JoinRequestKind::JoinSession => (
                format!(
                    "[Satya] Join request from {} (@{}) for {}",
                    user.display_name, user.username, draft.session_id
                ),
                format!(
                    "requested to join your session '{}' (Campaign: {camp_label})",
                    draft.session_id
                ),
            ),
        };
        let email_msg = OutboundEmail {
            to_email,
            subject,
            body_text: format!(
                "Hello {},\n\n{} (@{}) {action_desc} as {:?}.{note_line}\n\nLog in to Satya to approve or deny: {app_url}\n",
                draft.owner_display_name, user.display_name, user.username, draft.requested_role,
            ),
            request_id: request_id.clone(),
            redact_body_in_outbox: false,
        };
        if state.email_notifier.send_email(&email_msg).await.is_ok() {
            emailed_offline = true;
            let _ = sqlx::query(
                "UPDATE session_join_requests SET emailed_offline = 1 WHERE request_id = ?1",
            )
            .bind(&request_id)
            .execute(state.auth.db_pool())
            .await;
            emit_session_access_event(
                state,
                SessionAccessAudit {
                    event_type: SessionAccessEventType::JoinRequestEmailed,
                    actor: user.as_participant(draft.requested_role, None),
                    target_participant: Some(target_gm),
                    session_id: &draft.session_id,
                    session_mode: draft.session_mode,
                    request_id: Some(request_id),
                    campaign_id: draft.campaign_id,
                    requested_role: Some(draft.requested_role),
                    delivery_channel: Some(DeliveryChannel::Email),
                    reason: Some("Dispatched offline owner notification".to_string()),
                },
            )
            .await;
        }
    }

    resp_record.emailed_offline = emailed_offline;
    Ok(Json(resp_record))
}

/// Submits a Request-to-Join for `session_id` at `POST /api/sessions/:session_id/join-requests`.
pub async fn create_join_request_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
    Json(req): Json<CreateJoinRequestBody>,
) -> Result<Json<JoinRequestRecord>, ApiError> {
    validate_requested_member_role(req.requested_role)?;
    let sid = session_id.trim().to_string();
    let actor = user.as_participant(req.requested_role, None);

    let now_us = Utc::now().timestamp_micros();
    expire_stale_join_requests(state.auth.db_pool(), now_us).await;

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
    .bind(&sid)
    .fetch_optional(state.auth.db_pool())
    .await?
    .ok_or_else(|| ApiError::not_found(format!("Session '{sid}' does not exist")))?;

    let session_mode = session_mode_from_db(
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
        .bind(&sid)
        .bind(&user.user_id)
        .fetch_one(state.auth.db_pool())
        .await
        .unwrap_or(0);
        if is_participant == 0 {
            return Err(ApiError::forbidden(
                "This session is private and does not accept join requests",
            ));
        }
    }
    if !allow_join_requests {
        return Err(ApiError::forbidden(
            "This session is invite-password only and does not accept join requests",
        ));
    }
    if owner_user_id == user.user_id {
        return Err(ApiError::bad_request(
            "You own this session; resume it directly",
        ));
    }

    let already_pending: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM session_join_requests WHERE session_id = ?1 AND requester_user_id = ?2 AND status = 'PENDING'",
    )
    .bind(&sid)
    .bind(&user.user_id)
    .fetch_one(state.auth.db_pool())
    .await
    .unwrap_or(0);
    if already_pending > 0 {
        return Err(ApiError::conflict(
            "You already have a pending join request for this session",
        ));
    }

    check_join_request_rate_and_quota(
        &state,
        &user,
        &actor,
        &sid,
        session_mode,
        campaign_id.clone(),
        req.requested_role,
    )
    .await?;

    let clean_msg = req
        .message
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(280).collect::<String>());

    persist_and_notify_access_request(
        &state,
        &user,
        actor,
        AccessRequestDraft {
            request_kind: JoinRequestKind::JoinSession,
            session_id: sid,
            session_title,
            proposed_session_mode: None,
            proposed_enable_ai_gm: false,
            session_mode,
            campaign_id,
            campaign_title,
            owner_user_id,
            owner_username,
            owner_display_name,
            owner_email,
            requested_role: req.requested_role,
            clean_message: clean_msg,
        },
    )
    .await
}

/// Submits a request for a campaign owner to create a new session in their campaign
/// at `POST /api/campaigns/:campaign_id/session-requests`.
pub async fn create_campaign_session_request_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(campaign_id): Path<String>,
    AuthUser(user): AuthUser,
    Json(req): Json<CreateCampaignSessionRequestBody>,
) -> Result<Json<JoinRequestRecord>, ApiError> {
    validate_requested_member_role(req.requested_role)?;
    let session_title = validate_title("Proposed session title", &req.session_title, 128)
        .map_err(ApiError::bad_request)?;
    let cid = campaign_id.trim().to_string();
    let actor = user.as_participant(req.requested_role, None);

    let now_us = Utc::now().timestamp_micros();
    expire_stale_join_requests(state.auth.db_pool(), now_us).await;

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
    .bind(&cid)
    .fetch_optional(state.auth.db_pool())
    .await?
    .ok_or_else(|| ApiError::not_found(format!("Campaign '{cid}' not found")))?;

    let owner_user_id: String = camp_row.try_get("owner_user_id").unwrap_or_default();
    if owner_user_id == user.user_id {
        return Err(ApiError::bad_request(
            "You own this campaign; create the session directly",
        ));
    }
    if camp_row.get_bool("is_archived", false) {
        return Err(ApiError::bad_request(
            "Cannot request a new session in an archived campaign",
        ));
    }
    if !camp_row.get_bool("is_discoverable", true) {
        return Err(ApiError::forbidden(
            "This campaign is private and does not accept session requests",
        ));
    }

    let slug: String = camp_row.try_get("slug").unwrap_or_default();
    let campaign_title: String = camp_row.try_get("campaign_title").unwrap_or_default();
    let owner_username: String = camp_row.try_get("owner_username").unwrap_or_default();
    let owner_display_name: String = camp_row.try_get("owner_display_name").unwrap_or_default();
    let owner_email = camp_row.get_opt_nonempty_str("owner_email");

    let base_sid = req
        .session_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| format!("{slug}-{session_title}"));
    let proposed_sid = allocate_unique_session_id(state.auth.db_pool(), &base_sid).await;

    check_join_request_rate_and_quota(
        &state,
        &user,
        &actor,
        &proposed_sid,
        req.session_mode,
        Some(cid.clone()),
        req.requested_role,
    )
    .await?;

    let clean_msg = req
        .message
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(280).collect::<String>());

    persist_and_notify_access_request(
        &state,
        &user,
        actor,
        AccessRequestDraft {
            request_kind: JoinRequestKind::CreateSession,
            session_id: proposed_sid,
            session_title: Some(session_title),
            proposed_session_mode: Some(req.session_mode),
            proposed_enable_ai_gm: req.enable_ai_gm,
            session_mode: req.session_mode,
            campaign_id: Some(cid),
            campaign_title: Some(campaign_title),
            owner_user_id,
            owner_username,
            owner_display_name,
            owner_email,
            requested_role: req.requested_role,
            clean_message: clean_msg,
        },
    )
    .await
}

/// Lists join requests submitted by the authenticated caller at `GET /api/join-requests/mine`.
pub async fn list_my_join_requests_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthUser(user): AuthUser,
) -> Json<JoinRequestsListResponse> {
    let requests = list_join_requests_for_user(state.auth.db_pool(), &user.user_id, false).await;
    Json(JoinRequestsListResponse { requests })
}

/// Lists incoming join requests for sessions owned by the caller at `GET /api/join-requests/incoming`.
pub async fn list_incoming_join_requests_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthUser(user): AuthUser,
) -> Json<JoinRequestsListResponse> {
    let requests = list_join_requests_for_user(state.auth.db_pool(), &user.user_id, true).await;
    Json(JoinRequestsListResponse { requests })
}

/// Approves or denies a `PENDING` join or new-session request inside an atomic transaction
/// at `POST /api/join-requests/:request_id/decide`.
pub async fn decide_join_request_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(request_id): Path<String>,
    AuthUser(user): AuthUser,
    Json(req): Json<DecideJoinRequestBody>,
) -> Result<Json<JoinRequestRecord>, ApiError> {
    let JoinRequestDecisionOutcome {
        mut record,
        session_mode,
        provisioned_campaign_slug,
        owner_user_id,
        requester_username,
    } = decide_join_request_tx(
        &state.auth,
        &user,
        &request_id,
        req.approve,
        req.decision_note.as_deref(),
    )
    .await?;

    if let Some(campaign_slug) = provisioned_campaign_slug {
        emit_campaign_directory_event(
            &state,
            CampaignDirAudit {
                event_type: CampaignDirectoryEventType::SessionAssignedToCampaign,
                actor: user.as_participant(SessionRole::Gm, None),
                owner_user_id: Some(owner_user_id.clone()),
                campaign_id: record.campaign_id.clone(),
                campaign_title: record.session_title.clone(),
                campaign_slug: Some(campaign_slug),
                search_query_sha256: None,
                result_count: 1,
                discoverable: true,
                scope_session_id: &record.session_id,
            },
        )
        .await;
    }

    let access_ev_type = if req.approve {
        SessionAccessEventType::JoinRequestApproved
    } else {
        SessionAccessEventType::JoinRequestDenied
    };
    emit_session_access_event(
        &state,
        SessionAccessAudit {
            event_type: access_ev_type,
            actor: user.as_participant(SessionRole::Gm, None),
            target_participant: Some(Participant::human(
                &record.requester_user_id,
                &requester_username,
                &record.requester_display_name,
                record.requested_role,
            )),
            session_id: &record.session_id,
            session_mode,
            request_id: Some(record.request_id.clone()),
            campaign_id: record.campaign_id.clone(),
            requested_role: Some(record.requested_role),
            delivery_channel: Some(DeliveryChannel::LiveWs),
            reason: record.decision_note.clone(),
        },
    )
    .await;

    state
        .send_account_notification(
            &record.requester_user_id,
            &AccountWsPacket::JoinRequestResolved {
                request: Box::new(record.clone()),
            },
        )
        .await;
    state.push_pending_count_sync(&owner_user_id).await;

    // Never return another user's approval token in the owner's HTTP response
    record.approval_token = None;
    Ok(Json(record))
}

/// Cancels the caller's own `PENDING` join request at `DELETE /api/join-requests/:request_id`.
pub async fn cancel_join_request_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(request_id): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Json<CancelJoinRequestResponse>, ApiError> {
    let rid = request_id.trim().to_string();
    let now_us = Utc::now().timestamp_micros();

    let row = sqlx::query(
        "SELECT session_id, campaign_id, owner_user_id, requester_user_id, requested_role, status FROM session_join_requests WHERE request_id = ?1",
    )
    .bind(&rid)
    .fetch_optional(state.auth.db_pool())
    .await?
    .ok_or_else(|| ApiError::not_found(format!("Join request '{rid}' not found")))?;

    let requester_uid: String = row.try_get("requester_user_id").unwrap_or_default();
    if requester_uid != user.user_id && user.account_role != AccountRole::Admin {
        return Err(ApiError::forbidden(
            "Only the requester can cancel this join request",
        ));
    }
    let status = row
        .get_enum::<JoinRequestStatus>("status")
        .unwrap_or(JoinRequestStatus::Pending);
    if status != JoinRequestStatus::Pending {
        return Err(ApiError::conflict(
            "Only PENDING join requests can be cancelled",
        ));
    }

    let cancel_res = sqlx::query(
        "UPDATE session_join_requests SET status = 'CANCELLED', updated_at_us = ?1 WHERE request_id = ?2 AND status = 'PENDING'",
    )
    .bind(now_us)
    .bind(&rid)
    .execute(state.auth.db_pool())
    .await?;
    if cancel_res.rows_affected() != 1 {
        return Err(ApiError::conflict(
            "Only PENDING join requests can be cancelled",
        ));
    }

    let session_id: String = row.try_get("session_id").unwrap_or_default();
    let owner_user_id: String = row.try_get("owner_user_id").unwrap_or_default();
    let campaign_id: Option<String> = row.try_get("campaign_id").ok().flatten();
    let requested_role = session_role_from_db(
        &row.try_get::<String, _>("requested_role")
            .unwrap_or_default(),
    );

    emit_session_access_event(
        &state,
        SessionAccessAudit {
            event_type: SessionAccessEventType::JoinRequestCancelled,
            actor: user.as_participant(requested_role, None),
            target_participant: None,
            session_id: &session_id,
            session_mode: SessionMode::Ttrpg,
            request_id: Some(rid.clone()),
            campaign_id,
            requested_role: Some(requested_role),
            delivery_channel: None,
            reason: Some("Requester cancelled join request".to_string()),
        },
    )
    .await;

    state.push_pending_count_sync(&owner_user_id).await;

    Ok(Json(CancelJoinRequestResponse {
        status: "cancelled".to_string(),
        request_id: rid,
    }))
}
