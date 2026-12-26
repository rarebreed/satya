//! Core user account authentication, Argon2id verification, RBAC roles, recovery email
//! tokens, account quota accounting, and ephemeral Google `drive.file` OAuth token vault.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::Duration;

use chrono::Utc;
use satya_schema::{
    AccountQuotaUsage, AiProviderKind, CombatTrackerState, GmDocumentRecord, GmMapUpdateRequest,
    GmMemoryNoteRecord, GoogleAuthStatusResponse, Participant, PlanTier, SessionMode, SessionRole,
};
pub use satya_schema::{AccountRole, AuthSuccessResponse};
use satya_storage::{AuthConfig, QuotaConfig};
use sqlx::{
    Row, SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};
use tokio::sync::RwLock;
use uuid::Uuid;

use crate::crypto::{
    dummy_argon2_hash, generate_secure_token, hash_auth_token, hash_secret, hash_secret_async,
    sha256_hex, verify_secret, verify_secret_async,
};
use crate::db::init_schema;
use crate::error::StoreError;
use crate::validation::{
    normalize_and_validate_email, validate_account_password, validate_and_normalize_username,
    validate_display_name, validate_password_upper_bound,
};

fn should_seed_demo_accounts(auth_config: &AuthConfig) -> bool {
    if let Some(explicit) = auth_config.seed_demo_accounts {
        return explicit;
    }
    if let Ok(raw) = std::env::var("SATYA_ENABLE_DEMO_ACCOUNTS") {
        let norm = raw.trim().to_ascii_lowercase();
        return matches!(norm.as_str(), "1" | "true" | "yes" | "on");
    }
    cfg!(test)
}

/// Persistent registered user record backed by SQLite.
#[derive(Debug, Clone)]
pub struct UserAccount {
    /// Immutable UUID v7 user identifier.
    pub user_id: String,
    /// Lowercase normalized username.
    pub username: String,
    /// User-facing display name.
    pub display_name: String,
    /// Optional validated lowercase recovery email address (private to user/recovery routes).
    pub email: Option<String>,
    /// Argon2id PHC password hash.
    pub password_hash: String,
    /// Persistent account-level authorization role (`ADMIN`, `GM`, `USER`).
    pub account_role: AccountRole,
    /// Active commercial billing tier (`FREE`, `PRO`, `GUILD`), kept separate from RBAC role.
    pub plan_tier: PlanTier,
    /// Account creation timestamp in Unix microseconds.
    pub created_at_us: i64,
}

impl UserAccount {
    /// Constructs a [`Participant`] snapshot for this account with `role` and an optional
    /// session display name override.
    #[must_use]
    pub fn as_participant(
        &self,
        role: SessionRole,
        display_name_override: Option<&str>,
    ) -> Participant {
        let dname = display_name_override
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.display_name);
        Participant::human(&self.user_id, &self.username, dname, role)
    }
}

/// Details of a freshly minted single-use password recovery token ready for email dispatch.
#[derive(Debug, Clone)]
pub struct IssuedPasswordReset {
    /// Target user account.
    pub account: UserAccount,
    /// Normalized recipient email address.
    pub to_email: String,
    /// Hex SHA-256 of `to_email` for anonymized logs/events.
    pub email_sha256: String,
    /// Raw single-use reset token (sent only via email, never returned over HTTP).
    pub raw_token: String,
    /// Token lifetime in minutes.
    pub ttl_mins: u64,
}

/// Result of calling [`AuthAndSessionManager::request_password_reset`].
#[derive(Debug, Clone)]
pub enum PasswordResetRequestOutcome {
    /// A single-use recovery token was generated and persisted (`password_reset_tokens`).
    Issued(IssuedPasswordReset),
    /// Email recovery rate limit exceeded; no email should be dispatched.
    EmailRateLimited {
        /// Account associated with the requested email.
        account: UserAccount,
        /// Hex SHA-256 of the normalized target email.
        email_sha256: String,
        /// Seconds remaining until the next allowed email attempt.
        retry_after_secs: u64,
    },
    /// No user or no recovery email matched the identifier (HTTP still returns generic 202).
    NoMatch,
}

/// Volatile in-memory AI GM configuration & sponsor BYOK key vault for a single live session.
/// Never written to disk or databases; keys are zeroized on drop and scrubbed when the sponsoring GM leaves.
#[derive(Clone)]
pub struct SessionAiGmVault {
    /// User ID of the sponsor GM/Player who provided the ephemeral BYOK key.
    pub sponsor_user_id: String,
    /// Canonical LLM provider enum (`ollama`, `openai`, `anthropic`, `google_genai`).
    pub provider: AiProviderKind,
    /// Primary reasoning/narrative model identifier.
    pub model_id: String,
    /// Optional multimodal vision model override.
    pub vision_model_id: Option<String>,
    /// Sampling temperature passed to the provider.
    pub temperature: f32,
    /// System persona identifier.
    pub persona_id: String,
    /// Optional custom HTTP/HTTPS endpoint base URL.
    pub base_url: Option<String>,
    /// Strictly volatile BYOK API key stored only in zeroized heap memory.
    pub api_key: Option<zeroize::Zeroizing<String>>,
}

