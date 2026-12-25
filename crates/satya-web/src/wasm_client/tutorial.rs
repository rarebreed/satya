//! Client-side Guided Combat Tutorial & Walkthrough Simulator (`#tutorial-wizard-modal`).
//!
//! Plays deterministic, non-interactive combat walkthrough tracks purely inside the browser
//! without needing an active WebSocket session or LLM backend. While active, each step:
//! - Updates miniature placements, stances, and facings on the 2D illustrated battlemap
//!   (with hover inspection auto-pinned so mousing over any token/cover/wall shows tooltips),
//! - Replays deterministic Session Chat & Mechanics cards up to that step,
//! - Flips Left Notebook tabs automatically between `Maps`, `Combat` (Tick clock), and
//!   `Character` (`STATUS` 13-zone trauma / fatigue / blood loss and `EQUIPMENT` hover diagram),
//! - Synchronizes `#ttrpg-drawer` (`T/C/F` pool & `2d20xN` cascade preview),
//! - Locks workspace clicks/edits via a document capture-phase event shield while keeping
//!   **hover tooltips**, **scrolling**, **read-only 2D battlemap pan/zoom**, the **Tutorial Wizard
//!   Modal**, and the **Settings / Logout Hamburger Menu** 100% responsive, and collapses the Web
//!   Cams column so the battlemap and chat have maximum room.

use crate::wasm_client::character_sheet::{CharacterSheetState, render_character_sheet};
use crate::wasm_client::chat_and_ttrpg::{
    append_system_notice, render_chat_event, render_mechanics_event_bubble_only,
    satya_update_cascade_preview,
};
use crate::wasm_client::combat_tracker::{
    render_combat_tracker, sync_character_sheet_conditions_locally,
};
use crate::wasm_client::dom::{
    document, escape_html, get_element, set_display, set_html, set_input_value, set_select_value,
    set_text,
};
use crate::wasm_client::map_2d_art_overlay::apply_battlemap_view_chrome;
use crate::wasm_client::map_3d::{mark_map_wgpu_dirty, refresh_map_dom_and_wgpu, with_map_ui_mut};
use crate::wasm_client::map_hover_inspect::refresh_inspect_popup_if_visible;
use crate::wasm_client::notebook::{NotebookTab, satya_select_notebook_tab};
use crate::wasm_client::state::{
    PlannedCombatActionState, SECONDS_PER_TICK, WorkspaceLayoutState, with_state, with_state_mut,
};
use crate::wasm_client::ttrpg_drawer_triad::satya_update_drawer_triad_preview;
use crate::wasm_client::tutorial_scripts::build_tutorial_track;
use crate::wasm_client::workspace_drawers::{
    FloatingPaneKind, clamp_floating_pane_position, extract_pointer_xy, is_interactive_drag_target,
    sync_workspace_drawers_dom, viewport_size_px,
};
use satya_schema::{
    ChatMessageEvent, CombatantTickEntry, GmMapUpdateRequest, SessionNpcEntry, TtrpgMechanicsEvent,
};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{Element, HtmlElement, KeyboardEvent};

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

/// Pre-tutorial workspace & DOM state preserved so Exiting Tutorial restores the screen intact.
#[derive(Debug, Clone)]
pub struct SavedWorkspaceSnapshot {
    pub auth_card_display: String,
    pub workspace_display: String,
    pub active_notebook_tab: NotebookTab,
    pub combat_round: u32,
    pub combat_tick: u32,
    pub combat_combatants: Vec<CombatantTickEntry>,
    pub session_npcs: Vec<SessionNpcEntry>,
    pub character_sheet: CharacterSheetState,
    pub planned_combat_action: PlannedCombatActionState,
    pub viewer_can_see_gm_secrets: bool,
    pub chat_log_html: String,
    pub chat_drawer_collapsed: bool,
    pub ttrpg_drawer_collapsed: bool,
    pub webcam_drawer_collapsed: bool,
    pub map_snapshot: GmMapUpdateRequest,
    pub map_selected_entity_id: Option<String>,
    pub map_view_battlemap: bool,
    pub map_camera_2d: satya_map_art::BattlemapCamera2d,
    pub map_inspect_mode_pinned: bool,
    pub map_show_fov_overlay: bool,
}

/// Runtime state of the Guided Combat Tutorial / Walkthrough Simulator.
#[derive(Debug, Clone, Default)]
pub struct TutorialPlaybackState {
    pub active: bool,
    pub track_id: TutorialTrackId,
    pub step_index: usize,
    pub minimized: bool,
    pub dragging: bool,
    pub drag_offset_x: f64,
    pub drag_offset_y: f64,
    pub modal_pos_px: Option<(f64, f64)>,
    pub saved: Option<SavedWorkspaceSnapshot>,
}

/// Returns `true` when client-side Tutorial Mode is currently locking workspace mutations.
#[must_use]
pub fn is_tutorial_mode_active() -> bool {
    with_state(|st| st.tutorial.active)
}

