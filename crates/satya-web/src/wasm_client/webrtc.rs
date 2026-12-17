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
use crate::wasm_client::dom::{
    document, escape_html, fetch_json, get_element, local_storage_get, local_storage_set,
    set_display, set_input_checked, set_select_value, set_text, window,
};
use crate::wasm_client::notebook::{
    refresh_combat_tracker, render_gm_document_added, render_map_updated, render_wgpu_dice_roll,
};
use crate::wasm_client::state::{PeerEntry, with_state, with_state_mut};
use crate::wasm_client::telemetry::satya_refresh_metrics;
use js_sys::{Array, Function, Reflect};
use satya_schema::{
    ClientWsPacket, IceServerEntry, InteractionTurnType, IssueWsTicketRequest, Participant,
    ParticipantKind, ResumeSessionRequest, ServerWsPacket, SessionEnterResponse,
    SessionIceServersResponse, WS_CLOSE_SUPERSEDED, WebRtcEventKind, WsTicketResponse,
};
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    AnalyserNode, AudioContext, CloseEvent, HtmlVideoElement, MediaStream, MediaStreamConstraints,
    MessageEvent, RtcConfiguration, RtcDataChannel, RtcDataChannelEvent, RtcIceCandidate,
    RtcIceCandidateInit, RtcIceTransportPolicy, RtcOfferOptions, RtcPeerConnection,
    RtcPeerConnectionIceEvent, RtcSdpType, RtcSessionDescriptionInit, RtcTrackEvent, WebSocket,
};

const STORAGE_KEY_WEBRTC_QUALITY: &str = "satya.webrtc.quality";
const STORAGE_KEY_WEBRTC_RELAY_ONLY: &str = "satya.webrtc.relay_only";
const STORAGE_KEY_P2P_IP_CONSENT: &str = "satya.webrtc.p2p_ip_consent";

/// Returns `true` when `hostname` is loopback (`localhost` / `127.0.0.1` / `::1`)
/// or a private LAN address (`192.168.*`, `10.*`, `172.16-31.*`, `*.local`).
#[must_use]
pub fn is_local_or_lan_host(hostname: &str) -> bool {
    let clean = hostname
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase();
    if clean.is_empty()
        || matches!(clean.as_str(), "localhost" | "127.0.0.1" | "::1")
        || clean.ends_with(".local")
    {
        return true;
    }
    if let Ok(ip) = clean.parse::<std::net::IpAddr>() {
        return match ip {
            std::net::IpAddr::V4(v4) => v4.is_loopback() || v4.is_private() || v4.is_link_local(),
            std::net::IpAddr::V6(v6) => {
                v6.is_loopback() || (v6.segments()[0] & 0xfe00) == 0xfc00
            }
        };
    }
    false
}

/// Returns `true` when enabling camera/mic on a public host should display the STUN P2P IP-disclosure prompt.
#[must_use]
pub fn should_prompt_stun_ip_disclosure(
    hostname: &str,
    turn_available: bool,
    relay_only: bool,
    already_consented: bool,
) -> bool {
    if is_local_or_lan_host(hostname) || already_consented {
        return false;
    }
    !(turn_available && relay_only)
}

/// Maps a UI video quality preset slug to `(max_width, max_height, max_fps, max_bitrate_bps)`,
/// returning `None` for `"audio_only"`.
#[must_use]
pub fn video_preset_limits(preset: &str) -> Option<(u32, u32, u32, u32)> {
    match preset.trim().to_ascii_lowercase().as_str() {
        "audio_only" => None,
        "standard_480p" => Some((640, 480, 24, 600_000)),
        _ => Some((480, 360, 18, 350_000)),
    }
}

fn current_location_hostname() -> String {
    window()
        .and_then(|w| w.location().hostname().ok())
        .unwrap_or_default()
}

