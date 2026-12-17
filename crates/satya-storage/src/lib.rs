//! Durable Apache Iggy stream WAL and offset-tracked Apache Avro Object Container
//! micro-batch storage engine (supporting per-topic Local FS, Amazon S3, and Google Cloud Storage sinks).

use apache_avro::{Codec, Writer, from_avro_datum, to_avro_datum};
use bytes::Bytes;
use object_store::aws::AmazonS3Builder;
use object_store::gcp::GoogleCloudStorageBuilder;
use object_store::local::LocalFileSystem;
use object_store::path::Path as ObjectPath;
use object_store::{ObjectStore, PutPayload};
use satya_schema::{
    AccountSecurityEvent, AiGmTrajectoryEvent, CampaignDirectoryEvent, CharacterSheetEvent,
    ChatMessageEvent, GdprSubjectMatchKind, InteractionDynamicsEvent, SavedMapEvent, SchemaRegistry,
    SchemaRegistryEvent, SessionAccessEvent, SessionLifecycleEvent, SessionLogEvent,
    TabletopCanvasEvent, TtrpgMechanicsEvent, WIRE_HEADER_LEN, WebRtcTelemetryEvent,
    WireFrameHeader, ensure_avro_allocation_limit, subjects, topics,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::net::TcpStream;
use tokio::sync::RwLock;
use tracing::{info, warn};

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
#[derive(Clone, Serialize, Deserialize)]
pub struct IggyConfig {
    /// Whether Apache Iggy stream publishing is enabled.
    pub enabled: bool,
    /// Broker connection mode (`embedded` or `external`).
    #[serde(default)]
    pub mode: IggyBrokerMode,
    /// TCP socket address of the external Apache Iggy server.
    pub address: String,
    /// Username for authenticating with an external Apache Iggy server (falls back to `SATYA_IGGY_USERNAME`).
    #[serde(default)]
    pub username: String,
    /// Password for authenticating with an external Apache Iggy server (falls back to `SATYA_IGGY_PASSWORD`).
    #[serde(default)]
    pub password: String,
    /// Top-level Apache Iggy stream name (e.g. `"satya"`).
    pub stream: String,
    /// Whether to fall back automatically to [`IggyBrokerMode::Embedded`] if the external server is offline.
    pub fallback_if_offline: bool,
}

impl std::fmt::Debug for IggyConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IggyConfig")
            .field("enabled", &self.enabled)
            .field("mode", &self.mode)
            .field("address", &self.address)
            .field("username", &self.username)
            .field("password", &"[REDACTED]")
            .field("stream", &self.stream)
            .field("fallback_if_offline", &self.fallback_if_offline)
            .finish()
    }
}

impl Default for IggyConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            mode: IggyBrokerMode::Embedded,
            address: "127.0.0.1:8090".to_string(),
            username: String::new(),
            password: String::new(),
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
    /// Explicit opt-in permitting plain `http://` S3-compatible endpoints (`false` by default).
    #[serde(default)]
    pub s3_allow_http: bool,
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
#[derive(Clone, Serialize, Deserialize)]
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
}

impl std::fmt::Debug for AiGmConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AiGmConfig")
            .field("enabled", &self.enabled)
            .field("service_url", &self.service_url)
            .field("service_token", &"[REDACTED]")
            .field("allow_dev_service_token_fallback", &self.allow_dev_service_token_fallback)
            .field("default_provider", &self.default_provider)
            .field("ollama_base_url", &self.ollama_base_url)
            .field("reasoning_model", &self.reasoning_model)
            .field("vision_model", &self.vision_model)
            .field("persona_id", &self.persona_id)
            .field("campaign_pack", &self.campaign_pack)
            .field("temperature", &self.temperature)
            .field("connect_timeout_ms", &self.connect_timeout_ms)
            .field("request_timeout_secs", &self.request_timeout_secs)
            .field("fail_fast_when_offline", &self.fail_fast_when_offline)
            .finish()
    }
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
        }
    }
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

