//! HTTP REST handlers for Leptos SSR shell rendering, user authentication (`/api/auth/*`),
//! session creation/joining/leaving (`/api/sessions/*`), and admin storage metrics (`/api/storage/*`).

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::{
    Json,
    extract::{ConnectInfo, Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{Html, IntoResponse, Response},
};
use satya_rules_book::{build_rules_catalog_response, get_rules_chapter};
use satya_schema::{
    AccountRecoveryRequest, AccountRecoveryResponse, AccountRole, AccountSecurityEvent,
    AccountSecurityEventType, AdminSetUserRoleRequest, AiGmProviderConfig, AiProviderKind,
    AuthSuccessResponse, CampaignDirectoryEvent, CampaignDirectoryEventType, CreateSessionRequest,
    DeliveryChannel, JoinSessionRequest, LeaveSessionRequest, LifecycleEventType, LoginRequest,
    LogoutRequest, Participant, PasswordResetConfirmRequest, PasswordResetConfirmResponse,
    RegisterRequest, RulesBookCatalogResponse, RulesChapterDocument, SessionAccessEvent,
    SessionAccessEventType, SessionEnterResponse, SessionLifecycleEvent, SessionMode, SessionRole,
    UpdateProfileRequest, subjects,
};
use satya_session_store::{
    CreateSessionParams, PasswordResetRequestOutcome, sha256_hex,
    validation::{
        validate_account_password, validate_api_key_header_safe, validate_provider_base_url,
    },
};
use satya_storage::TopicMetricsSnapshot;
use satya_web_ssr::render_satya_app_html;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::api_auth::{
    AdminUser, ApiError, AuthBearer, AuthTransport, AuthUser, build_auth_cookie_header,
    build_clear_auth_cookie_header, is_request_https,
};
use crate::email_notifier::OutboundEmail;
use crate::rate_limit::{RateLimitBucket, extract_client_ip};
use crate::state::SignalingAppState;
use satya_storage::EmailProviderKind;

fn current_wasm_pkg_version() -> String {
    let wasm_path = std::path::PathBuf::from(crate::resolve_pkg_dir()).join("satya_web_bg.wasm");
    let Ok(meta) = std::fs::metadata(&wasm_path) else {
        return String::new();
    };
    let mtime_secs = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{mtime_secs}-{}", meta.len())
}

/// Renders the Leptos SSR HTML application shell at `GET /`.
pub async fn index_handler() -> Html<String> {
    let ver = current_wasm_pkg_version();
    Html(render_satya_app_html().replace("__SATYA_PKG_VER__", &ver))
}

/// Registers a new user account at `POST /api/auth/register`.
pub async fn register_handler(
    State(state): State<Arc<SignalingAppState>>,
    peer: Option<ConnectInfo<SocketAddr>>,
    headers: HeaderMap,
    Json(req): Json<RegisterRequest>,
) -> Result<Response, ApiError> {
    let ip = extract_client_ip(&headers, peer.map(|c| c.0.ip()));
    let reg_limit = state
        .storage
        .config()
        .quotas
        .max_registrations_per_ip_per_hour;
    state
        .rate_limiter
        .enforce(
            RateLimitBucket::RegisterIp,
            &ip,
            reg_limit,
            Duration::from_secs(3600),
            "Registration",
        )
        .await?;

    let auth_resp = state
        .auth
        .register_user_with_email(
            &req.username,
            &req.password,
            &req.display_name,
            req.email.as_deref(),
        )
        .await
        .map_err(|e| ApiError::bad_request(e.to_string()))?;

    let max_age_secs = (state.storage.config().quotas.auth_token_ttl_hours as i64).saturating_mul(3600);
    let cookie = build_auth_cookie_header(
        &auth_resp.auth_token,
        max_age_secs,
        is_request_https(&state, &headers),
    );
    Ok((StatusCode::OK, [(header::SET_COOKIE, cookie)], Json(auth_resp)).into_response())
}

/// Authenticates an existing user account at `POST /api/auth/login`.
pub async fn login_handler(
    State(state): State<Arc<SignalingAppState>>,
    peer: Option<ConnectInfo<SocketAddr>>,
    headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> Result<Response, ApiError> {
    let ip = extract_client_ip(&headers, peer.map(|c| c.0.ip()));
    let quotas = &state.storage.config().quotas;
    state
        .rate_limiter
        .enforce(
            RateLimitBucket::LoginIp,
            &ip,
            quotas.max_logins_per_ip_per_min,
            Duration::from_secs(60),
            "Login",
        )
        .await?;

    let norm_user = req.username.trim().to_lowercase();
    if !norm_user.is_empty() {
        state
            .rate_limiter
            .enforce(
                RateLimitBucket::LoginUser,
                &norm_user,
                quotas.max_logins_per_username_per_min,
                Duration::from_secs(60),
                "Account login",
            )
            .await?;
    }

    let auth_resp = state
        .auth
        .authenticate_user(&req.username, &req.password)
        .await
        .map_err(|e| ApiError::unauthorized(e.to_string()))?;

    let max_age_secs = (quotas.auth_token_ttl_hours as i64).saturating_mul(3600);
    let cookie = build_auth_cookie_header(
        &auth_resp.auth_token,
        max_age_secs,
        is_request_https(&state, &headers),
    );
    Ok((StatusCode::OK, [(header::SET_COOKIE, cookie)], Json(auth_resp)).into_response())
}

/// Typed response returned by `POST /api/auth/logout` and `POST /api/auth/logout-all`.
#[derive(Debug, Serialize)]
pub struct LogoutStatusResponse {
    pub status: &'static str,
    pub user_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    pub disconnected_sessions: Vec<String>,
}

/// Revokes the caller's auth token and disconnects them from any active sessions at `POST /api/auth/logout`.
pub async fn logout_handler(
    State(state): State<Arc<SignalingAppState>>,
    headers: HeaderMap,
    AuthBearer { header_value, .. }: AuthBearer,
    body: Option<Json<LogoutRequest>>,
) -> Result<Response, ApiError> {
    let req = body.map(|Json(r)| r).unwrap_or_default();
    let reason = req
        .reason
        .unwrap_or_else(|| "User logged out of session".to_string());

    let (user, disconnected_sessions) = state
        .auth
        .logout_user(&header_value)
        .await
        .ok_or_else(|| ApiError::unauthorized("Invalid or already revoked auth token"))?;
    state.disconnect_account_sockets(&user.user_id).await;

    let mut disconnected_ids = Vec::with_capacity(disconnected_sessions.len());
    let mut last_mode = SessionMode::Ttrpg;
    for summary in &disconnected_sessions {
        disconnected_ids.push(summary.session_id.clone());
        last_mode = summary.session_mode;
        state
            .process_session_disconnect(summary, LifecycleEventType::ParticipantLeft, &reason)
            .await;
    }

    let lifecycle_session_id = req
        .session_id
        .or_else(|| disconnected_ids.first().cloned())
        .unwrap_or_else(|| "auth-session".to_string());

    if let Ok(meta) = state.storage.registry().build_metadata(
        state.next_seq(),
        subjects::SESSION_LIFECYCLE,
        1,
        &lifecycle_session_id,
        last_mode,
    ) {
        let ev = SessionLifecycleEvent {
            metadata: meta,
            lifecycle_type: LifecycleEventType::UserLoggedOut,
            actor: user.as_participant(SessionRole::Participant, None),
            target_participant: None,
            password_protected: true,
            roster_snapshot: Vec::new(),
            reason: Some(reason),
        };
        let _ = state.storage.log_session_lifecycle(&ev).await;
    }

    let clear_cookie = build_clear_auth_cookie_header(is_request_https(&state, &headers));
    Ok((
        StatusCode::OK,
        [(header::SET_COOKIE, clear_cookie)],
        Json(LogoutStatusResponse {
            status: "logged_out",
            user_id: user.user_id,
            username: Some(user.username),
            disconnected_sessions: disconnected_ids,
        }),
    )
        .into_response())
}

/// Revokes ALL active auth tokens and join tokens for the authenticated user and closes all sockets (`POST /api/auth/logout-all`).
pub async fn logout_all_handler(
    State(state): State<Arc<SignalingAppState>>,
    headers: HeaderMap,
    AuthUser(user): AuthUser,
) -> Response {
    let disconnected_sessions = state.auth.revoke_all_user_tokens(&user.user_id).await;
    state.disconnect_account_sockets(&user.user_id).await;
    state.disconnect_user_session_sockets(&user.user_id).await;
    state.ai_agent_bridge.revoke_user_tokens(&user.user_id).await;

    let mut disconnected_ids = Vec::with_capacity(disconnected_sessions.len());
    for summary in &disconnected_sessions {
        disconnected_ids.push(summary.session_id.clone());
        state
            .process_session_disconnect(
                summary,
                LifecycleEventType::ParticipantLeft,
                "All sessions revoked by user",
            )
            .await;
    }

    let clear_cookie = build_clear_auth_cookie_header(is_request_https(&state, &headers));
    (
        StatusCode::OK,
        [(header::SET_COOKIE, clear_cookie)],
        Json(LogoutStatusResponse {
            status: "revoked_all",
            user_id: user.user_id,
            username: None,
            disconnected_sessions: disconnected_ids,
        }),
    )
        .into_response()
}

fn anonymous_security_actor() -> Participant {
    Participant::human(
        "anonymous",
        "anonymous",
        "Anonymous Requester",
        SessionRole::Observer,
    )
}

struct AccountSecurityAudit<'a> {
    event_type: AccountSecurityEventType,
    actor: Participant,
    identifier_sha256: Option<String>,
    email_sha256: Option<String>,
    client_ip_sha256: Option<String>,
    request_id: Option<String>,
    delivery_channel: Option<DeliveryChannel>,
    revoked_session_count: i32,
    reason: Option<&'a str>,
}

async fn emit_account_security_event(state: &SignalingAppState, audit: AccountSecurityAudit<'_>) {
    if let Ok(meta) = state.storage.registry().build_metadata(
        state.next_seq(),
        subjects::ACCOUNT_SECURITY,
        1,
        "account-security",
        SessionMode::Ttrpg,
    ) {
        let ev = AccountSecurityEvent {
            metadata: meta,
            event_type: audit.event_type,
            actor: audit.actor,
            identifier_sha256: audit.identifier_sha256,
            email_sha256: audit.email_sha256,
            client_ip_sha256: audit.client_ip_sha256,
            request_id: audit.request_id,
            delivery_channel: audit.delivery_channel.map(|ch| ch.as_str().to_string()),
            revoked_session_count: audit.revoked_session_count,
            reason: audit.reason.map(str::to_string),
        };
        let _ = state.storage.log_account_security(&ev).await;
    }
}

/// Initiates username reminder & single-use password reset email delivery (`POST /api/auth/recovery/request`).
pub async fn request_account_recovery_handler(
    State(state): State<Arc<SignalingAppState>>,
    peer: Option<ConnectInfo<SocketAddr>>,
    headers: HeaderMap,
    Json(req): Json<AccountRecoveryRequest>,
) -> Result<Json<AccountRecoveryResponse>, ApiError> {
    let ip = extract_client_ip(&headers, peer.map(|c| c.0.ip()));
    let client_ip_sha256 = Some(sha256_hex(ip.as_bytes()));
    let quotas = &state.storage.config().quotas;
    let trimmed = req.identifier.trim();
    let norm_id_opt = (!trimmed.is_empty() && trimmed.len() <= 254)
        .then(|| trimmed.strip_prefix('@').unwrap_or(trimmed).to_lowercase());
    let identifier_sha256 = norm_id_opt.as_deref().map(|s| sha256_hex(s.as_bytes()));

    if let Err(err) = state
        .rate_limiter
        .enforce(
            RateLimitBucket::RecoveryIp,
            &ip,
            quotas.max_recovery_requests_per_ip_per_hour,
            Duration::from_secs(3600),
            "Recovery request",
        )
        .await
    {
        emit_account_security_event(
            &state,
            AccountSecurityAudit {
                event_type: AccountSecurityEventType::RecoveryRateLimited,
                actor: anonymous_security_actor(),
                identifier_sha256,
                email_sha256: None,
                client_ip_sha256,
                request_id: None,
                delivery_channel: None,
                revoked_session_count: 0,
                reason: Some("per_ip_limit"),
            },
        )
        .await;
        return Err(err);
    }

    let Some(norm_id) = norm_id_opt.filter(|_| !trimmed.chars().any(char::is_control)) else {
        return Err(ApiError::bad_request(
            "Please enter a valid email address or username",
        ));
    };

    let id_window_secs = quotas.recovery_email_window_mins.max(1).saturating_mul(60);
    if let Err(err) = state
        .rate_limiter
        .enforce(
            RateLimitBucket::RecoveryIp,
            &format!("id:{norm_id}"),
            quotas.max_recovery_requests_per_identifier_per_hour,
            Duration::from_secs(id_window_secs),
            "Account recovery",
        )
        .await
    {
        emit_account_security_event(
            &state,
            AccountSecurityAudit {
                event_type: AccountSecurityEventType::RecoveryRateLimited,
                actor: anonymous_security_actor(),
                identifier_sha256,
                email_sha256: None,
                client_ip_sha256,
                request_id: None,
                delivery_channel: None,
                revoked_session_count: 0,
                reason: Some("per_identifier_limit"),
            },
        )
        .await;
        return Err(err);
    }

    match state.auth.request_password_reset(trimmed).await {
        Ok(PasswordResetRequestOutcome::Issued(issued)) => {
            let app_url = state
                .storage
                .config()
                .email
                .public_app_url
                .trim_end_matches('/');
            let reset_url = format!("{app_url}/#reset_token={}", issued.raw_token);
            let request_id = format!("rec_{}", uuid::Uuid::now_v7());
            let email_msg = OutboundEmail {
                to_email: issued.to_email,
                subject: "[Satya] Account Recovery & Password Reset".to_string(),
                body_text: format!(
                    "Hello {},\n\n\
                    We received a request to recover your Satya account.\n\n\
                    Your username is: @{}\n\n\
                    To reset your password, open this link (valid for {} minutes, single-use):\n\
                    {}\n\n\
                    Or paste this reset token into the Account Recovery panel:\n\
                    {}\n\n\
                    If you did not request this, you can safely ignore this email; your password has not been changed.\n",
                    issued.account.display_name,
                    issued.account.username,
                    issued.ttl_mins,
                    reset_url,
                    issued.raw_token,
                ),
                request_id: request_id.clone(),
                redact_body_in_outbox: true,
            };
            let email_cfg = &state.storage.config().email;
            let uses_remote_http =
                email_cfg.enabled && email_cfg.provider != EmailProviderKind::LocalOutbox;
            let delivery_channel = if uses_remote_http {
                // Dispatch external HTTP email asynchronously so response timing never reveals
                // whether an account/email exists.
                let notifier = state.email_notifier.clone();
                tokio::spawn(async move {
                    let _ = notifier.send_email(&email_msg).await;
                });
                DeliveryChannel::Email
            } else {
                match state.email_notifier.send_email(&email_msg).await {
                    Ok(res) => res.channel,
                    Err(_) => DeliveryChannel::EmailFailed,
                }
            };
            emit_account_security_event(
                &state,
                AccountSecurityAudit {
                    event_type: AccountSecurityEventType::RecoveryRequested,
                    actor: issued
                        .account
                        .as_participant(SessionRole::Participant, None),
                    identifier_sha256,
                    email_sha256: Some(issued.email_sha256),
                    client_ip_sha256,
                    request_id: Some(request_id),
                    delivery_channel: Some(delivery_channel),
                    revoked_session_count: 0,
                    reason: None,
                },
            )
            .await;
        }
        Ok(PasswordResetRequestOutcome::EmailRateLimited {
            account,
            email_sha256,
            ..
        }) => {
            emit_account_security_event(
                &state,
                AccountSecurityAudit {
                    event_type: AccountSecurityEventType::RecoveryRateLimited,
                    actor: account.as_participant(SessionRole::Participant, None),
                    identifier_sha256,
                    email_sha256: Some(email_sha256),
                    client_ip_sha256,
                    request_id: None,
                    delivery_channel: None,
                    revoked_session_count: 0,
                    reason: Some("per_email_window_limit"),
                },
            )
            .await;
        }
        Ok(PasswordResetRequestOutcome::NoMatch) | Err(_) => {
            emit_account_security_event(
                &state,
                AccountSecurityAudit {
                    event_type: AccountSecurityEventType::RecoveryIgnored,
                    actor: anonymous_security_actor(),
                    identifier_sha256,
                    email_sha256: None,
                    client_ip_sha256,
                    request_id: None,
                    delivery_channel: None,
                    revoked_session_count: 0,
                    reason: Some("no_matching_account_or_email"),
                },
            )
            .await;
        }
    }

    Ok(Json(AccountRecoveryResponse {
        status: "accepted".to_string(),
        message: "If an account with an email on file matches that email or username, recovery instructions (including your username and a password reset link) have been sent.".to_string(),
    }))
}

/// Validates a single-use password reset token, updates the user's password hash, and revokes all
/// active auth/join tokens and live WebSocket sessions (`POST /api/auth/recovery/confirm`).
pub async fn confirm_password_reset_handler(
    State(state): State<Arc<SignalingAppState>>,
    peer: Option<ConnectInfo<SocketAddr>>,
    headers: HeaderMap,
    Json(req): Json<PasswordResetConfirmRequest>,
) -> Result<Json<PasswordResetConfirmResponse>, ApiError> {
    let ip = extract_client_ip(&headers, peer.map(|c| c.0.ip()));
    let client_ip_sha256 = Some(sha256_hex(ip.as_bytes()));
    let limit = state
        .storage
        .config()
        .quotas
        .max_recovery_confirms_per_ip_per_min;
    if let Err(err) = state
        .rate_limiter
        .enforce(
            RateLimitBucket::RecoveryConfirmIp,
            &ip,
            limit,
            Duration::from_secs(60),
            "Password reset",
        )
        .await
    {
        emit_account_security_event(
            &state,
            AccountSecurityAudit {
                event_type: AccountSecurityEventType::RecoveryRateLimited,
                actor: anonymous_security_actor(),
                identifier_sha256: None,
                email_sha256: None,
                client_ip_sha256,
                request_id: None,
                delivery_channel: None,
                revoked_session_count: 0,
                reason: Some("confirm_per_ip_limit"),
            },
        )
        .await;
        return Err(err);
    }

    match state
        .auth
        .confirm_password_reset(&req.token, &req.new_password)
        .await
    {
        Ok((user, disconnected_sessions)) => {
            state.disconnect_account_sockets(&user.user_id).await;
            state.disconnect_user_session_sockets(&user.user_id).await;
            state.ai_agent_bridge.revoke_user_tokens(&user.user_id).await;
            for summary in &disconnected_sessions {
                state
                    .process_session_disconnect(
                        summary,
                        LifecycleEventType::ParticipantLeft,
                        "Password reset completed",
                    )
                    .await;
            }
            let email_sha256 = user
                .email
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|em| sha256_hex(em.to_lowercase().as_bytes()));
            emit_account_security_event(
                &state,
                AccountSecurityAudit {
                    event_type: AccountSecurityEventType::PasswordResetCompleted,
                    actor: user.as_participant(SessionRole::Participant, None),
                    identifier_sha256: None,
                    email_sha256,
                    client_ip_sha256,
                    request_id: None,
                    delivery_channel: None,
                    revoked_session_count: disconnected_sessions.len() as i32,
                    reason: Some("password_reset_completed"),
                },
            )
            .await;
            Ok(Json(PasswordResetConfirmResponse {
                status: "reset".to_string(),
                username: user.username.clone(),
                message: format!(
                    "Password updated for @{}. You can now log in with your new password.",
                    user.username
                ),
            }))
        }
        Err(e) => {
            let reason_code = if validate_account_password(&req.new_password).is_err() {
                "password_policy_violation"
            } else {
                "invalid_or_expired_token"
            };
            emit_account_security_event(
                &state,
                AccountSecurityAudit {
                    event_type: AccountSecurityEventType::PasswordResetFailed,
                    actor: anonymous_security_actor(),
                    identifier_sha256: None,
                    email_sha256: None,
                    client_ip_sha256,
                    request_id: None,
                    delivery_channel: None,
                    revoked_session_count: 0,
                    reason: Some(reason_code),
                },
            )
            .await;
            Err(ApiError::bad_request(e.to_string()))
        }
    }
}

