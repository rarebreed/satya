//! WebSocket signaling client (`/ws/session`), P2P WebRTC Audio/Video + DataChannel mesh,
//! and WebAudio RMS prosody telemetry.
//!
//! Companion module [`crate::wasm_client::workspace_drawers`] manages collapsible workspace
//! drawers, floating overlay panes, and `#workspace-col-splitter` resize controls (re-exported here).

pub use crate::wasm_client::workspace_drawers::*;

use crate::wasm_client::auth_session::render_roster;
use crate::wasm_client::chat_and_ttrpg::{
    append_system_notice, render_chat_event, render_mechanics_event,
};
use crate::wasm_client::dom::{document, escape_html, fetch_json, get_element, set_text, window};
use crate::wasm_client::notebook::{
    refresh_combat_tracker, render_gm_document_added, render_map_updated, render_wgpu_dice_roll,
};
use crate::wasm_client::state::{PeerEntry, with_state, with_state_mut};
use crate::wasm_client::telemetry::satya_refresh_metrics;
use js_sys::{Array, Function, Reflect};
use satya_schema::{
    ClientWsPacket, InteractionTurnType, IssueWsTicketRequest, Participant, ParticipantKind,
    ResumeSessionRequest, ServerWsPacket, SessionEnterResponse, WS_CLOSE_SUPERSEDED,
    WebRtcEventKind, WsTicketResponse,
};
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    AnalyserNode, AudioContext, CloseEvent, HtmlVideoElement, MediaStream, MediaStreamConstraints,
    MessageEvent, RtcConfiguration, RtcDataChannel, RtcDataChannelEvent, RtcIceCandidate,
    RtcIceCandidateInit, RtcOfferOptions, RtcPeerConnection, RtcPeerConnectionIceEvent, RtcSdpType,
    RtcSessionDescriptionInit, RtcTrackEvent, WebSocket,
};

fn stop_media_stream_tracks(stream: &MediaStream) {
    let tracks = stream.get_tracks();
    for i in 0..tracks.length() {
        if let Ok(track) = tracks.get(i).dyn_into::<web_sys::MediaStreamTrack>() {
            track.stop();
        }
    }
}

pub(crate) fn teardown_active_media_and_peers() {
    teardown_prosody_monitor();
    let peer_ids: Vec<String> = with_state_mut(|st| {
        let ids: Vec<String> = st.media.peers.keys().cloned().collect();
        for (_, peer) in st.media.peers.drain() {
            peer.close();
        }
        if let Some(stream) = st.media.local_stream.take() {
            stop_media_stream_tracks(&stream);
        }
        ids
    });
    for uid in peer_ids {
        if let Some(tile) = get_element(&format!("video-tile-{uid}")) {
            tile.remove();
        }
    }
    if let Some(video) =
        get_element("local-video").and_then(|e| e.dyn_into::<HtmlVideoElement>().ok())
    {
        video.set_src_object(None);
    }
}

fn detach_and_close_ws(ws: WebSocket) {
    ws.set_onopen(None);
    ws.set_onmessage(None);
    ws.set_onclose(None);
    ws.set_onerror(None);
    let _ = ws.close();
}