impl Default for StorageConfig {
    fn default() -> Self {
        let mut topic_map = HashMap::new();
        let defaults = [
            (topics::SCHEMA_REGISTRY, 1, 1),
            (topics::SESSION_LIFECYCLE, 2, 2),
            (topics::WEBRTC_TELEMETRY, 3, 2),
            (topics::CHAT_MESSAGE, 4, 4),
            (topics::INTERACTION_DYNAMICS, 5, 4),
            (topics::TTRPG_MECHANICS, 6, 2),
            (topics::TABLETOP_CANVAS, 7, 2),
            (topics::AI_GM_TRAJECTORY, 8, 2),
            (topics::SYSTEM_LOGS, 9, 4),
            (topics::CHARACTER_SHEETS, 10, 2),
            (topics::SAVED_MAPS, 11, 2),
            (topics::CAMPAIGN_DIRECTORY, 12, 2),
            (topics::SESSION_ACCESS, 13, 2),
            (topics::ACCOUNT_SECURITY, 14, 2),
        ];
        for (name, id, parts) in defaults {
            topic_map.insert(
                name.to_string(),
                TopicStorageConfig {
                    topic_id: id,
                    partitions: parts,
                    storage_backend: StorageBackendKind::Local,
                    local_path: format!("data/topics/{name}"),
                    s3_bucket: Some("satya-analytics-lake".to_string()),
                    s3_region: Some("us-east-1".to_string()),
                    s3_endpoint: None,
                    s3_allow_http: false,
                    s3_prefix: Some(format!("raw/{name}")),
                    gcs_bucket: Some("satya-analytics-lake".to_string()),
                    gcs_prefix: Some(format!("raw/{name}")),
                },
            );
        }
        Self {
            auth: AuthConfig::default(),
            quotas: QuotaConfig::default(),
            email: EmailConfig::default(),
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

impl StorageConfig {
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
        apply_storage_backend_overrides(&mut cfg, env_backend.as_deref(), env_gcs_bucket.as_deref());
        Ok(cfg)
    }
}

/// Summary statistics for a single topic displayed in the UI inspector and metrics API.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopicMetricsSnapshot {
    /// Apache Iggy topic name.
    pub topic: String,
    /// Numeric topic identifier.
    pub topic_id: u32,
    /// Configured storage sink backend (`local` or `s3`).
    pub storage_backend: StorageBackendKind,
    /// Target filesystem path or `s3://` destination URI.
    pub destination_uri: String,
    /// Total number of messages ingested into this topic since server startup.
    pub total_messages_ingested: u64,
    /// Number of messages currently buffered in memory awaiting `.avro` batch flush.
    pub buffered_messages: usize,
    /// Total number of `.avro` Object Container files flushed for this topic.
    pub flushed_batches_count: u64,
    /// Highest Apache Iggy offset flushed to an `.avro` batch file, if any.
    pub last_flushed_offset: Option<u64>,
    /// Active Avro schema version number for this topic.
    pub active_schema_version: u16,
    /// Hex-encoded 64-bit `CRC-64-AVRO` fingerprint of the active schema.
    pub active_schema_fingerprint_hex: String,
    /// Whether the Apache Iggy stream broker is currently online.
    pub iggy_connected: bool,
    /// Active broker mode (`embedded` or `external`).
    pub iggy_mode: IggyBrokerMode,
}

#[derive(Debug, Clone)]
struct BufferedIggyMessage {
    offset: u64,
    partition_id: u32,
    header: WireFrameHeader,
    framed_payload: Vec<u8>,
}

struct TopicPartitionState {
    next_offset: u64,
    last_flushed_offset: Option<u64>,
    flushed_batches_count: u64,
    buffer: Vec<BufferedIggyMessage>,
}

/// Manages Apache Iggy stream publishing, wire-level schema headers, and offset-tracked
/// Avro Object Container micro-batching to Local FS or S3 per topic.
pub struct EventLogRouter {
    config: StorageConfig,
    base_dir: PathBuf,
    registry: Arc<SchemaRegistry>,
    iggy_online: RwLock<bool>,
    iggy_mode: RwLock<IggyBrokerMode>,
    topic_states: RwLock<HashMap<String, TopicPartitionState>>,
}

const MAX_WAL_SEGMENT_BYTES: u64 = 32 * 1024 * 1024;

fn validate_relative_storage_path<'a>(raw: &'a str, label: &str) -> anyhow::Result<&'a Path> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains('\\') || trimmed.contains('\0') {
        anyhow::bail!("Unsafe storage path for {label}: {raw:?}");
    }
    let p = Path::new(trimmed);
    for comp in p.components() {
        if !matches!(comp, std::path::Component::Normal(_)) {
            anyhow::bail!("Path traversal or root component forbidden in {label}: {raw:?}");
        }
    }
    Ok(p)
}

fn resolve_safe_local_topic_path(base_dir: &Path, raw_local_path: &str) -> anyhow::Result<PathBuf> {
    let trimmed = raw_local_path.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        anyhow::bail!("Unsafe storage path for topic_cfg.local_path: {raw_local_path:?}");
    }
    let p = Path::new(trimmed);
    for comp in p.components() {
        if matches!(comp, std::path::Component::ParentDir) {
            anyhow::bail!(
                "Path traversal ('..') forbidden in topic_cfg.local_path: {raw_local_path:?}"
            );
        }
    }
    if p.is_absolute() {
        Ok(p.to_path_buf())
    } else {
        Ok(base_dir.join(p))
    }
}

