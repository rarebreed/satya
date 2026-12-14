//! Commercial cloud billing webhooks (Paddle & Stripe), `.satyapack` entitlement checks,
//! and account entitlement inspection endpoints (`--features cloud`).
//!
//! Signature verification reuses [`satya_session_store::hmac_sha256_hex`] and
//! [`satya_session_store::ct_eq_str`] so zero additional HTTP/billing SDK crates are needed.

use std::sync::Arc;

use axum::{Json, extract::State};
#[cfg(feature = "cloud")]
use axum::{body::Bytes, http::HeaderMap};
#[cfg(feature = "cloud")]
use chrono::Utc;
use satya_schema::{
    AccountEntitlementsResponse, AdminUpdateEntitlementRequest, PlanTier, SubscriptionStatus,
};
use satya_session_store::{UpsertSubscriptionParams, UserAccount, ct_eq_str, hmac_sha256_hex};
use serde_json::json;

use crate::api_auth::{AdminUser, ApiError, AuthUser};
use crate::state::SignalingAppState;

/// Replay window (`5 minutes`) enforced on signed Paddle and Stripe webhooks.
pub const WEBHOOK_REPLAY_TOLERANCE_SECS: i64 = 300;

fn parse_kv_signature_header<'a>(
    header: &'a str,
    delimiter: char,
    ts_key: &str,
    sig_key: &str,
) -> Result<(&'a str, i64, Vec<&'a str>), &'static str> {
    let mut ts_str: Option<&'a str> = None;
    let mut sigs: Vec<&'a str> = Vec::new();
    for part in header.split(delimiter) {
        let trimmed = part.trim();
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        if key == ts_key && !val.is_empty() {
            ts_str = Some(val);
        } else if key == sig_key && !val.is_empty() {
            sigs.push(val);
        }
    }
    let ts_raw = ts_str.ok_or("Missing timestamp in webhook signature header")?;
    let ts = ts_raw
        .parse::<i64>()
        .map_err(|_| "Invalid timestamp in webhook signature header")?;
    if sigs.is_empty() {
        return Err("Missing HMAC digest in webhook signature header");
    }
    Ok((ts_raw, ts, sigs))
}

struct SignatureScheme {
    delimiter: char,
    ts_key: &'static str,
    sig_key: &'static str,
    join_byte: u8,
}

const PADDLE_SCHEME: SignatureScheme = SignatureScheme {
    delimiter: ';',
    ts_key: "ts",
    sig_key: "h1",
    join_byte: b':',
};

const STRIPE_SCHEME: SignatureScheme = SignatureScheme {
    delimiter: ',',
    ts_key: "t",
    sig_key: "v1",
    join_byte: b'.',
};

fn verify_hmac_timestamped_signature(
    secret: &str,
    header: &str,
    raw_body: &[u8],
    now_unix_secs: i64,
    scheme: SignatureScheme,
) -> Result<(), &'static str> {
    let clean_secret = secret.trim();
    if clean_secret.is_empty() {
        return Err("Webhook secret is empty");
    }
    let (ts_raw, ts, sigs) =
        parse_kv_signature_header(header, scheme.delimiter, scheme.ts_key, scheme.sig_key)?;
    if (now_unix_secs - ts).abs() > WEBHOOK_REPLAY_TOLERANCE_SECS {
        return Err("Webhook signature timestamp outside allowed replay window");
    }
    let mut signed = Vec::with_capacity(ts_raw.len() + 1 + raw_body.len());
    signed.extend_from_slice(ts_raw.as_bytes());
    signed.push(scheme.join_byte);
    signed.extend_from_slice(raw_body);
    let expected = hmac_sha256_hex(clean_secret.as_bytes(), &signed);
    if sigs
        .into_iter()
        .any(|candidate| ct_eq_str(&candidate.to_ascii_lowercase(), &expected))
    {
        Ok(())
    } else {
        Err("Webhook HMAC-SHA256 signature verification failed")
    }
}