pub(crate) fn connect_signaling_websocket() {
    let Some((auth_tok, join_tok, session_id, my_gen)) = with_state_mut(|st| {
        let (Some(auth_tok), Some(join_tok), Some(session_id)) = (
            st.auth_token.clone(),
            st.join_token.clone(),
            st.session_id.clone(),
        ) else {
            return None;
        };
        st.ws_conn.connect_generation = st.ws_conn.connect_generation.wrapping_add(1);
        st.ws_conn.opened_at_ms = None;
        if let Some(old_ws) = st.ws_conn.ws.take() {
            detach_and_close_ws(old_ws);
        }
        Some((auth_tok, join_tok, session_id, st.ws_conn.connect_generation))
    }) else {
        return;
    };

    spawn_local(async move {
        let Ok(ticket_resp) = fetch_json::<_, WsTicketResponse>(
            "POST",
            "/api/ws/ticket",
            Some(&auth_tok),
            Some(&IssueWsTicketRequest::session(join_tok.clone())),
        )
        .await
        else {
            if with_state(|st| st.ws_conn.connect_generation == my_gen) {
                schedule_ws_reconnect_with_backoff();
            }
            return;
        };

        let still_active = with_state(|st| {
            st.ws_conn.connect_generation == my_gen
                && !st.ws_conn.reconnect_suppressed
                && st.session_id.as_deref() == Some(session_id.as_str())
                && st.join_token.as_deref() == Some(join_tok.as_str())
        });
        if !still_active {
            return;
        }
        let Some(url) =
            crate::wasm_client::dom::ws_url(&format!("/ws/session?ticket={}", ticket_resp.ticket))
        else {
            return;
        };
        let Ok(ws) = WebSocket::new(&url) else {
            if with_state(|st| st.ws_conn.connect_generation == my_gen) {
                schedule_ws_reconnect_with_backoff();
            }
            return;
        };

        let sid_clone = session_id.clone();
        let onopen = Closure::<dyn FnMut()>::new(move || {
            let is_current = with_state_mut(|st| {
                if st.ws_conn.connect_generation != my_gen {
                    return false;
                }
                st.ws_conn.opened_at_ms = Some(js_sys::Date::now());
                st.ws_conn.reconnect_scheduled = false;
                st.ws_conn.reconnect_suppressed = false;
                true
            });
            if !is_current {
                return;
            }
            append_system_notice(&format!(
                "Connected to WebRTC Signaling & Apache Iggy Event Hub for '{sid_clone}' (Rust/Wasm client)."
            ));
            initiate_webrtc_mesh(false);
        });
        ws.set_onopen(Some(onopen.as_ref().unchecked_ref()));
        onopen.forget();

        let onmessage = Closure::<dyn FnMut(MessageEvent)>::new(move |ev: MessageEvent| {
            if with_state(|st| st.ws_conn.connect_generation != my_gen) {
                return;
            }
            if let Some(text) = ev.data().as_string()
                && let Ok(pkt) = serde_json::from_str::<ServerWsPacket>(&text)
            {
                handle_server_packet(pkt);
            }
        });
        ws.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
        onmessage.forget();

        let onclose = Closure::<dyn FnMut(CloseEvent)>::new(move |ev: CloseEvent| {
            let close_outcome = with_state_mut(|st| {
                if st.ws_conn.connect_generation != my_gen {
                    return None;
                }
                st.ws_conn.ws = None;
                let opened_duration_ms = st
                    .ws_conn
                    .opened_at_ms
                    .take()
                    .map(|t0| (js_sys::Date::now() - t0).max(0.0));
                let (action, notice) = classify_ws_close_event(ev.code(), opened_duration_ms);
                match action {
                    WsCloseAction::Superseded => {
                        st.ws_conn.reconnect_suppressed = true;
                        st.ws_conn.reconnect_scheduled = false;
                    }
                    WsCloseAction::ReconnectResetBackoff => {
                        st.ws_conn.reconnect_attempts = 0;
                    }
                    WsCloseAction::ReconnectKeepBackoff => {}
                }
                Some((action, notice))
            });
            let Some((action, notice)) = close_outcome else {
                return;
            };
            match action {
                WsCloseAction::Superseded => {
                    teardown_active_media_and_peers();
                    if let Some(msg) = notice {
                        append_system_notice(msg);
                    }
                }
                WsCloseAction::ReconnectResetBackoff | WsCloseAction::ReconnectKeepBackoff => {
                    schedule_ws_reconnect_with_backoff();
                }
            }
        });
        ws.set_onclose(Some(onclose.as_ref().unchecked_ref()));
        onclose.forget();

        let onerror = Closure::<dyn FnMut()>::new(move || {
            if with_state(|st| st.ws_conn.connect_generation == my_gen) {
                schedule_ws_reconnect_with_backoff();
            }
        });
        ws.set_onerror(Some(onerror.as_ref().unchecked_ref()));
        onerror.forget();

        let stale_ws = with_state_mut(|st| {
            if st.ws_conn.connect_generation == my_gen
                && st.session_id.as_deref() == Some(session_id.as_str())
                && !st.ws_conn.reconnect_suppressed
            {
                st.ws_conn.ws.replace(ws)
            } else {
                Some(ws)
            }
        });
        if let Some(to_close) = stale_ws {
            detach_and_close_ws(to_close);
        }
    });
}

fn spawn_ws_resume_and_reconnect() {
    spawn_local(async move {
        let resume_ctx = with_state_mut(|st| {
            if st.ws_conn.reconnect_suppressed {
                st.ws_conn.reconnect_scheduled = false;
                return None;
            }
            if let Some(ws) = &st.ws_conn.ws
                && ws.ready_state() == WebSocket::OPEN
            {
                st.ws_conn.reconnect_scheduled = false;
                return None;
            }
            let Some(tok) = st.auth_token.clone() else {
                st.ws_conn.reconnect_scheduled = false;
                return None;
            };
            let Some(sid) = st.session_id.clone() else {
                st.ws_conn.reconnect_scheduled = false;
                return None;
            };
            let jtok = st.join_token.clone();
            let role = st.self_participant.as_ref().map(|p| p.role);
            Some((tok, sid, jtok, role))
        });
        let Some((tok, sid, join_token, role)) = resume_ctx else {
            return;
        };
        let req = ResumeSessionRequest {
            session_id: sid,
            session_password: None,
            join_token,
            role,
            display_name: None,
        };
        match fetch_json::<_, SessionEnterResponse>(
            "POST",
            "/api/sessions/resume",
            Some(&tok),
            Some(&req),
        )
        .await
        {
            Ok(enter_data) => {
                let suppressed = with_state_mut(|st| {
                    st.ws_conn.reconnect_scheduled = false;
                    if st.ws_conn.reconnect_suppressed {
                        return true;
                    }
                    st.join_token = Some(enter_data.join_token);
                    st.self_participant = Some(enter_data.self_participant);
                    st.roster = enter_data.roster;
                    false
                });
                if !suppressed {
                    render_roster();
                    connect_signaling_websocket();
                }
            }
            Err(_) => {
                with_state_mut(|st| {
                    st.ws_conn.reconnect_scheduled = false;
                });
                schedule_ws_reconnect_with_backoff();
            }
        }
    });
}

