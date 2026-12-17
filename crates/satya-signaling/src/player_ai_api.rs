//! AI Player Agent (`satya_ml.ai_player`) session registration, player-scoped context isolation
//! (`GET /api/player-ai/sessions/:id/context`), turn stepping (`POST /api/sessions/:id/ai-players/step`),
//! player-attributed chat/roll execution, and AI-to-AI rally turn budget enforcement.

pub use crate::player_ai_spatial::*;

use std::collections::BTreeSet;
use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use satya_schema::{
    AiPlayerConfig, AiPlayerTurnTriggerRequest, AiProviderKind, AiTurnTriggerKind, ChannelContext,
    ChatMessageEvent, MessageVisibility, Participant, ParticipantKind, PlayerAiChatRequest,
    PlayerAiRollRequest, PlayerAiRollResponse, PlayerAiSessionContextResponse, SessionMode,
    SessionRole, StepAiPlayerRequest, UpdateAiRallyRequest, subjects,
};
use satya_session_store::{
    AuthAndSessionManager, get_or_init_world_ledger, query_session_npc_rows,
    validation::parse_http_origin,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::api_auth::{AiServiceAuth, ApiError, AuthUser, SessionAccess};
use crate::campaign_lore::{load_pack_starter_npcs, resolve_pack_defaults};
use crate::gm_api::{
    AiGmTurnTrigger, CascadeRollSpec, execute_cascade_roll_request,
    resolve_effective_gm_service_token, should_trigger_ai_gm_for_chat, trigger_ai_gm_chat_reply,
};
use crate::map_handlers::filter_map_for_role;
use crate::state::{MAX_AUTONOMOUS_RALLY_ROUNDS, SessionRallyState, SignalingAppState};

/// Active AI Player configuration and participant record stored per session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionAiPlayerEntry {
    pub participant: Participant,
    pub persona_prompt: String,
    pub provider: AiProviderKind,
    pub model_id: String,
    pub service_url: Option<String>,
    pub auto_respond: bool,
    pub max_rally_turns: u32,
}

#[derive(Debug, Deserialize)]
pub struct PlayerAiContextQuery {
    #[serde(default = "default_ai_player_uid")]
    pub user_id: String,
}

pub(crate) fn default_ai_player_uid() -> String {
    "ai-player-1".to_string()
}

/// Typed response returned by `GET /api/sessions/:session_id/ai-players`.
#[derive(Debug, Serialize)]
pub struct PlayerAiListResponse {
    pub session_id: String,
    pub ai_players: Vec<SessionAiPlayerEntry>,
    pub rally_turns_used: u32,
    pub max_rally_rounds: u32,
    pub rally_paused: bool,
}

/// Typed response returned by `POST /api/sessions/:session_id/ai-players/rally`.
#[derive(Debug, Serialize)]
pub struct PlayerAiRallyStatusResponse {
    pub session_id: String,
    pub rally_turns_used: u32,
    pub max_rally_rounds: u32,
    pub rally_paused: bool,
}

/// Typed response returned by `POST /api/sessions/:session_id/ai-players`.
#[derive(Debug, Serialize)]
pub struct PlayerAiUpsertResponse {
    pub status: &'static str,
    pub session_id: String,
    pub ai_player: SessionAiPlayerEntry,
    pub roster: Vec<Participant>,
}

/// Typed response returned by `DELETE /api/sessions/:session_id/ai-players/:player_user_id`.
#[derive(Debug, Serialize)]
pub struct PlayerAiRemoveResponse {
    pub status: &'static str,
    pub session_id: String,
    pub player_user_id: String,
    pub roster: Vec<Participant>,
}

/// Typed response returned by `POST /api/sessions/:session_id/ai-players/step`.
#[derive(Debug, Serialize)]
pub struct PlayerAiStepResponse {
    pub status: &'static str,
    pub session_id: String,
    pub stepped_player_user_ids: Vec<String>,
}

/// Validates an external or custom AI Player `service_url` against loopback and configured allowlists (C2 SSRF guard).
pub(crate) fn validate_ai_player_service_url(
    raw_url: &str,
    allowed_origins: &[String],
) -> anyhow::Result<String> {
    let trimmed = raw_url.trim().trim_end_matches('/');
    let (scheme, host, origin) = parse_http_origin(trimmed).map_err(|e| anyhow::anyhow!(e))?;
    if !trimmed.eq_ignore_ascii_case(&origin) {
        anyhow::bail!("AI Player service_url must be a bare scheme://host[:port] origin without path, query, or fragment");
    }
    let is_loopback = matches!(host.as_str(), "127.0.0.1" | "localhost" | "::1");
    let in_allowlist = allowed_origins.iter().any(|allowed| {
        let norm = allowed.trim().trim_end_matches('/');
        !norm.is_empty() && norm.eq_ignore_ascii_case(&origin)
    });
    if !is_loopback && !in_allowlist {
        anyhow::bail!(
            "Untrusted AI Player service_url host '{host}'; only loopback or configured allowlist origins are permitted"
        );
    }
    if is_loopback && !in_allowlist {
        let self_port: u16 = std::env::var("PORT")
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(3000);
        let default_port = if scheme == "https" { 443 } else { 80 };
        let authority = origin.split("://").nth(1).unwrap_or("");
        let req_port: u16 = if let Some(rest) = authority.strip_prefix('[') {
            rest.split(']')
                .nth(1)
                .and_then(|s| s.strip_prefix(':'))
                .and_then(|p| p.parse().ok())
                .unwrap_or(default_port)
        } else {
            authority
                .split(':')
                .nth(1)
                .and_then(|p| p.parse().ok())
                .unwrap_or(default_port)
        };
        if req_port == self_port {
            anyhow::bail!(
                "AI Player service_url cannot target the signaling server's own port ({self_port})"
            );
        }
        let configured_player_port: Option<u16> = std::env::var("SATYA_AI_PLAYER_PORT")
            .ok()
            .and_then(|s| s.trim().parse().ok());
        let allowed_port = matches!(req_port, 8090 | 8091)
            || configured_player_port.is_some_and(|p| p == req_port);
        if !allowed_port {
            anyhow::bail!(
                "Loopback AI Player service_url port {req_port} is not in allowed AI service ports (8090, 8091, or allowed_ai_player_service_urls)"
            );
        }
    }
    Ok(origin)
}

