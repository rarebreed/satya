//! Commercial cloud billing webhooks (Paddle & Stripe), `.satyapack` entitlement checks,
//! and account entitlement inspection endpoints (`--features cloud`).
//!
//! Signature verification delegates to [`satya_cloud_integrations::webhook_crypto`].

use std::sync::Arc;

use axum::{Json, extract::State};
#[cfg(feature = "cloud")]
use axum::{body::Bytes, http::HeaderMap};
#[cfg(feature = "cloud")]
use chrono::Utc;
use satya_schema::{
    AccountEntitlementsResponse, AdminUpdateEntitlementRequest, PlanTier, SubscriptionStatus,
};
use satya_session_store::{UpsertSubscriptionParams, UserAccount};
use serde_json::json;

use crate::api_auth::{AdminUser, ApiError, AuthUser};
use crate::state::SignalingAppState;

pub use satya_cloud_integrations::webhook_crypto::{
    WEBHOOK_REPLAY_TOLERANCE_SECS, verify_paddle_webhook_signature, verify_stripe_webhook_signature,
};
fn non_empty_str(val: Option<&serde_json::Value>) -> Option<&str> {
    val.and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn resolve_tier_from_price_env(
    explicit_tier: Option<&str>,
    price_id: Option<&str>,
    pro_env: &str,
    guild_env: &str,
) -> PlanTier {
    if let Some(raw) = explicit_tier.map(str::trim).filter(|s| !s.is_empty()) {
        return PlanTier::from_db_str(raw);
    }
    if let Some(pid) = price_id.map(str::trim).filter(|s| !s.is_empty()) {
        if let Ok(guild_pid) = std::env::var(guild_env)
            && guild_pid.trim() == pid
        {
            return PlanTier::Guild;
        }
        if let Ok(pro_pid) = std::env::var(pro_env)
            && pro_pid.trim() == pid
        {
            return PlanTier::Pro;
        }
    }
    PlanTier::Pro
}

async fn resolve_webhook_user(
    state: &SignalingAppState,
    user_id: Option<&str>,
    username: Option<&str>,
) -> Result<UserAccount, ApiError> {
    state
        .auth
        .resolve_user_by_id_or_username(user_id, username)
        .await
        .ok_or_else(|| ApiError::bad_request("Webhook customer identity did not match a user"))
}

#[derive(Clone, Copy)]
enum WebhookProvider {
    Paddle,
    Stripe,
}

impl WebhookProvider {
    const fn name(self) -> &'static str {
        match self {
            Self::Paddle => "paddle",
            Self::Stripe => "stripe",
        }
    }

    const fn title(self) -> &'static str {
        match self {
            Self::Paddle => "Paddle",
            Self::Stripe => "Stripe",
        }
    }
}

enum NormalizedWebhookAction<'a> {
    Subscription {
        status: SubscriptionStatus,
        plan_tier: PlanTier,
        customer_id: Option<&'a str>,
        subscription_id: Option<&'a str>,
        period_end_us: Option<i64>,
    },
    PackGrant {
        pack_id: &'a str,
    },
    Ignored,
}

async fn dispatch_webhook_event(
    state: &SignalingAppState,
    provider: WebhookProvider,
    event_id: &str,
    event_type: &str,
    user_id_hint: Option<&str>,
    username_hint: Option<&str>,
    action: NormalizedWebhookAction<'_>,
) -> Result<serde_json::Value, ApiError> {
    if !state
        .auth
        .record_webhook_event_if_new(event_id, provider.name(), event_type)
        .await?
    {
        return Ok(json!({ "status": "duplicate", "event_id": event_id }));
    }
    let user = resolve_webhook_user(state, user_id_hint, username_hint).await?;
    match action {
        NormalizedWebhookAction::Subscription {
            status,
            plan_tier,
            customer_id,
            subscription_id,
            period_end_us,
        } => {
            let updated = state
                .auth
                .upsert_subscription(UpsertSubscriptionParams {
                    user_id: &user.user_id,
                    provider: provider.name(),
                    external_customer_id: customer_id,
                    external_subscription_id: subscription_id,
                    plan_tier,
                    status,
                    current_period_end_us: period_end_us,
                })
                .await?;
            Ok(json!({
                "status": "processed",
                "event_id": event_id,
                "user_id": updated.user_id,
                "plan_tier": updated.plan_tier,
            }))
        }
        NormalizedWebhookAction::PackGrant { pack_id } => {
            let rec = state
                .auth
                .grant_module_entitlement(&user.user_id, pack_id, provider.name(), None)
                .await?;
            Ok(json!({
                "status": "processed",
                "event_id": event_id,
                "user_id": user.user_id,
                "granted_pack_id": rec.pack_id,
            }))
        }
        NormalizedWebhookAction::Ignored => {
            Ok(json!({ "status": "ignored", "event_id": event_id }))
        }
    }
}

