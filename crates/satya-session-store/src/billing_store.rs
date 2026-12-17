//! Commercial plan tiers, cloud quota resolution, subscription persistence,
//! idempotent webhook event deduplication, `.satyapack` module entitlements,
//! and monthly metered usage accounting (`--features cloud`).

use std::sync::atomic::Ordering;

use chrono::Utc;
use satya_schema::{
    AccountEntitlementsResponse, AccountRole, EffectiveTierLimits, ModuleEntitlementRecord,
    PlanTier, SubscriptionStatus, UsageLedgerSnapshot,
};
use satya_storage::QuotaConfig;
use sqlx::Row;

use crate::auth::{AuthAndSessionManager, UserAccount};

/// Cloud Free tier maximum active campaigns per GM.
pub const CLOUD_FREE_CAMPAIGNS_LIMIT: usize = 2;
/// Cloud Free tier maximum sessions per campaign.
pub const CLOUD_FREE_SESSIONS_PER_CAMPAIGN: usize = 5;
/// Cloud Free tier maximum total saved sessions.
pub const CLOUD_FREE_SESSIONS_LIMIT: usize = 5;
/// Cloud Free tier asset storage ceiling (`50 MiB`).
pub const CLOUD_FREE_ASSET_BYTES: u64 = 50 * 1024 * 1024;
/// Cloud Free tier managed TURN relay monthly quota (`0` — STUN only).
pub const CLOUD_FREE_TURN_BYTES: u64 = 0;

/// Cloud Pro tier maximum active campaigns per GM.
pub const CLOUD_PRO_CAMPAIGNS_LIMIT: usize = 15;
/// Cloud Pro tier maximum sessions per campaign.
pub const CLOUD_PRO_SESSIONS_PER_CAMPAIGN: usize = 25;
/// Cloud Pro tier maximum total saved sessions.
pub const CLOUD_PRO_SESSIONS_LIMIT: usize = 75;
/// Cloud Pro tier asset storage ceiling (`2 GiB`).
pub const CLOUD_PRO_ASSET_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// Cloud Pro tier managed TURN relay monthly quota (`50 GiB`).
pub const CLOUD_PRO_TURN_BYTES: u64 = 50 * 1024 * 1024 * 1024;

/// Cloud Guild tier maximum active campaigns per GM.
pub const CLOUD_GUILD_CAMPAIGNS_LIMIT: usize = 50;
/// Cloud Guild tier maximum sessions per campaign.
pub const CLOUD_GUILD_SESSIONS_PER_CAMPAIGN: usize = 50;
/// Cloud Guild tier maximum total saved sessions.
pub const CLOUD_GUILD_SESSIONS_LIMIT: usize = 250;
/// Cloud Guild tier asset storage ceiling (`10 GiB`).
pub const CLOUD_GUILD_ASSET_BYTES: u64 = 10 * 1024 * 1024 * 1024;
/// Cloud Guild tier managed TURN relay monthly quota (`150 GiB`).
pub const CLOUD_GUILD_TURN_BYTES: u64 = 150 * 1024 * 1024 * 1024;

/// Cloud Admin tier asset storage ceiling (`50 GiB`).
pub const CLOUD_ADMIN_ASSET_BYTES: u64 = 50 * 1024 * 1024 * 1024;
/// Cloud Admin tier managed TURN relay monthly quota (`500 GiB`).
pub const CLOUD_ADMIN_TURN_BYTES: u64 = 500 * 1024 * 1024 * 1024;

/// Parameters for upserting an external billing subscription record and syncing `users.plan_tier`.
#[derive(Debug, Clone)]
pub struct UpsertSubscriptionParams<'a> {
    /// Internal Satya `user_id` (`u-*` / UUIDv7).
    pub user_id: &'a str,
    /// Payment provider identifier (`"paddle"`, `"stripe"`, `"admin"`).
    pub provider: &'a str,
    /// Provider-side customer identifier, if known.
    pub external_customer_id: Option<&'a str>,
    /// Provider-side subscription identifier, if known.
    pub external_subscription_id: Option<&'a str>,
    /// Subscribed [`PlanTier`].
    pub plan_tier: PlanTier,
    /// Normalized [`SubscriptionStatus`].
    pub status: SubscriptionStatus,
    /// Optional billing period end timestamp in UTC microseconds.
    pub current_period_end_us: Option<i64>,
}