impl SignalingAppState {
    /// Resets the consecutive AI-to-AI rally turn counter for `session_id` (and clears pause state).
    pub async fn reset_ai_rally_counter(&self, session_id: &str) {
        let mut guard = self.ai_rally_counters.write().await;
        let entry = guard.entry(session_id.trim().to_string()).or_default();
        entry.rounds_used = 0;
        entry.paused = false;
    }

    /// Returns `true` when autonomous AI Player rallying is currently paused for `session_id`.
    pub async fn is_ai_rally_paused(&self, session_id: &str) -> bool {
        self.ai_rally_counters
            .read()
            .await
            .get(session_id.trim())
            .is_some_and(|s| s.paused)
    }

    /// Updates pause state, max rounds (`1..=MAX_AUTONOMOUS_RALLY_ROUNDS`), or resets counter for `session_id`.
    pub async fn update_ai_rally_state(
        &self,
        session_id: &str,
        req: &UpdateAiRallyRequest,
    ) -> SessionRallyState {
        let mut guard = self.ai_rally_counters.write().await;
        let st = guard.entry(session_id.trim().to_string()).or_default();
        if let Some(p) = req.paused {
            st.paused = p;
        }
        if let Some(max_r) = req.max_rally_rounds {
            st.max_rounds = max_r.clamp(1, MAX_AUTONOMOUS_RALLY_ROUNDS);
        }
        if req.reset_counter == Some(true) {
            st.rounds_used = 0;
        }
        *st
    }

    /// Atomically checks and increments the AI-to-AI rally round counter against `max_rally_turns`.
    pub async fn try_consume_ai_rally_turn(&self, session_id: &str, max_rally_turns: u32) -> bool {
        let mut guard = self.ai_rally_counters.write().await;
        let st = guard.entry(session_id.trim().to_string()).or_default();
        if st.paused {
            return false;
        }
        let cap = if max_rally_turns > 0 {
            max_rally_turns.clamp(1, MAX_AUTONOMOUS_RALLY_ROUNDS)
        } else {
            st.max_rounds.clamp(1, MAX_AUTONOMOUS_RALLY_ROUNDS)
        };
        if st.rounds_used >= cap {
            return false;
        }
        st.rounds_used += 1;
        true
    }

    /// Hydrates `self.ai_players` and roster AI Player entries from SQLite `session_ai_players` if not yet in memory.
    pub async fn ensure_session_ai_players_loaded(&self, session_id: &str) {
        let sid = session_id.trim();
        let persisted = self.auth.load_session_ai_players_from_db(sid).await;
        if persisted.is_empty() {
            return;
        }
        let mut ai_guard = self.ai_players.write().await;
        let room_map = ai_guard.entry(sid.to_string()).or_default();
        let mut sessions_guard = self.auth.sessions.write().await;
        let mut session_opt = sessions_guard.get_mut(sid);
        let default_cfg = &self.storage.config().ai_gm;
        let default_provider =
            AiProviderKind::from_code_str(&default_cfg.default_provider).unwrap_or_default();
        for cfg in persisted {
            let Some(uid) = cfg
                .user_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let display_name = cfg.display_name.as_deref().unwrap_or(uid).to_string();
            let provider = cfg.provider.unwrap_or(default_provider);
            let model_id = cfg
                .model_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(&default_cfg.reasoning_model)
                .to_string();
            let participant = Participant::ai_player(
                uid,
                &display_name,
                cfg.character_id.clone(),
                &format!("{}/{}", provider.code(), model_id),
                "tactical-party-player",
            );
            if let Some(ref mut sess) = session_opt {
                sess.roster
                    .entry(uid.to_string())
                    .or_insert_with(|| participant.clone());
            }
            room_map
                .entry(uid.to_string())
                .or_insert_with(|| SessionAiPlayerEntry {
                    participant,
                    persona_prompt: cfg.persona_prompt.unwrap_or_default(),
                    provider,
                    model_id,
                    service_url: cfg.service_url,
                    auto_respond: cfg.auto_respond,
                    max_rally_turns: cfg.max_rally_turns.clamp(1, MAX_AUTONOMOUS_RALLY_ROUNDS),
                });
        }
    }
}