impl SessionAiGmVault {
    /// Returns the volatile BYOK API key as `&str`, if present.
    #[must_use]
    pub fn api_key_str(&self) -> Option<&str> {
        self.api_key.as_ref().map(|z| z.as_str())
    }
}

impl std::fmt::Debug for SessionAiGmVault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionAiGmVault")
            .field("sponsor_user_id", &self.sponsor_user_id)
            .field("provider", &self.provider)
            .field("model_id", &self.model_id)
            .field("vision_model_id", &self.vision_model_id)
            .field("temperature", &self.temperature)
            .field("persona_id", &self.persona_id)
            .field("base_url", &self.base_url)
            .field(
                "api_key",
                &self.api_key.as_ref().map(|_| "[REDACTED]"),
            )
            .finish()
    }
}

/// In-memory representation of a password-protected session (either TTRPG or Meeting).
#[derive(Debug, Clone)]
pub struct ProtectedSession {
    /// Unique session slug identifier.
    pub session_id: String,
    /// Argon2id hash of the session password.
    pub password_hash: String,
    /// Active session mode (`TTRPG` or `MEETING`).
    pub session_mode: SessionMode,
    /// User ID of the session creator/host.
    pub host_user_id: String,
    /// Owning user ID (usually matches `host_user_id`).
    pub owner_user_id: String,
    /// Optional parent campaign ID.
    pub campaign_id: Option<String>,
    /// Optional human-readable session title.
    pub title: Option<String>,
    /// Whether this session appears in directory search results.
    pub is_discoverable: bool,
    /// Whether players may submit request-to-join applications.
    pub allow_join_requests: bool,
    /// Live participant roster indexed by `user_id`.
    pub roster: HashMap<String, Participant>,
    /// Optional ephemeral BYOK AI GM provider vault.
    pub ai_gm_vault: Option<SessionAiGmVault>,
    /// Active tactical map state (TTRPG sessions).
    pub active_map: Option<GmMapUpdateRequest>,
    /// Uploaded/imported `GM_ONLY` documents visible to the table GM(s) & uploader.
    pub gm_documents: Vec<GmDocumentRecord>,
    /// Persistent campaign continuity tag (`campaign_slug` or fallback `session_id`).
    pub campaign_tag: String,
    /// Pinned/persistent GM memory notes.
    pub gm_memories: Vec<GmMemoryNoteRecord>,
    /// Authoritative combat tick tracker state.
    pub combat_tracker: CombatTrackerState,
    /// Session creation timestamp in Unix microseconds.
    pub created_at_us: i64,
}

/// Short-lived token minted by `/api/sessions/create` or `/join` and exchanged during `/ws`.
#[derive(Debug, Clone)]
pub struct JoinTokenClaims {
    /// Target session ID.
    pub session_id: String,
    /// Session mode for WebSocket connection setup.
    pub session_mode: SessionMode,
    /// Pre-validated participant identity & role.
    pub participant: Participant,
    /// Expiration timestamp in Unix microseconds.
    pub expires_at_us: i64,
}

/// Bearer token entry cached in memory alongside its expiration timestamp.
#[derive(Debug, Clone)]
pub struct AuthTokenEntry {
    /// Cached account snapshot.
    pub account: UserAccount,
    /// Expiration timestamp in Unix microseconds.
    pub expires_at_us: i64,
}

/// Returned when a user explicitly leaves a session or revokes their session token (e.g. logout),
/// carrying the metadata needed by the WebSocket broker to kick stale sockets and broadcast updated rosters.
#[derive(Debug, Clone)]
pub struct SessionDisconnectSummary {
    /// Affected session ID.
    pub session_id: String,
    /// Session mode of the departed session.
    pub session_mode: SessionMode,
    /// Participant record of the departing user.
    pub departed_participant: Participant,
    /// Remaining participants still in the live roster.
    pub remaining_roster: Vec<Participant>,
    /// Number of remaining human participants.
    pub remaining_human_count: usize,
    /// Whether any autonomous AI Player agents remain active in the session.
    pub has_active_ai_players: bool,
}

/// Manages persistent user accounts (SQLite WAL), Argon2id password verification,
/// RBAC roles, bearer tokens, join tokens, password recovery tokens, and live protected sessions.
pub struct AuthAndSessionManager {
    pub(crate) db_pool: SqlitePool,
    pub(crate) bootstrap_admins: HashSet<String>,
    pub(crate) bootstrap_gms: HashSet<String>,
    pub quotas: QuotaConfig,
    pub(crate) cloud_mode: std::sync::atomic::AtomicBool,
    pub(crate) google_oauth_client_id: Option<String>,
    pub(crate) google_picker_api_key: Option<String>,
    pub(crate) users_by_username: RwLock<HashMap<String, UserAccount>>,
    pub auth_tokens: RwLock<HashMap<String, AuthTokenEntry>>,
    pub(crate) google_links: RwLock<HashMap<String, (String, Option<String>)>>,
    pub sessions: RwLock<HashMap<String, ProtectedSession>>,
    pub join_tokens: RwLock<HashMap<String, JoinTokenClaims>>,
}

