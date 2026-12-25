//! Thread-local client state (`SatyaWasmState`) and WebRTC peer entries (`PeerEntry`)
//! managed in Rust/WebAssembly across the session lifecycle.
//!
//! ## Complete Browser `thread_local!` Topology
//! 1. **`CLIENT_STATE` ([`SatyaWasmState`], this file)**: Auth/session tokens, roster, WebSocket,
//!    WebRTC peers, prosody audio sampler, chat history/recipients, drawer geometry, combat clock,
//!    Google Drive/GM Vault caches, NPCs, [`CharacterWizardState`](crate::wasm_client::wizard::CharacterWizardState),
//!    and [`CharacterSheetState`](crate::wasm_client::character_sheet::CharacterSheetState).
//! 2. **`MAP_UI_STATE` ([`crate::wasm_client::map_3d`])**: Tactical Map grid, tokens, gait reach,
//!    and LoS/Cover overlay state (`with_map_ui` / `with_map_ui_mut`).
//! 3. **`CUSTOM_GLB_MODEL` ([`crate::wasm_client::model_3d_wgpu`])**: User-imported or vault-loaded
//!    binary glTF 2.0 (`.glb`) mesh & raw bytes shared by the 3D Model tab and Tactical Map tokens.
//! 4. **WebGPU Canvas Controllers (`wasm32` only)**: `MAP_CTRL` (`map_3d_wgpu.rs`), `DICE_CONTROLLER`
//!    (`dice_3d_wgpu.rs`), and `MODEL_CTRL` (`model_3d_wgpu.rs`).

use crate::wasm_client::notebook::{NotebookTab, ReaderSourceMode};
use crate::wasm_client::workspace_drawers::FloatingPaneKind;
use satya_engine::{
    CombatPostureMode, CombatTechniqueId, GroundRole, MartialStyleId, MeasureBand, MeleeWeaponId,
    MoraleState, OpeningTier, TechniqueAccessStatus, Triad, WeaponGripMode,
};
use satya_schema::{
    AccountQuotaUsage, AuthSuccessResponse, CampaignLoreChapterSummary, CampaignSummary,
    ChannelContext, DirectorySearchResponse, GmDocumentRecord, GmLookupHit, GmMemoryNoteRecord,
    JoinRequestRecord, Participant, SavedSessionSummary, SessionMode, SessionNpcEntry,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use web_sys::{AudioContext, MediaStream, RtcDataChannel, RtcPeerConnection, WebSocket};

/// Scope toggle in the Campaign & Session lobby (`My Campaigns` vs `Find Another User`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LobbyScope {
    /// Caller's own campaigns, standalone sessions, and joined sessions.
    #[default]
    Mine,
    /// Directory search for another user's discoverable campaigns and sessions.
    Search,
}

/// Current step in the progressive-disclosure Campaign & Session modal wizard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LobbyStep {
    /// Step 1: Choose an owned campaign, '+ Create New Campaign', or search another user's campaigns.
    #[default]
    ChooseCampaign,
    /// Step 2: Choose a session in the selected campaign, '+ New Session' / '+ Request New Session',
    /// or configure the new campaign (Row 5).
    ChooseSession,
    /// Step 3: Focused action card or compact form for the chosen session (Rows 1-4).
    TakeAction,
}

/// Active campaign-column selection in the Campaign & Session lobby.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum CampaignSelectionKey {
    /// Nothing explicitly selected yet (triggers auto-selection on refresh).
    #[default]
    None,
    /// `+ New Campaign` selected (Row 5: `New | Self | New`).
    NewCampaign,
    /// Existing owned campaign (`campaign_id`).
    OwnedCampaign(String),
    /// Legacy standalone sessions owned by the caller (`campaign_id == None`).
    StandaloneOwned,
    /// Sessions owned by other users that the caller has already joined.
    JoinedOther,
    /// Another user's discoverable campaign (`owner_user_id`, `Option<campaign_id>`).
    OtherCampaign {
        /// Owning user's persistent `user_id`.
        owner_user_id: String,
        /// Campaign ID (`None` for uncategorized standalone bucket).
        campaign_id: Option<String>,
    },
}

