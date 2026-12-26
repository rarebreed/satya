//! Account-level `/ws/notifications` WebSocket endpoint pushing real-time
//! Request-to-Join alerts, approval updates, and pending badge count syncs.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::{
    extract::{
        Query, State,
        ws::{Message as WsMessage, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
};
use chrono::Utc;
use futures::{SinkExt, StreamExt};
use satya_schema::AccountWsPacket;
use satya_session_store::{UserAccount, count_pending_incoming_requests};
use serde::Deserialize;
use tokio::sync::mpsc;

use crate::state::SignalingAppState;

/// Query string parameters for `GET /ws/notifications?ticket=...`.
#[derive(Debug, Default, Deserialize)]
pub struct WsNotificationsQuery {
    /// Single-use WebSocket ticket returned by `POST /api/ws/ticket`.
    pub ticket: Option<String>,
}

/// Upgrades an authenticated lobby/user connection to `/ws/notifications` for real-time
/// join request alerts and approval pushes.
pub async fn ws_notifications_handler(
    ws: WebSocketUpgrade,
    Query(query): Query<WsNotificationsQuery>,
    headers: HeaderMap,
    State(state): State<Arc<SignalingAppState>>,
) -> impl IntoResponse {
    if let Err(err_resp) = crate::security::verify_ws_origin(&headers) {
        return err_resp.into_response();
    }
    let Some(ticket_str) = query
        .ticket
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return (StatusCode::UNAUTHORIZED, "Missing WebSocket ticket").into_response();
    };
    let now_us = Utc::now().timestamp_micros();
    let Some(entry) = state.ws_tickets.write().await.remove(ticket_str) else {
        return (StatusCode::UNAUTHORIZED, "Invalid or already used ticket").into_response();
    };
    if entry.expires_at_us <= now_us {
        return (StatusCode::UNAUTHORIZED, "Expired WebSocket ticket").into_response();
    }
    let crate::state::WsTicketPayload::Notifications(user) = entry.kind else {
        return (StatusCode::UNAUTHORIZED, "Invalid ticket kind").into_response();
    };
    let open_count = state
        .account_sockets
        .read()
        .await
        .get(&user.user_id)
        .map(|m| m.len())
        .unwrap_or(0);
    if open_count >= crate::state::MAX_WS_SOCKETS_PER_ACCOUNT {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            "Too many concurrent notification WebSocket connections",
        )
            .into_response();
    }
    ws.max_message_size(64 * 1024)
        .max_frame_size(16 * 1024)
        .on_upgrade(move |socket| handle_notifications_socket(socket, user, state))
}

async fn handle_notifications_socket(
    socket: WebSocket,
    user: UserAccount,
    state: Arc<SignalingAppState>,
) {
    let (mut ws_tx, mut ws_rx) = socket.split();
    let (tx, mut rx) = mpsc::channel::<String>(crate::state::WS_OUTBOUND_CHANNEL_CAP);
    let conn_id = state
        .next_conn_id
        .fetch_add(1, std::sync::atomic::Ordering::SeqCst);

    let pending_incoming_count =
        count_pending_incoming_requests(state.auth.db_pool(), &user.user_id).await;
    if let Ok(hello) = serde_json::to_string(&AccountWsPacket::Connected {
        user_id: user.user_id.clone(),
        pending_incoming_count,
    }) {
        let _ = tx.try_send(hello);
    }

    {
        let mut guard = state.account_sockets.write().await;
        guard
            .entry(user.user_id.clone())
            .or_default()
            .insert(conn_id, tx);
    }

    let (closed_tx, mut closed_rx) = tokio::sync::oneshot::channel::<()>();
    let forward_task = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if ws_tx.send(WsMessage::Text(msg.into())).await.is_err() {
                break;
            }
        }
        let _ = ws_tx.send(WsMessage::Close(None)).await;
        let _ = closed_tx.send(());
    });

    let mut inbound_frames: VecDeque<Instant> = VecDeque::with_capacity(24);

    loop {
        tokio::select! {
            _ = &mut closed_rx => break,
            next = ws_rx.next() => match next {
                Some(Ok(msg)) => {
                    if matches!(msg, WsMessage::Close(_)) {
                        break;
                    }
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
                    if inbound_frames.len() >= 20 {
                        break;
                    }
                    inbound_frames.push_back(now_inst);
                }
                _ => break,
            }
        }
    }

    forward_task.abort();
    let mut guard = state.account_sockets.write().await;
    if let Some(map) = guard.get_mut(&user.user_id) {
        map.remove(&conn_id);
        if map.is_empty() {
            guard.remove(&user.user_id);
        }
    }
}