/// Lists all configured AI Player agents in `session_id` at `GET /api/sessions/:session_id/ai-players`.
pub async fn list_session_ai_players_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Json<PlayerAiListResponse>, ApiError> {
    let sid = session_id.trim().to_string();
    state
        .auth
        .resolve_authorized_member_role(&sid, &user)
        .await
        .map_err(|_| ApiError::forbidden("Caller is not an active participant in this session"))?;
    state.ensure_session_ai_players_loaded(&sid).await;
    let ai_players: Vec<SessionAiPlayerEntry> = state
        .ai_players
        .read()
        .await
        .get(&sid)
        .map(|m| m.values().cloned().collect())
        .unwrap_or_default();
    let rally_state = state
        .ai_rally_counters
        .read()
        .await
        .get(&sid)
        .copied()
        .unwrap_or_default();

    Ok(Json(PlayerAiListResponse {
        session_id: sid,
        ai_players,
        rally_turns_used: rally_state.rounds_used,
        max_rally_rounds: rally_state.max_rounds,
        rally_paused: rally_state.paused,
    }))
}

/// Updates pause/resume or round cap for autonomous AI Player rallies at `POST /api/sessions/:session_id/ai-players/rally`.
pub async fn update_session_ai_rally_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
    Json(req): Json<UpdateAiRallyRequest>,
) -> Result<Json<PlayerAiRallyStatusResponse>, ApiError> {
    let sid = session_id.trim().to_string();
    if !SessionAccess::can_orchestrate_ai_session(&state, &sid, &user).await {
        return Err(ApiError::forbidden(
            "Only the session GM or host can control autonomous AI rallies",
        ));
    }
    let st = state.update_ai_rally_state(&sid, &req).await;
    Ok(Json(PlayerAiRallyStatusResponse {
        session_id: sid,
        rally_turns_used: st.rounds_used,
        max_rally_rounds: st.max_rounds,
        rally_paused: st.paused,
    }))
}

/// Spawns or updates an AI Player in `session_id` at `POST /api/sessions/:session_id/ai-players`.
pub async fn upsert_session_ai_player_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
    Json(req): Json<AiPlayerConfig>,
) -> Result<Json<PlayerAiUpsertResponse>, ApiError> {
    let sid = session_id.trim().to_string();
    if !SessionAccess::can_orchestrate_ai_session(&state, &sid, &user).await {
        return Err(ApiError::forbidden(
            "Only the session GM or host can configure AI Players",
        ));
    }

    let default_cfg = &state.storage.config().ai_gm;
    let pack_defaults = resolve_pack_defaults(Some(state.campaign_pack.as_str()));
    let uid = req
        .user_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("ai-player-1")
        .to_string();
    if !uid.starts_with("ai-player-") {
        return Err(ApiError::bad_request(
            "AI Player user_id must start with 'ai-player-'",
        ));
    }
    let validated_service_url = req
        .service_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|raw_url| {
            validate_ai_player_service_url(raw_url, &default_cfg.allowed_ai_player_service_urls)
        })
        .transpose()
        .map_err(|err| ApiError::bad_request(err.to_string()))?;

    let display_name = req
        .display_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&pack_defaults.default_ai_player_name)
        .to_string();
    let provider = req.provider.unwrap_or_else(|| {
        AiProviderKind::from_code_str(&default_cfg.default_provider).unwrap_or_default()
    });
    let model_id = req
        .model_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&default_cfg.reasoning_model)
        .to_string();
    let persona_prompt = req
        .persona_prompt
        .as_deref()
        .map(str::trim)
        .unwrap_or("Tactical recon scout; favors disciplined Tempo/Control fire and teamwork.")
        .to_string();
    if persona_prompt.chars().count() > 4096 {
        return Err(ApiError::bad_request(
            "persona_prompt must not exceed 4096 characters",
        ));
    }
    let char_id = req
        .character_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let participant = Participant::ai_player(
        &uid,
        &display_name,
        char_id.clone(),
        &format!("{}/{}", provider.code(), model_id),
        "tactical-party-player",
    );

    let entry = SessionAiPlayerEntry {
        participant: participant.clone(),
        persona_prompt: persona_prompt.clone(),
        provider,
        model_id: model_id.clone(),
        service_url: validated_service_url.clone(),
        auto_respond: req.auto_respond,
        max_rally_turns: req.max_rally_turns.clamp(1, MAX_AUTONOMOUS_RALLY_ROUNDS),
    };

    let roster = {
        let mut sessions_guard = state.auth.sessions.write().await;
        let session = sessions_guard
            .get_mut(&sid)
            .ok_or_else(|| ApiError::not_found(format!("Session '{sid}' not found")))?;
        let ai_player_count = session
            .roster
            .values()
            .filter(|p| {
                p.participant_kind == ParticipantKind::AiAgent
                    && p.role == SessionRole::Player
                    && p.user_id != uid
            })
            .count();
        if ai_player_count >= 6 {
            return Err(ApiError::bad_request(
                "Maximum 6 AI Players per session allowed",
            ));
        }
        if let Some(existing) = session.roster.get(&uid)
            && (existing.participant_kind == ParticipantKind::Human
                || existing.role == SessionRole::AiGm)
        {
            return Err(ApiError::conflict(format!(
                "Roster slot '{uid}' is already occupied by a Human or AI GM participant"
            )));
        }
        session.roster.insert(uid.clone(), participant.clone());
        AuthAndSessionManager::sync_combatant_into_tracker(
            &mut session.combat_tracker,
            &participant,
        );
        session.roster.values().cloned().collect::<Vec<_>>()
    };

    let persist_cfg = AiPlayerConfig {
        user_id: Some(uid.clone()),
        display_name: Some(display_name),
        character_id: char_id,
        persona_prompt: Some(persona_prompt),
        provider: Some(provider),
        model_id: Some(model_id),
        service_url: validated_service_url,
        auto_respond: req.auto_respond,
        max_rally_turns: req.max_rally_turns.clamp(1, MAX_AUTONOMOUS_RALLY_ROUNDS),
    };
    state
        .auth
        .upsert_session_ai_player_to_db(&sid, &persist_cfg)
        .await;

    state
        .ai_players
        .write()
        .await
        .entry(sid.clone())
        .or_default()
        .insert(uid, entry.clone());
    state.reset_ai_rally_counter(&sid).await;
    let _ = state
        .update_ai_rally_state(
            &sid,
            &UpdateAiRallyRequest {
                paused: Some(false),
                max_rally_rounds: Some(entry.max_rally_turns),
                reset_counter: Some(true),
            },
        )
        .await;

    state.broadcast_roster_sync(&sid, &roster).await;

    Ok(Json(PlayerAiUpsertResponse {
        status: "configured",
        session_id: sid,
        ai_player: entry,
        roster,
    }))
}