/// Active session-column selection in the Campaign & Session lobby.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SessionSelectionKey {
    /// Nothing selected in the session column.
    #[default]
    None,
    /// Existing session (`session_id`).
    Existing(String),
    /// `+ New Session` (Row 3) or `+ Request New Session` (Row 4).
    NewSession,
}

/// Canonical temporal granularity across the UI and engine (`1 Tick = 0.25s`, `20 Ticks = 5.0s`).
pub const SECONDS_PER_TICK: f64 = 0.25;

/// Active workbench mode inside `#notebook-pane-combat` (`Melee` vs. `Ranged`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CombatTabMode {
    #[default]
    Melee,
    Ranged,
}

impl CombatTabMode {
    /// Canonical lowercase DOM/wire identifier (`"melee"` or `"ranged"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Melee => "melee",
            Self::Ranged => "ranged",
        }
    }

    /// Parses `"melee"` / `"ranged"` (case-insensitive), defaulting to `Melee`.
    #[must_use]
    pub fn from_code_str(raw: &str) -> Self {
        if raw.trim().eq_ignore_ascii_case("ranged") {
            Self::Ranged
        } else {
            Self::Melee
        }
    }
}

/// Interactive Combat Tracker workbench state (`#notebook-pane-combat`) holding Melee & Ranged
/// geometry, weapon/ballistics selections, Morale, and Coolness Under Fire (`CUF`) context.
#[derive(Debug, Clone, PartialEq)]
pub struct CombatWorkbenchState {
    pub mode: CombatTabMode,
    pub morale_state: MoraleState,
    pub effective_cuf_n: usize,
    pub is_unoriented_crisis: bool,
    pub ground_role: GroundRole,
    pub melee_weapon: Option<MeleeWeaponId>,
    pub weapon_grip: WeaponGripMode,
    pub elevation_diff_m: f64,
    pub opponent_reach_index: i32,
    pub defender_guard_ref: i32,
    pub is_poised_opponent: bool,
    pub firearm_preset_id: String,
    pub ranged_distance_m: f64,
    pub ranged_braced: bool,
    pub ranged_cover_mod: i32,
    /// When `true`, Combat & Map weapon selectors show the full engine catalog instead of only the Character Sheet's readied weapons.
    pub show_all_catalog_weapons: bool,
    /// Currently focused primary opponent `entity_id` across Melee & Ranged workbenches.
    pub primary_target_id: Option<String>,
    /// Opponent `entity_id`s engaged in close-quarters melee (`1v1` or `1vMany`).
    pub engaged_opponent_ids: Vec<String>,
    /// Per-opponent Standing/Ground Measure overrides for multi-opponent melee.
    pub engaged_measures: std::collections::BTreeMap<String, MeasureBand>,
    /// Opponents explicitly disengaged so proximity auto-engage waits until they separate (`> 2.2m`).
    pub manual_disengaged_entity_ids: std::collections::BTreeSet<String>,
    /// Selected opponent `entity_id`s for ranged targeting.
    pub selected_ranged_target_ids: Vec<String>,
    /// Opponents manually marked aware (e.g. heard in blindspot or spotted).
    pub manual_aware_entity_ids: std::collections::BTreeSet<String>,
    /// Opponents manually marked unaware.
    pub manual_unaware_entity_ids: std::collections::BTreeSet<String>,
    /// Preserves manual `#combat-ranged-distance` edits until target changes or user syncs from Map.
    pub ranged_distance_manual_override: bool,
    /// Preserves manual `#combat-ranged-cover` edits until target changes or user syncs from Map.
    pub ranged_cover_manual_override: bool,
}

impl CombatWorkbenchState {
    /// Clears session-specific target, engagement, and map-sync override state.
    pub fn reset_targeting(&mut self) {
        self.primary_target_id = None;
        self.engaged_opponent_ids.clear();
        self.engaged_measures.clear();
        self.manual_disengaged_entity_ids.clear();
        self.selected_ranged_target_ids.clear();
        self.manual_aware_entity_ids.clear();
        self.manual_unaware_entity_ids.clear();
        self.ranged_distance_manual_override = false;
        self.ranged_cover_manual_override = false;
    }
}