/// Pure event classification for the document capture-phase interaction shield:
/// passive pointer movement / hover / wheel scrolling MUST always pass through so
/// battlemap and Character Sheet tooltips work naturally.
#[must_use]
pub fn is_passive_hover_or_scroll_event(event_type: &str) -> bool {
    matches!(
        event_type,
        "mousemove" | "mouseover" | "mouseout" | "mouseenter" | "mouseleave" | "pointermove" | "wheel"
    )
}

const TUTORIAL_ALLOWED_TARGET_IDS: &[&str] = &[
    "tutorial-wizard-modal",
    "btn-hamburger-menu",
    "hamburger-menu-dropdown",
    "battlemap-overlay",
    "btn-map-zoom-in",
    "btn-map-zoom-out",
    "btn-map-reset-cam",
    "btn-map-controls-drawer-tab",
    "btn-collapse-map-controls",
];

const TUTORIAL_ALLOWED_TARGET_SELECTOR: &str = "#tutorial-wizard-modal, #btn-hamburger-menu, #hamburger-menu-dropdown, #battlemap-overlay, #btn-map-zoom-in, #btn-map-zoom-out, #btn-map-reset-cam, #btn-map-controls-drawer-tab, #btn-collapse-map-controls";

/// Applies the Guided Tutorial workspace drawer layout: expand Session Chat & Task Roller and
/// collapse the Web Cams column so the battlemap gets maximum horizontal room.
pub(crate) fn apply_tutorial_drawer_layout(layout: &mut WorkspaceLayoutState) {
    layout.pane_mut(FloatingPaneKind::Chat).collapsed = false;
    layout.pane_mut(FloatingPaneKind::Ttrpg).collapsed = false;
    layout.pane_mut(FloatingPaneKind::Webcam).collapsed = true;
}

/// Pure host-testable allowlist predicate checking whether an ancestor chain of element IDs
/// permits click/input interaction during Tutorial Mode.
#[must_use]
pub fn is_tutorial_allowed_target_id_chain(ancestor_ids: &[&str]) -> bool {
    ancestor_ids
        .iter()
        .any(|id| TUTORIAL_ALLOWED_TARGET_IDS.contains(id))
}

/// Computes bounded step cursor moves (`delta = -1` or `+1`) cleanly without underflow/overflow.
#[must_use]
pub fn step_tutorial_cursor(current: usize, total_steps: usize, delta: isize) -> usize {
    if total_steps == 0 {
        return 0;
    }
    let last = total_steps - 1;
    if delta < 0 {
        current.saturating_sub(delta.unsigned_abs()).min(last)
    } else {
        current.saturating_add(delta as usize).min(last)
    }
}

/// Formats the inner HTML of `#tutorial-wizard-modal` for `track` and current `st`.
#[must_use]
pub fn format_tutorial_wizard_html(track: &TutorialTrack, st: &TutorialPlaybackState) -> String {
    let total = track.steps.len().max(1);
    let idx = st.step_index.min(total - 1);
    let step = &track.steps[idx];

    let track_options: String = TutorialTrackId::ALL
        .into_iter()
        .map(|tid| {
            let sel = if tid == track.id { " selected" } else { "" };
            format!(
                r#"<option value="{}"{sel}>{}</option>"#,
                tid.slug(),
                escape_html(tid.title())
            )
        })
        .collect();

    let step_options: String = track
        .steps
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let sel = if i == idx { " selected" } else { "" };
            format!(
                r#"<option value="{i}"{sel}>Step {}/{total} · {}</option>"#,
                i + 1,
                escape_html(s.title)
            )
        })
        .collect();

    let body_html = if st.minimized {
        format!(
            r#"<div class="tutorial-wizard-compact-bar">
                <span class="pill pill-active">Step {}/{total} · {}</span>
                <span class="subtitle">{}</span>
            </div>"#,
            idx + 1,
            escape_html(step.phase_badge),
            escape_html(step.title)
        )
    } else {
        let narration_html = satya_rules_book::render_rules_markdown_to_html(step.narrative_markdown);
        format!(
            r#"<div class="tutorial-wizard-controls-row">
                <label class="tutorial-inline-select" for="tutorial-track-select">
                    <span>Scenario</span>
                    <select id="tutorial-track-select" onchange="window.satyaTutorialSelectTrack(this.value)">
                        {track_options}
                    </select>
                </label>
                <label class="tutorial-inline-select" for="tutorial-step-select">
                    <span>Jump To</span>
                    <select id="tutorial-step-select" onchange="window.satyaTutorialGoto(parseInt(this.value, 10))">
                        {step_options}
                    </select>
                </label>
            </div>
            <div class="tutorial-step-heading">
                <span class="pill pill-active">{badge}</span>
                <span class="pill pill-muted">Tab: {tab}</span>
                <span class="pill pill-muted">Tick {tick} ({sec:.2}s)</span>
            </div>
            <h3 class="tutorial-step-title">{title}</h3>
            <div class="tutorial-step-narration">{narration_html}</div>
            <div class="tutorial-hover-callout">
                <strong>Mouse-Over Tip:</strong> {hover}
            </div>"#,
            badge = escape_html(step.phase_badge),
            tab = escape_html(step.active_tab.label()),
            tick = step.combat_tick,
            sec = f64::from(step.combat_tick) * SECONDS_PER_TICK,
            title = escape_html(step.title),
            hover = escape_html(step.hover_hint),
        )
    };

    let prev_disabled = if idx == 0 { " disabled" } else { "" };
    let next_label = if idx + 1 >= total {
        "Finish ↺"
    } else {
        "Next →"
    };
    let next_onclick = if idx + 1 >= total {
        "window.satyaTutorialExit()"
    } else {
        "window.satyaTutorialNext()"
    };
    let min_label = if st.minimized { "Expand" } else { "Compact" };

    format!(
        r#"<div
            id="tutorial-wizard-header"
            class="tutorial-wizard-header"
            onmousedown="window.satyaTutorialStartDrag(event)"
        >
            <div class="tutorial-header-title">
                <span class="pill pill-active">GUIDED TUTORIAL</span>
                <span class="mono">Step {step_num}/{total}</span>
            </div>
            <div class="tutorial-header-actions">
                <button type="button" id="btn-tutorial-min" class="btn btn-sm btn-secondary" onclick="window.satyaTutorialToggleMinimize()">{min_label}</button>
                <button type="button" id="btn-tutorial-exit" class="btn btn-sm btn-danger" onclick="window.satyaTutorialExit()">Exit</button>
            </div>
        </div>
        <div id="tutorial-wizard-content" class="tutorial-wizard-content">
            {body_html}
        </div>
        <div class="tutorial-wizard-footer">
            <button type="button" id="btn-tutorial-prev" class="btn btn-sm btn-secondary" onclick="window.satyaTutorialPrev()"{prev_disabled}>← Back</button>
            <span class="subtitle">Read-only simulation · Drag/Wheel to pan & zoom map · Hover objects for tooltips · Menu ☰ for Appearance/Logout</span>
            <button type="button" id="btn-tutorial-next" class="btn btn-sm btn-accent" onclick="{next_onclick}">{next_label}</button>
        </div>"#,
        step_num = idx + 1,
    )
}

