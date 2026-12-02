//! Backend AI Game Master REST endpoints (`/api/sessions/:id/gm-config`, `/api/gm/sessions/:id/*`),
//! Co-Pilot vs. Autonomous trigger filters, and FastAPI LangGraph turn dispatch.

use crate::state::SignalingAppState;
use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
};
use rand::Rng;
use satya_engine::{
    ActionTimeFactorParams, CascadeEventContext, CascadeTaskParams, CombatDomain,
    CombatTechniqueId, ContestedCascadeTaskParams, ContestedTieRule, GmResistanceMode,
    TacticalPoolEnvelope, TacticalPoolParams, TechniqueTriadEvalParams, TechniqueTriadResolution,
    Triad, compute_tactical_pool, evaluate_satya_cascade_task,
    evaluate_satya_contested_cascade_task, evaluate_technique_with_triad,
};
use satya_schema::{
    AiGmOperatingMode, AiGmProviderConfig, AiGmTrajectoryEvent, AiGmTurnTriggerRequest,
    CanvasEventType, ChannelContext, ChatMessageEvent, CombatStance, GmChatRequest,
    GmMapUpdateRequest, GmRollRequest, LogLevel, MechanicEventType, MessageVisibility, Participant,
    ParticipantKind, ServerWsPacket, SessionLogEvent, SessionMode, SessionRole,
    TabletopCanvasEvent, TtrpgMechanicsEvent, UpdateCombatTrackerRequest, WgpuDiceSpec, subjects,
};
use serde_json::json;
use std::sync::Arc;
use uuid::Uuid;

/// Resolves the active internal AI GM / AI Player service token from environment or config.
///
/// Production deployments must configure `SATYA_AI_GM_SERVICE_TOKEN` / `SATYA_GM_SERVICE_TOKEN`
/// or `ai_gm.service_token`. The legacy dev token is accepted only in `#[cfg(test)]` or when
/// `ai_gm.allow_dev_service_token_fallback == Some(true)`.
pub(crate) fn resolve_effective_gm_service_token(state: &SignalingAppState) -> Option<String> {
    for env_key in ["SATYA_AI_GM_SERVICE_TOKEN", "SATYA_GM_SERVICE_TOKEN"] {
        if let Ok(val) = std::env::var(env_key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    let cfg = &state.storage.config().ai_gm;
    let cfg_tok = cfg.service_token.trim();
    if !cfg_tok.is_empty() {
        return Some(cfg_tok.to_string());
    }
    let allow_fallback = cfg.allow_dev_service_token_fallback.unwrap_or(cfg!(test));
    if allow_fallback {
        Some("satya_gm_secret_dev_token".to_string())
    } else {
        None
    }
}

pub(crate) fn verify_gm_service_header(
    state: &SignalingAppState,
    headers: &HeaderMap,
) -> Result<(), (StatusCode, Json<serde_json::Value>)> {
    let Some(expected) = resolve_effective_gm_service_token(state) else {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "AI GM service token is not configured" })),
        ));
    };
    let Some(auth_hdr) = headers.get("Authorization").and_then(|h| h.to_str().ok()) else {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "Missing Authorization header for GM service" })),
        ));
    };
    let clean = auth_hdr.strip_prefix("Bearer ").unwrap_or(auth_hdr).trim();
    if clean.is_empty() || !crate::rate_limit::ct_eq_str(clean, &expected) {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "Invalid AI GM service_token" })),
        ));
    }
    Ok(())
}

async fn authorize_gm_session_caller(
    state: &Arc<SignalingAppState>,
    session_id: &str,
    headers: &HeaderMap,
) -> Result<crate::auth::UserAccount, (StatusCode, &'static str)> {
    let Some(auth_hdr) = headers.get("Authorization").and_then(|h| h.to_str().ok()) else {
        return Err((StatusCode::UNAUTHORIZED, "Missing Authorization header"));
    };
    let Some(user) = state.auth.verify_auth_token(auth_hdr).await else {
        return Err((StatusCode::UNAUTHORIZED, "Invalid or expired auth token"));
    };
    if !crate::npcs::can_caller_orchestrate_ai_session(state, session_id, &user).await {
        return Err((
            StatusCode::FORBIDDEN,
            "Only the session GM or host can configure the AI GM",
        ));
    }
    Ok(user)
}

fn gm_auth_error_response(code: StatusCode, msg: &str) -> axum::response::Response {
    (code, Json(json!({ "error": msg }))).into_response()
}

fn build_ai_gm_internal_url(service_url: &str, path: &str) -> String {
    let base = service_url.trim().trim_end_matches('/');
    let rel = path.trim_start_matches('/');
    if base.starts_with("http://") || base.starts_with("https://") {
        format!("{base}/{rel}")
    } else {
        format!("http://{base}/{rel}")
    }
}

/// Configures or updates ephemeral BYOK AI GM provider credentials at `POST /api/sessions/:session_id/gm-config`.
pub async fn update_session_gm_config_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    headers: HeaderMap,
    Json(mut req): Json<AiGmProviderConfig>,
) -> impl IntoResponse {
    let user = match authorize_gm_session_caller(&state, &session_id, &headers).await {
        Ok(u) => u,
        Err((code, msg)) => return gm_auth_error_response(code, msg),
    };

    if let Some(ref key) = req.api_key
        && !key.trim().is_empty()
    {
        match crate::security::validate_api_key_header_safe(key) {
            Ok(clean) => req.api_key = Some(clean),
            Err(msg) => {
                return (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response();
            }
        }
    }
    if let Some(ref raw_url) = req.base_url
        && !raw_url.trim().is_empty()
    {
        let ai_cfg = &state.storage.config().ai_gm;
        match crate::security::validate_provider_base_url(
            &req.provider,
            raw_url,
            &ai_cfg.ollama_base_url,
            &ai_cfg.allowed_provider_base_urls,
        ) {
            Ok(safe_url) => req.base_url = Some(safe_url),
            Err(msg) => {
                return (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response();
            }
        }
    }

    match state
        .auth
        .configure_session_ai_gm(&session_id, &user.user_id, req)
        .await
    {
        Ok((ai_participant, roster)) => {
            if let Ok(sync_msg) = serde_json::to_string(&ServerWsPacket::RosterSync {
                roster: roster.clone(),
            }) {
                state.broadcast_to_session(&session_id, &sync_msg).await;
            }
            let has_api_key = state
                .auth
                .get_session_gm_context(&session_id)
                .await
                .and_then(|(_, v)| v)
                .and_then(|v| v.api_key)
                .is_some_and(|k| !k.trim().is_empty());
            (
                StatusCode::OK,
                Json(json!({
                    "status": "configured",
                    "session_id": session_id,
                    "has_api_key": has_api_key,
                    "ai_gm_participant": ai_participant,
                })),
            )
                .into_response()
        }
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

/// Verifies the active session's AI GM provider, model, and BYOK/env credentials at zero token cost
/// via `POST /api/sessions/:session_id/gm-config/verify`.
pub async fn verify_session_gm_config_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if let Err((code, msg)) = authorize_gm_session_caller(&state, &session_id, &headers).await {
        return gm_auth_error_response(code, msg);
    }

    let ai_cfg = state.storage.config().ai_gm.clone();
    let vault_opt = state
        .auth
        .get_session_gm_context(&session_id)
        .await
        .and_then(|(_, v)| v);
    let provider = vault_opt
        .as_ref()
        .map(|v| v.provider.clone())
        .unwrap_or_else(|| ai_cfg.default_provider.clone());
    let model_id = vault_opt
        .as_ref()
        .map(|v| v.model_id.clone())
        .unwrap_or_else(|| ai_cfg.reasoning_model.clone());
    let base_url = vault_opt
        .as_ref()
        .and_then(|v| v.base_url.clone())
        .or_else(|| {
            if provider == "ollama" {
                Some(ai_cfg.ollama_base_url.clone())
            } else {
                None
            }
        });
    let ephemeral_key = vault_opt.as_ref().and_then(|v| v.api_key.clone());
    let has_api_key = ephemeral_key
        .as_deref()
        .is_some_and(|k| !k.trim().is_empty());

    let Some(service_token) = resolve_effective_gm_service_token(&state) else {
        return (
            StatusCode::OK,
            Json(json!({
                "ok": false,
                "provider": provider,
                "model_id": model_id,
                "has_api_key": has_api_key,
                "key_source": if has_api_key { "session_byok" } else { "none" },
                "detail": "AI GM service token is not configured (set SATYA_AI_GM_SERVICE_TOKEN for both satya-server and satya_ml.ai_gm.server).",
            })),
        )
            .into_response();
    };

    let endpoint = build_ai_gm_internal_url(&ai_cfg.service_url, "/internal/ai-gm/verify-provider");
    let Ok(client) = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_millis(
            ai_cfg.connect_timeout_ms.max(100),
        ))
        .timeout(std::time::Duration::from_secs(15))
        .build()
    else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "detail": "Failed to build HTTP client" })),
        )
            .into_response();
    };

    let mut req_builder = client
        .post(&endpoint)
        .bearer_auth(service_token.trim())
        .json(&json!({
            "provider": provider,
            "model_id": model_id,
            "base_url": base_url,
        }));
    if let Some(k) = ephemeral_key.as_deref().filter(|s| !s.trim().is_empty()) {
        req_builder = req_builder.header("X-Satya-Provider-Key", k.trim());
    }

    match req_builder.send().await {
        Ok(resp) => match resp.json::<serde_json::Value>().await {
            Ok(mut body) => {
                if let Some(obj) = body.as_object_mut() {
                    obj.insert("has_api_key".to_string(), json!(has_api_key));
                }
                (StatusCode::OK, Json(body)).into_response()
            }
            Err(err) => (
                StatusCode::OK,
                Json(json!({
                    "ok": false,
                    "provider": provider,
                    "model_id": model_id,
                    "has_api_key": has_api_key,
                    "detail": format!("Invalid verification response from AI GM service: {err}"),
                })),
            )
                .into_response(),
        },
        Err(err) => (
            StatusCode::OK,
            Json(json!({
                "ok": false,
                "provider": provider,
                "model_id": model_id,
                "has_api_key": has_api_key,
                "detail": format!("AI GM service at {} is unreachable ({err}). Start `pixi run python -m satya_ml.ai_gm.server --no-manage-ollama`.", ai_cfg.service_url),
            })),
        )
            .into_response(),
    }
}

