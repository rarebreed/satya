//! TOML/AI/auth/quota/email/storage configuration, env overrides, topic specs, and local Satya directories (`satya-config`).

use satya_schema::topics;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub mod url_validation;

pub use url_validation::{
    is_disallowed_ip, is_private_or_loopback_ip, parse_http_origin, validate_provider_base_url,
    validate_provider_base_url_with_policy,
};

/// Operating mode for the Apache Iggy event stream broker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum IggyBrokerMode {
    /// Embedded in-process local WAL stream broker (`data/iggy_streams/`).
    #[default]
    Embedded,
    /// External TCP Apache Iggy server (e.g. `127.0.0.1:8090`).
    External,
}

/// Connection and stream configuration for Apache Iggy.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IggyConfig {
    /// Whether Apache Iggy stream publishing is enabled.
    pub enabled: bool,
    /// Broker connection mode (`embedded` or `external`).
    #[serde(default)]
    pub mode: IggyBrokerMode,
    /// TCP socket address of the external Apache Iggy server.
    pub address: String,
    /// Username for authenticating with an external Apache Iggy server.
    pub username: String,
    /// Password for authenticating with an external Apache Iggy server.
    pub password: String,
    /// Top-level Apache Iggy stream name (e.g. `"satya"`).
    pub stream: String,
    /// Whether to fall back automatically to [`IggyBrokerMode::Embedded`] if the external server is offline.
    pub fallback_if_offline: bool,
}

impl Default for IggyConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            mode: IggyBrokerMode::Embedded,
            address: "127.0.0.1:8090".to_string(),
            username: "iggy".to_string(),
            password: "iggy".to_string(),
            stream: "satya".to_string(),
            fallback_if_offline: true,
        }
    }
}

/// Threshold configuration controlling when buffered topic events are flushed into `.avro` container batches.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchingConfig {
    /// Maximum number of buffered messages in a topic before an automatic `.avro` batch flush is triggered.
    pub batch_max_messages: usize,
    /// Maximum interval in milliseconds between periodic topic batch flushes.
    pub batch_max_interval_ms: u64,
}

impl Default for BatchingConfig {
    fn default() -> Self {
        Self {
            batch_max_messages: 50,
            batch_max_interval_ms: 5000,
        }
    }
}

/// Target object storage backend for flushed `.avro` topic batches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StorageBackendKind {
    /// Local filesystem directory sink.
    Local,
    /// Amazon S3 or S3-compatible object storage sink.
    S3,
    /// Google Cloud Storage (`gs://`) object storage sink.
    Gcs,
}

/// Per-topic partitioning and storage destination configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopicStorageConfig {
    /// Numeric Apache Iggy topic identifier.
    pub topic_id: u32,
    /// Number of partitions configured for the topic.
    pub partitions: u32,
    /// Storage backend (`local`, `s3`, or `gcs`) where `.avro` batches are written.
    pub storage_backend: StorageBackendKind,
    /// Relative or absolute directory path used when `storage_backend` is [`StorageBackendKind::Local`].
    pub local_path: String,
    /// Optional S3 bucket name used when `storage_backend` is [`StorageBackendKind::S3`].
    pub s3_bucket: Option<String>,
    /// Optional AWS region for S3 storage.
    pub s3_region: Option<String>,
    /// Optional custom S3 endpoint URL (for MinIO, LocalStack, or R2).
    pub s3_endpoint: Option<String>,
    /// Optional key prefix inside the S3 bucket.
    pub s3_prefix: Option<String>,
    /// Optional Google Cloud Storage bucket name used when `storage_backend` is [`StorageBackendKind::Gcs`].
    #[serde(default)]
    pub gcs_bucket: Option<String>,
    /// Optional object prefix inside the GCS bucket.
    #[serde(default)]
    pub gcs_prefix: Option<String>,
}

/// User authentication database and bootstrap administrator/GM configuration (`[auth]` in `config/storage.toml`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthConfig {
    /// SQLx database URL or SQLite path for storing persistent user accounts.
    pub database_url: String,
    /// Explicit opt-in controlling whether fresh databases auto-seed demo accounts (`None` defaults to `false` in prod, `true` in `#[cfg(test)]`).
    #[serde(default)]
    pub seed_demo_accounts: Option<bool>,
    /// List of usernames automatically assigned [`satya_schema::AccountRole::Admin`].
    #[serde(default)]
    pub bootstrap_admins: Vec<String>,
    /// List of usernames automatically assigned [`satya_schema::AccountRole::Gm`] (authorized to host campaigns & sessions).
    #[serde(default = "default_bootstrap_gms")]
    pub bootstrap_gms: Vec<String>,
    /// Optional Google Cloud OAuth 2.0 Web Client ID for browser-side `drive.file` authentication.
    #[serde(default)]
    pub google_oauth_client_id: Option<String>,
    /// Optional Google Cloud Picker API Key for launching `google.picker.PickerBuilder` in the browser.
    #[serde(default)]
    pub google_picker_api_key: Option<String>,
}

