//! Active 3-column session workspace (`ActiveSessionWorkspace`):
//! - Left column: [`NotebookColumn`](crate::views_notebook::NotebookColumn)
//! - Center column (`#center-column`): Targeted Session Chat (`#chat-card`) + Satya 2d20 Task Resolution (`#ttrpg-drawer`)
//! - Right column (`#webrtc-dock-column`): WebRTC Audio/Video + Prosody Mesh (`#webrtc-card`) & collapsible drawer rails (`#right-drawer-rails`)

use crate::views_notebook::NotebookColumn;
use leptos::prelude::*;
use satya_engine::CombatMoveCategory;

/// Specification for a numeric `<input type="number">` control in `#ttrpg-drawer`:
/// `(input_id, label, default_val, min, max, optional_step)`.
type DrawerNumberInputSpec = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    Option<&'static str>,
);

const CASCADE_MAIN_NUMBER_INPUTS: &[DrawerNumberInputSpec] = &[
    (
        "ttrpg-skill-level",
        "Skill Level N (2d20 Pairs, 1-10)",
        "3",
        "1",
        "10",
        None,
    ),
    (
        "ttrpg-control-c",
        "Control Characteristic C (1-20)",
        "12",
        "1",
        "20",
        None,
    ),
    (
        "ttrpg-internal-mod",
        "Internal Mod Δ_int (-2 to +10)",
        "0",
        "-2",
        "10",
        None,
    ),
    (
        "ttrpg-tool-mod",
        "Tool Mod Δ_tool (-4 to +12)",
        "0",
        "-4",
        "12",
        None,
    ),
    (
        "ttrpg-external-mod",
        "External Mod Δ_ext (-10 to +16)",
        "0",
        "-10",
        "16",
        None,
    ),
];

const CASCADE_CONDITION_NUMBER_INPUTS: &[DrawerNumberInputSpec] = &[
    ("ttrpg-fatigue", "Fatigue Level", "1", "0", "10", None),
    (
        "ttrpg-wound-shock",
        "Wound Shock Index",
        "0",
        "0",
        "10",
        Some("0.5"),
    ),
];

const TRIAD_POOL_NUMBER_INPUTS: &[DrawerNumberInputSpec] = &[
    (
        "ttrpg-pool-tempo",
        "Tempo Pool T (Speed / -Ticks)",
        "7",
        "0",
        "30",
        None,
    ),
    (
        "ttrpg-pool-control",
        "Control Pool C (Guard / Kuzushi)",
        "7",
        "0",
        "30",
        None,
    ),
    (
        "ttrpg-pool-force",
        "Force Pool F (Impact / Root / Recoil)",
        "7",
        "0",
        "30",
        None,
    ),
];

/// Canonical `<optgroup>` category ordering for `#ttrpg-action-technique`.
const DRAWER_TECHNIQUE_CATEGORIES: &[CombatMoveCategory] = &[
    CombatMoveCategory::Control,
    CombatMoveCategory::Strike,
    CombatMoveCategory::Intercept,
    CombatMoveCategory::Maneuver,
    CombatMoveCategory::RangedShot,
    CombatMoveCategory::RangedManeuver,
];

fn render_drawer_number_inputs(
    specs: &'static [DrawerNumberInputSpec],
    handler_js: &'static str,
) -> impl IntoView {
    specs
        .iter()
        .copied()
        .map(|(input_id, label, default_val, min, max, step)| {
            view! {
                <label>
                    <span>{label}</span>
                    <input
                        id=input_id
                        type="number"
                        step=step
                        value=default_val
                        min=min
                        max=max
                        onchange=handler_js
                        oninput=handler_js
                    />
                </label>
            }
        })
        .collect_view()
}

