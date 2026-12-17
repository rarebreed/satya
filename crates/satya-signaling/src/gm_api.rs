//! Backend AI Game Master REST endpoints (`/api/sessions/:id/gm-config`, `/api/gm/sessions/:id/*`),
//! Co-Pilot vs. Autonomous trigger filters, shared cascade/combat roll execution, and
//! FastAPI LangGraph turn dispatch.

use std::sync::Arc;
use std::time::Duration;

use axum::{
    Json,
    extract::{Path, State},
};
use rand::Rng;
use satya_engine::{
    BotchRule, CarryMode, CascadeEventContext, CascadeTaskParams, ContestedCascadeTaskParams,
    ContestedTieRule, GmResistanceMode, TacticalPoolEnvelope, TechniqueTriadResolution, Triad,
    evaluate_satya_cascade_task, evaluate_satya_contested_cascade_task,
};
pub use satya_engine::{CombatRollActionInput, evaluate_roll_combat_action_and_triad};
use satya_maps::tactical_map::{SectorPreset, generate_procedural_sector};
use satya_maps::tactical_map_geom::migrate_legacy_tiles_to_vector;
use satya_maps::tactical_map_ops::sanitize_and_validate_map;
use satya_schema::{
    AiGmOperatingMode, AiGmProviderConfig, AiGmTrajectoryEvent, AiGmTurnTriggerRequest,
    AiTurnTriggerKind, CanvasEventType, ChannelContext, ChatMessageEvent, CombatStance,
    GmChatRequest, GmContextResponse, GmMapUpdateRequest, GmRollRequest, GmSessionLogEntry,
    GmTrajectoryReportRequest, LogLevel, MechanicEventType, MessageVisibility, Participant,
    ParticipantKind, RollResistanceMode, SessionLogEvent, SessionMode, SessionRole,
    TabletopCanvasEvent, TtrpgMechanicsEvent, UpdateCombatTrackerRequest, WgpuDiceSpec, subjects,
};
use satya_session_store::validation::{
    validate_api_key_header_safe, validate_provider_base_url, validate_session_slug,
};
use serde::Serialize;
use serde_json::json;
use uuid::Uuid;

/// Response returned by `POST /api/sessions/:session_id/gm-config`.
#[derive(Debug, Serialize)]
pub struct AiGmConfigStatusResponse {
    pub status: &'static str,
    pub session_id: String,
    pub has_api_key: bool,
    pub ai_gm_participant: Participant,
}

/// Response returned by `POST /api/sessions/:session_id/ai-gm/opening-scene`.
#[derive(Debug, Serialize)]
pub struct AiGmOpeningSceneResponse {
    pub status: &'static str,
    pub session_id: String,
}

use crate::ai_client::{ai_config_offline_payload, resolve_session_ai_provider_config};
use crate::api_auth::{AiServiceAuth, ApiError, AuthUser, SessionAccess};
use crate::map_handlers::{broadcast_role_filtered_map, commit_and_broadcast_map};
use crate::player_ai_api::{SessionAiPlayerEntry, trigger_ai_player_turn};
use crate::state::SignalingAppState;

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
    allow_fallback.then(|| "satya_gm_secret_dev_token".to_string())
}

async fn require_ai_orchestrator(
    state: &SignalingAppState,
    session_id: &str,
    user: &satya_session_store::UserAccount,
    denied_msg: &str,
) -> Result<(), ApiError> {
    if !SessionAccess::session_exists(state, session_id).await {
        return Err(ApiError::not_found(format!(
            "Session '{}' does not exist",
            session_id.trim()
        )));
    }
    if SessionAccess::can_orchestrate_ai_session(state, session_id, user).await {
        Ok(())
    } else {
        Err(ApiError::forbidden(denied_msg))
    }
}

/// Configures or updates ephemeral BYOK AI GM provider credentials at `POST /api/sessions/:session_id/gm-config`.
pub async fn update_session_gm_config_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
    Json(mut req): Json<AiGmProviderConfig>,
) -> Result<Json<AiGmConfigStatusResponse>, ApiError> {
    require_ai_orchestrator(
        &state,
        &session_id,
        &user,
        "Only the session GM or host can configure the AI GM",
    )
    .await?;
    validate_session_slug(&session_id).map_err(ApiError::bad_request)?;

    if let Some(ref key) = req.api_key
        && !key.trim().is_empty()
    {
        req.api_key = Some(validate_api_key_header_safe(key).map_err(ApiError::bad_request)?);
    }
    if let Some(ref raw_url) = req.base_url
        && !raw_url.trim().is_empty()
    {
        let ai_cfg = &state.storage.config().ai_gm;
        req.base_url = Some(
            validate_provider_base_url(
                req.provider.code(),
                raw_url,
                &ai_cfg.ollama_base_url,
                &ai_cfg.allowed_provider_base_urls,
            )
            .map_err(ApiError::bad_request)?,
        );
    }

    let (ai_participant, roster) = state
        .auth
        .configure_session_ai_gm(&session_id, &user.user_id, req)
        .await
        .map_err(|e| ApiError::bad_request(e.to_string()))?;

    state.broadcast_roster_sync(&session_id, &roster).await;
    let has_api_key = state
        .auth
        .get_session_gm_context(&session_id)
        .await
        .and_then(|(_, v)| v)
        .and_then(|v| v.api_key)
        .is_some_and(|k| !k.trim().is_empty());

    Ok(Json(AiGmConfigStatusResponse {
        status: "configured",
        session_id,
        has_api_key,
        ai_gm_participant: ai_participant,
    }))
}