/// Returns last-turn and cumulative session token/spend metrics at `GET /api/sessions/:session_id/gm-config/usage`.
pub async fn get_session_gm_usage_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if let Err((code, msg)) = authorize_gm_session_caller(&state, &session_id, &headers).await {
        return gm_auth_error_response(code, msg);
    }

    let ai_cfg = &state.storage.config().ai_gm;
    let billing_url = "https://aistudio.google.com/usage";
    let Some(service_token) = resolve_effective_gm_service_token(&state) else {
        return (
            StatusCode::OK,
            Json(json!({
                "ok": false,
                "error": "AI GM service token is not configured (set SATYA_AI_GM_SERVICE_TOKEN).",
                "billing_dashboard_url": billing_url,
            })),
        )
            .into_response();
    };

    let endpoint = build_ai_gm_internal_url(
        &ai_cfg.service_url,
        &format!("/internal/ai-gm/usage/{session_id}"),
    );
    let Ok(client) = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_millis(
            ai_cfg.connect_timeout_ms.max(100),
        ))
        .timeout(std::time::Duration::from_secs(10))
        .build()
    else {
        return (
            StatusCode::OK,
            Json(json!({
                "ok": false,
                "error": "Failed to build HTTP client",
                "billing_dashboard_url": billing_url,
            })),
        )
            .into_response();
    };

    match client
        .get(&endpoint)
        .bearer_auth(service_token.trim())
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => match resp.json::<serde_json::Value>().await {
            Ok(mut body) => {
                if let Some(obj) = body.as_object_mut() {
                    obj.insert("ok".to_string(), json!(true));
                }
                (StatusCode::OK, Json(body)).into_response()
            }
            Err(err) => (
                StatusCode::OK,
                Json(json!({
                    "ok": false,
                    "error": format!("Invalid usage response from AI GM service: {err}"),
                    "billing_dashboard_url": billing_url,
                })),
            )
                .into_response(),
        },
        Ok(resp) => (
            StatusCode::OK,
            Json(json!({
                "ok": false,
                "error": format!("AI GM usage endpoint returned HTTP {}", resp.status()),
                "billing_dashboard_url": billing_url,
            })),
        )
            .into_response(),
        Err(err) => (
            StatusCode::OK,
            Json(json!({
                "ok": false,
                "error": format!("AI GM service at {} is unreachable ({err}).", ai_cfg.service_url),
                "billing_dashboard_url": billing_url,
            })),
        )
            .into_response(),
    }
}

/// Returns active session roster, operating mode, and tactical map state for the AI GM at `GET /api/gm/sessions/:session_id/context`.
pub async fn gm_session_context_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if let Err(err_resp) = verify_gm_service_header(&state, &headers) {
        return err_resp.into_response();
    }
    let Some((ctx, _vault)) = state.auth.get_session_gm_context(&session_id).await else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("Session '{session_id}' not found") })),
        )
            .into_response();
    };
    (StatusCode::OK, Json(ctx)).into_response()
}