/// Active 3-column session workspace (`#workspace-panel`).
#[component]
pub fn ActiveSessionWorkspace() -> impl IntoView {
    view! {
        <section id="workspace-panel" class="workspace-columns" style="display: none;">
            <NotebookColumn/>

            <div
                id="workspace-col-splitter"
                class="workspace-col-splitter"
                role="separator"
                aria-orientation="vertical"
                aria-label="Resize Notebook and Session Chat columns (double-click to reset)"
                title="Drag to resize Notebook & Session Chat columns (double-click to reset)"
                onmousedown="window.satyaStartColumnResize(event)"
                ondblclick="window.satyaResetColumnResize()"
            >
                <span class="splitter-grip" aria-hidden="true"></span>
            </div>

            // ================================================================
            // CENTER COLUMN: Chat Session Interface (Top) + Die Roller (Bottom)
            // ================================================================
            <div id="center-column" class="col-center">
                <div id="chat-card" class="card chat-card">
                    <div
                        id="chat-drag-header"
                        class="card-header-inline pane-drag-header"
                        onmousedown="window.satyaStartChatDrag(event)"
                        onkeydown="window.satyaFloatingHeaderKeydown('chat', event)"
                    >
                        <div>
                            <h2>"Session Chat"</h2>
                            <span class="subtitle">"Broadcast publicly or whisper privately to selected Participant(s)"</span>
                        </div>
                        <div class="webcam-frame-actions">
                            <button
                                type="button"
                                id="btn-export-chat-md"
                                class="btn btn-sm btn-secondary"
                                title="Export visibility-filtered session chat & task rolls as Markdown (.md)"
                                onclick="window.satyaExportChatTranscript('md')"
                            >
                                "Export .md"
                            </button>
                            <button
                                type="button"
                                id="btn-export-chat-json"
                                class="btn btn-sm btn-secondary"
                                title="Export visibility-filtered session chat & task rolls as JSON (.json)"
                                onclick="window.satyaExportChatTranscript('json')"
                            >
                                "Export .json"
                            </button>
                            <button
                                type="button"
                                id="btn-toggle-chat-float"
                                class="btn btn-sm btn-secondary"
                                title="Detach Session Chat into a floating draggable frame or dock back into column"
                                aria-label="Float Session Chat"
                                aria-pressed="false"
                                onclick="window.satyaToggleChatFloat()"
                            >
                                "Float"
                            </button>
                            <button
                                type="button"
                                id="btn-toggle-chat-drawer"
                                class="btn btn-sm btn-secondary"
                                title="Collapse Session Chat drawer to save workspace space"
                                aria-label="Collapse Session Chat Drawer"
                                aria-expanded="true"
                                aria-controls="chat-card"
                                onclick="window.satyaToggleChatDrawer()"
                            >
                                "Collapse ▸"
                            </button>
                        </div>
                    </div>

                    <div class="recipient-selector-bar">
                        <span class="picker-label">"Send To (Click BROADCAST or Select Participant(s)):"</span>
                        <div id="recipient-checkboxes" class="chat-recipient-list">
                            <label id="recipient-row-broadcast" class="recip-row broadcast-row selected">
                                <input
                                    id="recipient-cb-broadcast"
                                    type="checkbox"
                                    value="BROADCAST"
                                    checked
                                    onchange="window.satyaSelectBroadcast()"
                                />
                                <span class="recip-name broadcast-tag">"BROADCAST (All Participants)"</span>
                            </label>
                        </div>
                    </div>

                    <div id="chat-log" class="chat-log"></div>

                    <div class="chat-composer">
                        <div class="chat-input-wrap">
                            <textarea
                                id="chat-input"
                                class="chat-markdown-input"
                                rows="2"
                                placeholder="Type Markdown (**bold**, *italic*, `code`, - lists, > quotes, $math$), /msg @user ..., or /roll 4d10|>hi(3)... (Enter to send, Shift+Enter for newline)"
                                onkeydown="window.satyaChatKeydown(event)"
                            ></textarea>
                            <div class="chat-ctx-toggles" role="group" aria-label="Message Channel Context">
                                <button
                                    type="button"
                                    id="btn-ctx-ic"
                                    class="btn-ctx-toggle active"
                                    title="IN_CHARACTER (In-Character Roleplay — embed OOC via > [!OOC] or ```ooc)"
                                    aria-label="IN_CHARACTER"
                                    aria-pressed="true"
                                    onclick="window.satyaSelectChatContext('IN_CHARACTER')"
                                    inner_html=satya_web::wasm_client::CTX_IC_SVG
                                ></button>
                                <button
                                    type="button"
                                    id="btn-ctx-ooc"
                                    class="btn-ctx-toggle"
                                    title="OUT_OF_CHARACTER (Out-of-Character / Table Talk — embed IC via > [!IC] or ```ic)"
                                    aria-label="OUT_OF_CHARACTER"
                                    aria-pressed="false"
                                    onclick="window.satyaSelectChatContext('OUT_OF_CHARACTER')"
                                    inner_html=satya_web::wasm_client::CTX_OOC_SVG
                                ></button>
                                <button
                                    type="button"
                                    id="btn-ctx-gm"
                                    class="btn-ctx-toggle"
                                    style="display: none;"
                                    title="GM_NARRATION (Game Master Narration)"
                                    aria-label="GM_NARRATION"
                                    aria-pressed="false"
                                    onclick="window.satyaSelectChatContext('GM_NARRATION')"
                                    inner_html=satya_web::wasm_client::CTX_GM_SVG
                                ></button>
                            </div>
                        </div>
                        <button
                            type="button"
                            class="btn btn-primary"
                            onclick="window.satyaSendChat()"
                        >
                            "Send"
                        </button>
                    </div>
                </div>

                <div
                    id="center-row-splitter"
                    class="center-row-splitter"
                    role="separator"
                    tabindex="0"
                    aria-orientation="horizontal"
                    aria-valuemin="20"
                    aria-valuemax="82"
                    aria-valuenow="62"
                    aria-label="Resize Session Chat and Task Resolution panes (double-click to reset)"
                    title="Drag to resize Session Chat & Task Resolution panes (double-click to reset)"
                    onmousedown="window.satyaStartCenterRowResize(event)"
                    ondblclick="window.satyaResetCenterRowResize()"
                    onkeydown="window.satyaCenterRowSplitterKeydown(event)"
                >
                    <span class="row-splitter-grip" aria-hidden="true"></span>
                </div>

                <div id="ttrpg-drawer" class="card ttrpg-card">
                    <div
                        id="ttrpg-drag-header"
                        class="card-header-inline pane-drag-header"
                        onmousedown="window.satyaStartTtrpgDrag(event)"
                        onkeydown="window.satyaFloatingHeaderKeydown('ttrpg', event)"
                    >
                        <div>
                            <h2>"Task Resolution & Action Pool"</h2>
                        </div>
                        <div class="webcam-frame-actions">
                            <span id="ttrpg-odds-pill" class="pill pill-active">
                                {satya_web::wasm_client::format_cascade_odds_preview(
                                    &satya_engine::CascadeTaskParams::new_k20(3, 12, 0, 0),
                                )}
                            </span>
                            <button
                                type="button"
                                id="btn-toggle-ttrpg-float"
                                class="btn btn-sm btn-secondary"
                                title="Detach Task Resolution into a floating draggable frame or dock back into column"
                                aria-label="Float Task Resolution"
                                aria-pressed="false"
                                onclick="window.satyaToggleTtrpgFloat()"
                            >
                                "Float"
                            </button>
                            <button
                                type="button"
                                id="btn-toggle-ttrpg-drawer"
                                class="btn btn-sm btn-secondary"
                                title="Collapse Task Resolution & Action Pool drawer to save workspace space"
                                aria-label="Collapse Task Resolution & Action Pool Drawer"
                                aria-expanded="true"
                                aria-controls="ttrpg-drawer"
                                onclick="window.satyaToggleTtrpgDrawer()"
                            >
                                "Collapse ▸"
                            </button>
                        </div>
                    </div>
                    <div class="ttrpg-controls">
                        <div class="ttrpg-skill-combobox">
                            <label for="ttrpg-skill">
                                <span>"Skill Name"</span>
                            </label>
                            <div class="ttrpg-skill-input-wrap">
                                <input
                                    id="ttrpg-skill"
                                    type="text"
                                    value="Trauma Surgery"
                                    placeholder="Search or select a skill..."
                                    autocomplete="off"
                                    role="combobox"
                                    aria-autocomplete="list"
                                    aria-expanded="false"
                                    aria-controls="ttrpg-skill-dropdown"
                                    oninput="window.satyaFilterTtrpgSkillDropdown()"
                                    onfocus="window.satyaOpenTtrpgSkillDropdown()"
                                    onkeydown="window.satyaTtrpgSkillKeydown(event)"
                                />
                                <button
                                    type="button"
                                    id="btn-toggle-ttrpg-skill-dropdown"
                                    class="btn-skill-dropdown-toggle"
                                    title="Browse & search canonical skills"
                                    aria-label="Toggle Skill Dropdown"
                                    onclick="window.satyaToggleTtrpgSkillDropdown()"
                                >
                                    "▾"
                                </button>
                            </div>
                            <div
                                id="ttrpg-skill-dropdown"
                                class="ttrpg-skill-dropdown"
                                role="listbox"
                                aria-label="Canonical Satya Skills"
                                style="display: none;"
                                inner_html=satya_web::wasm_client::default_ttrpg_skill_dropdown_html()
                            ></div>
                        </div>
                        {render_drawer_number_inputs(
                            CASCADE_MAIN_NUMBER_INPUTS,
                            "window.satyaUpdateCascadePreview()",
                        )}
                        <label class="ttrpg-advanced-control">
                            <span>"Cascade Carry Mode"</span>
                            <select
                                id="ttrpg-carry-mode"
                                onchange="window.satyaUpdateCascadePreview()"
                            >
                                <option value="markov_step">"Markov Step (Standard)"</option>
                                <option value="cumulative_snowball">"Cumulative Snowball"</option>
                                <option value="linear_margin">"Linear Margin"</option>
                            </select>
                        </label>
                        <label class="ttrpg-advanced-control">
                            <span>"Botch Severity Rule"</span>
                            <select
                                id="ttrpg-botch-rule"
                                onchange="window.satyaUpdateCascadePreview()"
                            >
                                <option value="closest_miss" selected>"Closest Miss (Paradox-Free)"</option>
                                <option value="ceiling_breach">"Floor Breach (<2 Complication)"</option>
                            </select>
                        </label>
                        {render_drawer_number_inputs(
                            CASCADE_CONDITION_NUMBER_INPUTS,
                            "window.satyaUpdateCascadePreview()",
                        )}
                        <label>
                            <span>"Action / Combat Technique"</span>
                            <select
                                id="ttrpg-action-technique"
                                onchange="window.satyaOnDrawerTechniqueChange()"
                            >
                                <option value="non_combat" selected>"Non-Combat Task / General Skill"</option>
                                {DRAWER_TECHNIQUE_CATEGORIES
                                    .iter()
                                    .copied()
                                    .map(|cat| {
                                        let group_label = cat.label();
                                        let options = satya_engine::canonical_combat_technique_catalog()
                                            .iter()
                                            .filter(move |spec| spec.category == cat)
                                            .map(|spec| {
                                                let code = spec.id.as_str();
                                                let option_label = if spec.delta_ext_mod != 0 {
                                                    format!(
                                                        "{} (Base {} TC · Δ_ext {:+})",
                                                        spec.name,
                                                        spec.base_total_tc,
                                                        spec.delta_ext_mod,
                                                    )
                                                } else {
                                                    format!(
                                                        "{} (Base {} TC)",
                                                        spec.name, spec.base_total_tc,
                                                    )
                                                };
                                                view! { <option value=code>{option_label}</option> }
                                            })
                                            .collect_view();
                                        view! { <optgroup label=group_label>{options}</optgroup> }
                                    })
                                    .collect_view()}
                            </select>
                        </label>
                        <label class="ttrpg-advanced-control">
                            <span>"Triad Allocation Preset"</span>
                            <select
                                id="ttrpg-triad-preset"
                                onchange="window.satyaApplyTriadPreset()"
                            >
                                <option value="balanced" selected>"Balanced (B / B / B)"</option>
                                <option value="blitz_tempo">"Blitz Tempo (Max T · Fast Tick)"</option>
                                <option value="max_control">"Precision & Guard (Max C)"</option>
                                <option value="heavy_force">"Heavy Force (Max F · Impact/Root/Recoil)"</option>
                                <option value="custom">"Custom T / C / F Split"</option>
                            </select>
                        </label>
                        {render_drawer_number_inputs(
                            TRIAD_POOL_NUMBER_INPUTS,
                            "window.satyaUpdateDrawerTriadPreview()",
                        )}
                        <label class="ttrpg-advanced-control">
                            <span>"Combat Posture"</span>
                            <select
                                id="ttrpg-combat-posture"
                                onchange="window.satyaUpdateDrawerTriadPreview()"
                            >
                                {satya_engine::CombatPostureMode::ALL
                                    .iter()
                                    .copied()
                                    .map(|p| {
                                        let code = p.as_str();
                                        let label = p.label();
                                        let is_def = p == satya_engine::CombatPostureMode::Neutral;
                                        view! { <option value=code selected=is_def>{label}</option> }
                                    })
                                    .collect_view()}
                            </select>
                        </label>
                        <label class="ttrpg-advanced-control">
                            <span>"Measure Band"</span>
                            <select
                                id="ttrpg-melee-measure"
                                onchange="window.satyaUpdateDrawerTriadPreview()"
                            >
                                {satya_engine::MeasureBand::ALL
                                    .iter()
                                    .copied()
                                    .map(|m| {
                                        let code = m.as_str();
                                        let label = m.label();
                                        let is_def = m == satya_engine::MeasureBand::Pocket;
                                        view! { <option value=code selected=is_def>{label}</option> }
                                    })
                                    .collect_view()}
                            </select>
                        </label>
                        <label class="ttrpg-advanced-control">
                            <span>"Opening (Suki)"</span>
                            <select
                                id="ttrpg-melee-opening"
                                onchange="window.satyaUpdateDrawerTriadPreview()"
                            >
                                {satya_engine::OpeningTier::ALL
                                    .iter()
                                    .copied()
                                    .map(|o| {
                                        let code = o.as_str();
                                        let label = o.label();
                                        let is_def = o == satya_engine::OpeningTier::None;
                                        view! { <option value=code selected=is_def>{label}</option> }
                                    })
                                    .collect_view()}
                            </select>
                        </label>
                        <label class="ttrpg-advanced-control">
                            <span>"Martial Style"</span>
                            <select
                                id="ttrpg-martial-style"
                                onchange="window.satyaUpdateDrawerTriadPreview()"
                            >
                                <option value="" selected>"Any / Unrestricted"</option>
                                {satya_engine::canonical_martial_styles()
                                    .iter()
                                    .map(|s| {
                                        let code = s.id.as_str();
                                        let label = if s.ground_trained {
                                            format!("{} [Ground]", s.name)
                                        } else {
                                            s.name.to_string()
                                        };
                                        view! { <option value=code>{label}</option> }
                                    })
                                    .collect_view()}
                            </select>
                        </label>
                    </div>
                    <div
                        id="ttrpg-triad-warning"
                        class="ttrpg-triad-warning"
                        role="alert"
                        aria-live="polite"
                        style="display: none;"
                    ></div>
                    <div
                        id="ttrpg-odds-readout"
                        class="ttrpg-odds-readout"
                        aria-live="polite"
                        inner_html=satya_web::wasm_client::format_cascade_odds_summary(
                            3,
                            12,
                            0,
                            0,
                            "markov_step",
                            "closest_miss",
                        )
                        .1
                    ></div>
                    <div class="btn-row">
                        <button
                            type="button"
                            class="btn btn-accent"
                            onclick="window.satyaRollTask()"
                        >
                            "Roll Satya Task"
                        </button>
                    </div>
                </div>
            </div>

            // ================================================================
            // RIGHT COLUMN / COLLAPSIBLE SLIDE-OUT DRAWER & FLOATING FRAME:
            // Web Cams of Joined Users (1 or at most 2 columns; collapsible to right-edge rail)
            // ================================================================
            <div id="webrtc-dock-column" class="col-webcams">
                <div id="webrtc-card" class="card webrtc-card">
                    <div
                        id="webrtc-drag-header"
                        class="webrtc-header pane-drag-header"
                        onmousedown="window.satyaStartWebcamDrag(event)"
                        onkeydown="window.satyaFloatingHeaderKeydown('webcam', event)"
                    >
                        <div class="webrtc-title-wrap">
                            <h2>"Web Cams"</h2>
                            <span class="subtitle">"P2P Media & Prosody Mesh"</span>
                        </div>
                        <div class="webcam-frame-actions">
                            <button
                                type="button"
                                id="btn-toggle-webcam-cols"
                                class="btn btn-sm btn-secondary"
                                title="Switch between 1-column and 2-column vertical webcam layout (max 2 columns)"
                                onclick="window.satyaToggleWebcamColumns()"
                            >
                                "2 Cols"
                            </button>
                            <button
                                type="button"
                                id="btn-toggle-webcam-float"
                                class="btn btn-sm btn-secondary"
                                title="Detach Web Cams into a floating draggable frame or dock back into column"
                                aria-label="Float Web Cams"
                                aria-pressed="false"
                                onclick="window.satyaToggleWebcamFloat()"
                            >
                                "Float"
                            </button>
                            <button
                                type="button"
                                id="btn-toggle-webcam-drawer"
                                class="btn btn-sm btn-secondary"
                                title="Collapse Web Cams drawer into the right edge to save workspace space"
                                aria-label="Collapse Web Cams Drawer"
                                aria-expanded="true"
                                aria-controls="webrtc-card"
                                onclick="window.satyaToggleWebcamDrawer()"
                            >
                                "Collapse ▸"
                            </button>
                        </div>
                    </div>
                    <div class="media-controls">
                        <button
                            type="button"
                            class="btn btn-sm btn-secondary"
                            onclick="window.satyaStartCamera()"
                        >
                            "Enable Cam/Mic"
                        </button>
                        <button
                            type="button"
                            id="btn-mute-audio"
                            class="btn btn-sm btn-secondary"
                            onclick="window.satyaToggleAudio()"
                        >
                            "Mute Mic"
                        </button>
                        <button
                            type="button"
                            id="btn-mute-video"
                            class="btn btn-sm btn-secondary"
                            onclick="window.satyaToggleVideo()"
                        >
                            "Mute Video"
                        </button>
                        <button
                            type="button"
                            class="btn btn-sm btn-accent"
                            onclick="window.satyaEmitProsodySample()"
                        >
                            "Log VAD Turn"
                        </button>
                        <button
                            type="button"
                            id="btn-workspace-disconnect"
                            class="btn btn-sm btn-danger"
                            onclick="window.satyaLeaveSession()"
                            disabled
                        >
                            "Disconnect"
                        </button>
                    </div>
                    <div class="media-transport-bar">
                        <span id="webrtc-transport-badge" class="telemetry-mini">"ICE: STUN P2P"</span>
                        <select
                            id="webrtc-video-quality"
                            class="select-xs"
                            title="Webcam resolution and bitrate cap"
                            onchange="window.satyaSetVideoQuality(this.value)"
                        >
                            <option value="portrait_360p" selected>"360p Portrait (350 kbps)"</option>
                            <option value="standard_480p">"480p Standard (600 kbps)"</option>
                            <option value="audio_only">"Audio Only (No Video)"</option>
                        </select>
                        <label id="webrtc-relay-only-wrap" class="relay-toggle-label" style="display:none;">
                            <input
                                type="checkbox"
                                id="webrtc-relay-only-toggle"
                                onchange="window.satyaToggleRelayOnly(this.checked)"
                            />
                            <span>"Hide IP (TURN)"</span>
                        </label>
                    </div>
                    <div id="webrtc-p2p-consent-banner" class="p2p-consent-banner" style="display:none;">
                        <span>"Direct P2P audio/video (STUN) exposes your public IP address to other participants in this table and may fail behind strict firewalls."</span>
                        <div class="btn-row-compact">
                            <button
                                type="button"
                                class="btn btn-sm btn-primary"
                                onclick="window.satyaAcceptP2pIpConsent()"
                            >
                                "Accept & Enable Media"
                            </button>
                            <button
                                type="button"
                                class="btn btn-sm btn-secondary"
                                onclick="window.satyaDismissP2pIpConsent()"
                            >
                                "Cancel"
                            </button>
                        </div>
                    </div>
                    <div id="video-grid" class="video-grid cols-1">
                        <div class="video-tile local-tile">
                            <video id="local-video" autoplay muted playsinline></video>
                            <div class="tile-overlay">
                                <span id="local-participant-label" class="role-tag">"Local Preview"</span>
                                <span id="vad-energy-readout" class="telemetry-mini">"RMS: 0.00"</span>
                            </div>
                        </div>
                    </div>
                    <div class="roster-bar">
                        <span class="roster-title">"Session Roster:"</span>
                        <div id="roster-list" class="roster-chips"></div>
                    </div>
                </div>

                <div
                    id="right-drawer-rails"
                    class="right-drawer-rails"
                    style="display: none;"
                >
                    <div
                        id="chat-drawer-rail"
                        class="webcam-drawer-rail"
                        style="display: none;"
                    >
                        <button
                            type="button"
                            id="btn-expand-chat-drawer"
                            class="btn-webcam-drawer-tab"
                            title="Slide out Session Chat Drawer"
                            aria-label="Expand Session Chat Drawer"
                            aria-expanded="false"
                            aria-controls="chat-card"
                            onclick="window.satyaToggleChatDrawer()"
                        >
                            <span class="drawer-tab-chevron" aria-hidden="true">"◂"</span>
                            <span class="drawer-tab-label">"Session Chat"</span>
                        </button>
                    </div>
                    <div
                        id="ttrpg-drawer-rail"
                        class="webcam-drawer-rail"
                        style="display: none;"
                    >
                        <button
                            type="button"
                            id="btn-expand-ttrpg-drawer"
                            class="btn-webcam-drawer-tab"
                            title="Slide out Task Resolution & Action Pool Drawer"
                            aria-label="Expand Task Resolution & Action Pool Drawer"
                            aria-expanded="false"
                            aria-controls="ttrpg-drawer"
                            onclick="window.satyaToggleTtrpgDrawer()"
                        >
                            <span class="drawer-tab-chevron" aria-hidden="true">"◂"</span>
                            <span class="drawer-tab-label">"Task Roller"</span>
                        </button>
                    </div>
                    <div
                        id="webcam-drawer-rail"
                        class="webcam-drawer-rail"
                        style="display: none;"
                    >
                        <button
                            type="button"
                            id="btn-expand-webcam-drawer"
                            class="btn-webcam-drawer-tab"
                            title="Slide out Web Cams Drawer"
                            aria-label="Expand Web Cams Drawer"
                            aria-expanded="false"
                            aria-controls="webrtc-card"
                            onclick="window.satyaToggleWebcamDrawer()"
                        >
                            <span class="drawer-tab-chevron" aria-hidden="true">"◂"</span>
                            <span class="drawer-tab-label">"Web Cams"</span>
                            <span id="webcam-drawer-count-badge" class="pill pill-active drawer-count-badge">"1"</span>
                        </button>
                    </div>
                </div>
            </div>
        </section>
    }
}

/// Floating client-side Guided Combat Tutorial & Walkthrough Simulator modal shell (`#tutorial-wizard-modal`).
#[component]
pub fn TutorialWizardModal() -> impl IntoView {
    view! {
        <aside
            id="tutorial-wizard-modal"
            class="tutorial-wizard-modal"
            style="display: none;"
            role="dialog"
            aria-label="Guided Combat Tutorial"
        ></aside>
    }
}
