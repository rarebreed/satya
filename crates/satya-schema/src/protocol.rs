//! Shared client-to-server and server-to-client HTTP REST & WebSocket protocol DTOs.

pub use crate::billing_dto::*;
pub use crate::campaigns_dto::*;
use crate::events::{
    AiGmOperatingMode, ChannelContext, ChatMessageEvent, CombatStance, InteractionTurnType,
    MessageVisibility, TtrpgMechanicsEvent, WebRtcEventKind, WgpuDiceSpec,
};
pub use crate::protocol_map_ai::*;
use crate::protocol_map_ai::{default_control_c, default_skill_level_n};
pub use crate::tactical_map_dto::*;
use crate::types::{Participant, SessionMode, SessionRole};
pub use crate::world_clocks_dto::*;
use serde::{Deserialize, Serialize};

/// HTTP request body for `POST /api/auth/register`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegisterRequest {
    /// Desired unique account username.
    pub username: String,
    /// Plaintext account password (hashed with Argon2id on the server).
    pub password: String,
    /// Initial display or character name.
    pub display_name: String,
    /// Optional unique email address for offline GM notifications and directory lookup.
    #[serde(default)]
    pub email: Option<String>,
}

/// HTTP request body for `POST /api/auth/login`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoginRequest {
    /// Account username to authenticate.
    pub username: String,
    /// Account password to verify against the stored Argon2id hash.
    pub password: String,
}

/// HTTP request body for `POST /api/auth/logout`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LogoutRequest {
    /// Optional active `session_id` to associate with the logout lifecycle event.
    pub session_id: Option<String>,
    /// Optional reason string recorded in [`crate::events::SessionLifecycleEvent`].
    pub reason: Option<String>,
}

/// HTTP request body for `POST /api/auth/recovery/request`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AccountRecoveryRequest {
    /// Registered email address or username (with optional leading `@`).
    pub identifier: String,
}

/// Uniform anti-enumeration HTTP response for `POST /api/auth/recovery/request`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AccountRecoveryResponse {
    /// Status string (always `"accepted"` on valid input).
    pub status: String,
    /// Human-readable confirmation message.
    pub message: String,
}

/// HTTP request body for `POST /api/auth/recovery/confirm`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PasswordResetConfirmRequest {
    /// Single-use password reset token delivered via recovery email.
    pub token: String,
    /// New account password meeting platform password policy.
    pub new_password: String,
}

/// HTTP response body returned after a successful `POST /api/auth/recovery/confirm`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PasswordResetConfirmResponse {
    /// Status string (`"reset"`).
    pub status: String,
    /// Canonical lowercase username of the recovered account.
    pub username: String,
    /// Human-readable confirmation message.
    pub message: String,
}

/// Platform-wide account role controlling administrative APIs while preserving universal
/// quota-governed campaign and session ownership.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AccountRole {
    /// Standard authenticated user who owns campaigns/sessions (subject to quotas) and can search/join others.
    #[default]
    User,
    /// Game Master / Host account authorized to create campaigns and sessions (subject to quotas).
    Gm,
    /// Platform administrator with expanded quotas plus Apache Iggy Inspector and RBAC administration.
    Admin,
}

impl AccountRole {
    /// Returns the uppercase database string representation (`"USER"`, `"GM"`, or `"ADMIN"`).
    pub fn as_db_str(self) -> &'static str {
        match self {
            Self::User => "USER",
            Self::Gm => "GM",
            Self::Admin => "ADMIN",
        }
    }

    /// Parses a database role string (`"ADMIN"`, `"GM"`, or `"USER"`) into an [`AccountRole`].
    pub fn from_db_str(raw: &str) -> Self {
        match raw.trim().to_uppercase().as_str() {
            "ADMIN" => Self::Admin,
            "GM" => Self::Gm,
            _ => Self::User,
        }
    }

    /// Returns `true` when this account role is authorized to create campaigns and host sessions.
    ///
    /// All authenticated account roles (`USER`, `GM`, `ADMIN`) can own campaigns and sessions,
    /// governed by per-user quotas and rate limits; `ADMIN` remains reserved for Iggy/RBAC tools.
    #[must_use]
    pub const fn can_host_sessions(self) -> bool {
        matches!(self, Self::User | Self::Gm | Self::Admin)
    }
}

/// HTTP response body returned upon successful user registration or login.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuthSuccessResponse {
    /// Bearer token authorizing subsequent session creation, join, leave, or logout calls.
    pub auth_token: String,
    /// Persistent UUIDv7 identifier of the authenticated user account.
    pub user_id: String,
    /// Canonical lowercase username of the authenticated user account.
    pub username: String,
    /// Default display name associated with the user account.
    pub display_name: String,
    /// Platform-level account role (`USER`, `GM`, or `ADMIN`).
    #[serde(default)]
    pub account_role: AccountRole,
    /// Billing plan tier (`FREE`, `PRO`, or `GUILD`), independent of authorization role.
    #[serde(default)]
    pub plan_tier: PlanTier,
    /// Optional email address associated with the caller's own account (never exposed to other users).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
}

crate::define_flexible_wire_enum! {
    /// Supported LLM provider backend for Satya AI GM and AI Player orchestration.
    #[derive(Default)]
    pub enum AiProviderKind [count = 4] {
        #[default]
        Ollama => ("ollama", "Ollama (Local)"),
        GoogleGenAi => ("google_genai", "Google Gemini", aliases: ["gemini", "google"]),
        OpenAi => ("openai", "OpenAI"),
        Anthropic => ("anthropic", "Anthropic"),
    }
}

impl AiProviderKind {
    /// Returns the official HTTPS API hostname permitted for this cloud provider without allowlist config.
    #[must_use]
    pub const fn official_https_host(self) -> Option<&'static str> {
        match self {
            Self::Ollama => None,
            Self::OpenAi => Some("api.openai.com"),
            Self::Anthropic => Some("api.anthropic.com"),
            Self::GoogleGenAi => Some("generativelanguage.googleapis.com"),
        }
    }
}

/// Serde adapter for [`AiProviderKind`] that defaults empty/blank strings to [`AiProviderKind::Ollama`].
pub mod ai_provider_default_on_empty {
    use super::AiProviderKind;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(
        val: &AiProviderKind,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(val.code())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<AiProviderKind, D::Error> {
        let raw: Option<String> = Option::deserialize(deserializer)?;
        let Some(trimmed) = raw.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
            return Ok(AiProviderKind::Ollama);
        };
        AiProviderKind::from_code_str(trimmed).ok_or_else(|| {
            serde::de::Error::custom(crate::wire_enum::ParseWireEnumError::for_enum::<
                AiProviderKind,
            >("AiProviderKind", trimmed))
        })
    }
}

/// Per-session AI Game Master model provider and ephemeral BYOK credential configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiGmProviderConfig {
    /// Model provider identifier (`"ollama"`, `"google_genai"`, `"openai"`, or `"anthropic"`).
    #[serde(default, with = "ai_provider_default_on_empty")]
    pub provider: AiProviderKind,
    /// Primary reasoning and tool-calling model identifier (e.g. `"qwen2.5:14b"`, `"gemini-2.5-flash"`).
    pub model_id: String,
    /// Optional multimodal vision model identifier for tactical map inspection.
    #[serde(default)]
    pub vision_model_id: Option<String>,
    /// Sampling temperature for the AI GM (`0.0..=1.5`).
    #[serde(default = "default_gm_temperature")]
    pub temperature: f32,
    /// Persona/prompt identifier (e.g. `"harsh-reality-arbiter"`).
    #[serde(default = "default_gm_persona")]
    pub persona_id: String,
    /// Optional ephemeral player-supplied API key (held exclusively in memory for the session; never logged to Avro).
    #[serde(default)]
    pub api_key: Option<String>,
    /// Optional custom base URL (e.g. for local Ollama or custom OpenAI-compatible gateway).
    #[serde(default)]
    pub base_url: Option<String>,
    /// Explicitly clear an existing in-memory BYOK API key when updating provider settings.
    #[serde(default)]
    pub clear_api_key: bool,
}

fn default_gm_temperature() -> f32 {
    0.35
}

fn default_gm_persona() -> String {
    "harsh-reality-arbiter".to_string()
}

/// HTTP request body for `POST /api/sessions/create`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateSessionRequest {
    /// Unique identifier for the session room to create.
    pub session_id: String,
    /// Password required for other participants to join this session.
    pub session_password: String,
    /// Operating mode (`TTRPG` or `MEETING`) for the session.
    pub session_mode: SessionMode,
    /// Role claimed by the session creator.
    pub role: SessionRole,
    /// Optional display or character name override for this session.
    pub display_name: Option<String>,
    /// Whether to include an autonomous AI Game Master participant in a TTRPG session.
    pub enable_ai_gm: bool,
    /// Optional initial AI GM provider, model, and ephemeral BYOK credential configuration.
    #[serde(default)]
    pub ai_gm_config: Option<AiGmProviderConfig>,
    /// Optional parent campaign ID (`camp_<uuid>`) owned by the creator.
    #[serde(default)]
    pub campaign_id: Option<String>,
    /// Optional human-friendly session title displayed in the directory.
    #[serde(default)]
    pub title: Option<String>,
    /// Whether this session is discoverable via GM directory search (defaults to `true`).
    #[serde(default = "default_true_flag")]
    pub is_discoverable: bool,
    /// Whether players may submit join requests for this session (defaults to `true`).
    #[serde(default = "default_true_flag")]
    pub allow_join_requests: bool,
}