fn read_element_display(id: &str) -> String {
    get_element(id)
        .and_then(|el| el.dyn_into::<HtmlElement>().ok())
        .map(|el| el.style().get_property_value("display").unwrap_or_default())
        .unwrap_or_default()
}

fn toggle_css_class(el: &Element, class_token: &str, enable: bool) {
    let cur = el.class_name();
    let mut parts: Vec<&str> = cur.split_whitespace().filter(|c| *c != class_token).collect();
    if enable {
        parts.push(class_token);
    }
    el.set_class_name(&parts.join(" "));
}

fn clear_all_tutorial_spotlights() {
    for id in ["tabletop-canvas-card", "chat-card", "ttrpg-drawer"] {
        if let Some(el) = get_element(id) {
            toggle_css_class(&el, "tutorial-spotlight", false);
        }
    }
}

fn apply_tutorial_spotlight(target: TutorialFocusTarget) {
    clear_all_tutorial_spotlights();
    for id in target.spotlight_ids() {
        if let Some(el) = get_element(id) {
            toggle_css_class(&el, "tutorial-spotlight", true);
        }
    }
}

fn set_body_tutorial_class(active: bool) {
    let Some(body) = document().and_then(|d| d.body()) else {
        return;
    };
    let el: Element = body.into();
    toggle_css_class(&el, "tutorial-mode-active", active);
}

fn clear_chat_log_dom() {
    if let Some(log) = get_element("chat-log") {
        log.set_inner_html("");
    }
}

fn capture_workspace_snapshot() -> SavedWorkspaceSnapshot {
    let auth_card_display = read_element_display("auth-card");
    let workspace_display = read_element_display("workspace-panel");
    let chat_log_html = get_element("chat-log")
        .map(|el| el.inner_html())
        .unwrap_or_default();

    let (
        map_snapshot,
        map_selected_entity_id,
        map_view_battlemap,
        map_camera_2d,
        map_inspect_mode_pinned,
        map_show_fov_overlay,
    ) = with_map_ui_mut(|ui| {
        (
            ui.map.clone(),
            ui.selected_entity_id.clone(),
            ui.view_battlemap,
            ui.camera_2d.clone(),
            ui.inspect_mode_pinned,
            ui.show_fov_overlay,
        )
    });

    with_state(|st| SavedWorkspaceSnapshot {
        auth_card_display,
        workspace_display,
        active_notebook_tab: st.active_notebook_tab,
        combat_round: st.combat_round,
        combat_tick: st.combat_tick,
        combat_combatants: st.combat_combatants.clone(),
        session_npcs: st.session_npcs.clone(),
        character_sheet: st.character_sheet.clone(),
        planned_combat_action: st.planned_combat_action.clone(),
        viewer_can_see_gm_secrets: st.viewer_can_see_gm_secrets,
        chat_log_html,
        chat_drawer_collapsed: st.layout.pane(FloatingPaneKind::Chat).collapsed,
        ttrpg_drawer_collapsed: st.layout.pane(FloatingPaneKind::Ttrpg).collapsed,
        webcam_drawer_collapsed: st.layout.pane(FloatingPaneKind::Webcam).collapsed,
        map_snapshot,
        map_selected_entity_id,
        map_view_battlemap,
        map_camera_2d,
        map_inspect_mode_pinned,
        map_show_fov_overlay,
    })
}