impl AuthAndSessionManager {
    /// Initializes SQLite connection pool, runs unified schema migrations, and loads users/tokens
    /// using default [`QuotaConfig`] limits.
    pub async fn new(base_dir: impl AsRef<Path>, auth_config: &AuthConfig) -> anyhow::Result<Self> {
        Self::new_with_quotas(base_dir, auth_config, QuotaConfig::default()).await
    }

    /// Initializes SQLite connection pool, runs unified schema migrations, and loads users/tokens
    /// with custom [`QuotaConfig`] limits.
    pub async fn new_with_quotas(
        base_dir: impl AsRef<Path>,
        auth_config: &AuthConfig,
        quotas: QuotaConfig,
    ) -> anyhow::Result<Self> {
        let base_dir = base_dir.as_ref();
        let is_memory = auth_config.database_url.contains(":memory:");
        let connect_opts = Self::resolve_sqlite_options(base_dir, &auth_config.database_url)?;

        let db_pool = SqlitePoolOptions::new()
            .max_connections(if is_memory { 1 } else { 8 })
            .connect_with(connect_opts)
            .await?;

        init_schema(&db_pool).await?;

        let bootstrap_admins: HashSet<String> = auth_config
            .bootstrap_admins
            .iter()
            .map(|u| u.trim().to_lowercase())
            .filter(|u| !u.is_empty())
            .collect();
        let bootstrap_gms: HashSet<String> = auth_config
            .bootstrap_gms
            .iter()
            .map(|u| u.trim().to_lowercase())
            .filter(|u| !u.is_empty())
            .collect();

        let existing_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
            .fetch_one(&db_pool)
            .await?;

        if existing_count == 0 && should_seed_demo_accounts(auth_config) {
            let defaults = [
                (
                    "u-demo-gm-sean",
                    "gm_sean",
                    "Sean (GM)",
                    "gm_sean@satya.local",
                ),
                (
                    "u-demo-sara",
                    "sara_valkyrie",
                    "Sara (Valkyrie)",
                    "sara@satya.local",
                ),
                (
                    "u-demo-marcus",
                    "marcus_recon",
                    "Marcus (Recon)",
                    "marcus@satya.local",
                ),
                (
                    "u-demo-host-elena",
                    "host_elena",
                    "Elena (Meeting Host)",
                    "elena@satya.local",
                ),
            ];
            for (uid, uname, dname, email) in defaults {
                let hash = hash_secret("satya-truth-2026")?;
                let role = if bootstrap_admins.contains(uname) {
                    AccountRole::Admin
                } else if bootstrap_gms.contains(uname) {
                    AccountRole::Gm
                } else {
                    AccountRole::User
                };
                let now_us = Utc::now().timestamp_micros();
                sqlx::query(
                    r#"
                    INSERT INTO users (user_id, username, display_name, email, password_hash, account_role, created_at_us)
                    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                    "#,
                )
                .bind(uid)
                .bind(uname)
                .bind(dname)
                .bind(email)
                .bind(&hash)
                .bind(role.as_db_str())
                .bind(now_us)
                .execute(&db_pool)
                .await?;
            }
        } else {
            for admin_uname in &bootstrap_admins {
                sqlx::query("UPDATE users SET account_role = 'ADMIN' WHERE username = ?1")
                    .bind(admin_uname)
                    .execute(&db_pool)
                    .await?;
            }
            for gm_uname in &bootstrap_gms {
                sqlx::query(
                    "UPDATE users SET account_role = 'GM' WHERE username = ?1 AND account_role = 'USER'",
                )
                .bind(gm_uname)
                .execute(&db_pool)
                .await?;
            }
        }

        let rows = sqlx::query(
            "SELECT user_id, username, display_name, email, password_hash, account_role, plan_tier, created_at_us FROM users",
        )
        .fetch_all(&db_pool)
        .await?;

        let mut initial_users = HashMap::with_capacity(rows.len());
        let mut users_by_id = HashMap::with_capacity(rows.len());
        for row in rows {
            let uname: String = row.try_get("username")?;
            let role_str: String = row.try_get("account_role")?;
            let tier_str: String = row.try_get("plan_tier").unwrap_or_else(|_| "FREE".to_string());
            let email: Option<String> = row
                .try_get::<Option<String>, _>("email")
                .ok()
                .flatten()
                .map(|s| s.trim().to_lowercase())
                .filter(|s| !s.is_empty());
            let acct = UserAccount {
                user_id: row.try_get("user_id")?,
                username: uname.clone(),
                display_name: row.try_get("display_name")?,
                email,
                password_hash: row.try_get("password_hash")?,
                account_role: AccountRole::from_db_str(&role_str),
                plan_tier: PlanTier::from_db_str(&tier_str),
                created_at_us: row.try_get("created_at_us")?,
            };
            users_by_id.insert(acct.user_id.clone(), acct.clone());
            initial_users.insert(uname, acct);
        }

        let now_us = Utc::now().timestamp_micros();
        let default_ttl_us = (quotas.auth_token_ttl_hours as i64).saturating_mul(3_600_000_000);
        let token_rows =
            sqlx::query("SELECT token, user_id, created_at_us, expires_at_us FROM auth_tokens")
                .fetch_all(&db_pool)
                .await
                .unwrap_or_default();
        let mut initial_tokens = HashMap::with_capacity(token_rows.len());
        for row in token_rows {
            if let (Ok(tok), Ok(uid)) = (
                row.try_get::<String, _>("token"),
                row.try_get::<String, _>("user_id"),
            ) {
                let created_at_us = row.try_get::<i64, _>("created_at_us").unwrap_or(now_us);
                let raw_exp = row.try_get::<i64, _>("expires_at_us").unwrap_or(0);
                let expires_at_us = if raw_exp > 0 {
                    raw_exp
                } else {
                    created_at_us.saturating_add(default_ttl_us)
                };
                if expires_at_us <= now_us {
                    let _ = sqlx::query("DELETE FROM auth_tokens WHERE token = ?1")
                        .bind(&tok)
                        .execute(&db_pool)
                        .await;
                    continue;
                }
                let token_hash = if tok.starts_with("satya_tok_") {
                    let hashed = hash_auth_token(&tok);
                    let _ = sqlx::query("DELETE FROM auth_tokens WHERE token = ?1")
                        .bind(&tok)
                        .execute(&db_pool)
                        .await;
                    let _ = sqlx::query(
                        "INSERT OR REPLACE INTO auth_tokens (token, user_id, created_at_us, expires_at_us) VALUES (?1, ?2, ?3, ?4)",
                    )
                    .bind(&hashed)
                    .bind(&uid)
                    .bind(created_at_us)
                    .bind(expires_at_us)
                    .execute(&db_pool)
                    .await;
                    hashed
                } else {
                    tok
                };
                if let Some(acct) = users_by_id.get(&uid) {
                    initial_tokens.insert(
                        token_hash,
                        AuthTokenEntry {
                            account: acct.clone(),
                            expires_at_us,
                        },
                    );
                }
            }
        }

        let google_oauth_client_id = auth_config
            .google_oauth_client_id
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let google_picker_api_key = auth_config
            .google_picker_api_key
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        Ok(Self {
            db_pool,
            bootstrap_admins,
            bootstrap_gms,
            quotas,
            cloud_mode: std::sync::atomic::AtomicBool::new(crate::billing_store::resolve_default_cloud_mode()),
            google_oauth_client_id,
            google_picker_api_key,
            users_by_username: RwLock::new(initial_users),
            auth_tokens: RwLock::new(initial_tokens),
            google_links: RwLock::new(HashMap::new()),
            sessions: RwLock::new(HashMap::new()),
            join_tokens: RwLock::new(HashMap::new()),
        })
    }