/// Creates a new password-protected session at `POST /api/sessions/create`.
pub async fn create_session_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthUser(user): AuthUser,
    Json(req): Json<CreateSessionRequest>,
) -> Result<Json<SessionEnterResponse>, ApiError> {
    if !user.account_role.can_host_sessions() {
        if let Ok(meta) = state.storage.registry().build_metadata(
            state.next_seq(),
            subjects::SESSION_ACCESS,
            1,
            &req.session_id,
            req.session_mode,
        ) {
            let ev = SessionAccessEvent {
                metadata: meta,
                event_type: SessionAccessEventType::QuotaRejected,
                actor: user.as_participant(req.role, None),
                target_participant: None,
                request_id: None,
                campaign_id: req.campaign_id.clone(),
                requested_role: Some(req.role),
                delivery_channel: None,
                reason: Some("USER account role is not authorized to host sessions".to_string()),
            };
            let _ = state.storage.log_session_access(&ev).await;
        }
        return Err(ApiError::forbidden(
            "GM or Admin account role required to create sessions",
        ));
    }

    let create_limit = state.storage.config().quotas.max_creates_per_user_per_hour;
    if let Err(err) = state
        .rate_limiter
        .enforce(
            RateLimitBucket::SessionCreateUser,
            &user.user_id,
            create_limit,
            Duration::from_secs(3600),
            "Session creation",
        )
        .await
    {
        if let Ok(meta) = state.storage.registry().build_metadata(
            state.next_seq(),
            subjects::SESSION_ACCESS,
            1,
            &req.session_id,
            req.session_mode,
        ) {
            let ev = SessionAccessEvent {
                metadata: meta,
                event_type: SessionAccessEventType::RateLimitRejected,
                actor: user.as_participant(req.role, None),
                target_participant: None,
                request_id: None,
                campaign_id: req.campaign_id.clone(),
                requested_role: Some(req.role),
                delivery_channel: None,
                reason: Some(format!(
                    "Session creation rate limit exceeded (retry_after_secs={})",
                    err.retry_after_secs.unwrap_or(1)
                )),
            };
            let _ = state.storage.log_session_access(&ev).await;
        }
        return Err(err);
    }

    let params = CreateSessionParams {
        session_id: &req.session_id,
        session_password: &req.session_password,
        session_mode: req.session_mode,
        role: req.role,
        display_name_override: req.display_name,
        enable_ai_gm: req.enable_ai_gm,
        campaign_id: req.campaign_id.as_deref(),
        title: req.title.clone(),
        is_discoverable: req.is_discoverable,
        allow_join_requests: req.allow_join_requests,
    };

    let (join_token, self_participant, mut roster) =
        match state.auth.create_session_with_params(&user, params).await {
            Ok(res) => res,
            Err(e) => {
                let msg = e.to_string();
                if msg.starts_with("Quota exceeded:") {
                    if let Ok(meta) = state.storage.registry().build_metadata(
                        state.next_seq(),
                        subjects::SESSION_ACCESS,
                        1,
                        &req.session_id,
                        req.session_mode,
                    ) {
                        let ev = SessionAccessEvent {
                            metadata: meta,
                            event_type: SessionAccessEventType::QuotaRejected,
                            actor: user.as_participant(req.role, None),
                            target_participant: None,
                            request_id: None,
                            campaign_id: req.campaign_id.clone(),
                            requested_role: Some(req.role),
                            delivery_channel: None,
                            reason: Some(msg.clone()),
                        };
                        let _ = state.storage.log_session_access(&ev).await;
                    }
                    return Err(ApiError::too_many_requests(msg, None));
                }
                return Err(ApiError::bad_request(msg));
            }
        };

    // Clear any stale pre-existing bridge tokens or guardrail state for this session ID.
    let _ = state.ai_agent_bridge.revoke_session(&req.session_id).await;
    state.ai_guardrails.clear_session(&req.session_id).await;

    if req.session_mode == SessionMode::Ttrpg && req.enable_ai_gm {
        let ai_defaults = &state.storage.config().ai_gm;
        let default_provider =
            AiProviderKind::from_code_str(&ai_defaults.default_provider).unwrap_or_default();
        let mut ai_cfg = req.ai_gm_config.unwrap_or_else(|| AiGmProviderConfig {
            provider: default_provider,
            model_id: ai_defaults.reasoning_model.clone(),
            vision_model_id: Some(ai_defaults.vision_model.clone()),
            temperature: ai_defaults.temperature,
            persona_id: ai_defaults.persona_id.clone(),
            api_key: None,
            base_url: if default_provider == AiProviderKind::Ollama {
                Some(ai_defaults.ollama_base_url.clone())
            } else {
                None
            },
            clear_api_key: false,
        });
        if let Some(ref raw_key) = ai_cfg.api_key
            && !raw_key.trim().is_empty()
        {
            ai_cfg.api_key = validate_api_key_header_safe(raw_key).ok();
        }
        if let Some(ref raw_url) = ai_cfg.base_url
            && !raw_url.trim().is_empty()
        {
            ai_cfg.base_url = validate_provider_base_url(
                ai_cfg.provider.code(),
                raw_url,
                &ai_defaults.ollama_base_url,
                &ai_defaults.allowed_provider_base_urls,
            )
            .ok();
        }
        if let Ok((_, updated_roster)) = state
            .auth
            .configure_session_ai_gm(&req.session_id, &user.user_id, ai_cfg)
            .await
        {
            roster = updated_roster;
        }
    }

    if let Ok(meta) = state.storage.registry().build_metadata(
        state.next_seq(),
        subjects::SESSION_LIFECYCLE,
        1,
        &req.session_id,
        req.session_mode,
    ) {
        let ev = SessionLifecycleEvent {
            metadata: meta,
            lifecycle_type: LifecycleEventType::SessionCreated,
            actor: self_participant.clone(),
            target_participant: None,
            password_protected: true,
            roster_snapshot: roster.clone(),
            reason: Some("Host created password-protected session".to_string()),
        };
        let _ = state.storage.log_session_lifecycle(&ev).await;
    }

    if req.campaign_id.is_some()
        && let Ok(meta) = state.storage.registry().build_metadata(
            state.next_seq(),
            subjects::CAMPAIGN_DIRECTORY,
            1,
            &req.session_id,
            req.session_mode,
        )
    {
        let ev = CampaignDirectoryEvent {
            metadata: meta,
            event_type: CampaignDirectoryEventType::SessionAssignedToCampaign,
            actor: self_participant.clone(),
            owner_user_id: Some(user.user_id),
            campaign_id: req.campaign_id,
            campaign_title: req.title,
            campaign_slug: None,
            search_query_sha256: None,
            result_count: 1,
            discoverable: req.is_discoverable,
        };
        let _ = state.storage.log_campaign_directory(&ev).await;
    }

    let history = state
        .auth
        .build_session_history_snapshot(&req.session_id, &self_participant)
        .await;

    Ok(Json(SessionEnterResponse {
        session_id: req.session_id,
        session_mode: req.session_mode,
        join_token,
        self_participant,
        roster,
        history: Some(history),
    }))
}