impl EventLogRouter {
    /// Initializes a new [`EventLogRouter`], connects to or starts the Apache Iggy broker,
    /// and bootstraps the `schema-registry` topic with all built-in schemas.
    pub async fn new(mut config: StorageConfig, base_dir: impl Into<PathBuf>) -> anyhow::Result<Self> {
        ensure_avro_allocation_limit();
        let base_dir = base_dir.into();
        let registry = Arc::new(SchemaRegistry::new_with_builtin_schemas()?);

        if config.iggy.username.trim().is_empty()
            && let Ok(env_user) = std::env::var("SATYA_IGGY_USERNAME")
            && !env_user.trim().is_empty()
        {
            config.iggy.username = env_user.trim().to_string();
        }
        if config.iggy.password.trim().is_empty()
            && let Ok(env_pass) = std::env::var("SATYA_IGGY_PASSWORD")
            && !env_pass.trim().is_empty()
        {
            config.iggy.password = env_pass.trim().to_string();
        }

        let (iggy_online, active_mode) = if !config.iggy.enabled {
            (false, config.iggy.mode)
        } else {
            match config.iggy.mode {
                IggyBrokerMode::Embedded => {
                    info!(
                        "Apache Iggy embedded local stream broker initialized for stream '{}' (WAL: data/iggy_streams/{})",
                        config.iggy.stream, config.iggy.stream
                    );
                    (true, IggyBrokerMode::Embedded)
                }
                IggyBrokerMode::External => {
                    match tokio::time::timeout(
                        std::time::Duration::from_millis(250),
                        TcpStream::connect(&config.iggy.address),
                    )
                    .await
                    {
                        Ok(Ok(_stream)) => {
                            info!(
                                "Connected to external Apache Iggy server at {} (stream '{}')",
                                config.iggy.address, config.iggy.stream
                            );
                            (true, IggyBrokerMode::External)
                        }
                        _ => {
                            if config.iggy.fallback_if_offline {
                                warn!(
                                    "External Apache Iggy server at {} is unreachable; falling back to embedded local stream broker for '{}'",
                                    config.iggy.address, config.iggy.stream
                                );
                                (true, IggyBrokerMode::Embedded)
                            } else {
                                anyhow::bail!(
                                    "Apache Iggy server at {} is unreachable and fallback_if_offline=false",
                                    config.iggy.address
                                );
                            }
                        }
                    }
                }
            }
        };

        let mut states = HashMap::new();
        for topic_name in config.topics.keys() {
            states.insert(
                topic_name.clone(),
                TopicPartitionState {
                    next_offset: 0,
                    last_flushed_offset: None,
                    flushed_batches_count: 0,
                    buffer: Vec::new(),
                },
            );
        }

        let router = Self {
            config,
            base_dir,
            registry,
            iggy_online: RwLock::new(iggy_online),
            iggy_mode: RwLock::new(active_mode),
            topic_states: RwLock::new(states),
        };

        // Log initial schema registrations to the `schema-registry` topic
        router.bootstrap_schema_registry_topic().await?;

        Ok(router)
    }

    /// Returns a shared reference to the underlying [`SchemaRegistry`].
    pub fn registry(&self) -> &Arc<SchemaRegistry> {
        &self.registry
    }

    /// Returns a reference to the loaded [`StorageConfig`].
    pub fn config(&self) -> &StorageConfig {
        &self.config
    }

    async fn bootstrap_schema_registry_topic(&self) -> anyhow::Result<()> {
        for reg in self.registry.all_schemas() {
            let meta = self.registry.build_metadata(
                reg.schema_id as i64,
                subjects::SCHEMA_REGISTRY,
                1,
                "system-bootstrap",
                satya_schema::SessionMode::Ttrpg,
            )?;
            let ev = SchemaRegistryEvent {
                metadata: meta,
                schema_id: reg.schema_id as i32,
                subject: reg.subject.clone(),
                version: reg.version as i32,
                compatibility_mode: satya_schema::CompatibilityMode::Full,
                fingerprint_crc64_hex: reg.fingerprint_hex(),
                avro_schema_json: reg.raw_json.clone(),
                registered_by: None,
            };
            self.publish_event(topics::SCHEMA_REGISTRY, subjects::SCHEMA_REGISTRY, 1, &ev)
                .await?;
        }
        self.flush_topic(topics::SCHEMA_REGISTRY).await?;
        Ok(())
    }

    /// Encodes a domain event with its 15-byte wire header and appends it to the Apache Iggy topic log.
    /// Automatically flushes an Avro Object Container batch when `batch_max_messages` is reached.
    pub async fn publish_event<T: Serialize>(
        &self,
        topic: &str,
        subject: &str,
        schema_version: u16,
        event: &T,
    ) -> anyhow::Result<u64> {
        let framed_payload = self
            .registry
            .encode_framed(subject, schema_version, event)?;
        let header = WireFrameHeader::from_bytes(&framed_payload)?;

        // Also append to local Iggy WAL log file for immediate durability before batch flush
        self.append_iggy_wal(topic, &framed_payload).await?;

        let should_flush;
        let assigned_offset;
        {
            let mut guard = self.topic_states.write().await;
            let state = guard
                .entry(topic.to_string())
                .or_insert(TopicPartitionState {
                    next_offset: 0,
                    last_flushed_offset: None,
                    flushed_batches_count: 0,
                    buffer: Vec::new(),
                });
            assigned_offset = state.next_offset;
            state.next_offset += 1;
            state.buffer.push(BufferedIggyMessage {
                offset: assigned_offset,
                partition_id: 0,
                header,
                framed_payload,
            });
            should_flush = state.buffer.len() >= self.config.batching.batch_max_messages;
        }

        if should_flush {
            self.flush_topic(topic).await?;
        }

        Ok(assigned_offset)
    }