    fn resolve_sqlite_options(
        base_dir: &Path,
        database_url: &str,
    ) -> anyhow::Result<SqliteConnectOptions> {
        let trimmed = database_url.trim();
        if trimmed.contains(":memory:") {
            return Ok(SqliteConnectOptions::from_str("sqlite::memory:")?
                .create_if_missing(true)
                .busy_timeout(Duration::from_secs(10)));
        }

        let path_part = trimmed
            .strip_prefix("sqlite://")
            .or_else(|| trimmed.strip_prefix("sqlite:"))
            .unwrap_or(trimmed);
        let file_rel = path_part.split('?').next().unwrap_or("data/auth/users.db");
        let candidate: PathBuf = Path::new(file_rel).components().collect();
        let raw_path = if candidate.is_absolute() {
            candidate
        } else {
            base_dir.join(candidate)
        };
        let full_path: PathBuf = raw_path.components().collect();

        if let Some(parent) = full_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }

        Ok(SqliteConnectOptions::new()
            .filename(&full_path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .busy_timeout(Duration::from_secs(10)))
    }

    /// Hashes a password with Argon2id (synchronous wrapper kept for API compatibility).
    pub fn hash_secret(secret: &str) -> anyhow::Result<String> {
        hash_secret(secret)
    }

    /// Hashes a password on the bounded Argon2id blocking pool.
    pub async fn hash_secret_async(secret: String) -> anyhow::Result<String> {
        hash_secret_async(secret).await
    }

    /// Verifies a plaintext password against a stored Argon2id PHC hash.
    #[must_use]
    pub fn verify_secret(secret: &str, encoded_hash: &str) -> bool {
        verify_secret(secret, encoded_hash)
    }

    /// Verifies a plaintext password on the bounded Argon2id blocking pool.
    pub async fn verify_secret_async(secret: String, encoded_hash: String) -> bool {
        verify_secret_async(secret, encoded_hash).await
    }

    /// Normalizes and validates an optional recovery email address.
    pub fn normalize_and_validate_email(raw: Option<&str>) -> anyhow::Result<Option<String>> {
        normalize_and_validate_email(raw)
    }

    /// Registers a new user account without a recovery email address.
    pub async fn register_user(
        &self,
        username: &str,
        password: &str,
        display_name: &str,
    ) -> Result<AuthSuccessResponse, StoreError> {
        self.register_user_with_email(username, password, display_name, None)
            .await
    }