fn default_bootstrap_gms() -> Vec<String> {
    vec!["host_elena".to_string()]
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            database_url: "sqlite://data/auth/users.db?mode=rwc".to_string(),
            seed_demo_accounts: None,
            bootstrap_admins: vec!["gm_sean".to_string()],
            bootstrap_gms: default_bootstrap_gms(),
            google_oauth_client_id: None,
            google_picker_api_key: None,
        }
    }
}

/// Per-user anti-bot resource quotas and sliding-window rate limits (`[quotas]` in `config/storage.toml`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct QuotaConfig {
    /// Maximum active (non-archived) campaigns owned by a single GM (`Admin` receives `10x`).
    pub max_campaigns_per_gm: usize,
    /// Maximum sessions inside a single campaign.
    pub max_sessions_per_campaign: usize,
    /// Maximum total saved sessions owned by a single GM (`Admin` receives `10x`).
    pub max_total_sessions_per_gm: usize,
    /// Maximum concurrent `PENDING` outbound join requests per user.
    pub max_pending_join_requests_per_user: usize,
    /// Sliding-window registration limit per client IP per hour.
    pub max_registrations_per_ip_per_hour: usize,
    /// Sliding-window campaign/session creation limit per user per hour.
    pub max_creates_per_user_per_hour: usize,
    /// Sliding-window directory search limit per user per minute.
    pub max_directory_searches_per_user_per_min: usize,
    /// Sliding-window join-request submission limit per user per hour.
    pub max_join_requests_per_user_per_hour: usize,
    /// Sliding-window login attempt limit per client IP per minute.
    pub max_logins_per_ip_per_min: usize,
    /// Sliding-window login attempt limit per username per minute.
    pub max_logins_per_username_per_min: usize,
    /// Sliding-window session join attempt limit per user per minute.
    pub max_session_joins_per_user_per_min: usize,
    /// Sliding-window session resume attempt limit per user per minute.
    pub max_session_resumes_per_user_per_min: usize,
    /// Time-to-live (hours) before an issued bearer `auth_token` expires.
    pub auth_token_ttl_hours: u64,
    /// Time-to-live (seconds) before a WebSocket `join_token` expires.
    pub join_token_ttl_secs: u64,
    /// Time-to-live (hours) before an unanswered `PENDING` join request expires.
    pub join_request_ttl_hours: u64,
    /// Time-to-live (hours) before an unused `APPROVED` join grant expires.
    pub approval_grant_ttl_hours: u64,
    /// Sliding-window account recovery request limit per client IP per hour.
    pub max_recovery_requests_per_ip_per_hour: usize,
    /// Sliding-window account recovery request limit per normalized identifier per window.
    pub max_recovery_requests_per_identifier_per_hour: usize,
    /// Persistent SQLite sliding-window recovery email limit per resolved account email address.
    pub max_recovery_requests_per_email_per_window: usize,
    /// Sliding-window duration (minutes) for per-email recovery throttling.
    pub recovery_email_window_mins: u64,
    /// Sliding-window password reset confirmation limit per client IP per minute.
    pub max_recovery_confirms_per_ip_per_min: usize,
    /// Time-to-live (minutes) before an unused password reset token expires.
    pub password_reset_token_ttl_mins: u64,
}

impl Default for QuotaConfig {
    fn default() -> Self {
        Self {
            max_campaigns_per_gm: 10,
            max_sessions_per_campaign: 25,
            max_total_sessions_per_gm: 50,
            max_pending_join_requests_per_user: 10,
            max_registrations_per_ip_per_hour: 10,
            max_creates_per_user_per_hour: 20,
            max_directory_searches_per_user_per_min: 30,
            max_join_requests_per_user_per_hour: 20,
            max_logins_per_ip_per_min: 30,
            max_logins_per_username_per_min: 10,
            max_session_joins_per_user_per_min: 20,
            max_session_resumes_per_user_per_min: 30,
            auth_token_ttl_hours: 168,
            join_token_ttl_secs: 900,
            join_request_ttl_hours: 72,
            approval_grant_ttl_hours: 24,
            max_recovery_requests_per_ip_per_hour: 10,
            max_recovery_requests_per_identifier_per_hour: 3,
            max_recovery_requests_per_email_per_window: 3,
            recovery_email_window_mins: 60,
            max_recovery_confirms_per_ip_per_min: 15,
            password_reset_token_ttl_mins: 30,
        }
    }
}

