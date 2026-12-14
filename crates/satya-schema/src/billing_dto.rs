//! Billing plan tiers, subscription status, `.satyapack` module entitlements,
//! and monthly usage ledger DTOs.
//!
//! Kept strictly decoupled from authorization [`crate::protocol::AccountRole`] (`USER`/`GM`/`ADMIN`):
//! `AccountRole` governs permissions while [`PlanTier`] governs resource limits, TURN relay gating,
//! and paid cloud entitlements.

use crate::protocol::AccountRole;
use serde::{Deserialize, Serialize};

/// Commercial subscription tier for cloud-hosted deployments (`FREE`, `PRO`, `GUILD`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PlanTier {
    /// Free cloud tier (2 campaigns, 5 sessions, 50 MiB assets, STUN-only) or default self-hosted tier.
    #[default]
    Free,
    /// Paid individual GM/host tier (15 campaigns, 75 sessions, 2 GiB assets, 50 GiB managed TURN).
    Pro,
    /// Paid studio/guild tier (50 campaigns, 250 sessions, 10 GiB assets, 150 GiB TURN, official packs included).
    Guild,
}

impl PlanTier {
    /// Returns the canonical uppercase database string (`"FREE"`, `"PRO"`, or `"GUILD"`).
    #[must_use]
    pub const fn as_db_str(self) -> &'static str {
        match self {
            Self::Free => "FREE",
            Self::Pro => "PRO",
            Self::Guild => "GUILD",
        }
    }

    /// Parses a tier string (case-insensitive) into [`PlanTier`], defaulting to [`PlanTier::Free`].
    #[must_use]
    pub fn from_db_str(raw: &str) -> Self {
        match raw.trim().to_ascii_uppercase().as_str() {
            "PRO" => Self::Pro,
            "GUILD" => Self::Guild,
            _ => Self::Free,
        }
    }
}

/// Billing subscription lifecycle state synced from Paddle or Stripe webhooks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SubscriptionStatus {
    /// No active recurring subscription record.
    #[default]
    None,
    /// Active free/paid trial period.
    Trialing,
    /// Paid subscription in good standing.
    Active,
    /// Payment failed; grace window before cancellation.
    PastDue,
    /// Canceled or expired; account reverts to [`PlanTier::Free`] soft-downgrade limits.
    Canceled,
}

impl SubscriptionStatus {
    /// Returns the canonical uppercase database string.
    #[must_use]
    pub const fn as_db_str(self) -> &'static str {
        match self {
            Self::None => "NONE",
            Self::Trialing => "TRIALING",
            Self::Active => "ACTIVE",
            Self::PastDue => "PAST_DUE",
            Self::Canceled => "CANCELED",
        }
    }

    /// Parses a provider/database subscription status string into [`SubscriptionStatus`].
    #[must_use]
    pub fn from_db_str(raw: &str) -> Self {
        match raw.trim().to_ascii_uppercase().as_str() {
            "TRIALING" => Self::Trialing,
            "ACTIVE" => Self::Active,
            "PAST_DUE" | "PAST-DUE" => Self::PastDue,
            "CANCELED" | "CANCELLED" | "PAUSED" | "UNPAID" | "INCOMPLETE_EXPIRED" => {
                Self::Canceled
            }
            _ => Self::None,
        }
    }
}

/// Resolved resource limits enforced for an account (`0` means unrestricted in self-hosted mode
/// unless `turn_relay_allowed == false` on Cloud Free).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectiveTierLimits {
    /// Maximum active (non-archived) campaigns owned by this account.
    pub campaigns_limit: usize,
    /// Maximum saved sessions allowed inside a single campaign.
    pub sessions_per_campaign_limit: usize,
    /// Maximum total saved sessions owned by this account.
    pub sessions_limit: usize,
    /// Asset storage ceiling in bytes (`0` = unrestricted in self-hosted mode).
    pub asset_storage_limit_bytes: u64,
    /// Whether managed Cloudflare TURN relay minting is unlocked for sessions hosted by this account.
    pub turn_relay_allowed: bool,
    /// Monthly TURN relay quota in bytes (`0` when STUN-only or unrestricted self-hosted).
    pub turn_quota_bytes: u64,
}

/// Entitlement granting access to a paid `.satyapack` campaign module or compendium.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModuleEntitlementRecord {
    /// Canonical lowercase pack identifier (e.g. `"awakened"`, `"shattered_meridian"`).
    pub pack_id: String,
    /// Acquisition channel (`"paddle"`, `"stripe"`, `"admin"`, `"self_host_key"`).
    pub license_source: String,
    /// Grant timestamp in UTC microseconds since Unix epoch.
    pub granted_at_us: i64,
    /// Optional expiration timestamp in UTC microseconds (`None` = perpetual license).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at_us: Option<i64>,
}

/// Per-user metered monthly resource usage ledger (`YYYY-MM` UTC).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageLedgerSnapshot {
    /// UTC billing month (`"YYYY-MM"`).
    pub year_month: String,
    /// Metered TURN relay traffic in bytes for `year_month`.
    pub turn_relay_bytes: u64,
    /// Metered managed AI GM spend in micro-USD (`1_000_000 = $1.00`) for `year_month`.
    pub managed_ai_cost_microusd: i64,
    /// Current tracked character/map asset storage usage in bytes.
    pub asset_storage_bytes: u64,
}

/// Full billing, tier limits, monthly usage, and `.satyapack` entitlement snapshot returned by
/// `GET /api/billing/entitlements`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountEntitlementsResponse {
    /// Authenticated user's UUIDv7 identifier.
    pub user_id: String,
    /// Canonical lowercase username.
    pub username: String,
    /// Platform authorization role (`USER`, `GM`, or `ADMIN`).
    pub account_role: AccountRole,
    /// Effective billing tier (`FREE`, `PRO`, or `GUILD`).
    pub plan_tier: PlanTier,
    /// Current subscription lifecycle state.
    pub subscription_status: SubscriptionStatus,
    /// Payment provider managing the subscription (`"paddle"`, `"stripe"`, `"admin"`), if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub billing_provider: Option<String>,
    /// Current billing period end timestamp in UTC microseconds, if applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_period_end_us: Option<i64>,
    /// Whether cloud tier enforcement is active on this server instance.
    pub cloud_mode: bool,
    /// Resolved tier limits currently applied to this account.
    pub limits: EffectiveTierLimits,
    /// Current UTC month metered usage snapshot.
    pub usage: UsageLedgerSnapshot,
    /// Paid `.satyapack` campaign module licenses held by this account.
    #[serde(default)]
    pub owned_packs: Vec<ModuleEntitlementRecord>,
}

/// Admin request body for `POST /api/admin/billing/entitlements` to override a user's
/// subscription tier or grant/revoke a `.satyapack` module entitlement.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdminUpdateEntitlementRequest {
    /// Target account username.
    pub username: String,
    /// Optional updated [`PlanTier`].
    #[serde(default)]
    pub plan_tier: Option<PlanTier>,
    /// Optional updated [`SubscriptionStatus`].
    #[serde(default)]
    pub subscription_status: Option<SubscriptionStatus>,
    /// Optional `.satyapack` module identifier to grant perpetually.
    #[serde(default)]
    pub grant_pack_id: Option<String>,
    /// Optional `.satyapack` module identifier to revoke.
    #[serde(default)]
    pub revoke_pack_id: Option<String>,
    /// Optional license source tag stored on grant (defaults to `"admin"`).
    #[serde(default)]
    pub license_source: Option<String>,
}