/// Verifies a Paddle Billing `Paddle-Signature: ts=...;h1=...` header over `{ts}:{raw_body}`.
pub fn verify_paddle_webhook_signature(
    secret: &str,
    signature_header: &str,
    raw_body: &[u8],
    now_unix_secs: i64,
) -> Result<(), &'static str> {
    verify_hmac_timestamped_signature(secret, signature_header, raw_body, now_unix_secs, PADDLE_SCHEME)
}

/// Verifies a Stripe `Stripe-Signature: t=...,v1=...` header over `{t}.{raw_body}`.
pub fn verify_stripe_webhook_signature(
    secret: &str,
    signature_header: &str,
    raw_body: &[u8],
    now_unix_secs: i64,
) -> Result<(), &'static str> {
    verify_hmac_timestamped_signature(secret, signature_header, raw_body, now_unix_secs, STRIPE_SCHEME)
}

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

/// Processes a verified Paddle Billing webhook JSON payload idempotently.
pub async fn process_paddle_webhook_event(
    state: &SignalingAppState,
    payload: &serde_json::Value,
) -> Result<serde_json::Value, ApiError> {
    let event_id = non_empty_str(payload.get("event_id"))
        .ok_or_else(|| ApiError::bad_request("Missing event_id in Paddle webhook"))?;
    let event_type = non_empty_str(payload.get("event_type"))
        .ok_or_else(|| ApiError::bad_request("Missing event_type in Paddle webhook"))?;

    let is_new = state
        .auth
        .record_webhook_event_if_new(event_id, "paddle", event_type)
        .await
        .map_err(|e| ApiError::internal(format!("Failed to record webhook event: {e}")))?;
    if !is_new {
        return Ok(json!({ "status": "duplicate", "event_id": event_id }));
    }

    let data = payload
        .get("data")
        .ok_or_else(|| ApiError::bad_request("Missing data object in Paddle webhook"))?;
    let custom = data.get("custom_data");
    let user = resolve_webhook_user(
        state,
        non_empty_str(custom.and_then(|c| c.get("user_id"))),
        non_empty_str(custom.and_then(|c| c.get("username"))),
    )
    .await?;

    match event_type {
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
            let plan_tier = resolve_tier_from_price_env(
                non_empty_str(custom.and_then(|c| c.get("plan_tier"))),
                price_id,
                "SATYA_PADDLE_PRICE_PRO",
                "SATYA_PADDLE_PRICE_GUILD",
            );
            let period_end_us =
                non_empty_str(data.get("current_billing_period").and_then(|p| p.get("ends_at")))
                    .and_then(|iso| chrono::DateTime::parse_from_rfc3339(iso).ok())
                    .map(|dt| dt.timestamp_micros());

            let updated = state
                .auth
                .upsert_subscription(UpsertSubscriptionParams {
                    user_id: &user.user_id,
                    provider: "paddle",
                    external_customer_id: non_empty_str(data.get("customer_id")),
                    external_subscription_id: non_empty_str(data.get("id")),
                    plan_tier,
                    status,
                    current_period_end_us: period_end_us,
                })
                .await
                .map_err(|e| ApiError::internal(format!("Failed to update subscription: {e}")))?;

            Ok(json!({
                "status": "processed",
                "event_id": event_id,
                "user_id": updated.user_id,
                "plan_tier": updated.plan_tier,
            }))
        }
        "transaction.completed" => {
            if let Some(pack_id) = non_empty_str(custom.and_then(|c| c.get("pack_id"))) {
                let rec = state
                    .auth
                    .grant_module_entitlement(&user.user_id, pack_id, "paddle", None)
                    .await
                    .map_err(|e| ApiError::bad_request(e.to_string()))?;
                return Ok(json!({
                    "status": "processed",
                    "event_id": event_id,
                    "user_id": user.user_id,
                    "granted_pack_id": rec.pack_id,
                }));
            }
            Ok(json!({ "status": "ignored", "event_id": event_id }))
        }
        _ => Ok(json!({ "status": "ignored", "event_id": event_id })),
    }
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

    let is_new = state
        .auth
        .record_webhook_event_if_new(event_id, "stripe", event_type)
        .await
        .map_err(|e| ApiError::internal(format!("Failed to record webhook event: {e}")))?;
    if !is_new {
        return Ok(json!({ "status": "duplicate", "event_id": event_id }));
    }

    let obj = payload
        .get("data")
        .and_then(|d| d.get("object"))
        .ok_or_else(|| ApiError::bad_request("Missing data.object in Stripe webhook"))?;
    let meta = obj.get("metadata");
    let user_id_hint = non_empty_str(meta.and_then(|m| m.get("user_id")))
        .or_else(|| non_empty_str(obj.get("client_reference_id")));
    let username_hint = non_empty_str(meta.and_then(|m| m.get("username")));
    let user = resolve_webhook_user(state, user_id_hint, username_hint).await?;

    match event_type {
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
            let plan_tier = resolve_tier_from_price_env(
                non_empty_str(meta.and_then(|m| m.get("plan_tier"))),
                price_id,
                "SATYA_STRIPE_PRICE_PRO",
                "SATYA_STRIPE_PRICE_GUILD",
            );
            let period_end_us = obj
                .get("current_period_end")
                .and_then(|v| v.as_i64())
                .map(|secs| secs.saturating_mul(1_000_000));

            let updated = state
                .auth
                .upsert_subscription(UpsertSubscriptionParams {
                    user_id: &user.user_id,
                    provider: "stripe",
                    external_customer_id: non_empty_str(obj.get("customer")),
                    external_subscription_id: non_empty_str(obj.get("id")),
                    plan_tier,
                    status,
                    current_period_end_us: period_end_us,
                })
                .await
                .map_err(|e| ApiError::internal(format!("Failed to update subscription: {e}")))?;

            Ok(json!({
                "status": "processed",
                "event_id": event_id,
                "user_id": updated.user_id,
                "plan_tier": updated.plan_tier,
            }))
        }
        "checkout.session.completed" => {
            if let Some(pack_id) = non_empty_str(meta.and_then(|m| m.get("pack_id"))) {
                let rec = state
                    .auth
                    .grant_module_entitlement(&user.user_id, pack_id, "stripe", None)
                    .await
                    .map_err(|e| ApiError::bad_request(e.to_string()))?;
                return Ok(json!({
                    "status": "processed",
                    "event_id": event_id,
                    "user_id": user.user_id,
                    "granted_pack_id": rec.pack_id,
                }));
            }
            if let Some(tier_str) = non_empty_str(meta.and_then(|m| m.get("plan_tier"))) {
                let plan_tier = PlanTier::from_db_str(tier_str);
                let updated = state
                    .auth
                    .upsert_subscription(UpsertSubscriptionParams {
                        user_id: &user.user_id,
                        provider: "stripe",
                        external_customer_id: non_empty_str(obj.get("customer")),
                        external_subscription_id: non_empty_str(obj.get("subscription")),
                        plan_tier,
                        status: SubscriptionStatus::Active,
                        current_period_end_us: None,
                    })
                    .await
                    .map_err(|e| ApiError::internal(format!("Failed to update subscription: {e}")))?;
                return Ok(json!({
                    "status": "processed",
                    "event_id": event_id,
                    "user_id": updated.user_id,
                    "plan_tier": updated.plan_tier,
                }));
            }
            Ok(json!({ "status": "ignored", "event_id": event_id }))
        }
        _ => Ok(json!({ "status": "ignored", "event_id": event_id })),
    }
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
        .ok_or_else(|| ApiError::not_found(format!("Unknown username '{}'", req.username.trim())))?;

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

    if let Some(pack_id) = req.grant_pack_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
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

    if let Some(pack_id) = req.revoke_pack_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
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

