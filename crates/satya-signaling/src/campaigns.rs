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
    AccountQuotaUsage, AccountWsPacket, CampaignDirectoryEvent, CampaignDirectoryEventType,
    CampaignListResponse, CampaignSummary, CancelJoinRequestResponse, CreateCampaignRequest,
    CreateCampaignSessionRequestBody, CreateJoinRequestBody, DecideJoinRequestBody,
    DeleteCampaignResponse, DeleteSessionResponse, DeliveryChannel, DirectoryCampaignEntry,
    DirectoryGmEntry, DirectoryMembershipStatus, DirectorySearchResponse, DirectorySessionEntry,
    JoinRequestKind, JoinRequestRecord, JoinRequestStatus, JoinRequestsListResponse, Participant,
    ServerWsPacket, SessionAccessEvent, SessionAccessEventType, SessionMode, SessionRole,
    UpdateCampaignRequest, subjects,
};
use satya_session_store::{
    CallerDirectoryParticipation, InsertJoinRequestParams, JoinRequestDecisionOutcome,
    UpdatedCampaignOutcome, UserAccount, allocate_unique_session_id, authorize_session_delete,
    cancel_join_request_in_db, create_campaign_in_db, decide_join_request_tx, delete_campaign_row,
    expire_stale_join_requests, insert_join_request_in_db, inspect_campaign_for_delete,
    list_join_requests_for_user, list_owned_campaigns, mark_join_request_emailed_offline,
    prepare_campaign_session_request, prepare_join_session_request, purge_saved_session_rows,
    search_directory_in_db, sha256_hex, update_campaign_in_db,
    validation::{validate_description, validate_title},
};
use serde::Deserialize;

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

    let summary = create_campaign_in_db(
        &state.auth,
        &user.user_id,
        req.slug.as_deref(),
        &title,
        &description,
        &setting_pack,
        req.is_discoverable,
    )
    .await?;

    emit_campaign_directory_event(
        &state,
        CampaignDirAudit {
            event_type: CampaignDirectoryEventType::CampaignCreated,
            actor,
            owner_user_id: Some(user.user_id),
            campaign_id: Some(summary.campaign_id.clone()),
            campaign_title: Some(summary.title.clone()),
            campaign_slug: Some(summary.slug.clone()),
            search_query_sha256: None,
            result_count: 1,
            discoverable: summary.is_discoverable,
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
    let UpdatedCampaignOutcome {
        summary,
        was_archived,
    } = update_campaign_in_db(
        &state.auth,
        &user,
        &campaign_id,
        req.title.as_deref(),
        req.description.as_deref(),
        req.is_discoverable,
        req.is_archived,
    )
    .await?;

    let ev_type = if !was_archived && summary.is_archived {
        CampaignDirectoryEventType::CampaignArchived
    } else {
        CampaignDirectoryEventType::CampaignUpdated
    };
    emit_campaign_directory_event(
        &state,
        CampaignDirAudit {
            event_type: ev_type,
            actor: user.as_participant(SessionRole::Gm, None),
            owner_user_id: Some(summary.owner_user_id.clone()),
            campaign_id: Some(summary.campaign_id.clone()),
            campaign_title: Some(summary.title.clone()),
            campaign_slug: Some(summary.slug.clone()),
            search_query_sha256: None,
            result_count: summary.session_count as i32,
            discoverable: summary.is_discoverable,
            scope_session_id: "directory",
        },
    )
    .await;

    Ok(Json(summary))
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
    let info = inspect_campaign_for_delete(&state.auth, &user, &cid, params.force).await?;

    for sid in &info.session_ids {
        purge_session_records(&state, sid).await;
    }
    delete_campaign_row(&state.auth, &cid).await?;

    emit_campaign_directory_event(
        &state,
        CampaignDirAudit {
            event_type: CampaignDirectoryEventType::CampaignDeleted,
            actor: user.as_participant(SessionRole::Gm, None),
            owner_user_id: Some(info.owner_user_id),
            campaign_id: Some(cid.clone()),
            campaign_title: Some(info.title),
            campaign_slug: Some(info.slug),
            search_query_sha256: None,
            result_count: info.session_ids.len() as i32,
            discoverable: false,
            scope_session_id: "directory",
        },
    )
    .await;

    Ok(Json(DeleteCampaignResponse {
        status: "deleted".to_string(),
        campaign_id: cid,
        deleted_sessions: info.session_ids.len(),
    }))
}

/// Deletes an owned saved session to reclaim GM quota at `DELETE /api/sessions/:session_id`.
pub async fn delete_session_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Json<DeleteSessionResponse>, ApiError> {
    let sid = session_id.trim().to_string();
    let info = authorize_session_delete(&state.auth, &user, &sid).await?;

    purge_session_records(&state, &sid).await;

    emit_campaign_directory_event(
        &state,
        CampaignDirAudit {
            event_type: CampaignDirectoryEventType::SessionDeleted,
            actor: user.as_participant(SessionRole::Gm, None),
            owner_user_id: Some(info.owner_user_id),
            campaign_id: info.campaign_id,
            campaign_title: info.title,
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
    let (
        raw_gms,
        CallerDirectoryParticipation {
            member_sids,
            req_by_sid,
        },
    ) = search_directory_in_db(&state.auth, &user.user_id, &raw_query, is_email_query).await;

    let active_guard = state.auth.sessions.read().await;
    let mut gms = Vec::with_capacity(raw_gms.len());
    let mut total_sessions = 0usize;

    for raw_gm in raw_gms {
        let mut camp_map: HashMap<String, DirectoryCampaignEntry> = HashMap::new();
        let mut camp_order = Vec::with_capacity(raw_gm.campaigns.len());
        for c in raw_gm.campaigns {
            camp_order.push(c.campaign_id.clone());
            camp_map.insert(
                c.campaign_id.clone(),
                DirectoryCampaignEntry {
                    campaign_id: Some(c.campaign_id),
                    slug: c.slug,
                    title: c.title,
                    description: c.description,
                    setting_pack: c.setting_pack,
                    sessions: Vec::new(),
                },
            );
        }

        let mut uncategorized_sessions = Vec::new();
        for s in raw_gm.sessions {
            let active_human_count = active_guard
                .get(&s.session_id)
                .map(|sess| {
                    sess.roster
                        .values()
                        .filter(|p| p.participant_kind == satya_schema::ParticipantKind::Human)
                        .count()
                })
                .unwrap_or(0);

            let (membership_status, caller_request_id, approval_token) =
                if raw_gm.user_id == user.user_id {
                    (DirectoryMembershipStatus::Owner, None, None)
                } else if member_sids.iter().any(|m| m == &s.session_id) {
                    (DirectoryMembershipStatus::Member, None, None)
                } else if let Some((req_id, status, tok)) = req_by_sid.get(&s.session_id) {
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
                session_id: s.session_id,
                title: s.title,
                session_mode: s.session_mode,
                has_ai_gm: s.enable_ai_gm,
                is_live: active_human_count > 0,
                active_human_count,
                allow_join_requests: s.allow_join_requests,
                caller_membership_status: membership_status,
                caller_request_id,
                approval_token,
                updated_at_us: s.updated_at_us,
            };

            if let Some(cid) = s.campaign_id.as_ref().and_then(|c| camp_map.get_mut(c)) {
                cid.sessions.push(entry);
                total_sessions += 1;
            } else if s.campaign_id.is_none() {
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

        if raw_gm.user_id != user.user_id && campaigns.is_empty() {
            continue;
        }

        let is_online = state.is_user_online(&raw_gm.user_id).await;
        gms.push(DirectoryGmEntry {
            user_id: raw_gm.user_id,
            username: raw_gm.username,
            display_name: raw_gm.display_name,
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
    let mut resp_record = insert_join_request_in_db(
        &state.auth,
        InsertJoinRequestParams {
            request_kind: draft.request_kind,
            session_id: &draft.session_id,
            session_title: draft.session_title.as_deref(),
            proposed_session_mode: draft.proposed_session_mode,
            proposed_enable_ai_gm: draft.proposed_enable_ai_gm,
            campaign_id: draft.campaign_id.as_deref(),
            campaign_title: draft.campaign_title.as_deref(),
            owner_user_id: &draft.owner_user_id,
            owner_username: &draft.owner_username,
            owner_display_name: &draft.owner_display_name,
            requester: user,
            requested_role: draft.requested_role,
            clean_message: draft.clean_message.as_deref(),
            ttl_hours: state.storage.config().quotas.join_request_ttl_hours,
        },
    )
    .await?;
    let request_id = resp_record.request_id.clone();

    let gm_online = state.is_user_online(&draft.owner_user_id).await;
    let mut emailed_offline = false;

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
        };
        if state.email_notifier.send_email(&email_msg).await.is_ok() {
            emailed_offline = true;
            mark_join_request_emailed_offline(&state.auth, &request_id).await;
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

    let target = prepare_join_session_request(&state.auth, &user.user_id, &sid).await?;

    check_join_request_rate_and_quota(
        &state,
        &user,
        &actor,
        &sid,
        target.session_mode,
        target.campaign_id.clone(),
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
            session_title: target.session_title,
            proposed_session_mode: None,
            proposed_enable_ai_gm: false,
            session_mode: target.session_mode,
            campaign_id: target.campaign_id,
            campaign_title: target.campaign_title,
            owner_user_id: target.owner_user_id,
            owner_username: target.owner_username,
            owner_display_name: target.owner_display_name,
            owner_email: target.owner_email,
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

    let target = prepare_campaign_session_request(&state.auth, &user.user_id, &cid).await?;

    let base_sid = req
        .session_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| format!("{}-{session_title}", target.slug));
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
            campaign_title: Some(target.campaign_title),
            owner_user_id: target.owner_user_id,
            owner_username: target.owner_username,
            owner_display_name: target.owner_display_name,
            owner_email: target.owner_email,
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
    let cancelled = cancel_join_request_in_db(&state.auth, &user, &rid).await?;

    emit_session_access_event(
        &state,
        SessionAccessAudit {
            event_type: SessionAccessEventType::JoinRequestCancelled,
            actor: user.as_participant(cancelled.requested_role, None),
            target_participant: None,
            session_id: &cancelled.session_id,
            session_mode: SessionMode::Ttrpg,
            request_id: Some(rid.clone()),
            campaign_id: cancelled.campaign_id,
            requested_role: Some(cancelled.requested_role),
            delivery_channel: None,
            reason: Some("Requester cancelled join request".to_string()),
        },
    )
    .await;

    state
        .push_pending_count_sync(&cancelled.owner_user_id)
        .await;

    Ok(Json(CancelJoinRequestResponse {
        status: "cancelled".to_string(),
        request_id: rid,
    }))
}