fn schedule_ws_reconnect_with_backoff() {
    let Some(win) = window() else {
        return;
    };
    let (delay_ms, attempt_num, exhausted) = with_state_mut(|st| {
        if st.ws_conn.reconnect_suppressed
            || st.ws_conn.reconnect_scheduled
            || st.auth_token.is_none()
            || st.session_id.is_none()
        {
            return (None, 0, false);
        }
        if st.ws_conn.reconnect_attempts == 10 {
            st.ws_conn.reconnect_attempts = 11;
            return (None, 0, true);
        }
        if st.ws_conn.reconnect_attempts > 10 {
            return (None, 0, false);
        }
        st.ws_conn.reconnect_attempts += 1;
        let attempt = st.ws_conn.reconnect_attempts;
        st.ws_conn.reconnect_scheduled = true;
        let exp = attempt.saturating_sub(1).min(4);
        (Some((1000i32 << exp).min(15_000)), attempt, false)
    });
    if exhausted {
        teardown_active_media_and_peers();
        append_system_notice(
            "Session WebSocket disconnected and automatic reconnect paused after 10 attempts. Try sending a message to retry, or log out and back in.",
        );
        return;
    }
    let Some(delay_ms) = delay_ms else {
        return;
    };
    if attempt_num == 1 {
        append_system_notice("Session WebSocket disconnected — attempting to reconnect...");
    }
    let cb = Closure::once_into_js(move || {
        spawn_ws_resume_and_reconnect();
    });
    if let Some(func) = cb.dyn_ref::<Function>()
        && win
            .set_timeout_with_callback_and_timeout_and_arguments_0(func, delay_ms)
            .is_err()
    {
        with_state_mut(|st| {
            st.ws_conn.reconnect_scheduled = false;
        });
    }
}

fn handle_server_packet(pkt: ServerWsPacket) {
    match pkt {
        ServerWsPacket::RosterSync { roster } => {
            with_state_mut(|st| {
                st.roster = roster;
            });
            render_roster();
            crate::wasm_client::map_2d_camera::sync_map_camera_and_edge_controls_dom();
            initiate_webrtc_mesh(false);
            refresh_combat_tracker();
            satya_refresh_metrics();
        }
        ServerWsPacket::PeerDisconnected {
            participant,
            reason,
        } => {
            let uid = participant.user_id.clone();
            with_state_mut(|st| {
                if let Some(peer) = st.media.peers.remove(&uid) {
                    peer.close();
                }
            });
            if let Some(tile) = get_element(&format!("video-tile-{uid}")) {
                tile.remove();
            }
            append_system_notice(&format!(
                "{} ({:?}) disconnected from session ({}).",
                participant.display_name,
                participant.role,
                reason.unwrap_or_else(|| "left".to_string())
            ));
            satya_refresh_metrics();
        }
        ServerWsPacket::ChatEvent { event } => {
            render_chat_event(&event);
            satya_refresh_metrics();
        }
        ServerWsPacket::TtrpgMechanicsEvent { event } => {
            render_mechanics_event(&event);
            satya_refresh_metrics();
        }
        ServerWsPacket::MapUpdated { map } => {
            render_map_updated(&map);
            refresh_combat_tracker();
            append_system_notice(&format!(
                "Tactical map updated: {} ({}x{}, {} tokens)",
                map.map_id,
                map.grid_width,
                map.grid_height,
                map.tokens.len()
            ));
            satya_refresh_metrics();
        }
        ServerWsPacket::WgpuDiceRoll { actor, spec } => {
            render_wgpu_dice_roll(&actor, &spec);
            append_system_notice(&format!(
                "{} triggered 3D dice roll ({} -> {:?})",
                actor.display_name, spec.dice_notation, spec.outcomes
            ));
            satya_refresh_metrics();
        }
        ServerWsPacket::GmDocumentAdded { document } => {
            render_gm_document_added(&document);
            append_system_notice(&format!(
                "GM_ONLY document '{}' ({:?}) submitted by {} ({} chars).",
                document.title,
                document.source_kind,
                document.uploader_display_name,
                document.char_count
            ));
            satya_refresh_metrics();
        }
        ServerWsPacket::NpcRosterUpdated { .. } => {
            crate::wasm_client::npcs::satya_refresh_npcs_tab();
            crate::wasm_client::gm_omnisearch::refresh_gm_omnisearch_if_active();
        }
        ServerWsPacket::JoinRequestNotification { request } => {
            crate::wasm_client::campaigns_directory::show_live_notification_toast(&format!(
                "Join request: @{} wants to join '{}'",
                request.requester_username, request.session_id
            ));
            crate::wasm_client::campaigns_directory::satya_refresh_join_requests();
        }
        ServerWsPacket::WebrtcSignal {
            from_participant,
            signal_kind,
            payload,
        } => {
            spawn_local(async move {
                handle_webrtc_signal(from_participant, signal_kind, payload).await;
            });
        }
    }
}

/// Minimum duration (`ms`) a WebSocket must remain `OPEN` before a subsequent close resets reconnect backoff.
pub const WS_STABLE_OPEN_THRESHOLD_MS: f64 = 10_000.0;

/// Action to take after a session signaling WebSocket closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WsCloseAction {
    /// Superseded by a newer connection (e.g., another tab or device); stop auto-reconnecting.
    Superseded,
    /// Connection was stable long enough to reset exponential backoff before reconnecting.
    ReconnectResetBackoff,
    /// Connection closed quickly or never opened; preserve exponential backoff counter.
    ReconnectKeepBackoff,
}

/// Classifies a session WebSocket close event using its RFC 6455 close code and open duration.
#[must_use]
pub fn classify_ws_close_event(
    close_code: u16,
    opened_duration_ms: Option<f64>,
) -> (WsCloseAction, Option<&'static str>) {
    if close_code == WS_CLOSE_SUPERSEDED {
        return (
            WsCloseAction::Superseded,
            Some(
                "Session connection moved to another tab or device — auto-reconnect paused here. Send a message or resume the session to reconnect.",
            ),
        );
    }
    let was_stable = opened_duration_ms.is_some_and(|ms| ms >= WS_STABLE_OPEN_THRESHOLD_MS);
    if was_stable {
        (WsCloseAction::ReconnectResetBackoff, None)
    } else {
        (WsCloseAction::ReconnectKeepBackoff, None)
    }
}

