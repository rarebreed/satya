//! WebSocket session handler (`/ws/session`), real-time chat routing, WebRTC signaling relay,
//! interaction dynamics ingestion, and live TTRPG task resolution.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::{
    Json,
    extract::{
        Query, State,
        ws::{CloseFrame, Message as WsMessage, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
};
use futures::{SinkExt, StreamExt};
use satya_schema::{
    AiTurnTriggerKind, ChannelContext, ChatMessageEvent, ClientWsPacket, IceCandidateType,
    InteractionDynamicsEvent, IssueWsTicketRequest, LifecycleEventType, MessageVisibility,
    ParticipantKind, ServerWsPacket, SessionMode, SessionRole, WS_CLOSE_SUPERSEDED,
    WebRtcTelemetryEvent, WsTicketKind, WsTicketResponse, subjects,
};
use satya_session_store::JoinTokenClaims;
use serde::Deserialize;
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::api_auth::{ApiError, AuthUser};
use crate::gm_api::{
    AiGmTurnTrigger, CascadeRollSpec, execute_cascade_roll_request, should_trigger_ai_gm_for_chat,
    should_trigger_ai_gm_for_roll, trigger_ai_gm_chat_reply,
};
use crate::player_ai_api::trigger_auto_ai_players_for_human_turn;
use crate::state::SignalingAppState;

/// Issues a short-lived (`30s`), single-use WebSocket upgrade ticket at `POST /api/ws/ticket`.
pub async fn issue_ws_ticket_handler(
    State(state): State<Arc<SignalingAppState>>,
    AuthUser(user): AuthUser,
    Json(req): Json<IssueWsTicketRequest>,
) -> Result<Json<WsTicketResponse>, ApiError> {
    let entry_kind = match req.parsed_kind() {
        Some(WsTicketKind::Notifications) => crate::state::WsTicketKind::Notifications(user),
        Some(WsTicketKind::Session) => {
            let jtok = req
                .join_token
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    ApiError::bad_request("join_token is required for session WS ticket")
                })?;
            let claims = state
                .auth
                .verify_join_token(jtok)
                .await
                .ok_or_else(|| ApiError::unauthorized("Invalid or expired join_token"))?;
            if claims.participant.user_id != user.user_id {
                return Err(ApiError::forbidden(
                    "join_token does not belong to authenticated user",
                ));
            }
            crate::state::WsTicketKind::Session {
                claims,
                join_token: jtok.to_string(),
            }
        }
        None => {
            return Err(ApiError::bad_request(
                "Unsupported WS ticket kind; use 'notifications' or 'session'",
            ));
        }
    };

    let ticket = satya_session_store::generate_secure_token("wst_");
    let now_us = chrono::Utc::now().timestamp_micros();
    let ttl_secs: i64 = 30;
    let expires_at_us = now_us + ttl_secs * 1_000_000;

    let mut guard = state.ws_tickets.write().await;
    if guard.len() > 1024 {
        guard.retain(|_, v| v.expires_at_us > now_us);
    }
    if guard.len() >= 16_384 {
        return Err(ApiError::too_many_requests(
            "Too many pending WebSocket tickets",
            None,
        ));
    }
    guard.insert(
        ticket.clone(),
        crate::state::WsTicketEntry {
            kind: entry_kind,
            expires_at_us,
        },
    );

    Ok(Json(WsTicketResponse {
        ticket,
        expires_in_secs: ttl_secs,
    }))
}

/// Query string parameters required when upgrading `/ws/session?ticket=...`.
#[derive(Debug, Default, Deserialize)]
pub struct WsConnectQuery {
    /// Single-use WebSocket ticket returned by `POST /api/ws/ticket`.
    pub ticket: Option<String>,
}