impl Default for CombatWorkbenchState {
    fn default() -> Self {
        Self {
            mode: CombatTabMode::Melee,
            morale_state: MoraleState::Steady,
            effective_cuf_n: 1,
            is_unoriented_crisis: false,
            ground_role: GroundRole::Standing,
            melee_weapon: None,
            weapon_grip: WeaponGripMode::OneHanded,
            elevation_diff_m: 0.0,
            opponent_reach_index: 2,
            defender_guard_ref: 7,
            is_poised_opponent: true,
            firearm_preset_id: "hk416_carbine_556".to_string(),
            ranged_distance_m: 25.0,
            ranged_braced: false,
            ranged_cover_mod: 0,
            show_all_catalog_weapons: false,
            primary_target_id: None,
            engaged_opponent_ids: Vec::new(),
            engaged_measures: std::collections::BTreeMap::new(),
            manual_disengaged_entity_ids: std::collections::BTreeSet::new(),
            selected_ranged_target_ids: Vec::new(),
            manual_aware_entity_ids: std::collections::BTreeSet::new(),
            manual_unaware_entity_ids: std::collections::BTreeSet::new(),
            ranged_distance_manual_override: false,
            ranged_cover_manual_override: false,
        }
    }
}

/// Snapshot of the player's currently planned Action Mode and Tactical Triad (`Tempo` / `Control` / `Force`)
/// shared between `#ttrpg-drawer` (`Task Resolution & Action Pool`) and `#notebook-pane-combat` (`Combat Tracker`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedCombatActionState {
    /// Selected [`CombatTechniqueId`] when a combat technique is active; `None` for Non-Combat.
    pub technique: Option<CombatTechniqueId>,
    /// Active Combat Tab domain (`Melee` vs. `Ranged`).
    pub combat_mode: CombatTabMode,
    /// Planned Tactical Triad (`Tempo` / `Control` / `Force`) allocation.
    pub triad: Triad,
    /// Character's effective Tactical Pool (`P_eff`) for the active parameters.
    pub p_eff: i32,
    /// Effective Count-Up Tick cost (`effective_tc`) when a combat technique is active.
    pub effective_tc: Option<i32>,
    /// Whether the planned `T / C / F` split respects `P_eff`, aspect caps, Measure, Morale, and Style Curriculum.
    pub valid: bool,
    /// Tactical Triad archetype descriptor (e.g. `"Balanced"`, `"Blitz Tempo"`).
    pub archetype_label: Option<String>,
    /// Active [`MoraleState`] governing pool deltas, Triad clamps, and OODA modifiers.
    pub morale_state: MoraleState,
    /// Active close-quarters [`CombatPostureMode`] (`Neutral` default).
    pub posture: CombatPostureMode,
    /// Active Standing + Ground [`MeasureBand`] (`Pocket` default).
    pub measure: MeasureBand,
    /// Active Opening (*Suki*) tier (`None` default).
    pub opening: OpeningTier,
    /// Optional [`MartialStyleId`] curriculum validating technique access (`None` = unrestricted).
    pub martial_style: Option<MartialStyleId>,
    /// Curriculum access status (`Unlocked`, `ImprovisedPenalty`, or `LockedRequiresTraining`).
    pub style_access: TechniqueAccessStatus,
    /// Remaining Guard after Commitment Exposure (`post_action_guard`) when a combat technique is active.
    pub post_action_guard: Option<i32>,
    /// Structural Commitment Exposure incurred by the planned strike/control (`0` for Intercept/Maneuver).
    pub commitment_exposure: i32,
    /// True when an `OuterEdge` strike has lower `R_eff` than the defender and triggers `ReachBlitzStopHit`.
    pub reach_blitz_warning: bool,
    /// True when the planned technique is disallowed in the current `MeasureBand` / `GroundRole`.
    pub measure_illegal: bool,
}

impl PlannedCombatActionState {
    /// Canonical `CombatTechniqueId::as_str()` code when a combat technique is active.
    #[must_use]
    pub fn technique_code(&self) -> Option<&'static str> {
        self.technique.map(CombatTechniqueId::as_str)
    }

    /// Human-readable technique name when a combat technique is active.
    #[must_use]
    pub fn technique_name(&self) -> Option<&'static str> {
        self.technique.map(|t| t.spec().name)
    }
}