/// Verifies a signed Paddle webhook over exact wire bytes and processes it idempotently.
pub async fn verify_and_process_paddle_webhook(
    state: &SignalingAppState,
    secret: &str,
    signature_header: &str,
    raw_body: &[u8],
    now_unix_secs: i64,
) -> Result<serde_json::Value, ApiError> {
    verify_paddle_webhook_signature(secret, signature_header, raw_body, now_unix_secs)
        .map_err(ApiError::unauthorized)?;
    let payload: serde_json::Value = serde_json::from_slice(raw_body)
        .map_err(|e| ApiError::bad_request(format!("Invalid Paddle JSON payload: {e}")))?;
    process_paddle_webhook_event(state, &payload).await
}

/// Verifies a signed Stripe webhook over exact wire bytes and processes it idempotently.
pub async fn verify_and_process_stripe_webhook(
    state: &SignalingAppState,
    secret: &str,
    signature_header: &str,
    raw_body: &[u8],
    now_unix_secs: i64,
) -> Result<serde_json::Value, ApiError> {
    verify_stripe_webhook_signature(secret, signature_header, raw_body, now_unix_secs)
        .map_err(ApiError::unauthorized)?;
    let payload: serde_json::Value = serde_json::from_slice(raw_body)
        .map_err(|e| ApiError::bad_request(format!("Invalid Stripe JSON payload: {e}")))?;
    process_stripe_webhook_event(state, &payload).await
}