/// Resolves whether cloud tier enforcement is active by default on startup.
///
/// Honors explicit `SATYA_CLOUD_MODE` (`1`/`true`/`on` or `0`/`false`/`off`).
/// When unset, defaults to `false` inside `cfg!(test)` (so unit tests stay deterministic)
/// and `cfg!(feature = "cloud")` in production binaries.
#[must_use]
pub fn resolve_default_cloud_mode() -> bool {
    if let Ok(raw) = std::env::var("SATYA_CLOUD_MODE") {
        let norm = raw.trim().to_ascii_lowercase();
        if matches!(norm.as_str(), "1" | "true" | "yes" | "on") {
            return true;
        }
        if matches!(norm.as_str(), "0" | "false" | "no" | "off") {
            return false;
        }
    }
    if cfg!(test) {
        return false;
    }
    cfg!(feature = "cloud")
}

/// Computes effective resource ceilings for `(plan_tier, account_role, base_quotas, cloud_mode)`.
#[must_use]
pub fn effective_tier_limits(
    plan_tier: PlanTier,
    account_role: AccountRole,
    base_quotas: &QuotaConfig,
    cloud_mode: bool,
) -> EffectiveTierLimits {
    if !account_role.can_host_sessions() {
        return EffectiveTierLimits {
            campaigns_limit: 0,
            sessions_per_campaign_limit: 0,
            sessions_limit: 0,
            asset_storage_limit_bytes: 0,
            turn_relay_allowed: !cloud_mode,
            turn_quota_bytes: 0,
        };
    }

    if !cloud_mode {
        let mult = if account_role == AccountRole::Admin {
            10
        } else {
            1
        };
        return EffectiveTierLimits {
            campaigns_limit: base_quotas.max_campaigns_per_gm.saturating_mul(mult),
            sessions_per_campaign_limit: base_quotas.max_sessions_per_campaign.saturating_mul(mult),
            sessions_limit: base_quotas.max_total_sessions_per_gm.saturating_mul(mult),
            asset_storage_limit_bytes: 0,
            turn_relay_allowed: true,
            turn_quota_bytes: 0,
        };
    }

    if account_role == AccountRole::Admin {
        return EffectiveTierLimits {
            campaigns_limit: base_quotas.max_campaigns_per_gm.saturating_mul(10),
            sessions_per_campaign_limit: base_quotas.max_sessions_per_campaign.saturating_mul(10),
            sessions_limit: base_quotas.max_total_sessions_per_gm.saturating_mul(10),
            asset_storage_limit_bytes: CLOUD_ADMIN_ASSET_BYTES,
            turn_relay_allowed: true,
            turn_quota_bytes: CLOUD_ADMIN_TURN_BYTES,
        };
    }

    match plan_tier {
        PlanTier::Free => EffectiveTierLimits {
            campaigns_limit: CLOUD_FREE_CAMPAIGNS_LIMIT,
            sessions_per_campaign_limit: CLOUD_FREE_SESSIONS_PER_CAMPAIGN,
            sessions_limit: CLOUD_FREE_SESSIONS_LIMIT,
            asset_storage_limit_bytes: CLOUD_FREE_ASSET_BYTES,
            turn_relay_allowed: false,
            turn_quota_bytes: CLOUD_FREE_TURN_BYTES,
        },
        PlanTier::Pro => EffectiveTierLimits {
            campaigns_limit: CLOUD_PRO_CAMPAIGNS_LIMIT,
            sessions_per_campaign_limit: CLOUD_PRO_SESSIONS_PER_CAMPAIGN,
            sessions_limit: CLOUD_PRO_SESSIONS_LIMIT,
            asset_storage_limit_bytes: CLOUD_PRO_ASSET_BYTES,
            turn_relay_allowed: true,
            turn_quota_bytes: CLOUD_PRO_TURN_BYTES,
        },
        PlanTier::Guild => EffectiveTierLimits {
            campaigns_limit: CLOUD_GUILD_CAMPAIGNS_LIMIT,
            sessions_per_campaign_limit: CLOUD_GUILD_SESSIONS_PER_CAMPAIGN,
            sessions_limit: CLOUD_GUILD_SESSIONS_LIMIT,
            asset_storage_limit_bytes: CLOUD_GUILD_ASSET_BYTES,
            turn_relay_allowed: true,
            turn_quota_bytes: CLOUD_GUILD_TURN_BYTES,
        },
    }
}

/// Returns the current UTC billing month key (`"YYYY-MM"`).
#[must_use]
pub fn current_year_month_utc() -> String {
    Utc::now().format("%Y-%m").to_string()
}