/// Removes an AI Player from `session_id` at `DELETE /api/sessions/:session_id/ai-players/:player_user_id`.
pub async fn remove_session_ai_player_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path((session_id, player_user_id)): Path<(String, String)>,
    AuthUser(user): AuthUser,
) -> Result<Json<PlayerAiRemoveResponse>, ApiError> {
    let sid = session_id.trim().to_string();
    if !SessionAccess::can_orchestrate_ai_session(&state, &sid, &user).await {
        return Err(ApiError::forbidden(
            "Only the session GM or host can remove AI Players",
        ));
    }
    let uid = player_user_id.trim().to_string();
    if !uid.starts_with("ai-player-") {
        return Err(ApiError::bad_request(
            "player_user_id must refer to an AI Player ('ai-player-*')",
        ));
    }
    if let Some(session) = state.auth.sessions.read().await.get(&sid)
        && let Some(existing) = session.roster.get(&uid)
        && (existing.participant_kind != ParticipantKind::AiAgent
            || existing.role != SessionRole::Player)
    {
        return Err(ApiError::bad_request(
            "Cannot remove a human participant or AI GM via ai-players endpoint",
        ));
    }
    if let Some(map) = state.ai_players.write().await.get_mut(&sid) {
        map.remove(&uid);
    }
    state
        .auth
        .delete_session_ai_player_from_db(&sid, &uid)
        .await;

    let mut roster = Vec::new();
    if let Some(session) = state.auth.sessions.write().await.get_mut(&sid) {
        session.roster.remove(&uid);
        session
            .combat_tracker
            .combatants
            .retain(|c| c.entity_id != uid);
        roster = session.roster.values().cloned().collect();
    }
    if !roster.is_empty() {
        state.broadcast_roster_sync(&sid, &roster).await;
    }

    Ok(Json(PlayerAiRemoveResponse {
        status: "removed",
        session_id: sid,
        player_user_id: uid,
        roster,
    }))
}

/// Manually steps one or all AI Players in `session_id` at `POST /api/sessions/:session_id/ai-players/step`.
pub async fn step_session_ai_player_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
    Json(req): Json<StepAiPlayerRequest>,
) -> Result<Json<PlayerAiStepResponse>, ApiError> {
    let sid = session_id.trim().to_string();
    if !SessionAccess::can_orchestrate_ai_session(&state, &sid, &user).await {
        return Err(ApiError::forbidden(
            "Only the session GM or host can step AI Players",
        ));
    }
    state.ensure_session_ai_players_loaded(&sid).await;
    state.reset_ai_rally_counter(&sid).await;

    let mut entries: Vec<SessionAiPlayerEntry> = {
        let guard = state.ai_players.read().await;
        let room_players = guard.get(&sid).ok_or_else(|| {
            ApiError::not_found(format!("No AI Players configured in session '{sid}'"))
        })?;
        let target_uid = req.user_id.as_deref().map(str::trim).unwrap_or("");
        if target_uid.is_empty() || target_uid.eq_ignore_ascii_case("all") {
            room_players.values().cloned().collect()
        } else if let Some(found) = room_players.get(target_uid) {
            vec![found.clone()]
        } else {
            return Err(ApiError::not_found(format!(
                "AI Player '{target_uid}' not found in session '{sid}'"
            )));
        }
    };
    entries.sort_by(|a, b| a.participant.user_id.cmp(&b.participant.user_id));

    if entries.is_empty() {
        return Err(ApiError::not_found(format!(
            "No AI Players active in session '{sid}'"
        )));
    }

    let prompt = req
        .prompt
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Take your character's turn in the current scene or combat tick.")
        .to_string();

    let stepped_ids: Vec<String> = entries
        .iter()
        .map(|e| e.participant.user_id.clone())
        .collect();
    let fail_fast = state.storage.config().ai_gm.fail_fast_when_offline;
    if entries.len() > 1 && fail_fast {
        let state_clone = state.clone();
        let sid_clone = sid.clone();
        let prompt_clone = prompt.clone();
        let auto_gm = req.auto_trigger_gm;
        tokio::spawn(async move {
            for entry in entries {
                trigger_ai_player_turn(&state_clone, &sid_clone, &entry, &prompt_clone, auto_gm)
                    .await;
            }
        });
    } else {
        for entry in entries {
            trigger_ai_player_turn(&state, &sid, &entry, &prompt, req.auto_trigger_gm).await;
        }
    }

    Ok(Json(PlayerAiStepResponse {
        status: "stepped",
        session_id: sid,
        stepped_player_user_ids: stepped_ids,
    }))
}

