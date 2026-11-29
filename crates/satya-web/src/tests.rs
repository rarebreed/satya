//! Unit and SSR HTML parity tests for `satya-web`.
//!
//! Companion automated SSR↔Wasm DOM/callback/theme contract tests live in [`crate::tests_contracts`].

use super::*;
use satya_schema::{CombatStance, MessageVisibility, SessionMode, SessionRole, TopicMetricsView};

#[test]
fn test_wasm_client_enum_parsers_and_metrics_table_render() {
    assert_eq!(
        wasm_client::parse_session_mode("MEETING"),
        SessionMode::Meeting
    );
    assert_eq!(wasm_client::parse_session_mode("TTRPG"), SessionMode::Ttrpg);
    assert_eq!(
        wasm_client::parse_session_mode("TTRPG_GM"),
        SessionMode::Ttrpg
    );
    assert_eq!(
        wasm_client::parse_session_mode("TTRPG_GM_AI"),
        SessionMode::Ttrpg
    );
    assert_eq!(
        wasm_client::parse_session_mode("TTRPG_AI_GM"),
        SessionMode::Ttrpg
    );
    assert!(!wasm_client::is_ai_gm_mode("TTRPG"));
    assert!(!wasm_client::is_ai_gm_mode("TTRPG_GM"));
    assert!(wasm_client::is_ai_gm_mode("TTRPG_GM_AI"));
    assert!(wasm_client::is_ai_gm_mode("TTRPG_AI_GM"));
    assert!(wasm_client::is_ai_gm_mode("TTRPG_SOLO_AI_GM"));
    assert!(!wasm_client::is_ai_gm_mode("MEETING"));
    assert_eq!(wasm_client::parse_session_role("GM"), SessionRole::Gm);
    assert_eq!(
        wasm_client::parse_session_role("SOLO_GM"),
        SessionRole::SoloGm
    );
    assert_eq!(wasm_client::parse_session_role("HOST"), SessionRole::Host);
    assert_eq!(
        wasm_client::session_role_badge(SessionRole::SoloGm),
        "Solo Co-GM"
    );
    assert_eq!(
        wasm_client::parse_visibility("PRIVATE"),
        MessageVisibility::Private
    );
    assert_eq!(
        wasm_client::parse_combat_stance("MANEUVER"),
        Some(CombatStance::Maneuver)
    );
    assert_eq!(
        wasm_client::parse_combat_stance("punch"),
        Some(CombatStance::Power)
    );
    assert_eq!(
        wasm_client::parse_combat_stance("grab"),
        Some(CombatStance::Maneuver)
    );
    assert_eq!(
        wasm_client::parse_combat_stance("parry"),
        Some(CombatStance::Stability)
    );
    assert_eq!(
        wasm_client::parse_combat_stance("snap_shot"),
        Some(CombatStance::RangedSnap)
    );
    assert_eq!(
        wasm_client::parse_combat_stance("deliberate_aimed_shot"),
        Some(CombatStance::RangedAimed)
    );
    assert_eq!(wasm_client::parse_combat_stance(""), None);

    let (ttrpg_vis, ttrpg_ctx) = wasm_client::chat_options_for_mode(SessionMode::Ttrpg);
    assert!(ttrpg_vis.iter().any(|(v, _)| *v == "GM_ONLY"));
    assert!(!ttrpg_vis.iter().any(|(v, _)| *v == "HOST_ONLY"));
    assert!(ttrpg_ctx.iter().any(|(v, _)| *v == "IN_CHARACTER"));
    assert!(!ttrpg_ctx.iter().any(|(v, _)| *v == "MEETING_PUBLIC"));

    let (meet_vis, meet_ctx) = wasm_client::chat_options_for_mode(SessionMode::Meeting);
    assert!(meet_vis.iter().any(|(v, _)| *v == "HOST_ONLY"));
    assert!(!meet_vis.iter().any(|(v, _)| *v == "GM_ONLY"));
    assert!(meet_ctx.iter().any(|(v, _)| *v == "MEETING_PUBLIC"));
    assert!(!meet_ctx.iter().any(|(v, _)| *v == "IN_CHARACTER"));

    let ttrpg_roles = wasm_client::role_options_for_mode("TTRPG");
    assert!(ttrpg_roles.iter().any(|(v, _)| *v == "GM"));
    assert!(ttrpg_roles.iter().any(|(v, _)| *v == "PLAYER"));
    assert!(!ttrpg_roles.iter().any(|(v, _)| *v == "HOST"));
    assert!(!ttrpg_roles.iter().any(|(v, _)| *v == "PARTICIPANT"));

    let gm_ai_roles = wasm_client::role_options_for_mode("TTRPG_GM_AI");
    assert!(gm_ai_roles.iter().any(|(v, _)| *v == "GM"));
    assert!(gm_ai_roles.iter().any(|(v, _)| *v == "PLAYER"));
    assert!(gm_ai_roles.iter().any(|(v, _)| *v == "OBSERVER"));
    assert!(!gm_ai_roles.iter().any(|(v, _)| *v == "HOST"));

    let ai_gm_roles = wasm_client::role_options_for_mode("TTRPG_AI_GM");
    assert!(ai_gm_roles.iter().any(|(v, _)| *v == "PLAYER"));
    assert!(!ai_gm_roles.iter().any(|(v, _)| *v == "GM"));
    assert!(!ai_gm_roles.iter().any(|(v, _)| *v == "HOST"));

    let solo_gm_roles = wasm_client::role_options_for_mode("TTRPG_SOLO_AI_GM");
    assert!(solo_gm_roles.iter().any(|(v, _)| *v == "SOLO_GM"));
    assert!(solo_gm_roles.iter().any(|(v, _)| *v == "OBSERVER"));
    assert!(!solo_gm_roles.iter().any(|(v, _)| *v == "PLAYER"));

    let meet_roles = wasm_client::role_options_for_mode("MEETING");
    assert!(meet_roles.iter().any(|(v, _)| *v == "HOST"));
    assert!(meet_roles.iter().any(|(v, _)| *v == "PARTICIPANT"));
    assert!(!meet_roles.iter().any(|(v, _)| *v == "GM"));
    assert!(!meet_roles.iter().any(|(v, _)| *v == "PLAYER"));

    let table_html = wasm_client::format_metrics_table_html(&[TopicMetricsView {
        topic: "session-lifecycle".to_string(),
        topic_id: 2,
        storage_backend: "local".to_string(),
        destination_uri: "data/topics/session-lifecycle".to_string(),
        total_messages_ingested: 4,
        buffered_messages: 0,
        flushed_batches_count: 4,
        last_flushed_offset: Some(3),
        active_schema_version: 1,
        active_schema_fingerprint_hex: "0123456789abcdef".to_string(),
    }]);
    assert!(table_html.contains("session-lifecycle"));
    assert!(table_html.contains("last offset: 3"));

    assert!(wasm_client::should_initiate_peer_connection(
        "u-demo-gm-sean",
        "u-demo-sara",
        false
    ));
    assert!(!wasm_client::should_initiate_peer_connection(
        "u-demo-sara",
        "u-demo-gm-sean",
        false
    ));
    assert!(wasm_client::should_initiate_peer_connection(
        "u-demo-sara",
        "u-demo-gm-sean",
        true
    ));
    assert!(!wasm_client::should_initiate_peer_connection(
        "u-demo-sara",
        "u-demo-sara",
        true
    ));

    assert_eq!(
        wasm_client::default_model_for_provider("google_genai"),
        "gemini-4-hydrogen"
    );
    assert_eq!(wasm_client::default_model_for_provider("openai"), "gpt-4o");
    assert_eq!(
        wasm_client::default_model_for_provider("anthropic"),
        "claude-3-7-sonnet-latest"
    );
    assert_eq!(
        wasm_client::default_model_for_provider("ollama"),
        "gemma4:12b"
    );
}

