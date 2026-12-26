//! GM Document Vault (`GM_ONLY`), GM Memories, Omnisearch, Rules Book, Campaign Lore, and NPC DTOs.

use crate::dto_combat_tracker::CombatTrackerState;
use crate::dto_map_requests::GmMapUpdateRequest;
use crate::events::{AiGmOperatingMode, ChannelContext, LogLevel, MessageVisibility};
use crate::serde_defaults::default_true;
use crate::types::{Participant, SessionMode};
use serde::{Deserialize, Serialize};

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
    #[serde(default = "default_true")]
    pub is_persistent: bool,
    pub updated_at_us: i64,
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
    #[serde(default = "default_true")]
    pub is_persistent: bool,
}

/// HTTP response body for `GET /api/sessions/:session_id/memories`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionGmMemoriesResponse {
    pub session_id: String,
    pub campaign_tag: String,
    pub memories: Vec<GmMemoryNoteRecord>,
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

/// Typed response returned by `DELETE /api/sessions/:session_id/docs/:doc_id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeleteGmDocResponse {
    pub status: String,
    pub doc_id: String,
    pub deleted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RulesChapterSummary {
    /// Canonical chapter slug identifier (e.g. `"satya_d20_rules"`, `"tasks"`, `"combat"`, `"melee_combat"`).
    pub chapter_id: String,
    /// Book part/section grouping label (e.g. `"Part II: Core 2d20xN Cascade Resolution & Probability"`).
    pub part: String,
    /// Human-readable chapter title.
    pub title: String,
    /// Relative path inside `docs/ttrpg/` (e.g. `"combat/melee_combat.md"`).
    pub relative_path: String,
    /// Concise summary of the rules covered in this chapter.
    pub description: String,
    /// Top-level `##` and `###` section headings extracted from the chapter markdown.
    #[serde(default)]
    pub headings: Vec<String>,
}

/// Full Satya TTRPG Rules Book chapter payload returned by `GET /api/rules/:chapter_id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RulesChapterDocument {
    /// Chapter metadata summary.
    pub summary: RulesChapterSummary,
    /// Raw canonical Markdown source of the chapter.
    pub markdown: String,
    /// Pre-rendered safe HTML representation of the chapter for direct display in web clients.
    pub rendered_html: String,
}

/// Ranked section match returned when searching across the Satya TTRPG Rules Book (`GET /api/rules?q=...`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RulesSearchHit {
    /// Canonical chapter slug identifier where the match occurred.
    pub chapter_id: String,
    /// Human-readable title of the matching chapter.
    pub chapter_title: String,
    /// Relative file path inside `docs/ttrpg/`.
    pub relative_path: String,
    /// Heading of the specific section that matched the query.
    pub section_heading: String,
    /// Markdown excerpt of the matching section.
    pub snippet: String,
    /// Relevance score computed from keyword and heading hits.
    pub score: usize,
}

/// HTTP response body returned by `GET /api/rules` listing all chapters and optional search hits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RulesBookCatalogResponse {
    /// Ordered list of all canonical chapters in the Satya TTRPG Rules Book.
    pub chapters: Vec<RulesChapterSummary>,
    /// Ranked section search hits when a `?q=` query parameter was supplied.
    #[serde(default)]
    pub search_hits: Vec<RulesSearchHit>,
}

fn default_npc_career_terms() -> usize {
    2
}

/// HTTP request body for `POST /api/sessions/:session_id/npcs/generate` (and `/api/gm/sessions/:session_id/npcs/generate`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GenerateNpcRequest {
    /// Free-text description of the NPC (e.g., `"Terry is a kind general MD, but needs to feel like she belongs"`).
    pub prompt: String,
    /// Optional explicit name override.
    #[serde(default)]
    pub name_override: Option<String>,
    /// Optional archetype code (`"AUTO"`, `"MEDICAL_DOCTOR"`, `"COMBAT_SOLDIER"`, `"DETECTIVE_INVESTIGATOR"`, etc.).
    #[serde(default)]
    pub template: Option<String>,
    /// Number of 4-year adult career terms (`1..=4`, default `2`).
    #[serde(default = "default_npc_career_terms")]
    pub career_terms: usize,
    /// Optional deterministic seed (`0` hashes `prompt`).
    #[serde(default)]
    pub seed: u64,
    /// Optional extra GM-only secret note to attach to the NPC dossier.
    #[serde(default)]
    pub gm_secret_notes: Option<String>,
    /// Whether to persist the generated NPC and its GM memory note across restarts (`default = true`).
    #[serde(default = "default_true")]
    pub is_persistent: bool,
    /// Optional campaign tag override scoping the persistent NPC memory.
    #[serde(default)]
    pub campaign_tag: Option<String>,
}