/// Returns strictly player-visible context for an AI Player at `GET /api/player-ai/sessions/:session_id/context`.
///
/// Never exposes `GM_ONLY` documents, persistent GM memory notes, NPC secret dossiers, or other players' private whispers.
pub async fn player_ai_session_context_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    Query(query): Query<PlayerAiContextQuery>,
    _ai: AiServiceAuth,
) -> Result<Json<PlayerAiSessionContextResponse>, ApiError> {
    let sid = session_id.trim().to_string();
    let player_uid = query.user_id.trim();

    let (gm_ctx, _) = state
        .auth
        .get_session_gm_context(&sid)
        .await
        .ok_or_else(|| ApiError::not_found(format!("Session '{sid}' not found")))?;

    let ai_entry = state
        .ai_players
        .read()
        .await
        .get(&sid)
        .and_then(|m| m.get(player_uid))
        .cloned();

    let (visible_chats, _) = state
        .auth
        .load_visible_events_from_db(&sid, player_uid, SessionRole::Player, true)
        .await;
    let recent_messages: Vec<ChatMessageEvent> = visible_chats
        .into_iter()
        .rev()
        .take(16)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();

    let target_char_id = ai_entry
        .as_ref()
        .and_then(|e| e.participant.character_id.clone());
    let bound_sheet = gm_ctx
        .session_characters
        .iter()
        .find(|c| {
            target_char_id
                .as_deref()
                .is_some_and(|cid| c.character_id == cid)
                || c.owner_user_id == player_uid
        })
        .cloned();

    let filtered_active_map = gm_ctx
        .active_map
        .as_ref()
        .map(|m| filter_map_for_role(m, SessionRole::Player));

    let session_host_uid = if let Some(s) = state.auth.sessions.read().await.get(&sid) {
        Some(s.host_user_id.clone())
    } else {
        state
            .auth
            .load_saved_session_meta_from_db(&sid)
            .await
            .map(|(h, _, _, _)| h)
    };
    let db_npcs = query_session_npc_rows(
        state.auth.db_pool(),
        &sid,
        session_host_uid.as_deref(),
        false,
    )
    .await
    .unwrap_or_default();
    let mut seen_npc_ids = BTreeSet::new();
    let mut public_npcs = Vec::new();
    for npc in db_npcs.into_iter().chain(load_pack_starter_npcs(
        Some(state.campaign_pack.as_str()),
        false,
    )) {
        if seen_npc_ids.insert(npc.character_id.clone()) {
            public_npcs.push(npc);
        }
    }

    let raw_ledger = get_or_init_world_ledger(&state.auth, &state.campaign_pack, &sid).await;
    let filtered_world_ledger = satya_campaign::filter_world_ledger_for_viewer(&raw_ledger, false);
    let pack_defaults = resolve_pack_defaults(Some(state.campaign_pack.as_str()));
    let filtered_combat_tracker = gm_ctx.combat_tracker.as_ref().map(|t| {
        AuthAndSessionManager::filter_combat_tracker_for_viewer(
            t,
            gm_ctx.active_map.as_ref(),
            false,
        )
    });

    Ok(Json(PlayerAiSessionContextResponse {
        session_id: sid,
        player_user_id: player_uid.to_string(),
        player_display_name: ai_entry
            .as_ref()
            .map(|e| e.participant.display_name.clone())
            .unwrap_or_else(|| pack_defaults.default_ai_player_name),
        persona_prompt: ai_entry
            .as_ref()
            .map(|e| e.persona_prompt.clone())
            .unwrap_or_default(),
        roster: gm_ctx.roster,
        character_sheet: bound_sheet,
        combat_tracker: filtered_combat_tracker,
        active_map: filtered_active_map,
        public_npcs,
        world_ledger: filtered_world_ledger,
        recent_messages,
    }))
}