/// HTTP request body for `POST /api/sessions/join`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JoinSessionRequest {
    /// Identifier of the existing session room to join.
    pub session_id: String,
    /// Password for the target session room (optional when `approval_token` is supplied).
    #[serde(default)]
    pub session_password: String,
    /// Optional single-use, user-bound approval token issued when a GM approves a join request.
    #[serde(default)]
    pub approval_token: Option<String>,
    /// Role claimed by the joining participant.
    pub role: SessionRole,
    /// Optional display or character name override for this session.
    pub display_name: Option<String>,
}

/// HTTP request body for `POST /api/sessions/leave`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeaveSessionRequest {
    /// Identifier of the session from which the user is disconnecting.
    pub session_id: String,
    /// Optional human-readable disconnect reason.
    pub reason: Option<String>,
}

/// HTTP response body returned when a user creates, joins, or resumes a session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionEnterResponse {
    /// Identifier of the active session room.
    pub session_id: String,
    /// Operating mode (`TTRPG` or `MEETING`) of the session.
    pub session_mode: SessionMode,
    /// Single-session token used to authenticate the `/ws/session` WebSocket upgrade.
    pub join_token: String,
    /// Nested [`Participant`] record representing the caller in this session.
    pub self_participant: Participant,
    /// Current participant roster in the session.
    pub roster: Vec<Participant>,
    /// Optional visibility-filtered session history snapshot (chat, mechanics rolls, active map, combat tracker, bound character).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<crate::session_persistence::SessionHistorySnapshot>,
}

/// Client-to-server WebSocket packet sent over `/ws/session`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ClientWsPacket {
    /// Transmits a public, private, GM-only, or Host-only chat message.
    SendChat {
        /// Visibility scope for routing the message.
        visibility: MessageVisibility,
        /// Explicit recipient `user_id`s when `visibility` is [`MessageVisibility::Private`].
        #[serde(default)]
        recipient_user_ids: Vec<String>,
        /// Semantic channel context of the message.
        channel_context: ChannelContext,
        /// UTF-8 message body text.
        body: String,
        /// Time spent typing the message in milliseconds.
        #[serde(default)]
        composition_time_ms: i64,
    },
    /// Relays a WebRTC SDP offer/answer or ICE candidate to a specific peer `target_user_id`.
    WebrtcSignal {
        /// Destination peer's `user_id`.
        target_user_id: String,
        /// Signaling event kind (`SIGNALING_OFFER`, `SIGNALING_ANSWER`, or `ICE_CANDIDATE`).
        signal_kind: WebRtcEventKind,
        /// JSON-serialized SDP or ICE candidate payload.
        payload: String,
    },
    /// Logs a WebRTC DataChannel state change or audio/video track mute toggle.
    WebrtcTelemetry {
        /// Optional remote peer `user_id` associated with the event.
        target_user_id: Option<String>,
        /// WebRTC telemetry event kind.
        event_kind: WebRtcEventKind,
        /// Current microphone mute state.
        audio_muted: bool,
        /// Current camera video mute state.
        video_muted: bool,
    },
    /// Logs a voice-activity detection (VAD) or prosody turn sample to `interaction-dynamics`.
    InteractionDynamics {
        /// Type of vocal turn or silence interval.
        turn_type: InteractionTurnType,
        /// Duration of the vocal turn in milliseconds.
        duration_ms: i64,
        /// Mean RMS vocal energy during the turn.
        rms_energy_mean: f32,
        /// Peak RMS vocal energy during the turn.
        rms_energy_peak: f32,
        /// Optional estimated fundamental pitch in Hertz.
        pitch_hz_estimate: Option<f32>,
        /// Preceding silence duration in milliseconds.
        preceding_silence_ms: i64,
    },
    /// Requests server-authoritative evaluation of a Satya `2d20xN` cascade skill or combat task.
    RollTtrpgTask {
        /// Name of the skill being tested (e.g. `"Trauma Surgery"`).
        skill_name: String,
        /// Skill Level $N \in [1, 10]$ (number of `2d20` pairs rolled; trained average `3`).
        #[serde(
            default = "default_skill_level_n",
            alias = "pool_size",
            alias = "skill_level_n"
        )]
        skill_level: usize,
        /// Controlling Characteristic $C \in [1, 20]$ (shifts $\text{TN}_{\text{eff}} = 31 - C + \Delta_{\text{ext}}$; human average `10`).
        #[serde(default = "default_control_c", alias = "attribute_tn")]
        control_c: i32,
        /// Internal Character Modifier $\Delta_{\text{int}} \in [-2, +10]$ (Fatigue, Injury, Stress; increases failure carry penalty $\delta_{\text{under}} = 6 + \Delta_{\text{int}}$).
        #[serde(default, alias = "delta_int")]
        internal_mod: i32,
        /// Known Player Tool Modifier $\Delta_{\text{tool}} \in [-4, +12]$ (shifts $\text{TN}_P = 31 - C_P + \Delta_{\text{tool}}$).
        #[serde(default, alias = "delta_tool", alias = "tool_mod")]
        known_tool_mod: i32,
        /// External Task Modifier $\Delta_{\text{ext}} \in [-10, +16]$ (shifts $\text{TN}_{GM} = 21 - \Delta_{\text{ext}}$ in contested mode, or $\text{TN}_{\text{eff}}$ in uncontested mode).
        #[serde(default, alias = "difficulty_rating", alias = "delta_ext")]
        external_mod: i32,
        /// Optional over-target step carry $\delta_{\text{over}}$ (`6` standard, `8` when boosted by Extraordinary `KNO -> PHY` synergy).
        #[serde(default)]
        delta_over: Option<i32>,
        /// Optional GM resistance mode (`"tiered_single_pair"` default, `"full_cascade"`, or `"uncontested"`).
        #[serde(default, with = "crate::wire_enum::option_coded_enum_serde")]
        gm_resistance_mode: Option<crate::roll_rules::RollResistanceMode>,
        /// Optional contested tie-breaking rule (`"hybrid_signed_margin"` default, `"strict_signed_margin"`, or `"active_player_wins_ties"`).
        #[serde(default, with = "crate::wire_enum::option_coded_enum_serde")]
        tie_rule: Option<crate::roll_rules::ContestedTieRule>,
        /// Optional cascade carry-over mode (`"markov_step"`, `"cumulative_snowball"`, or `"linear_margin"`).
        #[serde(default, with = "crate::wire_enum::option_coded_enum_serde")]
        carry_mode: Option<crate::roll_rules::CarryMode>,
        /// Optional botch severity rule (`"closest_miss"`, `"ceiling_breach"`, or `"overrun_k"`).
        #[serde(default, with = "crate::wire_enum::option_coded_enum_serde")]
        botch_rule: Option<crate::roll_rules::BotchRule>,
        /// Optional combat stance selected for the action.
        #[serde(default)]
        combat_stance: Option<CombatStance>,
        /// Current character fatigue level (scales Action Time Factor).
        #[serde(default)]
        fatigue_level: i32,
        /// Current character wound shock index (scales Action Time Factor).
        #[serde(default)]
        wound_shock_index: f32,
        /// Optional canonical combat action/technique code from `COMBAT_TECHNIQUE_CATALOG` (e.g. `"punch"`, `"snap_shot"`, `"takedown"`).
        #[serde(default)]
        combat_technique: Option<String>,
        /// Optional Tactical Triad Tempo (`T`) pool allocation.
        #[serde(default)]
        tempo_pool: Option<i32>,
        /// Optional Tactical Triad Control (`C`) pool allocation.
        #[serde(default)]
        control_pool: Option<i32>,
        /// Optional Tactical Triad Force (`F`) pool allocation.
        #[serde(default)]
        force_pool: Option<i32>,
    },
    /// Notifies the server that the participant is intentionally disconnecting from the session.
    LeaveSession {
        /// Optional disconnect reason string.
        #[serde(default)]
        reason: Option<String>,
    },
}