impl Default for PlannedCombatActionState {
    fn default() -> Self {
        Self {
            technique: None,
            combat_mode: CombatTabMode::Melee,
            triad: Triad::new(7, 7, 7),
            p_eff: 0,
            effective_tc: None,
            valid: true,
            archetype_label: None,
            morale_state: MoraleState::Steady,
            posture: CombatPostureMode::Neutral,
            measure: MeasureBand::Pocket,
            opening: OpeningTier::None,
            martial_style: None,
            style_access: TechniqueAccessStatus::Unlocked,
            post_action_guard: None,
            commitment_exposure: 0,
            reach_blitz_warning: false,
            measure_illegal: false,
        }
    }
}

/// Active WebRTC peer connection and optional `satya-chat-dc` DataChannel for a remote participant.
pub struct PeerEntry {
    /// Browser `RTCPeerConnection` instance for this remote peer.
    pub pc: RtcPeerConnection,
    /// Optional `RTCDataChannel` opened with this remote peer.
    pub dc: Option<RtcDataChannel>,
    /// Whether `setRemoteDescription` has completed on `pc`.
    pub remote_desc_set: bool,
    /// Remote ICE candidate JSON payloads received before `setRemoteDescription` completed.
    pub pending_ice_candidates: Vec<String>,
    /// Client timestamp (`Date::now()`) of the last accepted `SignalingOffer` from this peer.
    pub last_offer_at_ms: f64,
}

impl PeerEntry {
    /// Detaches event handlers and closes the underlying DataChannel and `RTCPeerConnection`.
    pub fn close(self) {
        if let Some(dc) = self.dc {
            dc.close();
        }
        self.pc.set_onicecandidate(None);
        self.pc.set_ontrack(None);
        self.pc.set_ondatachannel(None);
        self.pc.close();
    }
}

/// Dock/float/collapse state for one collapsible workspace pane (`Chat`, `Ttrpg`, or `Webcam`).
#[derive(Debug, Clone, Copy, Default)]
pub struct WorkspacePaneState {
    /// Whether this pane is currently detached as a floating overlay frame.
    pub floating: bool,
    /// Whether this pane is collapsed to `#right-drawer-rails`.
    pub collapsed: bool,
    /// Saved viewport-clamped `(left_px, top_px)` position while floating.
    pub float_pos_px: Option<(f64, f64)>,
}

/// Workspace drawer, floating overlay, z-order, and splitter-resize layout state.
#[derive(Debug, Clone, Copy)]
pub struct WorkspaceLayoutState {
    /// Per-pane state indexed by [`FloatingPaneKind::index`] (`[Chat, Ttrpg, Webcam]`).
    pub panes: [WorkspacePaneState; 3],
    /// Number of vertical columns in `#video-grid` (`1` or `2` — capped at most 2 columns).
    pub webcam_columns: u8,
    /// Active pointer drag `(pane, offset_x_px, offset_y_px)` while dragging a floating pane header.
    pub active_pane_drag: Option<(FloatingPaneKind, f64, f64)>,
    /// Stacking z-order of floating workspace panes (`index 2` = topmost, rendered at `z-index: 97`).
    pub floating_z_order: [FloatingPaneKind; 3],
    /// Whether the user is currently dragging `#workspace-col-splitter` to resize `#notebook-column` vs `#center-column`.
    pub column_resizing: bool,
    /// Whether the user is currently dragging `#center-row-splitter` to resize `#chat-card` vs `#ttrpg-drawer`.
    pub center_row_resizing: bool,
    /// Active custom Session Chat height percentage (`20.0..=82.0`) when set via `#center-row-splitter`.
    pub center_chat_height_pct: Option<f64>,
}

impl Default for WorkspaceLayoutState {
    fn default() -> Self {
        Self {
            panes: [WorkspacePaneState::default(); 3],
            webcam_columns: 1,
            active_pane_drag: None,
            floating_z_order: [
                FloatingPaneKind::Chat,
                FloatingPaneKind::Ttrpg,
                FloatingPaneKind::Webcam,
            ],
            column_resizing: false,
            center_row_resizing: false,
            center_chat_height_pct: None,
        }
    }
}

