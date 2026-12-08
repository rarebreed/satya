//! Embodied Spatial Movement & Strictly Non-GM Public Omnisearch Endpoints for AI Players:
//! - `POST /api/player-ai/sessions/:session_id/map/move`
//! - `POST /api/player-ai/sessions/:session_id/door`
//! - `GET  /api/player-ai/sessions/:session_id/lookup`
//!
//! Enforces strict self-token ownership on map movement and guarantees zero leakage of
//! `GM_ONLY` tokens, GM documents/memories, NPC secret dossiers, or faction secret agendas.

use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use satya_maps::tactical_map_ops::{ensure_vector_map_ready, toggle_door_edge};
use satya_schema::{
    CanvasEventType, EdgeSide, GmMapUpdateRequest, GmOmnisearchResponse, MoveMapTokenRequest,
    PlayerAiDoorRequest, SessionRole, WallEdgeKind,
};
use serde::{Deserialize, Serialize};

use crate::api_auth::{AiServiceAuth, ApiError, CallerIdentity};
use crate::map_handlers::{
    MapCommitContext, TokenMoveRequestContext, commit_and_broadcast_map, execute_token_move,
    filter_map_for_role,
};
use crate::omnisearch::{OmnisearchAccess, run_omnisearch};
use crate::player_ai_api::{PlayerAiContextQuery, default_ai_player_uid};
use crate::state::SignalingAppState;

/// Query parameters for `GET /api/player-ai/sessions/:session_id/lookup`.
#[derive(Debug, Clone, Deserialize)]
pub struct PlayerAiLookupQuery {
    #[serde(default = "default_ai_player_uid")]
    pub user_id: String,
    #[serde(default)]
    pub q: String,
    #[serde(default)]
    pub scope: String,
}

/// Typed response returned by `POST /api/player-ai/sessions/:session_id/door`.
#[derive(Debug, Serialize)]
pub struct PlayerAiDoorToggleResponse {
    pub status: &'static str,
    pub floor_index: i32,
    pub new_kind: WallEdgeKind,
    pub map: GmMapUpdateRequest,
}

/// Moves an AI Player's own character miniature on the active tactical map with continuous wall
/// collision validation and `Player`-filtered broadcasts (`POST /api/player-ai/sessions/:id/map/move`).
///
/// Strictly rejects removing tokens (`remove == true`) or moving another entity's token (`403 Forbidden`).
pub async fn player_ai_move_map_token_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    Query(query): Query<PlayerAiContextQuery>,
    _ai: AiServiceAuth,
    Json(req): Json<MoveMapTokenRequest>,
) -> Result<Json<GmMapUpdateRequest>, ApiError> {
    let sid = session_id.trim();
    let player_uid = query.user_id.trim();

    let (ctx, _) = state
        .auth
        .get_session_gm_context(sid)
        .await
        .ok_or_else(|| ApiError::not_found(format!("Session '{sid}' not found")))?;

    let roster_part = ctx.roster.iter().find(|p| p.user_id == player_uid).cloned();
    let ai_entry_opt = {
        let guard = state.ai_players.read().await;
        guard.get(sid).and_then(|m| m.get(player_uid).cloned())
    };
    let actor = roster_part
        .or_else(|| ai_entry_opt.map(|e| e.participant))
        .ok_or_else(|| {
            ApiError::forbidden(format!(
                "AI Player '{player_uid}' is not enrolled in session '{sid}'"
            ))
        })?;

    let owns_token = req.entity_id == player_uid
        || actor
            .character_id
            .as_deref()
            .is_some_and(|cid| cid == req.entity_id);
    if req.remove || !owns_token {
        return Err(ApiError::forbidden(
            "AI Player may only move its own character miniature",
        ));
    }

    let updated = execute_token_move(
        &state,
        TokenMoveRequestContext {
            session_id: sid,
            ctx: &ctx,
            actor: &actor,
            allow_gm_visibility: false,
            allow_cross_floor_teleport: false,
            response_role: SessionRole::Player,
        },
        req,
    )
    .await?;

    Ok(Json(updated))
}