/// Server-to-client WebSocket packet broadcast or targeted over `/ws/session`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ServerWsPacket {
    /// Synchronizes the complete active session participant roster.
    RosterSync {
        /// Updated list of active participants in the session.
        roster: Vec<Participant>,
    },
    /// Notifies remaining peers that a participant disconnected from the session.
    PeerDisconnected {
        /// Nested [`Participant`] record of the departed user.
        participant: Participant,
        /// Optional human-readable disconnect reason.
        #[serde(default)]
        reason: Option<String>,
    },
    /// Delivers a public or private [`ChatMessageEvent`] to authorized recipients.
    ChatEvent {
        /// Logged chat message event payload.
        event: Box<ChatMessageEvent>,
    },
    /// Broadcasts a resolved [`TtrpgMechanicsEvent`] dice roll and action economy outcome.
    TtrpgMechanicsEvent {
        /// Logged TTRPG mechanics event payload.
        event: Box<TtrpgMechanicsEvent>,
    },
    /// Delivers a relayed WebRTC SDP offer/answer or ICE candidate from a peer.
    WebrtcSignal {
        /// Peer participant who sent the signaling frame.
        from_participant: Participant,
        /// Signaling event kind (`SIGNALING_OFFER`, `SIGNALING_ANSWER`, or `ICE_CANDIDATE`).
        signal_kind: WebRtcEventKind,
        /// JSON-serialized SDP or ICE candidate payload.
        payload: String,
    },
    /// Broadcasts a new or updated tactical map to all participants in the session.
    MapUpdated {
        /// Updated tactical map state and token placements.
        map: Box<GmMapUpdateRequest>,
    },
    /// Broadcasts a deterministic 3D `wgpu` physics dice roll seed and outcome.
    WgpuDiceRoll {
        /// Participant who rolled the dice.
        actor: Participant,
        /// Deterministic 3D physics seed, dice expression, and outcomes.
        spec: WgpuDiceSpec,
    },
    /// Delivers a sanitized `GM_ONLY` document snapshot strictly to the session's Human GM (and the uploader).
    GmDocumentAdded {
        /// Sanitized `GM_ONLY` document record.
        document: Box<GmDocumentRecord>,
    },
    /// Signals that the persisted session NPC roster (`session_npcs`) was created, updated, or deleted.
    NpcRosterUpdated {
        /// Session ID whose NPC roster changed.
        session_id: String,
    },
    /// Notifies a live session's owning GM/Host that a player submitted a Request-to-Join.
    JoinRequestNotification {
        /// Newly created join request record.
        request: Box<crate::campaigns_dto::JoinRequestRecord>,
    },
}

crate::define_wire_enum! {
    /// Source format of a `GM_ONLY` document submitted to the session Game Master.
    #[derive(Default)]
    pub enum GmDocumentSource [count = 3] {
        /// Plain-text, Markdown, or CSV file (`<= 32 KB`) uploaded directly.
        #[default]
        DirectTextUpload => ("DIRECT_TEXT_UPLOAD", "Text/Markdown", aliases: ["TEXT", "DIRECT_TEXT"]),
        /// Google Docs document imported via the single-file `drive.file` Picker/API.
        GoogleDoc => ("GOOGLE_DOC", "Google Doc (drive.file)"),
        /// Google Sheets spreadsheet imported as a tabular CSV/Markdown snapshot via `drive.file`.
        GoogleSheet => ("GOOGLE_SHEET", "Google Sheet (drive.file)"),
    }
}

/// Returns `true` when `id` names a built-in read-only campaign default resource
/// (`"default_*"` or `"campaign_default_*"`).
#[must_use]
pub fn is_campaign_default_id(id: &str) -> bool {
    id.starts_with("default_") || id.starts_with("campaign_default_")
}

/// Application WebSocket close code sent by `satya-signaling` when a newer `/ws/session`
/// connection for the same `(session_id, user_id)` supersedes this socket (e.g., another tab or device).
pub const WS_CLOSE_SUPERSEDED: u16 = 4001;

/// Target WebSocket stream requested from `POST /api/ws/ticket`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WsTicketKind {
    /// Account-level notifications WebSocket (`/ws/notifications`).
    Notifications,
    /// Active tabletop or meeting room WebSocket (`/ws/session`).
    Session,
}

impl WsTicketKind {
    /// Wire code string (`"notifications"` or `"session"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Notifications => "notifications",
            Self::Session => "session",
        }
    }

    /// Case-insensitive parser for a WebSocket ticket stream kind.
    #[must_use]
    pub fn from_code_str(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.eq_ignore_ascii_case("notifications") {
            Some(Self::Notifications)
        } else if trimmed.eq_ignore_ascii_case("session") {
            Some(Self::Session)
        } else {
            None
        }
    }
}

/// Request body for `POST /api/ws/ticket` to obtain a single-use, short-lived WebSocket ticket.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssueWsTicketRequest {
    /// Target stream kind: `"notifications"` or `"session"`.
    pub kind: String,
    /// Session join token (`join_*`) required when `kind == "session"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub join_token: Option<String>,
}

impl IssueWsTicketRequest {
    /// Builds a request for an account-level `/ws/notifications` ticket.
    #[must_use]
    pub fn notifications() -> Self {
        Self {
            kind: WsTicketKind::Notifications.as_str().to_string(),
            join_token: None,
        }
    }

    /// Builds a request for a session-room `/ws/session` ticket.
    #[must_use]
    pub fn session(join_token: impl Into<String>) -> Self {
        Self {
            kind: WsTicketKind::Session.as_str().to_string(),
            join_token: Some(join_token.into()),
        }
    }

    /// Parses `self.kind` into [`WsTicketKind`], returning `None` for unsupported values.
    #[must_use]
    pub fn parsed_kind(&self) -> Option<WsTicketKind> {
        WsTicketKind::from_code_str(&self.kind)
    }
}

/// Response body returned by `POST /api/ws/ticket`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WsTicketResponse {
    /// Single-use, short-lived WebSocket ticket (`wst_<uuid>`).
    pub ticket: String,
    /// Ticket validity window in seconds (`30`).
    #[serde(default)]
    pub expires_in_secs: i64,
}

/// Sanitized, text-only `GM_ONLY` document snapshot stored in the session vault for the Human GM and AI GM.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GmDocumentRecord {
    /// Unique identifier (`doc_<uuid>`) for this document snapshot.
    pub doc_id: String,
    /// Session ID to which this document belongs.
    pub session_id: String,
    /// Persistent `user_id` of the participant who submitted the document.
    pub uploader_user_id: String,
    /// Display name of the participant who submitted the document.
    pub uploader_display_name: String,
    /// Sanitized human-readable document title.
    pub title: String,
    /// Origin of the document (`DIRECT_TEXT_UPLOAD`, `GOOGLE_DOC`, or `GOOGLE_SHEET`).
    pub source_kind: GmDocumentSource,
    /// Optional opaque Google Drive file ID (never exposes personal email addresses).
    #[serde(default)]
    pub google_file_id: Option<String>,
    /// Strictly enforced [`MessageVisibility::GmOnly`] visibility (`Player -> GM` only).
    pub visibility: MessageVisibility,
    /// Sanitized plain-text/Markdown/CSV content (all HTML, images, scripts, and binary payloads stripped).
    pub sanitized_content: String,
    /// Character count of `sanitized_content`.
    pub char_count: usize,
    /// Whether prompt-injection tags or unsafe control sequences were scrubbed during ingestion.
    #[serde(default)]
    pub safety_flagged: bool,
    /// Whether this document is persisted in the SQLite GM Vault across server restarts and campaign sessions.
    #[serde(default)]
    pub is_persistent: bool,
    /// Optional campaign/session scope tag grouping persistent documents across sessions (defaults to `session_id`).
    #[serde(default)]
    pub campaign_tag: Option<String>,
    /// Ingestion timestamp in UTC microseconds since Unix epoch.
    pub created_at_us: i64,
}

/// HTTP request body for `POST /api/auth/google` linking an authenticated user's Google identity
/// and optional ephemeral `drive.file` access token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoogleAuthLinkRequest {
    /// Opaque Google OIDC subject identifier (`sub`) or local dev Google identifier.
    pub google_sub: String,
    /// Optional display label for the linked Google identity (never broadcast to other players).
    #[serde(default)]
    pub google_display_hint: Option<String>,
    /// Optional short-lived OAuth 2.0 `drive.file` access token held strictly in memory.
    #[serde(default)]
    pub access_token: Option<String>,
}

/// HTTP response body for `POST /api/auth/google` and `GET /api/auth/google/status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoogleAuthStatusResponse {
    /// Authenticated Satya `user_id`.
    pub user_id: String,
    /// Whether a Google identity is linked to this Satya account.
    pub google_linked: bool,
    /// Opaque Google subject identifier (`sub`), if linked.
    pub google_sub: Option<String>,
    /// Whether an active in-memory `drive.file` access token is available for single-file Picker imports.
    pub has_ephemeral_drive_token: bool,
    /// Enforced OAuth scope (`"https://www.googleapis.com/auth/drive.file"`).
    pub enforced_scope: String,
    /// Optional server-configured Google Cloud OAuth 2.0 Web Client ID for `drive.file`.
    #[serde(default)]
    pub google_oauth_client_id: Option<String>,
    /// Optional server-configured Google Picker API Key for `google.picker.PickerBuilder`.
    #[serde(default)]
    pub google_picker_api_key: Option<String>,
}

