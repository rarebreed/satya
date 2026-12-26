//! Pure-Rust TTRPG session enums, Combat Workbench state, Lobby state keys, and Tutorial data models (`satya-ui-core`).

use crate::character_state::CharacterSheetState;
use satya_engine::{
    CombatPostureMode, CombatTechniqueId, GroundRole, MartialStyleId, MeasureBand, MeleeWeaponId,
    MoraleState, OpeningTier, TechniqueAccessStatus, Triad, WeaponGripMode,
};
use satya_schema::{
    ChatMessageEvent, CombatantTickEntry, GmMapUpdateRequest, Participant, ParticipantKind,
    SessionNpcEntry, SessionRole, TtrpgMechanicsEvent,
};

satya_schema::define_flexible_wire_enum! {
    /// Canonical 11 tabs inside the Left Tabbed Notebook (`#tabletop-canvas-card`).
    #[derive(Default)]
    pub enum NotebookTab [count = 11] {
        #[default]
        Maps => ("maps", "Maps"),
        Dice => ("dice", "Dice"),
        Model => ("model", "Models"),
        Character => ("character", "Character Sheet"),
        Wizard => ("wizard", "Character Wizard"),
        Equipment => ("equipment", "Equipment"),
        Npcs => ("npcs", "NPCs"),
        Combat => ("combat", "Combat"),
        Rules => ("rules", "Rules"),
        Docs => ("docs", "Campaign"),
        Iggy => ("iggy", "Apache Iggy, Topics & PyLance"),
    }
}

impl NotebookTab {
    /// DOM/data attribute tab slug (`"maps"`, `"dice"`, ...).
    #[must_use]
    pub const fn slug(self) -> &'static str {
        self.code()
    }

    /// DOM `<button>` element ID for this tab.
    #[must_use]
    pub const fn btn_id(self) -> &'static str {
        match self {
            Self::Maps => "tab-btn-maps",
            Self::Dice => "tab-btn-dice",
            Self::Model => "tab-btn-model",
            Self::Character => "tab-btn-character",
            Self::Wizard => "tab-btn-wizard",
            Self::Equipment => "tab-btn-equipment",
            Self::Npcs => "tab-btn-npcs",
            Self::Combat => "tab-btn-combat",
            Self::Rules => "tab-btn-rules",
            Self::Docs => "tab-btn-docs",
            Self::Iggy => "tab-btn-iggy",
        }
    }

    /// DOM pane container element ID for this tab.
    #[must_use]
    pub const fn pane_id(self) -> &'static str {
        match self {
            Self::Maps => "notebook-pane-maps",
            Self::Dice => "notebook-pane-dice",
            Self::Model => "notebook-pane-model",
            Self::Character => "notebook-pane-character",
            Self::Wizard => "notebook-pane-wizard",
            Self::Equipment => "notebook-pane-equipment",
            Self::Npcs => "notebook-pane-npcs",
            Self::Combat => "notebook-pane-combat",
            Self::Rules => "notebook-pane-rules",
            Self::Docs => "notebook-pane-docs",
            Self::Iggy => "notebook-pane-iggy",
        }
    }

    /// Returns a crisp `14×14` `currentColor` inline SVG icon for this tab.
    #[must_use]
    pub const fn icon_svg(self) -> &'static str {
        match self {
            Self::Maps => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="1 6 1 22 8 18 16 22 23 18 23 2 16 6 8 2 1 6"/><line x1="8" y1="2" x2="8" y2="18"/><line x1="16" y1="6" x2="16" y2="22"/></svg>"#
            }
            Self::Dice => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="12 2 21 7 21 17 12 22 3 17 3 7"/><polyline points="12 2 12 8 21 7"/><polyline points="12 8 3 7"/><polyline points="12 8 7 16 17 16 12 8"/><line x1="7" y1="16" x2="3" y2="17"/><line x1="17" y1="16" x2="21" y2="17"/><line x1="7" y1="16" x2="12" y2="22"/><line x1="17" y1="16" x2="12" y2="22"/></svg>"#
            }
            Self::Model => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z"/><polyline points="3.27 6.96 12 12.01 20.73 6.96"/><line x1="12" y1="22.08" x2="12" y2="12"/></svg>"#
            }
            Self::Character => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="9" cy="10" r="2.2"/><path d="M5.5 16.5a3.5 3.5 0 0 1 7 0"/><line x1="14.5" y1="9" x2="18.5" y2="9"/><line x1="14.5" y1="13" x2="18.5" y2="13"/></svg>"#
            }
            Self::Wizard => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m15 4-1 2 2 1-2 1 1 2-2-1-1 2-1-2-2 1 1-2-2-1 2-1-1-2 2 1 1-2 1 2z"/><path d="m3 21 9-9"/></svg>"#
            }
            Self::Equipment => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z"/></svg>"#
            }
            Self::Npcs => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="3.5"/><path d="M22 21v-2a4 4 0 0 0-3-3.87"/><path d="M16 3.13a3.5 3.5 0 0 1 0 6.75"/></svg>"#
            }
            Self::Combat => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="14.5 17.5 3 6 3 3 6 3 17.5 14.5"/><line x1="13" y1="19" x2="19" y2="13"/><line x1="16" y1="16" x2="20" y2="20"/><line x1="19" y1="21" x2="21" y2="19"/><polyline points="14.5 6.5 18 3 21 3 21 6 17.5 9.5"/><line x1="5" y1="14" x2="9" y2="18"/><line x1="7" y1="17" x2="4" y2="20"/><line x1="3" y1="19" x2="5" y2="21"/></svg>"#
            }
            Self::Rules => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2 3h6a4 4 0 0 1 4 4v14a3 3 0 0 0-3-3H2z"/><path d="M22 3h-6a4 4 0 0 0-4 4v14a3 3 0 0 1 3-3h7z"/></svg>"#
            }
            Self::Docs => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><polygon points="16.24 7.76 14.12 14.12 7.76 16.24 9.88 9.88 16.24 7.76"/></svg>"#
            }
            Self::Iggy => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><ellipse cx="12" cy="5" rx="9" ry="3"/><path d="M3 5v14c0 1.66 4 3 9 3s9-1.34 9-3V5"/><path d="M3 12c0 1.66 4 3 9 3s9-1.34 9-3"/></svg>"#
            }
        }
    }

    /// Parses a tab slug (`"maps"`, `"dice"`, ...) into [`NotebookTab`].
    #[must_use]
    pub fn from_slug(slug: &str) -> Option<Self> {
        let trimmed = slug.trim();
        Self::ALL.into_iter().find(|t| t.slug() == trimmed)
    }

    /// Resolves a requested Notebook tab slug, falling back to [`Self::Maps`] for unknown slugs
    /// or when [`Self::Iggy`] is disabled via `Settings -> Advanced`.
    #[must_use]
    pub fn resolve(tab_id: &str, show_iggy_tab: bool) -> Self {
        match Self::from_slug(tab_id) {
            Some(Self::Iggy) if !show_iggy_tab => Self::Maps,
            Some(tab) => tab,
            None => Self::Maps,
        }
    }
}