/// Joins an existing session at `POST /api/sessions/join` via password OR user-bound `approval_token`.
pub async fn join_session_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthUser(user): AuthUser,
    Json(req): Json<JoinSessionRequest>,
) -> Result<Json<SessionEnterResponse>, ApiError> {
    let join_limit = state
        .storage
        .config()
        .quotas
        .max_session_joins_per_user_per_min;
    state
        .rate_limiter
        .enforce(
            RateLimitBucket::SessionJoinUser,
            &user.user_id,
            join_limit,
            Duration::from_secs(60),
            "Session join",
        )
        .await?;
    let join_sess_key = format!("{}:{}", user.user_id, req.session_id.trim());
    state
        .rate_limiter
        .enforce(
            RateLimitBucket::SessionJoinIp,
            &join_sess_key,
            join_limit.min(10),
            Duration::from_secs(60),
            "Room join",
        )
        .await?;

    let (join_token, session_mode, self_participant, roster, consumed_req_id) = state
        .auth
        .join_session_with_approval(
            &user,
            &req.session_id,
            &req.session_password,
            req.approval_token.as_deref(),
            req.role,
            req.display_name,
        )
        .await
        .map_err(|e| ApiError::forbidden(e.to_string()))?;

    if let Some(req_id) = consumed_req_id
        && let Ok(meta) = state.storage.registry().build_metadata(
            state.next_seq(),
            subjects::SESSION_ACCESS,
            1,
            &req.session_id,
            session_mode,
        )
    {
        let acc_ev = SessionAccessEvent {
            metadata: meta,
            event_type: SessionAccessEventType::JoinRequestConsumed,
            actor: self_participant.clone(),
            target_participant: None,
            request_id: Some(req_id),
            campaign_id: None,
            requested_role: Some(req.role),
            delivery_channel: Some(DeliveryChannel::ApprovalToken.as_str().to_string()),
            reason: Some("Approved join token consumed".to_string()),
        };
        let _ = state.storage.log_session_access(&acc_ev).await;
    }

    if let Ok(meta) = state.storage.registry().build_metadata(
        state.next_seq(),
        subjects::SESSION_LIFECYCLE,
        1,
        &req.session_id,
        session_mode,
    ) {
        let ev = SessionLifecycleEvent {
            metadata: meta,
            lifecycle_type: LifecycleEventType::ParticipantJoined,
            actor: self_participant.clone(),
            target_participant: None,
            password_protected: true,
            roster_snapshot: roster.clone(),
            reason: Some(
                if req
                    .approval_token
                    .as_deref()
                    .is_some_and(|s| !s.trim().is_empty())
                {
                    "Authenticated user joined with GM approval grant".to_string()
                } else {
                    "Authenticated user joined with valid session password".to_string()
                },
            ),
        };
        let _ = state.storage.log_session_lifecycle(&ev).await;
    }

    let history = state
        .auth
        .build_session_history_snapshot(&req.session_id, &self_participant)
        .await;

    Ok(Json(SessionEnterResponse {
        session_id: req.session_id,
        session_mode,
        join_token,
        self_participant,
        roster,
        history: Some(history),
    }))
}

