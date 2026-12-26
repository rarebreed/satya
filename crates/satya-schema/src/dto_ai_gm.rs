//! AI Game Master, Scenario Director, AI Player, Guardrails, Bridge Token, and Trajectory DTOs.

use crate::character::CharacterSheetRecord;
use crate::dto_combat_tracker::CombatTrackerState;
use crate::dto_gm_vault::{GmSessionLogEntry, SessionNpcEntry};
use crate::dto_map_requests::GmMapUpdateRequest;
use crate::events::{
    AiGmOperatingMode, AiGmTrajectoryEvent, AiGmTurnStatus, ChannelContext, ChatMessageEvent,
    McpToolInvocationRecord, MessageVisibility, OutcomeTier,
};
use crate::serde_defaults::{default_ten_i32, default_three_usize, default_true};
use crate::tactical_map_dto::EdgeSide;
use crate::types::{EventMetadata, Participant, SessionMode, SessionRole};
use crate::world_clocks_dto::SessionWorldLedger;
use serde::{Deserialize, Serialize};
use std::ops::{Deref, DerefMut};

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

    /// Default recommended model identifier for this provider.
    #[must_use]
    pub const fn default_model(self) -> &'static str {
        match self {
            Self::GoogleGenAi => "gemini-4-hydrogen",
            Self::OpenAi => "gpt-4o",
            Self::Anthropic => "claude-3-7-sonnet-latest",
            Self::Ollama => "gemma4:12b",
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

crate::define_flexible_wire_enum! {
    /// Pacing mode for the AI GM Scenario Director (`flow_mode`).
    #[derive(Default)]
    pub enum ScenarioFlowMode {
        /// Overarching plot milestones (`planned_beats`) adapted organically without railroading.
        ScenarioDriven => ("scenario_driven", "Scenario-Driven"),
        /// Blends non-railroaded plot milestones with weighted emergent dials.
        #[default]
        Hybrid => ("hybrid", "Hybrid"),
        /// Pure emergent sandbox driven strictly by weighted probability dials.
        FreeForm => ("free_form", "Free-Form Sandbox"),
        /// Scenario Director disabled (no automatic story/world beats injected).
        Disabled => ("disabled", "Disabled", aliases: ["off", "none"]),
        /// Close-quarters Melee Combat Simulator (Action Mode referee/adversary; zero story beats).
        MeleeCombatSim => ("melee_combat_sim", "Melee Combat Sim", aliases: ["melee_sim", "melee"]),
        /// Ballistic Firefight Ranged Combat Simulator (Action Mode referee/adversary; zero story beats).
        RangedCombatSim => ("ranged_combat_sim", "Ranged Combat Sim", aliases: ["ranged_sim", "ranged"]),
    }
}

impl ScenarioFlowMode {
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

crate::define_flexible_wire_enum! {
    /// How Scenario Director beats decide when the pacing window is ready.
    #[derive(Default)]
    pub enum BeatPacingMode {
        /// Track narrative game minutes in roleplay and strict ticks in combat, advising the AI GM subjectively.
        #[default]
        GameTimeSubjective => ("game_time_subjective", "Game Time (Subjective)"),
        /// Legacy fixed chat-turn interval & probability gate.
        TurnCount => ("turn_count", "Turn Count"),
    }
}

crate::define_flexible_wire_enum! {
    /// Scenario Director behavior while `combat_active` is `true`.
    #[derive(Default)]
    pub enum CombatBeatPolicy {
        /// Pause Scenario Director beats during active combat (default).
        #[default]
        Paused => ("paused", "Paused During Combat"),
        /// Allow combat-appropriate escalations (reinforcements, hazards, clocks) based on strict combat game time.
        StrictGameTime => ("strict_game_time", "Strict Combat Game Time"),
    }
}

crate::define_flexible_wire_enum! {
    /// Built-in probability weight presets applied in the Scenario Director designer UI.
    #[derive(Default)]
    pub enum ScenarioPreset {
        #[default]
        Balanced => ("balanced", "Balanced"),
        CombatHeavy => ("combat_heavy", "Combat-Heavy"),
        IntrigueDrama => ("intrigue_drama", "Intrigue & Drama"),
        InvestigationHeist => ("investigation_heist", "Investigation & Heist"),
    }
}

impl ScenarioPreset {
    /// Parses a UI preset slug, defaulting unknown values to [`Self::Balanced`].
    #[must_use]
    pub fn from_slug(raw: &str) -> Self {
        Self::from_code_str(raw).unwrap_or_default()
    }
}

crate::define_flexible_wire_enum! {
    /// Canonical 12 Scenario Director emergent event dial identifiers shared across Rust UI and Python `scenario_director.py`.
    pub enum ScenarioDialId {
        CombatEncounter => ("combat_encounter", "Combat & Ambush"),
        MysteriousStranger => ("mysterious_stranger", "Mysterious Stranger"),
        NewNpcArrives => ("new_npc_arrives", "New NPC Arrives"),
        DramaticRevelation => ("dramatic_revelation", "Dramatic Revelation"),
        ThoughtProvokingDiscussion => ("thought_provoking_discussion", "Thought-Provoking Discussion"),
        DiscoveryOrClue => ("discovery_or_clue", "Discovery or Clue"),
        EnvironmentalHazard => ("environmental_hazard", "Environmental Hazard"),
        TickingClockEscalation => ("ticking_clock_escalation", "Ticking Clock Escalation"),
        HeistOrInfiltrationComplication => ("heist_or_infiltration_complication", "Heist / Stealth Complication"),
        MoralOrFactionDilemma => ("moral_or_faction_dilemma", "Moral / Faction Dilemma"),
        ResourceOrGearWindfall => ("resource_or_gear_windfall", "Resource / Gear Windfall"),
        DowntimeCampfireMoment => ("downtime_campfire_moment", "Downtime / Campfire Beat"),
    }
}

impl ScenarioDialId {
    /// Canonical snake_case slug matching `SCENARIO_DIRECTOR_TASKS` in `src/satya_ml/ai_gm/scenario_director.py`.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        self.as_str()
    }

    /// Thematic pillar hint displayed on the dial card subtitle.
    #[must_use]
    pub const fn pillar_hint(self) -> &'static str {
        match self {
            Self::CombatEncounter => "Tactical / Action",
            Self::MysteriousStranger => "Intrigue / Espionage",
            Self::NewNpcArrives => "Social / Dynamic Scene",
            Self::DramaticRevelation => "Drama / Plot Twist",
            Self::ThoughtProvokingDiscussion => "Philosophy / 9 Psyche Traits",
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
        Self::from_code_str(raw)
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

/// Optional JSON body for `POST /api/sessions/:session_id/ai-agent/token`.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssueAiAgentTokenRequest {
    /// Optional token lifetime in seconds (`60..=604800`, defaults to 24h).
    #[serde(default)]
    pub ttl_secs: Option<i64>,
}

/// JSON response returned by `POST /api/sessions/:session_id/ai-agent/token`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssueAiAgentTokenResponse {
    /// Raw single-session bearer token (`satya_agent_*`), returned once at issuance.
    pub token: String,
    /// Session ID bound to this token.
    pub session_id: String,
    /// Relative WebSocket path for the outbound local AI GM bridge.
    pub ws_path: String,
    /// Lifetime in seconds.
    pub expires_in_secs: i64,
    /// Expiration timestamp in Unix microseconds.
    pub expires_at_us: i64,
}

/// JSON response returned by `GET /api/sessions/:session_id/ai-agent/status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiAgentBridgeStatusResponse {
    /// Session ID inspected.
    pub session_id: String,
    /// Whether an active unexpired bridge token exists for this session.
    pub has_token: bool,
    /// Whether a local AI GM agent WebSocket is currently connected for this session.
    pub connected: bool,
    /// User ID of the token owner, if a token is active.
    pub owner_user_id: Option<String>,
    /// Expiration timestamp in Unix microseconds, if a token is active.
    pub expires_at_us: Option<i64>,
}