impl WorkspaceLayoutState {
    /// Returns shared state for `kind`.
    #[must_use]
    pub const fn pane(&self, kind: FloatingPaneKind) -> &WorkspacePaneState {
        &self.panes[kind.index()]
    }

    /// Returns mutable state for `kind`.
    pub const fn pane_mut(&mut self, kind: FloatingPaneKind) -> &mut WorkspacePaneState {
        &mut self.panes[kind.index()]
    }
}

/// Active local camera/mic, WebRTC peer mesh, and prosody audio monitor handles.
#[derive(Default)]
pub struct WebRtcMediaState {
    /// Local camera/microphone `MediaStream` captured via `getUserMedia`.
    pub local_stream: Option<MediaStream>,
    /// Whether the local microphone track is currently muted.
    pub audio_muted: bool,
    /// Whether the local camera video track is currently muted.
    pub video_muted: bool,
    /// Active WebRTC peer connections keyed by remote `user_id`.
    pub peers: HashMap<String, PeerEntry>,
    /// Active browser `AudioContext` driving the `250ms` WebAudio RMS prosody sampler.
    pub prosody_audio_ctx: Option<AudioContext>,
    /// Active `window.setInterval` handle (`i32`) for the `250ms` prosody sampler.
    pub prosody_interval_id: Option<i32>,
    /// Dynamic ICE (`STUN`/`TURN`) servers fetched from `GET /api/sessions/:id/ice-servers`.
    pub ice_servers: Vec<satya_schema::IceServerEntry>,
    /// Session ID for which `ice_servers` was most recently loaded.
    pub ice_loaded_for_session: Option<String>,
    /// Whether at least one `turn:`/`turns:` relay is available for the active session.
    pub turn_available: bool,
    /// User toggle enforcing `iceTransportPolicy: "relay"` when TURN is available (IP privacy).
    pub relay_only: bool,
    /// Whether the user acknowledged the public-host STUN IP-disclosure notice.
    pub p2p_ip_consent_accepted: bool,
    /// Selected video quality preset (`"portrait_360p"`, `"standard_480p"`, `"audio_only"`).
    pub video_quality_preset: String,
    /// Server-recommended video max width (`480` default).
    pub recommended_video_max_width: u32,
    /// Server-recommended video max height (`360` default).
    pub recommended_video_max_height: u32,
    /// Server-recommended video max framerate (`18` default).
    pub recommended_video_max_fps: u32,
    /// Server-recommended video sender max bitrate in bps (`350_000` default).
    pub recommended_video_max_bitrate_bps: u32,
}

/// Active session signaling `WebSocket` and automatic reconnect backoff state.
#[derive(Default)]
pub struct WsConnectionState {
    /// Active browser `WebSocket` connection to `/ws/session`.
    pub ws: Option<WebSocket>,
    /// Number of consecutive automatic WebSocket reconnect attempts for the active session.
    pub reconnect_attempts: u32,
    /// Set to `true` on explicit leave/logout to suppress automatic WebSocket reconnection.
    pub reconnect_suppressed: bool,
    /// Prevents scheduling duplicate overlapping WebSocket reconnect timers.
    pub reconnect_scheduled: bool,
    /// Monotonic connection generation counter preventing stale sockets or ticket fetches from clobbering newer connections.
    pub connect_generation: u64,
    /// Timestamp (`js_sys::Date::now()`) when the active socket reached `OPEN`, used to detect rapid disconnect flapping.
    pub opened_at_ms: Option<f64>,
}

/// Browser-side Google OAuth (`drive.file`) & Picker credentials.
#[derive(Debug, Clone, Default)]
pub struct GoogleDriveAuthState {
    /// Whether the current user has linked a Google account (`drive.file` scope).
    pub linked: bool,
    /// Ephemeral browser-side Google OAuth 2.0 `drive.file` access token.
    pub access_token: Option<String>,
    /// Optional Google Cloud OAuth 2.0 Web Client ID loaded from `/api/auth/google/status` or user input.
    pub oauth_client_id: Option<String>,
    /// Optional Google Cloud Picker API Key loaded from `/api/auth/google/status` or user input.
    pub picker_api_key: Option<String>,
}