/// Emits a public narration or private whisper from the AI GM at `POST /api/gm/sessions/:session_id/chat`.
pub async fn gm_session_chat_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<GmChatRequest>,
) -> impl IntoResponse {
    if let Err(err_resp) = verify_gm_service_header(&state, &headers) {
        return err_resp.into_response();
    }
    let Some((ctx, _vault)) = state.auth.get_session_gm_context(&session_id).await else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("Session '{session_id}' not found") })),
        )
            .into_response();
    };

    let default_cfg = &state.storage.config().ai_gm;
    let mut sender = ctx.ai_gm_participant.unwrap_or_else(|| {
        Participant::ai_gm(
            &session_id,
            &format!(
                "{}/{}",
                default_cfg.default_provider, default_cfg.reasoning_model
            ),
            &default_cfg.persona_id,
        )
    });
    if let Some(speaker) = req
        .speaker_override
        .as_ref()
        .filter(|s| !s.trim().is_empty())
    {
        sender.display_name = speaker.trim().to_string();
    }
    if let Some(mid) = req.model_id.as_ref().filter(|s| !s.trim().is_empty())
        && let Some(info) = sender.ai_agent_info.as_mut()
    {
        info.model_id = mid.trim().to_string();
    }

    let (recipients, delivery_ids) = SignalingAppState::resolve_message_targets(
        &sender,
        req.visibility,
        &req.recipient_user_ids,
        &ctx.roster,
    );

    let Ok(meta) = state.storage.registry().build_metadata(
        state.next_seq(),
        subjects::CHAT_MESSAGE,
        1,
        &session_id,
        ctx.session_mode,
    ) else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "Failed to build EventMetadata" })),
        )
            .into_response();
    };

    let chat_event = ChatMessageEvent {
        metadata: meta,
        message_id: Uuid::now_v7().to_string(),
        sender,
        visibility: req.visibility,
        recipients,
        channel_context: req.channel_context,
        reply_to_message_id: None,
        body: req.body.clone(),
        char_count: req.body.chars().count() as i32,
        word_count: req.body.split_whitespace().count() as i32,
        composition_time_ms: 50,
        is_edited: false,
    };

    let _ = state.storage.log_chat_message(&chat_event).await;
    state
        .auth
        .record_chat_event_to_db(&session_id, &chat_event)
        .await;
    let pkt_str = json!({
        "type": "CHAT_EVENT",
        "event": chat_event
    })
    .to_string();
    state
        .send_to_users(&session_id, &delivery_ids, &pkt_str)
        .await;

    // In Observer / AI-only sessions (no human Players), rally auto-responding AI Players after AI GM narration.
    if req.visibility == MessageVisibility::Public
        && matches!(
            req.channel_context,
            ChannelContext::GmNarration | ChannelContext::InCharacter
        )
        && !req.body.contains("[Party Turn Queue")
        && !req.body.contains("[Action Mode Tick Queue")
        && !ctx
            .roster
            .iter()
            .any(|p| p.participant_kind == ParticipantKind::Human && p.role.is_player_actor())
    {
        state
            .ensure_session_ai_players_loaded(session_id.trim())
            .await;
        let mut auto_entries: Vec<crate::player_ai_api::SessionAiPlayerEntry> = state
            .ai_players
            .read()
            .await
            .get(session_id.trim())
            .map(|m| m.values().filter(|e| e.auto_respond).cloned().collect())
            .unwrap_or_default();
        auto_entries.sort_by(|a, b| a.participant.user_id.cmp(&b.participant.user_id));

        // When Action Mode combat is active, only trigger the AI Player(s) due at the earliest active tick.
        if let Some(tracker) = ctx.combat_tracker.as_ref().filter(|t| t.combat_active) {
            let min_tick = tracker
                .combatants
                .iter()
                .filter(|c| {
                    auto_entries
                        .iter()
                        .any(|e| e.participant.user_id == c.entity_id)
                        || ctx.roster.iter().any(|p| {
                            p.user_id == c.entity_id
                                && p.participant_kind == ParticipantKind::Human
                                && p.role.is_player_actor()
                        })
                })
                .map(|c| c.next_action_tick)
                .min();
            if let Some(due_tick) = min_tick {
                let due_entries: Vec<_> = auto_entries
                    .iter()
                    .filter(|e| {
                        tracker
                            .combatants
                            .iter()
                            .find(|c| c.entity_id == e.participant.user_id)
                            .is_none_or(|c| c.next_action_tick <= due_tick)
                    })
                    .cloned()
                    .collect();
                if !due_entries.is_empty() {
                    auto_entries = due_entries;
                }
            }
        }

        if !auto_entries.is_empty() {
            let configured_rounds = state
                .ai_rally_counters
                .read()
                .await
                .get(session_id.trim())
                .map(|s| s.max_rounds)
                .unwrap_or(auto_entries[0].max_rally_turns);
            if state
                .try_consume_ai_rally_turn(session_id.trim(), configured_rounds)
                .await
            {
                let state_clone = state.clone();
                let sid_clone = session_id.clone();
                let body_clone = req.body.clone();
                tokio::spawn(async move {
                    let prompt = format!(
                        "GM Update / Scene Progression: \"{}\". Respond in character or declare your character's next action.",
                        body_clone
                    );
                    for entry in &auto_entries {
                        crate::player_ai_api::trigger_ai_player_turn(
                            &state_clone,
                            &sid_clone,
                            entry,
                            &prompt,
                            true,
                        )
                        .await;
                    }
                });
            }
        }
    }

    (StatusCode::OK, Json(chat_event)).into_response()
}