/// Verifies the active session's AI GM provider, model, and BYOK/env credentials at zero token cost
/// via `POST /api/sessions/:session_id/gm-config/verify`.
pub async fn verify_session_gm_config_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_ai_orchestrator(
        &state,
        &session_id,
        &user,
        "Only the session GM or host can configure the AI GM",
    )
    .await?;
    validate_session_slug(&session_id).map_err(ApiError::bad_request)?;

    let ai_cfg = state.storage.config().ai_gm.clone();
    let vault_opt = state
        .auth
        .get_session_gm_context(&session_id)
        .await
        .and_then(|(_, v)| v);
    let resolved = resolve_session_ai_provider_config(&state, vault_opt.as_ref());
    let has_api_key = resolved
        .ephemeral_api_key_str()
        .is_some_and(|k| !k.trim().is_empty());

    let Some(service_token) = resolve_effective_gm_service_token(&state) else {
        return Ok(Json(ai_config_offline_payload(
            &resolved,
            "AI GM service token is not configured (set SATYA_AI_GM_SERVICE_TOKEN for both satya-server and satya_ml.ai_gm.server).",
        )));
    };

    let payload = json!({
        "provider": resolved.provider.code(),
        "model_id": resolved.model_id,
        "base_url": resolved.base_url,
    });
    match state
        .ai_client
        .post_internal_json(
            &crate::ai_client::InternalPostOptions {
                service_url: &ai_cfg.service_url,
                path: "/internal/ai-gm/verify-provider",
                service_token: &service_token,
                ephemeral_api_key: resolved.ephemeral_api_key_str(),
                trace_headers: None,
                timeout: Duration::from_secs(15),
            },
            &payload,
        )
        .await
    {
        Ok(resp) => match resp.json::<serde_json::Value>().await {
            Ok(mut body) => {
                if let Some(obj) = body.as_object_mut() {
                    obj.insert("has_api_key".to_string(), json!(has_api_key));
                }
                Ok(Json(body))
            }
            Err(err) => Ok(Json(ai_config_offline_payload(
                &resolved,
                format!("Invalid verification response from AI GM service: {err}"),
            ))),
        },
        Err(err) => Ok(Json(ai_config_offline_payload(
            &resolved,
            format!(
                "AI GM service at {} is unreachable ({err}). Start `pixi run python -m satya_ml.ai_gm.server --no-manage-ollama`.",
                ai_cfg.service_url
            ),
        ))),
    }
}

/// Returns last-turn and cumulative session token/spend metrics at `GET /api/sessions/:session_id/gm-config/usage`.
pub async fn get_session_gm_usage_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_ai_orchestrator(
        &state,
        &session_id,
        &user,
        "Only the session GM or host can configure the AI GM",
    )
    .await?;
    validate_session_slug(&session_id).map_err(ApiError::bad_request)?;

    let ai_cfg = &state.storage.config().ai_gm;
    let billing_url = "https://aistudio.google.com/usage";
    let Some(service_token) = resolve_effective_gm_service_token(&state) else {
        return Ok(Json(json!({
            "ok": false,
            "error": "AI GM service token is not configured (set SATYA_AI_GM_SERVICE_TOKEN).",
            "billing_dashboard_url": billing_url,
        })));
    };

    match state
        .ai_client
        .get_internal_json(
            &ai_cfg.service_url,
            &format!("/internal/ai-gm/usage/{session_id}"),
            &service_token,
            Duration::from_secs(10),
        )
        .await
    {
        Ok(mut body) => {
            if let Some(cost_usd) = body
                .get("session_total")
                .and_then(|s| s.get("cost_usd"))
                .and_then(|v| v.as_f64())
            {
                state
                    .ai_guardrails
                    .record_spend_usd(&session_id, cost_usd, true)
                    .await;
            }
            if let Some(obj) = body.as_object_mut() {
                obj.insert("ok".to_string(), json!(true));
            }
            Ok(Json(body))
        }
        Err(err) => Ok(Json(json!({
            "ok": false,
            "error": err.to_string(),
            "billing_dashboard_url": billing_url,
        }))),
    }
}

/// Returns active session roster, operating mode, and tactical map state for the AI GM at `GET /api/gm/sessions/:session_id/context`.
pub async fn gm_session_context_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    _ai: AiServiceAuth,
) -> Result<Json<GmContextResponse>, ApiError> {
    let (ctx, _) = state
        .auth
        .get_session_gm_context(&session_id)
        .await
        .ok_or_else(|| ApiError::not_found(format!("Session '{session_id}' not found")))?;
    Ok(Json(ctx))
}