fn sync_webrtc_transport_ui() {
    let hostname = current_location_hostname();
    let is_local = is_local_or_lan_host(&hostname);
    let (turn_available, relay_only, preset) = with_state(|st| {
        let p = if st.media.video_quality_preset.trim().is_empty() {
            "portrait_360p".to_string()
        } else {
            st.media.video_quality_preset.clone()
        };
        (st.media.turn_available, st.media.relay_only, p)
    });
    let badge_text = if turn_available && relay_only {
        "ICE: TURN Relay (IP Hidden)"
    } else if turn_available {
        "ICE: P2P + TURN Fallback"
    } else if is_local {
        "ICE: LAN / STUN P2P"
    } else {
        "ICE: Direct STUN P2P"
    };
    set_text("webrtc-transport-badge", badge_text);
    set_display(
        "webrtc-relay-only-wrap",
        if turn_available { "inline-flex" } else { "none" },
    );
    set_input_checked("webrtc-relay-only-toggle", relay_only);
    set_select_value("webrtc-video-quality", &preset);
}

pub(crate) async fn refresh_session_ice_servers(session_id: &str) {
    let auth_tok = with_state(|st| st.auth_token.clone());
    let Some(tok) = auth_tok else {
        return;
    };
    let saved_preset = local_storage_get(STORAGE_KEY_WEBRTC_QUALITY)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "portrait_360p".to_string());
    let saved_relay = local_storage_get(STORAGE_KEY_WEBRTC_RELAY_ONLY).as_deref() == Some("true");
    let saved_consent = local_storage_get(STORAGE_KEY_P2P_IP_CONSENT).as_deref() == Some("true");

    let url = format!("/api/sessions/{session_id}/ice-servers");
    if let Ok(resp) =
        fetch_json::<(), SessionIceServersResponse>("GET", &url, Some(&tok), None).await
    {
        with_state_mut(|st| {
            st.media.ice_servers = resp.ice_servers;
            st.media.ice_loaded_for_session = Some(session_id.to_string());
            st.media.turn_available = resp.turn_available;
            st.media.relay_only = resp.turn_available && saved_relay;
            st.media.p2p_ip_consent_accepted = saved_consent;
            st.media.video_quality_preset = saved_preset;
            st.media.recommended_video_max_width = resp.recommended_video_max_width;
            st.media.recommended_video_max_height = resp.recommended_video_max_height;
            st.media.recommended_video_max_fps = resp.recommended_video_max_fps;
            st.media.recommended_video_max_bitrate_bps = resp.recommended_video_max_bitrate_bps;
        });
    } else {
        with_state_mut(|st| {
            st.media.video_quality_preset = saved_preset;
            st.media.p2p_ip_consent_accepted = saved_consent;
        });
    }
    sync_webrtc_transport_ui();
}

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
        st.media.ice_loaded_for_session = None;
        ids
    });
    set_display("webrtc-p2p-consent-banner", "none");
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
        refresh_session_ice_servers(&session_id).await;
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
        start_camera_internal().await;
    });
}

/// Records public-host STUN P2P IP-disclosure consent and immediately starts camera/mic capture.
#[wasm_bindgen]
pub fn satya_accept_p2p_ip_consent() {
    local_storage_set(STORAGE_KEY_P2P_IP_CONSENT, "true");
    with_state_mut(|st| {
        st.media.p2p_ip_consent_accepted = true;
    });
    set_display("webrtc-p2p-consent-banner", "none");
    spawn_local(async move {
        start_camera_internal().await;
    });
}

/// Dismisses the STUN P2P IP-disclosure banner without activating camera or microphone.
#[wasm_bindgen]
pub fn satya_dismiss_p2p_ip_consent() {
    set_display("webrtc-p2p-consent-banner", "none");
    append_system_notice(
        "Camera/Mic activation cancelled (use Audio Only, Hide IP TURN mode, or Discord).",
    );
}