/// Evaluates an authoritative Satya d20 check and spawns 3D `wgpu` dice at `POST /api/gm/sessions/:session_id/roll`.
pub async fn gm_session_roll_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<GmRollRequest>,
) -> impl IntoResponse {
    if let Err(err_resp) = verify_gm_service_header(&state, &headers) {
        return err_resp.into_response();
    }
    let Some((ctx, _vault)) = state.auth.get_session_gm_context(&session_id).await else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("Session '{session_id}' not found") })),
        )
            .into_response();
    };

    let default_cfg = &state.storage.config().ai_gm;
    let mut actor = ctx.ai_gm_participant.unwrap_or_else(|| {
        Participant::ai_gm(
            &session_id,
            &format!(
                "{}/{}",
                default_cfg.default_provider, default_cfg.reasoning_model
            ),
            &default_cfg.persona_id,
        )
    });
    if !req.actor_display_name.trim().is_empty() {
        actor.display_name = req.actor_display_name.trim().to_string();
    }
    if let Some(tracker) = ctx.combat_tracker.as_ref() {
        let name_needle = req.actor_display_name.trim();
        if let Some(matched) = tracker.combatants.iter().find(|c| {
            !name_needle.is_empty()
                && (c.display_name.eq_ignore_ascii_case(name_needle) || c.entity_id == name_needle)
        }) {
            actor.user_id = matched.entity_id.clone();
        }
    }

    let target_participants: Vec<Participant> = ctx
        .roster
        .iter()
        .filter(|p| req.target_user_ids.contains(&p.user_id))
        .cloned()
        .collect();

    let n_pairs = req.pool_size.clamp(1, 10);
    let c_val = req.attribute_tn.clamp(1, 20);
    let int_mod = req.internal_mod.unwrap_or(req.fatigue_level).clamp(-2, 10);
    let tool_mod = req.known_tool_mod.clamp(-4, 12);
    let tech_delta_ext = evaluate_roll_combat_action_and_triad(
        req.combat_technique.as_deref(),
        req.tempo_pool,
        req.control_pool,
        req.force_pool,
        req.combat_stance,
        c_val,
        n_pairs,
        req.fatigue_level.max(0),
        req.wound_shock_index,
    )
    .map(|(res, _)| res.technique_delta_ext)
    .unwrap_or(0);
    let ext_mod = (req.difficulty_rating + tech_delta_ext).clamp(-10, 16);
    let parsed_tie_rule = match req.tie_rule.as_deref() {
        Some("strict_signed_margin") => ContestedTieRule::StrictSignedMargin,
        Some("active_player_wins_ties") => ContestedTieRule::ActivePlayerWinsTies,
        _ => ContestedTieRule::HybridSignedMargin,
    };
    let is_uncontested = matches!(
        req.gm_resistance_mode.as_deref(),
        Some("uncontested" | "none")
    );
    let mut contested_params = ContestedCascadeTaskParams::new_tiered_environment(
        n_pairs,
        c_val,
        int_mod,
        tool_mod,
        ext_mod,
        parsed_tie_rule,
    );
    if matches!(req.gm_resistance_mode.as_deref(), Some("full_cascade")) {
        contested_params.gm_mode = GmResistanceMode::FullCascade;
    }
    if let Some(d_over) = req.delta_over {
        contested_params.player.delta_over = d_over.clamp(2, 12);
    }
    if let Some(mode_str) = req.carry_mode.as_deref()
        && let Ok(parsed_mode) = mode_str.parse::<satya_engine::CarryMode>()
    {
        contested_params.player.carry_mode = parsed_mode;
    }
    if let Some(botch_str) = req.botch_rule.as_deref()
        && let Ok(parsed_botch) = botch_str.parse::<satya_engine::BotchRule>()
    {
        contested_params.player.botch_rule = parsed_botch;
    }

    let (rolled_pairs, gm_pairs, physics_seed) = {
        let mut rng = rand::thread_rng();
        let pairs: Vec<(i32, i32)> = (0..n_pairs)
            .map(|_| (rng.gen_range(1..=20), rng.gen_range(1..=20)))
            .collect();
        let gm = vec![(rng.gen_range(1..=20), rng.gen_range(1..=20))];
        let seed: i64 = rng.r#gen::<i64>().abs();
        (pairs, gm, seed)
    };

    let Ok(meta) = state.storage.registry().build_metadata(
        state.next_seq(),
        subjects::TTRPG_MECHANICS,
        1,
        &session_id,
        ctx.session_mode,
    ) else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "Failed to build EventMetadata" })),
        )
            .into_response();
    };

    let (mut mech_ev, base_note) = if is_uncontested {
        let mut params = CascadeTaskParams::new_k20(n_pairs, c_val, int_mod, tool_mod + ext_mod);
        params.carry_mode = contested_params.player.carry_mode;
        params.botch_rule = contested_params.player.botch_rule;
        params.delta_over = contested_params.player.delta_over;
        let (ev, outcome) = evaluate_satya_cascade_task(
            CascadeEventContext {
                metadata: meta,
                actor: actor.clone(),
                target_participants,
                skill_name: req.skill_name.clone(),
                combat_stance: req.combat_stance,
                fatigue_level: req.fatigue_level.max(0),
                wound_shock_index: req.wound_shock_index,
            },
            &params,
            &rolled_pairs,
        );
        let note = format!(
            "cascade(mode={}, botch={}, tn_eff={}, signed_margin={:+}, {:?})",
            params.carry_mode,
            params.botch_rule,
            params.tn_eff(),
            outcome.signed_margin,
            outcome.outcome_kind
        );
        (ev, note)
    } else {
        let (ev, outcome) = evaluate_satya_contested_cascade_task(
            CascadeEventContext {
                metadata: meta,
                actor: actor.clone(),
                target_participants,
                skill_name: req.skill_name.clone(),
                combat_stance: req.combat_stance,
                fatigue_level: req.fatigue_level.max(0),
                wound_shock_index: req.wound_shock_index,
            },
            &contested_params,
            &rolled_pairs,
            &gm_pairs,
        );
        let note = format!(
            "contested(kind={}, tn_p={}, tn_gm={}, s_p={}, s_gm={}, net_margin={:+}) | cascade(mode={}, botch={}, tn_eff={}, signed_margin={:+})",
            outcome.contested_kind,
            contested_params.player.tn_eff(),
            contested_params.gm.tn_eff(),
            outcome.player_outcome.total_successes,
            outcome.gm_outcome.total_successes,
            outcome.net_signed_margin,
            contested_params.player.carry_mode,
            contested_params.player.botch_rule,
            contested_params.player.tn_eff(),
            outcome.player_outcome.signed_margin
        );
        (ev, note)
    };
    mech_ev.mechanic_type = MechanicEventType::AiGmDecision;
    mech_ev.notes = match req
        .notes
        .as_ref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        Some(user_note) => Some(format!("{base_note} | {user_note}")),
        None => Some(base_note),
    };

    apply_combat_action_to_mechanics_and_tracker(
        &state,
        &session_id,
        &actor,
        req.combat_technique.as_deref(),
        req.tempo_pool,
        req.control_pool,
        req.force_pool,
        req.combat_stance,
        c_val,
        n_pairs,
        req.fatigue_level.max(0),
        req.wound_shock_index,
        &mut mech_ev,
    )
    .await;

    let _ = state.storage.log_ttrpg_mechanics(&mech_ev).await;
    state
        .auth
        .record_mechanics_event_to_db(&session_id, &mech_ev)
        .await;

    let is_gm_only = req.visibility == Some(MessageVisibility::GmOnly)
        || ctx.active_map.as_ref().is_some_and(|map| {
            map.tokens
                .iter()
                .any(|t| t.entity_id == actor.user_id && t.visibility == MessageVisibility::GmOnly)
        });
    let roll_vis = if is_gm_only {
        MessageVisibility::GmOnly
    } else {
        MessageVisibility::Public
    };

    // Also emit Topic 7 (`tabletop-canvas`) WgpuDiceSpawned event & broadcast 3D dice seed
    let dice_spec = WgpuDiceSpec {
        dice_notation: format!("{n_pairs}x2d20"),
        physics_seed,
        outcomes: mech_ev.dice_rolled_d20.clone(),
        visibility: roll_vis,
    };
    if let Ok(canvas_meta) = state.storage.registry().build_metadata(
        state.next_seq(),
        subjects::TABLETOP_CANVAS,
        1,
        &session_id,
        ctx.session_mode,
    ) {
        let canvas_ev = TabletopCanvasEvent {
            metadata: canvas_meta,
            canvas_event_type: CanvasEventType::WgpuDiceSpawned,
            actor: actor.clone(),
            map_id: ctx.active_map.as_ref().map(|m| m.map_id.clone()),
            map_title: ctx.active_map.as_ref().map(|m| m.title.clone()),
            image_url: ctx.active_map.as_ref().map(|m| m.image_url.clone()),
            grid_width: ctx.active_map.as_ref().map(|m| m.grid_width),
            grid_height: ctx.active_map.as_ref().map(|m| m.grid_height),
            token_placements: Vec::new(),
            wgpu_dice_roll: Some(dice_spec.clone()),
            terrain_notes: req.notes,
        };
        let _ = state.storage.log_tabletop_canvas(&canvas_ev).await;
    }

    let gm_recipient_ids: Vec<String> = ctx
        .roster
        .iter()
        .filter(|p| p.role.is_gm_or_co_gm())
        .map(|p| p.user_id.clone())
        .collect();

    if let Ok(wgpu_pkt) = serde_json::to_string(&ServerWsPacket::WgpuDiceRoll {
        actor,
        spec: dice_spec,
    }) {
        if is_gm_only {
            state
                .send_to_users(&session_id, &gm_recipient_ids, &wgpu_pkt)
                .await;
        } else {
            state.broadcast_to_session(&session_id, &wgpu_pkt).await;
        }
    }

    let pkt_str = json!({
        "type": "TTRPG_MECHANICS_EVENT",
        "event": mech_ev
    })
    .to_string();
    if is_gm_only {
        state
            .send_to_users(&session_id, &gm_recipient_ids, &pkt_str)
            .await;
    } else {
        state.broadcast_to_session(&session_id, &pkt_str).await;
    }

    (StatusCode::OK, Json(mech_ev)).into_response()
}