/// Consumes a single-use `session` WebSocket ticket from `state.ws_tickets`.
pub(crate) async fn consume_ws_session_ticket(
    state: &SignalingAppState,
    ticket_opt: Option<&str>,
) -> Result<(JoinTokenClaims, String), (StatusCode, &'static str)> {
    let Some(ticket_str) = ticket_opt.map(str::trim).filter(|s| !s.is_empty()) else {
        return Err((StatusCode::UNAUTHORIZED, "Missing WebSocket ticket"));
    };
    let now_us = chrono::Utc::now().timestamp_micros();
    let Some(entry) = state.ws_tickets.write().await.remove(ticket_str) else {
        return Err((StatusCode::UNAUTHORIZED, "Invalid or already used ticket"));
    };
    if entry.expires_at_us <= now_us {
        return Err((StatusCode::UNAUTHORIZED, "Expired WebSocket ticket"));
    }
    let crate::state::WsTicketKind::Session { claims, join_token } = entry.kind else {
        return Err((StatusCode::UNAUTHORIZED, "Invalid ticket kind"));
    };
    if state.auth.verify_join_token(&join_token).await.is_none() {
        return Err((StatusCode::UNAUTHORIZED, "Invalid or expired join_token"));
    }
    Ok((claims, join_token))
}

/// Upgrades an authenticated HTTP request at `GET /ws/session?ticket=...` to a full-duplex WebSocket.
pub async fn ws_session_handler(
    ws: WebSocketUpgrade,
    Query(query): Query<WsConnectQuery>,
    headers: HeaderMap,
    State(state): State<Arc<SignalingAppState>>,
) -> impl IntoResponse {
    if let Err(err_resp) = crate::security::verify_ws_origin(&headers) {
        return err_resp.into_response();
    }
    let (claims, join_token) =
        match consume_ws_session_ticket(&state, query.ticket.as_deref()).await {
            Ok(pair) => pair,
            Err(err_resp) => return err_resp.into_response(),
        };
    let open_count = {
        let guard = state.active_sockets.read().await;
        guard
            .values()
            .filter(|room| room.contains_key(&claims.participant.user_id))
            .count()
    };
    if open_count >= crate::state::MAX_WS_SOCKETS_PER_ACCOUNT {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            "Too many concurrent session WebSocket connections",
        )
            .into_response();
    }
    ws.max_message_size(256 * 1024)
        .max_frame_size(64 * 1024)
        .on_upgrade(move |socket| handle_ws_client(socket, claims, state, join_token))
}

