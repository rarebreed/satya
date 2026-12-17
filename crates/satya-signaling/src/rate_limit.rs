//! In-memory sliding-window rate limiting, typed [`RateLimitBucket`] keys, trusted-proxy client
//! IP extraction, and cryptographic timing helpers re-exported from [`satya_session_store`].

use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
use std::time::{Duration, Instant};

use axum::http::HeaderMap;
pub use satya_session_store::{ct_eq_str, fnv1a64};
use tokio::sync::Mutex;

use crate::api_auth::ApiError;

/// Canonical fixed buckets for [`RateLimiter`] enforcement across public endpoints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RateLimitBucket {
    /// Account registrations per client IP (`"register_ip"`).
    RegisterIp,
    /// Login attempts per client IP (`"login_ip"`).
    LoginIp,
    /// Login attempts per normalized username (`"login_user"`).
    LoginUser,
    /// Password recovery requests per client IP (`"recovery_ip"`).
    RecoveryIp,
    /// Password recovery confirmations per client IP (`"recovery_confirm_ip"`).
    RecoveryConfirmIp,
    /// Session creations per authenticated user (`"session_create"`).
    SessionCreateUser,
    /// Session joins per client IP (`"session_join_ip"`).
    SessionJoinIp,
    /// Session joins per authenticated user (`"session_join_user"`).
    SessionJoinUser,
    /// Session resumes per authenticated user (`"session_resume"`).
    SessionResumeUser,
    /// Campaign creations per authenticated GM (`"campaign_create"`).
    CampaignCreateUser,
    /// GM/session directory searches per authenticated user (`"dir_search"`).
    DirectorySearchUser,
    /// Join requests per authenticated user (`"join_request"`).
    JoinRequestUser,
    /// Billing webhook deliveries per client IP (`"webhook_ip"`).
    WebhookIp,
    /// Managed TURN credential minting per authenticated user (`"turn_mint"`).
    TurnMintUser,
}

impl RateLimitBucket {
    /// Stable wire/log bucket key matching legacy telemetry strings.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RegisterIp => "register_ip",
            Self::LoginIp => "login_ip",
            Self::LoginUser => "login_user",
            Self::RecoveryIp => "recovery_ip",
            Self::RecoveryConfirmIp => "recovery_confirm_ip",
            Self::SessionCreateUser => "session_create",
            Self::SessionJoinIp => "session_join_ip",
            Self::SessionJoinUser => "session_join_user",
            Self::SessionResumeUser => "session_resume",
            Self::CampaignCreateUser => "campaign_create",
            Self::DirectorySearchUser => "dir_search",
            Self::JoinRequestUser => "join_request",
            Self::WebhookIp => "webhook_ip",
            Self::TurnMintUser => "turn_mint",
        }
    }
}

#[derive(Debug, Default)]
struct RateLimitWindow {
    timestamps: VecDeque<Instant>,
    expires_at: Option<Instant>,
}

/// Sliding-window rate limiter keyed by `(bucket, subject)`.
#[derive(Debug, Default)]
pub struct RateLimiter {
    windows: Mutex<HashMap<(String, String), RateLimitWindow>>,
}

impl RateLimiter {
    /// Creates an empty [`RateLimiter`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            windows: Mutex::new(HashMap::new()),
        }
    }

    /// Checks whether `(bucket, subject)` is under `limit` events in `window`, recording a hit if allowed.
    ///
    /// Returns `Ok(())` when allowed or `Err(retry_after_secs)` when throttled.
    pub async fn check_and_record(
        &self,
        bucket: &str,
        subject: &str,
        limit: usize,
        window: Duration,
    ) -> Result<(), u64> {
        if limit == 0 {
            return Err(window.as_secs().max(1));
        }
        let now = Instant::now();
        let mut guard = self.windows.lock().await;
        if guard.len() > 20_000 {
            // Prune strictly against each entry's own expiration so short-window bursts never
            // reset long-window (1-hour) buckets.
            guard.retain(|_, w| w.expires_at.is_some_and(|exp| exp > now));
            if guard.len() > 20_000 {
                // Hard cap fallback: evict soonest-expiring entries down to 16_000.
                let mut by_exp: Vec<((String, String), Option<Instant>)> = guard
                    .iter()
                    .map(|(k, w)| (k.clone(), w.expires_at))
                    .collect();
                by_exp.sort_by_key(|(_, exp)| *exp);
                let remove_count = guard.len().saturating_sub(16_000);
                for (k, _) in by_exp.into_iter().take(remove_count) {
                    guard.remove(&k);
                }
            }
        }
        let entry = guard
            .entry((bucket.to_string(), subject.to_string()))
            .or_default();
        while entry
            .timestamps
            .front()
            .is_some_and(|t| now.duration_since(*t) >= window)
        {
            entry.timestamps.pop_front();
        }
        if entry.timestamps.len() >= limit {
            let oldest = *entry.timestamps.front().expect("non-empty window queue");
            let remaining = window.saturating_sub(now.duration_since(oldest));
            let retry_secs = remaining.as_secs().max(1);
            tracing::warn!(
                rate_limit_bucket = %bucket,
                subject_hash = %format!("{:016x}", fnv1a64(subject.as_bytes())),
                retry_after_secs = retry_secs,
                "Sliding-window rate limit exceeded"
            );
            return Err(retry_secs);
        }
        entry.timestamps.push_back(now);
        entry.expires_at = Some(now + window);
        Ok(())
    }

    /// Enforces `bucket` for `subject` returning an [`ApiError::too_many_requests`] on limit exceed.
    pub async fn enforce(
        &self,
        bucket: RateLimitBucket,
        subject: &str,
        limit: usize,
        window: Duration,
        label: &str,
    ) -> Result<(), ApiError> {
        self.check_and_record(bucket.as_str(), subject, limit, window)
            .await
            .map_err(|retry| {
                ApiError::too_many_requests(
                    format!("{label} rate limit exceeded; retry in {retry}s"),
                    Some(retry),
                )
            })
    }
}

/// Number of trusted reverse-proxy hops (`SATYA_TRUSTED_PROXY_HOPS`), defaulting to `0` (use TCP peer).
#[must_use]
pub fn trusted_proxy_hops() -> usize {
    std::env::var("SATYA_TRUSTED_PROXY_HOPS")
        .ok()
        .and_then(|s| s.trim().parse::<usize>().ok())
        .unwrap_or(0)
        .min(8)
}

/// Extracts client IP from peer address, honoring `X-Forwarded-For` / `X-Real-IP` only when
/// `SATYA_TRUSTED_PROXY_HOPS > 0`.
#[must_use]
pub fn extract_client_ip(headers: &HeaderMap, peer_ip: Option<IpAddr>) -> String {
    let hops = trusted_proxy_hops();
    if hops > 0 {
        if let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
            let addrs: Vec<&str> = xff
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            if !addrs.is_empty() {
                let idx = addrs.len().saturating_sub(hops);
                return addrs[idx].to_string();
            }
        }
        if std::env::var("SATYA_TRUST_X_REAL_IP")
            .ok()
            .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true"))
            && let Some(xri) = headers.get("x-real-ip").and_then(|v| v.to_str().ok())
        {
            let clean = xri.trim();
            if !clean.is_empty() {
                return clean.to_string();
            }
        }
    }
    peer_ip
        .map(|ip| ip.to_string())
        .unwrap_or_else(|| "unknown".to_string())
}