/// JSON response returned by `DELETE /api/sessions/:session_id/ai-agent/token`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevokeAiAgentTokenResponse {
    /// Status string (`"revoked"` or `"none"`).
    pub status: String,
    /// Session ID affected.
    pub session_id: String,
    /// `true` if a token or active socket was removed.
    pub revoked: bool,
}

/// Per-session AI GM guardrail configuration.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AiGmGuardrailsConfig {
    /// Kill switch pausing all automatic AI GM turn dispatches for the session.
    pub paused: bool,
    /// Optional explicit per-player trigger cooldown in seconds (`None` => 5s when BYOK active, 0s otherwise).
    pub per_player_cooldown_secs: Option<u64>,
    /// Optional cap on total AI GM turns dispatched during the session.
    pub max_turns_per_session: Option<u32>,
    /// Optional spend cap in USD based on reported session token usage.
    pub max_spend_usd: Option<f64>,
}

/// Request payload for `POST /api/sessions/:session_id/gm-config/guardrails`.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UpdateAiGmGuardrailsRequest {
    /// Optional pause toggle (`true` halts AI GM dispatches immediately).
    #[serde(default)]
    pub paused: Option<bool>,
    /// Optional per-player trigger cooldown in seconds (`0..=300`).
    #[serde(default)]
    pub per_player_cooldown_secs: Option<u64>,
    /// Optional max AI GM turns (`Some(0)` clears the cap).
    #[serde(default)]
    pub max_turns_per_session: Option<u32>,
    /// Optional max spend cap in USD (`Some(0.0)` or negative clears the cap).
    #[serde(default)]
    pub max_spend_usd: Option<f64>,
    /// Optional flag resetting `turns_used`, `reported_spend_usd`, and cooldown timers.
    #[serde(default)]
    pub reset_counters: bool,
}