/// Parses paid-gated campaign pack identifiers from `SATYA_PAID_CAMPAIGN_PACKS`.
#[must_use]
pub fn paid_campaign_packs_from_env() -> Vec<String> {
    std::env::var("SATYA_PAID_CAMPAIGN_PACKS")
        .ok()
        .map(|raw| {
            raw.split(',')
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// Returns `true` if `pack_id` appears in the configured `SATYA_PAID_CAMPAIGN_PACKS` list.
#[must_use]
pub fn is_pack_paid_gated(pack_id: &str) -> bool {
    let norm = pack_id.trim().to_ascii_lowercase();
    !norm.is_empty() && paid_campaign_packs_from_env().iter().any(|p| p == &norm)
}

impl AuthAndSessionManager {
    /// Returns whether commercial cloud tier enforcement is enabled on this manager.
    #[must_use]
    pub fn is_cloud_mode(&self) -> bool {
        self.cloud_mode.load(Ordering::Relaxed)
    }

    /// Toggles commercial cloud tier enforcement at runtime (useful for tests).
    pub fn set_cloud_mode(&self, enabled: bool) {
        self.cloud_mode.store(enabled, Ordering::Relaxed);
    }

    /// Computes effective tier ceilings for `user`.
    #[must_use]
    pub fn effective_limits_for_user(&self, user: &UserAccount) -> EffectiveTierLimits {
        effective_tier_limits(
            user.plan_tier,
            user.account_role,
            &self.quotas,
            self.is_cloud_mode(),
        )
    }

    /// Resolves a user account by either `user_id` or lowercase `username`.
    pub async fn resolve_user_by_id_or_username(
        &self,
        user_id: Option<&str>,
        username: Option<&str>,
    ) -> Option<UserAccount> {
        let guard = self.users_by_username.read().await;
        if let Some(uid) = user_id.map(str::trim).filter(|s| !s.is_empty())
            && let Some(found) = guard.values().find(|u| u.user_id == uid)
        {
            return Some(found.clone());
        }
        if let Some(uname) = username
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            && let Some(found) = guard.get(&uname)
        {
            return Some(found.clone());
        }
        None
    }

    /// Updates a user's [`PlanTier`] in SQLite and in-memory account/token caches without
    /// deleting any existing campaigns or saved sessions (soft-downgrade).
    pub async fn set_user_plan_tier(
        &self,
        user_id: &str,
        plan_tier: PlanTier,
    ) -> anyhow::Result<UserAccount> {
        let updated = {
            let mut guard = self.users_by_username.write().await;
            let acct = guard
                .values_mut()
                .find(|u| u.user_id == user_id)
                .ok_or_else(|| anyhow::anyhow!("Unknown user_id '{user_id}'"))?;
            sqlx::query("UPDATE users SET plan_tier = ?1 WHERE user_id = ?2")
                .bind(plan_tier.as_db_str())
                .bind(user_id)
                .execute(&self.db_pool)
                .await?;
            acct.plan_tier = plan_tier;
            acct.clone()
        };

        let mut tokens = self.auth_tokens.write().await;
        for entry in tokens.values_mut() {
            if entry.account.user_id == user_id {
                entry.account.plan_tier = plan_tier;
            }
        }
        Ok(updated)
    }

    /// Upserts a billing subscription row and synchronizes the owning user's [`PlanTier`].
    ///
    /// When `params.status == SubscriptionStatus::Canceled`, the user's effective tier
    /// soft-downgrades to [`PlanTier::Free`] while keeping all existing campaigns and sessions intact.
    pub async fn upsert_subscription(
        &self,
        params: UpsertSubscriptionParams<'_>,
    ) -> anyhow::Result<UserAccount> {
        let now_us = Utc::now().timestamp_micros();
        let effective_tier = match params.status {
            SubscriptionStatus::Canceled | SubscriptionStatus::None => PlanTier::Free,
            SubscriptionStatus::Active
            | SubscriptionStatus::Trialing
            | SubscriptionStatus::PastDue => params.plan_tier,
        };

        sqlx::query(
            r#"
            INSERT INTO subscriptions (
                user_id, provider, external_customer_id, external_subscription_id,
                plan_tier, status, current_period_end_us, updated_at_us
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            ON CONFLICT(user_id) DO UPDATE SET
                provider = excluded.provider,
                external_customer_id = COALESCE(excluded.external_customer_id, subscriptions.external_customer_id),
                external_subscription_id = COALESCE(excluded.external_subscription_id, subscriptions.external_subscription_id),
                plan_tier = excluded.plan_tier,
                status = excluded.status,
                current_period_end_us = excluded.current_period_end_us,
                updated_at_us = excluded.updated_at_us
            "#,
        )
        .bind(params.user_id)
        .bind(params.provider)
        .bind(params.external_customer_id)
        .bind(params.external_subscription_id)
        .bind(effective_tier.as_db_str())
        .bind(params.status.as_db_str())
        .bind(params.current_period_end_us)
        .bind(now_us)
        .execute(&self.db_pool)
        .await?;

        self.set_user_plan_tier(params.user_id, effective_tier).await
    }

    /// Records a billing webhook `event_id` idempotently scoped by `(provider, event_id)`.
    /// Returns `true` if newly recorded, or `false` if already processed earlier.
    pub async fn record_webhook_event_if_new(
        &self,
        event_id: &str,
        provider: &str,
        event_type: &str,
    ) -> anyhow::Result<bool> {
        let mut tx = self.db_pool.begin().await?;
        let is_new = Self::record_webhook_event_in_tx(&mut tx, event_id, provider, event_type).await?;
        tx.commit().await?;
        Ok(is_new)
    }

    /// Transactional helper recording `(provider, event_id)` in `billing_webhook_events`.
    pub async fn record_webhook_event_in_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        event_id: &str,
        provider: &str,
        event_type: &str,
    ) -> anyhow::Result<bool> {
        let now_us = Utc::now().timestamp_micros();
        let composite_id = format!("{}:{}", provider.trim().to_ascii_lowercase(), event_id.trim());
        let res = sqlx::query(
            r#"
            INSERT OR IGNORE INTO billing_webhook_events (event_id, provider, event_type, processed_at_us)
            VALUES (?1, ?2, ?3, ?4)
            "#,
        )
        .bind(&composite_id)
        .bind(provider.trim())
        .bind(event_type.trim())
        .bind(now_us)
        .execute(&mut **tx)
        .await?;
        Ok(res.rows_affected() > 0)
    }

    /// Updates in-memory user and auth-token caches to match a committed `plan_tier`.
    pub async fn sync_user_plan_tier_cache(&self, user_id: &str, plan_tier: PlanTier) {
        {
            let mut guard = self.users_by_username.write().await;
            if let Some(acct) = guard.values_mut().find(|u| u.user_id == user_id) {
                acct.plan_tier = plan_tier;
            }
        }
        let mut tokens = self.auth_tokens.write().await;
        for entry in tokens.values_mut() {
            if entry.account.user_id == user_id {
                entry.account.plan_tier = plan_tier;
            }
        }
    }

    /// Upserts a subscription and `users.plan_tier` strictly inside `tx`, rejecting stale
    /// out-of-order events when `event_ts_us` is older than `subscriptions.updated_at_us`.
    /// Callers must call [`Self::sync_user_plan_tier_cache`] after `tx.commit()`.
    pub async fn upsert_subscription_in_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        params: UpsertSubscriptionParams<'_>,
        event_ts_us: Option<i64>,
    ) -> anyhow::Result<(PlanTier, bool)> {
        if let Some(ev_ts) = event_ts_us {
            let prev_ts: Option<i64> = sqlx::query_scalar(
                "SELECT updated_at_us FROM subscriptions WHERE user_id = ?1",
            )
            .bind(params.user_id)
            .fetch_optional(&mut **tx)
            .await?;
            if prev_ts.is_some_and(|existing| existing > ev_ts) {
                return Ok((params.plan_tier, false));
            }
        }
        let effective_tier = match params.status {
            SubscriptionStatus::Canceled | SubscriptionStatus::None => PlanTier::Free,
            SubscriptionStatus::Active
            | SubscriptionStatus::Trialing
            | SubscriptionStatus::PastDue => params.plan_tier,
        };
        let write_ts = event_ts_us.unwrap_or_else(|| Utc::now().timestamp_micros());
        sqlx::query(
            r#"
            INSERT INTO subscriptions (
                user_id, provider, external_customer_id, external_subscription_id,
                plan_tier, status, current_period_end_us, updated_at_us
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            ON CONFLICT(user_id) DO UPDATE SET
                provider = excluded.provider,
                external_customer_id = COALESCE(excluded.external_customer_id, subscriptions.external_customer_id),
                external_subscription_id = COALESCE(excluded.external_subscription_id, subscriptions.external_subscription_id),
                plan_tier = excluded.plan_tier,
                status = excluded.status,
                current_period_end_us = excluded.current_period_end_us,
                updated_at_us = excluded.updated_at_us
            "#,
        )
        .bind(params.user_id)
        .bind(params.provider)
        .bind(params.external_customer_id)
        .bind(params.external_subscription_id)
        .bind(effective_tier.as_db_str())
        .bind(params.status.as_db_str())
        .bind(params.current_period_end_us)
        .bind(write_ts)
        .execute(&mut **tx)
        .await?;

        sqlx::query("UPDATE users SET plan_tier = ?1 WHERE user_id = ?2")
            .bind(effective_tier.as_db_str())
            .bind(params.user_id)
            .execute(&mut **tx)
            .await?;

        Ok((effective_tier, true))
    }

    /// Grants or refreshes a `.satyapack` module entitlement inside an active SQLite transaction `tx`.
    pub async fn grant_module_entitlement_in_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        user_id: &str,
        pack_id: &str,
        license_source: &str,
        expires_at_us: Option<i64>,
    ) -> anyhow::Result<ModuleEntitlementRecord> {
        let norm_pack = pack_id.trim().to_ascii_lowercase();
        if norm_pack.is_empty() {
            anyhow::bail!("pack_id cannot be empty");
        }
        let now_us = Utc::now().timestamp_micros();
        sqlx::query(
            r#"
            INSERT INTO module_entitlements (user_id, pack_id, license_source, granted_at_us, expires_at_us)
            VALUES (?1, ?2, ?3, ?4, ?5)
            ON CONFLICT(user_id, pack_id) DO UPDATE SET
                license_source = excluded.license_source,
                granted_at_us = excluded.granted_at_us,
                expires_at_us = excluded.expires_at_us
            "#,
        )
        .bind(user_id)
        .bind(&norm_pack)
        .bind(license_source.trim())
        .bind(now_us)
        .bind(expires_at_us)
        .execute(&mut **tx)
        .await?;

        Ok(ModuleEntitlementRecord {
            pack_id: norm_pack,
            license_source: license_source.trim().to_string(),
            granted_at_us: now_us,
            expires_at_us,
        })
    }

    /// Returns total uploaded character asset bytes currently persisted for `user_id`.
    pub async fn total_character_asset_bytes(&self, user_id: &str) -> u64 {
        sqlx::query_scalar::<_, i64>(
            "SELECT COALESCE(SUM(size_bytes), 0) FROM character_assets WHERE owner_user_id = ?1",
        )
        .bind(user_id)
        .fetch_one(&self.db_pool)
        .await
        .unwrap_or(0)
        .max(0) as u64
    }

    /// Grants or refreshes a `.satyapack` module entitlement for `user_id`.
    pub async fn grant_module_entitlement(
        &self,
        user_id: &str,
        pack_id: &str,
        license_source: &str,
        expires_at_us: Option<i64>,
    ) -> anyhow::Result<ModuleEntitlementRecord> {
        let norm_pack = pack_id.trim().to_ascii_lowercase();
        if norm_pack.is_empty() {
            anyhow::bail!("pack_id cannot be empty");
        }
        let now_us = Utc::now().timestamp_micros();
        sqlx::query(
            r#"
            INSERT INTO module_entitlements (user_id, pack_id, license_source, granted_at_us, expires_at_us)
            VALUES (?1, ?2, ?3, ?4, ?5)
            ON CONFLICT(user_id, pack_id) DO UPDATE SET
                license_source = excluded.license_source,
                granted_at_us = excluded.granted_at_us,
                expires_at_us = excluded.expires_at_us
            "#,
        )
        .bind(user_id)
        .bind(&norm_pack)
        .bind(license_source.trim())
        .bind(now_us)
        .bind(expires_at_us)
        .execute(&self.db_pool)
        .await?;

        Ok(ModuleEntitlementRecord {
            pack_id: norm_pack,
            license_source: license_source.trim().to_string(),
            granted_at_us: now_us,
            expires_at_us,
        })
    }

    /// Revokes a `.satyapack` module entitlement from `user_id`. Returns `true` if a row was deleted.
    pub async fn revoke_module_entitlement(
        &self,
        user_id: &str,
        pack_id: &str,
    ) -> anyhow::Result<bool> {
        let norm_pack = pack_id.trim().to_ascii_lowercase();
        let res = sqlx::query("DELETE FROM module_entitlements WHERE user_id = ?1 AND pack_id = ?2")
            .bind(user_id)
            .bind(&norm_pack)
            .execute(&self.db_pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    /// Lists active (non-expired) `.satyapack` module entitlements owned by `user_id`.
    pub async fn list_module_entitlements(&self, user_id: &str) -> Vec<ModuleEntitlementRecord> {
        let now_us = Utc::now().timestamp_micros();
        let rows = sqlx::query(
            r#"
            SELECT pack_id, license_source, granted_at_us, expires_at_us
            FROM module_entitlements
            WHERE user_id = ?1 AND (expires_at_us IS NULL OR expires_at_us > ?2)
            ORDER BY pack_id ASC
            "#,
        )
        .bind(user_id)
        .bind(now_us)
        .fetch_all(&self.db_pool)
        .await
        .unwrap_or_default();

        rows.into_iter()
            .filter_map(|row| {
                Some(ModuleEntitlementRecord {
                    pack_id: row.try_get("pack_id").ok()?,
                    license_source: row.try_get("license_source").ok()?,
                    granted_at_us: row.try_get("granted_at_us").ok()?,
                    expires_at_us: row.try_get::<Option<i64>, _>("expires_at_us").ok().flatten(),
                })
            })
            .collect()
    }

    /// Checks if `user` holds an explicit, non-expired `module_entitlements` license row for `pack_id`
    /// (or holds `AccountRole::Admin` / `PlanTier::Guild`).
    pub async fn has_explicit_pack_entitlement(&self, user: &UserAccount, pack_id: &str) -> bool {
        if user.account_role == AccountRole::Admin || user.plan_tier == PlanTier::Guild {
            return true;
        }
        let norm_pack = pack_id.trim().to_ascii_lowercase();
        if norm_pack.is_empty() {
            return true;
        }
        let now_us = Utc::now().timestamp_micros();
        let count: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*) FROM module_entitlements
            WHERE user_id = ?1 AND pack_id = ?2 AND (expires_at_us IS NULL OR expires_at_us > ?3)
            "#,
        )
        .bind(&user.user_id)
        .bind(&norm_pack)
        .bind(now_us)
        .fetch_one(&self.db_pool)
        .await
        .unwrap_or(0);
        count > 0
    }

    /// Evaluates campaign pack entitlement against an explicit list of paid-gated pack IDs.
    pub async fn has_pack_entitlement_with_paid_list(
        &self,
        user: &UserAccount,
        pack_id: &str,
        paid_packs: &[String],
    ) -> bool {
        let norm_pack = pack_id.trim().to_ascii_lowercase();
        if norm_pack.is_empty() || !paid_packs.iter().any(|p| p == &norm_pack) {
            return true;
        }
        self.has_explicit_pack_entitlement(user, &norm_pack).await
    }

    /// Returns `true` if `user` is permitted to create/use campaign pack `pack_id`, honoring
    /// `SATYA_PAID_CAMPAIGN_PACKS`.
    pub async fn has_pack_entitlement(&self, user: &UserAccount, pack_id: &str) -> bool {
        let paid_packs = paid_campaign_packs_from_env();
        self.has_pack_entitlement_with_paid_list(user, pack_id, &paid_packs)
            .await
    }

    /// Fetches the user's metered usage ledger snapshot for `year_month` (defaulting to current UTC month).
    pub async fn get_monthly_usage(
        &self,
        user_id: &str,
        year_month: Option<&str>,
    ) -> UsageLedgerSnapshot {
        let ym = year_month
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(current_year_month_utc);
        let row = sqlx::query(
            r#"
            SELECT turn_relay_bytes, managed_ai_cost_microusd, asset_storage_bytes
            FROM monthly_usage_ledger
            WHERE user_id = ?1 AND year_month = ?2
            "#,
        )
        .bind(user_id)
        .bind(&ym)
        .fetch_optional(&self.db_pool)
        .await
        .ok()
        .flatten();

        match row {
            Some(r) => UsageLedgerSnapshot {
                year_month: ym,
                turn_relay_bytes: r.try_get::<i64, _>("turn_relay_bytes").unwrap_or(0).max(0) as u64,
                managed_ai_cost_microusd: r
                    .try_get::<i64, _>("managed_ai_cost_microusd")
                    .unwrap_or(0)
                    .max(0),
                asset_storage_bytes: r
                    .try_get::<i64, _>("asset_storage_bytes")
                    .unwrap_or(0)
                    .max(0) as u64,
            },
            None => UsageLedgerSnapshot {
                year_month: ym,
                turn_relay_bytes: 0,
                managed_ai_cost_microusd: 0,
                asset_storage_bytes: 0,
            },
        }
    }

    /// Atomically increments a user's current-month usage ledger counters in SQLite.
    pub async fn increment_monthly_usage(
        &self,
        user_id: &str,
        turn_bytes_delta: u64,
        ai_cost_microusd_delta: i64,
        asset_bytes_delta: i64,
    ) -> anyhow::Result<UsageLedgerSnapshot> {
        let ym = current_year_month_utc();
        let turn_i64 = i64::try_from(turn_bytes_delta).unwrap_or(i64::MAX);
        sqlx::query(
            r#"
            INSERT INTO monthly_usage_ledger (
                user_id, year_month, turn_relay_bytes, managed_ai_cost_microusd, asset_storage_bytes
            )
            VALUES (?1, ?2, MAX(0, ?3), MAX(0, ?4), MAX(0, ?5))
            ON CONFLICT(user_id, year_month) DO UPDATE SET
                turn_relay_bytes = MAX(0, monthly_usage_ledger.turn_relay_bytes + ?3),
                managed_ai_cost_microusd = MAX(0, monthly_usage_ledger.managed_ai_cost_microusd + ?4),
                asset_storage_bytes = MAX(0, monthly_usage_ledger.asset_storage_bytes + ?5)
            "#,
        )
        .bind(user_id)
        .bind(&ym)
        .bind(turn_i64)
        .bind(ai_cost_microusd_delta)
        .bind(asset_bytes_delta)
        .execute(&self.db_pool)
        .await?;

        Ok(self.get_monthly_usage(user_id, Some(&ym)).await)
    }

    /// Returns `true` if `user` is currently eligible to receive managed TURN relay credentials
    /// (always `true` when `cloud_mode == false`; checks tier + monthly byte cap when `cloud_mode == true`).
    pub async fn is_turn_relay_allowed_for_user(&self, user: &UserAccount) -> bool {
        let limits = self.effective_limits_for_user(user);
        if !limits.turn_relay_allowed {
            return false;
        }
        if limits.turn_quota_bytes == 0 {
            return true;
        }
        let usage = self.get_monthly_usage(&user.user_id, None).await;
        usage.turn_relay_bytes < limits.turn_quota_bytes
    }

    /// Builds the full [`AccountEntitlementsResponse`] snapshot for `user`.
    pub async fn build_account_entitlements(
        &self,
        user: &UserAccount,
    ) -> AccountEntitlementsResponse {
        let sub_row = sqlx::query(
            "SELECT provider, status, current_period_end_us FROM subscriptions WHERE user_id = ?1",
        )
        .bind(&user.user_id)
        .fetch_optional(&self.db_pool)
        .await
        .ok()
        .flatten();

        let (billing_provider, subscription_status, current_period_end_us) = match sub_row {
            Some(row) => {
                let provider = row
                    .try_get::<String, _>("provider")
                    .ok()
                    .filter(|s| !s.trim().is_empty());
                let status = row
                    .try_get::<String, _>("status")
                    .map(|s| SubscriptionStatus::from_db_str(&s))
                    .unwrap_or_default();
                let period_end = row
                    .try_get::<Option<i64>, _>("current_period_end_us")
                    .ok()
                    .flatten();
                (provider, status, period_end)
            }
            None => (None, SubscriptionStatus::None, None),
        };

        AccountEntitlementsResponse {
            user_id: user.user_id.clone(),
            username: user.username.clone(),
            account_role: user.account_role,
            plan_tier: user.plan_tier,
            subscription_status,
            billing_provider,
            current_period_end_us,
            cloud_mode: self.is_cloud_mode(),
            limits: self.effective_limits_for_user(user),
            usage: self.get_monthly_usage(&user.user_id, None).await,
            owned_packs: self.list_module_entitlements(&user.user_id).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sessions::CreateSessionParams;
    use satya_schema::{SessionMode, SessionRole};
    use satya_storage::AuthConfig;

    #[test]
    fn effective_tier_limits_preserve_self_hosted_and_gate_cloud_tiers() {
        let base = QuotaConfig::default();

        let self_free = effective_tier_limits(PlanTier::Free, AccountRole::User, &base, false);
        assert_eq!(self_free.campaigns_limit, base.max_campaigns_per_gm);
        assert_eq!(self_free.sessions_limit, base.max_total_sessions_per_gm);
        assert!(self_free.turn_relay_allowed);
        assert_eq!(self_free.turn_quota_bytes, 0);

        let cloud_free = effective_tier_limits(PlanTier::Free, AccountRole::User, &base, true);
        assert_eq!(cloud_free.campaigns_limit, CLOUD_FREE_CAMPAIGNS_LIMIT);
        assert_eq!(cloud_free.sessions_limit, CLOUD_FREE_SESSIONS_LIMIT);
        assert!(!cloud_free.turn_relay_allowed);

        let cloud_pro = effective_tier_limits(PlanTier::Pro, AccountRole::Gm, &base, true);
        assert_eq!(cloud_pro.campaigns_limit, CLOUD_PRO_CAMPAIGNS_LIMIT);
        assert_eq!(cloud_pro.sessions_limit, CLOUD_PRO_SESSIONS_LIMIT);
        assert!(cloud_pro.turn_relay_allowed);
        assert_eq!(cloud_pro.turn_quota_bytes, CLOUD_PRO_TURN_BYTES);

        let cloud_guild = effective_tier_limits(PlanTier::Guild, AccountRole::Gm, &base, true);
        assert_eq!(cloud_guild.campaigns_limit, CLOUD_GUILD_CAMPAIGNS_LIMIT);
        assert_eq!(cloud_guild.sessions_limit, CLOUD_GUILD_SESSIONS_LIMIT);
        assert_eq!(cloud_guild.turn_quota_bytes, CLOUD_GUILD_TURN_BYTES);
    }

    #[tokio::test]
    async fn webhook_dedup_soft_downgrade_entitlements_and_turn_ledger_work() {
        let dir = std::env::temp_dir().join(format!("satya_billing_test_{}", uuid::Uuid::now_v7()));
        let auth_cfg = AuthConfig {
            database_url: "sqlite://billing.db".to_string(),
            seed_demo_accounts: Some(true),
            ..Default::default()
        };
        let mgr = AuthAndSessionManager::new(&dir, &auth_cfg).await.unwrap();
        mgr.set_cloud_mode(true);

        let gm = mgr
            .get_user_by_id("u-demo-host-elena")
            .await
            .expect("seeded non-admin GM exists");
        assert_eq!(gm.account_role, AccountRole::Gm);
        assert_eq!(gm.plan_tier, PlanTier::Free);
        assert!(!mgr.is_turn_relay_allowed_for_user(&gm).await);

        // Webhook idempotency
        assert!(
            mgr.record_webhook_event_if_new("evt_1", "paddle", "subscription.activated")
                .await
                .unwrap()
        );
        assert!(
            !mgr.record_webhook_event_if_new("evt_1", "paddle", "subscription.activated")
                .await
                .unwrap()
        );

        // Upgrade to Pro unlocks TURN relay and higher session quota
        let gm_pro = mgr
            .upsert_subscription(UpsertSubscriptionParams {
                user_id: &gm.user_id,
                provider: "paddle",
                external_customer_id: Some("ctm_1"),
                external_subscription_id: Some("sub_1"),
                plan_tier: PlanTier::Pro,
                status: SubscriptionStatus::Active,
                current_period_end_us: Some(4_000_000_000_000_000),
            })
            .await
            .unwrap();
        assert_eq!(gm_pro.plan_tier, PlanTier::Pro);
        assert!(mgr.is_turn_relay_allowed_for_user(&gm_pro).await);

        // Create 6 sessions (exceeds Free limit of 5, allowed on Pro 75)
        for idx in 1..=6 {
            let sid = format!("pro-room-{idx}");
            mgr.create_session_with_params(
                &gm_pro,
                CreateSessionParams {
                    session_id: &sid,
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
        }

        // Monthly TURN usage exceeding 50 GiB cuts off TURN eligibility
        mgr.increment_monthly_usage(&gm_pro.user_id, CLOUD_PRO_TURN_BYTES, 0, 0)
            .await
            .unwrap();
        assert!(!mgr.is_turn_relay_allowed_for_user(&gm_pro).await);

        // Soft-downgrade: cancel reverts tier to Free, leaves 6 saved sessions intact,
        // and blocks creating a 7th session.
        let gm_canceled = mgr
            .upsert_subscription(UpsertSubscriptionParams {
                user_id: &gm.user_id,
                provider: "paddle",
                external_customer_id: None,
                external_subscription_id: None,
                plan_tier: PlanTier::Pro,
                status: SubscriptionStatus::Canceled,
                current_period_end_us: None,
            })
            .await
            .unwrap();
        assert_eq!(gm_canceled.plan_tier, PlanTier::Free);
        assert!(!mgr.is_turn_relay_allowed_for_user(&gm_canceled).await);

        let quota = mgr.compute_account_quota_usage(&gm_canceled).await;
        assert_eq!(quota.sessions_used, 6);
        assert_eq!(quota.sessions_limit, CLOUD_FREE_SESSIONS_LIMIT);
        assert!(
            mgr.create_session_with_params(
                &gm_canceled,
                CreateSessionParams {
                    session_id: "pro-room-7",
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
            .is_err()
        );

        // .satyapack entitlement grant/check/revoke
        let paid = vec!["awakened".to_string()];
        assert!(
            !mgr.has_pack_entitlement_with_paid_list(&gm_canceled, "awakened", &paid)
                .await
        );
        mgr.grant_module_entitlement(&gm_canceled.user_id, "awakened", "stripe", None)
            .await
            .unwrap();
        assert!(
            mgr.has_pack_entitlement_with_paid_list(&gm_canceled, "awakened", &paid)
                .await
        );
        assert!(
            mgr.revoke_module_entitlement(&gm_canceled.user_id, "awakened")
                .await
                .unwrap()
        );
        assert!(
            !mgr.has_pack_entitlement_with_paid_list(&gm_canceled, "awakened", &paid)
                .await
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