/// Processes a verified Paddle Billing webhook JSON payload idempotently.
pub async fn process_paddle_webhook_event(
    state: &SignalingAppState,
    payload: &serde_json::Value,
) -> Result<serde_json::Value, ApiError> {
    let event_id = non_empty_str(payload.get("event_id"))
        .ok_or_else(|| ApiError::bad_request("Missing event_id in Paddle webhook"))?;
    let event_type = non_empty_str(payload.get("event_type"))
        .ok_or_else(|| ApiError::bad_request("Missing event_type in Paddle webhook"))?;
    let data = payload
        .get("data")
        .ok_or_else(|| ApiError::bad_request("Missing data object in Paddle webhook"))?;
    let custom = data.get("custom_data");

    let action = match event_type {
        "subscription.created"
        | "subscription.activated"
        | "subscription.updated"
        | "subscription.resumed"
        | "subscription.canceled"
        | "subscription.past_due" => {
            let status = if event_type == "subscription.canceled" {
                SubscriptionStatus::Canceled
            } else {
                non_empty_str(data.get("status"))
                    .map(SubscriptionStatus::from_db_str)
                    .unwrap_or(SubscriptionStatus::Active)
            };
            let price_id = data
                .get("items")
                .and_then(|v| v.as_array())
                .and_then(|arr| arr.first())
                .and_then(|item| item.get("price"))
                .and_then(|p| non_empty_str(p.get("id")));
            NormalizedWebhookAction::Subscription {
                status,
                plan_tier: resolve_tier_from_price_env(
                    non_empty_str(custom.and_then(|c| c.get("plan_tier"))),
                    price_id,
                    "SATYA_PADDLE_PRICE_PRO",
                    "SATYA_PADDLE_PRICE_GUILD",
                ),
                customer_id: non_empty_str(data.get("customer_id")),
                subscription_id: non_empty_str(data.get("id")),
                period_end_us: non_empty_str(
                    data.get("current_billing_period")
                        .and_then(|p| p.get("ends_at")),
                )
                .and_then(|iso| chrono::DateTime::parse_from_rfc3339(iso).ok())
                .map(|dt| dt.timestamp_micros()),
            }
        }
        "transaction.completed" => match non_empty_str(custom.and_then(|c| c.get("pack_id"))) {
            Some(pack_id) => NormalizedWebhookAction::PackGrant { pack_id },
            None => NormalizedWebhookAction::Ignored,
        },
        _ => NormalizedWebhookAction::Ignored,
    };

    dispatch_webhook_event(
        state,
        WebhookProvider::Paddle,
        event_id,
        event_type,
        non_empty_str(custom.and_then(|c| c.get("user_id"))),
        non_empty_str(custom.and_then(|c| c.get("username"))),
        action,
    )
    .await
}