/// HTTP request body for `POST /api/sessions/:session_id/docs` submitting a `GM_ONLY` document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubmitGmDocumentRequest {
    /// Human-readable title for the character sheet, backstory, or spreadsheet.
    pub title: String,
    /// Document source type (`DIRECT_TEXT_UPLOAD`, `GOOGLE_DOC`, or `GOOGLE_SHEET`).
    #[serde(default)]
    pub source_kind: GmDocumentSource,
    /// Plain-text/Markdown/CSV content (required for `DIRECT_TEXT_UPLOAD`; optional if fetched by `google_file_id`).
    #[serde(default)]
    pub raw_content: Option<String>,
    /// Optional Google Doc or Sheet file ID selected via Google Picker (`drive.file`).
    #[serde(default)]
    pub google_file_id: Option<String>,
    /// Optional single-use OAuth `drive.file` access token (never logged or persisted).
    #[serde(default)]
    pub google_access_token: Option<String>,
    /// Whether to persist this document in SQLite across server restarts and matching `campaign_tag` / `session_id` sessions.
    #[serde(default)]
    pub is_persistent: bool,
    /// Optional campaign tag scoping persistent documents (defaults to `session_id` when omitted).
    #[serde(default)]
    pub campaign_tag: Option<String>,
}

/// HTTP request body for `POST /api/sessions/:session_id/docs/:doc_id/persist` toggling persistence on a `GM_ONLY` document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToggleGmDocumentPersistenceRequest {
    /// Target persistence state (`true` to persist in SQLite, `false` to keep session-ephemeral only).
    pub is_persistent: bool,
    /// Optional campaign/session tag override (defaults to the document's existing `campaign_tag` or `session_id`).
    #[serde(default)]
    pub campaign_tag: Option<String>,
}

crate::define_wire_enum! {
    /// Semantic category for a persistent Game Master memory note (`gm_memories` table).
    #[derive(Default)]
    pub enum GmMemoryCategory [count = 5] {
        #[default]
        SceneState => ("SCENE_STATE", "Scene State"),
        NpcSecret => ("NPC_SECRET", "NPC Secret", aliases: ["NPC", "SECRET"]),
        QuestHook => ("QUEST_HOOK", "Quest Hook", aliases: ["QUEST", "HOOK"]),
        Ruling => ("RULING", "Ruling", aliases: ["RULE"]),
        RollingSummary => ("ROLLING_SUMMARY", "Rolling Summary", aliases: ["SUMMARY"]),
    }
}

impl GmMemoryCategory {
    /// Parses a loose/legacy category string, defaulting unknown values to [`Self::SceneState`].
    #[must_use]
    pub fn parse_loose(raw: &str) -> Self {
        Self::from_code_str(raw).unwrap_or_default()
    }
}

/// Persistent Game Master memory note stored per `session_id` / `campaign_tag` for both Human GM and AI GM.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GmMemoryNoteRecord {
    pub memory_id: String,
    pub session_id: String,
    pub campaign_tag: String,
    pub author_user_id: String,
    pub author_display_name: String,
    #[serde(default)]
    pub category: GmMemoryCategory,
    pub title: String,
    pub content: String,
    /// When `true`, this concise fact is pinned directly into the AI GM's active turn context header.
    #[serde(default)]
    pub is_pinned: bool,
    /// When `true`, persisted to SQLite (`gm_memories`) across restarts and campaign sessions.
    #[serde(default = "default_true_flag")]
    pub is_persistent: bool,
    pub updated_at_us: i64,
}

pub(crate) fn default_true_flag() -> bool {
    true
}

/// HTTP request body for `POST /api/sessions/:session_id/memories` (or `/api/gm/sessions/:session_id/memories`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpsertGmMemoryRequest {
    #[serde(default)]
    pub memory_id: Option<String>,
    #[serde(default)]
    pub campaign_tag: Option<String>,
    #[serde(default)]
    pub category: GmMemoryCategory,
    pub title: String,
    pub content: String,
    #[serde(default)]
    pub is_pinned: bool,
    #[serde(default = "default_true_flag")]
    pub is_persistent: bool,
}

/// HTTP response body for `GET /api/sessions/:session_id/memories`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionGmMemoriesResponse {
    pub session_id: String,
    pub campaign_tag: String,
    pub memories: Vec<GmMemoryNoteRecord>,
}

fn default_public_visibility() -> MessageVisibility {
    MessageVisibility::Public
}

/// Per-combatant readiness and stance entry on the Satya Count-Up Tick timeline (`1 Tick = 0.25s`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatantTickEntry {
    pub entity_id: String,
    pub display_name: String,
    pub role_or_faction: String,
    pub ooda_score: i32,
    pub next_action_tick: u32,
    #[serde(default)]
    pub active_stance: Option<String>,
    #[serde(default)]
    pub fatigue_level: i32,
    #[serde(default)]
    pub wound_shock: i32,
    /// Optional tactical map X grid coordinate stub (`0..grid_width`).
    #[serde(default)]
    pub grid_x: Option<i32>,
    /// Optional tactical map Y grid coordinate stub (`0..grid_height`).
    #[serde(default)]
    pub grid_y: Option<i32>,
    /// Optional named tactical zone or cover position stub (e.g. `"Core Console"`, `"Entry Bulkhead"`).
    #[serde(default)]
    pub zone_label: Option<String>,
    /// Visibility tier of this combatant entry (`PUBLIC` default, or `GM_ONLY` for hidden foes).
    #[serde(default = "default_public_visibility")]
    pub visibility: MessageVisibility,
    /// Active melee Combat Posture code (`"aggressive"`, `"neutral"`, `"defensive"`, `"disengaging"`).
    #[serde(default)]
    pub posture: Option<String>,
    /// Active Ground Role (`"standing"`, `"neutral_ground"`, `"top"`, `"bottom"`).
    #[serde(default)]
    pub ground_role: Option<String>,
    /// Active Opening (*Suki*) tier (`"none"`, `"minor"`, `"clean"`).
    #[serde(default)]
    pub opening_tier: Option<String>,
    /// Active psychological Morale state (`"high"`, `"steady"`, `"rage"`, `"wavering"`, `"broken"`, `"panic"`).
    #[serde(default)]
    pub morale_state: Option<String>,
    /// Effective Coolness Under Fire rank (`0..=6`) in the active domain.
    #[serde(default)]
    pub effective_cuf_n: Option<u8>,
    /// True during sudden unoriented crisis / startle shock.
    #[serde(default)]
    pub is_unoriented_crisis: bool,
    /// Canonical `CombatTechniqueId` code for the combatant's planned or committed move.
    #[serde(default)]
    pub active_technique: Option<String>,
    /// Planned or committed Tactical Triad **Tempo** allocation.
    #[serde(default)]
    pub triad_t: Option<i32>,
    /// Planned or committed Tactical Triad **Control** allocation.
    #[serde(default)]
    pub triad_c: Option<i32>,
    /// Planned or committed Tactical Triad **Force** allocation.
    #[serde(default)]
    pub triad_f: Option<i32>,
    /// Remaining Post-Action Guard (`PAG`) after Commitment Exposure.
    #[serde(default)]
    pub post_action_guard: Option<i32>,
    /// Structural Commitment Exposure incurred by the current move.
    #[serde(default)]
    pub commitment_exposure: Option<i32>,
    /// Canonical `MeleeWeaponId` code when armed for close quarters.
    #[serde(default)]
    pub melee_weapon_id: Option<String>,
    /// Canonical `WeaponGripMode` code (`"one_handed"`, `"two_handed"`, `"half_sword_ricasso"`).
    #[serde(default)]
    pub weapon_grip: Option<String>,
    /// Canonical `CANONICAL_FIREARM_PRESETS` ID for ranged engagement.
    #[serde(default)]
    pub firearm_preset_id: Option<String>,
    /// True when the firearm is braced against cover/bipod/prone (`-3` Recoil `R`).
    #[serde(default)]
    pub ranged_braced: bool,
    /// Currently focused primary opponent `entity_id` in the Combat tab.
    #[serde(default)]
    pub primary_target_id: Option<String>,
    /// Opponent `entity_id`s engaged in close-quarters melee (`1v1` or `1vMany`).
    #[serde(default)]
    pub engaged_opponent_ids: Vec<String>,
    /// Selected opponent `entity_id`s for ranged targeting.
    #[serde(default)]
    pub selected_target_ids: Vec<String>,
}

impl Default for CombatantTickEntry {
    fn default() -> Self {
        Self {
            entity_id: String::new(),
            display_name: String::new(),
            role_or_faction: String::new(),
            ooda_score: 10,
            next_action_tick: 1,
            active_stance: None,
            fatigue_level: 0,
            wound_shock: 0,
            grid_x: None,
            grid_y: None,
            zone_label: None,
            visibility: MessageVisibility::Public,
            posture: None,
            ground_role: None,
            opening_tier: None,
            morale_state: None,
            effective_cuf_n: None,
            is_unoriented_crisis: false,
            active_technique: None,
            triad_t: None,
            triad_c: None,
            triad_f: None,
            post_action_guard: None,
            commitment_exposure: None,
            melee_weapon_id: None,
            weapon_grip: None,
            firearm_preset_id: None,
            ranged_braced: false,
            primary_target_id: None,
            engaged_opponent_ids: Vec::new(),
            selected_target_ids: Vec::new(),
        }
    }
}

