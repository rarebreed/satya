//! Companion Leptos component (`NotebookGmAndNpcPanes`) for the Tabletop Notebook's
//! Role-Filtered NPC Roster & Quick NPC Roll-Up Generator (`#notebook-pane-npcs`) and
//! `GM_ONLY` Document Vault, Scenario Director Dials, GM Archivist Omnisearch, and
//! Persistent GM Memory Notes (`#notebook-pane-docs`).

use leptos::prelude::*;

/// Canonical NPC roll-up archetype `<option>` pairs (`(code, label)`).
const NPC_ARCHETYPE_OPTIONS: &[(&str, &str)] = &[
    ("AUTO", "Auto-Infer from Description"),
    ("MEDICAL_DOCTOR", "General MD / Physician / Surgeon"),
    ("COMBAT_SOLDIER", "Combat Soldier / Tactical Operator"),
    (
        "DETECTIVE_INVESTIGATOR",
        "Detective / Law Enforcement Investigator",
    ),
    (
        "SYNDICATE_ENFORCER",
        "Syndicate Enforcer / Underworld Fixer",
    ),
    (
        "STEM_ENGINEER",
        "STEM Scientist / Cyber & Robotics Engineer",
    ),
    (
        "INTELLIGENCE_OPERATIVE",
        "Clandestine Intelligence Operative / Handler",
    ),
    (
        "BLUE_COLLAR_TECH",
        "Blue-Collar Technician / Mechanic / Pilot",
    ),
    (
        "FRONTIER_RANGER",
        "Frontier Ranger / Wilderness Scout & Herbalist",
    ),
];

/// Quick Scenario Director mode chips (`(mode_id, label)`).
const SCENARIO_MODE_CHIP_SPECS: &[(&str, &str)] = &[
    ("disabled", "Disable Director"),
    ("melee_combat_sim", "Melee Combat Sim"),
    ("ranged_combat_sim", "Ranged Combat Sim"),
];

/// Combat Simulator arena preset `<option>` pairs (`(code, label)`).
const COMBAT_SIM_MAP_PRESET_OPTIONS: &[(&str, &str)] = &[
    ("", "Auto Arena (Alley for Melee · Parking Garage for Ranged)"),
    ("urban_back_alley", "Urban Back Alley & Service Corridor"),
    ("parking_garage", "Multi-Level Parking Garage"),
    ("warehouse", "Logistics & High-Bay Warehouse"),
    ("derelict_corridor", "Breached Utility Tunnel & Sub-Level"),
    ("orbital_airlock", "Pressurized Transfer Airlock"),
    ("brownout_logistics_depot", "Brownout Logistics Depot & Substation"),
    ("community_clinic_annex", "Community Clinic Annex (2035)"),
    ("corporate_server_bunker", "Corporate AI 2.0 Server Bunker"),
];

/// Combat Simulator starting distance / measure `<option>` pairs (`(code, label)`).
const COMBAT_SIM_START_RANGE_OPTIONS: &[(&str, &str)] = &[
    ("auto", "Auto Starting Distance (Pocket for Melee · 25m Cover for Ranged)"),
    ("clinch", "Melee: Clinch (0.5m)"),
    ("pocket", "Melee: Pocket (1.5m)"),
    ("outer_edge", "Melee: Outer Edge (3m)"),
    ("ranged_close_12m", "Ranged: Close Engagement (12m)"),
    ("ranged_mid_25m", "Ranged: Mid Cover Firefight (25m)"),
    ("ranged_long_45m", "Ranged: Long Lane (45m)"),
];

/// Quick Scenario Director dial preset chips (`(preset_id, label)`).
const SCENARIO_PRESET_SPECS: &[(&str, &str)] = &[
    ("balanced", "Balanced Mix"),
    ("combat_heavy", "Combat & Tactical Heavy"),
    ("intrigue_drama", "Intrigue & High Drama"),
    ("investigation_heist", "Investigation & Heist"),
];

/// GM Archivist omnisearch scope `<option>` pairs (`(code, label)`).
const GM_OMNISEARCH_SCOPE_OPTIONS: &[(&str, &str)] = &[
    (
        "ALL",
        "All Sources (Rules + Docs + Memories + Sheets + Combat + Map)",
    ),
    ("RULES", "Rules Book & Mechanics Only"),
    ("GM_DOCS", "GM_ONLY Documents (Session & Persistent)"),
    ("GM_MEMORY", "GM Memory Notes & Pinned AI Facts"),
    ("CHARACTERS", "Bound Session Character Sheets"),
    ("NPCS", "Session & Starter NPCs"),
    ("LORE", "Campaign Lore & Faction Clocks"),
    ("COMBAT", "Combat Tracker & Tick Timeline"),
    ("MAP", "Tactical Map & Telemetry"),
];