    async fn append_iggy_wal(&self, topic: &str, framed_payload: &[u8]) -> anyhow::Result<()> {
        let safe_stream = validate_relative_storage_path(&self.config.iggy.stream, "iggy.stream")?;
        let safe_topic = validate_relative_storage_path(topic, "topic")?;
        let wal_dir = self
            .base_dir
            .join("data")
            .join("iggy_streams")
            .join(safe_stream)
            .join(safe_topic);
        tokio::fs::create_dir_all(&wal_dir).await?;
        let wal_file = wal_dir.join("partition_0.iggylog");
        if let Ok(meta) = tokio::fs::metadata(&wal_file).await
            && meta.len().saturating_add(framed_payload.len() as u64) > MAX_WAL_SEGMENT_BYTES
        {
            let rotated = wal_dir.join("partition_0.iggylog.1");
            let _ = tokio::fs::rename(&wal_file, &rotated).await;
        }

        use tokio::io::AsyncWriteExt;
        let mut file = tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(wal_file)
            .await?;
        let len_prefix = (framed_payload.len() as u32).to_be_bytes();
        file.write_all(&len_prefix).await?;
        file.write_all(framed_payload).await?;
        Ok(())
    }

    /// Applies GDPR Art. 17 in-place anonymization via [`RegisteredSchema::anonymize_value_for_subject`]
    /// to a framed `[WireFrameHeader | Avro Datum]` record, returning the re-framed record.
    pub fn anonymize_framed_event_for_gdpr(
        &self,
        framed_bytes: &[u8],
        target_user_id: &str,
        tombstone_id: &str,
    ) -> anyhow::Result<(GdprSubjectMatchKind, Vec<u8>)> {
        ensure_avro_allocation_limit();
        let header = WireFrameHeader::from_bytes(framed_bytes)?;
        let reg = self.registry.get_by_id(header.schema_id)?;
        let mut cursor = Cursor::new(&framed_bytes[WIRE_HEADER_LEN..]);
        let mut value = from_avro_datum(&reg.avro_schema, &mut cursor, None)?;
        let match_kind =
            reg.anonymize_value_for_subject(&mut value, target_user_id, tombstone_id);
        let encoded = to_avro_datum(&reg.avro_schema, value)?;
        let mut out = Vec::with_capacity(WIRE_HEADER_LEN + encoded.len());
        out.extend_from_slice(&header.to_bytes());
        out.extend_from_slice(&encoded);
        Ok((match_kind, out))
    }

    /// Flushes all buffered messages for a topic into offset-tagged Avro Object Container files
    /// (`batch_{start_offset:010}_{end_offset:010}.avro`) on either Local FS or S3.
    pub async fn flush_topic(&self, topic: &str) -> anyhow::Result<Option<String>> {
        let messages = {
            let mut guard = self.topic_states.write().await;
            let Some(state) = guard.get_mut(topic) else {
                return Ok(None);
            };
            if state.buffer.is_empty() {
                return Ok(None);
            };
            std::mem::take(&mut state.buffer)
        };

        let start_offset = messages.first().unwrap().offset;
        let end_offset = messages.last().unwrap().offset;
        let first_hdr = messages.first().unwrap().header;
        let partition_id = messages.first().unwrap().partition_id;

        let reg_schema = self.registry.get_by_id(first_hdr.schema_id)?;

        // Build Avro Object Container File with custom Iggy offset & schema evolution metadata
        let mut writer = Writer::with_codec(&reg_schema.avro_schema, Vec::new(), Codec::Snappy);
        writer.add_user_metadata("satya.stream".to_string(), &self.config.iggy.stream)?;
        writer.add_user_metadata("satya.topic".to_string(), topic)?;
        writer.add_user_metadata("satya.partition_id".to_string(), partition_id.to_string())?;
        writer.add_user_metadata("satya.start_offset".to_string(), start_offset.to_string())?;
        writer.add_user_metadata("satya.end_offset".to_string(), end_offset.to_string())?;
        writer.add_user_metadata(
            "satya.schema_id".to_string(),
            reg_schema.schema_id.to_string(),
        )?;
        writer.add_user_metadata(
            "satya.schema_version".to_string(),
            reg_schema.version.to_string(),
        )?;
        writer.add_user_metadata(
            "satya.schema_fingerprint_crc64".to_string(),
            reg_schema.fingerprint_hex(),
        )?;

        for msg in &messages {
            let datum_slice = &msg.framed_payload[WIRE_HEADER_LEN..];
            let mut cursor = Cursor::new(datum_slice);
            let value = from_avro_datum(&reg_schema.avro_schema, &mut cursor, None)?;
            writer.append_value_ref(&value)?;
        }

        let container_bytes = writer.into_inner()?;

        let topic_cfg = self
            .config
            .topics
            .get(topic)
            .cloned()
            .unwrap_or(TopicStorageConfig {
                topic_id: 99,
                partitions: 1,
                storage_backend: StorageBackendKind::Local,
                local_path: format!("data/topics/{topic}"),
                s3_bucket: None,
                s3_region: None,
                s3_endpoint: None,
                s3_allow_http: false,
                s3_prefix: None,
                gcs_bucket: None,
                gcs_prefix: None,
            });

        let written_uri = self
            .write_to_configured_backend(
                &topic_cfg,
                reg_schema.version,
                partition_id,
                start_offset,
                end_offset,
                container_bytes,
            )
            .await?;

        {
            let mut guard = self.topic_states.write().await;
            if let Some(state) = guard.get_mut(topic) {
                state.last_flushed_offset = Some(end_offset);
                state.flushed_batches_count += 1;
            }
        }

        Ok(Some(written_uri))
    }