/// Progressive-disclosure Campaign & Session lobby selection, directory search, and join requests.
#[derive(Debug, Clone, Default)]
pub struct LobbyUiState {
    /// Active lobby scope toggle (`Mine` vs `Search`).
    pub scope: LobbyScope,
    /// Current progressive-disclosure wizard step (`ChooseCampaign` -> `ChooseSession` -> `TakeAction`).
    pub step: LobbyStep,
    /// Selected user ID when viewing directory search results.
    pub selected_directory_user_id: Option<String>,
    /// Active campaign-column selection in the lobby.
    pub selected_campaign_key: CampaignSelectionKey,
    /// Active session-column selection in the lobby.
    pub selected_session_key: SessionSelectionKey,
    /// Whether the collapsible Requests tray in the lobby is currently open.
    pub requests_tray_open: bool,
    /// Whether the optional invite-password input is expanded in Row 2 (`Request to Join` view).
    pub show_join_password_box: bool,
    /// Most recent GM directory search response (`GET /api/directory/search`).
    pub directory_results: Option<DirectorySearchResponse>,
    /// Incoming join requests awaiting this GM's decision (`GET /api/join-requests/incoming`).
    pub incoming_join_requests: Vec<JoinRequestRecord>,
    /// Outbound join requests submitted by this user (`GET /api/join-requests/mine`).
    pub my_join_requests: Vec<JoinRequestRecord>,
}

impl LobbyUiState {
    /// Resets transient lobby navigation selections back to step 1 while preserving loaded lists.
    pub fn reset_selection(&mut self) {
        self.scope = LobbyScope::Mine;
        self.step = LobbyStep::ChooseCampaign;
        self.selected_directory_user_id = None;
        self.selected_campaign_key = CampaignSelectionKey::None;
        self.selected_session_key = SessionSelectionKey::None;
        self.requests_tray_open = false;
        self.show_join_password_box = false;
    }
}