/// Processes a verified Stripe webhook JSON payload idempotently.
pub async fn process_stripe_webhook_event(
    state: &SignalingAppState,
    payload: &serde_json::Value,
) -> Result<serde_json::Value, ApiError> {
    let event_id = non_empty_str(payload.get("id"))
        .ok_or_else(|| ApiError::bad_request("Missing id in Stripe webhook"))?;
    let event_type = non_empty_str(payload.get("type"))
        .ok_or_else(|| ApiError::bad_request("Missing type in Stripe webhook"))?;
    let obj = payload
        .get("data")
        .and_then(|d| d.get("object"))
        .ok_or_else(|| ApiError::bad_request("Missing data.object in Stripe webhook"))?;
    let meta = obj.get("metadata");

    let action = match event_type {
        "customer.subscription.created"
        | "customer.subscription.updated"
        | "customer.subscription.deleted" => {
            let status = if event_type == "customer.subscription.deleted" {
                SubscriptionStatus::Canceled
            } else {
                non_empty_str(obj.get("status"))
                    .map(SubscriptionStatus::from_db_str)
                    .unwrap_or(SubscriptionStatus::Active)
            };
            let price_id = obj
                .get("items")
                .and_then(|i| i.get("data"))
                .and_then(|v| v.as_array())
                .and_then(|arr| arr.first())
                .and_then(|item| item.get("price"))
                .and_then(|p| non_empty_str(p.get("id")));
            NormalizedWebhookAction::Subscription {
                status,
                plan_tier: resolve_tier_from_price_env(
                    non_empty_str(meta.and_then(|m| m.get("plan_tier"))),
                    price_id,
                    "SATYA_STRIPE_PRICE_PRO",
                    "SATYA_STRIPE_PRICE_GUILD",
                ),
                customer_id: non_empty_str(obj.get("customer")),
                subscription_id: non_empty_str(obj.get("id")),
                period_end_us: obj
                    .get("current_period_end")
                    .and_then(|v| v.as_i64())
                    .map(|secs| secs.saturating_mul(1_000_000)),
            }
        }
        "checkout.session.completed" => {
            if let Some(pack_id) = non_empty_str(meta.and_then(|m| m.get("pack_id"))) {
                NormalizedWebhookAction::PackGrant { pack_id }
            } else if let Some(tier_str) = non_empty_str(meta.and_then(|m| m.get("plan_tier"))) {
                NormalizedWebhookAction::Subscription {
                    status: SubscriptionStatus::Active,
                    plan_tier: PlanTier::from_db_str(tier_str),
                    customer_id: non_empty_str(obj.get("customer")),
                    subscription_id: non_empty_str(obj.get("subscription")),
                    period_end_us: None,
                }
            } else {
                NormalizedWebhookAction::Ignored
            }
        }
        _ => NormalizedWebhookAction::Ignored,
    };

    dispatch_webhook_event(
        state,
        WebhookProvider::Stripe,
        event_id,
        event_type,
        non_empty_str(meta.and_then(|m| m.get("user_id")))
            .or_else(|| non_empty_str(obj.get("client_reference_id"))),
        non_empty_str(meta.and_then(|m| m.get("username"))),
        action,
    )
    .await
}

/// Returns the caller's plan tier, subscription state, effective limits, monthly usage ledger,
/// and owned `.satyapack` licenses at `GET /api/billing/entitlements`.
pub async fn get_account_entitlements_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthUser(user): AuthUser,
) -> Json<AccountEntitlementsResponse> {
    Json(state.auth.build_account_entitlements(&user).await)
}

/// Admin endpoint to update a user's `PlanTier` and/or grant or revoke `.satyapack` entitlements
/// at `POST /api/admin/billing/entitlements` (requires [`satya_schema::AccountRole::Admin`]).
pub async fn admin_update_entitlement_handler(
    State(state): State<Arc<SignalingAppState>>,
    _admin: AdminUser,
    Json(req): Json<AdminUpdateEntitlementRequest>,
) -> Result<Json<AccountEntitlementsResponse>, ApiError> {
    let mut target = state
        .auth
        .resolve_user_by_id_or_username(None, Some(&req.username))
        .await
        .ok_or_else(|| {
            ApiError::not_found(format!("Unknown username '{}'", req.username.trim()))
        })?;

    if req.plan_tier.is_some() || req.subscription_status.is_some() {
        let tier = req.plan_tier.unwrap_or(target.plan_tier);
        let status = req
            .subscription_status
            .unwrap_or(SubscriptionStatus::Active);
        target = state
            .auth
            .upsert_subscription(UpsertSubscriptionParams {
                user_id: &target.user_id,
                provider: "admin",
                external_customer_id: None,
                external_subscription_id: None,
                plan_tier: tier,
                status,
                current_period_end_us: None,
            })
            .await
            .map_err(|e| ApiError::internal(format!("Failed to update plan tier: {e}")))?;
    }

    if let Some(pack_id) = req
        .grant_pack_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let source = req
            .license_source
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("admin");
        state
            .auth
            .grant_module_entitlement(&target.user_id, pack_id, source, None)
            .await
            .map_err(|e| ApiError::bad_request(e.to_string()))?;
    }

    if let Some(pack_id) = req
        .revoke_pack_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        state
            .auth
            .revoke_module_entitlement(&target.user_id, pack_id)
            .await
            .map_err(|e| ApiError::internal(format!("Failed to revoke pack entitlement: {e}")))?;
    }

    Ok(Json(state.auth.build_account_entitlements(&target).await))
}