fn restore_workspace_snapshot(snap: SavedWorkspaceSnapshot) {
    let restore_tab = snap.active_notebook_tab;
    let restore_chat_html = snap.chat_log_html.clone();
    let restore_view_battlemap = snap.map_view_battlemap;
    let auth_disp = if snap.auth_card_display.is_empty() {
        "block".to_string()
    } else {
        snap.auth_card_display.clone()
    };
    let ws_disp = if snap.workspace_display.is_empty() {
        "none".to_string()
    } else {
        snap.workspace_display.clone()
    };

    with_state_mut(|st| {
        st.active_notebook_tab = snap.active_notebook_tab;
        st.combat_round = snap.combat_round;
        st.combat_tick = snap.combat_tick;
        st.combat_combatants = snap.combat_combatants;
        st.session_npcs = snap.session_npcs;
        st.character_sheet = snap.character_sheet;
        st.planned_combat_action = snap.planned_combat_action.clone();
        st.viewer_can_see_gm_secrets = snap.viewer_can_see_gm_secrets;
        st.layout.pane_mut(FloatingPaneKind::Chat).collapsed = snap.chat_drawer_collapsed;
        st.layout.pane_mut(FloatingPaneKind::Ttrpg).collapsed = snap.ttrpg_drawer_collapsed;
        st.layout.pane_mut(FloatingPaneKind::Webcam).collapsed = snap.webcam_drawer_collapsed;
    });
    set_select_value("ttrpg-combat-posture", snap.planned_combat_action.posture.code());
    set_select_value("ttrpg-melee-measure", snap.planned_combat_action.measure.code());
    set_select_value("ttrpg-melee-opening", snap.planned_combat_action.opening.code());
    set_select_value(
        "ttrpg-martial-style",
        snap.planned_combat_action
            .martial_style
            .map(|s| s.code())
            .unwrap_or(""),
    );

    with_map_ui_mut(|ui| {
        ui.map = snap.map_snapshot;
        ui.selected_entity_id = snap.map_selected_entity_id;
        ui.view_battlemap = snap.map_view_battlemap;
        ui.camera_2d = snap.map_camera_2d;
        ui.camera_2d.clear_drag();
        ui.inspect_mode_pinned = snap.map_inspect_mode_pinned;
        ui.show_fov_overlay = snap.map_show_fov_overlay;
        ui.hover_inspection = None;
        ui.hovered_point_m = None;
        ui.hovered_cell = None;
        ui.recompute_overlays();
    });

    set_display("auth-card", &auth_disp);
    set_display("workspace-panel", &ws_disp);
    set_html("chat-log", &restore_chat_html);
    sync_workspace_drawers_dom();
    satya_select_notebook_tab(restore_tab.slug().to_string());
    let (round, tick) = with_state(|st| (st.combat_round, st.combat_tick));
    set_text(
        "combat-round-pill",
        &format!(
            "Window {round} · Tick {tick} ({:.2}s)",
            f64::from(tick) * SECONDS_PER_TICK
        ),
    );
    render_combat_tracker();
    render_character_sheet();
    sync_character_sheet_conditions_locally();
    apply_battlemap_view_chrome(restore_view_battlemap);
    mark_map_wgpu_dirty();
    refresh_map_dom_and_wgpu();
    refresh_inspect_popup_if_visible();
}

/// Applies the current `(track_id, step_index)` snapshot across Map, Tabs, Character Sheet,
/// Combat Tracker, Task Drawer, Chat, and the Wizard Modal.
pub(crate) fn apply_current_tutorial_step() {
    apply_tutorial_step(false);
}