/// Emits a public narration or private whisper from the AI GM at `POST /api/gm/sessions/:session_id/chat`.
pub async fn gm_session_chat_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    _ai: AiServiceAuth,
    Json(req): Json<GmChatRequest>,
) -> Result<Json<ChatMessageEvent>, ApiError> {
    let (ctx, _) = state
        .auth
        .get_session_gm_context(&session_id)
        .await
        .ok_or_else(|| ApiError::not_found(format!("Session '{session_id}' not found")))?;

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

    let meta = state
        .storage
        .registry()
        .build_metadata(
            state.next_seq(),
            subjects::CHAT_MESSAGE,
            1,
            &session_id,
            ctx.session_mode,
        )
        .map_err(|_| ApiError::internal("Failed to build EventMetadata"))?;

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

    state
        .publish_chat_message(&session_id, &chat_event, &delivery_ids)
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
        let mut auto_entries: Vec<SessionAiPlayerEntry> = state
            .ai_players
            .read()
            .await
            .get(session_id.trim())
            .map(|m| m.values().filter(|e| e.auto_respond).cloned().collect())
            .unwrap_or_default();
        auto_entries.sort_by(|a, b| a.participant.user_id.cmp(&b.participant.user_id));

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
                        "GM Update / Scene Progression: \"{body_clone}\". Respond in character or declare your character's next action."
                    );
                    for entry in &auto_entries {
                        trigger_ai_player_turn(&state_clone, &sid_clone, entry, &prompt, true)
                            .await;
                    }
                });
            }
        }
    }

    Ok(Json(chat_event))
}

/// Shared parameter struct for applying a resolved combat technique & Tactical Triad
/// allocation to `TtrpgMechanicsEvent` and advancing the Action Mode tick tracker.
pub(crate) struct CombatActionApplyInput<'a> {
    pub session_id: &'a str,
    pub actor: &'a Participant,
    pub fatigue_level: i32,
    pub wound_shock_index: f32,
}

/// Applies a resolved [`TechniqueTriadResolution`] + [`TacticalPoolEnvelope`] to `mech_ev`,
/// advances `CombatTrackerState`, and broadcasts any updated Tactical Map stub.
pub(crate) async fn apply_pre_evaluated_combat_action(
    state: &SignalingAppState,
    input: CombatActionApplyInput<'_>,
    evaluated: Option<(TechniqueTriadResolution, TacticalPoolEnvelope)>,
    mech_ev: &mut TtrpgMechanicsEvent,
) {
    let Some((res, env)) = evaluated else {
        return;
    };

    if mech_ev.mechanic_type == MechanicEventType::TaskResolution {
        mech_ev.mechanic_type = MechanicEventType::CombatAction;
    }
    mech_ev.action_time_cost = Some(res.action_cost.base_total_tc);
    mech_ev.action_count_cost = Some(res.effective_tc);

    let cur_tick = state
        .auth
        .get_session_combat_tracker(input.session_id)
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
            input.session_id,
            UpdateCombatTrackerRequest {
                tick_delta: None,
                combat_active: Some(true),
                entity_id: Some(input.actor.user_id.clone()),
                active_stance: Some(stance_label),
                next_action_tick: Some(next_tick),
                fatigue_level: Some(input.fatigue_level.max(0)),
                wound_shock: Some(input.wound_shock_index.round() as i32),
                grid_x: None,
                grid_y: None,
                zone_label: None,
            },
        )
        .await
        && let Some((ctx, _)) = state.auth.get_session_gm_context(input.session_id).await
        && let Some(map) = ctx.active_map
    {
        broadcast_role_filtered_map(state, input.session_id, &ctx.roster, &map).await;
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

/// Shared parameter struct for evaluating, persisting, and broadcasting a `2d20xN` Cascade check.
pub(crate) struct CascadeRollSpec<'a> {
    pub session_id: &'a str,
    pub session_mode: SessionMode,
    pub actor: Participant,
    pub target_participants: Vec<Participant>,
    pub roster: &'a [Participant],
    pub active_map: Option<&'a GmMapUpdateRequest>,
    pub skill_name: String,
    pub pool_size: usize,
    pub attribute_tn: i32,
    pub internal_mod: i32,
    pub known_tool_mod: i32,
    pub difficulty_rating: i32,
    pub delta_over: Option<i32>,
    pub gm_resistance_mode: Option<RollResistanceMode>,
    pub tie_rule: Option<ContestedTieRule>,
    pub carry_mode: Option<CarryMode>,
    pub botch_rule: Option<BotchRule>,
    pub combat_stance: Option<CombatStance>,
    pub fatigue_level: i32,
    pub wound_shock_index: f32,
    pub combat_technique: Option<&'a str>,
    pub tempo_pool: Option<i32>,
    pub control_pool: Option<i32>,
    pub force_pool: Option<i32>,
    pub notes: Option<&'a str>,
    pub visibility_override: Option<MessageVisibility>,
    pub mechanic_type_override: Option<MechanicEventType>,
    pub include_step_breakdown: bool,
}

/// Output produced by [`execute_cascade_roll_request`].
pub(crate) struct CascadeRollOutcomeSummary {
    pub mech_ev: TtrpgMechanicsEvent,
    pub rolled_pairs: Vec<(i32, i32)>,
    pub effective_tn: i32,
    pub signed_margin: i32,
    pub contested_params: ContestedCascadeTaskParams,
    pub tool_mod: i32,
    pub ext_mod: i32,
    pub int_mod: i32,
}