satya_schema::define_wire_enum! {
    /// Active content source in the unified `Rules & Lore` reader (`#notebook-pane-rules`).
    #[derive(Default)]
    pub enum ReaderSourceMode {
        #[default]
        Rules => ("RULES", "TTRPG Rules Book"),
        CampaignLore => ("CAMPAIGN_LORE", "Campaign Lore (Awakened)"),
    }
}

/// Returns `true` when the active session role holds human GM / Solo Co-GM / Host authority.
#[must_use]
pub const fn is_session_gm_role(role: Option<SessionRole>) -> bool {
    matches!(role, Some(r) if r.is_human_gm_or_co_gm())
}

/// Resolves a requested Notebook tab slug, falling back to `"maps"` for unknown slugs
/// or when `"iggy"` is disabled via `Settings -> Advanced`.
#[must_use]
pub fn resolve_notebook_tab_target(tab_id: &str, show_iggy_tab: bool) -> &'static str {
    NotebookTab::resolve(tab_id, show_iggy_tab).slug()
}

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

satya_schema::define_flexible_wire_enum! {
    /// Active workbench mode inside `#notebook-pane-combat` (`Melee` vs. `Ranged`).
    #[derive(Default)]
    pub enum CombatTabMode {
        #[default]
        Melee => ("melee", "Melee"),
        Ranged => ("ranged", "Ranged"),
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

/// Returns `true` when offline (`session_id.is_none()`), or when the viewer is `GM`/`Host`/`AiGm`;
/// always returns `false` for `Observer` or for a non-GM `Player` when a Human GM is in the roster;
/// for `SoloGm` or empty-roster fallback, defers to server/shield-adjusted `fallback` (`viewer_can_see_gm_secrets`).
#[must_use]
pub fn can_viewer_see_npc_secrets(
    session_id: Option<&str>,
    self_part: Option<&Participant>,
    roster: &[Participant],
    fallback: bool,
) -> bool {
    if session_id.is_none() {
        return true;
    }
    if let Some(me) = self_part {
        if me.role == SessionRole::Observer {
            return false;
        }
        if matches!(
            me.role,
            SessionRole::Gm | SessionRole::Host | SessionRole::AiGm
        ) {
            return true;
        }
        if me.role == SessionRole::SoloGm {
            return fallback;
        }
    }
    if roster
        .iter()
        .any(|p| p.participant_kind == ParticipantKind::Human && p.role == SessionRole::Gm)
    {
        return false;
    }
    fallback
}

/// Selectable canonical combat walkthrough tracks shipped in `satya-web`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TutorialTrackId {
    #[default]
    StairwellMeleeGuide05,
    ParkingDeckFirefightGuide06,
}

impl TutorialTrackId {
    /// Canonical list of all available walkthrough tracks.
    pub const ALL: [Self; 2] = [
        Self::StairwellMeleeGuide05,
        Self::ParkingDeckFirefightGuide06,
    ];

    /// Parses a JS callback track slug (unknown slugs fall back to [`Self::StairwellMeleeGuide05`]).
    #[must_use]
    pub fn from_slug(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "parking_deck_firefight" | "parking_deck" | "guide06" | "guide6" => {
                Self::ParkingDeckFirefightGuide06
            }
            _ => Self::StairwellMeleeGuide05,
        }
    }

    /// Stable wire/DOM `<option>` value slug.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::StairwellMeleeGuide05 => "stairwell_melee",
            Self::ParkingDeckFirefightGuide06 => "parking_deck_firefight",
        }
    }

    /// Human-readable display title shown inside the Tutorial Wizard selector.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::StairwellMeleeGuide05 => "Guide 05 · Stairwell Melee Brawl (Ticks 0–44)",
            Self::ParkingDeckFirefightGuide06 => {
                "Guide 06 · Parking-Deck Firefight & Triage (Ticks 0–66)"
            }
        }
    }
}

