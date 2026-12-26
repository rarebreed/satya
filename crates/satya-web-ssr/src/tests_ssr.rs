//! Server-Side Rendering (SSR) shell, CSS theme, and wizard/sheet HTML integration tests for `satya-web-ssr`.

use super::*;

#[test]
fn test_ssr_shell_workspace_columns_and_combat_techniques() {
    let html = render_satya_app_html();
    assert!(html.contains("/pkg/satya_web.js"));
    assert!(html.contains("Satya // Engine"));
    assert!(html.contains("<h1>Satsang</h1>"));
    assert!(html.contains(r#"href="/assets/icons/satya-lotus.svg""#));
    assert!(html.contains(r#"src="/assets/icons/satsang-temple.svg""#));
    assert!(html.contains(r#"data-tab-icons="true""#));
    assert!(html.contains(r#"id="menu-tab-icons-toggle""#));
    assert!(html.contains(r#"class="notebook-tab-icon""#));
    assert!(html.contains(r#"<h2 class="notebook-header-title">Features</h2>"#));
    assert!(html.contains(r#"aria-label="Features""#));
    assert!(!html.contains("<h2>Tabletop Notebook</h2>"));
    let iggy_btn_idx = html.find(r#"id="tab-btn-iggy""#).unwrap();
    let iggy_tag_start = html[..iggy_btn_idx].rfind('<').unwrap();
    let iggy_btn_end = iggy_btn_idx + html[iggy_btn_idx..].find("</button>").unwrap();
    let iggy_btn_html = &html[iggy_tag_start..iggy_btn_end];
    assert!(
        iggy_btn_html.contains(r#"style="display: none;""#),
        "unexpected iggy button HTML: {iggy_btn_html}"
    );
    assert!(!html.contains("SATYA // ENGINE (RUST + WASM)"));
    assert!(!html.contains("Apache Iggy + Avro v1/v2 Ready"));
    assert!(!html.contains("WebRTC + Durable Avro Event Stream"));

    for tab in satya_web::wasm_client::NotebookTab::ALL {
        assert!(
            tab.icon_svg().contains("<svg "),
            "missing SVG icon for notebook tab {}",
            tab.slug()
        );
    }
    assert!(satya_web::wasm_client::is_session_gm_role(Some(
        satya_schema::SessionRole::Gm
    )));
    assert!(satya_web::wasm_client::is_session_gm_role(Some(
        satya_schema::SessionRole::SoloGm
    )));
    assert!(satya_web::wasm_client::is_session_gm_role(Some(
        satya_schema::SessionRole::Host
    )));
    assert!(!satya_web::wasm_client::is_session_gm_role(None));
    assert!(!satya_web::wasm_client::is_session_gm_role(Some(
        satya_schema::SessionRole::Player
    )));
    assert!(!satya_web::wasm_client::is_session_gm_role(Some(
        satya_schema::SessionRole::Observer
    )));
    for snippet in [
        "TTRPG Mode (GM + Players)",
        "TTRPG Mode (GM + AI + Players)",
        "TTRPG Mode (AI GM + Players)",
        "btn-toggle-auth-password",
        "btn-toggle-session-password",
        "btn-toggle-ai-gm-key",
        "ai-gm-config-fields",
        "ai-gm-provider-select",
        "ai-gm-model-input",
        "ai-gm-api-key-input",
        "btn-menu-toggle-ai-gm-settings",
        "menu-ai-gm-settings-panel",
        "btn-verify-ai-gm-config",
        "btn-check-ai-gm-usage",
        "link-ai-studio-billing",
        "satya-ai-gm-model-suggestions",
        "menu-ai-gm-usage-box",
        "tabletop-canvas-card",
        "tabletop-map-viewport",
        "wgpu-map-canvas",
        "map-preset-select",
        "btn-map-toggle-proj",
        "btn-map-wall-cutaway",
        "btn-map-apply-cover",
        "tabletop-map-los-hud",
        "wgpu-model-canvas",
        "model-glb-file-input",
        "btn-export-glb-model",
        "wgpu-dice-tray",
        "wgpu-dice-canvas",
        "dice-material-preset",
        "dice-base-color",
        "dice-ink-color",
        "dice-opacity-slider",
        "38% opacity",
        "dice-camera-yaw",
        "dice-camera-pitch",
        "dice-camera-zoom",
        "btn-dice-pan-left",
        "btn-reset-dice-camera",
        "wgpu-dice-readout",
        "btn-hamburger-menu",
        "hamburger-menu-dropdown",
        "btn-menu-toggle-auth-pane",
        "btn-menu-toggle-session-pane",
        "btn-menu-toggle-settings",
        "btn-menu-toggle-chat-settings",
        "menu-chat-settings-panel",
        "filter-checkboxes-vertical",
        "btn-logout",
        "btn-leave-session",
        "btn-workspace-disconnect",
        "/book/index.html",
        "/campaign-book/index.html",
        "/ttrpg-examples-book/index.html",
        "/manuals-book/index.html",
        "Open Play Examples Book",
        "id=\"link-menu-play-examples\"",
    ] {
        assert!(html.contains(snippet), "missing SSR snippet: {snippet}");
    }

    let session_card_idx = html.find(r#"id="session-card""#).unwrap();
    assert!(
        html[session_card_idx.saturating_sub(40)..session_card_idx + 80].contains("display: none")
    );
    let workspace_idx = html.find(r#"id="workspace-panel""#).unwrap();
    assert!(html[workspace_idx.saturating_sub(40)..workspace_idx + 80].contains("display: none"));
    assert!(html.contains("<h2>Session Chat</h2>"));
    assert!(!html.contains("Public &amp; Private Targeted Session Chat"));
    assert!(html.contains("<h2>Task Resolution &amp; Action Pool</h2>"));
    assert!(!html.contains("Satya TTRPG Task Resolution &amp; Combat Economy"));
    assert!(html.contains("Roll Satya Task"));
    assert!(!html.contains(r#"value="gm_sean""#));
    assert!(!html.contains(r#"value="satya-truth-2026""#));
    assert!(!html.contains("satya-truth-2026"));
    assert!(!html.contains("satyaFillDemo"));
    assert!(!html.contains(r#"value="Sean (GM)""#));
    assert!(!html.contains(r#"value="orbital-drop-7""#));

    for id in [
        "auth-card",
        "ttrpg-skill",
        "btn-toggle-ttrpg-skill-dropdown",
        "ttrpg-skill-dropdown",
        "ttrpg-skill-level",
        "ttrpg-control-c",
        "ttrpg-internal-mod",
        "ttrpg-external-mod",
        "ttrpg-carry-mode",
        "ttrpg-botch-rule",
        "ttrpg-wound-shock",
        "ttrpg-odds-pill",
        "ttrpg-odds-readout",
        "right-drawer-rails",
        "btn-toggle-webcam-cols",
        "btn-toggle-webcam-float",
        "btn-toggle-webcam-drawer",
        "btn-expand-webcam-drawer",
        "webcam-drawer-rail",
        "btn-menu-toggle-webcam-pane",
        "chat-card",
        "chat-drawer-rail",
        "btn-toggle-chat-drawer",
        "btn-expand-chat-drawer",
        "btn-menu-toggle-chat-pane",
        "ttrpg-drawer-rail",
        "btn-toggle-ttrpg-drawer",
        "btn-expand-ttrpg-drawer",
        "btn-menu-toggle-ttrpg-pane",
        "webrtc-drag-header",
        "admin-inspector-card",
    ] {
        assert!(
            html.contains(&format!(r#"id="{id}""#)),
            "missing SSR id=\"{id}\""
        );
    }

    let combat_pane_idx = html.find(r#"id="notebook-pane-combat""#).unwrap();
    let rules_pane_idx = html.find(r#"id="notebook-pane-rules""#).unwrap();
    let stance_idx = html.find(r#"id="ttrpg-stance""#).unwrap();
    assert!(stance_idx > combat_pane_idx && stance_idx < rules_pane_idx);
    for id in [
        "combat-mode-btn-melee",
        "combat-mode-btn-ranged",
        "combat-tick-strip",
        "combat-workbench-panel",
        "combat-melee-panel",
        "combat-ranged-panel",
        "combat-technique-catalog-wrap",
        "combat-morale-select",
        "combat-ground-role",
        "combat-firearm-preset",
    ] {
        assert!(
            html.contains(&format!(r#"id="{id}""#)),
            "missing Combat Tab workbench id=\"{id}\" in SSR HTML"
        );
    }
    assert!(!html.contains(r#"id="combat-martial-style""#));
    assert!(!html.contains("Melee: Heavy Power Strike"));
    assert!(!html.contains("Ranged: Aimed Single Shot"));

    for spec in satya_engine::canonical_combat_technique_catalog() {
        let code = spec.id.as_str();
        assert!(
            html.contains(&format!(r#"value="{code}""#)),
            "missing canonical combat technique option '{code}' in SSR HTML"
        );
    }
    for id in [
        "ttrpg-combat-posture",
        "ttrpg-melee-measure",
        "ttrpg-melee-opening",
        "ttrpg-martial-style",
    ] {
        assert!(
            html.contains(&format!(r#"id="{id}""#)),
            "missing melee engagement selector id=\"{id}\" in SSR HTML"
        );
    }
    for posture in satya_engine::CombatPostureMode::ALL {
        assert!(
            html.contains(&format!(r#"value="{}""#, posture.as_str())),
            "missing CombatPostureMode option '{}' in SSR HTML",
            posture.as_str()
        );
    }
    for measure in satya_engine::MeasureBand::ALL {
        assert!(
            html.contains(&format!(r#"value="{}""#, measure.as_str())),
            "missing MeasureBand option '{}' in SSR HTML",
            measure.as_str()
        );
    }
    for opening in satya_engine::OpeningTier::ALL {
        assert!(
            html.contains(&format!(r#"value="{}""#, opening.as_str())),
            "missing OpeningTier option '{}' in SSR HTML",
            opening.as_str()
        );
    }
    for style in satya_engine::canonical_martial_styles() {
        assert!(
            html.contains(&format!(r#"value="{}""#, style.id.as_str())),
            "missing MartialStyleId option '{}' in SSR HTML",
            style.id.as_str()
        );
    }
    assert!(html.contains("container: ttrpg-card / inline-size"));
    assert!(html.contains("@container ttrpg-card"));
    assert!(!html.contains(r#"id="ttrpg-tn""#));
    assert!(!html.contains(r#"id="ttrpg-pool""#));
    assert!(!html.contains(r#"id="ttrpg-diff""#));
    assert!(!html.contains("Roll Satya Task &amp; Emit Avro Event"));
    assert!(html.contains("filter-msg-system"));
    assert!(!html.contains(r#"id="chat-visibility""#));
    assert!(!html.contains(r#"id="chat-context""#));
    assert!(html.contains("recipient-cb-broadcast"));
    assert!(html.contains("BROADCAST (All Participants)"));
    assert!(html.contains("btn-ctx-ic"));
    assert!(html.contains("btn-ctx-ooc"));
    assert!(html.contains("btn-ctx-gm"));
    assert!(!html.contains("MEETING_PUBLIC"));
    assert!(!html.contains(r#"<option value="HOST">Meeting Host</option>"#));
    assert!(!html.contains(r#"<option value="PARTICIPANT">Meeting Participant</option>"#));
    assert!(!html.contains("center-drawer-rail"));
    assert!(html.contains(r#"class="video-grid cols-1""#));

    let chat_idx = html.find(r#"class="card chat-card""#).unwrap();
    let row_splitter_idx = html.find(r#"id="center-row-splitter""#).unwrap();
    let ttrpg_idx = html.find(r#"id="ttrpg-drawer""#).unwrap();
    assert!(row_splitter_idx > chat_idx);
    assert!(ttrpg_idx > row_splitter_idx);

    let notebook_col_idx = html.find(r#"id="notebook-column""#).unwrap();
    let splitter_idx = html.find(r#"id="workspace-col-splitter""#).unwrap();
    let center_col_idx = html.find(r#"id="center-column""#).unwrap();
    let webrtc_col_idx = html.find(r#"id="webrtc-dock-column""#).unwrap();
    assert!(notebook_col_idx < splitter_idx);
    assert!(splitter_idx < center_col_idx);
    assert!(center_col_idx < webrtc_col_idx);

    for tab in satya_web::wasm_client::NotebookTab::ALL {
        assert!(html.contains(&format!(r#"id="{}""#, tab.btn_id())));
        assert!(html.contains(&format!(r#"id="{}""#, tab.pane_id())));
    }
    for expected_label in [
        "Maps",
        "Dice",
        "Models",
        "Character Sheet",
        "Character Wizard",
        "Equipment",
        "NPCs",
        "Combat",
        "Rules",
        "Campaign",
        "Apache Iggy, Topics &amp; PyLance",
    ] {
        assert!(
            html.contains(&format!(
                r#"<span class="notebook-tab-label">{expected_label}</span>"#
            )),
            "missing notebook tab label {expected_label}"
        );
    }

    let right_rails_idx = html.find(r#"id="right-drawer-rails""#).unwrap();
    let chat_rail_idx = html.find(r#"id="chat-drawer-rail""#).unwrap();
    let ttrpg_rail_idx = html.find(r#"id="ttrpg-drawer-rail""#).unwrap();
    let webcam_rail_idx = html.find(r#"id="webcam-drawer-rail""#).unwrap();
    assert!(right_rails_idx > webrtc_col_idx);
    assert!(chat_rail_idx > right_rails_idx);
    assert!(ttrpg_rail_idx > chat_rail_idx);
    assert!(webcam_rail_idx > ttrpg_rail_idx);
}

#[test]
fn test_ssr_gm_vault_rules_book_npcs_and_markdown_chat() {
    let html = render_satya_app_html();
    for id in [
        "btn-google-auth",
        "google-auth-status-pill",
        "tab-btn-docs",
        "notebook-pane-docs",
        "gm-memories-count-pill",
        "gm-omnisearch-input",
        "gm-omnisearch-scope",
        "btn-gm-omnisearch",
        "gm-omnisearch-results",
        "gm-doc-file-input",
        "gm-doc-title",
        "gm-doc-source",
        "gm-doc-persistent",
        "gm-doc-campaign-tag",
        "btn-google-picker",
        "gm-google-oauth-config-row",
        "gm-google-client-id",
        "gm-google-api-key",
        "gm-doc-content",
        "btn-submit-gm-doc",
        "gm-docs-list",
        "gm-memory-title",
        "gm-memory-category",
        "gm-memory-pinned",
        "gm-memory-persistent",
        "gm-memory-content",
        "btn-submit-gm-memory",
        "gm-memories-list",
        "tab-btn-rules",
        "notebook-pane-rules",
        "rules-chapter-select",
        "rules-search-input",
        "rules-book-viewport",
        "tab-btn-npcs",
        "notebook-pane-npcs",
        "npc-roster-select",
        "npc-selected-card-container",
        "npc-generator-panel",
        "npc-gen-prompt",
        "npc-gen-template",
        "btn-generate-npc",
        "chat-input",
        "scenario-director-designer-panel",
        "scenario-flow-mode",
        "scenario-combat-sim-panel",
        "scenario-sim-map-preset",
        "scenario-sim-opponent",
        "scenario-sim-start-range",
        "btn-launch-combat-sim",
        "scenario-director-pacing-controls",
        "scenario-pacing-mode",
        "scenario-narrative-minutes",
        "scenario-combat-beat-policy",
        "scenario-combat-interval-sec",
        "scenario-director-dials-section",
        "scenario-premise",
        "scenario-planned-beats",
        "scenario-beat-prob",
        "scenario-beat-interval",
        "scenario-dial-combat_encounter",
        "scenario-dial-thought_provoking_discussion",
        "scenario-dial-dramatic_revelation",
        "btn-save-scenario-director",
    ] {
        assert!(
            html.contains(&format!(r#"id="{id}""#)),
            "missing SSR id=\"{id}\""
        );
    }
    assert!(html.contains("0. GM Archivist (information lookup)"));
    assert!(!html.contains("Orbital quarantine"));
    assert!(!html.contains("Aethelgard"));
    assert!(html.contains(r#"class="chat-markdown-input""#));

    assert_eq!(
        satya_web::wasm_client::extract_google_drive_file_id_and_kind(
            "https://docs.google.com/document/d/1aBcDeFgHiJkLmNoPqRsTuVwXyZ/edit?usp=sharing"
        ),
        (
            "1aBcDeFgHiJkLmNoPqRsTuVwXyZ".to_string(),
            Some("GOOGLE_DOC")
        )
    );
    assert_eq!(
        satya_web::wasm_client::extract_google_drive_file_id_and_kind(
            "https://docs.google.com/spreadsheets/d/1sheetId987654/edit#gid=0"
        ),
        ("1sheetId987654".to_string(), Some("GOOGLE_SHEET"))
    );

    let (model_html, model_pill) =
        satya_web::wasm_client::format_3d_model_stage_html("recon_mk4", "hit_zones");
    assert!(model_html.contains("Recon Suit Mk-IV"));
    assert!(model_pill.contains("11.8k tris"));
    assert!(
        satya_web::wasm_client::format_3d_model_stage_html("custom_glb", "cel")
            .0
            .contains("CEL-SHADED")
    );
    assert!(
        satya_web::wasm_client::format_3d_model_stage_html("custom_glb", "cel_graphic_novel")
            .0
            .contains("GRAPHIC-NOVEL")
    );
    assert!(html.contains(r#"value="cel_graphic_novel""#));

    for chapter_val in [
        "notation_glossary",
        "task_requirements_catalog",
        "skills_trees_tactical_and_social",
        "firearms_and_ballistics",
    ] {
        assert!(html.contains(&format!(r#"value="{chapter_val}""#)));
    }
    assert!(html.contains("2d20xN Cascade Engine &amp; Task Resolution"));
    assert!(html.contains(".rules-book-viewport"));
    assert!(!html.contains("Worked Book Examples"));
    assert!(!html.contains("satyaLoadRulesExample"));
    assert!(html.contains("height: max(680px, calc(100dvh - 76px))"));
    assert!(html.contains("flex: 0 1 var(--center-chat-pct, 62%);"));
    assert!(html.contains(".chat-card > .chat-composer"));
    assert!(html.contains("min-height: 140px; max-height: none;"));
    let rules_css_idx = html.find(".satya-rules-article").unwrap();
    let wiz_css_idx = html.find(".wiz-shell").unwrap();
    assert!(!html[rules_css_idx..wiz_css_idx].contains("overscroll-behavior: contain"));

    let nb_pane_start = html.find("\n.notebook-pane {").unwrap();
    let nb_pane_end = html[nb_pane_start..].find('}').unwrap() + nb_pane_start;
    assert!(html[nb_pane_start..nb_pane_end].contains("overscroll-behavior-y: contain;"));

    let docs_list_start = html.find(".gm-docs-list {").unwrap();
    let docs_list_end = html[docs_list_start..].find(".gm-doc-card {").unwrap() + docs_list_start;
    let docs_list_css = &html[docs_list_start..docs_list_end];
    assert!(!docs_list_css.contains("overscroll-behavior"));
    assert!(!docs_list_css.contains("overflow-y: auto"));

    let rules_search_start = html.find("#rules-search-results {").unwrap();
    let rules_search_end = html[rules_search_start..]
        .find(".rules-book-viewport {")
        .unwrap()
        + rules_search_start;
    assert!(html[rules_search_start..rules_search_end].contains("overflow-y: auto;"));
    assert!(!html[rules_css_idx..wiz_css_idx].contains("overflow-x: auto"));
    assert!(html.contains("rules-math-inline"));
    assert!(html.contains("rules-math-block"));
    assert!(html.contains("rules-mermaid"));
    assert!(html.contains("mermaid-node"));
    assert!(!html.contains(r"\text{TN}_P"));
    assert!(!html.contains("&amp;amp;"));

    let terry_entry = satya_schema::SessionNpcEntry {
        character_id: "npc_terry".to_string(),
        character_name: "Terry".to_string(),
        callsign_or_role: "General MD & Clinical Physician".to_string(),
        age_years: 26,
        public_summary:
            "Terry — General MD & Clinical Physician (Age 26). Apparent demeanor: kind general MD."
                .to_string(),
        apparent_condition: "Healthy & Alert".to_string(),
        is_persistent: true,
        gm_character: None,
        psyche_summary: vec![
            "SLF 5 (Altruistic / Self-Sacrificing)".to_string(),
            "BLG 16 (Tribal / Group-Dependent)".to_string(),
        ],
        top_skills: vec!["Clinical Diagnosis & Internal Medicine (N=3)".to_string()],
        gm_secret_dossier: Some("Secretly treating wounded couriers for free.".to_string()),
        ..Default::default()
    };
    let gm_card_html = satya_web::wasm_client::format_npc_card_html(&terry_entry, true);
    assert!(gm_card_html.contains("BLG 16 (Tribal / Group-Dependent)"));
    assert!(gm_card_html.contains("Clinical Diagnosis &amp; Internal Medicine (N=3)"));
    assert!(gm_card_html.contains("Secretly treating wounded couriers for free."));

    let player_card_html = satya_web::wasm_client::format_npc_card_html(&terry_entry, false);
    assert!(player_card_html.contains("Terry"));
    assert!(player_card_html.contains("General MD &amp; Clinical Physician"));
    assert!(!player_card_html.contains("BLG 16"));
    assert!(!player_card_html.contains("Secretly treating wounded couriers for free."));
    assert!(player_card_html.contains("Player View: GM-only Characteristics"));

    let md_html = satya_web::wasm_client::format_chat_markdown_html(
        "**Vance** whispers *urgent* telemetry:\n\n> **[COMMS INTERCEPT]** Lockdown in `Sector 4`\n\n- Breach airlock\n- Negotiate with $\\text{TN}_P = 19$\n\n<script>alert('xss')</script>",
    );
    assert!(md_html.contains(r#"class="chat-markdown-body""#));
    assert!(md_html.contains("<strong>Vance</strong>"));
    assert!(md_html.contains("<em>urgent</em>"));
    assert!(md_html.contains("<blockquote"));
    assert!(md_html.contains(">Sector 4</code>"));
    assert!(md_html.contains("<li>Breach airlock</li>"));
    assert!(md_html.contains("rules-math-inline"));
    assert!(!md_html.contains("<script>"));
    assert!(md_html.contains("&lt;script&gt;"));

    let dir_json = satya_web::wasm_client::build_scenario_director_config_json(
        "hybrid",
        "Orbital quarantine",
        "Beat 1: Distress signal\nBeat 2: Enforcer lockdown",
        40,
        3,
        &[
            ("combat_encounter".to_string(), 60.0),
            ("thought_provoking_discussion".to_string(), 0.0),
        ],
    );
    let parsed_dir: serde_json::Value = serde_json::from_str(&dir_json).unwrap();
    assert_eq!(parsed_dir["flow_mode"], "hybrid");
    assert_eq!(parsed_dir["beat_interval_turns"], 3);
    assert_eq!(parsed_dir["planned_beats"].as_array().unwrap().len(), 2);
    assert_eq!(parsed_dir["event_weights"]["combat_encounter"], 60.0);
    assert_eq!(
        parsed_dir["event_weights"]["thought_provoking_discussion"],
        0.0
    );
}

#[test]
fn test_character_wizard_and_sheet_roundtrip() {
    let html = render_satya_app_html();
    for id in [
        "tab-btn-wizard",
        "notebook-pane-wizard",
        "wiz-char-name-input",
        "wizard-stage-container",
        "char-sheet-preset-select",
        "btn-char-sheet-vault-toggle",
        "char-sheet-stage-container",
        "char-sheet-status-pill",
        "char-sheet-vault-bar",
        "char-sheet-vault-select",
        "char-sheet-import-file-input",
    ] {
        assert!(html.contains(&format!(r#"id="{id}""#)));
    }
    assert!(html.contains(r#"<option value="" selected>Choose Character</option>"#));
    assert!(!html.contains(r#"<option value="sara_valkyrie">"#));
    assert!(html.contains("No Character Selected"));
    assert!(!html.contains("Orbital Med-Assault Operator (Valkyrie Exo-Rig)"));
    assert!(!html.contains(r#"class="char-dossier-banner""#));
    assert!(!html.contains(r#"id="char-human-hit-svg""#));

    let empty_default = satya_web::wasm_client::CharacterSheetState::default();
    assert!(empty_default.is_unselected());
    assert!(!empty_default.is_session_bound());
    assert!(satya_web::wasm_client::CharacterSheetState::from_preset("").is_unselected());

    let mut sara_sheet = satya_web::wasm_client::CharacterSheetState::from_preset("sara_valkyrie");
    assert!(!sara_sheet.is_session_bound());
    let sara_unbound_html = satya_web::wasm_client::format_character_sheet_html(&sara_sheet);
    assert!(sara_unbound_html.contains(r#"id="char-sheet-vault-bar""#));
    assert!(!sara_unbound_html.contains("char-dossier-banner"));
    assert!(!sara_unbound_html.contains(r#"id="char-human-hit-svg""#));

    sara_sheet.bound_session_id = Some("sess-test".to_string());
    assert!(sara_sheet.is_session_bound());
    let sara_html = satya_web::wasm_client::format_character_sheet_html(&sara_sheet);
    assert!(!sara_html.contains(r#"id="char-sheet-vault-bar""#));
    for id in [
        "char-human-hit-svg",
        "char-equip-carry-svg",
        "char-equip-diagram-wrap",
        "char-equip-hover-card",
        "char-sheet-skills-table",
        "char-sheet-talents-table",
        "char-sheet-ranged-table",
        "char-sheet-melee-table",
        "char-sheet-armor-table",
        "char-sheet-gear-table",
        "char-sheet-notes-textarea",
    ] {
        assert!(sara_html.contains(&format!(r#"id="{id}""#)));
    }
    let idx_s1 = sara_html.find("1. Status Tracker").expect("missing 1. Status Tracker");
    let idx_s2 = sara_html
        .find("2. Complete 35-Characteristic Profile")
        .expect("missing 2. Complete 35-Characteristic Profile");
    let idx_s3 = sara_html.find("3. Innate Talents").expect("missing 3. Innate Talents");
    let idx_s4 = sara_html
        .find("4. Operator Equipment Loadout")
        .expect("missing 4. Operator Equipment Loadout");
    let idx_s5 = sara_html
        .find("5. Operator Field Notes")
        .expect("missing 5. Operator Field Notes");
    assert!(idx_s1 < idx_s2 && idx_s2 < idx_s3 && idx_s3 < idx_s4 && idx_s4 < idx_s5);
    for sub in ["4A.", "4B.", "4C.", "4D.", "4E."] {
        assert!(sara_html.contains(sub), "missing equipment subsection {sub}");
    }
    assert!(html.contains("Method 1: Roll 2d4 + 3d5 (Drop Lowest d5)"));
    assert!(html.contains("Method 2: Roll 2d4 + 2d5 Pool (Keep Highest)"));
    assert!(html.contains("Physical Dimensions: Height (HGT) &amp; Mass (MAS)"));
    assert!(html.contains("wiz-roll-btn"));
    assert!(html.contains("wiz-roll-icon"));
    assert!(!html.contains(r#""Roll "#));

    let mut wiz = satya_web::wasm_client::CharacterWizardState {
        active_step: 2,
        ..Default::default()
    };
    let step2_html = satya_web::wasm_client::format_character_wizard_html(&wiz);
    assert!(step2_html.contains("Step 2: Psyche Characteristics"));
    assert!(step2_html.contains("wiz-psyche-range-ego"));
    assert!(step2_html.contains("wiz-roll-btn"));
    assert!(!step2_html.contains(r#""Roll "#));

    wiz.active_step = 3;
    let step3_html = satya_web::wasm_client::format_character_wizard_html(&wiz);
    assert!(step3_html.contains("Step 3: Domain Aptitudes (11 × 3d6 Bell-Curve, Drop 2 Lowest"));
    assert!(step3_html.contains("APT-QNT"));
    assert!(step3_html.contains("APT-SOC"));
    assert!(step3_html.contains("wiz-roll-btn"));
    assert!(!step3_html.contains(r#""Roll "#));

    wiz.active_step = 4;
    let step4_html = satya_web::wasm_client::format_character_wizard_html(&wiz);
    assert!(step4_html.contains("Step 4: Chronological 5-Stage Lifepath"));
    assert!(step4_html.contains("Stage 1 (Ages 0–5): Socioeconomic Origin"));
    assert!(step4_html.contains("Stage 5 (Ages 18–38): Adult Career &amp; Higher Ed Terms"));
    assert!(step4_html.contains(r#"id="wiz-career-spec-0""#));
    assert!(step4_html.contains(r#"id="wiz-career-dur-0""#));
    assert!(step4_html.contains("wiz-roll-btn"));
    assert!(!step4_html.contains(r#""Roll "#));
    assert!(!step4_html.contains(r#""Re-Roll "#));
    assert!(!step4_html.contains(r#""Auto-"#));

    // Verify military grade selector, Marines hiding MilMedicalCorps, Officer & FBI 4-yr degree gates, and Nuclear fixed 4-yr lock
    assert!(step4_html.contains(r#"id="wiz-career-grade-0""#));
    let mut rng = |sides: i32| (sides / 2).max(1);
    satya_web::wasm_client::apply_career_term_in_config(
        &mut wiz.lifepath,
        0,
        "track",
        "MILITARY_MARINES",
        &mut rng,
    );
    let marines_html = satya_web::wasm_client::format_character_wizard_html(&wiz);
    assert!(!marines_html.contains(r#"value="MIL_MEDICAL""#));
    assert!(marines_html.contains(r#"value="MIL_MECHANICS_ORDNANCE""#));

    satya_web::wasm_client::apply_career_term_in_config(
        &mut wiz.lifepath,
        0,
        "service_grade",
        "COMMISSIONED_OFFICER",
        &mut rng,
    );
    let officer_html = satya_web::wasm_client::format_character_wizard_html(&wiz);
    assert!(officer_html.contains("4-yr Degree"));

    satya_web::wasm_client::apply_career_term_in_config(
        &mut wiz.lifepath,
        0,
        "track",
        "MILITARY_NAVY",
        &mut rng,
    );
    satya_web::wasm_client::apply_career_term_in_config(
        &mut wiz.lifepath,
        0,
        "service_grade",
        "ENLISTED_NCO",
        &mut rng,
    );
    satya_web::wasm_client::apply_career_term_in_config(
        &mut wiz.lifepath,
        0,
        "specialty",
        "MIL_NAVY_NUCLEAR",
        &mut rng,
    );
    let navy_html = satya_web::wasm_client::format_character_wizard_html(&wiz);
    assert!(navy_html.contains("Fixed 4-Year Mandatory Pipeline"));
    assert!(navy_html.contains("Naval Nuclear Power"));

    satya_web::wasm_client::apply_career_term_in_config(
        &mut wiz.lifepath,
        0,
        "specialty",
        "MIL_SPECIAL_OPERATIONS",
        &mut rng,
    );
    let sof_html = satya_web::wasm_client::format_character_wizard_html(&wiz);
    assert!(sof_html.contains("SOF Gate"));

    satya_web::wasm_client::apply_career_term_in_config(
        &mut wiz.lifepath,
        0,
        "track",
        "SECURITY_ENFORCEMENT_INTEL",
        &mut rng,
    );
    satya_web::wasm_client::apply_career_term_in_config(
        &mut wiz.lifepath,
        0,
        "specialty",
        "LE_SWAT_FEDERAL",
        &mut rng,
    );
    let fbi_html = satya_web::wasm_client::format_character_wizard_html(&wiz);
    assert!(fbi_html.contains("4-yr Bachelor&#39;s Degree Req (FBI / Federal / DAISE)"));

    wiz.active_step = 5;
    let step5_html = satya_web::wasm_client::format_character_wizard_html(&wiz);
    assert!(step5_html.contains("Step 5: 8-Tree Hierarchical Skill Builder"));
    assert!(step5_html.contains("5-Factor SP Cost Calculator"));
    assert!(step5_html.contains("Piloting (Rotary-Wing / Helicopter &amp; VTOL)"));
    assert!(step5_html.contains("Tree 1: Mathematics, Computing &amp; Physical Sciences"));

    wiz.active_step = 6;
    let step6_html = satya_web::wasm_client::format_character_wizard_html(&wiz);
    assert!(step6_html.contains("Step 6: Derived Telemetry"));
    assert!(step6_html.contains("Striking Power (POW)"));
    assert!(step6_html.contains("OODA Initiative"));

    let mut sheet = satya_web::wasm_client::CharacterSheetState::from_preset("mateo_vance");
    sheet.bound_session_id = Some("sess-mateo".to_string());
    sheet.vault_panel_open = true;
    assert_eq!(sheet.character_name, "Mateo Vance");
    let zone_idx = satya_engine::HitLocationId::ChestRibcageLungs as usize;
    sheet.hit_zones[zone_idx].wound_tier = 3;
    sheet.hit_zones[zone_idx].bone_status =
        satya_web::wasm_client::BoneFractureStatus::CompleteFracture;
    sheet.hit_zones[zone_idx].bleed_grade = satya_engine::HemorrhageGrade::Grade4ArterialSeverance;
    let mateo_html = satya_web::wasm_client::format_character_sheet_html(&sheet);
    assert!(mateo_html.contains("Mateo Vance"));
    assert!(mateo_html.contains("Broken Bone"));
    assert!(mateo_html.contains("Bleed G4"));
    assert!(mateo_html.contains("Kalashnikov AKM Assault Rifle"));
    assert!(mateo_html.contains("Concealable Soft Kevlar Vest"));
    for vault_id in [
        "char-sheet-vault-bar",
        "char-sheet-verification-badge",
        "char-sheet-save-vault-btn",
        "char-sheet-export-btn",
        "char-sheet-import-file-input",
        "char-sheet-assets-table",
    ] {
        assert!(mateo_html.contains(&format!(r#"id="{vault_id}""#)));
    }

    let record = sheet.to_character_sheet_record("usr-sara");
    let mut restored = satya_web::wasm_client::CharacterSheetState::default();
    restored.apply_character_sheet_record(&record);
    assert!(!restored.is_unselected());
    assert_eq!(restored.preset_id, "mateo_vance");
    assert_eq!(restored.character_name, "Mateo Vance");
    assert_eq!(restored.hit_zones[zone_idx].wound_tier, 3);
    assert_eq!(
        restored.hit_zones[zone_idx].bone_status,
        satya_web::wasm_client::BoneFractureStatus::CompleteFracture
    );

    let default_sheet = satya_web::wasm_client::CharacterSheetState::default();
    let surg_hits =
        satya_web::wasm_client::search_canonical_skills("Trauma Surgery", &default_sheet);
    assert_eq!(surg_hits.len(), 1);
    assert_eq!(surg_hits[0].id, "trauma_orthopedic_general_surgery");

    let dd_html =
        satya_web::wasm_client::format_ttrpg_skill_dropdown_html("rotary", &default_sheet);
    assert!(dd_html.contains("Piloting (Rotary-Wing / Helicopter &amp; VTOL)"));
    assert!(dd_html.contains("window.satyaSelectTtrpgSkill('piloting_rotary_wing_helicopter')"));

    let empty_dd = satya_web::wasm_client::format_ttrpg_skill_dropdown_html(
        "zzzz_nonexistent_skill",
        &default_sheet,
    );
    assert!(empty_dd.contains("No canonical skills matched"));
}

#[test]
fn test_appearance_normalizers_and_saved_sessions() {
    let html = render_satya_app_html();
    for theme in [
        "dusk-orange",
        "nebula",
        "navy-gold",
        "marine-corps",
        "lcars",
        "mil-spec",
        "pulp-1930s",
        "wehrmacht",
        "parchment",
    ] {
        assert_eq!(satya_web::wasm_client::normalize_theme_id(theme), theme);
        assert!(html.contains(&format!(r#"html[data-theme="{theme}"]"#)));
    }
    assert_eq!(
        satya_web::wasm_client::normalize_theme_id("unknown-theme"),
        "obsidian"
    );
    for style in ["mil-spec", "lcars", "pulp", "wehrmacht"] {
        assert_eq!(satya_web::wasm_client::normalize_style_id(style), style);
    }
    assert_eq!(
        satya_web::wasm_client::normalize_style_id("invalid"),
        "default"
    );
    assert_eq!(
        satya_web::wasm_client::normalize_density_id("compact"),
        "compact"
    );
    assert_eq!(
        satya_web::wasm_client::normalize_density_id("spacious"),
        "spacious"
    );
    assert_eq!(
        satya_web::wasm_client::normalize_density_id("invalid"),
        "default"
    );
    assert_eq!(
        satya_web::wasm_client::normalize_corners_id("sharp"),
        "sharp"
    );
    assert_eq!(
        satya_web::wasm_client::normalize_corners_id("rounded"),
        "rounded"
    );
    assert_eq!(
        satya_web::wasm_client::normalize_corners_id("invalid"),
        "default"
    );
    for font in ["mono", "serif", "lcars", "military", "stencil", "pulp"] {
        assert_eq!(satya_web::wasm_client::normalize_font_id(font), font);
    }
    assert_eq!(satya_web::wasm_client::normalize_font_id("invalid"), "sans");
    for sz in ["sm", "lg", "xl"] {
        assert_eq!(satya_web::wasm_client::normalize_font_size_id(sz), sz);
    }
    assert_eq!(
        satya_web::wasm_client::normalize_font_size_id("invalid"),
        "default"
    );

    for id in [
        "btn-menu-toggle-appearance-settings",
        "menu-appearance-settings-panel",
        "appearance-swatch-grid",
        "menu-theme-select",
        "menu-style-select",
        "menu-density-select",
        "menu-corners-select",
        "menu-font-select",
        "menu-font-size-select",
        "btn-reset-appearance-defaults",
        "btn-open-campaigns-modal",
        "session-modal-backdrop",
        "btn-lobby-back",
        "lobby-step-breadcrumb",
        "lobby-step-1",
        "lobby-step-2",
        "lobby-step-3",
        "btn-scope-my-campaigns",
        "btn-scope-search-campaigns",
        "campaign-list-pane",
        "session-list-pane",
        "lobby-new-campaign-fields",
        "lobby-new-session-panel",
        "btn-toggle-requests-tray",
        "btn-close-session-pane",
        "btn-lobby-create-submit",
        "btn-refresh-saved-sessions",
        "btn-export-session-snapshot",
        "session-import-file-input",
        "btn-import-session-snapshot",
        "btn-export-chat-md",
        "btn-export-chat-json",
    ] {
        assert!(html.contains(&format!(r#"id="{id}""#)));
    }
    let gate_idx = html.find(r#"id="gate-panel""#).unwrap();
    let gate_end_rel = html[gate_idx..].find("</section>").unwrap();
    let gate_end = gate_idx + gate_end_rel;
    let backdrop_idx = html.find(r#"id="session-modal-backdrop""#).unwrap();
    let session_card_idx = html.find(r#"id="session-card""#).unwrap();
    assert!(
        gate_end < backdrop_idx && gate_end < session_card_idx,
        "session modal must live outside #gate-panel so hiding #auth-card does not hide the modal"
    );
    assert!(html.contains(r#"[data-style="mil-spec"]"#));
    assert!(html.contains(r#"[data-style="lcars"]"#));
    assert!(html.contains(r#"html[data-density="compact"]"#));
    assert!(html.contains(r#"html[data-corners="sharp"]"#));
    assert!(html.contains(r#"html[data-font="mono"]"#));
    assert!(html.contains(r#"html[data-font="lcars"]"#));
    assert!(html.contains(r#"html[data-font="military"]"#));
    assert!(html.contains(r#"html[data-font="stencil"]"#));
    assert!(html.contains(r#"html[data-font="pulp"]"#));
    assert!(html.contains(r#"html[data-font-size="lg"]"#));
    assert!(html.contains(r#"html[data-font-size="xl"]"#));
}

#[test]
fn test_equipment_builder_tab_gm_docs_rename_and_character_sheet_sync() {
    let html = render_satya_app_html();
    assert!(html.contains(r#"<span class="notebook-tab-label">Campaign</span>"#));
    assert!(!html.contains(r#"<span class="notebook-tab-label">GM Docs</span>"#));
    assert!(!html.contains("GM Docs (GM_ONLY)"));
    assert!(html.contains(r#"id="tab-btn-equipment""#));
    assert!(html.contains(r#"id="notebook-pane-equipment""#));
    assert!(html.contains(r#"<span class="notebook-tab-label">Equipment</span>"#));

    let mut eq = satya_web::wasm_client::EquipmentBuilderState::default();
    let mut sheet = satya_web::wasm_client::CharacterSheetState::default();
    let start_custom = sheet.custom_items.len();

    // 1. Weapons (Firearm + Anti-Tank)
    eq.apply_preset("wpn_amr_50bmg");
    eq.toggle_option("weapon_accessory", "BIPOD_TRIPOD"); // toggle off
    eq.toggle_option("weapon_accessory", "BIPOD_TRIPOD"); // toggle back on
    let wpn_html = satya_web::wasm_client::format_equipment_builder_html(&eq);
    assert!(wpn_html.contains("Engineering Spec &amp; Ballistics"));
    let added_wpn = eq.add_current_to_character_sheet(&mut sheet);
    assert_eq!(added_wpn, ".50 BMG Long-Range Anti-Materiel Rifle");

    eq.apply_preset("wpn_pistol_laser");
    let pistol_html = satya_web::wasm_client::format_equipment_builder_html(&eq);
    assert!(pistol_html.contains("equip-wpn-rail-system"));
    assert!(pistol_html.contains("1/1 slots"));

    eq.apply_preset("wpn_carbine_cuas_smash");
    let smash_html = satya_web::wasm_client::format_equipment_builder_html(&eq);
    assert!(smash_html.contains("Smart C-UAS (-4 vs UAV)"));

    eq.apply_preset("drn_infantry_tiltrotor");
    let tilt_html = satya_web::wasm_client::format_equipment_builder_html(&eq);
    assert!(tilt_html.contains("Aerial Tilt-Rotor Hybrid VTOL"));

    eq.apply_preset("drn_cuas_net_interceptor");
    let net_html = satya_web::wasm_client::format_equipment_builder_html(&eq);
    assert!(net_html.contains("48.0 m/s"));

    eq.apply_preset("ew_hpm_counter_swarm");
    let hpm_html = satya_web::wasm_client::format_equipment_builder_html(&eq);
    assert!(hpm_html.contains("High-Power Microwave"));

    eq.apply_preset("wpn_atgm_top_attack");
    assert_eq!(
        eq.firearm.mode,
        satya_web::wasm_client::EquipmentWeaponMode::AntiTank
    );
    let at_html = satya_web::wasm_client::format_equipment_builder_html(&eq);
    assert!(at_html.contains("Backblast Hazard"));

    // 2. Drones (MIT EHD + Penn CoilLCE + ICE)
    eq.apply_preset("drn_penn_coillce_eod");
    let drn_html = satya_web::wasm_client::format_equipment_builder_html(&eq);
    assert!(drn_html.contains("Drone Telemetry &amp; Thermal Budget"));
    let (fname, json) = eq.export_active_json();
    assert!(fname.ends_with(".json"));
    assert!(json.contains("\"category\": \"drone\""));
    let _ = eq.add_current_to_character_sheet(&mut sheet);

    // 3. Comms / ECW / ECCW (incl. Option B AES-256 note)
    eq.apply_preset("ew_cognitive_manpack");
    eq.update_field("ew_crypto", "PQC_MLKEM_AES256");
    let ew_html = satya_web::wasm_client::format_equipment_builder_html(&eq);
    assert!(ew_html.contains("secret Class IV"));
    let _ = eq.add_current_to_character_sheet(&mut sheet);

    // 4. Portable Computing & Air-Gap Hacking
    eq.apply_preset("cmp_airgap_deck");
    eq.toggle_option("cmp_flag", "emp");
    eq.toggle_option("cmp_flag", "emp");
    let cmp_html = satya_web::wasm_client::format_equipment_builder_html(&eq);
    assert!(cmp_html.contains("PHYSICAL TAP READY"));
    let _ = eq.add_current_to_character_sheet(&mut sheet);

    assert_eq!(sheet.custom_items.len(), start_custom + 4);
    assert!(
        sheet
            .carry_placements
            .keys()
            .any(|k| k.starts_with("custom:"))
    );
}