/// Role-filtered NPC summary entry returned in [`SessionNpcsResponse`] and [`GenerateNpcResponse`].
///
/// Players receive only the public fields (`character_id`, `character_name`, `callsign_or_role`,
/// `age_years`, `public_summary`, `apparent_condition`), whereas Game Masters and Solo-Mode players
/// also receive `gm_character`, `psyche_summary`, `top_skills`, and `gm_secret_dossier`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SessionNpcEntry {
    pub character_id: String,
    pub character_name: String,
    pub callsign_or_role: String,
    pub age_years: i32,
    pub public_summary: String,
    pub apparent_condition: String,
    #[serde(default)]
    pub is_persistent: bool,
    /// Populated only for `GM` or in Solo / AI-GM mode (`None` for non-GM players when a human GM runs the table).
    #[serde(default)]
    pub gm_character: Option<crate::character::CharacterSheetRecord>,
    /// Populated only for `GM` or in Solo / AI-GM mode.
    #[serde(default)]
    pub psyche_summary: Vec<String>,
    /// Populated only for `GM` or in Solo / AI-GM mode (`"Skill Name (N=3)"`).
    #[serde(default)]
    pub top_skills: Vec<String>,
    /// Populated only for `GM` or in Solo / AI-GM mode.
    #[serde(default)]
    pub gm_secret_dossier: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disposition: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub faction_id: Option<String>,
    /// Populated only for `GM` or in Solo / AI-GM mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub immediate_agenda: Option<String>,
    /// Populated only for `GM` or in Solo / AI-GM mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub core_drive: Option<String>,
    /// Populated only for `GM` or in Solo / AI-GM mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dual_psyche_wedge_hint: Option<String>,
}

/// Request body to patch an existing NPC's live disposition, condition, or notes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UpdateSessionNpcRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disposition: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apparent_condition: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub immediate_agenda: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gm_secret_dossier_append: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_persistent: Option<bool>,
}

/// Request body to load a canonical campaign starter NPC (`data/npcs/*.toml`) into the active session.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoadStarterNpcRequest {
    pub npc_id: String,
    #[serde(default = "default_true")]
    pub is_persistent: bool,
    #[serde(default)]
    pub campaign_tag: Option<String>,
}

/// HTTP response body for `POST /api/sessions/:session_id/npcs/generate` and `/npcs/load-starter`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GenerateNpcResponse {
    pub npc: SessionNpcEntry,
    #[serde(default)]
    pub gm_memory: Option<GmMemoryNoteRecord>,
}

/// HTTP response body for `GET /api/sessions/:session_id/npcs`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionNpcsResponse {
    pub session_id: String,
    pub campaign_tag: String,
    pub viewer_can_see_gm_secrets: bool,
    pub npcs: Vec<SessionNpcEntry>,
    #[serde(default)]
    pub campaign_pack: String,
    #[serde(default)]
    pub campaign_npcs: Vec<SessionNpcEntry>,
}

/// Single turn-scoped log entry piggybacked onto [`crate::dto_ai_gm::GmTrajectoryReportRequest`] for batch ingestion into `system-logs` (Topic 9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GmSessionLogEntry {
    /// Log severity level (`INFO`, `WARN`, `ERROR`, etc.).
    pub level: LogLevel,
    /// Optional 16-character hex W3C `span_id`.
    #[serde(default)]
    pub span_id: Option<String>,
    /// Optional 16-character hex caller `parent_span_id`.
    #[serde(default)]
    pub parent_span_id: Option<String>,
    /// Optional data artifact lineage ID produced or inspected at this step.
    #[serde(default)]
    pub lineage_id: Option<String>,
    /// Upstream data artifact lineage IDs consumed at this step.
    #[serde(default)]
    pub parent_lineage_ids: Vec<String>,
    /// Complete formatted plain-text log line prefixed with `[session=...] [trace=... span=...<-...] [lineage=...<-...]`.
    pub log_line: String,
}