#[test]
fn test_chat_events_and_cascade_task_formatters() {
    let map_req = satya_schema::GmMapUpdateRequest {
        map_id: "map-docking-bay".to_string(),
        title: "Sector 4 Docking Bay".to_string(),
        image_url: "/api/maps/ep-1/map-docking-bay.svg".to_string(),
        grid_width: 12,
        grid_height: 10,
        tokens: vec![satya_schema::TokenPlacement {
            entity_id: "tok-vance".to_string(),
            label: "Capt. Vance".to_string(),
            x: 5,
            y: 4,
            visibility: satya_schema::MessageVisibility::GmOnly,
        }],
        notes: Some("Cover bulkhead at (5, 4)".to_string()),
        ..Default::default()
    };
    let tokens_html = wasm_client::format_tactical_tokens_html(&map_req);
    assert!(tokens_html.contains("Capt. Vance (5, 4)"));
    assert!(tokens_html.contains("GmOnly"));

    let dice_actor = satya_schema::Participant::human(
        "u-sara",
        "sara_p1",
        "Sara (Valkyrie)",
        satya_schema::SessionRole::Player,
    );
    let dice_html = wasm_client::format_wgpu_dice_roll_html(
        &dice_actor,
        &satya_schema::WgpuDiceSpec {
            dice_notation: "3d20".to_string(),
            physics_seed: 42,
            outcomes: vec![3, 11, 19],
            visibility: satya_schema::MessageVisibility::Public,
        },
    );
    assert!(dice_html.contains("3d20"));
    assert!(dice_html.contains(r#"<span class="dice-cube">3</span>"#));
    assert!(dice_html.contains(r#"<span class="dice-cube">19</span>"#));

    let multi_pair_html = wasm_client::format_wgpu_dice_roll_html(
        &dice_actor,
        &satya_schema::WgpuDiceSpec {
            dice_notation: "4d20".to_string(),
            physics_seed: 77,
            outcomes: vec![4, 18, 9, 15],
            visibility: satya_schema::MessageVisibility::Public,
        },
    );
    assert!(multi_pair_html.contains("P1"));
    assert!(multi_pair_html.contains("P2"));
    assert!(multi_pair_html.contains(wasm_client::DEFAULT_DICE_PAIR_PALETTE[0].0));
    assert!(multi_pair_html.contains(wasm_client::DEFAULT_DICE_PAIR_PALETTE[1].0));

    let (ts_short, ts_iso) = wasm_client::format_timestamp_us_utc(1_793_644_935_123_000);
    assert_eq!(ts_short, "18:42:15");
    assert_eq!(ts_iso, "2026-11-02T18:42:15.123Z");

    let chat_ev = satya_schema::ChatMessageEvent {
        metadata: satya_schema::EventMetadata {
            event_id: "ev-chat-ts-1".to_string(),
            sequence_num: 1,
            client_timestamp_us: 1_793_644_935_123_000,
            ingest_timestamp_us: 1_793_644_935_123_000,
            timezone_offset_min: -300,
            schema_subject: "io.satya.events.v1.ChatMessageEvent".to_string(),
            schema_version: 1,
            schema_fingerprint_crc64: vec![0; 8],
            session_id: "ep1-test".to_string(),
            session_mode: SessionMode::Ttrpg,
        },
        message_id: "msg-ts-1".to_string(),
        sender: dice_actor.clone(),
        visibility: MessageVisibility::Public,
        recipients: vec![],
        channel_context: satya_schema::ChannelContext::OutOfCharacter,
        reply_to_message_id: None,
        body: "Checking comms!".to_string(),
        char_count: 15,
        word_count: 2,
        composition_time_ms: 420,
        is_edited: false,
    };
    let chat_html = wasm_client::format_chat_event_html(&chat_ev);
    assert!(chat_html.contains(r#"class="chat-timestamp""#));
    assert!(chat_html.contains("18:42:15"));
    assert!(chat_html.contains("2026-11-02T18:42:15.123Z"));
    assert!(chat_html.contains("Checking comms!"));
    assert!(chat_html.contains("OutOfCharacter"));
    assert!(!chat_html.contains("OutOfCharacter + IC"));

    let mut mixed_ic_ev = chat_ev.clone();
    mixed_ic_ev.channel_context = satya_schema::ChannelContext::InCharacter;
    mixed_ic_ev.body = "I slide the keycard.\n\n> [!OOC] Does my bypass cover this?".to_string();
    let mixed_ic_html = wasm_client::format_chat_event_html(&mixed_ic_ev);
    assert!(mixed_ic_html.contains("InCharacter + OOC"));
    assert!(mixed_ic_html.contains("rules-chat-ooc"));

    let mut mixed_ooc_ev = chat_ev.clone();
    mixed_ooc_ev.channel_context = satya_schema::ChannelContext::OutOfCharacter;
    mixed_ooc_ev.body = "Quick note.\n\n```ic\n\"Cover me!\"\n```".to_string();
    let mixed_ooc_html = wasm_client::format_chat_event_html(&mixed_ooc_ev);
    assert!(mixed_ooc_html.contains("OutOfCharacter + IC"));
    assert!(mixed_ooc_html.contains("rules-chat-ic"));

    let mixed_md_html = wasm_client::format_chat_markdown_html(
        "> [!OOC] Table check\n\n```ic\n\"Stay low!\" <script>alert(1)</script>\n```",
    );
    assert!(mixed_md_html.contains("rules-chat-ooc"));
    assert!(mixed_md_html.contains("rules-chat-ic"));
    assert!(!mixed_md_html.contains("<script>"));
    assert!(mixed_md_html.contains("&lt;script&gt;"));

    let params = satya_engine::CascadeTaskParams::new_k20(3, 12, 0, 0);
    let preview_str = wasm_client::format_cascade_odds_preview(&params);
    assert!(preview_str.contains("TN_eff 19"));
    assert!(preview_str.contains("P(Succ)"));

    let (pill, readout) =
        wasm_client::format_cascade_odds_summary(3, 10, 0, 0, "markov_step", "closest_miss");
    assert_eq!(pill, "TN_eff: 21 · P(Succ≥1): 70.1%");
    assert!(readout.contains("P(Succ ≥ 1): 70.10%"));
    assert!(readout.contains("P(BotchFail): 12.96%"));
    assert!(readout.contains("P(Succ+Botch): 1.13%"));
    assert!(readout.contains("E[Margin]: +1.27"));

    let (c_pill, c_readout) = wasm_client::format_contested_cascade_odds_summary(
        3,
        12,
        0,
        4,
        2,
        "markov_step",
        "closest_miss",
    );
    assert!(c_pill.contains("TN_P: 19 vs TN_GM: 17"));
    assert!(c_readout.contains("Your Target (TN_P = 19)"));
    assert!(c_readout.contains("GM / Hazard Target (TN_GM = 17)"));
    assert!(c_readout.contains("ttrpg-odds-stacked-bar"));
    assert!(c_readout.contains("ttrpg-odds-table"));

    let (mech_ev, _) = satya_engine::evaluate_satya_cascade_task(
        chat_ev.metadata.clone(),
        dice_actor,
        vec![],
        "Trauma Surgery".to_string(),
        &params,
        &[(14, 9), (7, 11), (15, 12)],
        Some(CombatStance::Maneuver),
        1,
        0.0,
    );
    let mech_html = wasm_client::format_mechanics_event_html(&mech_ev);
    assert!(mech_html.contains("2d20 Pairs: [(14+9=23), (7+11=18), (15+12=27)]"));
    assert!(mech_html.contains("Control C: 12"));
    assert!(mech_html.contains("TN_eff: 19"));
    assert!(mech_html.contains("cascade(mode=markov_step"));
}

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

    for (slug, _, _, _) in wasm_client::NOTEBOOK_TAB_SPECS {
        assert!(
            wasm_client::notebook_tab_icon_svg(slug).contains("<svg "),
            "missing SVG icon for notebook tab {slug}"
        );
    }
    assert!(wasm_client::is_session_gm_role(Some(
        satya_schema::SessionRole::Gm
    )));
    assert!(wasm_client::is_session_gm_role(Some(
        satya_schema::SessionRole::SoloGm
    )));
    assert!(wasm_client::is_session_gm_role(Some(
        satya_schema::SessionRole::Host
    )));
    assert!(!wasm_client::is_session_gm_role(None));
    assert!(!wasm_client::is_session_gm_role(Some(
        satya_schema::SessionRole::Player
    )));
    assert!(!wasm_client::is_session_gm_role(Some(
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

    for spec in satya_engine::canonical_combat_technique_catalog() {
        let code = spec.id.as_str();
        assert!(
            html.contains(&format!(r#"value="{code}""#)),
            "missing canonical combat technique option '{code}' in SSR HTML"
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

    for (_, btn_id, pane_id) in wasm_client::NOTEBOOK_TABS {
        assert!(html.contains(&format!(r#"id="{btn_id}""#)));
        assert!(html.contains(&format!(r#"id="{pane_id}""#)));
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
    assert!(html.contains(r#"class="chat-markdown-input""#));

    assert_eq!(
        wasm_client::extract_google_drive_file_id_and_kind(
            "https://docs.google.com/document/d/1aBcDeFgHiJkLmNoPqRsTuVwXyZ/edit?usp=sharing"
        ),
        (
            "1aBcDeFgHiJkLmNoPqRsTuVwXyZ".to_string(),
            Some("GOOGLE_DOC")
        )
    );
    assert_eq!(
        wasm_client::extract_google_drive_file_id_and_kind(
            "https://docs.google.com/spreadsheets/d/1sheetId987654/edit#gid=0"
        ),
        ("1sheetId987654".to_string(), Some("GOOGLE_SHEET"))
    );

    let (model_html, model_pill) =
        wasm_client::format_3d_model_stage_html("recon_mk4", "hit_zones");
    assert!(model_html.contains("Recon Suit Mk-IV"));
    assert!(model_pill.contains("11.8k tris"));
    assert!(
        wasm_client::format_3d_model_stage_html("custom_glb", "cel")
            .0
            .contains("CEL-SHADED")
    );
    assert!(
        wasm_client::format_3d_model_stage_html("custom_glb", "cel_graphic_novel")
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
    let gm_card_html = wasm_client::format_npc_card_html(&terry_entry, true);
    assert!(gm_card_html.contains("BLG 16 (Tribal / Group-Dependent)"));
    assert!(gm_card_html.contains("Clinical Diagnosis &amp; Internal Medicine (N=3)"));
    assert!(gm_card_html.contains("Secretly treating wounded couriers for free."));

    let player_card_html = wasm_client::format_npc_card_html(&terry_entry, false);
    assert!(player_card_html.contains("Terry"));
    assert!(player_card_html.contains("General MD &amp; Clinical Physician"));
    assert!(!player_card_html.contains("BLG 16"));
    assert!(!player_card_html.contains("Secretly treating wounded couriers for free."));
    assert!(player_card_html.contains("Player View: GM-only Characteristics"));

    let md_html = wasm_client::format_chat_markdown_html(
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

    let dir_json = wasm_client::build_scenario_director_config_json(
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
        "char-sheet-stage-container",
        "char-sheet-status-pill",
        "char-sheet-vault-bar",
        "char-sheet-vault-select",
        "char-sheet-import-file-input",
    ] {
        assert!(html.contains(&format!(r#"id="{id}""#)));
    }
    assert!(html.contains(r#"<option value="" selected>Choose Character</option>"#));
    assert!(html.contains("No Character Selected"));
    assert!(!html.contains("Orbital Med-Assault Operator (Valkyrie Exo-Rig)"));

    let empty_default = wasm_client::CharacterSheetState::default();
    assert!(empty_default.is_unselected());
    assert!(wasm_client::CharacterSheetState::from_preset("").is_unselected());
    let sara_html = wasm_client::format_character_sheet_html(
        &wasm_client::CharacterSheetState::from_preset("sara_valkyrie"),
    );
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
    assert!(html.contains("Method 1: Roll 2d4 + 3d5 (Drop Lowest d5)"));
    assert!(html.contains("Method 2: Roll 2d4 + 2d5 Pool (Keep Highest)"));
    assert!(html.contains("Physical Dimensions: Height (HGT) &amp; Mass (MAS)"));
    assert!(html.contains("wiz-roll-btn"));
    assert!(html.contains("wiz-roll-icon"));
    assert!(!html.contains(r#""Roll "#));

    let mut wiz = wasm_client::CharacterWizardState {
        active_step: 2,
        ..Default::default()
    };
    let step2_html = wasm_client::format_character_wizard_html(&wiz);
    assert!(step2_html.contains("Step 2: Psyche Characteristics"));
    assert!(step2_html.contains("wiz-psyche-range-ego"));
    assert!(step2_html.contains("wiz-roll-btn"));
    assert!(!step2_html.contains(r#""Roll "#));

    wiz.active_step = 3;
    let step3_html = wasm_client::format_character_wizard_html(&wiz);
    assert!(step3_html.contains("Step 3: Domain Aptitudes (11 × 3d6 Bell-Curve, Drop 2 Lowest"));
    assert!(step3_html.contains("APT-QNT"));
    assert!(step3_html.contains("APT-SOC"));
    assert!(step3_html.contains("wiz-roll-btn"));
    assert!(!step3_html.contains(r#""Roll "#));

    wiz.active_step = 4;
    let step4_html = wasm_client::format_character_wizard_html(&wiz);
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
    wasm_client::apply_career_term_in_config(&mut wiz.lifepath, 0, "track", "MILITARY_MARINES", &mut rng);
    let marines_html = wasm_client::format_character_wizard_html(&wiz);
    assert!(!marines_html.contains(r#"value="MIL_MEDICAL""#));
    assert!(marines_html.contains(r#"value="MIL_MECHANICS_ORDNANCE""#));

    wasm_client::apply_career_term_in_config(&mut wiz.lifepath, 0, "service_grade", "COMMISSIONED_OFFICER", &mut rng);
    let officer_html = wasm_client::format_character_wizard_html(&wiz);
    assert!(officer_html.contains("4-yr Degree"));

    wasm_client::apply_career_term_in_config(&mut wiz.lifepath, 0, "track", "MILITARY_NAVY", &mut rng);
    wasm_client::apply_career_term_in_config(&mut wiz.lifepath, 0, "service_grade", "ENLISTED_NCO", &mut rng);
    wasm_client::apply_career_term_in_config(&mut wiz.lifepath, 0, "specialty", "MIL_NAVY_NUCLEAR", &mut rng);
    let navy_html = wasm_client::format_character_wizard_html(&wiz);
    assert!(navy_html.contains("Fixed 4-Year Mandatory Pipeline"));
    assert!(navy_html.contains("Naval Nuclear Power"));

    wasm_client::apply_career_term_in_config(&mut wiz.lifepath, 0, "specialty", "MIL_SPECIAL_OPERATIONS", &mut rng);
    let sof_html = wasm_client::format_character_wizard_html(&wiz);
    assert!(sof_html.contains("SOF Gate"));

    wasm_client::apply_career_term_in_config(&mut wiz.lifepath, 0, "track", "SECURITY_ENFORCEMENT_INTEL", &mut rng);
    wasm_client::apply_career_term_in_config(&mut wiz.lifepath, 0, "specialty", "LE_SWAT_FEDERAL", &mut rng);
    let fbi_html = wasm_client::format_character_wizard_html(&wiz);
    assert!(fbi_html.contains("4-yr Bachelor&#39;s Degree Req (FBI / Federal / DAISE)"));

    wiz.active_step = 5;
    let step5_html = wasm_client::format_character_wizard_html(&wiz);
    assert!(step5_html.contains("Step 5: 8-Tree Hierarchical Skill Builder"));
    assert!(step5_html.contains("5-Factor SP Cost Calculator"));
    assert!(step5_html.contains("Piloting (Rotary-Wing / Helicopter &amp; VTOL)"));
    assert!(step5_html.contains("Tree 1: Mathematics, Computing &amp; Physical Sciences"));

    wiz.active_step = 6;
    let step6_html = wasm_client::format_character_wizard_html(&wiz);
    assert!(step6_html.contains("Step 6: Derived Telemetry"));
    assert!(step6_html.contains("Striking Power (POW)"));
    assert!(step6_html.contains("OODA Initiative"));

    let mut sheet = wasm_client::CharacterSheetState::from_preset("mateo_vance");
    assert_eq!(sheet.character_name, "Mateo Vance");
    let zone_idx = satya_engine::HitLocationId::ChestRibcageLungs as usize;
    sheet.hit_zones[zone_idx].wound_tier = 3;
    sheet.hit_zones[zone_idx].bone_status = wasm_client::BoneFractureStatus::CompleteFracture;
    sheet.hit_zones[zone_idx].bleed_grade = satya_engine::HemorrhageGrade::Grade4ArterialSeverance;
    let mateo_html = wasm_client::format_character_sheet_html(&sheet);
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
    let mut restored = wasm_client::CharacterSheetState::default();
    restored.apply_character_sheet_record(&record);
    assert!(!restored.is_unselected());
    assert_eq!(restored.preset_id, "mateo_vance");
    assert_eq!(restored.character_name, "Mateo Vance");
    assert_eq!(restored.hit_zones[zone_idx].wound_tier, 3);
    assert_eq!(
        restored.hit_zones[zone_idx].bone_status,
        wasm_client::BoneFractureStatus::CompleteFracture
    );

    let default_sheet = wasm_client::CharacterSheetState::default();
    let surg_hits = wasm_client::search_canonical_skills("Trauma Surgery", &default_sheet);
    assert_eq!(surg_hits.len(), 1);
    assert_eq!(surg_hits[0].id, "trauma_orthopedic_general_surgery");

    let dd_html = wasm_client::format_ttrpg_skill_dropdown_html("rotary", &default_sheet);
    assert!(dd_html.contains("Piloting (Rotary-Wing / Helicopter &amp; VTOL)"));
    assert!(dd_html.contains("window.satyaSelectTtrpgSkill('piloting_rotary_wing_helicopter')"));

    let empty_dd =
        wasm_client::format_ttrpg_skill_dropdown_html("zzzz_nonexistent_skill", &default_sheet);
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
        assert_eq!(wasm_client::normalize_theme_id(theme), theme);
        assert!(html.contains(&format!(r#"html[data-theme="{theme}"]"#)));
    }
    assert_eq!(wasm_client::normalize_theme_id("unknown-theme"), "obsidian");
    for style in ["mil-spec", "lcars", "pulp", "wehrmacht"] {
        assert_eq!(wasm_client::normalize_style_id(style), style);
    }
    assert_eq!(wasm_client::normalize_style_id("invalid"), "default");
    assert_eq!(wasm_client::normalize_density_id("compact"), "compact");
    assert_eq!(wasm_client::normalize_density_id("spacious"), "spacious");
    assert_eq!(wasm_client::normalize_density_id("invalid"), "default");
    assert_eq!(wasm_client::normalize_corners_id("sharp"), "sharp");
    assert_eq!(wasm_client::normalize_corners_id("rounded"), "rounded");
    assert_eq!(wasm_client::normalize_corners_id("invalid"), "default");
    for font in ["mono", "serif", "lcars", "military", "stencil", "pulp"] {
        assert_eq!(wasm_client::normalize_font_id(font), font);
    }
    assert_eq!(wasm_client::normalize_font_id("invalid"), "sans");
    for sz in ["sm", "lg", "xl"] {
        assert_eq!(wasm_client::normalize_font_size_id(sz), sz);
    }
    assert_eq!(wasm_client::normalize_font_size_id("invalid"), "default");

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
fn test_security_xss_escaping_in_token_chips_and_combat_tracker() {
    let mut map = satya_schema::GmMapUpdateRequest {
        map_id: "map-sec".to_string(),
        title: "Sec Map".to_string(),
        grid_width: 8,
        grid_height: 8,
        ..Default::default()
    };
    map.tokens.push(satya_schema::TokenPlacement {
        entity_id: "tok');alert(1);//".to_string(),
        label: "<script>alert(1)</script>".to_string(),
        x: 2,
        y: 3,
        visibility: satya_schema::MessageVisibility::Public,
    });
    let chips_html = wasm_client::format_selectable_token_chips_html(&map, None);
    assert!(!chips_html.contains("tok');alert(1)"));
    assert!(chips_html.contains("tok\\');alert(1);//"));
    assert!(!chips_html.contains("<script>"));

    let tracker_html = wasm_client::format_combat_tracker_entries_html(
        &[satya_schema::CombatantTickEntry {
            entity_id: "u-1".to_string(),
            display_name: "Tester".to_string(),
            role_or_faction: "Player".to_string(),
            ooda_score: 10,
            next_action_tick: 1,
            active_stance: Some("<img src=x onerror=alert(1)>".to_string()),
            fatigue_level: 0,
            wound_shock: 0,
            grid_x: None,
            grid_y: None,
            zone_label: None,
            visibility: satya_schema::MessageVisibility::Public,
        }],
        1,
    );
    assert!(!tracker_html.contains("<img "));
    assert!(tracker_html.contains("&lt;img src=x onerror=alert(1)&gt;"));
}

#[test]
fn test_equipment_builder_tab_gm_docs_rename_and_character_sheet_sync() {
    let html = render_satya_app_html();
    assert!(html.contains(r#"<span class="notebook-tab-label">GM Docs</span>"#));
    assert!(!html.contains("GM Docs (GM_ONLY)"));
    assert!(html.contains(r#"id="tab-btn-equipment""#));
    assert!(html.contains(r#"id="notebook-pane-equipment""#));
    assert!(html.contains(r#"<span class="notebook-tab-label">Equipment Builder</span>"#));

    let mut eq = wasm_client::EquipmentBuilderState::default();
    let mut sheet = wasm_client::CharacterSheetState::default();
    let start_custom = sheet.custom_items.len();

    // 1. Weapons (Firearm + Anti-Tank)
    eq.apply_preset("wpn_amr_50bmg");
    eq.toggle_option("weapon_accessory", "BIPOD_TRIPOD"); // toggle off
    eq.toggle_option("weapon_accessory", "BIPOD_TRIPOD"); // toggle back on
    let wpn_html = wasm_client::format_equipment_builder_html(&eq);
    assert!(wpn_html.contains("Engineering Spec &amp; Ballistics"));
    let added_wpn = eq.add_current_to_character_sheet(&mut sheet);
    assert_eq!(added_wpn, ".50 BMG Long-Range Anti-Materiel Rifle");

    eq.apply_preset("wpn_atgm_top_attack");
    assert_eq!(eq.weapon_mode, wasm_client::EquipmentWeaponMode::AntiTank);
    let at_html = wasm_client::format_equipment_builder_html(&eq);
    assert!(at_html.contains("Backblast Hazard"));

    // 2. Drones (MIT EHD + Penn CoilLCE + ICE)
    eq.apply_preset("drn_penn_coillce_eod");
    let drn_html = wasm_client::format_equipment_builder_html(&eq);
    assert!(drn_html.contains("Drone Telemetry &amp; Thermal Budget"));
    let (fname, json) = eq.export_active_json();
    assert!(fname.ends_with(".json"));
    assert!(json.contains("\"category\": \"drone\""));
    let _ = eq.add_current_to_character_sheet(&mut sheet);

    // 3. Comms / ECW / ECCW (incl. Option B AES-256 note)
    eq.apply_preset("ew_cognitive_manpack");
    eq.update_field("ew_crypto", "PQC_MLKEM_AES256");
    let ew_html = wasm_client::format_equipment_builder_html(&eq);
    assert!(ew_html.contains("secret Class IV"));
    let _ = eq.add_current_to_character_sheet(&mut sheet);

    // 4. Portable Computing & Air-Gap Hacking
    eq.apply_preset("cmp_airgap_deck");
    eq.toggle_option("cmp_flag", "emp");
    eq.toggle_option("cmp_flag", "emp");
    let cmp_html = wasm_client::format_equipment_builder_html(&eq);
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

#[test]
fn test_format_ai_gm_usage_summary_formats_spend_and_error_cases() {
    let ok_val = serde_json::json!({
        "ok": true,
        "last_turn": {
            "model_id": "gemini-4-hydrogen",
            "input_tokens": 1000,
            "cached_tokens": 400,
            "output_tokens": 200,
            "thinking_tokens": 50,
            "estimated_cost_usd": 0.00243,
            "usage_estimated": false
        },
        "session_totals": {
            "turns": 3,
            "input_tokens": 3000,
            "output_tokens": 600,
            "estimated_cost_usd": 0.00729
        }
    });
    let (msg, is_err) = wasm_client::format_ai_gm_usage_summary(&ok_val);
    assert!(!is_err);
    assert!(msg.contains("gemini-4-hydrogen"));
    assert!(msg.contains("$0.00243"));
    assert!(msg.contains("$0.00729"));
    assert!(msg.contains("AI Studio Billing"));

    let err_val = serde_json::json!({
        "ok": false,
        "error": "AI GM service offline."
    });
    let (err_msg, err_flag) = wasm_client::format_ai_gm_usage_summary(&err_val);
    assert!(err_flag);
    assert!(err_msg.contains("AI GM service offline."));
    assert!(err_msg.contains("AI Studio Billing"));
}