/// Outbound email transport provider for offline GM join-request notifications (`[email]` in `config/storage.toml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EmailProviderKind {
    /// Zero-network SQLite `email_outbox` + structured log transport for local development and tests.
    #[default]
    LocalOutbox,
    /// Resend HTTP API (`POST https://api.resend.com/emails`).
    Resend,
    /// Twilio SendGrid HTTP API (`POST https://api.sendgrid.com/v3/mail/send`).
    SendGrid,
    /// Mailgun HTTP API (`POST {api_base_url}/messages`).
    Mailgun,
    /// Generic authenticated JSON webhook (`POST {api_base_url}`).
    Webhook,
}

/// Offline GM email notification configuration (`[email]` in `config/storage.toml`).
///
/// Secrets are never stored in TOML; `api_key_env` names the environment variable
/// (injected via GCP Secret Manager / Cloud Run) containing the provider API key.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EmailConfig {
    /// Whether external HTTP email delivery is enabled (`false` routes to `local_outbox`).
    pub enabled: bool,
    /// Configured outbound email provider (`local_outbox`, `resend`, `sendgrid`, `mailgun`, or `webhook`).
    pub provider: EmailProviderKind,
    /// Sender address shown on outbound emails.
    pub from_address: String,
    /// Optional custom API endpoint URL (required for `mailgun` and `webhook`).
    pub api_base_url: Option<String>,
    /// Environment variable holding the provider API key (defaults to `"SATYA_EMAIL_API_KEY"`).
    pub api_key_env: String,
    /// Public base URL of the Satya web app included in offline GM notification links.
    pub public_app_url: String,
}

impl Default for EmailConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: EmailProviderKind::LocalOutbox,
            from_address: "noreply@satya.local".to_string(),
            api_base_url: None,
            api_key_env: "SATYA_EMAIL_API_KEY".to_string(),
            public_app_url: "http://127.0.0.1:3000".to_string(),
        }
    }
}

/// Configuration for the Python LangGraph + Ollama / BYOK AI Game Master service (`[ai_gm]` in `config/ai.toml`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AiGmConfig {
    /// Whether AI Game Master dispatch is enabled.
    pub enabled: bool,
    /// HTTP base URL of the Python LangGraph FastAPI service (e.g. `"http://127.0.0.1:8090"`).
    pub service_url: String,
    /// Shared bearer secret authenticating requests between `satya-signaling` and the Python AI GM service.
    pub service_token: String,
    /// Optional explicit dev/test opt-in allowing the legacy fallback dev service token when `service_token` and env vars are unset.
    pub allow_dev_service_token_fallback: Option<bool>,
    /// Default LLM provider (`"ollama"`, `"google_genai"`, `"openai"`, or `"anthropic"`).
    pub default_provider: String,
    /// Base URL for local Ollama inference (`"http://127.0.0.1:11434"`).
    pub ollama_base_url: String,
    /// Default reasoning and tool-calling model ID (e.g. `"gemma4:12b"` or `"qwen2.5:14b"`).
    pub reasoning_model: String,
    /// Default multimodal vision model ID for tactical map inspection (e.g. `"gemma4:12b"` or `"llama3.2-vision"`).
    pub vision_model: String,
    /// Default persona profile ID (e.g. `"harsh-reality-arbiter"`).
    pub persona_id: String,
    /// Active campaign setting pack (`"awakened"` default, or `"space_opera"` legacy setting).
    pub campaign_pack: String,
    /// Default sampling temperature (`0.35`).
    pub temperature: f32,
    /// TCP connection timeout in milliseconds when connecting to the FastAPI AI GM service (`3000` ms by default).
    pub connect_timeout_ms: u64,
    /// Maximum time in seconds to wait for an AI GM LangGraph turn to finish before timing out (`180` seconds by default).
    pub request_timeout_secs: u64,
    /// When `true` (configured in `config/ai.toml` for end-to-end runtime), `satya-signaling` fails fast
    /// if the Python FastAPI service at `service_url` is unreachable. When `false` (`Default::default()` used by
    /// unit/integration tests), falls back to deterministic in-process replies when `service_url` is offline.
    pub fail_fast_when_offline: bool,
    /// Optional allowlist of trusted non-loopback AI Player `service_url` origins (`http://` / `https://`).
    /// When empty, only loopback (`127.0.0.1`, `localhost`, `[::1]`) URLs are allowed.
    pub allowed_ai_player_service_urls: Vec<String>,
    /// Optional allowlist of trusted non-loopback custom provider `base_url` origins.
    pub allowed_provider_base_urls: Vec<String>,
    /// Optional Gemini reasoning depth hint (`"low" | "medium" | "high" | "xhigh"`).
    pub thinking_level: String,
    /// Ollama context window size (`num_ctx`, default `131072`).
    pub num_ctx: u32,
    /// Maximum generated tokens (`num_predict`, default `2048`).
    pub num_predict: u32,
    /// Whether hidden chain-of-thought reasoning tokens are enabled on local Ollama turns.
    pub reasoning: bool,
    /// Whether specialized AI GM tool packs are loaded lazily per turn (`true` by default).
    pub lazy_tool_loading: bool,
    /// Whether Layer 2/3 dynamic Arc/Theater dossiers and Push-RAG digests are injected (`true` by default).
    pub proactive_lore_push_rag: bool,
    /// Managed Ollama parallel request slots (`OLLAMA_NUM_PARALLEL`).
    pub ollama_num_parallel: u32,
    /// Managed Ollama max loaded models (`OLLAMA_MAX_LOADED_MODELS`).
    pub ollama_max_loaded_models: u32,
    /// Managed Ollama flash attention toggle (`OLLAMA_FLASH_ATTENTION`).
    pub ollama_flash_attention: u32,
    /// Managed Ollama KV cache quantization (`OLLAMA_KV_CACHE_TYPE`).
    pub ollama_kv_cache_type: String,
    /// Managed Ollama model keep-alive duration (`OLLAMA_KEEP_ALIVE`).
    pub ollama_keep_alive: String,
    /// Logging verbosity for `satya_ml.ai_gm` (`"debug" | "info" | "warning" | "error"`).
    pub log_level: String,
}