#[cfg(feature = "cloud")]
fn read_webhook_secret_from_env(env_name: &str) -> Result<String, ApiError> {
    std::env::var(env_name)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            ApiError::new(
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                format!("{env_name} is not configured on this server"),
            )
        })
}

async fn verify_and_process_webhook(
    state: &SignalingAppState,
    provider: WebhookProvider,
    secret: &str,
    signature_header: &str,
    raw_body: &[u8],
    now_unix_secs: i64,
) -> Result<serde_json::Value, ApiError> {
    let verify_res = match provider {
        WebhookProvider::Paddle => {
            verify_paddle_webhook_signature(secret, signature_header, raw_body, now_unix_secs)
        }
        WebhookProvider::Stripe => {
            verify_stripe_webhook_signature(secret, signature_header, raw_body, now_unix_secs)
        }
    };
    verify_res.map_err(ApiError::unauthorized)?;
    let payload: serde_json::Value = serde_json::from_slice(raw_body).map_err(|e| {
        ApiError::bad_request(format!("Invalid {} JSON payload: {e}", provider.title()))
    })?;
    match provider {
        WebhookProvider::Paddle => process_paddle_webhook_event(state, &payload).await,
        WebhookProvider::Stripe => process_stripe_webhook_event(state, &payload).await,
    }
}

/// Verifies a signed Paddle webhook over exact wire bytes and processes it idempotently.
pub async fn verify_and_process_paddle_webhook(
    state: &SignalingAppState,
    secret: &str,
    signature_header: &str,
    raw_body: &[u8],
    now_unix_secs: i64,
) -> Result<serde_json::Value, ApiError> {
    verify_and_process_webhook(
        state,
        WebhookProvider::Paddle,
        secret,
        signature_header,
        raw_body,
        now_unix_secs,
    )
    .await
}

/// Verifies a signed Stripe webhook over exact wire bytes and processes it idempotently.
pub async fn verify_and_process_stripe_webhook(
    state: &SignalingAppState,
    secret: &str,
    signature_header: &str,
    raw_body: &[u8],
    now_unix_secs: i64,
) -> Result<serde_json::Value, ApiError> {
    verify_and_process_webhook(
        state,
        WebhookProvider::Stripe,
        secret,
        signature_header,
        raw_body,
        now_unix_secs,
    )
    .await
}

#[cfg(feature = "cloud")]
async fn handle_webhook_http(
    state: &SignalingAppState,
    provider: WebhookProvider,
    headers: HeaderMap,
    raw_body: &[u8],
) -> Result<Json<serde_json::Value>, ApiError> {
    let (env_name, hdr_name, hdr_label) = match provider {
        WebhookProvider::Paddle => (
            "SATYA_PADDLE_WEBHOOK_SECRET",
            "paddle-signature",
            "Paddle-Signature",
        ),
        WebhookProvider::Stripe => (
            "SATYA_STRIPE_WEBHOOK_SECRET",
            "stripe-signature",
            "Stripe-Signature",
        ),
    };
    let secret = read_webhook_secret_from_env(env_name)?;
    let sig_hdr = headers
        .get(hdr_name)
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| ApiError::unauthorized(format!("Missing {hdr_label} header")))?;
    let outcome = verify_and_process_webhook(
        state,
        provider,
        &secret,
        sig_hdr,
        raw_body,
        Utc::now().timestamp(),
    )
    .await?;
    Ok(Json(outcome))
}

/// Signed Paddle Billing webhook receiver (`POST /api/billing/webhook/paddle`, `--features cloud`).
#[cfg(feature = "cloud")]
pub async fn paddle_webhook_handler(
    State(state): State<Arc<SignalingAppState>>,
    headers: HeaderMap,
    raw_body: Bytes,
) -> Result<Json<serde_json::Value>, ApiError> {
    handle_webhook_http(&state, WebhookProvider::Paddle, headers, &raw_body).await
}

/// Signed Stripe Billing webhook receiver (`POST /api/billing/webhook/stripe`, `--features cloud`).
#[cfg(feature = "cloud")]
pub async fn stripe_webhook_handler(
    State(state): State<Arc<SignalingAppState>>,
    headers: HeaderMap,
    raw_body: Bytes,
) -> Result<Json<serde_json::Value>, ApiError> {
    handle_webhook_http(&state, WebhookProvider::Stripe, headers, &raw_body).await
}