/// Public snapshot of a session's AI GM guardrail configuration and live counters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiGmGuardrailsSnapshot {
    /// Session ID inspected.
    pub session_id: String,
    /// Active guardrail configuration.
    pub config: AiGmGuardrailsConfig,
    /// Total AI GM turns dispatched since session start or last counter reset.
    pub turns_used: u32,
    /// Cumulative reported AI GM spend in USD.
    pub reported_spend_usd: f64,
}

/// Response returned by `POST /api/sessions/:session_id/gm-config`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiGmConfigStatusResponse {
    pub status: String,
    pub session_id: String,
    pub has_api_key: bool,
    pub ai_gm_participant: Participant,
}

/// Response returned by `POST /api/sessions/:session_id/ai-gm/opening-scene`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiGmOpeningSceneResponse {
    pub status: String,
    pub session_id: String,
}

/// Per-session autonomous AI Player rally scheduler state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionRallyState {
    /// Complete AI GM narration rounds dispatched so far since last human turn or reset.
    #[serde(rename = "rally_turns_used")]
    pub rounds_used: u32,
    /// Maximum rounds allowed before pausing (`1..=MAX_AUTONOMOUS_RALLY_ROUNDS`).
    #[serde(rename = "max_rally_rounds")]
    pub max_rounds: u32,
    /// Whether autonomous rally progression is paused by an Observer/GM/Host.
    #[serde(rename = "rally_paused")]
    pub paused: bool,
}

impl Default for SessionRallyState {
    fn default() -> Self {
        Self {
            rounds_used: 0,
            max_rounds: 3,
            paused: false,
        }
    }
}

/// Active AI Player configuration and participant record stored per session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionAiPlayerEntry {
    pub participant: Participant,
    pub persona_prompt: String,
    pub provider: AiProviderKind,
    pub model_id: String,
    pub service_url: Option<String>,
    pub auto_respond: bool,
    pub max_rally_turns: u32,
}