/// Updates the active tactical map and token coordinates at `POST /api/gm/sessions/:session_id/map`.
pub async fn gm_session_map_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    headers: HeaderMap,
    Json(mut req): Json<GmMapUpdateRequest>,
) -> impl IntoResponse {
    if let Err(err_resp) = verify_gm_service_header(&state, &headers) {
        return err_resp.into_response();
    }
    let Some((ctx, _vault)) = state.auth.get_session_gm_context(&session_id).await else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("Session '{session_id}' not found") })),
        )
            .into_response();
    };

    if req.cell_size_cm <= 0 {
        req.cell_size_cm = 100;
    }
    if let Err(msg) = crate::map_vault::sanitize_and_validate_map(&mut req) {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response();
    }
    if !req.tiles.is_empty() {
        satya_maps::tactical_map_geom::migrate_legacy_tiles_to_vector(
            &req.tiles,
            req.grid_width.max(1),
            req.grid_height.max(1),
            &mut req.wall_edges,
            &mut req.props,
        );
        req.tiles.clear();
    } else if req.wall_edges.is_empty()
        && req.props.is_empty()
        && req.grid_width >= 4
        && req.grid_height >= 4
    {
        let preset = req
            .theme_preset
            .as_deref()
            .or(Some(req.title.as_str()))
            .and_then(satya_maps::tactical_map::SectorPreset::from_code_str)
            .unwrap_or_default();
        let sec = satya_maps::tactical_map::generate_procedural_sector(
            preset,
            req.grid_width,
            req.grid_height,
            req.seed.unwrap_or(42),
        );
        req.wall_edges = sec.wall_edges;
        req.props = sec.props;
        req.surfaces = sec.surfaces;
        req.floors = sec.floors;
        req.active_floor = sec.active_floor;
    }
    req.sync_active_floor_snapshot();

    // H10: Sync updated token grid coordinates back into session.combat_tracker before persisting map.
    {
        let mut sessions_guard = state.auth.sessions.write().await;
        if let Some(session) = sessions_guard.get_mut(session_id.trim()) {
            let mut changed = false;
            for c in &mut session.combat_tracker.combatants {
                if let Some(tok) = req
                    .tokens
                    .iter()
                    .find(|t| t.entity_id == c.entity_id || t.label == c.display_name)
                    && (c.grid_x != Some(tok.x) || c.grid_y != Some(tok.y))
                {
                    c.grid_x = Some(tok.x);
                    c.grid_y = Some(tok.y);
                    changed = true;
                }
            }
            if changed {
                session.combat_tracker.updated_at_us = chrono::Utc::now().timestamp_micros();
                let ct_clone = session.combat_tracker.clone();
                drop(sessions_guard);
                state
                    .auth
                    .persist_combat_tracker_to_db(session_id.trim(), &ct_clone)
                    .await;
            }
        }
    }

    let _ = state
        .auth
        .set_session_active_map(&session_id, req.clone())
        .await;

    let default_cfg = &state.storage.config().ai_gm;
    let actor = ctx.ai_gm_participant.unwrap_or_else(|| {
        Participant::ai_gm(
            &session_id,
            &format!(
                "{}/{}",
                default_cfg.default_provider, default_cfg.reasoning_model
            ),
            &default_cfg.persona_id,
        )
    });

    let Ok(canvas_meta) = state.storage.registry().build_metadata(
        state.next_seq(),
        subjects::TABLETOP_CANVAS,
        1,
        &session_id,
        ctx.session_mode,
    ) else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "Failed to build EventMetadata" })),
        )
            .into_response();
    };

    let canvas_ev = TabletopCanvasEvent {
        metadata: canvas_meta,
        canvas_event_type: if ctx.active_map.is_some() {
            CanvasEventType::MapUpdated
        } else {
            CanvasEventType::MapGenerated
        },
        actor,
        map_id: Some(req.map_id.clone()),
        map_title: Some(req.title.clone()),
        image_url: Some(req.image_url.clone()),
        grid_width: Some(req.grid_width),
        grid_height: Some(req.grid_height),
        token_placements: req.tokens.clone(),
        wgpu_dice_roll: None,
        terrain_notes: req.notes.clone(),
    };
    let _ = state.storage.log_tabletop_canvas(&canvas_ev).await;

    crate::map_handlers::broadcast_role_filtered_map(&state, &session_id, &ctx.roster, &req).await;

    (StatusCode::OK, Json(canvas_ev)).into_response()
}

pub use satya_schema::{GmSessionLogEntry, GmTrajectoryReportRequest};

/// Persists a completed LangGraph AI GM turn trajectory to `ai-gm-trajectories` at `POST /api/gm/sessions/:session_id/trajectory`.
pub async fn gm_session_trajectory_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<GmTrajectoryReportRequest>,
) -> impl IntoResponse {
    if let Err(err_resp) = verify_gm_service_header(&state, &headers) {
        return err_resp.into_response();
    }
    let Some((ctx, _vault)) = state.auth.get_session_gm_context(&session_id).await else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("Session '{session_id}' not found") })),
        )
            .into_response();
    };

    let default_cfg = &state.storage.config().ai_gm;
    let ai_participant = ctx.ai_gm_participant.unwrap_or_else(|| {
        Participant::ai_gm(
            &session_id,
            &format!("{}/{}", req.llm_provider, req.reasoning_model_id),
            &default_cfg.persona_id,
        )
    });

    let Ok(meta) = state.storage.registry().build_metadata(
        state.next_seq(),
        subjects::AI_GM_TRAJECTORY,
        1,
        &session_id,
        ctx.session_mode,
    ) else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "Failed to build EventMetadata" })),
        )
            .into_response();
    };

    let trigger_actor = req.trigger_actor.clone();
    let trace_id = req.trace_id.clone();
    let turn_logs = req.turn_logs;

    let traj_ev = AiGmTrajectoryEvent {
        metadata: meta,
        turn_id: req.turn_id,
        trace_id: req.trace_id,
        operating_mode: req.operating_mode,
        ai_participant,
        trigger_actor: req.trigger_actor,
        trigger_event_id: req.trigger_event_id,
        trigger_summary: req.trigger_summary,
        llm_provider: req.llm_provider,
        reasoning_model_id: req.reasoning_model_id,
        vision_model_id: req.vision_model_id,
        ruleset_engine_id: req.ruleset_engine_id,
        tool_invocations: req.tool_invocations,
        rag_sources_used: req.rag_sources_used,
        emitted_event_ids: req.emitted_event_ids,
        prompt_tokens: req.prompt_tokens,
        completion_tokens: req.completion_tokens,
        cached_tokens: req.cached_tokens,
        total_turn_latency_ms: req.total_turn_latency_ms,
        turn_status: req.turn_status,
    };

    let _ = state.storage.log_ai_gm_trajectory(&traj_ev).await;

    // Persist bounded turn-scoped log lines into Topic 9 (`system-logs`)
    for entry in turn_logs.into_iter().take(64) {
        if let Ok(log_meta) = state.storage.registry().build_metadata(
            state.next_seq(),
            subjects::SESSION_LOG,
            1,
            &session_id,
            ctx.session_mode,
        ) {
            let log_ev = SessionLogEvent {
                metadata: log_meta,
                log_id: Uuid::now_v7().to_string(),
                level: entry.level,
                service_name: "satya-ml-ai-gm".to_string(),
                actor: Some(trigger_actor.clone()),
                trace_id: Some(trace_id.clone()),
                span_id: entry.span_id,
                parent_span_id: entry.parent_span_id,
                lineage_id: entry.lineage_id,
                parent_lineage_ids: entry.parent_lineage_ids,
                log_line: entry.log_line,
            };
            let _ = state.storage.log_session_log(&log_ev).await;
        }
    }

    (StatusCode::OK, Json(traj_ev)).into_response()
}

/// Evaluates a combat technique and Tactical Triad (`Tempo` / `Control` / `Force`) allocation
/// when a roll specifies a `combat_technique`, `tempo_pool` / `control_pool` / `force_pool`, or `combat_stance`.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_roll_combat_action_and_triad(
    combat_technique: Option<&str>,
    tempo_pool: Option<i32>,
    control_pool: Option<i32>,
    force_pool: Option<i32>,
    combat_stance: Option<CombatStance>,
    skill_c: i32,
    skill_n: usize,
    fatigue_level: i32,
    wound_shock_index: f32,
) -> Option<(TechniqueTriadResolution, TacticalPoolEnvelope)> {
    let raw_tech = combat_technique.map(str::trim).filter(|s| {
        !s.is_empty() && !s.eq_ignore_ascii_case("non_combat") && !s.eq_ignore_ascii_case("none")
    });
    let has_triad = tempo_pool.is_some() || control_pool.is_some() || force_pool.is_some();
    if raw_tech.is_none() && !has_triad && combat_stance.is_none() {
        return None;
    }

    let tech_id = raw_tech
        .and_then(CombatTechniqueId::from_code_str)
        .unwrap_or(match combat_stance {
            Some(CombatStance::Power) => CombatTechniqueId::Swing,
            Some(CombatStance::Maneuver) => CombatTechniqueId::Probe,
            Some(CombatStance::Stability) => CombatTechniqueId::Parry,
            Some(CombatStance::RangedAimed) => CombatTechniqueId::DeliberateAimedShot,
            Some(CombatStance::RangedSnap) => CombatTechniqueId::SnapShot,
            None => CombatTechniqueId::Punch,
        });
    let spec = tech_id.spec();
    let domain = if spec.allowed_ranged && !spec.allowed_unarmed {
        CombatDomain::Ranged
    } else if spec.allowed_armed_melee && !spec.allowed_unarmed {
        CombatDomain::ArmedMelee
    } else {
        CombatDomain::UnarmedMartialArts
    };

    let mut pool_params = TacticalPoolParams {
        skill_c: skill_c.clamp(1, 20),
        skill_n: skill_n.clamp(1, 10),
        is_ranged: domain == CombatDomain::Ranged,
        fatigue_level: fatigue_level.max(0),
        wound_shock_index: wound_shock_index.round() as i32,
        ..Default::default()
    };
    pool_params.chars.spd = skill_c.clamp(6, 18);
    pool_params.chars.for_stat = skill_c.clamp(6, 18);
    pool_params.chars.dex = skill_c.clamp(6, 18);
    pool_params.chars.ins = skill_c.clamp(6, 18);
    pool_params.chars.foc = skill_c.clamp(6, 18);
    let envelope = compute_tactical_pool(&pool_params);

    let b = envelope.neutral_baseline_b;
    let mut t = tempo_pool.unwrap_or(b).clamp(0, envelope.tempo_cap);
    let mut c = control_pool.unwrap_or(b).clamp(0, envelope.control_cap);
    let mut f = force_pool.unwrap_or(b).clamp(0, envelope.force_cap);
    if !has_triad {
        while t + c + f > envelope.p_eff && (t > 0 || c > 0 || f > 0) {
            if f >= c && f >= t && f > 0 {
                f -= 1;
            } else if c >= t && c > 0 {
                c -= 1;
            } else if t > 0 {
                t -= 1;
            }
        }
    }

    let eval_params = TechniqueTriadEvalParams {
        technique: tech_id,
        domain,
        envelope: envelope.clone(),
        alloc: Triad::new(t, c, f),
        skill_level_n: skill_n.clamp(1, 10),
        time_factor_params: ActionTimeFactorParams {
            fatigue_level: fatigue_level.max(0),
            wound_shock_index: f64::from(wound_shock_index.max(0.0)),
            ..Default::default()
        },
        weapon_recoil_r: if domain == CombatDomain::Ranged { 4 } else { 0 },
        ..Default::default()
    };
    let res = evaluate_technique_with_triad(&eval_params);
    Some((res, envelope))
}