/// Shared authoritative `2d20xN` cascade / contested check + Tactical Triad + `WgpuDiceSpawned`
/// + WS/Iggy publisher used by `/api/gm/sessions/:id/roll`, `/api/player-ai/sessions/:id/roll`,
///   and WebSocket `RollTtrpgTask`.
pub(crate) async fn execute_cascade_roll_request(
    state: &SignalingAppState,
    spec: CascadeRollSpec<'_>,
) -> Result<CascadeRollOutcomeSummary, ApiError> {
    let n_pairs = spec.pool_size.clamp(1, 10);
    let c_val = spec.attribute_tn.clamp(1, 20);
    let int_mod = spec.internal_mod.clamp(-2, 10);
    let tool_mod = spec.known_tool_mod.clamp(-4, 12);

    // Evaluate combat technique & Tactical Triad allocation once; reuse for both Δ_ext and ticker update.
    let evaluated_combat = evaluate_roll_combat_action_and_triad(CombatRollActionInput {
        combat_technique: spec.combat_technique,
        triad_override: Triad::new(spec.tempo_pool, spec.control_pool, spec.force_pool),
        combat_stance: spec.combat_stance,
        skill_c: c_val,
        skill_n: n_pairs,
        fatigue_level: spec.fatigue_level.max(0),
        wound_shock_index: spec.wound_shock_index,
    });
    let tech_delta_ext = evaluated_combat
        .as_ref()
        .map(|(res, _)| res.technique_delta_ext)
        .unwrap_or(0);
    let ext_mod = (spec.difficulty_rating + tech_delta_ext).clamp(-10, 16);

    let tie_rule = spec.tie_rule.unwrap_or_default();
    let resistance_mode = spec.gm_resistance_mode.unwrap_or_default();
    let is_uncontested = resistance_mode == RollResistanceMode::Uncontested;

    let mut contested_params = ContestedCascadeTaskParams::new_tiered_environment(
        n_pairs, c_val, int_mod, tool_mod, ext_mod, tie_rule,
    );
    if resistance_mode == RollResistanceMode::FullCascade {
        contested_params.gm_mode = GmResistanceMode::FullCascade;
    }
    if let Some(d_over) = spec.delta_over {
        contested_params.player.delta_over = d_over.clamp(2, 12);
    }
    if let Some(cm) = spec.carry_mode {
        contested_params.player.carry_mode = cm;
    }
    if let Some(br) = spec.botch_rule {
        contested_params.player.botch_rule = br;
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

    let meta = state
        .storage
        .registry()
        .build_metadata(
            state.next_seq(),
            subjects::TTRPG_MECHANICS,
            1,
            spec.session_id,
            spec.session_mode,
        )
        .map_err(|_| ApiError::internal("Failed to build EventMetadata"))?;

    let (mut mech_ev, effective_tn, signed_margin, base_note) = if is_uncontested {
        let mut params = CascadeTaskParams::new_k20(n_pairs, c_val, int_mod, tool_mod + ext_mod);
        params.carry_mode = contested_params.player.carry_mode;
        params.botch_rule = contested_params.player.botch_rule;
        params.delta_over = contested_params.player.delta_over;
        let (ev, outcome) = evaluate_satya_cascade_task(
            CascadeEventContext {
                metadata: meta,
                actor: spec.actor.clone(),
                target_participants: spec.target_participants,
                skill_name: spec.skill_name,
                combat_stance: spec.combat_stance,
                fatigue_level: spec.fatigue_level.max(0),
                wound_shock_index: spec.wound_shock_index,
            },
            &params,
            &rolled_pairs,
        );
        let note = if spec.include_step_breakdown {
            let odds = params.exact_odds();
            let step_summary = format_cascade_steps(&outcome.steps);
            format!(
                "cascade(mode={}, botch={}, tn_eff={}, signed_margin={:+}) | Pairs: [{step_summary}] | C={}, Δext={:+} => TN_eff={} | Mode: {} (+{}/-{}) | Botch: {} | Signed Margin: {:+} ({:?}, P(Succ>=1)={:.1}%)",
                params.carry_mode,
                params.botch_rule,
                params.tn_eff(),
                outcome.signed_margin,
                c_val,
                tool_mod + ext_mod,
                params.tn_eff(),
                params.carry_mode,
                params.delta_over,
                params.effective_delta_under(),
                params.botch_rule,
                outcome.signed_margin,
                outcome.outcome_kind,
                odds.prob_any_success * 100.0
            )
        } else {
            format!(
                "cascade(mode={}, botch={}, tn_eff={}, signed_margin={:+}, {:?})",
                params.carry_mode,
                params.botch_rule,
                params.tn_eff(),
                outcome.signed_margin,
                outcome.outcome_kind
            )
        };
        (ev, params.tn_eff(), outcome.signed_margin, note)
    } else {
        let (ev, outcome) = evaluate_satya_contested_cascade_task(
            CascadeEventContext {
                metadata: meta,
                actor: spec.actor.clone(),
                target_participants: spec.target_participants,
                skill_name: spec.skill_name,
                combat_stance: spec.combat_stance,
                fatigue_level: spec.fatigue_level.max(0),
                wound_shock_index: spec.wound_shock_index,
            },
            &contested_params,
            &rolled_pairs,
            &gm_pairs,
        );
        let note = if spec.include_step_breakdown {
            let odds = contested_params.exact_contested_odds();
            let step_summary = format_cascade_steps(&outcome.player_outcome.steps);
            let gm_summary = outcome
                .gm_outcome
                .steps
                .first()
                .map(|g| {
                    format!(
                        "GM: {}+{}={} vs TN_GM={} (S_GM={}, M_GM={:+})",
                        g.die_a,
                        g.die_b,
                        g.raw_sum,
                        g.tn_eff,
                        outcome.gm_outcome.total_successes,
                        outcome.gm_outcome.signed_margin
                    )
                })
                .unwrap_or_default();
            format!(
                "contested(kind={}, tn_p={}, tn_gm={}, s_p={}, s_gm={}, net_margin={:+}) | cascade(mode={}, botch={}, tn_eff={}, signed_margin={:+}) | Pairs: [{step_summary}] | {gm_summary} | C={}, Δtool={:+}, Δext={:+} => TN_P={}, TN_GM={} | Mode: {} (+{}/-{}) | Net Margin: {:+} ({}, P(Win)={:.1}%)",
                outcome.contested_kind,
                contested_params.player.tn_eff(),
                contested_params.gm.tn_eff(),
                outcome.player_outcome.total_successes,
                outcome.gm_outcome.total_successes,
                outcome.net_signed_margin,
                contested_params.player.carry_mode,
                contested_params.player.botch_rule,
                contested_params.player.tn_eff(),
                outcome.player_outcome.signed_margin,
                c_val,
                tool_mod,
                ext_mod,
                contested_params.player.tn_eff(),
                contested_params.gm.tn_eff(),
                contested_params.player.carry_mode,
                contested_params.player.delta_over,
                contested_params.player.effective_delta_under(),
                outcome.net_signed_margin,
                outcome.contested_kind,
                odds.prob_total_win * 100.0
            )
        } else {
            format!(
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
            )
        };
        (
            ev,
            contested_params.player.tn_eff(),
            outcome.player_outcome.signed_margin,
            note,
        )
    };

    if let Some(mtype) = spec.mechanic_type_override {
        mech_ev.mechanic_type = mtype;
    }
    mech_ev.notes = match spec.notes.map(str::trim).filter(|s| !s.is_empty()) {
        Some(user_note) => Some(format!("{base_note} | {user_note}")),
        None => Some(base_note),
    };

    apply_pre_evaluated_combat_action(
        state,
        CombatActionApplyInput {
            session_id: spec.session_id,
            actor: &spec.actor,
            fatigue_level: spec.fatigue_level,
            wound_shock_index: spec.wound_shock_index,
        },
        evaluated_combat,
        &mut mech_ev,
    )
    .await;

    let is_gm_only = spec.visibility_override == Some(MessageVisibility::GmOnly)
        || spec.active_map.is_some_and(|map| {
            map.tokens.iter().any(|t| {
                t.entity_id == spec.actor.user_id && t.visibility == MessageVisibility::GmOnly
            })
        });
    let roll_vis = if is_gm_only {
        MessageVisibility::GmOnly
    } else {
        MessageVisibility::Public
    };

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
        spec.session_id,
        spec.session_mode,
    ) {
        let canvas_ev = TabletopCanvasEvent {
            metadata: canvas_meta,
            canvas_event_type: CanvasEventType::WgpuDiceSpawned,
            actor: spec.actor.clone(),
            map_id: spec.active_map.map(|m| m.map_id.clone()),
            map_title: spec.active_map.map(|m| m.title.clone()),
            image_url: spec.active_map.map(|m| m.image_url.clone()),
            grid_width: spec.active_map.map(|m| m.grid_width),
            grid_height: spec.active_map.map(|m| m.grid_height),
            token_placements: Vec::new(),
            wgpu_dice_roll: Some(dice_spec.clone()),
            terrain_notes: spec
                .notes
                .map(ToString::to_string)
                .or_else(|| mech_ev.notes.clone()),
        };
        let _ = state.storage.log_tabletop_canvas(&canvas_ev).await;
    }

    let gm_recipient_ids: Vec<String> = spec
        .roster
        .iter()
        .filter(|p| p.role.is_gm_or_co_gm())
        .map(|p| p.user_id.clone())
        .collect();
    let targets = is_gm_only.then_some(gm_recipient_ids.as_slice());

    state
        .publish_mechanics_and_dice(
            spec.session_id,
            &mech_ev,
            Some((&spec.actor, &dice_spec)),
            targets,
        )
        .await;

    Ok(CascadeRollOutcomeSummary {
        mech_ev,
        rolled_pairs,
        effective_tn,
        signed_margin,
        contested_params,
        tool_mod,
        ext_mod,
        int_mod,
    })
}