/// Client-side state managed in Rust/Wasm across the session lifecycle.
pub struct SatyaWasmState {
    /// Active bearer authentication token (`satya_tok_<uuid>`) if logged in.
    pub auth_token: Option<String>,
    /// Authenticated user profile returned by `/api/auth/login` or `/api/auth/register`.
    pub user: Option<AuthSuccessResponse>,
    /// Active session room ID if currently connected to a session.
    pub session_id: Option<String>,
    /// Business mode (`TTRPG` or `MEETING`) of the active or selected session.
    pub session_mode: SessionMode,
    /// Single-session WebSocket join token (`join_<uuid>`) for the active session.
    pub join_token: Option<String>,
    /// Full [`Participant`] record for the local user in the active session.
    pub self_participant: Option<Participant>,
    /// Current session participant roster synchronized via `ROSTER_SYNC`.
    pub roster: Vec<Participant>,
    /// Active session signaling `WebSocket` and reconnect state.
    pub ws_conn: WsConnectionState,
    /// Local media stream, WebRTC peer mesh, and prosody audio monitor handles.
    pub media: WebRtcMediaState,
    /// Timestamp (`Date::now()`) when the user started typing the current chat message.
    pub typing_started_at_ms: Option<f64>,
    /// Peak WebAudio RMS energy observed during the current speaking turn window.
    pub rms_peak: f32,
    /// Cumulative sum of WebAudio RMS energy samples during the current window.
    pub rms_sum: f32,
    /// Number of WebAudio RMS energy samples collected during the current window.
    pub rms_samples: u32,
    /// Up/Down arrow history buffer for the Session Chat input box (`#chat-input`).
    pub chat_history: crate::chat_cmd::ChatInputHistory,
    /// Selected private recipient `user_id`s in the vertical chat user list (empty = `BROADCAST` selected).
    pub selected_recipients: Vec<String>,
    /// Currently selected mutually exclusive [`ChannelContext`] toggle in the chat input bar.
    pub active_channel_context: ChannelContext,
    /// Currently active tab in the 11-tab Left Tabletop Notebook.
    pub active_notebook_tab: NotebookTab,
    /// Docked/floating/collapsed pane states, z-order, and splitter layout metrics.
    pub layout: WorkspaceLayoutState,
    /// Current Satya combat round counter in the Combat Tracker tab.
    pub combat_round: u32,
    /// Current Satya Action-Count (Tick) clock in the Combat Tracker tab.
    pub combat_tick: u32,
    /// Authoritative server `CombatantTickEntry` rows received for the active session.
    pub combat_combatants: Vec<satya_schema::CombatantTickEntry>,
    /// Local UI mirror of whether autonomous AI Player rallies are currently paused.
    pub ai_rally_paused: bool,
    /// Local UI mirror of the per-round autonomous AI rally limit (`1..=10`).
    pub ai_rally_max_rounds: u32,
    /// Browser-side Google OAuth & Picker state.
    pub google: GoogleDriveAuthState,
    /// Cached `GM_ONLY` documents visible to the current user in the active session.
    pub gm_documents: Vec<GmDocumentRecord>,
    /// Cached persistent and session-scoped GM memory notes for the active session/campaign.
    pub gm_memories: Vec<GmMemoryNoteRecord>,
    /// Whether the user has executed a GM Archivist omnisearch (`#gm-omnisearch-results`) in the current view.
    pub gm_omnisearch_active: bool,
    /// Cached NPC entries for the `NPC List` tab (`#notebook-pane-npcs`).
    pub session_npcs: Vec<SessionNpcEntry>,
    /// Currently selected NPC `character_id` in the `NPC List` tab.
    pub selected_npc_id: Option<String>,
    /// Whether the current viewer is allowed to see GM-only NPC secrets (`true` for GM or in Solo/AI mode; `false` for non-GM players when a human GM runs the session).
    pub viewer_can_see_gm_secrets: bool,
    /// Interactive state for the Character Creation Wizard notebook tab (`#notebook-pane-wizard`).
    pub wizard: crate::wasm_client::wizard::CharacterWizardState,
    /// Interactive state for the 4-Category Equipment Builder notebook tab (`#notebook-pane-equipment`).
    pub equipment_builder: crate::wasm_client::equipment_builder::EquipmentBuilderState,
    /// Interactive state for the Character Sheet / Status notebook tab (`#notebook-pane-character`).
    pub character_sheet: crate::wasm_client::character_sheet::CharacterSheetState,
    /// Whether the Outcome Distribution Graph breakdown table in `#ttrpg-odds-readout` is expanded.
    pub ttrpg_odds_table_expanded: bool,
    /// Planned Action Mode and `T / C / F` allocation synchronized between Task Resolution and Combat Tracker.
    pub planned_combat_action: PlannedCombatActionState,
    /// Rich Melee/Ranged workbench selections inside `#notebook-pane-combat`.
    pub combat_workbench: CombatWorkbenchState,
    /// Solo Co-GM optional Spoiler Shield (`false` by default = full Co-GM access; `true` = player-safe view).
    pub solo_spoiler_shield: bool,
    /// Active campaign pack name reported by `/api/sessions/:id/npcs` (e.g. `"awakened"`).
    pub campaign_pack_name: String,
    /// Universal starter NPC catalog returned by `/api/sessions/:id/npcs`.
    pub campaign_npcs: Vec<SessionNpcEntry>,
    /// Campaign lore chapter catalog currently available to this viewer.
    pub campaign_lore_catalog: Vec<CampaignLoreChapterSummary>,
    /// Active source mode in the unified `Rules & Lore` reader (`Rules` or `CampaignLore`).
    pub reader_source_mode: ReaderSourceMode,
    /// Cached hits from the most recent GM Archivist omnisearch query.
    pub last_omnisearch_hits: Vec<GmLookupHit>,
    /// Item ID currently displayed inside `#gm-archivist-modal`, if open.
    pub archivist_modal_item_id: Option<String>,
    /// Campaigns owned by the authenticated caller (`GET /api/campaigns`).
    pub my_campaigns: Vec<CampaignSummary>,
    /// Saved sessions in which the caller has participated or hosted (`GET /api/sessions/saved`).
    pub saved_sessions: Vec<SavedSessionSummary>,
    /// Progressive-disclosure lobby navigation, directory search, and join request state.
    pub lobby: LobbyUiState,
    /// Per-user quota usage and limits (`GET /api/auth/quotas`).
    pub quota_usage: Option<AccountQuotaUsage>,
    /// Account-level notification WebSocket (`/ws/notifications`).
    pub notifications_ws: Option<WebSocket>,
    /// Whether the header notifications popover is currently expanded.
    pub notifications_popover_open: bool,
    /// Opt-in `Settings -> Advanced` toggle controlling visibility of the deployment-admin Apache Iggy notebook tab.
    pub show_iggy_tab: bool,
    /// Client-side Guided Combat Tutorial / Walkthrough Simulator state.
    pub tutorial: crate::wasm_client::tutorial::TutorialPlaybackState,
}