/// Authoritative Satya Count-Up Tick Combat Tracker state for a session (`1 Tick = 0.25s`, `1 Window = 20 Ticks = 5.0s`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatTrackerState {
    pub session_id: String,
    pub combat_active: bool,
    pub round: u32,
    pub tick: u32,
    #[serde(default)]
    pub combatants: Vec<CombatantTickEntry>,
    pub updated_at_us: i64,
    /// Shared table Combat Tab mode (`"melee"` or `"ranged"`).
    #[serde(default)]
    pub combat_mode: Option<String>,
    /// Active close-quarters Measure Band (`"out_of_measure"` .. `"ground_dominant"`).
    #[serde(default)]
    pub measure_band: Option<String>,
    /// Shared ranged engagement distance in meters.
    #[serde(default)]
    pub ranged_distance_m: Option<i32>,
    /// Shared ranged target cover external difficulty modifier (`0`, `2`, `4`, `6`).
    #[serde(default)]
    pub ranged_cover_mod: Option<i32>,
}

impl Default for CombatTrackerState {
    fn default() -> Self {
        Self {
            session_id: String::new(),
            combat_active: false,
            round: 1,
            tick: 0,
            combatants: Vec::new(),
            updated_at_us: 0,
            combat_mode: None,
            measure_band: None,
            ranged_distance_m: None,
            ranged_cover_mod: None,
        }
    }
}

/// HTTP request body for `POST /api/sessions/:session_id/combat` (or `/api/gm/sessions/:session_id/combat`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateCombatTrackerRequest {
    /// Tick delta to advance (`> 0` advances clock; `Some(0)` resets to Window 1, Tick 1; `None` keeps current tick).
    #[serde(default)]
    pub tick_delta: Option<i32>,
    #[serde(default)]
    pub combat_active: Option<bool>,
    #[serde(default)]
    pub entity_id: Option<String>,
    #[serde(default)]
    pub active_stance: Option<String>,
    #[serde(default)]
    pub next_action_tick: Option<u32>,
    #[serde(default)]
    pub fatigue_level: Option<i32>,
    #[serde(default)]
    pub wound_shock: Option<i32>,
    /// Optional tactical map X grid coordinate stub (`0..grid_width`).
    #[serde(default)]
    pub grid_x: Option<i32>,
    /// Optional tactical map Y grid coordinate stub (`0..grid_height`).
    #[serde(default)]
    pub grid_y: Option<i32>,
    /// Optional named tactical zone or cover position stub.
    #[serde(default)]
    pub zone_label: Option<String>,
    /// Table-wide Combat Tab mode (`"melee"` or `"ranged"`).
    #[serde(default)]
    pub combat_mode: Option<String>,
    /// Table-wide close-quarters Measure Band code.
    #[serde(default)]
    pub measure_band: Option<String>,
    /// Table-wide ranged distance in meters.
    #[serde(default)]
    pub ranged_distance_m: Option<i32>,
    /// Table-wide ranged cover external modifier.
    #[serde(default)]
    pub ranged_cover_mod: Option<i32>,
    /// Combatant active Melee Posture code.
    #[serde(default)]
    pub posture: Option<String>,
    /// Combatant active Ground Role code.
    #[serde(default)]
    pub ground_role: Option<String>,
    /// Combatant Opening (*Suki*) tier code.
    #[serde(default)]
    pub opening_tier: Option<String>,
    /// Combatant Morale state code.
    #[serde(default)]
    pub morale_state: Option<String>,
    /// Combatant Coolness Under Fire (`CUF`) rank (`0..=6`).
    #[serde(default)]
    pub effective_cuf_n: Option<u8>,
    /// Combatant unoriented crisis flag.
    #[serde(default)]
    pub is_unoriented_crisis: Option<bool>,
    /// Combatant selected `CombatTechniqueId` code.
    #[serde(default)]
    pub active_technique: Option<String>,
    /// Combatant Tactical Triad **Tempo** allocation.
    #[serde(default)]
    pub triad_t: Option<i32>,
    /// Combatant Tactical Triad **Control** allocation.
    #[serde(default)]
    pub triad_c: Option<i32>,
    /// Combatant Tactical Triad **Force** allocation.
    #[serde(default)]
    pub triad_f: Option<i32>,
    /// Combatant remaining Post-Action Guard (`PAG`).
    #[serde(default)]
    pub post_action_guard: Option<i32>,
    /// Combatant structural Commitment Exposure.
    #[serde(default)]
    pub commitment_exposure: Option<i32>,
    /// Combatant selected `MeleeWeaponId` code.
    #[serde(default)]
    pub melee_weapon_id: Option<String>,
    /// Combatant selected `WeaponGripMode` code.
    #[serde(default)]
    pub weapon_grip: Option<String>,
    /// Combatant selected firearm preset ID.
    #[serde(default)]
    pub firearm_preset_id: Option<String>,
    /// Whether the combatant's firearm is braced (`-3` Recoil `R`).
    #[serde(default)]
    pub ranged_braced: Option<bool>,
    /// Currently focused primary opponent `entity_id` (empty string clears).
    #[serde(default)]
    pub primary_target_id: Option<String>,
    /// Updated list of melee-engaged opponent `entity_id`s.
    #[serde(default)]
    pub engaged_opponent_ids: Option<Vec<String>>,
    /// Updated list of ranged-selected opponent `entity_id`s.
    #[serde(default)]
    pub selected_target_ids: Option<Vec<String>>,
}

impl UpdateCombatTrackerRequest {
    /// Returns `true` when at least one per-combatant condition or tactical workbench field is present.
    #[must_use]
    pub fn has_self_tactical_or_condition_fields(&self) -> bool {
        self.fatigue_level.is_some()
            || self.wound_shock.is_some()
            || self.posture.is_some()
            || self.ground_role.is_some()
            || self.opening_tier.is_some()
            || self.morale_state.is_some()
            || self.effective_cuf_n.is_some()
            || self.is_unoriented_crisis.is_some()
            || self.active_technique.is_some()
            || self.triad_t.is_some()
            || self.triad_c.is_some()
            || self.triad_f.is_some()
            || self.post_action_guard.is_some()
            || self.commitment_exposure.is_some()
            || self.melee_weapon_id.is_some()
            || self.weapon_grip.is_some()
            || self.firearm_preset_id.is_some()
            || self.ranged_braced.is_some()
            || self.primary_target_id.is_some()
            || self.engaged_opponent_ids.is_some()
            || self.selected_target_ids.is_some()
    }

    /// Returns `true` when this request updates only condition or per-combatant Combat Tab fields
    /// for an entity without mutating combat clock ticks, activation, table-wide geometry, or grid position.
    #[must_use]
    pub fn is_condition_only(&self) -> bool {
        self.entity_id.is_some()
            && self.tick_delta.is_none()
            && self.combat_active.is_none()
            && self.next_action_tick.is_none()
            && self.grid_x.is_none()
            && self.grid_y.is_none()
            && self.zone_label.is_none()
            && self.combat_mode.is_none()
            && self.measure_band.is_none()
            && self.ranged_distance_m.is_none()
            && self.ranged_cover_mod.is_none()
    }
}

crate::define_wire_enum! {
    /// Query scope filter for unified GM and AI Omnisearch (`GET /api/.../lookup`).
    #[derive(Default)]
    pub enum OmnisearchScope [count = 10] {
        #[default]
        All => ("ALL", "All Sources"),
        RulesBook => ("RULES_BOOK", "Rules Book", aliases: ["RULES"]),
        GmDocuments => ("GM_DOCS", "GM Documents", aliases: ["DOCS", "GM_DOC", "GM_DOCUMENTS"]),
        GmMemories => ("GM_MEMORY", "GM Memories", aliases: ["MEMORY", "MEMORIES", "GM_MEMORIES"]),
        Characters => ("CHARACTERS", "Character Sheets", aliases: ["CHARACTER", "CHARACTER_SHEET", "SHEETS"]),
        CombatTracker => ("COMBAT_TRACKER", "Combat Tracker", aliases: ["COMBAT"]),
        TacticalMap => ("TACTICAL_MAP", "Tactical Map", aliases: ["MAP"]),
        CampaignLore => ("CAMPAIGN_LORE", "Campaign Lore", aliases: ["LORE", "CAMPAIGN", "SETTING"]),
        SessionNpcs => ("SESSION_NPCS", "Session NPCs", aliases: ["NPC", "NPCS", "SESSION_NPC"]),
        WorldClocks => ("WORLD_CLOCKS", "World Clocks & Heat", aliases: ["CLOCKS", "FACTIONS", "WORLD", "HEAT"]),
    }
}