    /// Flushes all topics that currently have buffered events into `.avro` Object Container files.
    pub async fn flush_all_topics(&self) -> anyhow::Result<Vec<String>> {
        let mut topic_names: Vec<String> = self.config.topics.keys().cloned().collect();
        topic_names.sort();
        let mut flushed = Vec::new();
        for name in topic_names {
            if let Some(uri) = self.flush_topic(&name).await? {
                flushed.push(uri);
            }
        }
        Ok(flushed)
    }

    /// Gracefully flushes all pending topic buffers to `.avro` container files and marks the
    /// stream broker offline.
    pub async fn shutdown(&self) -> anyhow::Result<Vec<String>> {
        let flushed = self.flush_all_topics().await?;
        *self.iggy_online.write().await = false;
        info!(
            "EventLogRouter shutdown complete: flushed {} pending Avro container batch(es)",
            flushed.len()
        );
        Ok(flushed)
    }

    async fn write_to_configured_backend(
        &self,
        topic_cfg: &TopicStorageConfig,
        schema_version: u16,
        partition_id: u32,
        start_offset: u64,
        end_offset: u64,
        bytes: Vec<u8>,
    ) -> anyhow::Result<String> {
        let filename = format!("batch_{start_offset:010}_{end_offset:010}.avro");
        match topic_cfg.storage_backend {
            StorageBackendKind::Local => {
                let topic_base =
                    resolve_safe_local_topic_path(&self.base_dir, &topic_cfg.local_path)?;
                let target_dir = topic_base
                    .join(format!("schema_version=v{schema_version}"))
                    .join(format!("partition={partition_id}"));
                tokio::fs::create_dir_all(&target_dir).await?;
                let store = LocalFileSystem::new_with_prefix(&target_dir)?;
                let obj_path = ObjectPath::from(filename.as_str());
                store
                    .put(&obj_path, PutPayload::from_bytes(Bytes::from(bytes)))
                    .await?;
                Ok(target_dir.join(filename).display().to_string())
            }
            StorageBackendKind::S3 => {
                let bucket = topic_cfg
                    .s3_bucket
                    .as_deref()
                    .unwrap_or("satya-analytics-lake");
                let region = topic_cfg.s3_region.as_deref().unwrap_or("us-east-1");
                let prefix = topic_cfg.s3_prefix.as_deref().unwrap_or("raw");

                let mut builder = AmazonS3Builder::from_env()
                    .with_bucket_name(bucket)
                    .with_region(region);
                if let Some(ep) = &topic_cfg.s3_endpoint {
                    let allow_http = topic_cfg.s3_allow_http
                        || std::env::var("SATYA_S3_ALLOW_HTTP")
                            .is_ok_and(|v| matches!(v.trim(), "1" | "true" | "TRUE"));
                    if ep.trim().to_ascii_lowercase().starts_with("http://") && !allow_http {
                        anyhow::bail!(
                            "Plaintext S3 endpoint '{ep}' rejected; set s3_allow_http = true or SATYA_S3_ALLOW_HTTP=1"
                        );
                    }
                    builder = builder.with_endpoint(ep);
                    if allow_http {
                        builder = builder.with_allow_http(true);
                    }
                }
                let store = builder.build()?;
                let key = format!(
                    "{prefix}/schema_version=v{schema_version}/partition={partition_id}/{filename}"
                );
                let obj_path = ObjectPath::from(key.as_str());
                store
                    .put(&obj_path, PutPayload::from_bytes(Bytes::from(bytes)))
                    .await?;
                Ok(format!("s3://{bucket}/{key}"))
            }
            StorageBackendKind::Gcs => {
                let bucket = topic_cfg
                    .gcs_bucket
                    .as_deref()
                    .or(topic_cfg.s3_bucket.as_deref())
                    .unwrap_or("satya-analytics-lake");
                let prefix = topic_cfg
                    .gcs_prefix
                    .as_deref()
                    .or(topic_cfg.s3_prefix.as_deref())
                    .unwrap_or("raw");

                let store = GoogleCloudStorageBuilder::from_env()
                    .with_bucket_name(bucket)
                    .build()?;
                let key = format!(
                    "{prefix}/schema_version=v{schema_version}/partition={partition_id}/{filename}"
                );
                let obj_path = ObjectPath::from(key.as_str());
                store
                    .put(&obj_path, PutPayload::from_bytes(Bytes::from(bytes)))
                    .await?;
                Ok(format!("gs://{bucket}/{key}"))
            }
        }
    }

    /// Publishes a [`SessionLifecycleEvent`] to the `session-lifecycle` topic and immediately flushes it.
    pub async fn log_session_lifecycle(
        &self,
        event: &SessionLifecycleEvent,
    ) -> anyhow::Result<u64> {
        let offset = self
            .publish_event(
                topics::SESSION_LIFECYCLE,
                subjects::SESSION_LIFECYCLE,
                1,
                event,
            )
            .await?;
        self.flush_topic(topics::SESSION_LIFECYCLE).await?;
        Ok(offset)
    }

    /// Publishes a [`WebRtcTelemetryEvent`] to the `webrtc-telemetry` topic.
    pub async fn log_webrtc_telemetry(&self, event: &WebRtcTelemetryEvent) -> anyhow::Result<u64> {
        self.publish_event(
            topics::WEBRTC_TELEMETRY,
            subjects::WEBRTC_TELEMETRY,
            1,
            event,
        )
        .await
    }

