//! Session lifecycle, WebSocket signaling packets, WS ticket, delete, and storage metrics DTOs.

use crate::dto_ai_gm::AiGmProviderConfig;
use crate::dto_gm_vault::GmDocumentRecord;
use crate::dto_map_requests::GmMapUpdateRequest;
use crate::events::{
    ChannelContext, ChatMessageEvent, CombatStance, InteractionTurnType,
    MessageVisibility, TtrpgMechanicsEvent, WebRtcEventKind, WgpuDiceSpec,
};
use crate::serde_defaults::{default_ten_i32, default_three_usize, default_true};
use crate::types::{Participant, SessionMode, SessionRole};
use serde::{Deserialize, Serialize};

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
    #[serde(default = "default_true")]
    pub is_discoverable: bool,
    /// Whether players may submit join requests for this session (defaults to `true`).
    #[serde(default = "default_true")]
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
            default = "default_three_usize",
            alias = "pool_size",
            alias = "skill_level_n"
        )]
        skill_level: usize,
        /// Controlling Characteristic $C \in [1, 20]$ (shifts $\text{TN}_{\text{eff}} = 31 - C + \Delta_{\text{ext}}$; human average `10`).
        #[serde(default = "default_ten_i32", alias = "attribute_tn")]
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

/// Returns `true` when `id` names a built-in read-only campaign default resource
/// (`"default_*"` or `"campaign_default_*"`).
#[must_use]
pub fn is_campaign_default_id(id: &str) -> bool {
    id.starts_with("default_") || id.starts_with("campaign_default_")
}

/// Application WebSocket close code sent by `satya-signaling` when a newer `/ws/session`
/// connection for the same `(session_id, user_id)` supersedes this socket (e.g., another tab or device).
pub const WS_CLOSE_SUPERSEDED: u16 = 4001;

crate::define_flexible_wire_enum! {
    /// Target WebSocket stream requested from `POST /api/ws/ticket`.
    pub enum WsTicketKind {
        /// Account-level notifications WebSocket (`/ws/notifications`).
        Notifications => ("notifications", "Notifications"),
        /// Active tabletop or meeting room WebSocket (`/ws/session`).
        Session => ("session", "Session"),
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TopicMetricsView {
    /// Apache Iggy topic name.
    pub topic: String,
    /// Numeric topic identifier.
    pub topic_id: u32,
    /// Configured storage sink backend (`"local"` or `"s3"`).
    pub storage_backend: String,
    /// Target filesystem path or `s3://` URI prefix.
    pub destination_uri: String,
    /// Total number of events ingested into this topic.
    pub total_messages_ingested: u64,
    /// Number of events currently buffered in memory awaiting batch flush.
    pub buffered_messages: usize,
    /// Total number of `.avro` Object Container batch files flushed for this topic.
    pub flushed_batches_count: u64,
    /// Highest Apache Iggy offset persisted to an `.avro` batch file, if any.
    pub last_flushed_offset: Option<u64>,
    /// Active Avro schema version number for this topic.
    pub active_schema_version: u16,
    /// Hex-encoded `CRC-64-AVRO` fingerprint of the active schema.
    pub active_schema_fingerprint_hex: String,
}

/// Wrapper response returned by `GET /api/storage/metrics`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StorageMetricsViewResponse {
    /// Metrics snapshots for all configured Apache Iggy topics.
    pub topics: Vec<TopicMetricsView>,
}