    /// Registers a new user account with an optional unique recovery `email` address.
    pub async fn register_user_with_email(
        &self,
        username: &str,
        password: &str,
        display_name: &str,
        email: Option<&str>,
    ) -> Result<AuthSuccessResponse, StoreError> {
        let uname = validate_and_normalize_username(username).map_err(StoreError::Validation)?;
        validate_account_password(password).map_err(StoreError::Validation)?;
        let clean_display_name = if display_name.trim().is_empty() {
            uname.clone()
        } else {
            validate_display_name(display_name).map_err(StoreError::Validation)?
        };
        let clean_email =
            normalize_and_validate_email(email).map_err(|e| StoreError::Validation(e.to_string()))?;

        if self.users_by_username.read().await.contains_key(&uname) {
            return Err(StoreError::Conflict(format!(
                "Username '{uname}' is already registered"
            )));
        }
        if let Some(ref em) = clean_email {
            let exists: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE email = ?1 COLLATE NOCASE")
                    .bind(em)
                    .fetch_one(&self.db_pool)
                    .await
                    .unwrap_or(0);
            if exists > 0 {
                return Err(StoreError::Conflict(format!(
                    "Email '{em}' is already registered"
                )));
            }
        }

        let password_hash = hash_secret_async(password.to_string()).await?;
        let account = {
            let mut guard = self.users_by_username.write().await;
            if guard.contains_key(&uname) {
                return Err(StoreError::Conflict(format!(
                    "Username '{uname}' is already registered"
                )));
            }
            if let Some(ref em) = clean_email {
                let exists: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM users WHERE email = ?1 COLLATE NOCASE",
                )
                .bind(em)
                .fetch_one(&self.db_pool)
                .await
                .unwrap_or(0);
                if exists > 0 {
                    return Err(StoreError::Conflict(format!(
                        "Email '{em}' is already registered"
                    )));
                }
            }
            let account_role = if self.bootstrap_admins.contains(&uname) {
                AccountRole::Admin
            } else if self.bootstrap_gms.contains(&uname) {
                AccountRole::Gm
            } else {
                AccountRole::User
            };
            let acct = UserAccount {
                user_id: Uuid::now_v7().to_string(),
                username: uname.clone(),
                display_name: clean_display_name,
                email: clean_email.clone(),
                password_hash,
                account_role,
                plan_tier: PlanTier::Free,
                created_at_us: Utc::now().timestamp_micros(),
            };

            sqlx::query(
                r#"
                INSERT INTO users (user_id, username, display_name, email, password_hash, account_role, plan_tier, created_at_us)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                "#,
            )
            .bind(&acct.user_id)
            .bind(&acct.username)
            .bind(&acct.display_name)
            .bind(&acct.email)
            .bind(&acct.password_hash)
            .bind(acct.account_role.as_db_str())
            .bind(acct.plan_tier.as_db_str())
            .bind(acct.created_at_us)
            .execute(&self.db_pool)
            .await?;

            guard.insert(uname, acct.clone());
            acct
        };

