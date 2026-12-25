//! Unit and HTML formatter parity tests for `satya-web`.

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
    assert!(readout.contains("P(BotchFail): 3.56%"));
    assert!(readout.contains("P(Succ+Botch): 0.32%"));
    assert!(readout.contains("E[Margin]: +1.40"));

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
        satya_engine::CascadeEventContext {
            metadata: chat_ev.metadata.clone(),
            actor: dice_actor,
            target_participants: vec![],
            skill_name: "Trauma Surgery".to_string(),
            combat_stance: Some(CombatStance::Maneuver),
            fatigue_level: 1,
            wound_shock_index: 0.0,
        },
        &params,
        &[(14, 9), (7, 11), (15, 12)],
    );
    let mech_html = wasm_client::format_mechanics_event_html(&mech_ev);
    assert!(mech_html.contains("2d20 Pairs: [(14+9=23), (7+11=18), (15+12=27)]"));
    assert!(mech_html.contains("Control C: 12"));
    assert!(mech_html.contains("TN_eff: 19"));
    assert!(mech_html.contains("cascade(mode=markov_step"));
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

    let sheet = wasm_client::CharacterSheetState::default();
    let planned = wasm_client::PlannedCombatActionState::default();
    let combatants = [satya_schema::CombatantTickEntry {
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
        ..Default::default()
    }];
    let tracker_html =
        wasm_client::format_combat_tracker_rich_html(&wasm_client::CombatTrackerRenderContext {
            in_session: true,
            round: 1,
            tick: 1,
            combatants: &combatants,
            roster: &[],
            self_participant: None,
            character_sheet: &sheet,
            session_npcs: &[],
            can_see_gm_secrets: false,
            planned_action: &planned,
        });
    assert!(!tracker_html.contains("<img "));
    assert!(tracker_html.contains("&lt;img src=x onerror=alert(1)&gt;"));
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