/// Top-level wrapper for `config/ai.toml` containing `[ai_gm]`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiConfigFile {
    /// Python LangGraph AI Game Master service configuration (`[ai_gm]`).
    #[serde(default)]
    pub ai_gm: AiGmConfig,
}

impl AiGmConfig {
    /// Loads and parses an [`AiGmConfig`] from `config/ai.toml` (supporting either a `[ai_gm]` table or top-level keys).
    pub fn load_from_file(path: impl AsRef<Path>) -> anyhow::Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let raw_table: toml::Value = toml::from_str(&content)?;
        if raw_table.get("ai_gm").is_some() {
            let wrapper: AiConfigFile = toml::from_str(&content)?;
            Ok(wrapper.ai_gm)
        } else {
            let cfg: AiGmConfig = toml::from_str(&content)?;
            Ok(cfg)
        }
    }
}

impl Default for AiGmConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            service_url: "http://127.0.0.1:8090".to_string(),
            service_token: String::new(),
            allow_dev_service_token_fallback: None,
            default_provider: "ollama".to_string(),
            ollama_base_url: "http://127.0.0.1:11434".to_string(),
            reasoning_model: "gemma4:12b".to_string(),
            vision_model: "gemma4:12b".to_string(),
            persona_id: "harsh-reality-arbiter".to_string(),
            campaign_pack: "awakened".to_string(),
            temperature: 0.35,
            connect_timeout_ms: 3000,
            request_timeout_secs: 180,
            fail_fast_when_offline: false,
            allowed_ai_player_service_urls: Vec::new(),
            allowed_provider_base_urls: Vec::new(),
            thinking_level: "medium".to_string(),
            num_ctx: 131_072,
            num_predict: 2_048,
            reasoning: false,
            lazy_tool_loading: true,
            proactive_lore_push_rag: true,
            ollama_num_parallel: 1,
            ollama_max_loaded_models: 1,
            ollama_flash_attention: 1,
            ollama_kv_cache_type: "q8_0".to_string(),
            ollama_keep_alive: "30m".to_string(),
            log_level: "info".to_string(),
        }
    }
}

/// Static media / documentation illustration hosting configuration (`[media]` in `config/storage.toml`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MediaAssetsConfig {
    /// Optional public HTTP/HTTPS base URL serving `docs/assets/` (e.g.
    /// `"https://storage.googleapis.com/<project>-satya-media/docs-assets"` or
    /// `"https://media.yourdomain.com/docs-assets"`). When `None`, `/docs-assets/*`
    /// serves directly from local disk.
    pub docs_assets_base_url: Option<String>,
    /// Optional Google Cloud Storage bucket name hosting `docs/assets/` (used by sync CLI
    /// and auto-derives `docs_assets_base_url` when `docs_assets_base_url` is unset).
    pub gcs_bucket: Option<String>,
    /// Object prefix inside `gcs_bucket` (defaults to `"docs-assets"`).
    pub gcs_prefix: String,
    /// When `true` (local dev default), serve a matching local file from `docs/assets/`
    /// before redirecting to `docs_assets_base_url`. Set `false` in cloud containers.
    pub prefer_local: bool,
}