/// Toggles `iceTransportPolicy: "relay"` when TURN is available and renegotiates peer connections.
#[wasm_bindgen]
pub fn satya_toggle_relay_only(enabled: bool) {
    local_storage_set(
        STORAGE_KEY_WEBRTC_RELAY_ONLY,
        if enabled { "true" } else { "false" },
    );
    let has_active_stream = with_state_mut(|st| {
        st.media.relay_only = enabled && st.media.turn_available;
        st.media.local_stream.is_some()
    });
    sync_webrtc_transport_ui();
    if has_active_stream || with_state(|st| !st.media.peers.is_empty()) {
        initiate_webrtc_mesh(true);
    }
}

/// Updates the active VTT webcam quality & bitrate preset and updates live senders / stream if active.
#[wasm_bindgen]
pub fn satya_set_video_quality(preset: String) {
    let clean = match preset.trim().to_ascii_lowercase().as_str() {
        "audio_only" => "audio_only",
        "standard_480p" => "standard_480p",
        _ => "portrait_360p",
    };
    local_storage_set(STORAGE_KEY_WEBRTC_QUALITY, clean);
    let has_active_stream = with_state_mut(|st| {
        st.media.video_quality_preset = clean.to_string();
        st.media.local_stream.is_some()
    });
    sync_webrtc_transport_ui();
    if has_active_stream {
        spawn_local(async move {
            start_camera_internal().await;
        });
    }
}

fn build_video_constraints(max_w: u32, max_h: u32, max_fps: u32) -> JsValue {
    let video_obj = js_sys::Object::new();
    let w_obj = js_sys::Object::new();
    let _ = Reflect::set(&w_obj, &JsValue::from_str("ideal"), &JsValue::from_f64(f64::from(max_w)));
    let _ = Reflect::set(&w_obj, &JsValue::from_str("max"), &JsValue::from_f64(f64::from(max_w)));
    let h_obj = js_sys::Object::new();
    let _ = Reflect::set(&h_obj, &JsValue::from_str("ideal"), &JsValue::from_f64(f64::from(max_h)));
    let _ = Reflect::set(&h_obj, &JsValue::from_str("max"), &JsValue::from_f64(f64::from(max_h)));
    let fps_obj = js_sys::Object::new();
    let _ = Reflect::set(&fps_obj, &JsValue::from_str("ideal"), &JsValue::from_f64(f64::from(max_fps)));
    let _ = Reflect::set(&fps_obj, &JsValue::from_str("max"), &JsValue::from_f64(f64::from(max_fps)));
    let _ = Reflect::set(&video_obj, &JsValue::from_str("width"), &w_obj);
    let _ = Reflect::set(&video_obj, &JsValue::from_str("height"), &h_obj);
    let _ = Reflect::set(&video_obj, &JsValue::from_str("frameRate"), &fps_obj);
    video_obj.into()
}

fn active_video_preset_limits() -> Option<(u32, u32, u32, u32)> {
    with_state(|st| {
        let preset = if st.media.video_quality_preset.trim().is_empty() {
            "portrait_360p"
        } else {
            st.media.video_quality_preset.as_str()
        };
        video_preset_limits(preset).map(|(w, h, fps, bps)| {
            if preset == "portrait_360p" && st.media.recommended_video_max_bitrate_bps > 0 {
                (
                    st.media.recommended_video_max_width.max(160),
                    st.media.recommended_video_max_height.max(120),
                    st.media.recommended_video_max_fps.max(10),
                    st.media.recommended_video_max_bitrate_bps.max(100_000),
                )
            } else {
                (w, h, fps, bps)
            }
        })
    })
}