    /// Publishes a [`ChatMessageEvent`] to the `chat-messages` topic.
    pub async fn log_chat_message(&self, event: &ChatMessageEvent) -> anyhow::Result<u64> {
        self.publish_event(topics::CHAT_MESSAGE, subjects::CHAT_MESSAGE, 1, event)
            .await
    }

    /// Publishes an [`InteractionDynamicsEvent`] to the `interaction-dynamics` topic.
    pub async fn log_interaction_dynamics(
        &self,
        event: &InteractionDynamicsEvent,
    ) -> anyhow::Result<u64> {
        self.publish_event(
            topics::INTERACTION_DYNAMICS,
            subjects::INTERACTION_DYNAMICS,
            1,
            event,
        )
        .await
    }

    /// Publishes a [`TtrpgMechanicsEvent`] to the `ttrpg-mechanics` topic and immediately flushes it.
    pub async fn log_ttrpg_mechanics(&self, event: &TtrpgMechanicsEvent) -> anyhow::Result<u64> {
        let offset = self
            .publish_event(topics::TTRPG_MECHANICS, subjects::TTRPG_MECHANICS, 1, event)
            .await?;
        self.flush_topic(topics::TTRPG_MECHANICS).await?;
        Ok(offset)
    }

    /// Publishes a [`TabletopCanvasEvent`] to the `tabletop-canvas` topic and immediately flushes it.
    pub async fn log_tabletop_canvas(&self, event: &TabletopCanvasEvent) -> anyhow::Result<u64> {
        let offset = self
            .publish_event(topics::TABLETOP_CANVAS, subjects::TABLETOP_CANVAS, 1, event)
            .await?;
        self.flush_topic(topics::TABLETOP_CANVAS).await?;
        Ok(offset)
    }

    /// Publishes an [`AiGmTrajectoryEvent`] to the `ai-gm-trajectories` topic and immediately flushes it.
    pub async fn log_ai_gm_trajectory(&self, event: &AiGmTrajectoryEvent) -> anyhow::Result<u64> {
        let offset = self
            .publish_event(
                topics::AI_GM_TRAJECTORY,
                subjects::AI_GM_TRAJECTORY,
                1,
                event,
            )
            .await?;
        self.flush_topic(topics::AI_GM_TRAJECTORY).await?;
        Ok(offset)
    }

    /// Publishes a [`SessionLogEvent`] to the `system-logs` topic.
    pub async fn log_session_log(&self, event: &SessionLogEvent) -> anyhow::Result<u64> {
        self.publish_event(topics::SYSTEM_LOGS, subjects::SESSION_LOG, 1, event)
            .await
    }

    /// Publishes a [`CharacterSheetEvent`] to the `character-sheets` topic (`v5`) and immediately flushes it.
    pub async fn log_character_sheet(&self, event: &CharacterSheetEvent) -> anyhow::Result<u64> {
        let offset = self
            .publish_event(
                topics::CHARACTER_SHEETS,
                subjects::CHARACTER_SHEET,
                5,
                event,
            )
            .await?;
        self.flush_topic(topics::CHARACTER_SHEETS).await?;
        Ok(offset)
    }

    /// Publishes a [`SavedMapEvent`] to the `saved-maps` topic (`v1`) and immediately flushes it.
    pub async fn log_saved_map(&self, event: &SavedMapEvent) -> anyhow::Result<u64> {
        let offset = self
            .publish_event(topics::SAVED_MAPS, subjects::SAVED_MAP, 1, event)
            .await?;
        self.flush_topic(topics::SAVED_MAPS).await?;
        Ok(offset)
    }

    /// Publishes a [`CampaignDirectoryEvent`] to the `campaign-directory` topic (`v1`) and immediately flushes it.
    pub async fn log_campaign_directory(
        &self,
        event: &CampaignDirectoryEvent,
    ) -> anyhow::Result<u64> {
        let offset = self
            .publish_event(
                topics::CAMPAIGN_DIRECTORY,
                subjects::CAMPAIGN_DIRECTORY,
                1,
                event,
            )
            .await?;
        self.flush_topic(topics::CAMPAIGN_DIRECTORY).await?;
        Ok(offset)
    }

    /// Publishes a [`SessionAccessEvent`] to the `session-access` topic (`v1`) and immediately flushes it.
    pub async fn log_session_access(&self, event: &SessionAccessEvent) -> anyhow::Result<u64> {
        let offset = self
            .publish_event(topics::SESSION_ACCESS, subjects::SESSION_ACCESS, 1, event)
            .await?;
        self.flush_topic(topics::SESSION_ACCESS).await?;
        Ok(offset)
    }

    /// Publishes an [`AccountSecurityEvent`] to the `account-security` topic (`v1`) and immediately flushes it.
    pub async fn log_account_security(&self, event: &AccountSecurityEvent) -> anyhow::Result<u64> {
        let offset = self
            .publish_event(
                topics::ACCOUNT_SECURITY,
                subjects::ACCOUNT_SECURITY,
                1,
                event,
            )
            .await?;
        self.flush_topic(topics::ACCOUNT_SECURITY).await?;
        Ok(offset)
    }