        self.issue_auth_token(account).await
    }

    /// Updates the authenticated user's `display_name` and/or private `email` address.
    pub async fn update_user_profile(
        &self,
        user_id: &str,
        new_display_name: Option<&str>,
        new_email: Option<&str>,
    ) -> Result<UserAccount, StoreError> {
        let clean_dname = match new_display_name.map(str::trim).filter(|s| !s.is_empty()) {
            Some(d) => Some(validate_display_name(d).map_err(StoreError::Validation)?),
            None => None,
        };
        let next_email_opt = match new_email {
            Some(raw) => Some(
                normalize_and_validate_email(Some(raw))
                    .map_err(|e| StoreError::Validation(e.to_string()))?,
            ),
            None => None,
        };

        if let Some(Some(ref em)) = next_email_opt {
            let taken: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM users WHERE email = ?1 COLLATE NOCASE AND user_id != ?2",
            )
            .bind(em)
            .bind(user_id)
            .fetch_one(&self.db_pool)
            .await
            .unwrap_or(0);
            if taken > 0 {
                return Err(StoreError::Conflict(format!(
                    "Email '{em}' is already in use by another account"
                )));
            }
        }

        let updated = {
            let mut guard = self.users_by_username.write().await;
            let acct = guard
                .values_mut()
                .find(|u| u.user_id == user_id)
                .ok_or_else(|| StoreError::NotFound(format!("Unknown user_id '{user_id}'")))?;
            if let Some(dname) = clean_dname {
                acct.display_name = dname;
            }
            if let Some(em_val) = next_email_opt {
                acct.email = em_val;
            }
            sqlx::query("UPDATE users SET display_name = ?1, email = ?2 WHERE user_id = ?3")
                .bind(&acct.display_name)
                .bind(&acct.email)
                .bind(&acct.user_id)
                .execute(&self.db_pool)
                .await?;
            acct.clone()
        };

        let mut tokens = self.auth_tokens.write().await;
        for entry in tokens.values_mut() {
            if entry.account.user_id == user_id {
                entry.account.display_name = updated.display_name.clone();
                entry.account.email = updated.email.clone();
            }
        }

        Ok(updated)
    }

    /// Updates a user's [`AccountRole`] in both the SQLite `users` table and in-memory token/account caches.
    pub async fn set_user_account_role(
        &self,
        username: &str,
        role: AccountRole,
    ) -> Result<UserAccount, StoreError> {
        let uname = username.trim().to_lowercase();
        let updated = {
            let mut guard = self.users_by_username.write().await;
            let acct = guard
                .get_mut(&uname)
                .ok_or_else(|| StoreError::NotFound(format!("Unknown username '{uname}'")))?;
            sqlx::query("UPDATE users SET account_role = ?1 WHERE username = ?2")
                .bind(role.as_db_str())
                .bind(&uname)
                .execute(&self.db_pool)
                .await?;
            acct.account_role = role;
            acct.clone()
        };

        let mut tokens = self.auth_tokens.write().await;
        for entry in tokens.values_mut() {
            if entry.account.username == uname {
                entry.account.account_role = role;
            }
        }

        Ok(updated)
    }

    /// Authenticates an existing user with `username` and `password`, issuing a new bearer token.
    pub async fn authenticate_user(
        &self,
        username: &str,
        password: &str,
    ) -> Result<AuthSuccessResponse, StoreError> {
        if validate_password_upper_bound(password).is_err() {
            return Err(StoreError::Unauthorized(
                "Invalid username or password".to_string(),
            ));
        }
        let uname = username.trim().to_lowercase();
        let account_opt = {
            let guard = self.users_by_username.read().await;
            guard.get(&uname).cloned()
        };

        let Some(account) = account_opt else {
            let _ =
                verify_secret_async(password.to_string(), dummy_argon2_hash().to_string()).await;
            return Err(StoreError::Unauthorized(
                "Invalid username or password".to_string(),
            ));
        };

        if !verify_secret_async(password.to_string(), account.password_hash.clone()).await {
            return Err(StoreError::Unauthorized(
                "Invalid username or password".to_string(),
            ));
        }

        self.issue_auth_token(account).await
    }

    /// Evaluates an anonymous password recovery request (`POST /api/auth/password-reset/request`),
    /// enforcing the per-email sliding-window cap (`max_recovery_requests_per_email_per_window`).
    pub async fn request_password_reset(
        &self,
        identifier: &str,
    ) -> Result<PasswordResetRequestOutcome, StoreError> {
        let trimmed = identifier.trim();
        if trimmed.is_empty() || trimmed.len() > 254 || trimmed.chars().any(char::is_control) {
            return Err(StoreError::Validation(
                "Please enter your email address or username".to_string(),
            ));
        }

        let candidate = trimmed.strip_prefix('@').unwrap_or(trimmed);
        let account_opt = if candidate.contains('@') {
            let Ok(Some(norm_email)) = normalize_and_validate_email(Some(candidate)) else {
                return Ok(PasswordResetRequestOutcome::NoMatch);
            };
            let guard = self.users_by_username.read().await;
            guard
                .values()
                .find(|u| u.email.as_deref() == Some(norm_email.as_str()))
                .cloned()
        } else {
            let uname = candidate.to_lowercase();
            let guard = self.users_by_username.read().await;
            guard.get(&uname).cloned()
        };

        let Some(account) = account_opt else {
            return Ok(PasswordResetRequestOutcome::NoMatch);
        };
        let Some(to_email) = account
            .email
            .as_ref()
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
        else {
            return Ok(PasswordResetRequestOutcome::NoMatch);
        };

        let email_sha256 = sha256_hex(to_email.as_bytes());
        let now_us = Utc::now().timestamp_micros();
        let window_mins = self.quotas.recovery_email_window_mins.max(1);
        let window_us = (window_mins as i64).saturating_mul(60_000_000);
        let cutoff_us = now_us.saturating_sub(window_us);

        let email_limit = self.quotas.max_recovery_requests_per_email_per_window;
        if email_limit == 0 {
            return Ok(PasswordResetRequestOutcome::EmailRateLimited {
                account,
                email_sha256,
                retry_after_secs: window_mins.saturating_mul(60).max(1),
            });
        }

        let recent_attempts: Vec<i64> = sqlx::query_scalar(
            "SELECT created_at_us FROM recovery_email_attempts WHERE email_sha256 = ?1 AND created_at_us > ?2 ORDER BY created_at_us ASC",
        )
        .bind(&email_sha256)
        .bind(cutoff_us)
        .fetch_all(&self.db_pool)
        .await?;

        if recent_attempts.len() >= email_limit {
            let oldest_us = recent_attempts[0];
            let expires_window_us = oldest_us.saturating_add(window_us);
            let retry_after_secs =
                ((expires_window_us.saturating_sub(now_us) + 999_999) / 1_000_000).max(1) as u64;
            return Ok(PasswordResetRequestOutcome::EmailRateLimited {
                account,
                email_sha256,
                retry_after_secs,
            });
        }

        let mut raw_bytes = [0u8; 32];
        crate::crypto::fill_csprng_bytes(&mut raw_bytes);
        let raw_token = format!("satya_rst_{}", hex::encode(raw_bytes));
        let token_hash = sha256_hex(raw_token.as_bytes());

        let ttl_mins = self.quotas.password_reset_token_ttl_mins.max(1);
        let expires_at_us = now_us.saturating_add((ttl_mins as i64).saturating_mul(60_000_000));

        sqlx::query(
            "INSERT INTO recovery_email_attempts (attempt_id, email_sha256, user_id, created_at_us) VALUES (?1, ?2, ?3, ?4)",
        )
        .bind(format!("ratt_{}", Uuid::now_v7()))
        .bind(&email_sha256)
        .bind(&account.user_id)
        .bind(now_us)
        .execute(&self.db_pool)
        .await?;

        sqlx::query("DELETE FROM password_reset_tokens WHERE user_id = ?1 AND used_at_us IS NULL")
            .bind(&account.user_id)
            .execute(&self.db_pool)
            .await?;

        sqlx::query(
            r#"
            INSERT INTO password_reset_tokens (token_hash, user_id, created_at_us, expires_at_us, used_at_us)
            VALUES (?1, ?2, ?3, ?4, NULL)
            "#,
        )
        .bind(&token_hash)
        .bind(&account.user_id)
        .bind(now_us)
        .bind(expires_at_us)
        .execute(&self.db_pool)
        .await?;

        Ok(PasswordResetRequestOutcome::Issued(IssuedPasswordReset {
            account,
            to_email,
            email_sha256,
            raw_token,
            ttl_mins,
        }))
    }

    /// Consumes a single-use password reset token, updates the user's Argon2id password hash,
    /// and revokes all active bearer/join tokens and live session memberships.
    pub async fn confirm_password_reset(
        &self,
        raw_token: &str,
        new_password: &str,
    ) -> Result<(UserAccount, Vec<SessionDisconnectSummary>), StoreError> {
        validate_account_password(new_password).map_err(StoreError::Validation)?;

        let trimmed_tok = raw_token.trim();
        if trimmed_tok.is_empty() || trimmed_tok.len() > 256 {
            return Err(StoreError::Validation(
                "Invalid or expired password reset token".to_string(),
            ));
        }
        let token_hash = sha256_hex(trimmed_tok.as_bytes());
        let now_us = Utc::now().timestamp_micros();

        let row_opt = sqlx::query(
            "SELECT user_id, expires_at_us, used_at_us FROM password_reset_tokens WHERE token_hash = ?1",
        )
        .bind(&token_hash)
        .fetch_optional(&self.db_pool)
        .await?;

        let Some(row) = row_opt else {
            return Err(StoreError::Validation(
                "Invalid or expired password reset token".to_string(),
            ));
        };
        let user_id: String = row.try_get("user_id")?;
        let expires_at_us: i64 = row.try_get("expires_at_us")?;
        let used_at_us: Option<i64> = row.try_get("used_at_us")?;
        if used_at_us.is_some() || expires_at_us <= now_us {
            return Err(StoreError::Validation(
                "Invalid or expired password reset token".to_string(),
            ));
        }

        let new_hash = hash_secret_async(new_password.to_string()).await?;

        let res = sqlx::query(
            "UPDATE password_reset_tokens SET used_at_us = ?1 WHERE token_hash = ?2 AND used_at_us IS NULL AND expires_at_us > ?1",
        )
        .bind(now_us)
        .bind(&token_hash)
        .execute(&self.db_pool)
        .await?;
        if res.rows_affected() != 1 {
            return Err(StoreError::Validation(
                "Invalid or expired password reset token".to_string(),
            ));
        }
        let _ = sqlx::query(
            "DELETE FROM password_reset_tokens WHERE user_id = ?1 AND used_at_us IS NULL",
        )
        .bind(&user_id)
        .execute(&self.db_pool)
        .await;

        let updated = {
            let mut guard = self.users_by_username.write().await;
            let acct = guard.values_mut().find(|u| u.user_id == user_id).ok_or_else(|| {
                StoreError::Validation("Invalid or expired password reset token".to_string())
            })?;
            sqlx::query("UPDATE users SET password_hash = ?1 WHERE user_id = ?2")
                .bind(&new_hash)
                .bind(&user_id)
                .execute(&self.db_pool)
                .await?;
            acct.password_hash = new_hash;
            acct.clone()
        };

        let disconnected = self.revoke_all_user_tokens(&user_id).await;
        Ok((updated, disconnected))
    }

    pub(crate) async fn issue_auth_token(
        &self,
        account: UserAccount,
    ) -> Result<AuthSuccessResponse, StoreError> {
        let token = generate_secure_token("satya_tok_");
        let token_hash = hash_auth_token(&token);
        let now_us = Utc::now().timestamp_micros();
        let ttl_us = (self.quotas.auth_token_ttl_hours as i64).saturating_mul(3_600_000_000);
        let expires_at_us = now_us.saturating_add(ttl_us);
        let _ = sqlx::query(
            "INSERT OR REPLACE INTO auth_tokens (token, user_id, created_at_us, expires_at_us) VALUES (?1, ?2, ?3, ?4)",
        )
        .bind(&token_hash)
        .bind(&account.user_id)
        .bind(now_us)
        .bind(expires_at_us)
        .execute(&self.db_pool)
        .await;

        self.auth_tokens.write().await.insert(
            token_hash,
            AuthTokenEntry {
                account: account.clone(),
                expires_at_us,
            },
        );

        Ok(AuthSuccessResponse {
            auth_token: token,
            user_id: account.user_id,
            username: account.username,
            display_name: account.display_name,
            account_role: account.account_role,
            plan_tier: account.plan_tier,
            email: account.email,
        })
    }

    /// Verifies a bearer token (with or without a `"Bearer "` prefix) and returns the associated [`UserAccount`].
    pub async fn verify_auth_token(&self, token: &str) -> Option<UserAccount> {
        let token_hash = hash_auth_token(token);
        let now_us = Utc::now().timestamp_micros();
        let entry = self.auth_tokens.read().await.get(&token_hash).cloned()?;
        if entry.expires_at_us <= now_us {
            self.auth_tokens.write().await.remove(&token_hash);
            let _ = sqlx::query("DELETE FROM auth_tokens WHERE token = ?1")
                .bind(&token_hash)
                .execute(&self.db_pool)
                .await;
            return None;
        }
        Some(entry.account)
    }

    /// Computes live quota usage and effective limits for `user`.
    pub async fn compute_account_quota_usage(&self, user: &UserAccount) -> AccountQuotaUsage {
        let limits = self.effective_limits_for_user(user);
        let campaigns_limit = limits.campaigns_limit;
        let sessions_limit = limits.sessions_limit;
        let campaigns_used: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM campaigns WHERE owner_user_id = ?1 AND is_archived = 0",
        )
        .bind(&user.user_id)
        .fetch_one(&self.db_pool)
        .await
        .unwrap_or(0);
        let sessions_used: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM saved_sessions WHERE COALESCE(NULLIF(owner_user_id, ''), host_user_id) = ?1",
        )
        .bind(&user.user_id)
        .fetch_one(&self.db_pool)
        .await
        .unwrap_or(0);
        let now_us = Utc::now().timestamp_micros();
        let pending_requests_used: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM session_join_requests WHERE requester_user_id = ?1 AND status = 'PENDING' AND expires_at_us > ?2",
        )
        .bind(&user.user_id)
        .bind(now_us)
        .fetch_one(&self.db_pool)
        .await
        .unwrap_or(0);

        AccountQuotaUsage {
            campaigns_used: campaigns_used.max(0) as usize,
            campaigns_limit,
            sessions_used: sessions_used.max(0) as usize,
            sessions_limit,
            pending_requests_used: pending_requests_used.max(0) as usize,
            pending_requests_limit: self.quotas.max_pending_join_requests_per_user,
            plan_tier: user.plan_tier,
            turn_relay_allowed: limits.turn_relay_allowed,
        }
    }

    /// Looks up a persistent [`UserAccount`] by `user_id`.
    pub async fn get_user_by_id(&self, user_id: &str) -> Option<UserAccount> {
        let guard = self.users_by_username.read().await;
        guard.values().find(|u| u.user_id == user_id).cloned()
    }

    /// Links a Google OIDC identity (`google_sub`) and optional ephemeral `drive.file` access token
    /// to an authenticated Satya `user_id` strictly in memory.
    pub async fn link_google_account(
        &self,
        user_id: &str,
        google_sub: String,
        access_token: Option<String>,
    ) -> GoogleAuthStatusResponse {
        let clean_sub = google_sub.trim().to_string();
        let clean_tok = access_token
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty());
        let has_tok = clean_tok.is_some();
        self.google_links
            .write()
            .await
            .insert(user_id.to_string(), (clean_sub.clone(), clean_tok));
        GoogleAuthStatusResponse {
            user_id: user_id.to_string(),
            google_linked: true,
            google_sub: Some(clean_sub),
            has_ephemeral_drive_token: has_tok,
            enforced_scope: "https://www.googleapis.com/auth/drive.file".to_string(),
            google_oauth_client_id: self.google_oauth_client_id.clone(),
            google_picker_api_key: self.google_picker_api_key.clone(),
        }
    }

    /// Returns the Google OAuth link status for `user_id` without exposing any access token.
    pub async fn get_google_auth_status(&self, user_id: &str) -> GoogleAuthStatusResponse {
        let guard = self.google_links.read().await;
        if let Some((sub, tok)) = guard.get(user_id) {
            GoogleAuthStatusResponse {
                user_id: user_id.to_string(),
                google_linked: true,
                google_sub: Some(sub.clone()),
                has_ephemeral_drive_token: tok.is_some(),
                enforced_scope: "https://www.googleapis.com/auth/drive.file".to_string(),
                google_oauth_client_id: self.google_oauth_client_id.clone(),
                google_picker_api_key: self.google_picker_api_key.clone(),
            }
        } else {
            GoogleAuthStatusResponse {
                user_id: user_id.to_string(),
                google_linked: false,
                google_sub: None,
                has_ephemeral_drive_token: false,
                enforced_scope: "https://www.googleapis.com/auth/drive.file".to_string(),
                google_oauth_client_id: self.google_oauth_client_id.clone(),
                google_picker_api_key: self.google_picker_api_key.clone(),
            }
        }
    }

    /// Retrieves the volatile ephemeral Google `drive.file` access token for `user_id`.
    pub async fn get_ephemeral_google_token(&self, user_id: &str) -> Option<String> {
        self.google_links
            .read()
            .await
            .get(user_id)
            .and_then(|(_, tok)| tok.clone())
    }

    /// Returns a reference to the underlying SQLite connection pool.
    #[must_use]
    pub fn db_pool(&self) -> &SqlitePool {
        &self.db_pool
    }
}