/// Query parameters for `GET /api/player-ai/sessions/:session_id/context`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerAiContextQuery {
    #[serde(default = "default_ai_player_uid")]
    pub user_id: String,
}

pub fn default_ai_player_uid() -> String {
    "ai-player-1".to_string()
}

/// Typed response returned by `GET /api/sessions/:session_id/ai-players`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerAiListResponse {
    pub session_id: String,
    pub ai_players: Vec<SessionAiPlayerEntry>,
    #[serde(flatten)]
    pub rally: SessionRallyState,
}

/// Typed response returned by `POST /api/sessions/:session_id/ai-players/rally`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerAiRallyStatusResponse {
    pub session_id: String,
    #[serde(flatten)]
    pub rally: SessionRallyState,
}

/// Typed response returned by `POST /api/sessions/:session_id/ai-players`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerAiUpsertResponse {
    pub status: String,
    pub session_id: String,
    pub ai_player: SessionAiPlayerEntry,
    pub roster: Vec<Participant>,
}

/// Typed response returned by `DELETE /api/sessions/:session_id/ai-players/:player_user_id`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerAiRemoveResponse {
    pub status: String,
    pub session_id: String,
    pub player_user_id: String,
    pub roster: Vec<Participant>,
}

/// Typed response returned by `POST /api/sessions/:session_id/ai-players/step`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerAiStepResponse {
    pub status: String,
    pub session_id: String,
    pub stepped_player_user_ids: Vec<String>,
}

crate::define_wire_enum! {
    /// Event category triggering an AI Game Master turn (`POST /internal/ai-gm/events`).
    #[derive(Default)]
    pub enum AiTurnTriggerKind [count = 3] {
        #[default]
        Chat => ("CHAT", "Chat"),
        Mechanics => ("MECHANICS", "Mechanics"),
        ScenarioBeat => ("SCENARIO_BEAT", "Scenario Beat"),
    }
}

/// Webhook payload dispatched from `satya-signaling` to the Python LangGraph service
/// at `POST /internal/ai-gm/events`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiGmTurnTriggerRequest {
    /// Active session room identifier.
    pub session_id: String,
    /// Session business mode (`TTRPG`).
    pub session_mode: SessionMode,
    /// Operating mode (`AUTONOMOUS` for `TTRPG_AI_GM`, `CO_PILOT` for `TTRPG_GM_AI`).
    pub operating_mode: AiGmOperatingMode,
    /// `user_id` of the human Game Master if operating in `CO_PILOT` mode.
    pub human_gm_user_id: Option<String>,
    /// `event_id` or `message_id` of the triggering chat message or mechanics roll.
    pub trigger_event_id: String,
    /// Triggering event category (`"CHAT"`, `"MECHANICS"`, or `"SCENARIO_BEAT"`).
    pub trigger_kind: AiTurnTriggerKind,
    /// Human [`Participant`] who triggered the AI GM turn.
    pub trigger_actor: Participant,
    /// Visibility of the triggering message (`PUBLIC`, `PRIVATE`, `GM_ONLY`).
    pub visibility: MessageVisibility,
    /// Optional semantic channel context of the triggering message (`IN_CHARACTER`, `OUT_OF_CHARACTER`, etc.).
    #[serde(default)]
    pub channel_context: Option<ChannelContext>,
    /// Formatted text of the player's or GM's action/roll.
    pub context_text: String,
    /// Current session roster snapshot.
    pub roster: Vec<Participant>,
    /// Configured LLM provider (`"ollama"`, `"google_genai"`, `"openai"`, `"anthropic"`).
    #[serde(default, with = "ai_provider_default_on_empty")]
    pub provider: AiProviderKind,
    /// Configured reasoning model ID.
    pub model_id: String,
    /// Optional multimodal vision model ID.
    pub vision_model_id: Option<String>,
    /// Sampling temperature.
    pub temperature: f32,
    /// Persona identifier.
    pub persona_id: String,
    /// Optional custom LLM base URL.
    pub base_url: Option<String>,
    /// Optional 32-character lowercase hex W3C `trace_id` correlating this turn across Rust and Python.
    #[serde(default)]
    pub trace_id: Option<String>,
    /// Optional 16-character lowercase hex caller `span_id` from `satya-signaling`.
    #[serde(default)]
    pub parent_span_id: Option<String>,
    /// Optional upstream data artifact lineage ID (`trigger_event_id`).
    #[serde(default)]
    pub lineage_id: Option<String>,
}