/// Applies a resolved [`TechniqueTriadResolution`] to a [`TtrpgMechanicsEvent`], activates/advances
/// the session's Action Mode [`CombatTrackerState`], and synchronizes the Tactical Map stub.
#[allow(clippy::too_many_arguments)]
pub async fn apply_combat_action_to_mechanics_and_tracker(
    state: &Arc<SignalingAppState>,
    session_id: &str,
    actor: &Participant,
    combat_technique: Option<&str>,
    tempo_pool: Option<i32>,
    control_pool: Option<i32>,
    force_pool: Option<i32>,
    combat_stance: Option<CombatStance>,
    skill_c: i32,
    skill_n: usize,
    fatigue_level: i32,
    wound_shock_index: f32,
    mech_ev: &mut TtrpgMechanicsEvent,
) {
    let Some((res, env)) = evaluate_roll_combat_action_and_triad(
        combat_technique,
        tempo_pool,
        control_pool,
        force_pool,
        combat_stance,
        skill_c,
        skill_n,
        fatigue_level,
        wound_shock_index,
    ) else {
        return;
    };

    if mech_ev.mechanic_type == MechanicEventType::TaskResolution {
        mech_ev.mechanic_type = MechanicEventType::CombatAction;
    }
    mech_ev.action_time_cost = Some(res.action_cost.base_total_tc);
    mech_ev.action_count_cost = Some(res.effective_tc);

    let cur_tick = state
        .auth
        .get_session_combat_tracker(session_id)
        .await
        .map(|t| t.tick.max(1))
        .unwrap_or(1);
    let next_tick = cur_tick + (res.effective_tc.max(1) as u32);
    let stance_label = format!(
        "{} (T{}/C{}/F{})",
        res.technique.as_str().to_uppercase(),
        res.alloc.tempo,
        res.alloc.control,
        res.alloc.force
    );

    if let Ok(_tracker) = state
        .auth
        .update_session_combat_tracker(
            session_id,
            UpdateCombatTrackerRequest {
                tick_delta: None,
                combat_active: Some(true),
                entity_id: Some(actor.user_id.clone()),
                active_stance: Some(stance_label),
                next_action_tick: Some(next_tick),
                fatigue_level: Some(fatigue_level.max(0)),
                wound_shock: Some(wound_shock_index.round() as i32),
                grid_x: None,
                grid_y: None,
                zone_label: None,
            },
        )
        .await
        && let Some((ctx, _)) = state.auth.get_session_gm_context(session_id).await
        && let Some(map) = ctx.active_map
    {
        crate::map_handlers::broadcast_role_filtered_map(state, session_id, &ctx.roster, &map)
            .await;
    }

    let triad_note = format!(
        "combat_action(tech={}, cat={}, triad=T:{}/C:{}/F:{} [P_eff={}/P_base={}, B={}], tc={}->{}_ticks, next_tick={}, guard={}, root={:.1}, impact={:.1}, tech_delta_ext={:+}, exertion=+{})",
        res.technique.as_str(),
        res.category.as_str(),
        res.alloc.tempo,
        res.alloc.control,
        res.alloc.force,
        env.p_eff,
        env.p_base,
        env.neutral_baseline_b,
        res.action_cost.base_total_tc,
        res.effective_tc,
        next_tick,
        res.effective_guard,
        res.effective_root,
        res.strike_impact,
        res.technique_delta_ext,
        res.exertion_marks_gained
    );
    mech_ev.notes = match mech_ev.notes.take() {
        Some(existing) if !existing.is_empty() => Some(format!("{existing} | {triad_note}")),
        _ => Some(triad_note),
    };
}

/// Evaluates whether a human chat message should trigger the AI GM according to the session's
/// operating topology (`TTRPG_GM_AI` Co-Pilot vs. `TTRPG_AI_GM` Autonomous):
/// - **Co-Pilot (`TTRPG_GM_AI`, human `SessionRole::Gm` present)**: Only triggers when directly addressed
///   (`@satya_ai_gm` / `@ai_gm`) or when a `GM_ONLY` or `PRIVATE` message targets the AI GM.
/// - **Autonomous (`TTRPG_AI_GM`, no human `SessionRole::Gm`)**: Triggers on all `IN_CHARACTER` and
///   `OUT_OF_CHARACTER` messages, `GM_ONLY` whispers, `PRIVATE` messages targeting the AI GM, or messages mentioning `gm`.
pub fn should_trigger_ai_gm_for_chat(
    roster: &[Participant],
    ai_gm: &Participant,
    visibility: MessageVisibility,
    recipient_user_ids: &[String],
    channel_context: ChannelContext,
    body: &str,
) -> bool {
    let has_human_gm = roster
        .iter()
        .any(|p| p.participant_kind == ParticipantKind::Human && p.role == SessionRole::Gm);
    let lower = body.to_lowercase();
    let targets_ai_privately =
        visibility == MessageVisibility::Private && recipient_user_ids.contains(&ai_gm.user_id);
    let directly_mentions_ai = lower.contains("@satya_ai_gm") || lower.contains("@ai_gm");

    if has_human_gm {
        // Co-Pilot Mode (`TTRPG_GM_AI`): do not interrupt public player chat unless explicitly addressed
        visibility == MessageVisibility::GmOnly || targets_ai_privately || directly_mentions_ai
    } else {
        // Autonomous Solo AI GM Mode (`TTRPG_AI_GM`): reply to both IN_CHARACTER actions and OUT_OF_CHARACTER rules/table questions
        visibility == MessageVisibility::GmOnly
            || targets_ai_privately
            || channel_context == ChannelContext::InCharacter
            || channel_context == ChannelContext::OutOfCharacter
            || lower.contains("gm")
    }
}

/// Evaluates whether a `RollTtrpgTask` event should automatically trigger an AI GM narration turn.
/// In `TTRPG_AI_GM` (Autonomous mode, no human GM), the AI GM adjudicates every roll automatically;
/// in `TTRPG_GM_AI` (Co-Pilot mode, human GM present), the human GM adjudicates public player rolls.
pub fn should_trigger_ai_gm_for_roll(roster: &[Participant]) -> bool {
    !roster
        .iter()
        .any(|p| p.participant_kind == ParticipantKind::Human && p.role == SessionRole::Gm)
}