impl Default for MediaAssetsConfig {
    fn default() -> Self {
        Self {
            docs_assets_base_url: None,
            gcs_bucket: None,
            gcs_prefix: "docs-assets".to_string(),
            prefer_local: true,
        }
    }
}

/// Normalizes and validates an optional public HTTP/HTTPS base URL for `docs/assets/`.
///
/// Rejects empty strings, whitespace, control characters, query/fragment delimiters,
/// and non-HTTP(S) schemes; strips trailing slashes.
#[must_use]
pub fn normalize_docs_assets_base_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.contains(['?', '#']) || parse_http_origin(trimmed).is_err() {
        return None;
    }
    Some(trimmed.to_string())
}

fn normalize_media_bucket_name(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return None;
    }
    Some(trimmed.to_string())
}

/// Root storage and persistence configuration loaded from `config/storage.toml` (and companion `config/ai.toml`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageConfig {
    /// Persistent SQLx user authentication and bootstrap administrator configuration (`[auth]`).
    #[serde(default)]
    pub auth: AuthConfig,
    /// Per-user anti-bot resource quotas and sliding-window rate limits (`[quotas]`).
    #[serde(default)]
    pub quotas: QuotaConfig,
    /// Outbound email configuration for offline GM join-request alerts (`[email]`).
    #[serde(default)]
    pub email: EmailConfig,
    /// Static documentation & campaign media hosting configuration (`[media]`).
    #[serde(default)]
    pub media: MediaAssetsConfig,
    /// Python LangGraph AI Game Master service configuration (loaded from `config/ai.toml` or `[ai_gm]`).
    #[serde(default)]
    pub ai_gm: AiGmConfig,
    /// Apache Iggy broker configuration (`[iggy]`).
    #[serde(default)]
    pub iggy: IggyConfig,
    /// Micro-batching threshold configuration (`[batching]`).
    #[serde(default)]
    pub batching: BatchingConfig,
    /// Map of topic name to its [`TopicStorageConfig`] (`[topics.*]`).
    pub topics: HashMap<String, TopicStorageConfig>,
}

#[derive(Debug, Clone, Copy)]
struct TopicSpec {
    name: &'static str,
    topic_id: u32,
    partitions: u32,
}

const TOPIC_SPECS: &[TopicSpec] = &[
    TopicSpec {
        name: topics::SCHEMA_REGISTRY,
        topic_id: 1,
        partitions: 1,
    },
    TopicSpec {
        name: topics::SESSION_LIFECYCLE,
        topic_id: 2,
        partitions: 2,
    },
    TopicSpec {
        name: topics::WEBRTC_TELEMETRY,
        topic_id: 3,
        partitions: 2,
    },
    TopicSpec {
        name: topics::CHAT_MESSAGE,
        topic_id: 4,
        partitions: 4,
    },
    TopicSpec {
        name: topics::INTERACTION_DYNAMICS,
        topic_id: 5,
        partitions: 4,
    },
    TopicSpec {
        name: topics::TTRPG_MECHANICS,
        topic_id: 6,
        partitions: 2,
    },
    TopicSpec {
        name: topics::TABLETOP_CANVAS,
        topic_id: 7,
        partitions: 2,
    },
    TopicSpec {
        name: topics::AI_GM_TRAJECTORY,
        topic_id: 8,
        partitions: 2,
    },
    TopicSpec {
        name: topics::SYSTEM_LOGS,
        topic_id: 9,
        partitions: 4,
    },
    TopicSpec {
        name: topics::CHARACTER_SHEETS,
        topic_id: 10,
        partitions: 2,
    },
    TopicSpec {
        name: topics::SAVED_MAPS,
        topic_id: 11,
        partitions: 2,
    },
    TopicSpec {
        name: topics::CAMPAIGN_DIRECTORY,
        topic_id: 12,
        partitions: 2,
    },
    TopicSpec {
        name: topics::SESSION_ACCESS,
        topic_id: 13,
        partitions: 2,
    },
    TopicSpec {
        name: topics::ACCOUNT_SECURITY,
        topic_id: 14,
        partitions: 2,
    },
];

/// Returns the default relative local WAL directory path for `topic`.
#[must_use]
pub fn default_local_topic_path(topic: &str) -> String {
    format!("data/topics/{topic}")
}