/// Typed response returned by `POST /api/sessions/leave`.
#[derive(Debug, Serialize)]
pub struct LeaveSessionResponse {
    pub status: &'static str,
    pub session_id: String,
    pub user_id: String,
    pub remaining_roster: Vec<Participant>,
}

/// Explicitly leaves an active session at `POST /api/sessions/leave`.
pub async fn leave_session_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthUser(user): AuthUser,
    Json(req): Json<LeaveSessionRequest>,
) -> Json<LeaveSessionResponse> {
    let reason = req
        .reason
        .unwrap_or_else(|| "User disconnected from session".to_string());

    if let Some(summary) = state
        .auth
        .leave_session(&req.session_id, &user.user_id)
        .await
    {
        state
            .process_session_disconnect(&summary, LifecycleEventType::ParticipantLeft, &reason)
            .await;

        Json(LeaveSessionResponse {
            status: "disconnected",
            session_id: summary.session_id,
            user_id: user.user_id,
            remaining_roster: summary.remaining_roster,
        })
    } else {
        Json(LeaveSessionResponse {
            status: "already_disconnected",
            session_id: req.session_id,
            user_id: user.user_id,
            remaining_roster: Vec::new(),
        })
    }
}

/// JSON response returned by `GET /api/storage/metrics` containing per-topic telemetry.
#[derive(Debug, Serialize)]
pub struct StorageMetricsResponse {
    /// Metrics snapshots for all Apache Iggy topics.
    pub topics: Vec<TopicMetricsSnapshot>,
}