/// Dispatches an [`AiGmTurnTriggerRequest`] over HTTP/1.1 to the Python FastAPI LangGraph service
/// at `{service_url}/internal/ai-gm/events` using default timeout settings (`3000` ms connect, `180` s response),
/// passing the ephemeral BYOK key in `X-Satya-Provider-Key` if present.
pub async fn post_ai_gm_event_to_fastapi(
    service_url: &str,
    service_token: &str,
    ephemeral_api_key: Option<&str>,
    payload: &AiGmTurnTriggerRequest,
) -> anyhow::Result<()> {
    post_ai_gm_event_to_fastapi_with_timeouts(
        service_url,
        service_token,
        ephemeral_api_key,
        payload,
        3_000,
        180,
    )
    .await
}

/// Dispatches an [`AiGmTurnTriggerRequest`] over HTTP/1.1 to the Python FastAPI LangGraph service
/// at `{service_url}/internal/ai-gm/events` with configurable TCP connection (`connect_timeout_ms`)
/// and response read (`request_timeout_secs`) timeouts.
///
/// Either timeout can also be overridden at runtime via the `SATYA_AI_GM_CONNECT_TIMEOUT_MS`
/// and `SATYA_AI_GM_REQUEST_TIMEOUT_SECS` environment variables.
pub async fn post_ai_gm_event_to_fastapi_with_timeouts(
    service_url: &str,
    service_token: &str,
    ephemeral_api_key: Option<&str>,
    payload: &AiGmTurnTriggerRequest,
    connect_timeout_ms: u64,
    request_timeout_secs: u64,
) -> anyhow::Result<()> {
    let effective_connect_ms = std::env::var("SATYA_AI_GM_CONNECT_TIMEOUT_MS")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(connect_timeout_ms)
        .max(100);
    let effective_request_secs = std::env::var("SATYA_AI_GM_REQUEST_TIMEOUT_SECS")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(request_timeout_secs)
        .max(1);

    let endpoint = build_ai_gm_internal_url(service_url, "/internal/ai-gm/events");

    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_millis(effective_connect_ms))
        .timeout(std::time::Duration::from_secs(effective_request_secs))
        .build()?;

    let mut req_builder = client
        .post(&endpoint)
        .bearer_auth(service_token.trim())
        .json(payload);
    if let Some(k) = ephemeral_api_key.filter(|s| !s.trim().is_empty()) {
        req_builder = req_builder.header("X-Satya-Provider-Key", k.trim());
    }
    if let (Some(tid), Some(psid)) = (
        payload.trace_id.as_deref().filter(|s| !s.is_empty()),
        payload.parent_span_id.as_deref().filter(|s| !s.is_empty()),
    ) {
        req_builder = req_builder.header("traceparent", format!("00-{tid}-{psid}-01"));
    }
    if let Some(lid) = payload
        .lineage_id
        .as_deref()
        .or(Some(payload.trigger_event_id.as_str()))
        .filter(|s| !s.is_empty())
    {
        req_builder = req_builder.header("X-Satya-Lineage-Id", lid);
    }

    let resp = req_builder.send().await.map_err(|err| {
        if err.is_timeout() {
            anyhow::anyhow!(
                "Timed out after {effective_request_secs}s awaiting response from AI GM service at {endpoint}"
            )
        } else {
            anyhow::anyhow!("Connection to AI GM service at {endpoint} failed: {err}")
        }
    })?;

    if !resp.status().is_success() {
        anyhow::bail!(
            "AI GM service at {endpoint} returned non-2xx response: {}",
            resp.status()
        );
    }

    Ok(())
}