impl Default for AiGmTurnTriggerRequest {
    fn default() -> Self {
        Self {
            session_id: "default".to_string(),
            session_mode: SessionMode::Ttrpg,
            operating_mode: AiGmOperatingMode::Autonomous,
            human_gm_user_id: None,
            trigger_event_id: "ev-0".to_string(),
            trigger_kind: AiTurnTriggerKind::Chat,
            trigger_actor: Participant::human("u-0", "player", "Player", SessionRole::Player),
            visibility: MessageVisibility::Public,
            channel_context: Some(ChannelContext::InCharacter),
            context_text: String::new(),
            roster: Vec::new(),
            provider: AiProviderKind::Ollama,
            model_id: "gemma4:12b".to_string(),
            vision_model_id: None,
            temperature: 0.35,
            persona_id: "harsh-reality-arbiter".to_string(),
            base_url: None,
            trace_id: None,
            parent_span_id: None,
            lineage_id: None,
        }
    }
}


fn default_max_rally_turns() -> u32 {
    2
}

/// Configuration for spawning or updating an autonomous AI Player (`satya_ml.ai_player`) in a session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiPlayerConfig {
    /// Unique `user_id` for the AI Player (e.g. `"ai-player-1"`).
    #[serde(default)]
    pub user_id: Option<String>,
    /// Display or character name shown in the session roster and chat (`"Kaelen Voss (AI Player)"`).
    #[serde(default)]
    pub display_name: Option<String>,
    /// Optional bound `character_id` from the session's character sheets.
    #[serde(default)]
    pub character_id: Option<String>,
    /// Playstyle or persona directive guiding the AI Player's decisions.
    #[serde(default)]
    pub persona_prompt: Option<String>,
    /// Optional LLM provider override (`"ollama"`, `"google_genai"`, `"openai"`, `"anthropic"`).
    #[serde(default, with = "crate::wire_enum::option_coded_enum_serde")]
    pub provider: Option<AiProviderKind>,
    /// Optional reasoning model override.
    #[serde(default)]
    pub model_id: Option<String>,
    /// Optional custom service URL for the AI Player worker (defaults to `ai_gm.service_url` or `SATYA_AI_PLAYER_URL`).
    #[serde(default)]
    pub service_url: Option<String>,
    /// Whether the AI Player automatically submits a turn when awaited by `party_turn_gate_node` or after a GM scene beat.
    #[serde(default = "default_true")]
    pub auto_respond: bool,
    /// Maximum consecutive AI Player <-> AI GM rally exchanges before pausing for human input (`default = 2`).
    #[serde(default = "default_max_rally_turns")]
    pub max_rally_turns: u32,
}

/// HTTP request body for `POST /api/sessions/:session_id/ai-players/step` to trigger an AI Player turn.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepAiPlayerRequest {
    /// Target AI Player `user_id` (or `"all"` / omitted to step the first active AI Player).
    #[serde(default)]
    pub user_id: Option<String>,
    /// Optional custom prompt or tactical instruction for this step.
    #[serde(default)]
    pub prompt: Option<String>,
    /// Whether this AI Player turn should also trigger the AI GM upon completion (`default = true`).
    #[serde(default = "default_true")]
    pub auto_trigger_gm: bool,
}

/// HTTP request body for `POST /api/player-ai/sessions/:session_id/chat` called by `satya_ml.ai_player`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerAiChatRequest {
    pub user_id: String,
    #[serde(default)]
    pub display_name: Option<String>,
    pub visibility: MessageVisibility,
    #[serde(default)]
    pub recipient_user_ids: Vec<String>,
    pub channel_context: ChannelContext,
    pub body: String,
    #[serde(default = "default_true")]
    pub auto_trigger_gm: bool,
}