fn apply_tutorial_step(reset_camera: bool) {
    let (active, track_id, step_idx) =
        with_state(|st| (st.tutorial.active, st.tutorial.track_id, st.tutorial.step_index));
    if !active {
        return;
    }

    let track = build_tutorial_track(track_id);
    if track.steps.is_empty() {
        return;
    }
    let idx = step_idx.min(track.steps.len() - 1);
    if idx != step_idx {
        with_state_mut(|st| st.tutorial.step_index = idx);
    }
    let step = &track.steps[idx];

    with_state_mut(|st| {
        st.combat_round = step.combat_round;
        st.combat_tick = step.combat_tick;
        st.combat_combatants = step.combatants.clone();
        st.session_npcs = step.session_npcs.clone();
        st.viewer_can_see_gm_secrets = true;
        if let Some(sheet) = &step.character_sheet {
            let mut next_sheet = sheet.clone();
            if let Some(sec) = step.character_section {
                next_sheet.section_filter = sec.to_string();
            }
            st.character_sheet = next_sheet;
        } else if let Some(sec) = step.character_section {
            st.character_sheet.section_filter = sec.to_string();
        }
        if let Some(planned) = &step.planned_action {
            st.planned_combat_action = planned.clone();
        }
    });

    // Ensure illustrated 2D battlemap + auto-pinned hover inspection so hovering/panning/zooming works immediately.
    with_map_ui_mut(|ui| {
        let prev_board = ui.map.board_size_m();
        ui.map = step.map_snapshot.clone();
        let next_board = ui.map.board_size_m();
        if reset_camera
            || (prev_board.0 - next_board.0).abs() > 1e-3
            || (prev_board.1 - next_board.1).abs() > 1e-3
        {
            ui.camera_2d.reset_for_board(next_board);
        } else {
            ui.camera_2d.clamp_pan(next_board);
            ui.camera_2d.clear_drag();
        }
        ui.selected_entity_id = step.selected_token_id.clone();
        ui.view_battlemap = true;
        ui.inspect_mode_pinned = true;
        ui.show_fov_overlay = false;
        ui.hover_inspection = None;
        ui.recompute_overlays();
    });
    apply_battlemap_view_chrome(true);
    mark_map_wgpu_dirty();
    refresh_map_dom_and_wgpu();
    refresh_inspect_popup_if_visible();

    // Update Notebook tab, Combat Tracker, Character Sheet, and Task Drawer readouts.
    satya_select_notebook_tab(step.active_tab.slug().to_string());
    set_text(
        "combat-round-pill",
        &format!(
            "Window {} · Tick {} ({:.2}s)",
            step.combat_round,
            step.combat_tick,
            f64::from(step.combat_tick) * SECONDS_PER_TICK
        ),
    );
    render_combat_tracker();
    render_character_sheet();

    if let Some(skill) = step.drawer_skill_name {
        set_input_value("ttrpg-skill", skill);
    }
    if let Some(n) = step.drawer_skill_n {
        set_input_value("ttrpg-skill-level", &n.to_string());
    }
    if let Some(c) = step.drawer_control_c {
        set_input_value("ttrpg-control-c", &c.to_string());
    }
    set_input_value("ttrpg-external-mod", &step.drawer_delta_ext.to_string());
    if let Some(planned) = &step.planned_action {
        set_select_value("ttrpg-triad-preset", "custom");
        if let Some(tech) = planned.technique {
            set_select_value("ttrpg-action-technique", tech.code());
        }
        set_select_value("ttrpg-combat-posture", planned.posture.code());
        set_select_value("ttrpg-melee-measure", planned.measure.code());
        set_select_value("ttrpg-melee-opening", planned.opening.code());
        set_select_value(
            "ttrpg-martial-style",
            planned.martial_style.map(|s| s.code()).unwrap_or(""),
        );
        set_input_value("ttrpg-pool-tempo", &planned.triad.tempo.to_string());
        set_input_value("ttrpg-pool-control", &planned.triad.control.to_string());
        set_input_value("ttrpg-pool-force", &planned.triad.force.to_string());
        satya_update_drawer_triad_preview();
    }
    sync_character_sheet_conditions_locally();
    satya_update_cascade_preview();

    // Deterministic Session Chat replay up to step.chat_count.
    clear_chat_log_dom();
    let count = step.chat_count.min(track.chat_timeline.len());
    for item in &track.chat_timeline[..count] {
        match item {
            TutorialChatItem::Chat(ev) => render_chat_event(ev),
            TutorialChatItem::Mechanics(ev) => render_mechanics_event_bubble_only(ev),
            TutorialChatItem::System(msg) => append_system_notice(msg),
        }
    }

    apply_tutorial_spotlight(step.focus_target);

    let modal_html = with_state(|st| format_tutorial_wizard_html(&track, &st.tutorial));
    set_html("tutorial-wizard-modal", &modal_html);
    set_display("tutorial-wizard-modal", "flex");
}

/// Starts or switches into the client-side Guided Combat Tutorial (`track_slug`).
/// Refuses to interrupt if connected to a live multiplayer session.
#[wasm_bindgen]
pub fn satya_start_tutorial(track_slug: String) {
    let in_live_session = with_state(|st| st.session_id.is_some());
    if in_live_session {
        append_system_notice(
            "Leave your active live session before entering Guided Tutorial Mode.",
        );
        return;
    }

    let next_track = TutorialTrackId::from_slug(&track_slug);
    let already_active = is_tutorial_mode_active();
    let snapshot = if !already_active {
        Some(capture_workspace_snapshot())
    } else {
        None
    };

    with_state_mut(|st| {
        if let Some(snap) = snapshot {
            st.tutorial.saved = Some(snap);
        }
        st.tutorial.active = true;
        st.tutorial.track_id = next_track;
        st.tutorial.step_index = 0;
        st.tutorial.minimized = false;
        st.tutorial.dragging = false;
        apply_tutorial_drawer_layout(&mut st.layout);
    });

    set_body_tutorial_class(true);
    set_display("auth-card", "none");
    set_display("session-card", "none");
    set_display("session-modal-backdrop", "none");
    set_display("hamburger-menu-dropdown", "none");
    if let Some(btn) = get_element("btn-hamburger-menu") {
        let _ = btn.set_attribute("aria-expanded", "false");
    }
    set_display("workspace-panel", "grid");
    sync_workspace_drawers_dom();
    apply_tutorial_step(true);
}