async fn handle_ws_client(
    socket: WebSocket,
    claims: JoinTokenClaims,
    state: Arc<SignalingAppState>,
    join_token: String,
) {
    let (mut ws_tx, mut ws_rx) = socket.split();
    let (tx, mut rx) = mpsc::channel::<String>(crate::state::WS_OUTBOUND_CHANNEL_CAP);

    let session_id = claims.session_id.clone();
    let session_mode = claims.session_mode;
    let self_participant = claims.participant.clone();
    let user_id = self_participant.user_id.clone();
    let conn_id = state
        .next_conn_id
        .fetch_add(1, std::sync::atomic::Ordering::SeqCst);

    {
        let mut guard = state.active_sockets.write().await;
        let replaced_old = guard
            .entry(session_id.clone())
            .or_default()
            .insert(user_id.clone(), (conn_id, tx))
            .is_some();
        if replaced_old {
            tracing::debug!(
                session_id = %session_id,
                user_id = %user_id,
                conn_id,
                "Replaced existing session WebSocket for user"
            );
        }
    }

    let roster = state.auth.get_session_roster(&session_id).await;
    state.broadcast_roster_sync(&session_id, &roster).await;

    let (closed_tx, mut closed_rx) = tokio::sync::oneshot::channel::<()>();
    let state_for_close = state.clone();
    let sid_for_close = session_id.clone();
    let uid_for_close = user_id.clone();
    let forward_task = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if ws_tx.send(WsMessage::Text(msg)).await.is_err() {
                break;
            }
        }
        let close_frame = if state_for_close
            .has_active_ws_socket(&sid_for_close, &uid_for_close)
            .await
        {
            Some(CloseFrame {
                code: WS_CLOSE_SUPERSEDED,
                reason: Cow::Borrowed("Superseded by a newer connection to this session"),
            })
        } else {
            None
        };
        let _ = ws_tx.send(WsMessage::Close(close_frame)).await;
        let _ = closed_tx.send(());
    });

    let mut inbound_frames: VecDeque<Instant> = VecDeque::with_capacity(64);

    loop {
        let msg = tokio::select! {
            _ = &mut closed_rx => break,
            next = ws_rx.next() => match next {
                Some(Ok(m)) => m,
                _ => break,
            }
        };
        let now_inst = Instant::now();
        let cutoff = now_inst
            .checked_sub(Duration::from_secs(10))
            .unwrap_or(now_inst);
        while let Some(&front) = inbound_frames.front() {
            if front <= cutoff {
                inbound_frames.pop_front();
            } else {
                break;
            }
        }
        if inbound_frames.len() >= 80 {
            break;
        }
        inbound_frames.push_back(now_inst);

        let WsMessage::Text(text) = msg else {
            continue;
        };
        if text.len() > 256 * 1024 {
            continue;
        }
        let Ok(packet) = serde_json::from_str::<ClientWsPacket>(&text) else {
            continue;
        };

        let current_roster = state.auth.get_session_roster(&session_id).await;
        if !current_roster.iter().any(|p| p.user_id == user_id) {
            break;
        }

        match packet {
            ClientWsPacket::SendChat {
                visibility,
                recipient_user_ids,
                channel_context,
                body,
                composition_time_ms,
            } => {
                if body.len() > crate::security::MAX_WS_CHAT_BODY_BYTES {
                    state
                        .send_private_system_notice(
                            &session_id,
                            session_mode,
                            &self_participant,
                            std::slice::from_ref(&user_id),
                            "Message rejected: exceeds maximum allowed 16 KB size.",
                        )
                        .await;
                    continue;
                }
                if self_participant.role == SessionRole::Observer
                    && !observer_chat_allowed(channel_context, visibility, &body)
                {
                    state
                        .send_private_system_notice(
                            &session_id,
                            session_mode,
                            &self_participant,
                            std::slice::from_ref(&user_id),
                            "Observers may only send Public Out-Of-Character (OOC) messages and cannot whisper or declare In-Character actions (including embedded IC blocks).",
                        )
                        .await;
                    continue;
                }
                let (recipients, delivery_ids) = SignalingAppState::resolve_message_targets(
                    &self_participant,
                    visibility,
                    &recipient_user_ids,
                    &current_roster,
                );

                if let Ok(meta) = state.storage.registry().build_metadata(
                    state.next_seq(),
                    subjects::CHAT_MESSAGE,
                    1,
                    &session_id,
                    session_mode,
                ) {
                    let word_count = body.split_whitespace().count() as i32;
                    let char_count = body.chars().count() as i32;
                    let chat_event = ChatMessageEvent {
                        metadata: meta,
                        message_id: Uuid::now_v7().to_string(),
                        sender: self_participant.clone(),
                        visibility,
                        recipients,
                        channel_context,
                        reply_to_message_id: None,
                        body: body.clone(),
                        char_count,
                        word_count,
                        composition_time_ms,
                        is_edited: false,
                    };
                    state
                        .publish_chat_message(&session_id, &chat_event, &delivery_ids)
                        .await;

                    if session_mode == SessionMode::Ttrpg
                        && self_participant.participant_kind == ParticipantKind::Human
                        && self_participant.role != SessionRole::Observer
                    {
                        let state_clone = state.clone();
                        let session_id_clone = session_id.clone();
                        let self_part_clone = self_participant.clone();
                        let msg_id_clone = chat_event.message_id.clone();
                        let body_clone = body.clone();
                        let roster_clone = current_roster.clone();
                        let multi_human_players = current_roster
                            .iter()
                            .filter(|p| {
                                p.participant_kind == ParticipantKind::Human
                                    && p.role.is_player_actor()
                            })
                            .count()
                            >= 2;

                        if let Some(ai_gm) = current_roster
                            .iter()
                            .find(|p| p.role == SessionRole::AiGm)
                            .cloned()
                            && should_trigger_ai_gm_for_chat(
                                &current_roster,
                                &ai_gm,
                                visibility,
                                &recipient_user_ids,
                                channel_context,
                                &body,
                            )
                        {
                            tokio::spawn(async move {
                                state_clone.reset_ai_rally_counter(&session_id_clone).await;
                                trigger_ai_gm_chat_reply(
                                    &state_clone,
                                    AiGmTurnTrigger {
                                        session_id: &session_id_clone,
                                        session_mode,
                                        ai_gm: &ai_gm,
                                        triggering_player: &self_part_clone,
                                        trigger_event_id: &msg_id_clone,
                                        trigger_kind: AiTurnTriggerKind::Chat,
                                        visibility,
                                        channel_context: Some(channel_context),
                                        context_text: &body_clone,
                                        roster: &roster_clone,
                                    },
                                )
                                .await;
                                if self_part_clone.role.is_player_actor()
                                    && !multi_human_players
                                    && visibility == MessageVisibility::Public
                                    && chat_message_has_ic_content(channel_context, &body_clone)
                                {
                                    trigger_auto_ai_players_for_human_turn(
                                        &state_clone,
                                        &session_id_clone,
                                        &self_part_clone,
                                        &body_clone,
                                    )
                                    .await;
                                }
                            });
                        } else if visibility == MessageVisibility::Public
                            && ((self_participant.role.is_player_actor()
                                && chat_message_has_ic_content(channel_context, &body)
                                && (!multi_human_players
                                    || current_roster.iter().all(|p| p.role != SessionRole::AiGm)))
                                || (self_participant.role.is_human_gm_or_co_gm()
                                    && matches!(
                                        channel_context,
                                        ChannelContext::GmNarration | ChannelContext::InCharacter
                                    )))
                        {
                            tokio::spawn(async move {
                                state_clone.reset_ai_rally_counter(&session_id_clone).await;
                                trigger_auto_ai_players_for_human_turn(
                                    &state_clone,
                                    &session_id_clone,
                                    &self_part_clone,
                                    &body_clone,
                                )
                                .await;
                            });
                        }
                    }
                }
            }
            ClientWsPacket::WebrtcSignal {
                target_user_id,
                signal_kind,
                payload,
            } => {
                if payload.len() > crate::security::MAX_WS_WEBRTC_PAYLOAD_BYTES {
                    continue;
                }
                let remote_p = current_roster
                    .iter()
                    .find(|p| p.user_id == target_user_id)
                    .cloned();

                if let Ok(meta) = state.storage.registry().build_metadata(
                    state.next_seq(),
                    subjects::WEBRTC_TELEMETRY,
                    1,
                    &session_id,
                    session_mode,
                ) {
                    let tel_ev = WebRtcTelemetryEvent {
                        metadata: meta,
                        local_participant: self_participant.clone(),
                        remote_participant: remote_p,
                        event_kind: signal_kind,
                        ice_candidate_type: Some(IceCandidateType::Host),
                        rtt_ms: Some(4.2),
                        jitter_ms: Some(0.8),
                        packet_loss_rate: Some(0.0),
                        available_outgoing_bitrate_bps: Some(2_500_000),
                        audio_muted: false,
                        video_muted: false,
                    };
                    let _ = state.storage.log_webrtc_telemetry(&tel_ev).await;
                }

                state
                    .send_packet_to_users(
                        &session_id,
                        &[target_user_id],
                        &ServerWsPacket::WebrtcSignal {
                            from_participant: self_participant.clone(),
                            signal_kind,
                            payload,
                        },
                    )
                    .await;
            }
            ClientWsPacket::WebrtcTelemetry {
                target_user_id,
                event_kind,
                audio_muted,
                video_muted,
            } => {
                let remote_p = target_user_id
                    .and_then(|uid| current_roster.iter().find(|p| p.user_id == uid).cloned());
                if let Ok(meta) = state.storage.registry().build_metadata(
                    state.next_seq(),
                    subjects::WEBRTC_TELEMETRY,
                    1,
                    &session_id,
                    session_mode,
                ) {
                    let tel_ev = WebRtcTelemetryEvent {
                        metadata: meta,
                        local_participant: self_participant.clone(),
                        remote_participant: remote_p,
                        event_kind,
                        ice_candidate_type: Some(IceCandidateType::Host),
                        rtt_ms: Some(3.5),
                        jitter_ms: Some(0.5),
                        packet_loss_rate: Some(0.0),
                        available_outgoing_bitrate_bps: Some(3_000_000),
                        audio_muted,
                        video_muted,
                    };
                    let _ = state.storage.log_webrtc_telemetry(&tel_ev).await;
                }
            }
            ClientWsPacket::InteractionDynamics {
                turn_type,
                duration_ms,
                rms_energy_mean,
                rms_energy_peak,
                pitch_hz_estimate,
                preceding_silence_ms,
            } => {
                if let Ok(meta) = state.storage.registry().build_metadata(
                    state.next_seq(),
                    subjects::INTERACTION_DYNAMICS,
                    1,
                    &session_id,
                    session_mode,
                ) {
                    let dyn_ev = InteractionDynamicsEvent {
                        metadata: meta,
                        speaker: self_participant.clone(),
                        turn_type,
                        duration_ms,
                        rms_energy_mean,
                        rms_energy_peak,
                        pitch_hz_estimate,
                        overlapped_participants: Vec::new(),
                        preceding_silence_ms,
                        dominance_ratio: 1.0 / (current_roster.len().max(1) as f32),
                    };
                    let _ = state.storage.log_interaction_dynamics(&dyn_ev).await;
                }
            }
            ClientWsPacket::RollTtrpgTask {
                skill_name,
                skill_level,
                control_c,
                internal_mod,
                known_tool_mod,
                external_mod,
                delta_over,
                gm_resistance_mode,
                tie_rule,
                carry_mode,
                botch_rule,
                combat_stance,
                fatigue_level,
                wound_shock_index,
                combat_technique,
                tempo_pool,
                control_pool,
                force_pool,
            } => {
                let clean_skill: String = skill_name.trim().chars().take(128).collect();
                if clean_skill.is_empty() {
                    continue;
                }
                if self_participant.role == SessionRole::Observer {
                    state
                        .send_private_system_notice(
                            &session_id,
                            session_mode,
                            &self_participant,
                            std::slice::from_ref(&user_id),
                            "Observers are in read-only spectator mode and cannot roll TTRPG task checks as active PCs.",
                        )
                        .await;
                    continue;
                }

                if let Ok(summary) = execute_cascade_roll_request(
                    &state,
                    CascadeRollSpec {
                        session_id: &session_id,
                        session_mode,
                        actor: self_participant.clone(),
                        target_participants: Vec::new(),
                        roster: &current_roster,
                        active_map: None,
                        skill_name: clean_skill.clone(),
                        pool_size: skill_level,
                        attribute_tn: control_c,
                        internal_mod,
                        known_tool_mod,
                        difficulty_rating: external_mod,
                        delta_over,
                        gm_resistance_mode,
                        tie_rule,
                        carry_mode,
                        botch_rule,
                        combat_stance,
                        fatigue_level,
                        wound_shock_index,
                        combat_technique: combat_technique.as_deref(),
                        tempo_pool,
                        control_pool,
                        force_pool,
                        notes: None,
                        visibility_override: Some(MessageVisibility::Public),
                        mechanic_type_override: None,
                        include_step_breakdown: true,
                    },
                )
                .await
                    && let Some(ai_gm) = current_roster
                        .iter()
                        .find(|p| p.role == SessionRole::AiGm)
                        .cloned()
                    && should_trigger_ai_gm_for_roll(&current_roster)
                {
                    let mech_ev = summary.mech_ev;
                    let cp = summary.contested_params;
                    let narration = format!(
                        "[Satya Simulation] {} attempted '{}' (Skill N={}, Control C={}, Δtool={:+}, Δext={:+}, TN_P={}, TN_GM={}, Δint={:+}, Carry={}) -> {:?} ({} successes). {} Action Count Cost: {} ticks.",
                        self_participant.display_name,
                        clean_skill,
                        cp.player.skill_level,
                        cp.player.control_c,
                        summary.tool_mod,
                        summary.ext_mod,
                        cp.player.tn_eff(),
                        cp.gm.tn_eff(),
                        summary.int_mod,
                        cp.player.carry_mode,
                        mech_ev.outcome_tier,
                        mech_ev.successes_counted,
                        mech_ev.notes.as_deref().unwrap_or(""),
                        mech_ev.action_count_cost.unwrap_or(10)
                    );
                    let state_clone = state.clone();
                    let session_id_clone = session_id.clone();
                    let self_part_clone = self_participant.clone();
                    let ev_id_clone = mech_ev.metadata.event_id.clone();
                    let roster_clone = current_roster.clone();
                    tokio::spawn(async move {
                        state_clone.reset_ai_rally_counter(&session_id_clone).await;
                        trigger_ai_gm_chat_reply(
                            &state_clone,
                            AiGmTurnTrigger {
                                session_id: &session_id_clone,
                                session_mode,
                                ai_gm: &ai_gm,
                                triggering_player: &self_part_clone,
                                trigger_event_id: &ev_id_clone,
                                trigger_kind: AiTurnTriggerKind::Mechanics,
                                visibility: MessageVisibility::Public,
                                channel_context: Some(ChannelContext::InCharacter),
                                context_text: &narration,
                                roster: &roster_clone,
                            },
                        )
                        .await;
                        if self_part_clone.role.is_player_actor()
                            && roster_clone
                                .iter()
                                .filter(|p| {
                                    p.participant_kind == ParticipantKind::Human
                                        && p.role.is_player_actor()
                                })
                                .count()
                                < 2
                        {
                            trigger_auto_ai_players_for_human_turn(
                                &state_clone,
                                &session_id_clone,
                                &self_part_clone,
                                &narration,
                            )
                            .await;
                        }
                    });
                }
            }
            ClientWsPacket::LeaveSession { reason } => {
                let disc_reason =
                    reason.unwrap_or_else(|| "User disconnected from session".to_string());
                let _ = state
                    .unregister_ws_socket(&session_id, &user_id, conn_id)
                    .await;
                if let Some(summary) = state.auth.leave_session(&session_id, &user_id).await {
                    state
                        .process_session_disconnect(
                            &summary,
                            LifecycleEventType::ParticipantLeft,
                            &disc_reason,
                        )
                        .await;
                }
                break;
            }
        }
    }

    forward_task.abort();
    if state
        .unregister_ws_socket(&session_id, &user_id, conn_id)
        .await
        && let Some(summary) = state
            .auth
            .leave_session_with_options(&session_id, &user_id, false, Some(&join_token))
            .await
    {
        if summary.has_active_ai_players {
            let grace_state = state.clone();
            let grace_sid = session_id.clone();
            let grace_uid = user_id.clone();
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                if !grace_state
                    .has_active_ws_socket(&grace_sid, &grace_uid)
                    .await
                {
                    grace_state
                        .auth
                        .scrub_sponsor_byok_key_if_absent(&grace_sid, &grace_uid)
                        .await;
                }
            });
        }
        state
            .process_session_disconnect(
                &summary,
                LifecycleEventType::ParticipantDisconnected,
                "WebSocket connection closed",
            )
            .await;
    }
}

pub(crate) fn observer_chat_allowed(
    channel_context: ChannelContext,
    visibility: MessageVisibility,
    body: &str,
) -> bool {
    channel_context == ChannelContext::OutOfCharacter
        && visibility == MessageVisibility::Public
        && !satya_rules_book::inspect_embedded_chat_channels(body).has_embedded_ic
}

pub(crate) fn chat_message_has_ic_content(channel_context: ChannelContext, body: &str) -> bool {
    let summary = satya_rules_book::inspect_embedded_chat_channels(body);
    summary.has_embedded_ic
        || (channel_context == ChannelContext::InCharacter
            && (summary.has_outer_text || !summary.has_embedded_ooc))
}