impl Default for StorageConfig {
    fn default() -> Self {
        let mut topic_map = HashMap::new();
        for spec in TOPIC_SPECS {
            topic_map.insert(
                spec.name.to_string(),
                TopicStorageConfig {
                    topic_id: spec.topic_id,
                    partitions: spec.partitions,
                    storage_backend: StorageBackendKind::Local,
                    local_path: default_local_topic_path(spec.name),
                    s3_bucket: Some("satya-analytics-lake".to_string()),
                    s3_region: Some("us-east-1".to_string()),
                    s3_endpoint: None,
                    s3_prefix: Some(format!("raw/{}", spec.name)),
                    gcs_bucket: Some("satya-analytics-lake".to_string()),
                    gcs_prefix: Some(format!("raw/{}", spec.name)),
                },
            );
        }
        Self {
            auth: AuthConfig::default(),
            quotas: QuotaConfig::default(),
            email: EmailConfig::default(),
            media: MediaAssetsConfig::default(),
            ai_gm: AiGmConfig::default(),
            iggy: IggyConfig::default(),
            batching: BatchingConfig::default(),
            topics: topic_map,
        }
    }
}

/// Applies optional environment-style overrides (`SATYA_STORAGE_BACKEND` / `SATYA_GCS_BUCKET`)
/// to every configured topic in `cfg`.
pub fn apply_storage_backend_overrides(
    cfg: &mut StorageConfig,
    backend_override: Option<&str>,
    gcs_bucket_override: Option<&str>,
) {
    let backend_kind = backend_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|s| match s.to_ascii_lowercase().as_str() {
            "local" => Some(StorageBackendKind::Local),
            "s3" => Some(StorageBackendKind::S3),
            "gcs" | "gcp" => Some(StorageBackendKind::Gcs),
            _ => None,
        });
    let clean_gcs_bucket = gcs_bucket_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    for (topic_name, topic) in &mut cfg.topics {
        if let Some(kind) = backend_kind {
            topic.storage_backend = kind;
        }
        if let Some(ref bucket) = clean_gcs_bucket {
            topic.gcs_bucket = Some(bucket.clone());
        }
        if topic.storage_backend == StorageBackendKind::Gcs && topic.gcs_prefix.is_none() {
            topic.gcs_prefix = topic
                .s3_prefix
                .clone()
                .or_else(|| Some(format!("raw/{topic_name}")));
        }
    }
}

/// Applies optional environment-style overrides (`SATYA_DOCS_ASSETS_BASE_URL` / `SATYA_MEDIA_BUCKET`)
/// and normalizes `[media]` fields on `cfg`.
pub fn apply_media_assets_overrides(
    cfg: &mut StorageConfig,
    base_url_override: Option<&str>,
    media_bucket_override: Option<&str>,
) {
    cfg.media.docs_assets_base_url = cfg
        .media
        .docs_assets_base_url
        .as_deref()
        .and_then(normalize_docs_assets_base_url);
    cfg.media.gcs_bucket = cfg
        .media
        .gcs_bucket
        .as_deref()
        .and_then(normalize_media_bucket_name);
    cfg.media.gcs_prefix = cfg.media.gcs_prefix.trim().trim_matches('/').to_string();

    if let Some(bucket) = media_bucket_override.and_then(normalize_media_bucket_name) {
        cfg.media.gcs_bucket = Some(bucket);
    }
    if let Some(raw_base) = base_url_override.map(str::trim).filter(|s| !s.is_empty())
        && let Some(norm) = normalize_docs_assets_base_url(raw_base)
    {
        cfg.media.docs_assets_base_url = Some(norm);
    }
}

impl StorageConfig {
    /// Resolves the active public base URL for `/docs-assets/` (if cloud media hosting is configured).
    ///
    /// Returns `None` when neither `media.docs_assets_base_url` nor `media.gcs_bucket` is configured,
    /// keeping local development 100% offline.
    #[must_use]
    pub fn resolved_docs_assets_base_url(&self) -> Option<String> {
        if let Some(url) = self
            .media
            .docs_assets_base_url
            .as_deref()
            .and_then(normalize_docs_assets_base_url)
        {
            return Some(url);
        }
        let bucket = self
            .media
            .gcs_bucket
            .as_deref()
            .and_then(normalize_media_bucket_name)?;
        let prefix = self.media.gcs_prefix.trim().trim_matches('/');
        if prefix.is_empty() {
            Some(format!("https://storage.googleapis.com/{bucket}"))
        } else {
            Some(format!("https://storage.googleapis.com/{bucket}/{prefix}"))
        }
    }