impl OmnisearchScope {
    /// Returns `true` when `self` is [`Self::All`] or matches `target`.
    #[must_use]
    pub const fn includes(self, target: Self) -> bool {
        matches!(self, Self::All) || (self as u8) == (target as u8)
    }

    /// Parses a query scope string, defaulting empty/unknown strings to [`Self::All`].
    #[must_use]
    pub fn parse_loose(raw: &str) -> Self {
        Self::from_code_str(raw).unwrap_or_default()
    }
}

crate::define_wire_enum! {
    /// Spoiler/visibility tier for campaign lore chapters.
    #[derive(Default)]
    pub enum LoreVisibility [count = 3] {
        #[default]
        Public => ("PUBLIC", "Public"),
        Arc2Satyang => ("ARC2_SATYANG", "Arc 2 (Satyang)"),
        GmConspiracySecret => ("GM_CONSPIRACY_SECRET", "GM Secret"),
    }
}

crate::define_flexible_wire_enum! {
    /// Export format for `GET /api/sessions/:session_id/transcript`.
    #[derive(Default)]
    pub enum TranscriptExportFormat [count = 2] {
        #[default]
        Json => ("json", "JSON"),
        Markdown => ("markdown", "Markdown", aliases: ["md"]),
    }
}

/// Typed response returned by `DELETE /api/campaigns/:campaign_id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeleteCampaignResponse {
    pub status: String,
    pub campaign_id: String,
    pub deleted_sessions: usize,
}

/// Typed response returned by `DELETE /api/sessions/:session_id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeleteSessionResponse {
    pub status: String,
    pub session_id: String,
}

/// Typed response returned by `DELETE /api/maps/:map_id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeleteSavedMapResponse {
    pub deleted: bool,
    pub map_id: String,
}

/// Typed response returned by `DELETE /api/join-requests/:request_id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CancelJoinRequestResponse {
    pub status: String,
    pub request_id: String,
}

crate::define_wire_enum! {
    /// Source domain of a unified GM Omnisearch hit (`GET /api/sessions/:session_id/lookup`).
    #[derive(Default)]
    pub enum GmLookupSourceKind [count = 8] {
        #[default]
        RulesBook => ("RULES_BOOK", "Rules Book"),
        GmDocument => ("GM_DOCUMENT", "GM Document"),
        GmMemory => ("GM_MEMORY", "GM Memory"),
        CharacterSheet => ("CHARACTER_SHEET", "Character Sheet"),
        CombatTracker => ("COMBAT_TRACKER", "Combat Tracker"),
        TacticalMap => ("TACTICAL_MAP", "Tactical Map"),
        CampaignLore => ("CAMPAIGN_LORE", "Campaign Lore"),
        SessionNpc => ("SESSION_NPC", "Session NPC"),
    }
}

/// Single ranked search or state lookup hit returned by `GET /api/sessions/:session_id/lookup`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GmLookupHit {
    pub source_kind: GmLookupSourceKind,
    pub item_id: String,
    pub title: String,
    pub subtitle: String,
    pub snippet: String,
    pub is_persistent: bool,
    pub score: usize,
    /// Optional heading anchor slug inside a Rules Book or Campaign Lore chapter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section_anchor: Option<String>,
    /// Whether the caller may delete this hit (always `false` for built-in campaign defaults).
    #[serde(default)]
    pub can_delete: bool,
    /// `true` for built-in Rules Book chapters, Campaign Lore chapters, clocks, and unloaded Starter NPCs.
    #[serde(default)]
    pub is_campaign_default: bool,
    /// `true` when this `SessionNpc` hit represents a campaign starter NPC not yet materialized in DB.
    #[serde(default)]
    pub is_unloaded_campaign_npc: bool,
}

/// Metadata summary for a single Campaign Lore Markdown chapter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignLoreChapterSummary {
    pub relative_path: String,
    pub title: String,
    pub part: String,
    pub visibility: LoreVisibility,
    #[serde(default)]
    pub headings: Vec<String>,
}

/// Catalog response returned by `GET /api/sessions/:session_id/lore` and `GET /api/campaign/lore`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignLoreCatalogResponse {
    pub pack_name: String,
    pub chapters: Vec<CampaignLoreChapterSummary>,
}

/// Rendered Campaign Lore chapter returned by `GET /api/sessions/:session_id/lore/chapter`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignLoreChapterDocument {
    pub pack_name: String,
    pub summary: CampaignLoreChapterSummary,
    pub markdown: String,
    pub rendered_html: String,
}

/// Unified response returned by `GET /api/sessions/:session_id/lookup` for both Human GM Omnisearch and AI GM RAG/MCP lookup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GmOmnisearchResponse {
    pub session_id: String,
    pub campaign_tag: String,
    pub query: String,
    pub scope: String,
    pub hits: Vec<GmLookupHit>,
}

/// HTTP response body for `GET /api/sessions/:session_id/docs`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionGmDocsResponse {
    /// Session identifier.
    pub session_id: String,
    /// List of `GM_ONLY` documents visible to the caller (all docs for GM/Host; own submissions only for Players).
    pub documents: Vec<GmDocumentRecord>,
}

/// HTTP response body for `GET /api/gm/sessions/:session_id/context`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GmContextResponse {
    /// Active session room identifier.
    pub session_id: String,
    /// Business operating mode (`TTRPG` or `MEETING`).
    pub session_mode: SessionMode,
    /// Active AI GM operating topology (`AUTONOMOUS` for `TTRPG_AI_GM`, `CO_PILOT` for `TTRPG_GM_AI`).
    pub operating_mode: AiGmOperatingMode,
    /// [`Participant`] record of the AI GM in this session, if enabled.
    pub ai_gm_participant: Option<Participant>,
    /// `user_id` of the human Game Master in the session (`Some(...)` in `TTRPG_GM_AI` Co-Pilot mode).
    pub human_gm_user_id: Option<String>,
    /// Current session participant roster.
    pub roster: Vec<Participant>,
    /// Currently active tactical map in the session, if any.
    pub active_map: Option<GmMapUpdateRequest>,
    /// Sanitized `GM_ONLY` documents submitted to the GM in this session.
    #[serde(default)]
    pub gm_documents: Vec<GmDocumentRecord>,
    /// Persistent and session-scoped GM memory notes for this session/campaign.
    #[serde(default)]
    pub gm_memories: Vec<GmMemoryNoteRecord>,
    /// Authoritative Satya Count-Up Tick Combat Tracker state (`round`, `tick`, `combatants`).
    #[serde(default)]
    pub combat_tracker: Option<CombatTrackerState>,
    /// Character sheets currently bound to participants in this session.
    #[serde(default)]
    pub session_characters: Vec<crate::character::CharacterSheetRecord>,
    /// Campaign tag grouping persistent GM documents and memories for this session.
    #[serde(default)]
    pub campaign_tag: Option<String>,
}

/// HTTP request body for `POST /api/gm/sessions/:session_id/chat`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GmChatRequest {
    /// Delivery visibility scope (`PUBLIC`, `PRIVATE`, `GM_ONLY`).
    pub visibility: MessageVisibility,
    /// Target recipient `user_id`s when `visibility` is [`MessageVisibility::Private`].
    #[serde(default)]
    pub recipient_user_ids: Vec<String>,
    /// Channel context (`GM_NARRATION` or `IN_CHARACTER`).
    #[serde(default = "default_gm_channel_context")]
    pub channel_context: ChannelContext,
    /// UTF-8 narration or NPC dialogue text.
    pub body: String,
    /// Optional model identifier override for `AiAgentInfo`.
    #[serde(default)]
    pub model_id: Option<String>,
    /// Optional NPC display name override when speaking `IN_CHARACTER`.
    #[serde(default)]
    pub speaker_override: Option<String>,
}

fn default_gm_channel_context() -> ChannelContext {
    ChannelContext::GmNarration
}

/// Pacing mode for the AI GM Scenario Director (`flow_mode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScenarioFlowMode {
    /// Overarching plot milestones (`planned_beats`) adapted organically without railroading.
    ScenarioDriven,
    /// Blends non-railroaded plot milestones with weighted emergent dials.
    #[default]
    Hybrid,
    /// Pure emergent sandbox driven strictly by weighted probability dials.
    FreeForm,
    /// Scenario Director disabled (no automatic story/world beats injected).
    Disabled,
    /// Close-quarters Melee Combat Simulator (Action Mode referee/adversary; zero story beats).
    MeleeCombatSim,
    /// Ballistic Firefight Ranged Combat Simulator (Action Mode referee/adversary; zero story beats).
    RangedCombatSim,
}