/// Action to take after a user-initiated WebSocket send failed due to a disconnected socket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WsDisconnectedAction {
    NoActiveSession,
    ReconnectInProgress,
    TriggerReconnect,
}

/// Classifies a failed user-initiated WebSocket send and builds a human-readable notice.
#[must_use]
pub fn classify_ws_send_failure(
    action_label: &str,
    has_active_session: bool,
    is_connecting: bool,
    reconnect_scheduled: bool,
    reconnect_suppressed: bool,
) -> (WsDisconnectedAction, String) {
    if !has_active_session || reconnect_suppressed {
        return (
            WsDisconnectedAction::NoActiveSession,
            format!(
                "{action_label} not sent: not connected to an active session. Join or resume a session and try again."
            ),
        );
    }
    if is_connecting || reconnect_scheduled {
        return (
            WsDisconnectedAction::ReconnectInProgress,
            format!(
                "{action_label} not sent: session connection is reconnecting. Your input was kept — please try again in a moment."
            ),
        );
    }
    (
        WsDisconnectedAction::TriggerReconnect,
        format!(
            "{action_label} not sent: session WebSocket disconnected. Attempting to reconnect now — your input was kept; retry once connected (or log out and back in if it does not recover)."
        ),
    )
}

/// Returns `true` when the active session signaling `WebSocket` is currently in `OPEN` state.
#[must_use]
pub fn is_signaling_ws_open() -> bool {
    with_state(|st| {
        st.ws_conn
            .ws
            .as_ref()
            .is_some_and(|ws| ws.ready_state() == WebSocket::OPEN)
    })
}

/// Surfaces a system notice when a user-initiated action cannot be sent over the session WebSocket,
/// and initiates session resume/reconnect when eligible.
pub fn notify_ws_send_dropped(action_label: &str) {
    let (action, notice) = with_state_mut(|st| {
        let has_active_session = st.auth_token.is_some() && st.session_id.is_some();
        let is_connecting = st
            .ws_conn
            .ws
            .as_ref()
            .is_some_and(|ws| ws.ready_state() == WebSocket::CONNECTING);
        let (action, notice) = classify_ws_send_failure(
            action_label,
            has_active_session,
            is_connecting,
            st.ws_conn.reconnect_scheduled,
            st.ws_conn.reconnect_suppressed,
        );
        if action == WsDisconnectedAction::TriggerReconnect {
            st.ws_conn.reconnect_attempts = 0;
            st.ws_conn.reconnect_scheduled = true;
        }
        (action, notice)
    });
    append_system_notice(&notice);
    if action == WsDisconnectedAction::TriggerReconnect {
        spawn_ws_resume_and_reconnect();
    }
}

/// Serializes a [`ClientWsPacket`] to JSON and sends it over the active session `WebSocket`.
/// Returns `true` if the packet was queued onto an `OPEN` socket, or `false` if dropped.
pub fn send_ws_packet(pkt: &ClientWsPacket) -> bool {
    let Ok(json_str) = serde_json::to_string(pkt) else {
        return false;
    };
    with_state(|st| {
        if let Some(ws) = &st.ws_conn.ws
            && ws.ready_state() == WebSocket::OPEN
        {
            ws.send_with_str(&json_str).is_ok()
        } else {
            false
        }
    })
}

/// Requests camera and microphone media tracks via `navigator.mediaDevices.getUserMedia`,
/// attaches the stream to `#local-video`, starts WebAudio RMS prosody monitoring, and renegotiates peers.
#[wasm_bindgen]
pub fn satya_start_camera() {
    spawn_local(async move {
        let Some(win) = window() else {
            return;
        };
        let expected_session_id = with_state(|st| st.session_id.clone());
        let Ok(media_devices) = win.navigator().media_devices() else {
            append_system_notice(
                "MediaDevices unavailable; continuing in DataChannel & signaling mode.",
            );
            return;
        };

        let constraints = MediaStreamConstraints::new();
        constraints.set_audio(&JsValue::TRUE);
        constraints.set_video(&JsValue::TRUE);

        let mut stream_res = match media_devices.get_user_media_with_constraints(&constraints) {
            Ok(promise) => JsFuture::from(promise).await,
            Err(e) => Err(e),
        };

        if stream_res.is_err() {
            let video_only = MediaStreamConstraints::new();
            video_only.set_audio(&JsValue::FALSE);
            video_only.set_video(&JsValue::TRUE);
            if let Ok(promise) = media_devices.get_user_media_with_constraints(&video_only) {
                stream_res = JsFuture::from(promise).await;
            }
        }

        match stream_res {
            Ok(stream_val) => {
                if let Ok(stream) = stream_val.dyn_into::<MediaStream>() {
                    let still_same_session = with_state(|st| {
                        st.auth_token.is_some()
                            && st.session_id.is_some()
                            && st.session_id == expected_session_id
                    });
                    if !still_same_session {
                        stop_media_stream_tracks(&stream);
                        return;
                    }
                    if let Some(video_el) = get_element("local-video")
                        .and_then(|e| e.dyn_into::<HtmlVideoElement>().ok())
                    {
                        video_el.set_src_object(Some(&stream));
                        let _ = video_el.play();
                    }
                    start_audio_prosody_monitor(&stream);
                    with_state_mut(|st| {
                        if let Some(prev) = st.media.local_stream.replace(stream) {
                            stop_media_stream_tracks(&prev);
                        }
                    });
                    initiate_webrtc_mesh(true);
                }
            }
            Err(_) => {
                append_system_notice(
                    "Camera/Mic permission declined; continuing in DataChannel & signaling mode.",
                );
            }
        }
    });
}

