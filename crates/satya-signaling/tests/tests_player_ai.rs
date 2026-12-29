mod common;

use axum::http::StatusCode;
use common::TestHarness;
use satya_maps::tactical_map_ops::ensure_vector_map_ready;
use satya_schema::{
    AiPlayerConfig, AiProviderKind, AuthSuccessResponse, GmDocumentRecord, GmDocumentSource,
    GmMapUpdateRequest, IncidentSeverity, MessageVisibility, SessionMode, SessionRole,
    SessionWorldLedger, TacticalTileKind, TokenPlacement, UpdateWorldLedgerRequest,
    WorldLedgerUpdateResponse,
};
use serde_json::json;

async fn build_test_app_and_users(
    suffix: &str,
) -> (TestHarness, AuthSuccessResponse, AuthSuccessResponse) {
    let h = TestHarness::new(&format!("satya_sig_{suffix}")).await;
    let (gm, gm_user) = h.authenticate("gm_sean", "satya-truth-2026").await;
    let (p1, p1_user) = h.authenticate("sara_valkyrie", "satya-truth-2026").await;

    let sid = format!("sess-{suffix}");
    h.create_session_with(
        &gm_user,
        satya_signaling::CreateSessionParams {
            session_id: &sid,
            session_password: "room-pass",
            session_mode: SessionMode::Ttrpg,
            role: SessionRole::Gm,
            display_name_override: Some("Sean (GM)".to_string()),
            enable_ai_gm: true,
            campaign_id: None,
            title: None,
            is_discoverable: false,
            allow_join_requests: false,
        },
    )
    .await;
    h.join_session(
        &p1_user,
        &sid,
        "room-pass",
        SessionRole::Player,
        Some("Sara"),
    )
    .await;

    (h, gm, p1)
}

#[tokio::test]
async fn test_world_ledger_endpoints_and_gm_secret_redaction() {
    let (h, gm, p1) = build_test_app_and_users("world_ledger").await;
    let sid = "sess-world_ledger";

    let (p_status, p_ledger): (StatusCode, SessionWorldLedger) = h
        .get_json(
            &format!("/api/sessions/{sid}/world-ledger"),
            Some(&p1.auth_token),
        )
        .await;
    assert_eq!(p_status, StatusCode::OK);
    assert!(!p_ledger.faction_clocks.is_empty());
    assert!(
        p_ledger
            .faction_clocks
            .iter()
            .all(|c| c.gm_secret_agenda.is_none())
    );

    let (p_mut_status, _) = h
        .json_request(
            "POST",
            &format!("/api/sessions/{sid}/world-ledger"),
            Some(&p1.auth_token),
            Some(
                serde_json::to_value(UpdateWorldLedgerRequest {
                    heat_delta: Some(2),
                    ..Default::default()
                })
                .unwrap(),
            ),
        )
        .await;
    assert_eq!(p_mut_status, StatusCode::FORBIDDEN);

    let (gm_status, gm_updated): (StatusCode, WorldLedgerUpdateResponse) = h
        .post_json(
            &format!("/api/sessions/{sid}/world-ledger"),
            Some(&gm.auth_token),
            serde_json::to_value(UpdateWorldLedgerRequest {
                faction_id: Some("daise".to_string()),
                clock_delta: Some(2),
                incident_severity: Some(IncidentSeverity::LoudFirefight),
                reason: Some("Clinic perimeter shootout".to_string()),
                ..Default::default()
            })
            .unwrap(),
        )
        .await;
    assert_eq!(gm_status, StatusCode::OK);
    assert!(gm_updated.ledger.operational_heat >= 2);
    assert!(
        gm_updated
            .ledger
            .faction_clocks
            .iter()
            .any(|c| c.faction_id == "daise" && c.gm_secret_agenda.is_some())
    );
}