async fn start_camera_internal() {
    let Some(win) = window() else {
        return;
    };
    let expected_session_id = with_state(|st| st.session_id.clone());
    if let Some(ref sid) = expected_session_id {
        let needs_ice = with_state(|st| st.media.ice_loaded_for_session.as_deref() != Some(sid.as_str()));
        if needs_ice {
            refresh_session_ice_servers(sid).await;
        }
    }

    let hostname = current_location_hostname();
    let needs_consent = with_state(|st| {
        should_prompt_stun_ip_disclosure(
            &hostname,
            st.media.turn_available,
            st.media.relay_only,
            st.media.p2p_ip_consent_accepted,
        )
    });
    if needs_consent {
        set_display("webrtc-p2p-consent-banner", "flex");
        return;
    }

    let Ok(media_devices) = win.navigator().media_devices() else {
        append_system_notice(
            "MediaDevices unavailable; continuing in DataChannel & signaling mode.",
        );
        return;
    };

    let video_limits = active_video_preset_limits();
    let constraints = MediaStreamConstraints::new();
    constraints.set_audio(&JsValue::TRUE);
    if let Some((w, h, fps, _)) = video_limits {
        constraints.set_video(&build_video_constraints(w, h, fps));
    } else {
        constraints.set_video(&JsValue::FALSE);
    }

    let mut stream_res = match media_devices.get_user_media_with_constraints(&constraints) {
        Ok(promise) => JsFuture::from(promise).await,
        Err(e) => Err(e),
    };

    if stream_res.is_err()
        && let Some((w, h, fps, _)) = video_limits
    {
        let video_only = MediaStreamConstraints::new();
        video_only.set_audio(&JsValue::FALSE);
        video_only.set_video(&build_video_constraints(w, h, fps));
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
                if let Some(video_el) =
                    get_element("local-video").and_then(|e| e.dyn_into::<HtmlVideoElement>().ok())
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

#[derive(serde::Deserialize)]
struct IceCandidatePayload {
    #[serde(default)]
    candidate: Option<String>,
    #[serde(rename = "sdpMid", default)]
    sdp_mid: Option<String>,
    #[serde(rename = "sdpMLineIndex", default)]
    sdp_m_line_index: Option<u16>,
}

#[derive(serde::Deserialize)]
struct SdpPayload {
    #[serde(default)]
    sdp: String,
}

fn is_valid_sdp_payload(sdp: &str) -> bool {
    !sdp.is_empty()
        && sdp.len() <= 65_536
        && sdp.starts_with("v=0")
        && !sdp.contains('\0')
}

fn parse_ice_candidate_init(payload: &str) -> Option<RtcIceCandidateInit> {
    if payload.len() > 8192 {
        return None;
    }
    let parsed: IceCandidatePayload = serde_json::from_str(payload).ok()?;
    let cand_str = parsed.candidate?;
    if cand_str.is_empty() || cand_str.contains('\0') {
        return None;
    }
    let init = RtcIceCandidateInit::new(&cand_str);
    init.set_sdp_mid(parsed.sdp_mid.as_deref());
    init.set_sdp_m_line_index(parsed.sdp_m_line_index);
    Some(init)
}

fn has_p2p_ip_consent_or_safe_transport() -> bool {
    let hostname = current_location_hostname();
    with_state(|st| {
        !should_prompt_stun_ip_disclosure(
            &hostname,
            st.media.turn_available,
            st.media.relay_only,
            st.media.p2p_ip_consent_accepted,
        )
    })
}

fn initiate_webrtc_mesh(renegotiate: bool) {
    if !has_p2p_ip_consent_or_safe_transport() {
        return;
    }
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

fn apply_video_sender_bitrate_cap(pc: &RtcPeerConnection, max_bitrate_bps: u32) {
    let Ok(get_senders_fn) = Reflect::get(pc, &JsValue::from_str("getSenders"))
        .and_then(|v| v.dyn_into::<Function>())
    else {
        return;
    };
    let Ok(senders_val) = get_senders_fn.call0(pc) else {
        return;
    };
    let senders = Array::from(&senders_val);
    for i in 0..senders.length() {
        let sender = senders.get(i);
        let is_video = Reflect::get(&sender, &JsValue::from_str("track"))
            .ok()
            .and_then(|t| Reflect::get(&t, &JsValue::from_str("kind")).ok())
            .and_then(|k| k.as_string())
            .is_some_and(|k| k == "video");
        if !is_video {
            continue;
        }
        let Ok(get_params) = Reflect::get(&sender, &JsValue::from_str("getParameters"))
            .and_then(|v| v.dyn_into::<Function>())
        else {
            continue;
        };
        let Ok(set_params) = Reflect::get(&sender, &JsValue::from_str("setParameters"))
            .and_then(|v| v.dyn_into::<Function>())
        else {
            continue;
        };
        if let Ok(params) = get_params.call0(&sender)
            && let Ok(enc_val) = Reflect::get(&params, &JsValue::from_str("encodings"))
        {
            let encodings = Array::from(&enc_val);
            if encodings.length() > 0 {
                let first = encodings.get(0);
                let _ = Reflect::set(
                    &first,
                    &JsValue::from_str("maxBitrate"),
                    &JsValue::from_f64(f64::from(max_bitrate_bps)),
                );
                let _ = set_params.call1(&sender, &params);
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
    let (configured_ice, use_relay_only) = with_state(|st| {
        (
            st.media.ice_servers.clone(),
            st.media.relay_only && st.media.turn_available,
        )
    });
    let ice_entries = if configured_ice.is_empty() {
        vec![IceServerEntry {
            urls: vec![
                "stun:stun.cloudflare.com:3478".to_string(),
                "stun:stun.l.google.com:19302".to_string(),
            ],
            username: None,
            credential: None,
        }]
    } else {
        configured_ice
    };

    let ice_servers = Array::new();
    for entry in ice_entries {
        if entry.urls.is_empty() {
            continue;
        }
        let server_obj = js_sys::Object::new();
        let urls_arr = Array::new();
        for u in entry.urls {
            urls_arr.push(&JsValue::from_str(&u));
        }
        let _ = Reflect::set(&server_obj, &JsValue::from_str("urls"), &urls_arr);
        if let Some(user) = entry.username {
            let _ = Reflect::set(
                &server_obj,
                &JsValue::from_str("username"),
                &JsValue::from_str(&user),
            );
        }
        if let Some(cred) = entry.credential {
            let _ = Reflect::set(
                &server_obj,
                &JsValue::from_str("credential"),
                &JsValue::from_str(&cred),
            );
        }
        ice_servers.push(&server_obj);
    }
    config.set_ice_servers(&ice_servers);
    if use_relay_only {
        config.set_ice_transport_policy(RtcIceTransportPolicy::Relay);
    }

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
    if let Some((_, _, _, max_bitrate_bps)) = active_video_preset_limits() {
        apply_video_sender_bitrate_cap(&pc, max_bitrate_bps);
    }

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

    let mut dc_opt = None;
    let mut on_dc_open_opt = None;
    let mut on_dc_opt = None;
    if is_initiator {
        let dc = pc.create_data_channel("satya-chat-dc");
        on_dc_open_opt = Some(setup_data_channel(&dc, remote_user_id));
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
                let cb = setup_data_channel(&ch, &uid_dc);
                with_state_mut(|st| {
                    if let Some(entry) = st.media.peers.get_mut(&uid_dc) {
                        entry.on_dc_open = Some(cb);
                    }
                });
            });
        pc.set_ondatachannel(Some(ondc.as_ref().unchecked_ref()));
        on_dc_opt = Some(ondc);
    }

    with_state_mut(|st| {
        st.media.peers.insert(
            remote_user_id.to_string(),
            PeerEntry {
                pc: pc.clone(),
                dc: dc_opt,
                on_ice_candidate: Some(onice),
                on_track: Some(ontrack),
                on_data_channel: on_dc_opt,
                on_dc_open: on_dc_open_opt,
                remote_desc_set: false,
                pending_ice_candidates: Vec::new(),
                last_offer_at_ms: 0.0,
            },
        );
    });

    Some(pc)
}

fn setup_data_channel(dc: &RtcDataChannel, remote_user_id: &str) -> Closure<dyn FnMut()> {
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
    onopen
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
        if let Some(cand_init) = parse_ice_candidate_init(&cand_payload)
            && let Ok(cand) = RtcIceCandidate::new(&cand_init)
        {
            let _ = JsFuture::from(pc.add_ice_candidate_with_opt_rtc_ice_candidate(Some(&cand)))
                .await;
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
    if !is_valid_peer || payload.len() > 65_536 {
        return;
    }

    match signal_kind {
        WebRtcEventKind::SignalingOffer => {
            if !has_p2p_ip_consent_or_safe_transport() {
                return;
            }
            let Ok(sdp_obj) = serde_json::from_str::<SdpPayload>(&payload) else {
                return;
            };
            if !is_valid_sdp_payload(&sdp_obj.sdp) {
                return;
            }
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

            let remote_desc = RtcSessionDescriptionInit::new(RtcSdpType::Offer);
            remote_desc.set_sdp(&sdp_obj.sdp);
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
            if !has_p2p_ip_consent_or_safe_transport() {
                return;
            }
            let Ok(sdp_obj) = serde_json::from_str::<SdpPayload>(&payload) else {
                return;
            };
            if !is_valid_sdp_payload(&sdp_obj.sdp) {
                return;
            }
            let Some(pc) =
                ensure_peer_connection(&remote_uid, &from_participant.display_name, false)
            else {
                return;
            };
            let remote_desc = RtcSessionDescriptionInit::new(RtcSdpType::Answer);
            remote_desc.set_sdp(&sdp_obj.sdp);
            if JsFuture::from(pc.set_remote_description(&remote_desc))
                .await
                .is_ok()
            {
                flush_pending_ice_candidates(&remote_uid, &pc).await;
            }
        }
        WebRtcEventKind::IceCandidate => {
            let Some(cand_init) = parse_ice_candidate_init(&payload) else {
                return;
            };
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
            if should_add_now
                && let Some(pc) = pc_opt
                && let Ok(cand) = RtcIceCandidate::new(&cand_init)
            {
                let _ = JsFuture::from(
                    pc.add_ice_candidate_with_opt_rtc_ice_candidate(Some(&cand)),
                )
                .await;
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

    #[test]
    fn test_lan_detection_stun_consent_and_video_presets() {
        assert!(is_local_or_lan_host("127.0.0.1"));
        assert!(is_local_or_lan_host("localhost"));
        assert!(is_local_or_lan_host("192.168.1.42"));
        assert!(is_local_or_lan_host("10.0.0.5"));
        assert!(is_local_or_lan_host("172.16.5.4"));
        assert!(!is_local_or_lan_host("app.satya.example"));

        assert!(!should_prompt_stun_ip_disclosure(
            "127.0.0.1",
            false,
            false,
            false
        ));
        assert!(!should_prompt_stun_ip_disclosure(
            "192.168.1.42",
            false,
            false,
            false
        ));
        assert!(should_prompt_stun_ip_disclosure(
            "app.satya.example",
            false,
            false,
            false
        ));
        assert!(!should_prompt_stun_ip_disclosure(
            "app.satya.example",
            true,
            true,
            false
        ));
        assert!(!should_prompt_stun_ip_disclosure(
            "app.satya.example",
            false,
            false,
            true
        ));

        assert_eq!(video_preset_limits("audio_only"), None);
        assert_eq!(
            video_preset_limits("portrait_360p"),
            Some((480, 360, 18, 350_000))
        );
        assert_eq!(
            video_preset_limits("standard_480p"),
            Some((640, 480, 24, 600_000))
        );
    }
}