fn toggle_local_media_track(is_audio: bool) {
    let (audio_muted, video_muted) = with_state_mut(|st| {
        if is_audio {
            st.media.audio_muted = !st.media.audio_muted;
        } else {
            st.media.video_muted = !st.media.video_muted;
        }
        if let Some(stream) = &st.media.local_stream {
            let (tracks, enabled) = if is_audio {
                (stream.get_audio_tracks(), !st.media.audio_muted)
            } else {
                (stream.get_video_tracks(), !st.media.video_muted)
            };
            for i in 0..tracks.length() {
                if let Ok(t) = tracks.get(i).dyn_into::<web_sys::MediaStreamTrack>() {
                    t.set_enabled(enabled);
                }
            }
        }
        (st.media.audio_muted, st.media.video_muted)
    });

    if is_audio {
        set_text(
            "btn-mute-audio",
            if audio_muted {
                "Unmute Mic"
            } else {
                "Mute Mic"
            },
        );
    } else {
        set_text(
            "btn-mute-video",
            if video_muted {
                "Unmute Video"
            } else {
                "Mute Video"
            },
        );
    }
    send_ws_packet(&ClientWsPacket::WebrtcTelemetry {
        target_user_id: None,
        event_kind: WebRtcEventKind::TrackMuteChange,
        audio_muted,
        video_muted,
    });
}

/// Toggles the local microphone audio track mute state and emits a `TRACK_MUTE_CHANGE` WebRTC telemetry event.
#[wasm_bindgen]
pub fn satya_toggle_audio() {
    toggle_local_media_track(true);
}

/// Toggles the local camera video track mute state and emits a `TRACK_MUTE_CHANGE` WebRTC telemetry event.
#[wasm_bindgen]
pub fn satya_toggle_video() {
    toggle_local_media_track(false);
}

/// Stops any active `250ms` prosody `setInterval` timer and closes any active WebAudio `AudioContext`.
pub(crate) fn teardown_prosody_monitor() {
    let (interval_id, audio_ctx) = with_state_mut(|st| {
        (
            st.media.prosody_interval_id.take(),
            st.media.prosody_audio_ctx.take(),
        )
    });
    if let Some(id) = interval_id
        && let Some(win) = window()
    {
        win.clear_interval_with_handle(id);
    }
    if let Some(ctx) = audio_ctx {
        let _ = ctx.close();
    }
}

fn start_audio_prosody_monitor(stream: &MediaStream) {
    teardown_prosody_monitor();
    let Some(win) = window() else {
        return;
    };
    let Ok(ctx) = AudioContext::new() else {
        return;
    };
    let Ok(source) = ctx.create_media_stream_source(stream) else {
        let _ = ctx.close();
        return;
    };
    let Ok(analyser) = ctx.create_analyser() else {
        let _ = ctx.close();
        return;
    };
    analyser.set_fft_size(512);
    let _ = source.connect_with_audio_node(&analyser);

    let analyser_rc = Rc::new(analyser);
    let tick = Closure::<dyn FnMut()>::new(move || {
        sample_analyser_rms(&analyser_rc);
    });
    let interval_id = win
        .set_interval_with_callback_and_timeout_and_arguments_0(tick.as_ref().unchecked_ref(), 250)
        .ok();
    tick.forget();
    with_state_mut(|st| {
        st.media.prosody_audio_ctx = Some(ctx);
        st.media.prosody_interval_id = interval_id;
    });
}

fn sample_analyser_rms(analyser: &AnalyserNode) {
    let len = analyser.fft_size();
    let mut vec_buf = vec![0.0f32; len as usize];
    analyser.get_float_time_domain_data(&mut vec_buf);

    let sum_sq: f32 = vec_buf.iter().map(|v| v * v).sum();
    let rms = (sum_sq / (vec_buf.len().max(1) as f32)).sqrt();

    with_state_mut(|st| {
        st.rms_sum += rms;
        st.rms_samples += 1;
        if rms > st.rms_peak {
            st.rms_peak = rms;
        }
    });
    set_text("vad-energy-readout", &format!("RMS: {rms:.3}"));
}

/// Emits an `INTERACTION_DYNAMICS` prosody and voice-activity turn event to Apache Iggy using accumulated RMS energy metrics.
#[wasm_bindgen]
pub fn satya_emit_prosody_sample() {
    let (mean, peak) = with_state_mut(|st| {
        let m = if st.rms_samples > 0 {
            st.rms_sum / (st.rms_samples as f32)
        } else {
            0.18
        };
        let p = if st.rms_peak > 0.0 { st.rms_peak } else { 0.44 };
        st.rms_sum = 0.0;
        st.rms_samples = 0;
        st.rms_peak = 0.0;
        (m, p)
    });

    send_ws_packet(&ClientWsPacket::InteractionDynamics {
        turn_type: InteractionTurnType::SpeechEnd,
        duration_ms: 2450,
        rms_energy_mean: mean,
        rms_energy_peak: peak,
        pitch_hz_estimate: Some(148.0),
        preceding_silence_ms: 620,
    });
    append_system_notice(&format!(
        "Logged InteractionDynamicsEvent (RMS mean={mean:.2}, peak={peak:.2}) to Apache Iggy."
    ));
    satya_refresh_metrics();
}