fn format_cascade_steps(steps: &[satya_engine::CascadeStepTrace]) -> String {
    steps
        .iter()
        .map(|s| {
            let mark = if s.succeeded {
                "PASS"
            } else if s.step_botch {
                "BOTCH"
            } else {
                "MISS"
            };
            format!(
                "P{}: {}+{}{:+}={} ({})",
                s.pair_index, s.die_a, s.die_b, s.carry_in, s.effective_y, mark
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Evaluates an authoritative Satya d20 check and spawns 3D `wgpu` dice at `POST /api/gm/sessions/:session_id/roll`.
pub async fn gm_session_roll_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    _ai: AiServiceAuth,
    Json(req): Json<GmRollRequest>,
) -> Result<Json<TtrpgMechanicsEvent>, ApiError> {
    let (ctx, _) = state
        .auth
        .get_session_gm_context(&session_id)
        .await
        .ok_or_else(|| ApiError::not_found(format!("Session '{session_id}' not found")))?;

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

    let summary = execute_cascade_roll_request(
        &state,
        CascadeRollSpec {
            session_id: &session_id,
            session_mode: ctx.session_mode,
            actor,
            target_participants,
            roster: &ctx.roster,
            active_map: ctx.active_map.as_ref(),
            skill_name: req.skill_name,
            pool_size: req.pool_size,
            attribute_tn: req.attribute_tn,
            internal_mod: req.internal_mod.unwrap_or(req.fatigue_level),
            known_tool_mod: req.known_tool_mod,
            difficulty_rating: req.difficulty_rating,
            delta_over: req.delta_over,
            gm_resistance_mode: req.gm_resistance_mode,
            tie_rule: req.tie_rule,
            carry_mode: req.carry_mode,
            botch_rule: req.botch_rule,
            combat_stance: req.combat_stance,
            fatigue_level: req.fatigue_level,
            wound_shock_index: req.wound_shock_index,
            combat_technique: req.combat_technique.as_deref(),
            tempo_pool: req.tempo_pool,
            control_pool: req.control_pool,
            force_pool: req.force_pool,
            notes: req.notes.as_deref(),
            visibility_override: req.visibility,
            mechanic_type_override: Some(MechanicEventType::AiGmDecision),
            include_step_breakdown: false,
        },
    )
    .await?;

    Ok(Json(summary.mech_ev))
}

/// Updates the active tactical map and token coordinates at `POST /api/gm/sessions/:session_id/map`.
pub async fn gm_session_map_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    _ai: AiServiceAuth,
    Json(mut req): Json<GmMapUpdateRequest>,
) -> Result<Json<TabletopCanvasEvent>, ApiError> {
    let (ctx, _) = state
        .auth
        .get_session_gm_context(&session_id)
        .await
        .ok_or_else(|| ApiError::not_found(format!("Session '{session_id}' not found")))?;

    sanitize_and_validate_map(&mut req).map_err(ApiError::bad_request)?;
    if !req.tiles.is_empty() {
        migrate_legacy_tiles_to_vector(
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
            .and_then(SectorPreset::from_code_str)
            .unwrap_or_default();
        let sec = generate_procedural_sector(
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

    // Sync updated token grid coordinates back into session.combat_tracker before persisting map.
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

    let canvas_meta = state
        .storage
        .registry()
        .build_metadata(
            state.next_seq(),
            subjects::TABLETOP_CANVAS,
            1,
            &session_id,
            ctx.session_mode,
        )
        .map_err(|_| ApiError::internal("Failed to build EventMetadata"))?;

    let canvas_ev = TabletopCanvasEvent {
        metadata: canvas_meta,
        canvas_event_type: if ctx.active_map.is_some() {
            CanvasEventType::MapUpdated
        } else {
            CanvasEventType::MapGenerated
        },
        actor: actor.clone(),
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

    commit_and_broadcast_map(
        &state,
        &crate::map_handlers::MapCommitContext {
            session_id: &session_id,
            session_mode: ctx.session_mode,
            roster: &ctx.roster,
            actor: &actor,
            canvas_event_type: canvas_ev.canvas_event_type,
            include_storage_log: false,
        },
        &req,
    )
    .await?;

    Ok(Json(canvas_ev))
}

/// Persists a completed LangGraph AI GM turn trajectory to `ai-gm-trajectories` at `POST /api/gm/sessions/:session_id/trajectory`.
pub async fn gm_session_trajectory_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    _ai: AiServiceAuth,
    Json(req): Json<GmTrajectoryReportRequest>,
) -> Result<Json<AiGmTrajectoryEvent>, ApiError> {
    let (ctx, _) = state
        .auth
        .get_session_gm_context(&session_id)
        .await
        .ok_or_else(|| ApiError::not_found(format!("Session '{session_id}' not found")))?;

    let default_cfg = &state.storage.config().ai_gm;
    let ai_participant = ctx.ai_gm_participant.unwrap_or_else(|| {
        Participant::ai_gm(
            &session_id,
            &format!("{}/{}", req.llm_provider.code(), req.reasoning_model_id),
            &default_cfg.persona_id,
        )
    });

    let meta = state
        .storage
        .registry()
        .build_metadata(
            state.next_seq(),
            subjects::AI_GM_TRAJECTORY,
            1,
            &session_id,
            ctx.session_mode,
        )
        .map_err(|_| ApiError::internal("Failed to build EventMetadata"))?;

    let trigger_actor = req.trigger_actor.clone();
    let trace_id = req.trace_id.clone();
    let turn_logs: Vec<GmSessionLogEntry> = req.turn_logs;

    let traj_ev = AiGmTrajectoryEvent {
        metadata: meta,
        turn_id: req.turn_id,
        trace_id: req.trace_id,
        operating_mode: req.operating_mode,
        ai_participant,
        trigger_actor: req.trigger_actor,
        trigger_event_id: req.trigger_event_id,
        trigger_summary: req.trigger_summary,
        llm_provider: req.llm_provider.code().to_string(),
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

    Ok(Json(traj_ev))
}

/// Evaluates whether a human chat message should trigger the AI GM according to the session's
/// operating topology (`TTRPG_GM_AI` Co-Pilot vs. `TTRPG_AI_GM` Autonomous).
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
        visibility == MessageVisibility::GmOnly || targets_ai_privately || directly_mentions_ai
    } else {
        visibility == MessageVisibility::GmOnly
            || targets_ai_privately
            || channel_context == ChannelContext::InCharacter
            || channel_context == ChannelContext::OutOfCharacter
            || lower.contains("gm")
    }
}

/// Evaluates whether a `RollTtrpgTask` event should automatically trigger an AI GM narration turn.
pub fn should_trigger_ai_gm_for_roll(roster: &[Participant]) -> bool {
    !roster
        .iter()
        .any(|p| p.participant_kind == ParticipantKind::Human && p.role == SessionRole::Gm)
}

/// Borrowed parameter envelope for [`trigger_ai_gm_chat_reply`].
pub struct AiGmTurnTrigger<'a> {
    pub session_id: &'a str,
    pub session_mode: SessionMode,
    pub ai_gm: &'a Participant,
    pub triggering_player: &'a Participant,
    pub trigger_event_id: &'a str,
    pub trigger_kind: AiTurnTriggerKind,
    pub visibility: MessageVisibility,
    pub channel_context: Option<ChannelContext>,
    pub context_text: &'a str,
    pub roster: &'a [Participant],
}

/// Triggers an AI Game Master turn via the pooled [`crate::ai_client::AiServiceClient`],
/// falling back to a deterministic in-process reply when `fail_fast_when_offline == false`.
pub async fn trigger_ai_gm_chat_reply(state: &SignalingAppState, trigger: AiGmTurnTrigger<'_>) {
    let ai_cfg = state.storage.config().ai_gm.clone();
    if !ai_cfg.enabled {
        return;
    }

    let (ctx_opt, vault_opt) = match state.auth.get_session_gm_context(trigger.session_id).await {
        Some((c, v)) => (Some(c), v),
        None => (None, None),
    };

    let operating_mode =
        ctx_opt
            .as_ref()
            .map(|c| c.operating_mode)
            .unwrap_or_else(|| {
                if trigger.roster.iter().any(|p| {
                    p.participant_kind == ParticipantKind::Human && p.role == SessionRole::Gm
                }) {
                    AiGmOperatingMode::CoPilot
                } else if trigger.roster.iter().any(|p| {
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
            trigger
                .roster
                .iter()
                .find(|p| {
                    p.participant_kind == ParticipantKind::Human
                        && matches!(p.role, SessionRole::Gm | SessionRole::SoloGm)
                })
                .map(|p| p.user_id.clone())
        });

    let resolved = resolve_session_ai_provider_config(state, vault_opt.as_ref());
    let has_byok_key = resolved
        .ephemeral_api_key_str()
        .is_some_and(|k| !k.trim().is_empty());
    let is_orchestrator = matches!(
        trigger.triggering_player.role,
        SessionRole::Gm | SessionRole::Host | SessionRole::SoloGm
    );
    if let Err(block) = state
        .ai_guardrails
        .check_and_record_turn(
            trigger.session_id,
            &trigger.triggering_player.user_id,
            is_orchestrator,
            has_byok_key,
        )
        .await
    {
        let notice = block.notice_message();
        let target_ids = vec![trigger.triggering_player.user_id.clone()];
        state
            .send_private_system_notice(
                trigger.session_id,
                trigger.session_mode,
                trigger.ai_gm,
                &target_ids,
                &notice,
            )
            .await;
        return;
    }

    let trace_id = Uuid::now_v7().simple().to_string();
    let root_span_id = Uuid::now_v7().simple().to_string()[..16].to_string();

    let trigger_payload = AiGmTurnTriggerRequest {
        session_id: trigger.session_id.to_string(),
        session_mode: trigger.session_mode,
        operating_mode,
        human_gm_user_id: human_gm_user_id.clone(),
        trigger_event_id: trigger.trigger_event_id.to_string(),
        trigger_kind: trigger.trigger_kind,
        trigger_actor: trigger.triggering_player.clone(),
        visibility: trigger.visibility,
        channel_context: trigger.channel_context,
        context_text: trigger.context_text.to_string(),
        roster: trigger.roster.to_vec(),
        provider: resolved.provider,
        model_id: resolved.model_id,
        vision_model_id: resolved.vision_model_id,
        temperature: resolved.temperature,
        persona_id: resolved.persona_id,
        base_url: resolved.base_url,
        trace_id: Some(trace_id.clone()),
        parent_span_id: Some(root_span_id.clone()),
        lineage_id: Some(trigger.trigger_event_id.to_string()),
    };

    if let Some(bridge_res) = state
        .ai_agent_bridge
        .dispatch_turn_if_connected(trigger.session_id, &trigger_payload)
        .await
    {
        match bridge_res {
            Ok(()) => return,
            Err(err_msg) => {
                tracing::warn!(
                    session_id = %trigger.session_id,
                    trace_id = %trace_id,
                    "Local AI GM bridge dispatch failed: {err_msg}"
                );
                let target_ids = vec![trigger.triggering_player.user_id.clone()];
                state
                    .send_private_system_notice(
                        trigger.session_id,
                        trigger.session_mode,
                        trigger.ai_gm,
                        &target_ids,
                        &format!("[Local AI GM Bridge Error] {err_msg}"),
                    )
                    .await;
                return;
            }
        }
    }

    let service_token = resolve_effective_gm_service_token(state).unwrap_or_default();
    let dispatch_res = if service_token.is_empty() {
        Err(crate::ai_client::AiDispatchError::InvalidBody(
            "AI GM service token is not configured".to_string(),
        ))
    } else {
        state
            .ai_client
            .dispatch_ai_gm_event(
                &ai_cfg.service_url,
                &service_token,
                resolved.ephemeral_api_key.as_ref().map(|z| z.as_str()),
                &trigger_payload,
                ai_cfg.request_timeout_secs,
            )
            .await
    };

    match dispatch_res {
        Ok(()) => return,
        Err(err) => {
            if ai_cfg.fail_fast_when_offline {
                let err_msg = if err.is_timeout() {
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
                tracing::error!(session_id = %trigger.session_id, trace_id = %trace_id, error = %err, "AI GM service dispatch failed (fail_fast_when_offline=true)");

                if let Ok(log_meta) = state.storage.registry().build_metadata(
                    state.next_seq(),
                    subjects::SESSION_LOG,
                    1,
                    trigger.session_id,
                    trigger.session_mode,
                ) {
                    let log_ev = SessionLogEvent {
                        metadata: log_meta,
                        log_id: Uuid::now_v7().to_string(),
                        level: LogLevel::Error,
                        service_name: "satya-signaling".to_string(),
                        actor: Some(trigger.triggering_player.clone()),
                        trace_id: Some(trace_id.clone()),
                        span_id: Some(root_span_id.clone()),
                        parent_span_id: None,
                        lineage_id: Some(trigger.trigger_event_id.to_string()),
                        parent_lineage_ids: vec![],
                        log_line: format!(
                            "[ERROR] [session={}] [trace={trace_id} span={root_span_id}] [lineage={}] {err_msg}",
                            trigger.session_id, trigger.trigger_event_id
                        ),
                    };
                    let _ = state.storage.log_session_log(&log_ev).await;
                }

                state
                    .broadcast_system_notice_to_humans(
                        trigger.session_id,
                        trigger.session_mode,
                        trigger.ai_gm,
                        trigger.roster,
                        &err_msg,
                    )
                    .await;
                return;
            }
        }
    }

    // Deterministic offline fallback for unit/integration tests (`fail_fast_when_offline == false`)
    let (reply_vis, target_uid) = if operating_mode == AiGmOperatingMode::CoPilot {
        (
            MessageVisibility::Private,
            human_gm_user_id.unwrap_or_else(|| trigger.triggering_player.user_id.clone()),
        )
    } else if matches!(
        trigger.visibility,
        MessageVisibility::GmOnly | MessageVisibility::Private
    ) {
        (
            MessageVisibility::Private,
            trigger.triggering_player.user_id.clone(),
        )
    } else {
        (
            MessageVisibility::Public,
            trigger.triggering_player.user_id.clone(),
        )
    };
    let req_ids = vec![target_uid];
    let (recipients, delivery_ids) = SignalingAppState::resolve_message_targets(
        trigger.ai_gm,
        reply_vis,
        &req_ids,
        trigger.roster,
    );

    let response_body = if operating_mode == AiGmOperatingMode::CoPilot {
        format!(
            "[Co-Pilot Whisper to GM] Processed request from {}: {}",
            trigger.triggering_player.display_name, trigger.context_text
        )
    } else if trigger.visibility == MessageVisibility::GmOnly {
        format!(
            "[Whisper to {}] Copy that. Environmental telemetry shows elevated heat signatures in Sector 4—proceed with caution.",
            trigger.triggering_player.display_name
        )
    } else {
        format!("AI GM Adjudication: {}", trigger.context_text)
    };

    if let Ok(meta) = state.storage.registry().build_metadata(
        state.next_seq(),
        subjects::CHAT_MESSAGE,
        1,
        trigger.session_id,
        trigger.session_mode,
    ) {
        let ev = ChatMessageEvent {
            metadata: meta,
            message_id: Uuid::now_v7().to_string(),
            sender: trigger.ai_gm.clone(),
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
        state
            .publish_chat_message(trigger.session_id, &ev, &delivery_ids)
            .await;
    }
}

/// Requests an immediate AI GM opening scene narration at `POST /api/sessions/:session_id/ai-gm/opening-scene`.
pub async fn trigger_ai_gm_opening_scene_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Json<AiGmOpeningSceneResponse>, ApiError> {
    let sid = session_id.trim().to_string();
    require_ai_orchestrator(
        &state,
        &sid,
        &user,
        "Only the session GM or host can trigger the opening scene",
    )
    .await?;

    let (ctx, _) = state
        .auth
        .get_session_gm_context(&sid)
        .await
        .ok_or_else(|| ApiError::not_found(format!("Session '{sid}' not found")))?;
    let ai_gm = ctx
        .ai_gm_participant
        .clone()
        .ok_or_else(|| ApiError::conflict("No AI GM participant is enabled in this session"))?;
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
            AiGmTurnTrigger {
                session_id: &sid_clone,
                session_mode,
                ai_gm: &ai_gm,
                triggering_player: &caller_part,
                trigger_event_id: &trigger_id,
                trigger_kind: AiTurnTriggerKind::ScenarioBeat,
                visibility: MessageVisibility::Public,
                channel_context: Some(ChannelContext::GmNarration),
                context_text: "Begin the session with a concrete, grounded opening scene describing the immediate surroundings, active tactical stakes, and the characters present.",
                roster: &roster_clone,
            },
        )
        .await;
    });

    Ok(Json(AiGmOpeningSceneResponse {
        status: "opening_scene_triggered",
        session_id: sid,
    }))
}