/// Triggers an AI Game Master turn for `session_id`:
/// 1. Attempts to dispatch the turn to the Python FastAPI LangGraph service (`POST /internal/ai-gm/events`).
/// 2. If the FastAPI service is offline:
///    - When `ai_gm.fail_fast_when_offline == true` (end-to-end runtime configuration in `config/ai.toml`),
///      logs an error to `system-logs` (`SessionLogEvent`) and emits a fail-fast `SYSTEM_NOTICE` error to the session.
///    - When `ai_gm.fail_fast_when_offline == false` (`StorageConfig::default()` used in unit/integration tests),
///      executes the deterministic in-process reply so tests run deterministically without an external daemon.
#[allow(clippy::too_many_arguments)]
pub async fn trigger_ai_gm_chat_reply(
    state: &Arc<SignalingAppState>,
    session_id: &str,
    session_mode: SessionMode,
    ai_gm: &Participant,
    triggering_player: &Participant,
    trigger_event_id: &str,
    trigger_kind: &str,
    visibility: MessageVisibility,
    channel_context: Option<ChannelContext>,
    context_text: &str,
    roster: &[Participant],
) {
    let ai_cfg = state.storage.config().ai_gm.clone();
    if !ai_cfg.enabled {
        return;
    }

    let (ctx_opt, vault_opt) = match state.auth.get_session_gm_context(session_id).await {
        Some((c, v)) => (Some(c), v),
        None => (None, None),
    };

    let operating_mode = ctx_opt
        .as_ref()
        .map(|c| c.operating_mode)
        .unwrap_or_else(|| {
            if roster
                .iter()
                .any(|p| p.participant_kind == ParticipantKind::Human && p.role == SessionRole::Gm)
            {
                AiGmOperatingMode::CoPilot
            } else if roster.iter().any(|p| {
                p.participant_kind == ParticipantKind::Human && p.role == SessionRole::SoloGm
            }) {
                AiGmOperatingMode::SoloCoGm
            } else {
                AiGmOperatingMode::Autonomous
            }
        });
    let human_gm_user_id = ctx_opt
        .as_ref()
        .and_then(|c| c.human_gm_user_id.clone())
        .or_else(|| {
            roster
                .iter()
                .find(|p| {
                    p.participant_kind == ParticipantKind::Human
                        && matches!(p.role, SessionRole::Gm | SessionRole::SoloGm)
                })
                .map(|p| p.user_id.clone())
        });

    let provider = vault_opt
        .as_ref()
        .map(|v| v.provider.clone())
        .unwrap_or_else(|| ai_cfg.default_provider.clone());
    let model_id = vault_opt
        .as_ref()
        .map(|v| v.model_id.clone())
        .unwrap_or_else(|| ai_cfg.reasoning_model.clone());
    let vision_model_id = vault_opt
        .as_ref()
        .and_then(|v| v.vision_model_id.clone())
        .or_else(|| {
            if provider == ai_cfg.default_provider {
                Some(ai_cfg.vision_model.clone())
            } else {
                Some(model_id.clone())
            }
        });
    let temperature = vault_opt
        .as_ref()
        .map(|v| v.temperature)
        .unwrap_or(ai_cfg.temperature);
    let persona_id = vault_opt
        .as_ref()
        .map(|v| v.persona_id.clone())
        .unwrap_or_else(|| ai_cfg.persona_id.clone());
    let base_url = vault_opt
        .as_ref()
        .and_then(|v| v.base_url.clone())
        .or_else(|| {
            if provider == "ollama" {
                Some(ai_cfg.ollama_base_url.clone())
            } else {
                None
            }
        });
    let ephemeral_key = vault_opt.as_ref().and_then(|v| v.api_key.clone());
    let trace_id = Uuid::now_v7().simple().to_string();
    let root_span_id = Uuid::now_v7().simple().to_string()[..16].to_string();

    let trigger_payload = AiGmTurnTriggerRequest {
        session_id: session_id.to_string(),
        session_mode,
        operating_mode,
        human_gm_user_id: human_gm_user_id.clone(),
        trigger_event_id: trigger_event_id.to_string(),
        trigger_kind: trigger_kind.to_string(),
        trigger_actor: triggering_player.clone(),
        visibility,
        channel_context,
        context_text: context_text.to_string(),
        roster: roster.to_vec(),
        provider,
        model_id,
        vision_model_id,
        temperature,
        persona_id,
        base_url,
        trace_id: Some(trace_id.clone()),
        parent_span_id: Some(root_span_id.clone()),
        lineage_id: Some(trigger_event_id.to_string()),
    };

    let service_token = resolve_effective_gm_service_token(state).unwrap_or_default();
    let dispatch_res = if service_token.is_empty() {
        Err(anyhow::anyhow!("AI GM service token is not configured"))
    } else {
        post_ai_gm_event_to_fastapi_with_timeouts(
            &ai_cfg.service_url,
            &service_token,
            ephemeral_key.as_deref(),
            &trigger_payload,
            ai_cfg.connect_timeout_ms,
            ai_cfg.request_timeout_secs,
        )
        .await
    };
    match dispatch_res {
        Ok(()) => return,
        Err(err) => {
            if ai_cfg.fail_fast_when_offline {
                let err_str = err.to_string();
                let is_response_timeout =
                    err_str.contains("Timed out") && err_str.contains("awaiting response");
                let err_msg = if is_response_timeout {
                    format!(
                        "[AI GM Turn Timeout] FastAPI AI GM service at {} is still generating a response ({err}). Increase `ai_gm.request_timeout_secs` in `config/ai.toml` (or set `SATYA_AI_GM_REQUEST_TIMEOUT_SECS`) for slower local models.",
                        ai_cfg.service_url
                    )
                } else {
                    format!(
                        "[AI GM Service Error] FastAPI AI GM service at {} is unreachable ({err}). Ensure `pixi run serve-ai-gm` is running.",
                        ai_cfg.service_url
                    )
                };
                tracing::error!(session_id = %session_id, trace_id = %trace_id, error = %err, "AI GM service dispatch failed (fail_fast_when_offline=true)");

                if let Ok(log_meta) = state.storage.registry().build_metadata(
                    state.next_seq(),
                    subjects::SESSION_LOG,
                    1,
                    session_id,
                    session_mode,
                ) {
                    let log_ev = SessionLogEvent {
                        metadata: log_meta,
                        log_id: Uuid::now_v7().to_string(),
                        level: LogLevel::Error,
                        service_name: "satya-signaling".to_string(),
                        actor: Some(triggering_player.clone()),
                        trace_id: Some(trace_id.clone()),
                        span_id: Some(root_span_id.clone()),
                        parent_span_id: None,
                        lineage_id: Some(trigger_event_id.to_string()),
                        parent_lineage_ids: vec![],
                        log_line: format!(
                            "[ERROR] [session={session_id}] [trace={trace_id} span={root_span_id}] [lineage={trigger_event_id}] {err_msg}"
                        ),
                    };
                    let _ = state.storage.log_session_log(&log_ev).await;
                }

                // Emit fail-fast system notice to all connected human participants (including Observers)
                // so AI Player timeouts/failures are never swallowed when no Player socket is present.
                state
                    .broadcast_system_notice_to_humans(
                        session_id,
                        session_mode,
                        ai_gm,
                        roster,
                        &err_msg,
                    )
                    .await;
                return;
            }
        }
    }

    // Deterministic fallback for unit/integration tests (`fail_fast_when_offline == false`)
    let (reply_vis, target_uid) = if operating_mode == AiGmOperatingMode::CoPilot {
        (
            MessageVisibility::Private,
            human_gm_user_id.unwrap_or_else(|| triggering_player.user_id.clone()),
        )
    } else if visibility == MessageVisibility::GmOnly || visibility == MessageVisibility::Private {
        (
            MessageVisibility::Private,
            triggering_player.user_id.clone(),
        )
    } else {
        (MessageVisibility::Public, triggering_player.user_id.clone())
    };
    let req_ids = vec![target_uid];
    let (recipients, delivery_ids) =
        SignalingAppState::resolve_message_targets(ai_gm, reply_vis, &req_ids, roster);

    let response_body = if operating_mode == AiGmOperatingMode::CoPilot {
        format!(
            "[Co-Pilot Whisper to GM] Processed request from {}: {context_text}",
            triggering_player.display_name
        )
    } else if visibility == MessageVisibility::GmOnly {
        format!(
            "[Whisper to {}] Copy that. Environmental telemetry shows elevated heat signatures in Sector 4—proceed with caution.",
            triggering_player.display_name
        )
    } else {
        format!("AI GM Adjudication: {context_text}")
    };

    if let Ok(meta) = state.storage.registry().build_metadata(
        state.next_seq(),
        subjects::CHAT_MESSAGE,
        1,
        session_id,
        session_mode,
    ) {
        let ev = ChatMessageEvent {
            metadata: meta,
            message_id: Uuid::now_v7().to_string(),
            sender: ai_gm.clone(),
            visibility: reply_vis,
            recipients,
            channel_context: ChannelContext::GmNarration,
            reply_to_message_id: None,
            body: response_body.clone(),
            char_count: response_body.chars().count() as i32,
            word_count: response_body.split_whitespace().count() as i32,
            composition_time_ms: 45,
            is_edited: false,
        };
        let _ = state.storage.log_chat_message(&ev).await;
        state.auth.record_chat_event_to_db(session_id, &ev).await;
        let pkt_str = json!({
            "type": "CHAT_EVENT",
            "event": ev
        })
        .to_string();
        state
            .send_to_users(session_id, &delivery_ids, &pkt_str)
            .await;
    }
}

/// Requests an immediate AI GM opening scene narration at `POST /api/sessions/:session_id/ai-gm/opening-scene`.
pub async fn trigger_ai_gm_opening_scene_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let Some(auth_hdr) = headers.get("Authorization").and_then(|h| h.to_str().ok()) else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "Missing Authorization header" })),
        )
            .into_response();
    };
    let Some(user) = state.auth.verify_auth_token(auth_hdr).await else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "Invalid or expired auth token" })),
        )
            .into_response();
    };
    let sid = session_id.trim().to_string();
    if !crate::npcs::can_caller_orchestrate_ai_session(&state, &sid, &user).await {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "Only the session GM or host can trigger the opening scene" })),
        )
            .into_response();
    }

    let Some((ctx, _)) = state.auth.get_session_gm_context(&sid).await else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("Session '{sid}' not found") })),
        )
            .into_response();
    };
    let Some(ai_gm) = ctx.ai_gm_participant.clone() else {
        return (
            StatusCode::CONFLICT,
            Json(json!({ "error": "No AI GM participant is enabled in this session" })),
        )
            .into_response();
    };
    let caller_part = ctx
        .roster
        .iter()
        .find(|p| p.user_id == user.user_id)
        .cloned()
        .unwrap_or_else(|| {
            Participant::human(
                &user.user_id,
                &user.username,
                user.display_name.clone(),
                SessionRole::Observer,
            )
        });

    state.reset_ai_rally_counter(&sid).await;
    state.ensure_session_ai_players_loaded(&sid).await;

    let state_clone = state.clone();
    let sid_clone = sid.clone();
    let trigger_id = Uuid::now_v7().to_string();
    let session_mode = ctx.session_mode;
    let roster_clone = ctx.roster.clone();
    tokio::spawn(async move {
        trigger_ai_gm_chat_reply(
            &state_clone,
            &sid_clone,
            session_mode,
            &ai_gm,
            &caller_part,
            &trigger_id,
            "SCENARIO_BEAT",
            MessageVisibility::Public,
            Some(ChannelContext::GmNarration),
            "Begin the session with a concrete, grounded opening scene describing the immediate surroundings, active tactical stakes, and the characters present.",
            &roster_clone,
        )
        .await;
    });

    (
        StatusCode::OK,
        Json(json!({
            "status": "opening_scene_triggered",
            "session_id": sid,
        })),
    )
        .into_response()
}