/// Signed Paddle Billing webhook receiver (`POST /api/billing/webhook/paddle`, `--features cloud`).
#[cfg(feature = "cloud")]
pub async fn paddle_webhook_handler(
    State(state): State<Arc<SignalingAppState>>,
    headers: HeaderMap,
    raw_body: Bytes,
) -> Result<Json<serde_json::Value>, ApiError> {
    let secret = read_webhook_secret_from_env("SATYA_PADDLE_WEBHOOK_SECRET")?;
    let sig_hdr = headers
        .get("paddle-signature")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| ApiError::unauthorized("Missing Paddle-Signature header"))?;
    let outcome = verify_and_process_paddle_webhook(
        &state,
        &secret,
        sig_hdr,
        &raw_body,
        Utc::now().timestamp(),
    )
    .await?;
    Ok(Json(outcome))
}

/// Signed Stripe Billing webhook receiver (`POST /api/billing/webhook/stripe`, `--features cloud`).
#[cfg(feature = "cloud")]
pub async fn stripe_webhook_handler(
    State(state): State<Arc<SignalingAppState>>,
    headers: HeaderMap,
    raw_body: Bytes,
) -> Result<Json<serde_json::Value>, ApiError> {
    let secret = read_webhook_secret_from_env("SATYA_STRIPE_WEBHOOK_SECRET")?;
    let sig_hdr = headers
        .get("stripe-signature")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| ApiError::unauthorized("Missing Stripe-Signature header"))?;
    let outcome = verify_and_process_stripe_webhook(
        &state,
        &secret,
        sig_hdr,
        &raw_body,
        Utc::now().timestamp(),
    )
    .await?;
    Ok(Json(outcome))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestHarness;
    use axum::http::StatusCode;
    use satya_schema::{SessionIceServersResponse, SessionMode, SessionRole};
    use satya_session_store::CreateSessionParams;

    #[test]
    fn paddle_and_stripe_hmac_signatures_verify_and_reject_tamper_or_replay() {
        let body = br#"{"event_id":"evt_1","event_type":"subscription.activated"}"#;
        let now = 1_797_180_000_i64;
        let secret = "whsec_test_satya_secret";

        // Paddle format: ts={ts};h1={hmac(ts + ":" + body)}
        let paddle_msg = [now.to_string().as_bytes(), b":", body].concat();
        let paddle_sig = hmac_sha256_hex(secret.as_bytes(), &paddle_msg);
        let paddle_hdr = format!("ts={now};h1=0000deadbeef;h1={paddle_sig}");
        assert!(verify_paddle_webhook_signature(secret, &paddle_hdr, body, now).is_ok());
        assert!(verify_paddle_webhook_signature(secret, &paddle_hdr, b"{}", now).is_err());
        assert!(
            verify_paddle_webhook_signature(secret, &paddle_hdr, body, now + 301).is_err(),
            "stale timestamp outside 5-min tolerance must fail"
        );

        // Stripe format: t={t},v1={hmac(t + "." + body)}
        let stripe_msg = [now.to_string().as_bytes(), b".", body].concat();
        let stripe_sig = hmac_sha256_hex(secret.as_bytes(), &stripe_msg);
        let stripe_hdr = format!("t={now},v1=deadbeef,v1={stripe_sig}");
        assert!(verify_stripe_webhook_signature(secret, &stripe_hdr, body, now).is_ok());
        assert!(verify_stripe_webhook_signature("wrong", &stripe_hdr, body, now).is_err());
        assert!(
            verify_stripe_webhook_signature(secret, &stripe_hdr, body, now - 305).is_err(),
            "future timestamp outside tolerance must fail"
        );
    }

    #[tokio::test]
    async fn webhooks_upgrade_soft_downgrade_grant_packs_and_gate_turn_in_cloud_mode() {
        let h = TestHarness::new("satya_billing_http").await;
        h.state.auth.set_cloud_mode(true);

        // Log in as non-admin Free-tier GM (host_elena), Player (sara_valkyrie), and Admin (gm_sean)
        let (gm_auth, gm_user) = h.authenticate("host_elena", "satya-truth-2026").await;
        let (sara_auth, _) = h.authenticate("sara_valkyrie", "satya-truth-2026").await;
        let (admin_auth, _) = h.authenticate("gm_sean", "satya-truth-2026").await;
        let gm_tok = gm_auth.auth_token;
        let sara_tok = sara_auth.auth_token;
        let admin_tok = admin_auth.auth_token;
        assert_eq!(gm_user.account_role, satya_schema::AccountRole::Gm);

        // Create a session owned by Free-tier GM
        h.state
            .auth
            .create_session_with_params(
                &gm_user,
                CreateSessionParams {
                    session_id: "billing-room-1",
                    session_password: "secret-password",
                    session_mode: SessionMode::Ttrpg,
                    role: SessionRole::Gm,
                    display_name_override: None,
                    enable_ai_gm: false,
                    campaign_id: None,
                    title: None,
                    is_discoverable: false,
                    allow_join_requests: false,
                },
            )
            .await
            .unwrap();

        // Free tier in cloud mode: TURN disabled on GET /api/sessions/:id/ice-servers
        let (ice_status, ice_bytes) = h
            .json_request(
                "GET",
                "/api/sessions/billing-room-1/ice-servers",
                Some(&gm_tok),
                None,
            )
            .await;
        assert_eq!(ice_status, StatusCode::OK);
        let ice_free: SessionIceServersResponse = serde_json::from_slice(&ice_bytes).unwrap();
        assert!(!ice_free.turn_available);
        assert!(ice_free.ip_disclosure_required);

        // Non-admin caller cannot invoke /api/admin/billing/entitlements
        let (forbid_st, _) = h
            .json_request(
                "POST",
                "/api/admin/billing/entitlements",
                Some(&sara_tok),
                Some(json!({ "username": "host_elena", "plan_tier": "PRO" })),
            )
            .await;
        assert_eq!(forbid_st, StatusCode::FORBIDDEN);

        // Paddle subscription.activated upgrades host_elena to PRO
        let paddle_evt = json!({
            "event_id": "evt_paddle_pro_1",
            "event_type": "subscription.activated",
            "data": {
                "id": "sub_pad_1",
                "customer_id": "ctm_pad_1",
                "status": "active",
                "custom_data": {
                    "user_id": "u-demo-host-elena",
                    "plan_tier": "PRO"
                }
            }
        });
        let res1 = process_paddle_webhook_event(&h.state, &paddle_evt)
            .await
            .unwrap();
        assert_eq!(res1["status"], "processed");
        assert_eq!(res1["plan_tier"], "PRO");

        // Replaying same event_id is idempotently ignored
        let res_dup = process_paddle_webhook_event(&h.state, &paddle_evt)
            .await
            .unwrap();
        assert_eq!(res_dup["status"], "duplicate");

        // Verify GET /api/billing/entitlements reflects PRO + TURN allowed
        let (ent_st, ent_bytes) = h
            .json_request("GET", "/api/billing/entitlements", Some(&gm_tok), None)
            .await;
        assert_eq!(ent_st, StatusCode::OK);
        let ent: AccountEntitlementsResponse = serde_json::from_slice(&ent_bytes).unwrap();
        assert_eq!(ent.plan_tier, PlanTier::Pro);
        assert_eq!(ent.subscription_status, SubscriptionStatus::Active);
        assert!(ent.limits.turn_relay_allowed);
        assert_eq!(ent.limits.campaigns_limit, 15);

        // Stripe checkout.session.completed grants perpetual .satyapack entitlement
        let stripe_pack_evt = json!({
            "id": "evt_stripe_pack_1",
            "type": "checkout.session.completed",
            "data": {
                "object": {
                    "id": "cs_test_1",
                    "metadata": {
                        "username": "host_elena",
                        "pack_id": "awakened"
                    }
                }
            }
        });
        let stripe_res = process_stripe_webhook_event(&h.state, &stripe_pack_evt)
            .await
            .unwrap();
        assert_eq!(stripe_res["granted_pack_id"], "awakened");

        // Paddle cancellation soft-downgrades back to FREE while keeping pack entitlement
        let cancel_evt = json!({
            "event_id": "evt_paddle_cancel_1",
            "event_type": "subscription.canceled",
            "data": {
                "id": "sub_pad_1",
                "customer_id": "ctm_pad_1",
                "status": "canceled",
                "custom_data": {
                    "user_id": "u-demo-host-elena",
                    "plan_tier": "PRO"
                }
            }
        });
        process_paddle_webhook_event(&h.state, &cancel_evt)
            .await
            .unwrap();

        let (ent_st2, ent_bytes2) = h
            .json_request("GET", "/api/billing/entitlements", Some(&gm_tok), None)
            .await;
        assert_eq!(ent_st2, StatusCode::OK);
        let ent2: AccountEntitlementsResponse = serde_json::from_slice(&ent_bytes2).unwrap();
        assert_eq!(ent2.plan_tier, PlanTier::Free);
        assert_eq!(ent2.subscription_status, SubscriptionStatus::Canceled);
        assert!(!ent2.limits.turn_relay_allowed);
        assert_eq!(ent2.owned_packs.len(), 1);
        assert_eq!(ent2.owned_packs[0].pack_id, "awakened");

        // Admin endpoint updates tier & revokes pack
        let (adm_st, adm_bytes) = h
            .json_request(
                "POST",
                "/api/admin/billing/entitlements",
                Some(&admin_tok),
                Some(json!({
                    "username": "host_elena",
                    "plan_tier": "GUILD",
                    "subscription_status": "ACTIVE",
                    "revoke_pack_id": "awakened"
                })),
            )
            .await;
        assert_eq!(adm_st, StatusCode::OK);
        let adm_ent: AccountEntitlementsResponse = serde_json::from_slice(&adm_bytes).unwrap();
        assert_eq!(adm_ent.plan_tier, PlanTier::Guild);
        assert!(adm_ent.owned_packs.is_empty());

        // Signed raw-byte verification + processing end-to-end
        let secret = "whsec_raw_bytes";
        let ts = 1_797_185_000_i64;
        let raw_stripe = br#"{"id":"evt_signed_stripe_1","type":"checkout.session.completed","data":{"object":{"metadata":{"username":"sara_valkyrie","pack_id":"awakened"}}}}"#;
        let msg = [ts.to_string().as_bytes(), b".", raw_stripe].concat();
        let sig = hmac_sha256_hex(secret.as_bytes(), &msg);
        let stripe_out = verify_and_process_stripe_webhook(
            &h.state,
            secret,
            &format!("t={ts},v1={sig}"),
            raw_stripe,
            ts + 5,
        )
        .await
        .unwrap();
        assert_eq!(stripe_out["granted_pack_id"], "awakened");
    }

    #[cfg(feature = "cloud")]
    #[tokio::test]
    async fn cloud_webhook_routes_are_mounted_only_in_cloud_feature() {
        let h = TestHarness::new("satya_cloud_routes").await;
        let (st_p, _) = h
            .json_request("POST", "/api/billing/webhook/paddle", None, Some(json!({})))
            .await;
        assert_ne!(st_p, StatusCode::NOT_FOUND);
        let (st_s, _) = h
            .json_request("POST", "/api/billing/webhook/stripe", None, Some(json!({})))
            .await;
        assert_ne!(st_s, StatusCode::NOT_FOUND);
    }
}