    /// Loads and parses a [`StorageConfig`] from `config/storage.toml`.
    /// If `[ai_gm]` is not present inline in `storage.toml` and a sibling `ai.toml` file exists
    /// in the same directory, `ai_gm` is automatically loaded from that `ai.toml` file.
    pub fn load_from_file(path: impl AsRef<Path>) -> anyhow::Result<Self> {
        let path_ref = path.as_ref();
        let content = std::fs::read_to_string(path_ref)?;
        let raw_table: toml::Value = toml::from_str(&content)?;
        let has_inline_ai_gm = raw_table.get("ai_gm").is_some();
        let mut cfg: StorageConfig = toml::from_str(&content)?;

        if !has_inline_ai_gm && let Some(parent) = path_ref.parent() {
            let sibling_ai_path = parent.join("ai.toml");
            if sibling_ai_path.exists() {
                cfg.ai_gm = AiGmConfig::load_from_file(&sibling_ai_path)?;
            }
        }
        for (name, def) in StorageConfig::default().topics {
            cfg.topics.entry(name).or_insert(def);
        }
        let env_backend = std::env::var("SATYA_STORAGE_BACKEND").ok();
        let env_gcs_bucket = std::env::var("SATYA_GCS_BUCKET").ok();
        apply_storage_backend_overrides(
            &mut cfg,
            env_backend.as_deref(),
            env_gcs_bucket.as_deref(),
        );
        let env_docs_base_url = std::env::var("SATYA_DOCS_ASSETS_BASE_URL").ok();
        let env_media_bucket = std::env::var("SATYA_MEDIA_BUCKET").ok();
        apply_media_assets_overrides(
            &mut cfg,
            env_docs_base_url.as_deref(),
            env_media_bucket.as_deref(),
        );
        Ok(cfg)
    }
}

/// Formats the human-readable destination path or URI (`local`, `s3://`, or `gs://`) for `topic_name`.
#[must_use]
pub fn format_topic_destination_uri(topic_name: &str, cfg: &TopicStorageConfig) -> String {
    match cfg.storage_backend {
        StorageBackendKind::Local => cfg.local_path.clone(),
        StorageBackendKind::S3 => format!(
            "s3://{}/{}",
            cfg.s3_bucket.as_deref().unwrap_or("satya-analytics-lake"),
            cfg.s3_prefix.as_deref().unwrap_or(topic_name)
        ),
        StorageBackendKind::Gcs => format!(
            "gs://{}/{}",
            cfg.gcs_bucket
                .as_deref()
                .or(cfg.s3_bucket.as_deref())
                .unwrap_or("satya-analytics-lake"),
            cfg.gcs_prefix
                .as_deref()
                .or(cfg.s3_prefix.as_deref())
                .unwrap_or(topic_name)
        ),
    }
}

fn default_local_satya_subdir(env_override: &str, subdir: &str) -> PathBuf {
    if let Ok(custom) = std::env::var(env_override)
        && !custom.trim().is_empty()
    {
        return PathBuf::from(custom);
    }
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join("Satya").join(subdir)
}

/// Resolves the default local character sheet folder (`~/Satya/characters`, or `USERPROFILE/Satya/characters` on Windows).
#[must_use]
pub fn default_local_satya_characters_dir() -> PathBuf {
    default_local_satya_subdir("SATYA_LOCAL_CHARACTERS_DIR", "characters")
}

