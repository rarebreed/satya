//! Companion Leptos component (`NotebookReferencePanes`) for the Tabletop Notebook's
//! Combat Tracker (`#notebook-pane-combat`), Satya TTRPG Rules Book (`#notebook-pane-rules`),
//! GM/NPC panes ([`NotebookGmAndNpcPanes`]), and Apache Iggy Inspector (`#notebook-pane-iggy`).

pub use crate::views_notebook_gm::*;

use leptos::prelude::*;

const COMBAT_DRAWER_CATEGORIES: [satya_engine::CombatMoveCategory; 6] = [
    satya_engine::CombatMoveCategory::Control,
    satya_engine::CombatMoveCategory::Strike,
    satya_engine::CombatMoveCategory::Intercept,
    satya_engine::CombatMoveCategory::Maneuver,
    satya_engine::CombatMoveCategory::RangedShot,
    satya_engine::CombatMoveCategory::RangedManeuver,
];

/// Renders the Combat Tracker, Rules Book, [`NotebookGmAndNpcPanes`], and Apache Iggy panes
/// inside `.notebook-body`.
#[component]
pub fn NotebookReferencePanes() -> impl IntoView {
    view! {
        // --- TAB 5: COMBAT TRACKER (SELECTABLE MELEE & RANGED WORKBENCH) ---
        <div
            id="notebook-pane-combat"
            role="tabpanel"
            aria-labelledby="tab-btn-combat"
            data-notebook-pane="combat"
            class="notebook-pane"
            style="display: none;"
        >
            <div class="pane-toolbar">
                <div class="model-controls-row">
                    <div class="combat-mode-toggle" role="group" aria-label="Combat Mode">
                        <button
                            id="combat-mode-btn-melee"
                            type="button"
                            class="btn btn-sm combat-mode-btn is-active"
                            onclick="window.satyaSetCombatMode('melee')"
                        >
                            "Melee Combat"
                        </button>
                        <button
                            id="combat-mode-btn-ranged"
                            type="button"
                            class="btn btn-sm combat-mode-btn"
                            onclick="window.satyaSetCombatMode('ranged')"
                        >
                            "Ranged Firefight"
                        </button>
                    </div>
                    <label class="inline-label" for="ttrpg-stance">
                        <span>"Combat Action / Technique"</span>
                        <select
                            id="ttrpg-stance"
                            onchange="window.satyaOnCombatTrackerTechniqueChange()"
                        >
                            <option value="">"Non-Combat Task (TC 10)"</option>
                            {COMBAT_DRAWER_CATEGORIES
                                .iter()
                                .copied()
                                .map(|cat| {
                                    let group_label = cat.label();
                                    let opts = satya_engine::canonical_combat_technique_catalog()
                                        .iter()
                                        .filter(move |spec| spec.category == cat)
                                        .map(|spec| {
                                            let code = spec.id.as_str();
                                            let label = format!(
                                                "{} ({} TC = {}d + {}a)",
                                                spec.name,
                                                spec.base_total_tc,
                                                spec.base_tc_decide,
                                                spec.base_tc_act,
                                            );
                                            view! { <option value={code}>{label}</option> }
                                        })
                                        .collect_view();
                                    view! { <optgroup label=group_label>{opts}</optgroup> }
                                })
                                .collect_view()}
                        </select>
                    </label>
                </div>
                <div class="btn-row-compact">
                    <span id="combat-round-pill" class="pill pill-active">"Window 1 · Tick 0 (0.00s)"</span>
                    <button
                        type="button"
                        class="btn btn-sm btn-accent"
                        onclick="window.satyaCommitPlannedCombatAction()"
                        title="Advance clock by planned action's Effective TC"
                    >
                        "+Commit (+TC)"
                    </button>
                    <button
                        type="button"
                        class="btn btn-sm btn-secondary"
                        onclick="window.satyaAdvanceCombatTick(1)"
                    >
                        "+1 Tick"
                    </button>
                    <button
                        type="button"
                        class="btn btn-sm btn-secondary"
                        onclick="window.satyaAdvanceCombatTick(5)"
                    >
                        "+5 Ticks"
                    </button>
                    <button
                        type="button"
                        class="btn btn-sm btn-secondary"
                        onclick="window.satyaAdvanceCombatTick(0)"
                    >
                        "Reset Clock"
                    </button>
                </div>
            </div>

            <div
                id="combat-tick-strip"
                class="combat-tick-strip"
                inner_html=satya_ui_core::default_combat_tick_strip_html()
            ></div>

            <div id="combat-workbench-panel" class="combat-workbench-panel">
                <div class="combat-triad-row">
                    <label class="combat-field">
                        <span>"Triad Preset"</span>
                        <select
                            id="combat-triad-preset"
                            onchange="window.satyaOnCombatWorkbenchInput()"
                        >
                            {satya_ui_core::TriadPreset::ALL
                                .iter()
                                .map(|preset| {
                                    let sel = *preset == satya_ui_core::TriadPreset::Balanced;
                                    view! { <option value=preset.code() selected=sel>{preset.label()}</option> }
                                })
                                .collect_view()}
                            <option value="custom">"Custom T / C / F"</option>
                        </select>
                    </label>
                    <div class="combat-triad-stepper">
                        <span class="combat-stepper-lbl">"Tempo (T)"</span>
                        <div class="combat-stepper-ctrl">
                            <button type="button" class="btn-chip" onclick="window.satyaNudgeCombatTriad('t', -1)">"-"</button>
                            <input
                                id="combat-pool-tempo"
                                type="number"
                                min="0"
                                max="30"
                                value="6"
                                oninput="window.satyaNudgeCombatTriad('t', 0)"
                            />
                            <button type="button" class="btn-chip" onclick="window.satyaNudgeCombatTriad('t', 1)">"+"</button>
                        </div>
                    </div>
                    <div class="combat-triad-stepper">
                        <span class="combat-stepper-lbl">"Control (C)"</span>
                        <div class="combat-stepper-ctrl">
                            <button type="button" class="btn-chip" onclick="window.satyaNudgeCombatTriad('c', -1)">"-"</button>
                            <input
                                id="combat-pool-control"
                                type="number"
                                min="0"
                                max="30"
                                value="6"
                                oninput="window.satyaNudgeCombatTriad('c', 0)"
                            />
                            <button type="button" class="btn-chip" onclick="window.satyaNudgeCombatTriad('c', 1)">"+"</button>
                        </div>
                    </div>
                    <div class="combat-triad-stepper">
                        <span class="combat-stepper-lbl">"Force (F)"</span>
                        <div class="combat-stepper-ctrl">
                            <button type="button" class="btn-chip" onclick="window.satyaNudgeCombatTriad('f', -1)">"-"</button>
                            <input
                                id="combat-pool-force"
                                type="number"
                                min="0"
                                max="30"
                                value="6"
                                oninput="window.satyaNudgeCombatTriad('f', 0)"
                            />
                            <button type="button" class="btn-chip" onclick="window.satyaNudgeCombatTriad('f', 1)">"+"</button>
                        </div>
                    </div>
                    <label class="combat-field">
                        <span>"Morale"</span>
                        <select
                            id="combat-morale-select"
                            onchange="window.satyaOnCombatWorkbenchInput()"
                        >
                            {satya_engine::MoraleState::ALL
                                .iter()
                                .copied()
                                .map(|m| {
                                    let code = m.as_str();
                                    let is_def = m == satya_engine::MoraleState::Steady;
                                    let label = format!("{} ({:+} Pool)", m.label(), m.pool_modifier());
                                    view! { <option value={code} selected=is_def>{label}</option> }
                                })
                                .collect_view()}
                        </select>
                    </label>
                    <label class="combat-field combat-field-xs">
                        <span>"CUF Rank"</span>
                        <input
                            id="combat-cuf-rank"
                            type="number"
                            min="0"
                            max="6"
                            value="1"
                            oninput="window.satyaOnCombatWorkbenchInput()"
                        />
                    </label>
                    <label class="combat-check">
                        <input
                            id="combat-unoriented-crisis"
                            type="checkbox"
                            onchange="window.satyaOnCombatWorkbenchInput()"
                        />
                        <span>"Crisis Shock"</span>
                    </label>
                    <label
                        class="combat-check"
                        title="Show all engine weapons instead of only readied weapons on your Character Sheet"
                    >
                        <input
                            id="combat-weapons-all-catalog"
                            type="checkbox"
                            onchange="window.satyaToggleCombatWeaponCatalogScope()"
                        />
                        <span>"All Catalog"</span>
                    </label>
                    <span id="combat-weapon-scope-hint" class="pill pill-muted">"All Catalog"</span>
                </div>

                <div id="combat-melee-panel" class="combat-mode-subpanel" style="display: flex;">
                    <div id="combat-melee-engagements-wrap" class="combat-target-panel"></div>
                    <div class="combat-sub-section">
                        <span class="combat-sub-label">"Standing + Ground Measure:"</span>
                        <div class="combat-measure-ladder">
                            {satya_engine::MeasureBand::ALL
                                .iter()
                                .copied()
                                .map(|m| {
                                    let code = m.as_str();
                                    let id = format!("combat-measure-btn-{code}");
                                    let js_arg = format!("window.satyaSetCombatMeasure('{code}')");
                                    let mut cls = String::from("btn-chip combat-measure-btn");
                                    if m.is_ground() {
                                        cls.push_str(" is-ground");
                                    }
                                    if m == satya_engine::MeasureBand::Pocket {
                                        cls.push_str(" is-active");
                                    }
                                    view! {
                                        <button id={id} type="button" class={cls} onclick={js_arg}>
                                            {m.label()}
                                        </button>
                                    }
                                })
                                .collect_view()}
                        </div>
                    </div>

                    <div class="combat-workbench-grid">
                        <div class="combat-posture-grid" role="group" aria-label="Combat Posture">
                            {satya_engine::CombatPostureMode::ALL
                                .iter()
                                .copied()
                                .map(|p| {
                                    let code = p.as_str();
                                    let id = format!("combat-posture-btn-{code}");
                                    let js_arg = format!("window.satyaSetCombatPosture('{code}')");
                                    let spec = p.spec();
                                    let cls = if p == satya_engine::CombatPostureMode::Neutral {
                                        "combat-posture-btn is-active"
                                    } else {
                                        "combat-posture-btn"
                                    };
                                    let stats = format!(
                                        "G {:+} · R {:+} · TC {:+}{}",
                                        spec.guard_mod,
                                        spec.root_mod,
                                        spec.attack_tc_mod,
                                        if spec.armed_reflex_counter { " · Counter" } else { "" },
                                    );
                                    view! {
                                        <button id={id} type="button" class={cls} onclick={js_arg}>
                                            <strong>{p.label()}</strong>
                                            <span>{stats}</span>
                                        </button>
                                    }
                                })
                                .collect_view()}
                        </div>
                        <div class="combat-opening-row">
                            <span class="combat-sub-label">"Opening (Suki):"</span>
                            {satya_engine::OpeningTier::ALL
                                .iter()
                                .copied()
                                .map(|o| {
                                    let code = o.as_str();
                                    let id = format!("combat-opening-btn-{code}");
                                    let js_arg = format!("window.satyaSetCombatOpening('{code}')");
                                    let cls = if o == satya_engine::OpeningTier::None {
                                        "btn-chip combat-opening-btn is-active"
                                    } else {
                                        "btn-chip combat-opening-btn"
                                    };
                                    view! {
                                        <button id={id} type="button" class={cls} onclick={js_arg}>
                                            {o.label()}
                                        </button>
                                    }
                                })
                                .collect_view()}
                        </div>
                    </div>

                    <div class="combat-workbench-row">
                        <label class="combat-field">
                            <span>"Melee Weapon"</span>
                            <select
                                id="combat-melee-weapon"
                                onchange="window.satyaOnCombatWorkbenchInput()"
                            >
                                <option value="" selected>"Unarmed (Natural Weapons)"</option>
                                {satya_engine::MELEE_WEAPON_CATALOG
                                    .iter()
                                    .map(|w| {
                                        let code = w.id.as_str();
                                        let label = format!("{} (Rch {}-{})", w.name, w.min_reach, w.max_reach);
                                        view! { <option value={code}>{label}</option> }
                                    })
                                    .collect_view()}
                            </select>
                        </label>
                        <label class="combat-field">
                            <span>"Grip"</span>
                            <select
                                id="combat-weapon-grip"
                                onchange="window.satyaOnCombatWorkbenchInput()"
                            >
                                {satya_engine::WeaponGripMode::ALL
                                    .iter()
                                    .copied()
                                    .map(|g| {
                                        let code = g.as_str();
                                        let is_def = g == satya_engine::WeaponGripMode::OneHanded;
                                        view! { <option value={code} selected=is_def>{g.label()}</option> }
                                    })
                                    .collect_view()}
                            </select>
                        </label>
                        <label class="combat-field">
                            <span>"Ground Role"</span>
                            <select
                                id="combat-ground-role"
                                onchange="window.satyaOnCombatWorkbenchInput()"
                            >
                                {satya_engine::GroundRole::ALL
                                    .iter()
                                    .copied()
                                    .map(|g| {
                                        let code = g.as_str();
                                        let is_def = g == satya_engine::GroundRole::Standing;
                                        view! { <option value={code} selected=is_def>{g.label()}</option> }
                                    })
                                    .collect_view()}
                            </select>
                        </label>
                        <label class="combat-field combat-field-sm">
                            <span>"Elevation"</span>
                            <select
                                id="combat-elevation"
                                onchange="window.satyaOnCombatWorkbenchInput()"
                            >
                                <option value="-1.5">"-1.5m Uphill"</option>
                                <option value="0" selected>"0m Level"</option>
                                <option value="1.5">"+1.5m High (+1 Rch)"</option>
                            </select>
                        </label>
                        <label class="combat-field combat-field-xs">
                            <span>"Opp R_eff"</span>
                            <input
                                id="combat-opp-reach"
                                type="number"
                                min="0"
                                max="14"
                                value="2"
                                oninput="window.satyaOnCombatWorkbenchInput()"
                            />
                        </label>
                        <label class="combat-field combat-field-xs">
                            <span>"Opp Guard"</span>
                            <input
                                id="combat-def-guard"
                                type="number"
                                min="0"
                                max="25"
                                value="7"
                                oninput="window.satyaOnCombatWorkbenchInput()"
                            />
                        </label>
                        <label class="combat-check">
                            <input
                                id="combat-poised-opp"
                                type="checkbox"
                                checked
                                onchange="window.satyaOnCombatWorkbenchInput()"
                            />
                            <span>"Poised Opp"</span>
                        </label>
                    </div>
                </div>

                <div id="combat-ranged-panel" class="combat-mode-subpanel" style="display: none;">
                    <div id="combat-ranged-targets-wrap" class="combat-target-panel"></div>
                    <div class="combat-workbench-row">
                        <label class="combat-field">
                            <span>"Firearm Platform"</span>
                            <select
                                id="combat-firearm-preset"
                                onchange="window.satyaOnCombatWorkbenchInput()"
                            >
                                {satya_engine::CANONICAL_FIREARM_PRESETS
                                    .iter()
                                    .map(|(id, spec)| {
                                        let is_def = *id == "hk416_carbine_556";
                                        view! { <option value={*id} selected=is_def>{spec.name}</option> }
                                    })
                                    .collect_view()}
                            </select>
                        </label>
                        <label class="combat-field combat-field-sm">
                            <span>"Distance (m)"</span>
                            <input
                                id="combat-ranged-distance"
                                type="number"
                                min="0"
                                max="2000"
                                step="0.1"
                                value="25"
                                oninput="window.satyaOnCombatWorkbenchInput()"
                            />
                        </label>
                        <label class="combat-field">
                            <span>"Target Cover"</span>
                            <select
                                id="combat-ranged-cover"
                                onchange="window.satyaOnCombatWorkbenchInput()"
                            >
                                <option value="0" selected>"0 · Open Target"</option>
                                <option value="2">"+2 Δ_ext · Overmatched Cover"</option>
                                <option value="3">"+3 Δ_ext · Concealment / Foliage"</option>
                                <option value="4">"+4 Δ_ext · Hard / Low Cover"</option>
                                <option value="6">"+6 Δ_ext · High Cover / Slit"</option>
                            </select>
                        </label>
                        <label class="combat-check">
                            <input
                                id="combat-ranged-braced"
                                type="checkbox"
                                onchange="window.satyaOnCombatWorkbenchInput()"
                            />
                            <span>"Braced (-3 Recoil R)"</span>
                        </label>
                    </div>
                </div>
            </div>

            <div
                id="combat-action-mode-readout"
                class="ttrpg-odds-readout combat-action-mode-card"
                aria-live="polite"
                inner_html=satya_ui_core::default_ttrpg_triad_readout_html()
            ></div>
            <div class="roster-bar">
                <span class="roster-title">"Active Combatants & Session Order:"</span>
                <div id="combat-tracker-list" class="combat-tracker-list">
                    <span class="pill pill-muted">"Join or create a session to populate active combatants."</span>
                </div>
            </div>
            <div
                id="combat-technique-catalog-wrap"
                class="metrics-table-wrap"
                inner_html=satya_ui_core::default_combat_technique_catalog_html()
            ></div>
        </div>

        // --- TAB 6: SATYA TTRPG RULES BOOK ---
        <div
            id="notebook-pane-rules"
            role="tabpanel"
            aria-labelledby="tab-btn-rules"
            data-notebook-pane="rules"
            class="notebook-pane"
            style="display: none;"
        >
            <div class="pane-toolbar">
                <div class="model-controls-row">
                    <label class="inline-label" for="rules-lore-source-select">
                        <span>"Source"</span>
                        <select
                            id="rules-lore-source-select"
                            onchange="window.satyaSelectReaderSource('')"
                        >
                            {satya_ui_core::ReaderSourceMode::ALL
                                .iter()
                                .map(|mode| {
                                    let sel = *mode == satya_ui_core::ReaderSourceMode::Rules;
                                    let label = if sel {
                                        format!(
                                            "TTRPG Rules Book ({} Ch.)",
                                            satya_rules_book::list_rules_chapters().len()
                                        )
                                    } else {
                                        mode.label().to_string()
                                    };
                                    view! { <option value=mode.code() selected=sel>{label}</option> }
                                })
                                .collect_view()}
                        </select>
                    </label>
                    <label class="inline-label" for="rules-chapter-select">
                        <span>"Chapter"</span>
                        <select
                            id="rules-chapter-select"
                            onchange="window.satyaSelectRulesChapter('')"
                        >
                            {satya_rules_book::list_rules_chapters()
                                .into_iter()
                                .enumerate()
                                .map(|(idx, ch)| {
                                    let option_label = format!("{}. {}", idx + 1, ch.title);
                                    let is_default = ch.chapter_id == "tasks";
                                    view! {
                                        <option value=ch.chapter_id selected=is_default>
                                            {option_label}
                                        </option>
                                    }
                                })
                                .collect_view()}
                        </select>
                    </label>
                    <label class="inline-label" for="rules-search-input">
                        <span>"Search Rules"</span>
                        <input
                            id="rules-search-input"
                            type="search"
                            placeholder="e.g. TN_eff, botch, Tempo, Dissonance..."
                            oninput="window.satyaSearchRulesBook()"
                            onchange="window.satyaSearchRulesBook()"
                        />
                    </label>
                </div>
                <div class="btn-row-compact">
                    <span id="rules-chapter-pill" class="pill pill-active">
                        {satya_ui_core::format_rules_chapter_html("tasks").1}
                    </span>
                    <a
                        href="/book/index.html"
                        target="_blank"
                        rel="noopener"
                        class="btn btn-sm btn-secondary"
                    >
                        "Open TTRPG Rules Book"
                    </a>
                    <a
                        href="/campaign-book/index.html"
                        target="_blank"
                        rel="noopener"
                        class="btn btn-sm btn-secondary"
                    >
                        "Open Awakened Campaign Book"
                    </a>
                    <a
                        href="/ttrpg-examples-book/index.html"
                        target="_blank"
                        rel="noopener"
                        class="btn btn-sm btn-secondary"
                    >
                        "Open Play Examples Book"
                    </a>
                    <a
                        href="/manuals-book/index.html"
                        target="_blank"
                        rel="noopener"
                        class="btn btn-sm btn-secondary"
                    >
                        "Open User Manuals"
                    </a>
                </div>
            </div>
            <div
                id="rules-search-results"
                class="gm-docs-list"
                style="display: none;"
            ></div>
            <div
                id="rules-book-viewport"
                class="rules-book-viewport"
                inner_html=satya_ui_core::default_rules_book_chapter_html()
            ></div>
        </div>

        <NotebookGmAndNpcPanes/>

        // --- TAB 8: APACHE IGGY, TOPICS AND PYLANCE STATS ---
        <div
            id="notebook-pane-iggy"
            role="tabpanel"
            aria-labelledby="tab-btn-iggy"
            data-notebook-pane="iggy"
            class="notebook-pane"
            style="display: none;"
        >
            <div id="iggy-non-admin-notice" class="roster-bar">
                <span class="roster-title">"Apache Iggy Event Stream & PyLance Sink Telemetry"</span>
                <span class="subtitle">
                    "Log in with an ADMIN account (e.g. `gm_sean`) to inspect live CRC-64-AVRO fingerprints, topic offsets, and trigger PyLance `.avro` batch flushes."
                </span>
            </div>
            <div id="admin-inspector-card" class="inspector-card-inner" style="display: none;">
                <div class="card-header-inline">
                    <div>
                        <h2>"Apache Iggy Topics, Avro Schemas & PyLance Batch Sink"</h2>
                        <span class="subtitle">"Admin Only · CRC-64-AVRO Fingerprints + Offset-Tracked .avro Container Batches"</span>
                    </div>
                    <div class="btn-row-compact">
                        <button
                            type="button"
                            class="btn btn-sm btn-secondary"
                            onclick="window.satyaRefreshMetrics()"
                        >
                            "Refresh"
                        </button>
                        <button
                            type="button"
                            class="btn btn-sm btn-accent"
                            onclick="window.satyaFlushBatches()"
                        >
                            "Flush Avro Batches Now"
                        </button>
                    </div>
                </div>
                <div id="topic-metrics-table" class="metrics-table-wrap"></div>
            </div>
        </div>
    }
}