    /// Returns a snapshot of ingestion, buffering, and `.avro` batch flush metrics for all topics.
    pub async fn metrics_snapshot(&self) -> Vec<TopicMetricsSnapshot> {
        let guard = self.topic_states.read().await;
        let iggy_connected = *self.iggy_online.read().await;
        let iggy_mode = *self.iggy_mode.read().await;
        let mut out = Vec::new();

        for (topic_name, cfg) in &self.config.topics {
            let state = guard.get(topic_name);
            let subject = match topic_name.as_str() {
                topics::SCHEMA_REGISTRY => subjects::SCHEMA_REGISTRY,
                topics::SESSION_LIFECYCLE => subjects::SESSION_LIFECYCLE,
                topics::WEBRTC_TELEMETRY => subjects::WEBRTC_TELEMETRY,
                topics::CHAT_MESSAGE => subjects::CHAT_MESSAGE,
                topics::INTERACTION_DYNAMICS => subjects::INTERACTION_DYNAMICS,
                topics::TTRPG_MECHANICS => subjects::TTRPG_MECHANICS,
                topics::TABLETOP_CANVAS => subjects::TABLETOP_CANVAS,
                topics::AI_GM_TRAJECTORY => subjects::AI_GM_TRAJECTORY,
                topics::SYSTEM_LOGS => subjects::SESSION_LOG,
                topics::CHARACTER_SHEETS => subjects::CHARACTER_SHEET,
                topics::SAVED_MAPS => subjects::SAVED_MAP,
                topics::CAMPAIGN_DIRECTORY => subjects::CAMPAIGN_DIRECTORY,
                topics::SESSION_ACCESS => subjects::SESSION_ACCESS,
                topics::ACCOUNT_SECURITY => subjects::ACCOUNT_SECURITY,
                _ => subjects::CHAT_MESSAGE,
            };
            let target_version = if subject == subjects::CHARACTER_SHEET {
                5
            } else {
                1
            };
            let reg = self
                .registry
                .get_by_subject_version(subject, target_version)
                .or_else(|_| self.registry.get_by_subject_version(subject, 1))
                .expect("Registered schema exists");

            let destination_uri = format_topic_destination_uri(topic_name, cfg);

            out.push(TopicMetricsSnapshot {
                topic: topic_name.clone(),
                topic_id: cfg.topic_id,
                storage_backend: cfg.storage_backend,
                destination_uri,
                total_messages_ingested: state.map(|s| s.next_offset).unwrap_or(0),
                buffered_messages: state.map(|s| s.buffer.len()).unwrap_or(0),
                flushed_batches_count: state.map(|s| s.flushed_batches_count).unwrap_or(0),
                last_flushed_offset: state.and_then(|s| s.last_flushed_offset),
                active_schema_version: reg.version,
                active_schema_fingerprint_hex: reg.fingerprint_hex(),
                iggy_connected,
                iggy_mode,
            });
        }

        out.sort_by_key(|m| m.topic_id);
        out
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

/// Resolves the default local character sheet folder (`~/Satya/characters`, or `USERPROFILE/Satya/characters` on Windows).
#[must_use]
pub fn default_local_satya_characters_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("SATYA_LOCAL_CHARACTERS_DIR")
        && !custom.trim().is_empty()
    {
        return PathBuf::from(custom);
    }
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join("Satya").join("characters")
}

/// Resolves the default local saved battlemaps folder (`~/Satya/maps`, or `USERPROFILE/Satya/maps` on Windows).
#[must_use]
pub fn default_local_satya_maps_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("SATYA_LOCAL_MAPS_DIR")
        && !custom.trim().is_empty()
    {
        return PathBuf::from(custom);
    }
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join("Satya").join("maps")
}

#[cfg(test)]
mod tests {
    use super::*;
    use apache_avro::Reader;
    use satya_schema::{ChannelContext, MessageVisibility, Participant, SessionMode, SessionRole};
    use uuid::Uuid;