impl SatyaWasmState {
    /// Returns `true` when connected to an active session as a read-only `Observer`.
    #[must_use]
    pub fn is_active_observer(&self) -> bool {
        self.session_id.is_some()
            && self
                .self_participant
                .as_ref()
                .is_some_and(|p| p.role == satya_schema::SessionRole::Observer)
    }
}

impl Default for SatyaWasmState {
    fn default() -> Self {
        Self {
            auth_token: None,
            user: None,
            session_id: None,
            session_mode: SessionMode::Ttrpg,
            join_token: None,
            self_participant: None,
            roster: Vec::new(),
            ws_conn: WsConnectionState::default(),
            media: WebRtcMediaState::default(),
            typing_started_at_ms: None,
            rms_peak: 0.0,
            rms_sum: 0.0,
            rms_samples: 0,
            chat_history: crate::chat_cmd::ChatInputHistory::new(),
            selected_recipients: Vec::new(),
            active_channel_context: ChannelContext::InCharacter,
            active_notebook_tab: NotebookTab::Maps,
            layout: WorkspaceLayoutState::default(),
            combat_round: 1,
            combat_tick: 0,
            combat_combatants: Vec::new(),
            ai_rally_paused: false,
            ai_rally_max_rounds: 5,
            google: GoogleDriveAuthState::default(),
            gm_documents: Vec::new(),
            gm_memories: Vec::new(),
            gm_omnisearch_active: false,
            session_npcs: Vec::new(),
            selected_npc_id: None,
            viewer_can_see_gm_secrets: false,
            wizard: crate::wasm_client::wizard::CharacterWizardState::default(),
            equipment_builder:
                crate::wasm_client::equipment_builder::EquipmentBuilderState::default(),
            character_sheet: crate::wasm_client::character_sheet::CharacterSheetState::default(),
            ttrpg_odds_table_expanded: false,
            planned_combat_action: PlannedCombatActionState::default(),
            combat_workbench: CombatWorkbenchState::default(),
            solo_spoiler_shield: false,
            campaign_pack_name: "awakened".to_string(),
            campaign_npcs: Vec::new(),
            campaign_lore_catalog: Vec::new(),
            reader_source_mode: ReaderSourceMode::Rules,
            last_omnisearch_hits: Vec::new(),
            archivist_modal_item_id: None,
            my_campaigns: Vec::new(),
            saved_sessions: Vec::new(),
            lobby: LobbyUiState::default(),
            quota_usage: None,
            notifications_ws: None,
            notifications_popover_open: false,
            show_iggy_tab: false,
            tutorial: crate::wasm_client::tutorial::TutorialPlaybackState::default(),
        }
    }
}

thread_local! {
    static CLIENT_STATE: Rc<RefCell<SatyaWasmState>> = Rc::new(RefCell::new(SatyaWasmState::default()));
}

/// Executes a closure `f` with shared read-only access to the thread-local [`SatyaWasmState`].
pub fn with_state<F, R>(f: F) -> R
where
    F: FnOnce(&SatyaWasmState) -> R,
{
    CLIENT_STATE.with(|cell| f(&cell.borrow()))
}

/// Executes a closure `f` with exclusive mutable access to the thread-local [`SatyaWasmState`].
pub fn with_state_mut<F, R>(f: F) -> R
where
    F: FnOnce(&mut SatyaWasmState) -> R,
{
    CLIENT_STATE.with(|cell| f(&mut cell.borrow_mut()))
}