impl ScenarioFlowMode {
    /// Wire slug (`"scenario_driven"`, `"hybrid"`, `"free_form"`, `"disabled"`,
    /// `"melee_combat_sim"`, or `"ranged_combat_sim"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ScenarioDriven => "scenario_driven",
            Self::Hybrid => "hybrid",
            Self::FreeForm => "free_form",
            Self::Disabled => "disabled",
            Self::MeleeCombatSim => "melee_combat_sim",
            Self::RangedCombatSim => "ranged_combat_sim",
        }
    }

    /// Parses a wire/select slug into [`ScenarioFlowMode`], defaulting unknown inputs to [`Self::Hybrid`].
    #[must_use]
    pub fn from_code_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "scenario_driven" => Self::ScenarioDriven,
            "free_form" => Self::FreeForm,
            "disabled" | "off" | "none" => Self::Disabled,
            "melee_combat_sim" | "melee_sim" | "melee" => Self::MeleeCombatSim,
            "ranged_combat_sim" | "ranged_sim" | "ranged" => Self::RangedCombatSim,
            _ => Self::Hybrid,
        }
    }

    /// Returns `true` when this mode runs a Melee or Ranged Combat Simulator.
    #[must_use]
    pub const fn is_combat_simulator(self) -> bool {
        matches!(self, Self::MeleeCombatSim | Self::RangedCombatSim)
    }

    /// Returns `true` when automatic Scenario Director story beats are disabled (`Disabled` or simulator).
    #[must_use]
    pub const fn is_director_disabled(self) -> bool {
        matches!(
            self,
            Self::Disabled | Self::MeleeCombatSim | Self::RangedCombatSim
        )
    }

    /// Returns `"melee"` / `"ranged"` for combat simulator modes, or `None` otherwise.
    #[must_use]
    pub const fn combat_sim_mode_slug(self) -> Option<&'static str> {
        match self {
            Self::MeleeCombatSim => Some("melee"),
            Self::RangedCombatSim => Some("ranged"),
            _ => None,
        }
    }
}

/// How Scenario Director beats decide when the pacing window is ready.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BeatPacingMode {
    /// Track narrative game minutes in roleplay and strict ticks in combat, advising the AI GM subjectively.
    #[default]
    GameTimeSubjective,
    /// Legacy fixed chat-turn interval & probability gate.
    TurnCount,
}

impl BeatPacingMode {
    /// Wire slug (`"game_time_subjective"` or `"turn_count"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::GameTimeSubjective => "game_time_subjective",
            Self::TurnCount => "turn_count",
        }
    }

    /// Parses a wire/select slug into [`BeatPacingMode`], defaulting unknown inputs to [`Self::GameTimeSubjective`].
    #[must_use]
    pub fn from_code_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "turn_count" => Self::TurnCount,
            _ => Self::GameTimeSubjective,
        }
    }
}

/// Scenario Director behavior while `combat_active` is `true`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CombatBeatPolicy {
    /// Pause Scenario Director beats during active combat (default).
    #[default]
    Paused,
    /// Allow combat-appropriate escalations (reinforcements, hazards, clocks) based on strict combat game time.
    StrictGameTime,
}

impl CombatBeatPolicy {
    /// Wire slug (`"paused"` or `"strict_game_time"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Paused => "paused",
            Self::StrictGameTime => "strict_game_time",
        }
    }

    /// Parses a wire/select slug into [`CombatBeatPolicy`], defaulting unknown inputs to [`Self::Paused`].
    #[must_use]
    pub fn from_code_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "strict_game_time" => Self::StrictGameTime,
            _ => Self::Paused,
        }
    }
}

/// Built-in probability weight presets applied in the Scenario Director designer UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScenarioPreset {
    #[default]
    Balanced,
    CombatHeavy,
    IntrigueDrama,
    InvestigationHeist,
}

impl ScenarioPreset {
    /// Parses a UI preset slug (`"balanced"`, `"combat_heavy"`, `"intrigue_drama"`, `"investigation_heist"`).
    #[must_use]
    pub fn from_slug(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "combat_heavy" => Self::CombatHeavy,
            "intrigue_drama" => Self::IntrigueDrama,
            "investigation_heist" => Self::InvestigationHeist,
            _ => Self::Balanced,
        }
    }
}

/// Canonical 12 Scenario Director emergent event dial identifiers shared across Rust UI and Python `scenario_director.py`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScenarioDialId {
    CombatEncounter,
    MysteriousStranger,
    NewNpcArrives,
    DramaticRevelation,
    ThoughtProvokingDiscussion,
    DiscoveryOrClue,
    EnvironmentalHazard,
    TickingClockEscalation,
    HeistOrInfiltrationComplication,
    MoralOrFactionDilemma,
    ResourceOrGearWindfall,
    DowntimeCampfireMoment,
}

impl ScenarioDialId {
    /// All 12 canonical Scenario Director event dials in UI display order.
    pub const ALL: [Self; 12] = [
        Self::CombatEncounter,
        Self::MysteriousStranger,
        Self::NewNpcArrives,
        Self::DramaticRevelation,
        Self::ThoughtProvokingDiscussion,
        Self::DiscoveryOrClue,
        Self::EnvironmentalHazard,
        Self::TickingClockEscalation,
        Self::HeistOrInfiltrationComplication,
        Self::MoralOrFactionDilemma,
        Self::ResourceOrGearWindfall,
        Self::DowntimeCampfireMoment,
    ];

    /// Canonical snake_case slug matching `SCENARIO_DIRECTOR_TASKS` in `src/satya_ml/ai_gm/scenario_director.py`.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::CombatEncounter => "combat_encounter",
            Self::MysteriousStranger => "mysterious_stranger",
            Self::NewNpcArrives => "new_npc_arrives",
            Self::DramaticRevelation => "dramatic_revelation",
            Self::ThoughtProvokingDiscussion => "thought_provoking_discussion",
            Self::DiscoveryOrClue => "discovery_or_clue",
            Self::EnvironmentalHazard => "environmental_hazard",
            Self::TickingClockEscalation => "ticking_clock_escalation",
            Self::HeistOrInfiltrationComplication => "heist_or_infiltration_complication",
            Self::MoralOrFactionDilemma => "moral_or_faction_dilemma",
            Self::ResourceOrGearWindfall => "resource_or_gear_windfall",
            Self::DowntimeCampfireMoment => "downtime_campfire_moment",
        }
    }

    /// Short UI card label for this Scenario Director dial.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::CombatEncounter => "Combat & Ambush",
            Self::MysteriousStranger => "Mysterious Stranger",
            Self::NewNpcArrives => "New NPC Arrives",
            Self::DramaticRevelation => "Dramatic Revelation",
            Self::ThoughtProvokingDiscussion => "Thought-Provoking Discussion",
            Self::DiscoveryOrClue => "Discovery or Clue",
            Self::EnvironmentalHazard => "Environmental Hazard",
            Self::TickingClockEscalation => "Ticking Clock Escalation",
            Self::HeistOrInfiltrationComplication => "Heist / Stealth Complication",
            Self::MoralOrFactionDilemma => "Moral / Faction Dilemma",
            Self::ResourceOrGearWindfall => "Resource / Gear Windfall",
            Self::DowntimeCampfireMoment => "Downtime / Campfire Beat",
        }
    }

    /// Thematic pillar hint displayed on the dial card subtitle.
    #[must_use]
    pub const fn pillar_hint(self) -> &'static str {
        match self {
            Self::CombatEncounter => "Tactical / Action",
            Self::MysteriousStranger => "Intrigue / Espionage",
            Self::NewNpcArrives => "Social / Dynamic Scene",
            Self::DramaticRevelation => "Drama / Plot Twist",
            Self::ThoughtProvokingDiscussion => "Philosophy / 7 Psyche Traits",
            Self::DiscoveryOrClue => "Investigation / Lore",
            Self::EnvironmentalHazard => "Survival / Exploration",
            Self::TickingClockEscalation => "Pacing / Tension",
            Self::HeistOrInfiltrationComplication => "Infiltration / Improv",
            Self::MoralOrFactionDilemma => "Politics / Factions",
            Self::ResourceOrGearWindfall => "Loot / Opportunity",
            Self::DowntimeCampfireMoment => "Character Bonding",
        }
    }

    /// Default balanced relative probability weight (`0..=100`).
    #[must_use]
    pub const fn default_weight(self) -> u32 {
        match self {
            Self::CombatEncounter => 20,
            Self::MysteriousStranger | Self::NewNpcArrives | Self::DramaticRevelation => 15,
            Self::ThoughtProvokingDiscussion
            | Self::DiscoveryOrClue
            | Self::EnvironmentalHazard
            | Self::TickingClockEscalation
            | Self::HeistOrInfiltrationComplication
            | Self::MoralOrFactionDilemma => 10,
            Self::ResourceOrGearWindfall | Self::DowntimeCampfireMoment => 5,
        }
    }

    /// Relative probability weight (`0..=100`) under a [`ScenarioPreset`].
    #[must_use]
    pub const fn preset_weight(self, preset: ScenarioPreset) -> u32 {
        match preset {
            ScenarioPreset::Balanced => self.default_weight(),
            ScenarioPreset::CombatHeavy => match self {
                Self::CombatEncounter => 50,
                Self::TickingClockEscalation => 20,
                Self::EnvironmentalHazard | Self::HeistOrInfiltrationComplication => 15,
                Self::ResourceOrGearWindfall => 10,
                Self::ThoughtProvokingDiscussion | Self::DowntimeCampfireMoment => 0,
                _ => 5,
            },
            ScenarioPreset::IntrigueDrama => match self {
                Self::DramaticRevelation => 35,
                Self::MysteriousStranger => 30,
                Self::MoralOrFactionDilemma => 25,
                Self::NewNpcArrives | Self::ThoughtProvokingDiscussion => 20,
                Self::CombatEncounter => 5,
                _ => 10,
            },
            ScenarioPreset::InvestigationHeist => match self {
                Self::DiscoveryOrClue | Self::HeistOrInfiltrationComplication => 35,
                Self::MysteriousStranger => 25,
                Self::TickingClockEscalation => 20,
                Self::ThoughtProvokingDiscussion => 0,
                _ => 10,
            },
        }
    }

    /// Parses a snake_case dial slug into [`ScenarioDialId`].
    #[must_use]
    pub fn from_slug(raw: &str) -> Option<Self> {
        let norm = raw.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|d| d.slug() == norm)
    }
}