/// Toggles an unlocked door (`DoorClosed` <-> `DoorOpen`) within `2.0m` (`200cm`) of an AI Player's
/// current token position on the same floor (`POST /api/player-ai/sessions/:session_id/door`).
pub async fn player_ai_session_door_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    _ai: AiServiceAuth,
    Json(req): Json<PlayerAiDoorRequest>,
) -> Result<Json<PlayerAiDoorToggleResponse>, ApiError> {
    let sid = session_id.trim();
    state.ensure_session_ai_players_loaded(sid).await;
    let (ctx, _) = state
        .auth
        .get_session_gm_context(sid)
        .await
        .ok_or_else(|| ApiError::not_found(format!("Session '{sid}' not found")))?;

    let uid = req.user_id.trim();
    let actor = state
        .ai_players
        .read()
        .await
        .get(sid)
        .and_then(|m| m.get(uid))
        .map(|e| e.participant.clone())
        .or_else(|| ctx.roster.iter().find(|p| p.user_id == uid).cloned())
        .ok_or_else(|| {
            ApiError::forbidden(format!(
                "AI Player '{uid}' is not a participant in session '{sid}'"
            ))
        })?;

    let mut map = ctx
        .active_map
        .ok_or_else(|| ApiError::conflict("No active tactical map in this session"))?;
    ensure_vector_map_ready(&mut map);

    let tok = map
        .tokens
        .iter()
        .find(|t| t.entity_id == uid)
        .or_else(|| {
            actor
                .character_id
                .as_deref()
                .and_then(|cid| map.tokens.iter().find(|t| t.entity_id == cid))
        })
        .cloned()
        .ok_or_else(|| {
            ApiError::not_found(format!(
                "Token for '{uid}' is not placed on the tactical map"
            ))
        })?;

    let tok_floor = map.token_floor(&tok.entity_id);
    let (tx_cm, ty_cm) = map.token_pos_cm(&tok);
    let cell_cm = map.cell_size_cm.max(25);
    let (ex_cm, ey_cm) = match req.side {
        EdgeSide::North => (
            (req.cell_x * cell_cm + cell_cm / 2) as f32,
            (req.cell_y * cell_cm) as f32,
        ),
        EdgeSide::West => (
            (req.cell_x * cell_cm) as f32,
            (req.cell_y * cell_cm + cell_cm / 2) as f32,
        ),
    };
    if (ex_cm - tx_cm as f32).hypot(ey_cm - ty_cm as f32) > 200.0 {
        return Err(ApiError::bad_request(
            "Target door edge is farther than 2.0m (200cm) from AI Player token",
        ));
    }

    let toggled_kind = toggle_door_edge(&mut map, tok_floor, req.cell_x, req.cell_y, req.side)
        .map_err(ApiError::bad_request)?;

    commit_and_broadcast_map(
        &state,
        &MapCommitContext {
            session_id: sid,
            session_mode: ctx.session_mode,
            roster: &ctx.roster,
            actor: &actor,
            canvas_event_type: CanvasEventType::MapUpdated,
            include_storage_log: true,
        },
        &map,
    )
    .await?;

    Ok(Json(PlayerAiDoorToggleResponse {
        status: "toggled",
        floor_index: tok_floor,
        new_kind: toggled_kind,
        map: filter_map_for_role(&map, SessionRole::Player),
    }))
}

/// Strictly non-GM omnisearch endpoint for AI Players (`GET /api/player-ai/sessions/:id/lookup`).
///
/// Searches public Satya rules chapters, redacted session/starter NPC summaries, and public
/// faction rumors/Operational Heat. Never reads `GmDocument`, `GmMemory`, or `is_gm = true` lore.
pub async fn player_ai_public_lookup_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    Query(query): Query<PlayerAiLookupQuery>,
    _ai: AiServiceAuth,
) -> Result<Json<GmOmnisearchResponse>, ApiError> {
    let sid = session_id.trim();
    if state.auth.get_session_gm_context(sid).await.is_none() {
        return Err(ApiError::not_found(format!("Session '{sid}' not found")));
    }
    let resp = run_omnisearch(
        &state,
        sid,
        &CallerIdentity::AiService,
        OmnisearchAccess::player(),
        &query.q,
        &query.scope,
    )
    .await?;
    Ok(Json(resp))
}

#[cfg(test)]
mod tests {
    use crate::test_support::TestHarness;
    use axum::http::StatusCode;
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
            crate::CreateSessionParams {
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
        let gm_svc_tok = crate::gm_api::resolve_effective_gm_service_token(&h.state).unwrap();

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
                &format!("/api/player-ai/sessions/{sid}/lookup?user_id=ai-player-kaelen&q=Terry&scope=ALL"),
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
}