/// Persistent GM Memory category `<option>` pairs (`(code, label)`).
const GM_MEMORY_CATEGORY_OPTIONS: &[(&str, &str)] = &[
    ("SCENE_STATE", "Scene State (`SCENE_STATE`)"),
    ("NPC_SECRET", "NPC Secret / Agenda (`NPC_SECRET`)"),
    ("QUEST_HOOK", "Quest Hook / Objective (`QUEST_HOOK`)"),
    ("RULING", "Table Ruling (`RULING`)"),
    (
        "ROLLING_SUMMARY",
        "Rolling Session Summary (`ROLLING_SUMMARY`)",
    ),
];

/// Renders the NPC Roster/Generator (`#notebook-pane-npcs`) and `GM_ONLY` Document Vault,
/// Scenario Director, Omnisearch, and Persistent GM Memories (`#notebook-pane-docs`) panes.
#[component]
pub fn NotebookGmAndNpcPanes() -> impl IntoView {
    view! {
        // --- TAB: NPC LIST & QUICK NPC GENERATOR (ROLE-FILTERED PLAYER vs GM/SOLO VIEW) ---
        <div
            id="notebook-pane-npcs"
            role="tabpanel"
            aria-labelledby="tab-btn-npcs"
            data-notebook-pane="npcs"
            class="notebook-pane"
            style="display: none;"
        >
            <div class="pane-toolbar">
                <div>
                    <span class="subtitle">
                        "Session NPC Roster & Quick NPC Roll-Up (Public Summary for Players · Full Psyche, Skills & Secrets for GM / Solo Mode)"
                    </span>
                </div>
                <div class="btn-row-compact">
                    <span id="npc-roster-count-pill" class="pill pill-iggy">"1 NPCs"</span>
                    <span id="npc-list-visibility-badge" class="pill pill-accent">
                        "GM / Solo View (Full Stats, Psyche & Secrets Visible)"
                    </span>
                    <button
                        type="button"
                        class="btn btn-sm btn-secondary"
                        onclick="window.satyaRefreshNpcsTab()"
                    >
                        "Refresh NPCs"
                    </button>
                </div>
            </div>

            // --- 1. NPC SELECTOR & SHORTENED DISPLAY CARD ---
            <div class="roster-bar">
                <span class="roster-title">"1. Select Session NPC to Inspect:"</span>
                <div class="form-grid">
                    <label>
                        <span>"Active Session & Campaign NPCs"</span>
                        <select
                            id="npc-roster-select"
                            onchange="window.satyaSelectNpcFromList()"
                        >
                            <option value="npc_demo_terry">
                                "Terry — General MD & Clinical Physician (Age 26)"
                            </option>
                        </select>
                    </label>
                </div>
                <div id="npc-selected-card-container" class="gm-docs-list">
                    <div class="gm-doc-card">
                        <div class="gm-doc-header">
                            <div>
                                <strong>"Terry"</strong>
                                <span class="muted">" · General MD & Clinical Physician (Age 26)"</span>
                            </div>
                            <div class="btn-row-compact">
                                <span class="pill pill-active">"Healthy & Alert"</span>
                                <span class="pill pill-accent">"Persistent Campaign NPC"</span>
                            </div>
                        </div>
                        <div class="gm-doc-meta">
                            <strong>"Public Appearance & Demeanor (Visible to All Players):"</strong>
                            <br />
                            "Terry — General MD & Clinical Physician (Age 26). Apparent demeanor: Terry is a kind general MD, but needs to feel like she belongs."
                        </div>
                        <div class="gm-doc-meta">
                            <strong>"GM / Solo Only — 9 Bipolar Psyche Highlights:"</strong>
                            " SLF 5 (Altruistic / Self-Sacrificing) · AGG 5 (Passive / Conflict-Averse / Gentle) · EGO 7 (Humble / Self-Effacing) · BLG 16 (Tribal / Group-Dependent) · OPN 14 (Curious / Open-Minded) · TRS 11 (Trusting) · CPS 16 (Empathetic)"
                        </div>
                    </div>
                </div>
            </div>

            // --- 1B. UNIVERSAL CAMPAIGN STARTER NPC CATALOG ---
            <div id="npc-campaign-catalog-panel" class="roster-bar">
                <div class="gm-doc-header">
                    <span class="roster-title">
                        "Campaign NPC Catalog (Universal Pack Roster — Load into Current Session):"
                    </span>
                    <span id="npc-campaign-catalog-status" class="pill pill-muted">
                        "awakened pack · Connect or Refresh NPCs to sync"
                    </span>
                </div>
                <div id="npc-campaign-catalog-list" class="gm-docs-list">
                    <span class="pill pill-muted">
                        "Starter campaign NPCs appear here with 1-click Load into Session."
                    </span>
                </div>
            </div>

            // --- 2. GM / SOLO QUICK NPC ROLL-UP GENERATOR ---
            <div id="npc-generator-panel" class="roster-bar">
                <span class="roster-title">
                    "2. Quick NPC Roll-Up Generator (GM & Solo Mode Only — Hidden from Non-GM Players):"
                </span>
                <div class="form-grid">
                    <label>
                        <span>"Natural-Language NPC Description / Personality & Role Prompt"</span>
                        <input
                            id="npc-gen-prompt"
                            type="text"
                            value="Terry is a kind general MD, but needs to feel like she belongs"
                            placeholder="e.g. Terry is a kind general MD, but needs to feel like she belongs"
                        />
                    </label>
                    <label>
                        <span>"Archetype Template (or Auto-Infer from Prompt)"</span>
                        <select id="npc-gen-template">
                            {NPC_ARCHETYPE_OPTIONS
                                .iter()
                                .copied()
                                .map(|(code, label)| view! { <option value=code>{label}</option> })
                                .collect_view()}
                            <optgroup label="Awakened Campaign Faction Archetypes">
                                {satya_campaign::FactionArchetypeId::ALL
                                    .iter()
                                    .copied()
                                    .map(|arch| {
                                        view! {
                                            <option value=arch.as_str()>{arch.label()}</option>
                                        }
                                    })
                                    .collect_view()}
                            </optgroup>
                        </select>
                    </label>
                    <label>
                        <span>"Optional Name Override"</span>
                        <input
                            id="npc-gen-name"
                            type="text"
                            placeholder="Leave blank to extract from prompt"
                        />
                    </label>
                    <label>
                        <span>"Adult 4-Year Career Terms"</span>
                        <select id="npc-gen-terms">
                            <option value="1">"1 Term (Age 22)"</option>
                            <option value="2" selected>"2 Terms (Age 26)"</option>
                            <option value="3">"3 Terms (Age 30)"</option>
                            <option value="4">"4 Terms (Age 34)"</option>
                        </select>
                    </label>
                </div>
                <div class="form-grid">
                    <label>
                        <span>"Optional GM-Only Secret Agenda / Notes (Never Shown to Players)"</span>
                        <input
                            id="npc-gen-secret"
                            type="text"
                            placeholder="e.g. Quietly treating wounded couriers off the books to earn their trust..."
                        />
                    </label>
                    <label class="inline-label">
                        <input id="npc-gen-persist" type="checkbox" checked />
                        <span>"Persist NPC & GM Memory Across Campaign Sessions"</span>
                    </label>
                </div>
                <div class="btn-row">
                    <button
                        type="button"
                        id="btn-generate-npc"
                        class="btn btn-sm btn-accent"
                        onclick="window.satyaGenerateNpcFromPrompt()"
                    >
                        "Roll Up NPC & Assign Skills + Psyche"
                    </button>
                    <button
                        type="button"
                        class="btn btn-sm btn-secondary"
                        onclick="window.satyaLoadSelectedNpcToSheet()"
                    >
                        "Open Selected NPC in Character Sheet Tab"
                    </button>
                </div>
            </div>
        </div>

        // --- TAB 10: CAMPAIGN (SCENARIO DIRECTOR, COMBAT SIMULATORS, GM_ONLY VAULT & MEMORIES) ---
        <div
            id="notebook-pane-docs"
            role="tabpanel"
            aria-labelledby="tab-btn-docs"
            data-notebook-pane="docs"
            class="notebook-pane"
            style="display: none;"
        >
            <div class="pane-toolbar">
                <div>
                    <span class="subtitle">
                        "Campaign & Scenario Director, Combat Simulators, GM_ONLY Vault, Persistent Memory & Omnisearch"
                    </span>
                </div>
                <div class="btn-row-compact">
                    <span id="gm-docs-count-pill" class="pill pill-iggy">"0 GM Docs"</span>
                    <span id="gm-memories-count-pill" class="pill pill-accent">"0 GM Memories"</span>
                    <button
                        type="button"
                        class="btn btn-sm btn-secondary"
                        onclick="window.satyaRefreshGmDocuments(); window.satyaRefreshGmMemories();"
                    >
                        "Refresh"
                    </button>
                </div>
            </div>

            // --- SCENARIO & CAMPAIGN DIRECTOR DESIGNER (PLOT GUIDE + PACING + COMBAT SIMULATORS + DIALS) ---
            <div id="scenario-director-designer-panel" class="roster-bar">
                <div class="gm-doc-header">
                    <span class="roster-title">
                        "Scenario & Campaign Director (Flow Mode, Game-Time Pacing, Combat Simulators & Event Dials):"
                    </span>
                    <span id="scenario-dials-summary-pill" class="pill pill-active">
                        "Subjective Game Time (~20m narrative · Combat: Paused) · Top: Combat & Ambush: 15% · Mysterious Stranger: 11% · New NPC Arrives: 11%"
                    </span>
                </div>
                <div class="preset-users">
                    <span class="subtitle">"Quick Modes:"</span>
                    {SCENARIO_MODE_CHIP_SPECS
                        .iter()
                        .copied()
                        .map(|(mode_id, label)| {
                            let onclick_js =
                                format!("window.satyaSelectScenarioFlowMode('{mode_id}')");
                            view! {
                                <button
                                    type="button"
                                    class="btn-chip"
                                    onclick=onclick_js
                                >
                                    {label}
                                </button>
                            }
                        })
                        .collect_view()}
                </div>
                <div class="form-grid">
                    <label>
                        <span>"Director Flow Mode (`flow_mode`)"</span>
                        <select
                            id="scenario-flow-mode"
                            onchange="window.satyaOnScenarioFlowModeChanged()"
                        >
                            <option value="hybrid" selected>
                                "Hybrid (Overarching Plot Milestones + Weighted Emergent Dials)"
                            </option>
                            <option value="scenario_driven">
                                "Scenario-Driven (Non-Railroaded Overarching Plot Adaptation)"
                            </option>
                            <option value="free_form">
                                "Free-Form Sandbox (Sample Purely from Event Probability Dials)"
                            </option>
                            <option value="disabled">
                                "Disabled (No Automatic Scenario Director Beats)"
                            </option>
                            <option value="melee_combat_sim">
                                "Melee Combat Simulator (Close-Quarters Action Mode Referee · No Story Beats)"
                            </option>
                            <option value="ranged_combat_sim">
                                "Ranged Combat Simulator (Ballistic Firefight Action Mode Referee · No Story Beats)"
                            </option>
                        </select>
                    </label>
                </div>

                <div
                    id="scenario-combat-sim-panel"
                    class="roster-bar"
                    style="display: none;"
                >
                    <div class="gm-doc-header">
                        <span class="roster-title">
                            "Tactical Combat Simulator Setup (Melee / Ranged)"
                        </span>
                        <span class="pill pill-accent">"Action Mode · Zero Story Beats"</span>
                    </div>
                    <p class="subtitle">
                        "Generates a tactical arena map, spawns a combat-ready hostile opponent, activates the Count-Up Tick clock, and switches the AI GM into strict Action Mode referee/adversary."
                    </p>
                    <div class="form-grid">
                        <label>
                            <span>"Arena Map Preset"</span>
                            <select
                                id="scenario-sim-map-preset"
                                onchange="window.satyaUpdateScenarioDialReadouts()"
                            >
                                {COMBAT_SIM_MAP_PRESET_OPTIONS
                                    .iter()
                                    .copied()
                                    .map(|(code, label)| view! { <option value=code>{label}</option> })
                                    .collect_view()}
                            </select>
                        </label>
                        <label>
                            <span>"Hostile Opponent Archetype"</span>
                            <select
                                id="scenario-sim-opponent"
                                onchange="window.satyaUpdateScenarioDialReadouts()"
                            >
                                {NPC_ARCHETYPE_OPTIONS
                                    .iter()
                                    .copied()
                                    .filter(|(code, _)| *code != "AUTO")
                                    .map(|(code, label)| {
                                        let is_def = code == "COMBAT_SOLDIER";
                                        view! { <option value=code selected=is_def>{label}</option> }
                                    })
                                    .collect_view()}
                                <optgroup label="Awakened Campaign Faction Archetypes">
                                    {satya_campaign::FactionArchetypeId::ALL
                                        .iter()
                                        .copied()
                                        .map(|arch| {
                                            view! {
                                                <option value=arch.as_str()>{arch.label()}</option>
                                            }
                                        })
                                        .collect_view()}
                                </optgroup>
                            </select>
                        </label>
                        <label>
                            <span>"Starting Engagement Distance / Measure"</span>
                            <select
                                id="scenario-sim-start-range"
                                onchange="window.satyaUpdateScenarioDialReadouts()"
                            >
                                {COMBAT_SIM_START_RANGE_OPTIONS
                                    .iter()
                                    .copied()
                                    .map(|(code, label)| view! { <option value=code>{label}</option> })
                                    .collect_view()}
                            </select>
                        </label>
                    </div>
                    <div class="btn-row">
                        <button
                            type="button"
                            id="btn-launch-combat-sim"
                            class="btn btn-sm btn-accent"
                            onclick="window.satyaLaunchCombatSimulator()"
                        >
                            "Launch / Reset Combat Simulation"
                        </button>
                    </div>
                </div>

                <div id="scenario-director-pacing-controls">
                    <div class="form-grid">
                        <label>
                            <span>"Beat Pacing Clock (`pacing_mode`)"</span>
                            <select
                                id="scenario-pacing-mode"
                                onchange="window.satyaUpdateScenarioDialReadouts()"
                            >
                                <option value="game_time_subjective" selected>
                                    "Game Time & Subjective Pacing (Recommended — Narrative Minutes + AI GM Discretion)"
                                </option>
                                <option value="turn_count">
                                    "Legacy Chat-Turn Counter (Fixed Turn Probability & Ceiling)"
                                </option>
                            </select>
                        </label>
                        <label id="scenario-narrative-minutes-wrap">
                            <span>"Target Narrative Game Time per Beat (`narrative_beat_target_minutes`, 5-240m)"</span>
                            <input
                                id="scenario-narrative-minutes"
                                type="number"
                                min="5"
                                max="240"
                                step="5"
                                value="20"
                                onchange="window.satyaUpdateScenarioDialReadouts()"
                            />
                        </label>
                        <label>
                            <span>"During Active Combat (`combat_beat_policy`)"</span>
                            <select
                                id="scenario-combat-beat-policy"
                                onchange="window.satyaUpdateScenarioDialReadouts()"
                            >
                                <option value="paused" selected>
                                    "Paused / Disabled During Combat (Recommended)"
                                </option>
                                <option value="strict_game_time">
                                    "Strict Combat Game Time (Reinforcements / Hazards / Clocks Only)"
                                </option>
                            </select>
                        </label>
                        <label id="scenario-combat-interval-wrap" style="display: none;">
                            <span>"Combat Escalation Interval (`combat_beat_interval_sec`, 10-600s)"</span>
                            <input
                                id="scenario-combat-interval-sec"
                                type="number"
                                min="10"
                                max="600"
                                step="10"
                                value="60"
                                onchange="window.satyaUpdateScenarioDialReadouts()"
                            />
                        </label>
                    </div>
                    <div id="scenario-legacy-turn-controls" class="form-grid" style="display: none;">
                        <label>
                            <span>
                                "Per-Turn Emergent Beat Probability (`beat_probability_per_turn`): "
                                <strong id="scenario-beat-prob-val" class="mono">"35% / turn"</strong>
                            </span>
                            <input
                                id="scenario-beat-prob"
                                type="range"
                                min="0"
                                max="100"
                                step="5"
                                value="35"
                                oninput="window.satyaUpdateScenarioDialReadouts()"
                            />
                        </label>
                        <label>
                            <span>"Max Rabbit-Hole Turn Ceiling (`beat_interval_turns`, 1-20)"</span>
                            <input
                                id="scenario-beat-interval"
                                type="number"
                                min="1"
                                max="20"
                                value="3"
                                onchange="window.satyaUpdateScenarioDialReadouts()"
                            />
                        </label>
                    </div>
                </div>

                <div id="scenario-director-dials-section">
                    <div class="preset-users">
                        <span class="subtitle">"Quick Dial Presets:"</span>
                        {SCENARIO_PRESET_SPECS
                            .iter()
                            .copied()
                            .map(|(preset_id, label)| {
                                let onclick_js =
                                    format!("window.satyaApplyScenarioPreset('{preset_id}')");
                                view! {
                                    <button
                                        type="button"
                                        class="btn-chip"
                                        onclick=onclick_js
                                    >
                                        {label}
                                    </button>
                                }
                            })
                            .collect_view()}
                    </div>
                    <label>
                        <span>"Campaign Premise / Overarching Scenario Guide"</span>
                        <input
                            id="scenario-premise"
                            type="text"
                            value="Orbital quarantine aboard Aethelgard Sector 4; rival syndicates vying over synthetic telemetry."
                            placeholder="e.g. Orbital quarantine aboard Aethelgard Sector 4..."
                        />
                    </label>
                    <label>
                        <span>
                            "Planned Scenario Milestones / Plot Beats (One per line — AI GM adapts these to player actions without railroading)"
                        </span>
                        <textarea
                            id="scenario-planned-beats"
                            class="gm-doc-textarea"
                            rows="3"
                            placeholder="e.g.\nEncrypted distress beacon from Bio-Lab 3 reveals a survivor.\nSyndicate enforcers lock down the tramway where the crew is operating."
                        ></textarea>
                    </label>
                    <div>
                        <span class="subtitle">
                            "Event Probability Dials (0 = Disable Event Completely · Higher = Higher Relative Probability):"
                        </span>
                        <div class="scenario-dial-grid">
                            {satya_schema::ScenarioDialId::ALL
                                .into_iter()
                                .map(|dial| {
                                    let slug = dial.slug();
                                    let default_w = dial.default_weight();
                                    let input_id = format!("scenario-dial-{slug}");
                                    let val_id = format!("scenario-dial-val-{slug}");
                                    let default_str = default_w.to_string();
                                    let readout_init = format!("{default_w}");
                                    view! {
                                        <div class="scenario-dial-card">
                                            <div class="scenario-dial-header">
                                                <strong>{dial.label()}</strong>
                                                <span id=val_id class="mono">{readout_init}</span>
                                            </div>
                                            <span class="subtitle">{dial.pillar_hint()}</span>
                                            <input
                                                id=input_id
                                                type="range"
                                                min="0"
                                                max="100"
                                                step="5"
                                                value=default_str
                                                oninput="window.satyaUpdateScenarioDialReadouts()"
                                            />
                                        </div>
                                    }
                                })
                                .collect_view()}
                        </div>
                    </div>
                </div>

                <div class="btn-row">
                    <label class="checkbox-label">
                        <input id="scenario-persistent" type="checkbox" checked=true />
                        <span>"Persist Scenario Director Config in Campaign/Session SQLite Vault (`mem-scenario-director`)"</span>
                    </label>
                    <button
                        type="button"
                        id="btn-save-scenario-director"
                        class="btn btn-sm btn-accent"
                        onclick="window.satyaSaveScenarioDirectorConfig()"
                    >
                        "Save & Pin Scenario Director Config"
                    </button>
                </div>
            </div>

            // --- GM ARCHIVIST PANEL (RULES + PERSISTENT GM DOCS + GM MEMORIES + SHEETS + COMBAT + MAP) ---
            <div class="roster-bar">
                <span class="roster-title">"0. GM Archivist (information lookup)"</span>
                <div class="form-grid">
                    <label>
                        <span>"Search Query"</span>
                        <input
                            id="gm-omnisearch-input"
                            type="text"
                            placeholder="e.g. Sara Valkyrie, bleeding trauma, tick timeline, or secret objective..."
                            onchange="window.satyaSearchGmOmnisearch()"
                        />
                    </label>
                    <label>
                        <span>"Lookup Scope"</span>
                        <select
                            id="gm-omnisearch-scope"
                            onchange="window.satyaSearchGmOmnisearch()"
                        >
                            {GM_OMNISEARCH_SCOPE_OPTIONS
                                .iter()
                                .copied()
                                .map(|(code, label)| view! { <option value=code>{label}</option> })
                                .collect_view()}
                        </select>
                    </label>
                </div>
                <div class="btn-row">
                    <button
                        type="button"
                        id="btn-gm-omnisearch"
                        class="btn btn-sm btn-primary"
                        onclick="window.satyaSearchGmOmnisearch()"
                    >
                        "Search GM Vault & Rules"
                    </button>
                </div>
                <div id="gm-omnisearch-results" class="gm-docs-list">
                    <span class="pill pill-muted">"Enter a query above to search across Rules, Persistent GM Docs, GM Memory Notes, Character Sheets, Combat Tracker, and Map state."</span>
                </div>
            </div>

            <div class="roster-bar">
                <span class="roster-title">"1. Specify File: Upload Local File, from Google Drive, or Load Demo Preset:"</span>
                <div class="preset-users">
                    <button
                        type="button"
                        class="btn-chip"
                        onclick="window.satyaLoadGmDocPreset('doc')"
                    >
                        "Demo Preset: Sara Dossier (gdoc-demo-sara)"
                    </button>
                    <button
                        type="button"
                        class="btn-chip"
                        onclick="window.satyaLoadGmDocPreset('sheet')"
                    >
                        "Demo Preset: Squad Loadout (gsheet-demo-gear)"
                    </button>
                </div>
                <div id="gm-doc-file-row" class="form-grid">
                    <label for="gm-doc-file-input">
                        <span>"Choose Local File or Exported Google Doc/Sheet (.md, .txt, .csv, <= 32 KB)"</span>
                        <input
                            id="gm-doc-file-input"
                            class="gm-doc-file-input"
                            type="file"
                            accept=".txt,.md,.markdown,.csv,.tsv"
                            onchange="window.satyaGmDocFileSelected()"
                        />
                    </label>
                </div>
                <div class="form-grid">
                    <label>
                        <span>"Document Title"</span>
                        <input
                            id="gm-doc-title"
                            type="text"
                            placeholder="e.g. Character Backstory or Gear Sheet"
                            value=""
                        />
                    </label>
                    <label>
                        <span>"Document Source (`GM_ONLY`)"</span>
                        <select
                            id="gm-doc-source"
                            onchange="window.satyaGmDocSourceChanged()"
                        >
                            <option value="DIRECT_TEXT_UPLOAD">"Direct Text / Markdown / CSV (<= 32 KB)"</option>
                            <option value="GOOGLE_DOC">"Google Doc (drive.file Single-File Scope)"</option>
                            <option value="GOOGLE_SHEET">"Google Sheet (drive.file Single-File Scope)"</option>
                        </select>
                    </label>
                </div>
                <div class="form-grid">
                    <label class="checkbox-label">
                        <input id="gm-doc-persistent" type="checkbox" checked=true />
                        <span>"Persist across sessions (save to Campaign/Session SQLite GM Vault)"</span>
                    </label>
                    <label>
                        <span>"Campaign Tag / Scope (defaults to current Session ID)"</span>
                        <input
                            id="gm-doc-campaign-tag"
                            type="text"
                            placeholder="Optional campaign tag (e.g. campaign-alpha)"
                        />
                    </label>
                </div>
                <div id="gm-doc-google-row" class="form-grid" style="display: none;">
                    <label>
                        <span>"Google Drive File ID or Full Google Docs/Sheets URL (`drive.file`)"</span>
                        <input
                            id="gm-doc-google-id"
                            type="text"
                            placeholder="Paste https://docs.google.com/document/d/<ID>/edit or File ID"
                            value="gdoc-demo-sara"
                            onchange="window.satyaGmDocUrlChanged()"
                        />
                    </label>
                    <div class="btn-row">
                        <button
                            type="button"
                            id="btn-google-picker"
                            class="btn btn-sm btn-primary"
                            onclick="window.satyaOpenGoogleDrivePicker()"
                        >
                            "Pick from Google Drive (drive.file)..."
                        </button>
                        <button
                            type="button"
                            id="btn-toggle-google-oauth-cfg"
                            class="btn btn-sm btn-secondary"
                            onclick="window.satyaToggleGoogleOauthConfig()"
                        >
                            "Google OAuth Credentials"
                        </button>
                    </div>
                </div>
                <div id="gm-google-oauth-config-row" class="form-grid" style="display: none;">
                    <label>
                        <span>"Google Cloud OAuth 2.0 Web Client ID (or set in `config/storage.toml`)"</span>
                        <input
                            id="gm-google-client-id"
                            type="text"
                            autocorrect="off"
                            autocapitalize="off"
                            spellcheck="false"
                            placeholder="e.g. 123456789-abc.apps.googleusercontent.com"
                        />
                    </label>
                    <label>
                        <span>"Google Cloud Picker API Key (`google.picker.PickerBuilder`)"</span>
                        <input
                            id="gm-google-api-key"
                            type="password"
                            autocomplete="off"
                            autocorrect="off"
                            autocapitalize="off"
                            spellcheck="false"
                            placeholder="Optional Picker API Key (AIza...)"
                        />
                    </label>
                </div>
                <label>
                    <span>"Plain-Text / Markdown / CSV Snapshot (Images, HTML & Prompt-Injection Stripped on Ingest)"</span>
                    <textarea
                        id="gm-doc-content"
                        class="gm-doc-textarea"
                        rows="4"
                        placeholder="Paste Markdown, character notes, or CSV table here, choose a local file above, or pick from Google Drive..."
                    ></textarea>
                </label>
                <div class="btn-row">
                    <button
                        type="button"
                        id="btn-submit-gm-doc"
                        class="btn btn-sm btn-accent"
                        onclick="window.satyaSubmitGmDocument()"
                    >
                        "Submit to GM Only (Human & AI GM)"
                    </button>
                </div>
                <div id="gm-doc-feedback" class="feedback-box" aria-live="polite"></div>
            </div>

            <div class="roster-bar">
                <span class="roster-title">"Session & Persistent GM_ONLY Documents:"</span>
                <div id="gm-docs-list" class="gm-docs-list">
                    <span class="pill pill-muted">"No GM_ONLY documents submitted in this session yet."</span>
                </div>
            </div>

            // --- PERSISTENT GM MEMORY NOTES & PINNED AI GM FACTS ---
            <div class="roster-bar">
                <span class="roster-title">"2. Persistent GM Memory Notes & Pinned AI GM Facts (Shared Human + AI GM Campaign Memory):"</span>
                <div class="form-grid">
                    <label>
                        <span>"Memory Note Title / Fact Key"</span>
                        <input
                            id="gm-memory-title"
                            type="text"
                            placeholder="e.g. Dock 7 Ambush Trigger or Ruling: Zero-G Recoil"
                        />
                    </label>
                    <label>
                        <span>"Memory Category"</span>
                        <select id="gm-memory-category">
                            {GM_MEMORY_CATEGORY_OPTIONS
                                .iter()
                                .copied()
                                .map(|(code, label)| view! { <option value=code>{label}</option> })
                                .collect_view()}
                        </select>
                    </label>
                </div>
                <div class="form-grid">
                    <label class="checkbox-label">
                        <input id="gm-memory-pinned" type="checkbox" checked=true />
                        <span>"Pin to AI GM Core Working Memory (always visible in AI GM system header)"</span>
                    </label>
                    <label class="checkbox-label">
                        <input id="gm-memory-persistent" type="checkbox" checked=true />
                        <span>"Persist across sessions in Campaign/Session SQLite Vault"</span>
                    </label>
                </div>
                <label>
                    <span>"GM Memory Fact / Ruling / Scene Note (`<= 16 KB`)"</span>
                    <textarea
                        id="gm-memory-content"
                        class="gm-doc-textarea"
                        rows="3"
                        placeholder="Record a persistent GM note, NPC secret, or table ruling that both Human and AI GMs will remember across sessions..."
                    ></textarea>
                </label>
                <div class="btn-row">
                    <button
                        type="button"
                        id="btn-submit-gm-memory"
                        class="btn btn-sm btn-accent"
                        onclick="window.satyaSubmitGmMemory()"
                    >
                        "Save GM Memory Note"
                    </button>
                </div>
                <div id="gm-memories-list" class="gm-docs-list">
                    <span class="pill pill-muted">"No persistent GM memory notes recorded in this session yet."</span>
                </div>
            </div>
        </div>

        <div
            id="gm-archivist-modal"
            class="gm-archivist-modal-backdrop"
            style="display: none;"
            role="dialog"
            aria-modal="true"
            aria-labelledby="gm-archivist-modal-title"
        >
            <div class="gm-archivist-modal-card">
                <div class="gm-doc-header">
                    <div>
                        <strong id="gm-archivist-modal-title">"GM Archivist Entry"</strong>
                        <div id="gm-archivist-modal-meta" class="subtitle"></div>
                    </div>
                    <button
                        type="button"
                        id="btn-close-gm-archivist-modal"
                        class="btn btn-sm btn-secondary"
                        onclick="window.satyaCloseArchivistModal()"
                    >
                        "Close"
                    </button>
                </div>
                <div id="gm-archivist-modal-body" class="gm-archivist-modal-body satya-rules-article"></div>
                <div id="gm-archivist-modal-actions" class="btn-row-compact"></div>
            </div>
        </div>
    }
}