/// Emits a chat message from an AI Player at `POST /api/player-ai/sessions/:session_id/chat`
/// and triggers the 7-node AI GM (`party_turn_gate_node`) if within the session's `max_rally_turns` budget.
pub async fn player_ai_session_chat_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    _ai: AiServiceAuth,
    Json(req): Json<PlayerAiChatRequest>,
) -> Result<Json<ChatMessageEvent>, ApiError> {
    let sid = session_id.trim();
    let (ctx, _) = state
        .auth
        .get_session_gm_context(sid)
        .await
        .ok_or_else(|| ApiError::not_found(format!("Session '{sid}' not found")))?;

    let ai_entry = state
        .ai_players
        .read()
        .await
        .get(sid)
        .and_then(|m| m.get(req.user_id.trim()))
        .cloned();
    let pack_defaults = resolve_pack_defaults(Some(state.campaign_pack.as_str()));

    let sender = ai_entry
        .as_ref()
        .map(|e| e.participant.clone())
        .or_else(|| {
            ctx.roster
                .iter()
                .find(|p| p.user_id == req.user_id.trim())
                .cloned()
        })
        .unwrap_or_else(|| {
            Participant::ai_player(
                req.user_id.trim(),
                req.display_name
                    .as_deref()
                    .unwrap_or(&pack_defaults.default_ai_player_name),
                None,
                "ollama/gemma4:12b",
                "tactical-party-player",
            )
        });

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
            sid,
            ctx.session_mode,
        )
        .map_err(|_| ApiError::internal("Failed to build EventMetadata"))?;

    let chat_event = ChatMessageEvent {
        metadata: meta,
        message_id: Uuid::now_v7().to_string(),
        sender: sender.clone(),
        visibility: req.visibility,
        recipients,
        channel_context: req.channel_context,
        reply_to_message_id: None,
        body: req.body.clone(),
        char_count: req.body.chars().count() as i32,
        word_count: req.body.split_whitespace().count() as i32,
        composition_time_ms: 40,
        is_edited: false,
    };

    state
        .publish_chat_message(sid, &chat_event, &delivery_ids)
        .await;

    if req.auto_trigger_gm
        && !state.is_ai_rally_paused(sid).await
        && ctx.session_mode == SessionMode::Ttrpg
        && let Some(ai_gm) = ctx
            .roster
            .iter()
            .find(|p| p.role == SessionRole::AiGm)
            .cloned()
        && should_trigger_ai_gm_for_chat(
            &ctx.roster,
            &ai_gm,
            req.visibility,
            &req.recipient_user_ids,
            req.channel_context,
            &req.body,
        )
    {
        let state_clone = state.clone();
        let sid_clone = sid.to_string();
        let session_mode = ctx.session_mode;
        let sender_clone = sender.clone();
        let msg_id_clone = chat_event.message_id.clone();
        let vis = req.visibility;
        let ch_ctx = req.channel_context;
        let body_clone = req.body.clone();
        let roster_clone = ctx.roster.clone();
        tokio::spawn(async move {
            trigger_ai_gm_chat_reply(
                &state_clone,
                AiGmTurnTrigger {
                    session_id: &sid_clone,
                    session_mode,
                    ai_gm: &ai_gm,
                    triggering_player: &sender_clone,
                    trigger_event_id: &msg_id_clone,
                    trigger_kind: AiTurnTriggerKind::Chat,
                    visibility: vis,
                    channel_context: Some(ch_ctx),
                    context_text: &body_clone,
                    roster: &roster_clone,
                },
            )
            .await;
        });
    }

    Ok(Json(chat_event))
}