/// HTTP request body for `POST /api/player-ai/sessions/:session_id/roll` called by `satya_ml.ai_player`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerAiRollRequest {
    pub user_id: String,
    #[serde(default)]
    pub actor_display_name: Option<String>,
    #[serde(alias = "skill_name")]
    pub check_category: String,
    #[serde(default = "default_ten_i32", alias = "control_c")]
    pub attribute_tn: i32,
    #[serde(default = "default_three_usize", alias = "pool_size")]
    pub skill_rank: usize,
    #[serde(default, alias = "external_mod")]
    pub difficulty_mod: i32,
    #[serde(default)]
    pub internal_mod: i32,
    #[serde(default)]
    pub combat_technique: Option<String>,
    #[serde(default)]
    pub tempo_pool: Option<i32>,
    #[serde(default)]
    pub control_pool: Option<i32>,
    #[serde(default)]
    pub force_pool: Option<i32>,
    #[serde(default)]
    pub notes: Option<String>,
}

/// HTTP request body for `POST /api/player-ai/sessions/:session_id/door` called by `satya_ml.ai_player`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerAiDoorRequest {
    pub user_id: String,
    pub cell_x: i32,
    pub cell_y: i32,
    pub side: EdgeSide,
}

/// HTTP request body for `POST /api/sessions/:session_id/ai-players/rally` to pause/resume or adjust autonomous rally caps.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateAiRallyRequest {
    #[serde(default)]
    pub paused: Option<bool>,
    #[serde(default)]
    pub max_rally_rounds: Option<u32>,
    #[serde(default)]
    pub reset_counter: Option<bool>,
}

fn default_ruleset_id() -> String {
    "satya-d20".to_string()
}

/// Request payload for `POST /api/gm/sessions/:session_id/trajectory`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GmTrajectoryReportRequest {
    /// Unique UUIDv7 identifier for the completed LangGraph turn.
    pub turn_id: String,
    /// 32-character hex W3C `trace_id`.
    pub trace_id: String,
    /// Operating mode (`AUTONOMOUS` or `CO_PILOT`).
    pub operating_mode: AiGmOperatingMode,
    /// Triggering participant.
    pub trigger_actor: Participant,
    /// `event_id` or `message_id` that triggered the turn.
    pub trigger_event_id: String,
    /// Summary of the triggering action.
    pub trigger_summary: String,
    /// LLM provider identifier.
    #[serde(default, with = "ai_provider_default_on_empty")]
    pub llm_provider: AiProviderKind,
    /// Reasoning model ID.
    pub reasoning_model_id: String,
    /// Optional vision model ID.
    #[serde(default)]
    pub vision_model_id: Option<String>,
    /// Ruleset engine ID (e.g. `"satya-d20"`).
    #[serde(default = "default_ruleset_id")]
    pub ruleset_engine_id: String,
    /// Ordered tool invocations executed during the turn.
    #[serde(default)]
    pub tool_invocations: Vec<McpToolInvocationRecord>,
    /// RAG/lore sources consulted.
    #[serde(default)]
    pub rag_sources_used: Vec<String>,
    /// Emitted event IDs.
    #[serde(default)]
    pub emitted_event_ids: Vec<String>,
    /// Prompt token count.
    #[serde(default)]
    pub prompt_tokens: i32,
    /// Completion token count.
    #[serde(default)]
    pub completion_tokens: i32,
    /// Cached token count.
    #[serde(default)]
    pub cached_tokens: i32,
    /// Total turn latency in milliseconds.
    #[serde(default)]
    pub total_turn_latency_ms: i64,
    /// Completion status of the turn.
    pub turn_status: AiGmTurnStatus,
    /// Bounded batch of turn-scoped `INFO`/`WARN`/`ERROR` log entries to persist to `system-logs` (Topic 9).
    #[serde(default)]
    pub turn_logs: Vec<GmSessionLogEntry>,
}