/// Advances one step forward inside the active Tutorial track.
#[wasm_bindgen]
pub fn satya_tutorial_next() {
    if !is_tutorial_mode_active() {
        return;
    }
    let track = with_state(|st| build_tutorial_track(st.tutorial.track_id));
    with_state_mut(|st| {
        st.tutorial.step_index = step_tutorial_cursor(st.tutorial.step_index, track.steps.len(), 1);
    });
    apply_current_tutorial_step();
}

/// Steps one frame backward inside the active Tutorial track.
#[wasm_bindgen]
pub fn satya_tutorial_prev() {
    if !is_tutorial_mode_active() {
        return;
    }
    let track = with_state(|st| build_tutorial_track(st.tutorial.track_id));
    with_state_mut(|st| {
        st.tutorial.step_index = step_tutorial_cursor(st.tutorial.step_index, track.steps.len(), -1);
    });
    apply_current_tutorial_step();
}

/// Jumps directly to step index `idx` inside the active Tutorial track.
#[wasm_bindgen]
pub fn satya_tutorial_goto(idx: usize) {
    if !is_tutorial_mode_active() {
        return;
    }
    let track = with_state(|st| build_tutorial_track(st.tutorial.track_id));
    let clamped = idx.min(track.steps.len().saturating_sub(1));
    with_state_mut(|st| {
        st.tutorial.step_index = clamped;
    });
    apply_current_tutorial_step();
}

/// Switches to a different walkthrough track while remaining in Tutorial Mode.
#[wasm_bindgen]
pub fn satya_tutorial_select_track(track_slug: String) {
    if !is_tutorial_mode_active() {
        satya_start_tutorial(track_slug);
        return;
    }
    let next_track = TutorialTrackId::from_slug(&track_slug);
    with_state_mut(|st| {
        st.tutorial.track_id = next_track;
        st.tutorial.step_index = 0;
    });
    apply_tutorial_step(true);
}

/// Collapses or expands `#tutorial-wizard-modal` body so the underlying canvas is easier to inspect.
#[wasm_bindgen]
pub fn satya_tutorial_toggle_minimize() {
    if !is_tutorial_mode_active() {
        return;
    }
    with_state_mut(|st| {
        st.tutorial.minimized = !st.tutorial.minimized;
    });
    let (track, html) = with_state(|st| {
        let t = build_tutorial_track(st.tutorial.track_id);
        let h = format_tutorial_wizard_html(&t, &st.tutorial);
        (t, h)
    });
    let _ = track;
    set_html("tutorial-wizard-modal", &html);
}

/// Exits Guided Tutorial Mode if active, restoring the pre-tutorial workspace or login gate cleanly.
pub(crate) fn exit_tutorial_mode_if_active() {
    if !is_tutorial_mode_active() {
        return;
    }
    let saved = with_state_mut(|st| {
        st.tutorial.active = false;
        st.tutorial.dragging = false;
        st.tutorial.minimized = false;
        st.tutorial.saved.take()
    });
    set_body_tutorial_class(false);
    clear_all_tutorial_spotlights();
    set_display("tutorial-wizard-modal", "none");
    if let Some(el) = get_element("tutorial-wizard-modal").and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
        let style = el.style();
        let _ = style.remove_property("left");
        let _ = style.remove_property("top");
        let _ = style.remove_property("right");
        let _ = style.remove_property("bottom");
    }
    if let Some(snap) = saved {
        restore_workspace_snapshot(snap);
    }
}

/// Exits Tutorial Mode (`#btn-tutorial-exit` callback).
#[wasm_bindgen]
pub fn satya_tutorial_exit() {
    exit_tutorial_mode_if_active();
}

/// Begins dragging `#tutorial-wizard-modal` by its header bar.
#[wasm_bindgen]
pub fn satya_tutorial_start_drag(ev: web_sys::Event) {
    if !is_tutorial_mode_active() || is_interactive_drag_target(&ev) {
        return;
    }
    let Some((cx, cy)) = extract_pointer_xy(&ev) else {
        return;
    };
    let Some(modal) = get_element("tutorial-wizard-modal") else {
        return;
    };
    let rect = modal.get_bounding_client_rect();
    ev.prevent_default();
    with_state_mut(|st| {
        st.tutorial.dragging = true;
        st.tutorial.drag_offset_x = cx - rect.left();
        st.tutorial.drag_offset_y = cy - rect.top();
    });
}

/// Updates `#tutorial-wizard-modal` position while dragging, clamped to the viewport.
pub(crate) fn handle_tutorial_drag_move(ev: &web_sys::Event) {
    let (dragging, ox, oy) = with_state(|st| {
        (
            st.tutorial.active && st.tutorial.dragging,
            st.tutorial.drag_offset_x,
            st.tutorial.drag_offset_y,
        )
    });
    if !dragging {
        return;
    }
    let Some((cx, cy)) = extract_pointer_xy(ev) else {
        return;
    };
    let Some(modal) =
        get_element("tutorial-wizard-modal").and_then(|e| e.dyn_into::<HtmlElement>().ok())
    else {
        return;
    };
    let rect = modal.get_bounding_client_rect();
    let (vw, vh) = viewport_size_px();
    let (left, top) = clamp_floating_pane_position(cx - ox, cy - oy, rect.width(), rect.height(), vw, vh);
    let style = modal.style();
    let _ = style.set_property("right", "auto");
    let _ = style.set_property("bottom", "auto");
    let _ = style.set_property("left", &format!("{left:.1}px"));
    let _ = style.set_property("top", &format!("{top:.1}px"));
    with_state_mut(|st| {
        st.tutorial.modal_pos_px = Some((left, top));
    });
}