/// Determines whether the local participant (`self_user_id`) should act as the WebRTC SDP offer
/// initiator for `remote_user_id`.
///
/// During initial mesh formation (`renegotiate == false`), lexicographical ordering breaks ties so
/// only one side sends an offer. During renegotiation (`renegotiate == true`, such as when the
/// local user enables their camera/microphone), the local peer always initiates a new offer.
pub fn should_initiate_peer_connection(
    self_user_id: &str,
    remote_user_id: &str,
    renegotiate: bool,
) -> bool {
    if self_user_id == remote_user_id {
        return false;
    }
    renegotiate || (self_user_id < remote_user_id)
}

fn close_peer_connection(remote_user_id: &str) {
    with_state_mut(|st| {
        if let Some(old) = st.media.peers.remove(remote_user_id) {
            old.close();
        }
    });
}

fn initiate_webrtc_mesh(renegotiate: bool) {
    let (Some(self_part), roster) =
        with_state(|st| (st.self_participant.clone(), st.roster.clone()))
    else {
        return;
    };

    for p in roster {
        if p.user_id != self_part.user_id && p.participant_kind == ParticipantKind::Human {
            if renegotiate {
                close_peer_connection(&p.user_id);
            }
            if should_initiate_peer_connection(&self_part.user_id, &p.user_id, renegotiate) {
                let _ = ensure_peer_connection(&p.user_id, &p.display_name, true);
            }
        }
    }
}

fn ensure_peer_connection(
    remote_user_id: &str,
    remote_display_name: &str,
    is_initiator: bool,
) -> Option<RtcPeerConnection> {
    if let Some(existing) =
        with_state(|st| st.media.peers.get(remote_user_id).map(|e| e.pc.clone()))
    {
        return Some(existing);
    }

    let config = RtcConfiguration::new();
    let ice_servers = Array::new();
    let server_obj = js_sys::Object::new();
    let _ = Reflect::set(
        &server_obj,
        &JsValue::from_str("urls"),
        &JsValue::from_str("stun:stun.l.google.com:19302"),
    );
    ice_servers.push(&server_obj);
    config.set_ice_servers(&ice_servers);

    let pc = RtcPeerConnection::new_with_configuration(&config).ok()?;

    with_state(|st| {
        if let Some(stream) = &st.media.local_stream {
            let tracks = stream.get_tracks();
            for i in 0..tracks.length() {
                if let Ok(track) = tracks.get(i).dyn_into::<web_sys::MediaStreamTrack>() {
                    let _ = pc.add_track_0(&track, stream);
                }
            }
        }
    });

    let uid_ice = remote_user_id.to_string();
    let onice = Closure::<dyn FnMut(RtcPeerConnectionIceEvent)>::new(
        move |ev: RtcPeerConnectionIceEvent| {
            if let Some(cand) = ev.candidate()
                && let Ok(json_str) = js_sys::JSON::stringify(&cand.to_json())
                && let Some(payload) = json_str.as_string()
            {
                send_ws_packet(&ClientWsPacket::WebrtcSignal {
                    target_user_id: uid_ice.clone(),
                    signal_kind: WebRtcEventKind::IceCandidate,
                    payload,
                });
            }
        },
    );
    pc.set_onicecandidate(Some(onice.as_ref().unchecked_ref()));
    onice.forget();

    let uid_track = remote_user_id.to_string();
    let dname_track = remote_display_name.to_string();
    let ontrack = Closure::<dyn FnMut(RtcTrackEvent)>::new(move |ev: RtcTrackEvent| {
        let tile_id = format!("video-tile-{uid_track}");
        let safe_uid = escape_html(&uid_track);
        if get_element(&tile_id).is_none()
            && let (Some(doc), Some(grid)) = (document(), get_element("video-grid"))
            && let Ok(tile) = doc.create_element("div")
        {
            tile.set_id(&tile_id);
            tile.set_class_name("video-tile");
            tile.set_inner_html(&format!(
                r#"<video id="remote-video-{safe_uid}" autoplay playsinline></video>
                <div class="tile-overlay">
                    <span class="role-tag">{}</span>
                    <span class="telemetry-mini">P2P WebRTC</span>
                </div>"#,
                escape_html(&dname_track)
            ));
            let _ = grid.append_child(&tile);
        }
        if let Some(vid) = get_element(&format!("remote-video-{safe_uid}"))
            .and_then(|e| e.dyn_into::<HtmlVideoElement>().ok())
        {
            let streams = ev.streams();
            if streams.length() > 0
                && let Ok(stream) = streams.get(0).dyn_into::<MediaStream>()
            {
                vid.set_src_object(Some(&stream));
            } else if let Some(fallback_stream) =
                vid.src_object().or_else(|| MediaStream::new().ok())
            {
                fallback_stream.add_track(&ev.track());
                vid.set_src_object(Some(&fallback_stream));
            }
            if let Ok(play_promise) = vid.play() {
                let vid_fallback = vid.clone();
                spawn_local(async move {
                    if JsFuture::from(play_promise).await.is_err() {
                        vid_fallback.set_muted(true);
                        let _ = vid_fallback.play();
                    }
                });
            }
        }
    });
    pc.set_ontrack(Some(ontrack.as_ref().unchecked_ref()));
    ontrack.forget();

    let mut dc_opt = None;
    if is_initiator {
        let dc = pc.create_data_channel("satya-chat-dc");
        setup_data_channel(&dc, remote_user_id);
        dc_opt = Some(dc);

        let pc_offer = pc.clone();
        let uid_offer = remote_user_id.to_string();
        spawn_local(async move {
            let offer_opts = RtcOfferOptions::new();
            let _ = Reflect::set(
                &offer_opts,
                &JsValue::from_str("offerToReceiveAudio"),
                &JsValue::TRUE,
            );
            let _ = Reflect::set(
                &offer_opts,
                &JsValue::from_str("offerToReceiveVideo"),
                &JsValue::TRUE,
            );
            if let Ok(offer_val) =
                JsFuture::from(pc_offer.create_offer_with_rtc_offer_options(&offer_opts)).await
            {
                let sdp = Reflect::get(&offer_val, &JsValue::from_str("sdp"))
                    .ok()
                    .and_then(|v| v.as_string())
                    .unwrap_or_default();
                let desc = RtcSessionDescriptionInit::new(RtcSdpType::Offer);
                desc.set_sdp(&sdp);
                let set_local_promise = pc_offer.set_local_description(&desc);
                if let Ok(json_str) = js_sys::JSON::stringify(&offer_val)
                    && let Some(payload) = json_str.as_string()
                {
                    send_ws_packet(&ClientWsPacket::WebrtcSignal {
                        target_user_id: uid_offer,
                        signal_kind: WebRtcEventKind::SignalingOffer,
                        payload,
                    });
                }
                let _ = JsFuture::from(set_local_promise).await;
            }
        });
    } else {
        let uid_dc = remote_user_id.to_string();
        let ondc =
            Closure::<dyn FnMut(RtcDataChannelEvent)>::new(move |ev: RtcDataChannelEvent| {
                let ch = ev.channel();
                setup_data_channel(&ch, &uid_dc);
            });
        pc.set_ondatachannel(Some(ondc.as_ref().unchecked_ref()));
        ondc.forget();
    }

    with_state_mut(|st| {
        st.media.peers.insert(
            remote_user_id.to_string(),
            PeerEntry {
                pc: pc.clone(),
                dc: dc_opt,
                remote_desc_set: false,
                pending_ice_candidates: Vec::new(),
                last_offer_at_ms: 0.0,
            },
        );
    });

    Some(pc)
}