/// Returns per-topic Apache Iggy & Avro storage metrics at `GET /api/storage/metrics` (requires `AccountRole::Admin`).
pub async fn storage_metrics_handler(
    State(state): State<Arc<SignalingAppState>>,
    _admin: AdminUser,
) -> Json<StorageMetricsResponse> {
    let topics = state.storage.metrics_snapshot().await;
    Json(StorageMetricsResponse { topics })
}

/// Flushes buffered Avro container batches across all topics at `POST /api/storage/flush` (requires `AccountRole::Admin`).
pub async fn storage_flush_handler(
    State(state): State<Arc<SignalingAppState>>,
    _admin: AdminUser,
) -> Json<serde_json::Value> {
    let flushed = state.storage.flush_all_topics().await.unwrap_or_default();
    Json(json!({ "flushed_files": flushed }))
}

/// Optional query parameters for `GET /api/rules`.
#[derive(Debug, Default, Deserialize)]
pub struct RulesCatalogQuery {
    /// Optional keyword search query across all chapters in `docs/ttrpg/`.
    pub q: Option<String>,
    /// Maximum number of ranked search hits to return (default `8`).
    pub limit: Option<usize>,
}

/// Returns the canonical Satya TTRPG Rules Book chapter catalog and optional `?q=` search hits at `GET /api/rules`.
pub async fn list_rules_handler(
    Query(params): Query<RulesCatalogQuery>,
) -> Json<RulesBookCatalogResponse> {
    let limit = params.limit.unwrap_or(8).clamp(1, 25);
    Json(build_rules_catalog_response(params.q.as_deref(), limit))
}