    #[tokio::test]
    async fn test_micro_batch_flush_and_avro_header_watermarks() {
        let temp_dir = std::env::temp_dir().join(format!("satya_storage_test_{}", Uuid::new_v4()));
        let mut cfg = StorageConfig::default();
        cfg.batching.batch_max_messages = 3;

        let router = EventLogRouter::new(cfg, &temp_dir).await.unwrap();
        let sender = Participant::human("u-100", "host_elena", "Elena (Host)", SessionRole::Host);
        let recipient = Participant::human(
            "u-200",
            "mark_dev",
            "Mark (Attendee)",
            SessionRole::Participant,
        );

        for i in 0..3 {
            let meta = router
                .registry()
                .build_metadata(
                    i,
                    subjects::CHAT_MESSAGE,
                    1,
                    "meeting-alpha",
                    SessionMode::Meeting,
                )
                .unwrap();
            let ev = ChatMessageEvent {
                metadata: meta,
                message_id: Uuid::now_v7().to_string(),
                sender: sender.clone(),
                visibility: MessageVisibility::Private,
                recipients: vec![recipient.clone()],
                channel_context: ChannelContext::MeetingBackchannel,
                reply_to_message_id: None,
                body: format!("Private message #{i}"),
                char_count: 18,
                word_count: 3,
                composition_time_ms: 950,
                is_edited: false,
            };
            router.log_chat_message(&ev).await.unwrap();
        }

        // Because batch_max_messages == 3, `chat-messages` should have auto-flushed batch_0000000000_0000000002.avro
        let batch_path = temp_dir
            .join("data/topics/chat-messages/schema_version=v1/partition=0/batch_0000000000_0000000002.avro");
        assert!(
            batch_path.exists(),
            "Expected flushed Avro batch file at {:?}",
            batch_path
        );

        let file_bytes = std::fs::read(&batch_path).unwrap();
        let reader = Reader::new(&file_bytes[..]).unwrap();
        let user_meta = reader.user_metadata();

        assert_eq!(
            user_meta
                .get("satya.start_offset")
                .map(|v| String::from_utf8_lossy(v)),
            Some("0".into())
        );
        assert_eq!(
            user_meta
                .get("satya.end_offset")
                .map(|v| String::from_utf8_lossy(v)),
            Some("2".into())
        );
        assert_eq!(
            user_meta
                .get("satya.schema_version")
                .map(|v| String::from_utf8_lossy(v)),
            Some("1".into())
        );

        let records: Vec<_> = reader
            .map(|r| apache_avro::from_value::<ChatMessageEvent>(&r.unwrap()).unwrap())
            .collect();
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].sender.username, "host_elena");
        assert_eq!(records[0].recipients[0].username, "mark_dev");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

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

    #[tokio::test]
    async fn test_campaign_directory_and_session_access_topics_flush_avro() {
        let temp_dir =
            std::env::temp_dir().join(format!("satya_storage_topics_{}", Uuid::new_v4()));
        let router = EventLogRouter::new(StorageConfig::default(), &temp_dir)
            .await
            .unwrap();
        let gm = Participant::human("u-gm", "gm_sean", "Sean (GM)", SessionRole::Gm);
        let dir_meta = router
            .registry()
            .build_metadata(
                100,
                subjects::CAMPAIGN_DIRECTORY,
                1,
                "directory",
                SessionMode::Ttrpg,
            )
            .unwrap();
        let dir_ev = satya_schema::CampaignDirectoryEvent {
            metadata: dir_meta,
            event_type: satya_schema::CampaignDirectoryEventType::CampaignCreated,
            actor: gm.clone(),
            owner_user_id: Some("u-gm".to_string()),
            campaign_id: Some("camp_1".to_string()),
            campaign_title: Some("Satyang".to_string()),
            campaign_slug: Some("satyang".to_string()),
            search_query_sha256: None,
            result_count: 1,
            discoverable: true,
        };
        router.log_campaign_directory(&dir_ev).await.unwrap();

        let acc_meta = router
            .registry()
            .build_metadata(
                101,
                subjects::SESSION_ACCESS,
                1,
                "satyang-ep1",
                SessionMode::Ttrpg,
            )
            .unwrap();
        let acc_ev = satya_schema::SessionAccessEvent {
            metadata: acc_meta,
            event_type: satya_schema::SessionAccessEventType::JoinRequestCreated,
            actor: gm.clone(),
            target_participant: None,
            request_id: Some("jreq_1".to_string()),
            campaign_id: Some("camp_1".to_string()),
            requested_role: Some(SessionRole::Player),
            delivery_channel: Some("INBOX_ONLY".to_string()),
            reason: None,
        };
        router.log_session_access(&acc_ev).await.unwrap();

        let sec_meta = router
            .registry()
            .build_metadata(
                102,
                subjects::ACCOUNT_SECURITY,
                1,
                "account-security",
                SessionMode::Ttrpg,
            )
            .unwrap();
        let sec_ev = satya_schema::AccountSecurityEvent {
            metadata: sec_meta,
            event_type: satya_schema::AccountSecurityEventType::RecoveryRequested,
            actor: gm,
            identifier_sha256: Some("hash_id".to_string()),
            email_sha256: Some("hash_em".to_string()),
            client_ip_sha256: Some("hash_ip".to_string()),
            request_id: Some("rec_1".to_string()),
            delivery_channel: Some("LOCAL_OUTBOX".to_string()),
            revoked_session_count: 0,
            reason: None,
        };
        router.log_account_security(&sec_ev).await.unwrap();

        let metrics = router.metrics_snapshot().await;
        assert_eq!(metrics.len(), 14);
        let dir_m = metrics
            .iter()
            .find(|m| m.topic == topics::CAMPAIGN_DIRECTORY)
            .unwrap();
        assert_eq!(dir_m.total_messages_ingested, 1);
        assert_eq!(dir_m.flushed_batches_count, 1);
        let acc_m = metrics
            .iter()
            .find(|m| m.topic == topics::SESSION_ACCESS)
            .unwrap();
        assert_eq!(acc_m.total_messages_ingested, 1);
        assert_eq!(acc_m.flushed_batches_count, 1);
        let sec_m = metrics
            .iter()
            .find(|m| m.topic == topics::ACCOUNT_SECURITY)
            .unwrap();
        assert_eq!(sec_m.total_messages_ingested, 1);
        assert_eq!(sec_m.flushed_batches_count, 1);

        let _ = std::fs::remove_dir_all(&temp_dir);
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
    }
}