impl GmTrajectoryReportRequest {
    /// Converts this HTTP report into a flat Avro [`AiGmTrajectoryEvent`] without cloning inner vectors.
    #[must_use]
    pub fn into_trajectory_event(
        self,
        metadata: EventMetadata,
        ai_participant: Participant,
    ) -> AiGmTrajectoryEvent {
        AiGmTrajectoryEvent {
            metadata,
            turn_id: self.turn_id,
            trace_id: self.trace_id,
            operating_mode: self.operating_mode,
            ai_participant,
            trigger_actor: self.trigger_actor,
            trigger_event_id: self.trigger_event_id,
            trigger_summary: self.trigger_summary,
            llm_provider: self.llm_provider.code().to_string(),
            reasoning_model_id: self.reasoning_model_id,
            vision_model_id: self.vision_model_id,
            ruleset_engine_id: self.ruleset_engine_id,
            tool_invocations: self.tool_invocations,
            rag_sources_used: self.rag_sources_used,
            emitted_event_ids: self.emitted_event_ids,
            prompt_tokens: self.prompt_tokens,
            completion_tokens: self.completion_tokens,
            cached_tokens: self.cached_tokens,
            total_turn_latency_ms: self.total_turn_latency_ms,
            turn_status: self.turn_status,
        }
    }
}

/// Shared player-scoped session state envelope embedded across
/// [`PlayerAiSessionContextResponse`] and [`AiPlayerTurnTriggerRequest`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerAiSessionSnapshot {
    pub session_id: String,
    pub player_user_id: String,
    pub player_display_name: String,
    pub persona_prompt: String,
    pub roster: Vec<Participant>,
    pub character_sheet: Option<CharacterSheetRecord>,
    pub combat_tracker: Option<CombatTrackerState>,
    pub active_map: Option<GmMapUpdateRequest>,
}

/// Player-visible context snapshot returned by `GET /api/player-ai/sessions/:session_id/context`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerAiSessionContextResponse {
    #[serde(flatten)]
    pub session: PlayerAiSessionSnapshot,
    pub public_npcs: Vec<SessionNpcEntry>,
    pub world_ledger: SessionWorldLedger,
    pub recent_messages: Vec<ChatMessageEvent>,
}

impl Deref for PlayerAiSessionContextResponse {
    type Target = PlayerAiSessionSnapshot;

    fn deref(&self) -> &Self::Target {
        &self.session
    }
}

impl DerefMut for PlayerAiSessionContextResponse {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.session
    }
}

/// Typed response returned by `POST /api/player-ai/sessions/:session_id/roll`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerAiRollResponse {
    pub status: String,
    pub event_id: String,
    pub session_id: String,
    pub player_user_id: String,
    pub actor_display_name: String,
    pub check_category: String,
    pub combat_technique: Option<String>,
    pub effective_tn: i32,
    pub rolled_pairs: Vec<(i32, i32)>,
    pub successes_counted: i32,
    pub signed_margin: i32,
    pub degree_of_success: OutcomeTier,
    pub effective_tc: Option<i32>,
    pub next_action_tick: Option<u32>,
    pub notes: Option<String>,
}

/// Webhook payload dispatched from `satya-signaling` to `POST /internal/ai-player/events`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiPlayerTurnTriggerRequest {
    #[serde(flatten)]
    pub session: PlayerAiSessionSnapshot,
    pub content: String,
    pub auto_trigger_gm: bool,
    pub provider: AiProviderKind,
    pub model_id: String,
}

impl Deref for AiPlayerTurnTriggerRequest {
    type Target = PlayerAiSessionSnapshot;

    fn deref(&self) -> &Self::Target {
        &self.session
    }
}

impl DerefMut for AiPlayerTurnTriggerRequest {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.session
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            assert_eq!(
                ScenarioFlowMode::from_code_str(mode.as_str()),
                Some(mode)
            );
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