#[tokio::test]
async fn test_player_ai_spatial_move_lookup_and_gm_secret_isolation() {
    let (h, gm, _p1) = build_test_app_and_users("ai_spatial").await;
    let sid = "sess-ai_spatial";
    let gm_svc_tok = satya_signaling::gm_api::resolve_effective_gm_service_token(&h.state).unwrap();

    // Add GM_ONLY document, secret NPC, and a GM_ONLY map token
    h.state
        .auth
        .add_session_gm_document(
            sid,
            &gm.user_id,
            GmDocumentRecord {
                doc_id: "doc-hidden".to_string(),
                session_id: sid.to_string(),
                uploader_user_id: gm.user_id.clone(),
                uploader_display_name: "Sean".to_string(),
                title: "Hidden Vault Plot".to_string(),
                source_kind: GmDocumentSource::DirectTextUpload,
                google_file_id: None,
                visibility: MessageVisibility::GmOnly,
                sanitized_content: "TOP_SECRET_GM_DOC_VAULT_404".to_string(),
                char_count: 27,
                safety_flagged: false,
                is_persistent: true,
                campaign_tag: Some(sid.to_string()),
                created_at_us: 1000,
            },
        )
        .await
        .unwrap();

    let (npc_status, _) = h
        .json_request(
            "POST",
            &format!("/api/sessions/{sid}/npcs/generate"),
            Some(&gm.auth_token),
            Some(json!({
                "prompt": "Dr. Terry is a compassionate clinic trauma physician.",
                "name_override": "Dr. Terry",
                "template": "MEDICAL_DOCTOR",
                "gm_secret_notes": "SECRET_DOSSIER_SYNDICATE_KEY_999"
            })),
        )
        .await;
    assert_eq!(npc_status, StatusCode::OK);

    let (spawn_status, _) = h
        .json_request(
            "POST",
            &format!("/api/sessions/{sid}/ai-players"),
            Some(&gm.auth_token),
            Some(
                serde_json::to_value(AiPlayerConfig {
                    user_id: Some("ai-player-kaelen".to_string()),
                    display_name: Some("Kaelen Voss (AI Player)".to_string()),
                    character_id: None,
                    persona_prompt: Some("Field medic and investigator".to_string()),
                    provider: Some(AiProviderKind::Ollama),
                    model_id: Some("gemma4:12b".to_string()),
                    service_url: None,
                    auto_respond: true,
                    max_rally_turns: 2,
                })
                .unwrap(),
            ),
        )
        .await;
    assert_eq!(spawn_status, StatusCode::OK);

    // Seed map with open floor + 1 public self token + 1 GM_ONLY sniper token
    let mut map = GmMapUpdateRequest {
        map_id: "map-spatial-test".to_string(),
        title: "Clinic Courtyard".to_string(),
        image_url: "data:image/svg+xml;utf8,<svg/>".to_string(),
        grid_width: 10,
        grid_height: 10,
        tiles: vec![TacticalTileKind::Floor; 100],
        tokens: vec![
            TokenPlacement {
                entity_id: "ai-player-kaelen".to_string(),
                label: "Kaelen Voss".to_string(),
                x: 1,
                y: 1,
                visibility: MessageVisibility::Public,
            },
            TokenPlacement {
                entity_id: "gm-ambush-1".to_string(),
                label: "SECRET_SNIPER_TOKEN".to_string(),
                x: 8,
                y: 8,
                visibility: MessageVisibility::GmOnly,
            },
        ],
        ..Default::default()
    };
    ensure_vector_map_ready(&mut map);
    h.state.auth.set_session_active_map(sid, map).await.unwrap();

    // Context endpoint hides GM_ONLY token, GM doc, NPC secret dossier, and faction gm_secret_agenda
    let (ctx_status, ctx_bytes) = h
        .json_request(
            "GET",
            &format!("/api/player-ai/sessions/{sid}/context?user_id=ai-player-kaelen"),
            Some(&gm_svc_tok),
            None,
        )
        .await;
    assert_eq!(ctx_status, StatusCode::OK);
    let ctx_str = String::from_utf8_lossy(&ctx_bytes);
    assert!(!ctx_str.contains("SECRET_SNIPER_TOKEN"));
    assert!(!ctx_str.contains("TOP_SECRET_GM_DOC_VAULT_404"));
    assert!(!ctx_str.contains("SECRET_DOSSIER_SYNDICATE_KEY_999"));
    assert!(!ctx_str.contains("gm_secret_agenda"));
    assert!(ctx_str.contains("Dr. Terry"));
    assert!(ctx_str.contains("public_npcs"));
    assert!(ctx_str.contains("world_ledger"));

    // Lookup endpoint returns Dr. Terry public summary & operational heat, zero GM secrets
    let (lookup_status, lookup_bytes) = h
        .json_request(
            "GET",
            &format!(
                "/api/player-ai/sessions/{sid}/lookup?user_id=ai-player-kaelen&q=Terry&scope=ALL"
            ),
            Some(&gm_svc_tok),
            None,
        )
        .await;
    assert_eq!(lookup_status, StatusCode::OK);
    let lookup_str = String::from_utf8_lossy(&lookup_bytes);
    assert!(lookup_str.contains("Dr. Terry"));
    assert!(!lookup_str.contains("SECRET_DOSSIER_SYNDICATE_KEY_999"));
    assert!(!lookup_str.contains("TOP_SECRET_GM_DOC_VAULT_404"));

    // Self-token move succeeds (200 OK); moving another entity returns 403 Forbidden
    let (move_status, filtered_map): (StatusCode, GmMapUpdateRequest) = h
        .post_json(
            &format!("/api/player-ai/sessions/{sid}/map/move?user_id=ai-player-kaelen"),
            Some(&gm_svc_tok),
            json!({
                "entity_id": "ai-player-kaelen",
                "to_x": 4,
                "to_y": 3
            }),
        )
        .await;
    assert_eq!(move_status, StatusCode::OK);
    let moved_tok = filtered_map
        .tokens
        .iter()
        .find(|t| t.entity_id == "ai-player-kaelen")
        .unwrap();
    assert_eq!((moved_tok.x, moved_tok.y), (4, 3));
    assert!(
        !filtered_map
            .tokens
            .iter()
            .any(|t| t.entity_id == "gm-ambush-1")
    );

    let (forbidden_status, _) = h
        .json_request(
            "POST",
            &format!("/api/player-ai/sessions/{sid}/map/move?user_id=ai-player-kaelen"),
            Some(&gm_svc_tok),
            Some(json!({
                "entity_id": "gm-ambush-1",
                "to_x": 2,
                "to_y": 2
            })),
        )
        .await;
    assert_eq!(forbidden_status, StatusCode::FORBIDDEN);
}