/// Resolves the default local saved battlemaps folder (`~/Satya/maps`, or `USERPROFILE/Satya/maps` on Windows).
#[must_use]
pub fn default_local_satya_maps_dir() -> PathBuf {
    default_local_satya_subdir("SATYA_LOCAL_MAPS_DIR", "maps")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use uuid::Uuid;

    #[test]
    fn test_load_storage_toml_and_companion_ai_toml() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let workspace_root = manifest_dir.parent().unwrap().parent().unwrap();
        let storage_toml_path = workspace_root.join("config").join("storage.toml");
        let ai_toml_path = workspace_root.join("config").join("ai.toml");

        let ai_cfg = AiGmConfig::load_from_file(&ai_toml_path).unwrap();
        assert!(ai_cfg.enabled);
        assert_eq!(ai_cfg.default_provider, "ollama");
        assert_eq!(ai_cfg.reasoning_model, "gemma4:12b");
        assert_eq!(ai_cfg.connect_timeout_ms, 3000);
        assert_eq!(ai_cfg.request_timeout_secs, 180);
        assert!(ai_cfg.fail_fast_when_offline);

        let storage_cfg = StorageConfig::load_from_file(&storage_toml_path).unwrap();
        assert_eq!(storage_cfg.topics.len(), 14);
        assert!(storage_cfg.topics.contains_key(topics::SAVED_MAPS));
        assert!(storage_cfg.topics.contains_key(topics::CAMPAIGN_DIRECTORY));
        assert!(storage_cfg.topics.contains_key(topics::SESSION_ACCESS));
        assert!(storage_cfg.topics.contains_key(topics::ACCOUNT_SECURITY));
        assert_eq!(storage_cfg.quotas.max_campaigns_per_gm, 10);
        assert_eq!(
            storage_cfg
                .quotas
                .max_recovery_requests_per_email_per_window,
            3
        );
        assert_eq!(storage_cfg.quotas.recovery_email_window_mins, 60);
        assert!(!storage_cfg.email.enabled);
        assert_eq!(storage_cfg.ai_gm.reasoning_model, "gemma4:12b");
        assert_eq!(storage_cfg.ai_gm.request_timeout_secs, 180);
        assert!(storage_cfg.ai_gm.fail_fast_when_offline);
    }

    #[test]
    fn test_ai_gm_config_omits_ollama_base_url_for_byok() {
        let temp_path = std::env::temp_dir().join(format!("satya_ai_byok_{}.toml", Uuid::new_v4()));
        std::fs::write(
            &temp_path,
            r#"[ai_gm]
default_provider = "google_genai"
reasoning_model = "gemini-4-hydrogen"
vision_model = "gemini-4-hydrogen"
thinking_level = "medium"
"#,
        )
        .unwrap();

        let cfg = AiGmConfig::load_from_file(&temp_path).unwrap();
        let _ = std::fs::remove_file(&temp_path);

        assert_eq!(cfg.default_provider, "google_genai");
        assert_eq!(cfg.reasoning_model, "gemini-4-hydrogen");
        assert_eq!(cfg.vision_model, "gemini-4-hydrogen");
        assert_eq!(cfg.ollama_base_url, AiGmConfig::default().ollama_base_url);
        assert!(cfg.enabled);
        assert_eq!(cfg.service_url, "http://127.0.0.1:8090");
        assert_eq!(cfg.persona_id, "harsh-reality-arbiter");
        assert_eq!(cfg.campaign_pack, "awakened");
        assert_eq!(cfg.connect_timeout_ms, 3000);
        assert_eq!(cfg.request_timeout_secs, 180);
    }

    #[test]
    fn gcs_backend_config_overrides_and_gcp_toml_parse_cleanly() {
        let mut cfg = StorageConfig::default();
        apply_storage_backend_overrides(&mut cfg, Some("gcs"), Some("my-satya-gcs-lake"));
        assert_eq!(cfg.topics.len(), 14);
        assert!(
            cfg.topics
                .values()
                .all(|t| t.storage_backend == StorageBackendKind::Gcs
                    && t.gcs_bucket.as_deref() == Some("my-satya-gcs-lake"))
        );
        for (topic_name, topic_cfg) in &cfg.topics {
            let uri = format_topic_destination_uri(topic_name, topic_cfg);
            assert_eq!(uri, format!("gs://my-satya-gcs-lake/raw/{topic_name}"));
        }

        let gcp_toml = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../deploy/gcp/storage.gcp.toml");
        let loaded = StorageConfig::load_from_file(&gcp_toml)
            .expect("deploy/gcp/storage.gcp.toml must parse cleanly");
        assert_eq!(loaded.auth.seed_demo_accounts, Some(false));
        assert_eq!(loaded.topics.len(), 14);
        assert!(
            loaded
                .topics
                .values()
                .all(|t| t.storage_backend == StorageBackendKind::Gcs)
        );
        assert!(!loaded.media.prefer_local);
        assert!(loaded.resolved_docs_assets_base_url().is_some());
    }

    #[test]
    fn media_assets_config_defaults_and_overrides() {
        let def = StorageConfig::default();
        assert!(def.media.prefer_local);
        assert_eq!(def.resolved_docs_assets_base_url(), None);

        let mut cfg = StorageConfig::default();
        apply_media_assets_overrides(&mut cfg, None, Some("satya-media-prod"));
        assert_eq!(
            cfg.resolved_docs_assets_base_url().as_deref(),
            Some("https://storage.googleapis.com/satya-media-prod/docs-assets")
        );

        apply_media_assets_overrides(
            &mut cfg,
            Some("https://media.satya.example/docs-assets/"),
            Some("satya-media-prod"),
        );
        assert_eq!(
            cfg.resolved_docs_assets_base_url().as_deref(),
            Some("https://media.satya.example/docs-assets")
        );

        assert_eq!(normalize_docs_assets_base_url("javascript:alert(1)"), None);
        assert_eq!(normalize_docs_assets_base_url("file:///etc/passwd"), None);
        assert_eq!(normalize_docs_assets_base_url("   "), None);
        assert_eq!(
            normalize_docs_assets_base_url("https://cdn.example.com/a?x=1"),
            None
        );
    }
}