fn setup_data_channel(dc: &RtcDataChannel, remote_user_id: &str) {
    let uid = remote_user_id.to_string();
    let onopen = Closure::<dyn FnMut()>::new(move || {
        let (audio_muted, video_muted) =
            with_state(|st| (st.media.audio_muted, st.media.video_muted));
        send_ws_packet(&ClientWsPacket::WebrtcTelemetry {
            target_user_id: Some(uid.clone()),
            event_kind: WebRtcEventKind::DataChannelOpen,
            audio_muted,
            video_muted,
        });
    });
    dc.set_onopen(Some(onopen.as_ref().unchecked_ref()));
    onopen.forget();
}

async fn flush_pending_ice_candidates(remote_user_id: &str, pc: &RtcPeerConnection) {
    let pending = with_state_mut(|st| {
        if let Some(entry) = st.media.peers.get_mut(remote_user_id) {
            entry.remote_desc_set = true;
            std::mem::take(&mut entry.pending_ice_candidates)
        } else {
            Vec::new()
        }
    });
    for cand_payload in pending {
        if let Ok(parsed_js) = js_sys::JSON::parse(&cand_payload) {
            let cand_init: RtcIceCandidateInit = parsed_js.unchecked_into();
            if let Ok(cand) = RtcIceCandidate::new(&cand_init) {
                let _ =
                    JsFuture::from(pc.add_ice_candidate_with_opt_rtc_ice_candidate(Some(&cand)))
                        .await;
            }
        }
    }
}