/// Evaluates an authoritative Satya `2d20` check + Combat Technique `T/C/F` triad for an AI Player
/// at `POST /api/player-ai/sessions/:session_id/roll`.
pub async fn player_ai_session_roll_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    _ai: AiServiceAuth,
    Json(req): Json<PlayerAiRollRequest>,
) -> Result<Json<PlayerAiRollResponse>, ApiError> {
    let sid = session_id.trim();
    let (ctx, _) = state
        .auth
        .get_session_gm_context(sid)
        .await
        .ok_or_else(|| ApiError::not_found(format!("Session '{sid}' not found")))?;

    let pack_defaults = resolve_pack_defaults(Some(state.campaign_pack.as_str()));
    let actor = state
        .ai_players
        .read()
        .await
        .get(sid)
        .and_then(|m| m.get(req.user_id.trim()))
        .map(|e| e.participant.clone())
        .or_else(|| {
            ctx.roster
                .iter()
                .find(|p| p.user_id == req.user_id.trim())
                .cloned()
        })
        .unwrap_or_else(|| {
            Participant::ai_player(
                req.user_id.trim(),
                req.actor_display_name
                    .as_deref()
                    .unwrap_or(&pack_defaults.default_ai_player_name),
                None,
                "ollama/gemma4:12b",
                "tactical-party-player",
            )
        });

    let summary = execute_cascade_roll_request(
        &state,
        CascadeRollSpec {
            session_id: sid,
            session_mode: ctx.session_mode,
            actor: actor.clone(),
            target_participants: Vec::new(),
            roster: &ctx.roster,
            active_map: ctx.active_map.as_ref(),
            skill_name: req.check_category.clone(),
            pool_size: req.skill_rank,
            attribute_tn: req.attribute_tn,
            internal_mod: req.internal_mod,
            known_tool_mod: 0,
            difficulty_rating: req.difficulty_mod,
            delta_over: None,
            gm_resistance_mode: Some(satya_schema::RollResistanceMode::Uncontested),
            tie_rule: None,
            carry_mode: None,
            botch_rule: None,
            combat_stance: None,
            fatigue_level: req.internal_mod.max(0),
            wound_shock_index: 0.0,
            combat_technique: req.combat_technique.as_deref(),
            tempo_pool: req.tempo_pool,
            control_pool: req.control_pool,
            force_pool: req.force_pool,
            notes: req.notes.as_deref(),
            visibility_override: None,
            mechanic_type_override: None,
            include_step_breakdown: false,
        },
    )
    .await?;

    let next_tick = state
        .auth
        .get_session_combat_tracker(sid)
        .await
        .and_then(|t| {
            t.combatants
                .into_iter()
                .find(|c| c.entity_id == actor.user_id)
                .map(|c| c.next_action_tick)
        });

    Ok(Json(PlayerAiRollResponse {
        status: "ok".to_string(),
        event_id: summary.mech_ev.metadata.event_id,
        session_id: sid.to_string(),
        player_user_id: actor.user_id,
        actor_display_name: actor.display_name,
        check_category: req.check_category,
        combat_technique: req.combat_technique,
        effective_tn: summary.effective_tn,
        rolled_pairs: summary.rolled_pairs,
        successes_counted: summary.mech_ev.successes_counted,
        signed_margin: summary.signed_margin,
        degree_of_success: summary.mech_ev.outcome_tier,
        effective_tc: summary.mech_ev.action_count_cost,
        next_action_tick: next_tick,
        notes: summary.mech_ev.notes,
    }))
}