/// Returns a single Satya TTRPG Rules Book chapter (metadata, raw Markdown, and rendered HTML) at `GET /api/rules/:chapter_id`.
pub async fn get_rules_chapter_handler(
    Path(chapter_id): Path<String>,
) -> Result<Json<RulesChapterDocument>, ApiError> {
    get_rules_chapter(&chapter_id)
        .map(Json)
        .ok_or_else(|| ApiError::not_found(format!("Rules chapter '{chapter_id}' not found")))
}

/// Updates the caller's display name and/or private email at `PATCH /api/auth/profile`.
pub async fn update_profile_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthBearer {
        user,
        header_value,
        transport,
    }: AuthBearer,
    Json(req): Json<UpdateProfileRequest>,
) -> Result<Json<AuthSuccessResponse>, ApiError> {
    let clean = match transport {
        AuthTransport::Bearer => header_value
            .strip_prefix("Bearer ")
            .unwrap_or(&header_value)
            .trim()
            .to_string(),
        AuthTransport::Cookie => String::new(),
    };
    let updated = state
        .auth
        .update_user_profile(
            &user.user_id,
            req.display_name.as_deref(),
            req.email.as_deref(),
        )
        .await
        .map_err(|e| ApiError::bad_request(e.to_string()))?;

    Ok(Json(AuthSuccessResponse {
        auth_token: clean,
        user_id: updated.user_id,
        username: updated.username,
        display_name: updated.display_name,
        account_role: updated.account_role,
        plan_tier: updated.plan_tier,
        email: updated.email,
    }))
}