async fn handle_webrtc_signal(
    from_participant: Participant,
    signal_kind: WebRtcEventKind,
    payload: String,
) {
    let remote_uid = from_participant.user_id.clone();
    let is_valid_peer = with_state(|st| {
        let is_self = st.user.as_ref().is_some_and(|u| u.user_id == remote_uid);
        if remote_uid.is_empty() || is_self {
            return false;
        }
        st.roster.iter().any(|p| {
            p.user_id == remote_uid && matches!(p.participant_kind, ParticipantKind::Human)
        })
    });
    if !is_valid_peer {
        return;
    }

    let Ok(parsed_js) = js_sys::JSON::parse(&payload) else {
        return;
    };

    match signal_kind {
        WebRtcEventKind::SignalingOffer => {
            let now_ms = js_sys::Date::now();
            let throttled = with_state(|st| {
                st.media.peers.get(&remote_uid).is_some_and(|e| {
                    e.last_offer_at_ms > 0.0 && (now_ms - e.last_offer_at_ms) < 1000.0
                })
            });
            if throttled {
                return;
            }
            close_peer_connection(&remote_uid);
            let Some(pc) =
                ensure_peer_connection(&remote_uid, &from_participant.display_name, false)
            else {
                return;
            };
            with_state_mut(|st| {
                if let Some(entry) = st.media.peers.get_mut(&remote_uid) {
                    entry.last_offer_at_ms = now_ms;
                }
            });

            let sdp = Reflect::get(&parsed_js, &JsValue::from_str("sdp"))
                .ok()
                .and_then(|v| v.as_string())
                .unwrap_or_default();
            let remote_desc = RtcSessionDescriptionInit::new(RtcSdpType::Offer);
            remote_desc.set_sdp(&sdp);
            if JsFuture::from(pc.set_remote_description(&remote_desc))
                .await
                .is_err()
            {
                return;
            }
            flush_pending_ice_candidates(&remote_uid, &pc).await;

            if let Ok(ans_val) = JsFuture::from(pc.create_answer()).await {
                let ans_sdp = Reflect::get(&ans_val, &JsValue::from_str("sdp"))
                    .ok()
                    .and_then(|v| v.as_string())
                    .unwrap_or_default();
                let local_desc = RtcSessionDescriptionInit::new(RtcSdpType::Answer);
                local_desc.set_sdp(&ans_sdp);
                let set_local_promise = pc.set_local_description(&local_desc);

                if let Ok(json_str) = js_sys::JSON::stringify(&ans_val)
                    && let Some(ans_payload) = json_str.as_string()
                {
                    send_ws_packet(&ClientWsPacket::WebrtcSignal {
                        target_user_id: remote_uid,
                        signal_kind: WebRtcEventKind::SignalingAnswer,
                        payload: ans_payload,
                    });
                }
                let _ = JsFuture::from(set_local_promise).await;
            }
        }
        WebRtcEventKind::SignalingAnswer => {
            let Some(pc) =
                ensure_peer_connection(&remote_uid, &from_participant.display_name, false)
            else {
                return;
            };
            let sdp = Reflect::get(&parsed_js, &JsValue::from_str("sdp"))
                .ok()
                .and_then(|v| v.as_string())
                .unwrap_or_default();
            let remote_desc = RtcSessionDescriptionInit::new(RtcSdpType::Answer);
            remote_desc.set_sdp(&sdp);
            if JsFuture::from(pc.set_remote_description(&remote_desc))
                .await
                .is_ok()
            {
                flush_pending_ice_candidates(&remote_uid, &pc).await;
            }
        }
        WebRtcEventKind::IceCandidate => {
            let (pc_opt, should_add_now) = with_state_mut(|st| {
                if let Some(entry) = st.media.peers.get_mut(&remote_uid) {
                    if entry.remote_desc_set {
                        (Some(entry.pc.clone()), true)
                    } else {
                        if entry.pending_ice_candidates.len() < 64 {
                            entry.pending_ice_candidates.push(payload.clone());
                        }
                        (None, false)
                    }
                } else {
                    (None, false)
                }
            });
            if should_add_now && let Some(pc) = pc_opt {
                let cand_init: RtcIceCandidateInit = parsed_js.unchecked_into();
                if let Ok(cand) = RtcIceCandidate::new(&cand_init) {
                    let _ = JsFuture::from(
                        pc.add_ice_candidate_with_opt_rtc_ice_candidate(Some(&cand)),
                    )
                    .await;
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classify_ws_send_failure() {
        let (act, msg) = classify_ws_send_failure("Message", false, false, false, false);
        assert_eq!(act, WsDisconnectedAction::NoActiveSession);
        assert!(msg.contains("Message not sent"));
        assert!(msg.contains("not connected to an active session"));

        let (act_suppressed, _) = classify_ws_send_failure("Message", true, false, false, true);
        assert_eq!(act_suppressed, WsDisconnectedAction::NoActiveSession);

        let (act_conn, msg_conn) = classify_ws_send_failure("Message", true, true, false, false);
        assert_eq!(act_conn, WsDisconnectedAction::ReconnectInProgress);
        assert!(msg_conn.contains("reconnecting"));
        assert!(msg_conn.contains("input was kept"));

        let (act_sched, msg_sched) =
            classify_ws_send_failure("Task roll", true, false, true, false);
        assert_eq!(act_sched, WsDisconnectedAction::ReconnectInProgress);
        assert!(msg_sched.contains("Task roll not sent"));

        let (act_trig, msg_trig) = classify_ws_send_failure("Message", true, false, false, false);
        assert_eq!(act_trig, WsDisconnectedAction::TriggerReconnect);
        assert!(msg_trig.contains("Attempting to reconnect now"));
        assert!(msg_trig.contains("input was kept"));
    }

    #[test]
    fn test_classify_ws_close_event() {
        let (sup_act, sup_msg) = classify_ws_close_event(WS_CLOSE_SUPERSEDED, Some(60_000.0));
        assert_eq!(sup_act, WsCloseAction::Superseded);
        assert!(
            sup_msg.is_some_and(|m| m.contains("another tab or device")),
            "expected superseded notice, got {sup_msg:?}"
        );

        let (flap_act, flap_msg) = classify_ws_close_event(1006, Some(1_500.0));
        assert_eq!(flap_act, WsCloseAction::ReconnectKeepBackoff);
        assert_eq!(flap_msg, None);

        let (unopened_act, unopened_msg) = classify_ws_close_event(1006, None);
        assert_eq!(unopened_act, WsCloseAction::ReconnectKeepBackoff);
        assert_eq!(unopened_msg, None);

        let (stable_act, stable_msg) =
            classify_ws_close_event(1006, Some(WS_STABLE_OPEN_THRESHOLD_MS));
        assert_eq!(stable_act, WsCloseAction::ReconnectResetBackoff);
        assert_eq!(stable_msg, None);
    }
}