/// Dispatches an AI Player turn via [`crate::ai_client::AiServiceClient`], or executes a
/// deterministic in-process turn when `fail_fast_when_offline == false`.
pub async fn trigger_ai_player_turn(
    state: &Arc<SignalingAppState>,
    session_id: &str,
    entry: &SessionAiPlayerEntry,
    prompt_text: &str,
    auto_trigger_gm: bool,
) {
    let ai_cfg = state.storage.config().ai_gm.clone();
    let target_url_res: anyhow::Result<String> = if let Some(custom_url) = entry.service_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        validate_ai_player_service_url(custom_url, &ai_cfg.allowed_ai_player_service_urls)
    } else {
        let operator_url = std::env::var("SATYA_AI_PLAYER_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| ai_cfg.service_url.clone());
        parse_http_origin(operator_url.trim().trim_end_matches('/'))
            .map(|(_, _, origin)| origin)
            .map_err(|e| anyhow::anyhow!(e))
    };
    let target_url = match target_url_res {
        Ok(u) => u,
        Err(err) => {
            tracing::error!(
                session_id = %session_id,
                player_user_id = %entry.participant.user_id,
                "Blocked AI Player dispatch to untrusted service URL: {err}"
            );
            if let Some((ctx, _)) = state.auth.get_session_gm_context(session_id).await {
                let msg = format!(
                    "[AI Player Blocked] Refused dispatch for {} due to untrusted service_url: {err}",
                    entry.participant.display_name
                );
                state
                    .broadcast_system_notice_to_humans(
                        session_id,
                        ctx.session_mode,
                        &entry.participant,
                        &ctx.roster,
                        &msg,
                    )
                    .await;
            }
            return;
        }
    };

    let (ctx_opt, vault_opt) = match state.auth.get_session_gm_context(session_id).await {
        Some((c, v)) => (Some(c), v),
        None => (None, None),
    };
    let ephemeral_key = vault_opt
        .as_ref()
        .filter(|v| v.provider == entry.provider)
        .and_then(|v| v.api_key.clone());
    let filtered_active_map = ctx_opt
        .as_ref()
        .and_then(|c| c.active_map.as_ref())
        .map(|m| filter_map_for_role(m, SessionRole::Player));
    let filtered_tracker = ctx_opt
        .as_ref()
        .and_then(|c| c.combat_tracker.as_ref())
        .map(|t| {
            AuthAndSessionManager::filter_combat_tracker_for_viewer(
                t,
                ctx_opt.as_ref().and_then(|c| c.active_map.as_ref()),
                false,
            )
        });
    let bound_sheet = ctx_opt.as_ref().and_then(|c| {
        let target_cid = entry.participant.character_id.as_deref();
        c.session_characters
            .iter()
            .find(|s| {
                target_cid.is_some_and(|cid| s.character_id == cid)
                    || s.owner_user_id == entry.participant.user_id
            })
            .cloned()
    });

    let payload = AiPlayerTurnTriggerRequest {
        session_id: session_id.to_string(),
        player_user_id: entry.participant.user_id.clone(),
        player_display_name: entry.participant.display_name.clone(),
        persona_prompt: entry.persona_prompt.clone(),
        roster: ctx_opt
            .as_ref()
            .map(|c| c.roster.clone())
            .unwrap_or_default(),
        character_sheet: bound_sheet,
        combat_tracker: filtered_tracker,
        active_map: filtered_active_map,
        content: prompt_text.to_string(),
        auto_trigger_gm,
        provider: entry.provider,
        model_id: entry.model_id.clone(),
    };

    let service_token = resolve_effective_gm_service_token(state).unwrap_or_default();
    let dispatch_res = if service_token.is_empty() {
        Err(crate::ai_client::AiDispatchError::InvalidBody(
            "AI Player service token is not configured".to_string(),
        ))
    } else {
        state
            .ai_client
            .dispatch_ai_player_turn(
                &target_url,
                &service_token,
                ephemeral_key.as_ref().map(|z| z.as_str()),
                &payload,
                ai_cfg.request_timeout_secs,
            )
            .await
    };

    match dispatch_res {
        Ok(()) => return,
        Err(err) => {
            if ai_cfg.fail_fast_when_offline {
                tracing::error!(
                    session_id = %session_id,
                    player_user_id = %entry.participant.user_id,
                    "AI Player service at {target_url} failed ({err}; fail_fast_when_offline=true)"
                );
                if let Some(ctx) = ctx_opt.as_ref() {
                    let msg = format!(
                        "[AI Player Service Error] {} turn dispatch failed against {target_url} ({err}).",
                        entry.participant.display_name
                    );
                    state
                        .broadcast_system_notice_to_humans(
                            session_id,
                            ctx.session_mode,
                            &entry.participant,
                            &ctx.roster,
                            &msg,
                        )
                        .await;
                }
                return;
            }
        }
    }

    let Some(ctx) = ctx_opt else {
        return;
    };
    let combat_active = ctx.combat_tracker.as_ref().is_some_and(|t| t.combat_active);
    let body = if combat_active {
        format!(
            "**{}** advances to cover and fires a `snap_shot` (`T=4/C=4/F=3`): *{prompt_text}*",
            entry.participant.display_name
        )
    } else {
        format!(
            "**{}** responds in-character: *\"Copy that — scanning the sector perimeter now.\" ({prompt_text})*",
            entry.participant.display_name
        )
    };

    let (recipients, delivery_ids) = SignalingAppState::resolve_message_targets(
        &entry.participant,
        MessageVisibility::Public,
        &[],
        &ctx.roster,
    );
    if let Ok(meta) = state.storage.registry().build_metadata(
        state.next_seq(),
        subjects::CHAT_MESSAGE,
        1,
        session_id,
        ctx.session_mode,
    ) {
        let ev = ChatMessageEvent {
            metadata: meta,
            message_id: Uuid::now_v7().to_string(),
            sender: entry.participant.clone(),
            visibility: MessageVisibility::Public,
            recipients,
            channel_context: ChannelContext::InCharacter,
            reply_to_message_id: None,
            body: body.clone(),
            char_count: body.chars().count() as i32,
            word_count: body.split_whitespace().count() as i32,
            composition_time_ms: 35,
            is_edited: false,
        };
        state
            .publish_chat_message(session_id, &ev, &delivery_ids)
            .await;

        if auto_trigger_gm
            && state
                .try_consume_ai_rally_turn(session_id, entry.max_rally_turns)
                .await
            && let Some(ai_gm) = ctx
                .roster
                .iter()
                .find(|p| p.role == SessionRole::AiGm)
                .cloned()
        {
            trigger_ai_gm_chat_reply(
                state,
                AiGmTurnTrigger {
                    session_id,
                    session_mode: ctx.session_mode,
                    ai_gm: &ai_gm,
                    triggering_player: &entry.participant,
                    trigger_event_id: &ev.message_id,
                    trigger_kind: AiTurnTriggerKind::Chat,
                    visibility: MessageVisibility::Public,
                    channel_context: Some(ChannelContext::InCharacter),
                    context_text: &body,
                    roster: &ctx.roster,
                },
            )
            .await;
        }
    }
}

/// Automatically triggers any `auto_respond = true` AI Players in `session_id` after a human player
/// submits a public `IN_CHARACTER` chat declaration or `RollTtrpgTask`.
pub async fn trigger_auto_ai_players_for_human_turn(
    state: &Arc<SignalingAppState>,
    session_id: &str,
    human_actor: &Participant,
    human_action_summary: &str,
) {
    let sid = session_id.trim();
    if state
        .rate_limiter
        .check_and_record(
            "ai_player_auto_turn",
            sid,
            6,
            std::time::Duration::from_secs(10),
        )
        .await
        .is_err()
    {
        tracing::warn!(session_id = %sid, "Throttled autonomous AI Player fan-out due to burst rate");
        return;
    }
    let entries: Vec<SessionAiPlayerEntry> = state
        .ai_players
        .read()
        .await
        .get(sid)
        .map(|m| m.values().filter(|e| e.auto_respond).cloned().collect())
        .unwrap_or_default();

    if entries.is_empty() {
        return;
    }

    let prompt = format!(
        "Fellow party member {} just declared: \"{human_action_summary}\". Declare your character's complementary action or roll for this party turn.",
        human_actor.display_name
    );
    for entry in entries {
        trigger_ai_player_turn(state, session_id, &entry, &prompt, true).await;
    }
}