/// Ends an active `#tutorial-wizard-modal` header drag.
pub(crate) fn end_tutorial_drag() {
    with_state_mut(|st| {
        st.tutorial.dragging = false;
    });
}

fn event_target_is_allowlisted(ev: &web_sys::Event) -> bool {
    ev.target()
        .and_then(|t| t.dyn_into::<Element>().ok())
        .is_some_and(|el| {
            el.closest(TUTORIAL_ALLOWED_TARGET_SELECTOR)
                .ok()
                .flatten()
                .is_some()
        })
}

fn active_focus_is_form_control() -> bool {
    document()
        .and_then(|d| d.active_element())
        .is_some_and(|el| {
            matches!(
                el.tag_name().to_ascii_uppercase().as_str(),
                "INPUT" | "SELECT" | "TEXTAREA"
            )
        })
}

fn handle_tutorial_shield_keydown(ev: &KeyboardEvent) -> bool {
    let key = ev.key();
    if key == "Escape" {
        if let Some(menu) = get_element("hamburger-menu-dropdown").and_then(|e| e.dyn_into::<HtmlElement>().ok())
            && menu.style().get_property_value("display").unwrap_or_default() != "none"
        {
            set_display("hamburger-menu-dropdown", "none");
            return true;
        }
        satya_tutorial_exit();
        return true;
    }
    if active_focus_is_form_control() {
        return false;
    }
    match key.as_str() {
        "ArrowRight" | "Enter" => {
            satya_tutorial_next();
            true
        }
        "ArrowLeft" => {
            satya_tutorial_prev();
            true
        }
        _ => false,
    }
}