/// Primary workspace panel visually spotlighted during a tutorial step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TutorialFocusTarget {
    #[default]
    Map,
    CombatTracker,
    CharacterSheet,
    Chat,
    TaskDrawer,
    MapAndChat,
}

impl TutorialFocusTarget {
    /// Returns the workspace element IDs highlighted with `.tutorial-spotlight` for this step.
    #[must_use]
    pub const fn spotlight_ids(self) -> &'static [&'static str] {
        match self {
            Self::Map | Self::CombatTracker | Self::CharacterSheet => &["tabletop-canvas-card"],
            Self::Chat => &["chat-card"],
            Self::TaskDrawer => &["ttrpg-drawer"],
            Self::MapAndChat => &["tabletop-canvas-card", "chat-card"],
        }
    }
}

/// Single deterministic timeline item rendered into `#chat-log` up to `step.chat_count`.
#[derive(Debug, Clone)]
pub enum TutorialChatItem {
    Chat(ChatMessageEvent),
    Mechanics(TtrpgMechanicsEvent),
    System(String),
}

/// Complete client-side UI state projected onto the Satya workspace for one tutorial step.
#[derive(Debug, Clone)]
pub struct TutorialStep {
    pub phase_badge: &'static str,
    pub title: &'static str,
    pub narrative_markdown: &'static str,
    pub hover_hint: &'static str,
    pub active_tab: NotebookTab,
    pub character_section: Option<&'static str>,
    pub focus_target: TutorialFocusTarget,
    pub map_snapshot: GmMapUpdateRequest,
    pub selected_token_id: Option<String>,
    pub combat_round: u32,
    pub combat_tick: u32,
    pub combatants: Vec<CombatantTickEntry>,
    pub session_npcs: Vec<SessionNpcEntry>,
    pub character_sheet: Option<CharacterSheetState>,
    pub planned_action: Option<PlannedCombatActionState>,
    pub drawer_skill_name: Option<&'static str>,
    pub drawer_skill_n: Option<usize>,
    pub drawer_control_c: Option<i32>,
    pub drawer_delta_ext: i32,
    pub chat_count: usize,
}

/// Full scripted walkthrough track containing a monotonically sliced chat timeline + ordered steps.
#[derive(Debug, Clone)]
pub struct TutorialTrack {
    pub id: TutorialTrackId,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub chat_timeline: Vec<TutorialChatItem>,
    pub steps: Vec<TutorialStep>,
}