fn default_scenario_beat_prob() -> f64 {
    0.35
}

fn default_scenario_beat_interval() -> u32 {
    3
}

fn default_narrative_beat_target_minutes() -> u32 {
    20
}

fn default_combat_beat_interval_sec() -> u32 {
    60
}

fn default_combat_sim_opponent_template() -> String {
    "COMBAT_SOLDIER".to_string()
}

/// JSON configuration persisted in `mem-scenario-director` and read by `src/satya_ml/ai_gm/scenario_director.py`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScenarioDirectorConfig {
    #[serde(default)]
    pub flow_mode: ScenarioFlowMode,
    #[serde(default)]
    pub campaign_premise: String,
    #[serde(default)]
    pub planned_beats: Vec<String>,
    #[serde(default)]
    pub player_desires: Vec<String>,
    #[serde(default = "default_scenario_beat_prob")]
    pub beat_probability_per_turn: f64,
    #[serde(default = "default_scenario_beat_interval")]
    pub beat_interval_turns: u32,
    #[serde(default)]
    pub event_weights: std::collections::BTreeMap<String, f64>,
    #[serde(default)]
    pub pacing_mode: BeatPacingMode,
    #[serde(default = "default_narrative_beat_target_minutes")]
    pub narrative_beat_target_minutes: u32,
    #[serde(default)]
    pub combat_beat_policy: CombatBeatPolicy,
    #[serde(default = "default_combat_beat_interval_sec")]
    pub combat_beat_interval_sec: u32,
    #[serde(default = "default_combat_sim_opponent_template")]
    pub combat_sim_opponent_template: String,
    #[serde(default)]
    pub combat_sim_sector_preset: String,
}

impl Default for ScenarioDirectorConfig {
    fn default() -> Self {
        let mut event_weights = std::collections::BTreeMap::new();
        let mut player_desires = Vec::new();
        for dial in ScenarioDialId::ALL {
            let w = f64::from(dial.default_weight());
            event_weights.insert(dial.slug().to_string(), w);
            if w > 0.0 {
                player_desires.push(dial.slug().to_string());
            }
        }
        Self {
            flow_mode: ScenarioFlowMode::Hybrid,
            campaign_premise: String::new(),
            planned_beats: Vec::new(),
            player_desires,
            beat_probability_per_turn: default_scenario_beat_prob(),
            beat_interval_turns: default_scenario_beat_interval(),
            event_weights,
            pacing_mode: BeatPacingMode::GameTimeSubjective,
            narrative_beat_target_minutes: default_narrative_beat_target_minutes(),
            combat_beat_policy: CombatBeatPolicy::Paused,
            combat_beat_interval_sec: default_combat_beat_interval_sec(),
            combat_sim_opponent_template: default_combat_sim_opponent_template(),
            combat_sim_sector_preset: String::new(),
        }
    }
}

/// Single WebRTC ICE server descriptor (`stun:`, `turn:`, or `turns:`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IceServerEntry {
    /// One or more STUN/TURN URIs for this ICE server entry.
    pub urls: Vec<String>,
    /// Optional short-lived TURN username.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    /// Optional short-lived TURN credential.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential: Option<String>,
}

/// Response returned by `GET /api/sessions/:session_id/ice-servers`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionIceServersResponse {
    /// Session ID these ICE credentials are scoped to.
    pub session_id: String,
    /// Ordered list of STUN and optional TURN servers for `RTCPeerConnection`.
    pub ice_servers: Vec<IceServerEntry>,
    /// `true` when at least one `turn:` or `turns:` relay server is included.
    pub turn_available: bool,
    /// `true` when the client may enforce `iceTransportPolicy: "relay"` to hide its IP address.
    pub relay_only_supported: bool,
    /// `true` when only direct P2P STUN is configured and public-host peers should acknowledge IP visibility.
    pub ip_disclosure_required: bool,
    /// Recommended maximum portrait video width in pixels.
    pub recommended_video_max_width: u32,
    /// Recommended maximum portrait video height in pixels.
    pub recommended_video_max_height: u32,
    /// Recommended maximum video framerate in frames per second.
    pub recommended_video_max_fps: u32,
    /// Recommended maximum video sender bitrate in bits per second.
    pub recommended_video_max_bitrate_bps: u32,
    /// Credential lifetime in seconds.
    pub ttl_secs: u64,
}

#[cfg(test)]
mod combat_target_protocol_tests {
    use super::*;

    #[test]
    fn test_update_combat_tracker_self_target_sync_flags() {
        let req = UpdateCombatTrackerRequest {
            entity_id: Some("u-p1".to_string()),
            primary_target_id: Some("npc-1".to_string()),
            engaged_opponent_ids: Some(vec!["npc-1".to_string()]),
            selected_target_ids: Some(vec!["npc-1".to_string(), "npc-2".to_string()]),
            ..Default::default()
        };
        assert!(req.has_self_tactical_or_condition_fields());
        assert!(req.is_condition_only());
    }

    #[test]
    fn test_scenario_director_config_legacy_and_extended_roundtrip() {
        let legacy_json = r#"{
            "flow_mode": "hybrid",
            "campaign_premise": "Sector 4 quarantine",
            "planned_beats": ["Beacon"],
            "beat_probability_per_turn": 0.4,
            "beat_interval_turns": 4
        }"#;
        let legacy: ScenarioDirectorConfig = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(legacy.flow_mode, ScenarioFlowMode::Hybrid);
        assert_eq!(legacy.pacing_mode, BeatPacingMode::GameTimeSubjective);
        assert_eq!(legacy.narrative_beat_target_minutes, 20);
        assert_eq!(legacy.combat_beat_policy, CombatBeatPolicy::Paused);
        assert_eq!(legacy.combat_beat_interval_sec, 60);
        assert_eq!(legacy.combat_sim_opponent_template, "COMBAT_SOLDIER");
        assert_eq!(legacy.combat_sim_sector_preset, "");

        for mode in [
            ScenarioFlowMode::ScenarioDriven,
            ScenarioFlowMode::Hybrid,
            ScenarioFlowMode::FreeForm,
            ScenarioFlowMode::Disabled,
            ScenarioFlowMode::MeleeCombatSim,
            ScenarioFlowMode::RangedCombatSim,
        ] {
            let roundtrip: ScenarioFlowMode =
                serde_json::from_str(&serde_json::to_string(&mode).unwrap()).unwrap();
            assert_eq!(roundtrip, mode);
            assert_eq!(ScenarioFlowMode::from_code_str(mode.as_str()), mode);
        }
        assert!(ScenarioFlowMode::Disabled.is_director_disabled());
        assert!(!ScenarioFlowMode::Disabled.is_combat_simulator());
        assert!(ScenarioFlowMode::MeleeCombatSim.is_combat_simulator());
        assert!(ScenarioFlowMode::MeleeCombatSim.is_director_disabled());
        assert_eq!(
            ScenarioFlowMode::MeleeCombatSim.combat_sim_mode_slug(),
            Some("melee")
        );
        assert_eq!(
            ScenarioFlowMode::RangedCombatSim.combat_sim_mode_slug(),
            Some("ranged")
        );

        let full = ScenarioDirectorConfig {
            flow_mode: ScenarioFlowMode::RangedCombatSim,
            pacing_mode: BeatPacingMode::TurnCount,
            narrative_beat_target_minutes: 35,
            combat_beat_policy: CombatBeatPolicy::StrictGameTime,
            combat_beat_interval_sec: 90,
            combat_sim_opponent_template: "SYNDICATE_ENFORCER".to_string(),
            combat_sim_sector_preset: "parking_garage".to_string(),
            ..Default::default()
        };
        let encoded = serde_json::to_string(&full).unwrap();
        let decoded: ScenarioDirectorConfig = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, full);
    }
}