/// Installs document capture-phase listeners blocking workspace clicks/edits/keys during
/// Tutorial Mode while letting hover/mousemove/wheel tooltips and allowlisted controls work.
pub(crate) fn install_tutorial_interaction_shield(doc: &web_sys::Document) {
    let shield_events = [
        "click",
        "dblclick",
        "mousedown",
        "mouseup",
        "pointerdown",
        "pointerup",
        "contextmenu",
        "submit",
        "input",
        "change",
        "keydown",
        "keyup",
    ];

    for ev_name in shield_events {
        debug_assert!(!is_passive_hover_or_scroll_event(ev_name));
        let kind = ev_name;
        let cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |ev: web_sys::Event| {
            if !is_tutorial_mode_active() {
                return;
            }
            if matches!(kind, "mouseup" | "pointerup")
                && with_state(|st| st.tutorial.dragging)
            {
                end_tutorial_drag();
            }
            if kind == "keydown"
                && let Some(ke) = ev.dyn_ref::<KeyboardEvent>()
                && handle_tutorial_shield_keydown(ke)
            {
                ev.prevent_default();
                ev.stop_propagation();
                return;
            }
            if event_target_is_allowlisted(&ev) {
                return;
            }
            if matches!(kind, "mouseup" | "pointerup") {
                with_map_ui_mut(|ui| ui.camera_2d.clear_drag());
            }
            ev.prevent_default();
            ev.stop_propagation();
        });
        let _ = doc.add_event_listener_with_callback_and_bool(
            ev_name,
            cb.as_ref().unchecked_ref(),
            true,
        );
        cb.forget();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tutorial_shield_allows_hover_and_scroll_events_and_allowlisted_targets() {
        for ev in [
            "mousemove",
            "mouseover",
            "mouseout",
            "mouseenter",
            "mouseleave",
            "pointermove",
            "wheel",
        ] {
            assert!(
                is_passive_hover_or_scroll_event(ev),
                "{ev} must stay unblocked for tooltips"
            );
        }
        for ev in ["click", "mousedown", "input", "change", "keydown", "submit"] {
            assert!(!is_passive_hover_or_scroll_event(ev));
        }

        assert!(is_tutorial_allowed_target_id_chain(&[
            "btn-tutorial-next",
            "tutorial-wizard-modal",
            "app-shell"
        ]));
        assert!(is_tutorial_allowed_target_id_chain(&["btn-hamburger-menu"]));
        assert!(is_tutorial_allowed_target_id_chain(&[
            "menu-theme-select",
            "hamburger-menu-dropdown"
        ]));
        assert!(is_tutorial_allowed_target_id_chain(&[
            "token-ring",
            "battlemap-overlay"
        ]));
        assert!(is_tutorial_allowed_target_id_chain(&["btn-map-zoom-in"]));
        assert!(is_tutorial_allowed_target_id_chain(&["btn-map-zoom-out"]));
        assert!(is_tutorial_allowed_target_id_chain(&["btn-map-reset-cam"]));
        assert!(is_tutorial_allowed_target_id_chain(&[
            "btn-map-controls-drawer-tab"
        ]));
        assert!(is_tutorial_allowed_target_id_chain(&[
            "btn-collapse-map-controls"
        ]));
        assert!(!is_tutorial_allowed_target_id_chain(&[
            "chat-input",
            "chat-card",
            "workspace-panel"
        ]));
        assert!(!is_tutorial_allowed_target_id_chain(&[
            "tab-btn-character",
            "tabletop-canvas-card"
        ]));
        assert!(!is_tutorial_allowed_target_id_chain(&[
            "btn-expand-webcam-drawer",
            "webrtc-card"
        ]));
        assert!(!is_tutorial_allowed_target_id_chain(&["btn-map-generate"]));
        assert!(!is_tutorial_allowed_target_id_chain(&[
            "btn-map-editor-toggle"
        ]));

        let selector_parts: Vec<&str> = TUTORIAL_ALLOWED_TARGET_SELECTOR
            .split(',')
            .map(str::trim)
            .collect();
        assert_eq!(selector_parts.len(), TUTORIAL_ALLOWED_TARGET_IDS.len());
        for id in TUTORIAL_ALLOWED_TARGET_IDS {
            assert!(
                selector_parts.contains(&format!("#{id}").as_str()),
                "missing #{id} in TUTORIAL_ALLOWED_TARGET_SELECTOR"
            );
        }
    }

    #[test]
    fn tutorial_drawer_layout_collapses_webcam_and_expands_chat_and_ttrpg() {
        let mut layout = WorkspaceLayoutState::default();
        layout.pane_mut(FloatingPaneKind::Chat).collapsed = true;
        layout.pane_mut(FloatingPaneKind::Ttrpg).collapsed = true;
        layout.pane_mut(FloatingPaneKind::Webcam).collapsed = false;

        apply_tutorial_drawer_layout(&mut layout);

        assert!(!layout.pane(FloatingPaneKind::Chat).collapsed);
        assert!(!layout.pane(FloatingPaneKind::Ttrpg).collapsed);
        assert!(layout.pane(FloatingPaneKind::Webcam).collapsed);

        let spec = crate::wasm_client::workspace_drawers::compute_workspace_layout_classes(
            layout.pane(FloatingPaneKind::Chat).floating,
            layout.pane(FloatingPaneKind::Chat).collapsed,
            layout.pane(FloatingPaneKind::Ttrpg).floating,
            layout.pane(FloatingPaneKind::Ttrpg).collapsed,
            layout.pane(FloatingPaneKind::Webcam).floating,
            layout.pane(FloatingPaneKind::Webcam).collapsed,
            false,
        );
        assert_eq!(spec.workspace_classes, "workspace-columns webcam-collapsed");
        assert_eq!(spec.webrtc_col_class, "col-webcams is-collapsed");
    }

    #[test]
    fn tutorial_mode_disables_map_authoring() {
        struct TutorialResetGuard;
        impl Drop for TutorialResetGuard {
            fn drop(&mut self) {
                with_state_mut(|st| st.tutorial.active = false);
            }
        }

        let _guard = TutorialResetGuard;
        with_state_mut(|st| {
            st.session_id = None;
            st.tutorial.active = true;
        });
        assert!(
            !crate::wasm_client::map_2d_camera::local_user_can_author_map(),
            "tutorial mode must disable map authoring & boundary continuation"
        );
        with_state_mut(|st| st.tutorial.active = false);
        assert!(
            crate::wasm_client::map_2d_camera::local_user_can_author_map(),
            "local map authoring should resume once tutorial mode ends"
        );
    }

    #[test]
    fn tutorial_tracks_build_valid_steps_navigation_and_wizard_html() {
        assert_eq!(step_tutorial_cursor(0, 8, -1), 0);
        assert_eq!(step_tutorial_cursor(0, 8, 1), 1);
        assert_eq!(step_tutorial_cursor(7, 8, 1), 7);
        assert_eq!(step_tutorial_cursor(3, 8, -1), 2);

        for tid in TutorialTrackId::ALL {
            let track = build_tutorial_track(tid);
            assert!(!track.steps.is_empty(), "{tid:?} should contain steps");
            let mut prev_chat = 0usize;
            for (i, step) in track.steps.iter().enumerate() {
                assert!(!step.title.is_empty());
                assert!(!step.narrative_markdown.is_empty());
                assert!(
                    step.chat_count >= prev_chat && step.chat_count <= track.chat_timeline.len(),
                    "{tid:?} step {i} has non-monotonic or out-of-range chat_count"
                );
                prev_chat = step.chat_count;
                assert!(
                    !step.map_snapshot.tokens.is_empty(),
                    "{tid:?} step {i} should include tokens on the tactical map"
                );
            }

            let state = TutorialPlaybackState {
                active: true,
                track_id: tid,
                step_index: 1,
                ..Default::default()
            };
            let html = format_tutorial_wizard_html(&track, &state);
            assert!(html.contains("satyaTutorialNext()"));
            assert!(html.contains("satyaTutorialPrev()"));
            assert!(html.contains("satyaTutorialExit()"));
            assert!(html.contains("satyaTutorialSelectTrack("));
            assert!(html.contains("satyaTutorialGoto("));
        }
    }
}