/// Typed response returned by `POST /api/admin/users/role`.
#[derive(Debug, Serialize)]
pub struct AdminSetRoleResponse {
    pub status: &'static str,
    pub user_id: String,
    pub username: String,
    pub account_role: AccountRole,
}

/// Promotes or demotes a user's [`AccountRole`] (`USER` / `GM` / `ADMIN`) at `POST /api/admin/users/role`
/// (requires [`AccountRole::Admin`]).
pub async fn admin_set_user_role_handler(
    State(state): State<Arc<SignalingAppState>>,
    AdminUser(admin): AdminUser,
    Json(req): Json<AdminSetUserRoleRequest>,
) -> Result<Json<AdminSetRoleResponse>, ApiError> {
    let updated = state
        .auth
        .set_user_account_role(&req.username, req.account_role)
        .await
        .map_err(|e| {
            let msg = e.to_string();
            if msg.contains("last remaining Admin") {
                ApiError::conflict(msg)
            } else {
                ApiError::not_found(msg)
            }
        })?;

    if updated.account_role == AccountRole::User {
        state.ai_agent_bridge.revoke_user_tokens(&updated.user_id).await;
    }
    tracing::warn!(
        admin_user_id = %admin.user_id,
        target_user_id = %updated.user_id,
        target_username = %updated.username,
        new_role = %updated.account_role.as_db_str(),
        "Admin updated user account role"
    );
    if let Ok(meta) = state.storage.registry().build_metadata(
        state.next_seq(),
        subjects::SESSION_LOG,
        1,
        "admin-audit",
        SessionMode::Ttrpg,
    ) {
        let log_ev = satya_schema::SessionLogEvent {
            metadata: meta,
            log_id: format!("log_{}", uuid::Uuid::now_v7()),
            level: satya_schema::LogLevel::Warn,
            service_name: "satya-signaling".to_string(),
            actor: Some(admin.as_participant(SessionRole::Host, None)),
            trace_id: None,
            span_id: None,
            parent_span_id: None,
            lineage_id: None,
            parent_lineage_ids: Vec::new(),
            log_line: format!(
                "ADMIN_ROLE_CHANGE actor={} target={} new_role={}",
                admin.user_id,
                updated.user_id,
                updated.account_role.as_db_str()
            ),
        };
        let _ = state.storage.log_session_log(&log_ev).await;
    }

    Ok(Json(AdminSetRoleResponse {
        status: "updated",
        user_id: updated.user_id,
        username: updated.username,
        account_role: updated.account_role,
    }))
}
