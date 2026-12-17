//! Session-scoped outbound reverse WebSocket bridge (`/ws/ai-agent`) allowing a GM/Host to run
//! a local Python AI GM server behind NAT/firewalls without opening router ports or triggering SSRF.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use axum::{
    Json,
    extract::{
        Path, State,
        ws::{Message as WsMessage, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, StatusCode, header},
    response::IntoResponse,
};
use futures::{SinkExt, StreamExt};
use satya_schema::AiGmTurnTriggerRequest;
use satya_session_store::{generate_secure_token, sha256_hex};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::{RwLock, mpsc, oneshot};

use crate::api_auth::{ApiError, AuthUser, CallerIdentity, SessionAccess};
use crate::state::SignalingAppState;

/// Default lifetime (`24 hours`) for a session-scoped local AI GM bridge token.
pub const DEFAULT_AI_AGENT_TOKEN_TTL_SECS: i64 = 24 * 3600;
/// Bounded outbound WebSocket queue depth per connected local AI GM agent.
const AI_AGENT_CHANNEL_CAP: usize = 32;

/// Stored metadata for an active session-scoped local AI GM bridge token (`satya_agent_*`).
#[derive(Debug, Clone)]
pub struct AiAgentTokenRecord {
    /// Target session ID this token is strictly bound to.
    pub session_id: String,
    /// User ID of the Host/GM who issued this token.
    pub owner_user_id: String,
    /// SHA-256 hex digest of the raw `satya_agent_*` bearer token.
    pub token_hash: String,
    /// Creation timestamp in Unix microseconds.
    pub created_at_us: i64,
    /// Expiration timestamp in Unix microseconds.
    pub expires_at_us: i64,
}

/// Optional JSON body for `POST /api/sessions/:session_id/ai-agent/token`.
#[derive(Debug, Default, Deserialize)]
pub struct IssueAiAgentTokenRequest {
    /// Optional token lifetime in seconds (`60..=604800`, defaults to 24h).
    #[serde(default)]
    pub ttl_secs: Option<i64>,
}

/// JSON response returned by `POST /api/sessions/:session_id/ai-agent/token`.
#[derive(Debug, Clone, Serialize)]
pub struct IssueAiAgentTokenResponse {
    /// Raw single-session bearer token (`satya_agent_*`), returned once at issuance.
    pub token: String,
    /// Session ID bound to this token.
    pub session_id: String,
    /// Relative WebSocket path for the outbound local AI GM bridge.
    pub ws_path: &'static str,
    /// Lifetime in seconds.
    pub expires_in_secs: i64,
    /// Expiration timestamp in Unix microseconds.
    pub expires_at_us: i64,
}

/// JSON response returned by `GET /api/sessions/:session_id/ai-agent/status`.
#[derive(Debug, Clone, Serialize)]
pub struct AiAgentBridgeStatusResponse {
    /// Session ID inspected.
    pub session_id: String,
    /// Whether an active unexpired bridge token exists for this session.
    pub has_token: bool,
    /// Whether a local AI GM agent WebSocket is currently connected for this session.
    pub connected: bool,
    /// User ID of the token owner, if a token is active.
    pub owner_user_id: Option<String>,
    /// Expiration timestamp in Unix microseconds, if a token is active.
    pub expires_at_us: Option<i64>,
}

/// JSON response returned by `DELETE /api/sessions/:session_id/ai-agent/token`.
#[derive(Debug, Clone, Serialize)]
pub struct RevokeAiAgentTokenResponse {
    /// Status string (`"revoked"` or `"none"`).
    pub status: &'static str,
    /// Session ID affected.
    pub session_id: String,
    /// `true` if a token or active socket was removed.
    pub revoked: bool,
}

type BridgeSocketEntry = (u64, mpsc::Sender<String>, oneshot::Sender<()>);

/// Registry managing session-scoped `satya_agent_*` tokens and active outbound `/ws/ai-agent` sockets.
pub struct AiAgentBridgeHub {
    tokens_by_hash: RwLock<HashMap<String, AiAgentTokenRecord>>,
    hash_by_session: RwLock<HashMap<String, String>>,
    sockets_by_session: RwLock<HashMap<String, BridgeSocketEntry>>,
    next_conn_id: AtomicU64,
}

impl Default for AiAgentBridgeHub {
    fn default() -> Self {
        Self::new()
    }
}

impl AiAgentBridgeHub {
    /// Constructs an empty [`AiAgentBridgeHub`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            tokens_by_hash: RwLock::new(HashMap::new()),
            hash_by_session: RwLock::new(HashMap::new()),
            sockets_by_session: RwLock::new(HashMap::new()),
            next_conn_id: AtomicU64::new(1),
        }
    }

    /// Mints a new 256-bit `satya_agent_*` token strictly scoped to `session_id` and `owner_user_id`,
    /// replacing any previous token or live bridge socket for that session.
    pub async fn issue_token(
        &self,
        session_id: &str,
        owner_user_id: &str,
        ttl_secs: i64,
    ) -> (String, i64) {
        let clamped_ttl = ttl_secs.clamp(60, 7 * 24 * 3600);
        let raw_token = generate_secure_token("satya_agent_");
        let token_hash = sha256_hex(raw_token.as_bytes());
        let now_us = chrono::Utc::now().timestamp_micros();
        let expires_at_us = now_us.saturating_add(clamped_ttl.saturating_mul(1_000_000));

        self.revoke_session(session_id).await;

        let rec = AiAgentTokenRecord {
            session_id: session_id.to_string(),
            owner_user_id: owner_user_id.to_string(),
            token_hash: token_hash.clone(),
            created_at_us: now_us,
            expires_at_us,
        };
        self.tokens_by_hash
            .write()
            .await
            .insert(token_hash.clone(), rec);
        self.hash_by_session
            .write()
            .await
            .insert(session_id.to_string(), token_hash);

        (raw_token, expires_at_us)
    }

    /// Revokes any active token and closes any connected agent socket for `session_id`.
    pub async fn revoke_session(&self, session_id: &str) -> bool {
        let prev_hash = self.hash_by_session.write().await.remove(session_id);
        let removed_tok = if let Some(h) = prev_hash {
            self.tokens_by_hash.write().await.remove(&h).is_some()
        } else {
            false
        };
        let removed_sock = self.sockets_by_session.write().await.remove(session_id);
        let had_sock = if let Some((_, _, cancel_tx)) = removed_sock {
            let _ = cancel_tx.send(());
            true
        } else {
            false
        };
        removed_tok || had_sock
    }

/// Prunes expired `satya_agent_*` tokens and closes any stale sockets.
    pub async fn prune_expired_tokens(&self) {
        let now_us = chrono::Utc::now().timestamp_micros();
        let expired_sids: Vec<String> = {
            let guard = self.tokens_by_hash.read().await;
            guard
                .values()
                .filter(|r| r.expires_at_us <= now_us)
                .map(|r| r.session_id.clone())
                .collect()
        };
        for sid in expired_sids {
            let _ = self.revoke_session(&sid).await;
        }
    }

    /// Revokes all active bridge tokens and closes sockets belonging to `user_id`.
    pub async fn revoke_user_tokens(&self, user_id: &str) {
        let affected_sessions: Vec<String> = {
            let guard = self.tokens_by_hash.read().await;
            guard
                .values()
                .filter(|r| r.owner_user_id == user_id)
                .map(|r| r.session_id.clone())
                .collect()
        };
        for sid in affected_sessions {
            let _ = self.revoke_session(&sid).await;
        }
    }

    /// Verifies a raw `satya_agent_*` token and returns its [`AiAgentTokenRecord`] if unexpired.
    pub async fn verify_token_any_session(&self, raw_token: &str) -> Option<AiAgentTokenRecord> {
        let clean = raw_token.strip_prefix("Bearer ").unwrap_or(raw_token).trim();
        if !clean.starts_with("satya_agent_") {
            return None;
        }
        let token_hash = sha256_hex(clean.as_bytes());
        let now_us = chrono::Utc::now().timestamp_micros();
        let rec = self.tokens_by_hash.read().await.get(&token_hash).cloned()?;
        if rec.expires_at_us <= now_us {
            let _ = self.revoke_session(&rec.session_id).await;
            return None;
        }
        Some(rec)
    }

    /// Verifies a `satya_agent_*` token and enforces strict single-session binding to `target_session_id`.
    pub async fn verify_token_for_session(
        &self,
        raw_token: &str,
        target_session_id: &str,
    ) -> Result<AiAgentTokenRecord, ApiError> {
        let rec = self
            .verify_token_any_session(raw_token)
            .await
            .ok_or_else(|| ApiError::unauthorized("Invalid or expired AI agent token"))?;
        if rec.session_id != target_session_id {
            return Err(ApiError::forbidden(
                "AI agent token is scoped to a different session",
            ));
        }
        Ok(rec)
    }

    /// Registers an active outbound bridge socket channel for `session_id`, closing any prior socket.
    pub async fn register_socket(
        &self,
        session_id: &str,
        tx: mpsc::Sender<String>,
        cancel_tx: oneshot::Sender<()>,
    ) -> u64 {
        let conn_id = self.next_conn_id.fetch_add(1, Ordering::SeqCst);
        let prev = self
            .sockets_by_session
            .write()
            .await
            .insert(session_id.to_string(), (conn_id, tx, cancel_tx));
        if let Some((_, _, old_cancel)) = prev {
            let _ = old_cancel.send(());
        }
        conn_id
    }

    /// Unregisters the bridge socket for `session_id` only if `conn_id` still owns the slot.
    pub async fn unregister_socket(&self, session_id: &str, conn_id: u64) {
        let mut guard = self.sockets_by_session.write().await;
        if guard.get(session_id).is_some_and(|(id, _, _)| *id == conn_id) {
            guard.remove(session_id);
        }
    }

    /// Returns `true` when an active bridge socket is registered for `session_id`.
    pub async fn is_connected(&self, session_id: &str) -> bool {
        self.sockets_by_session
            .read()
            .await
            .contains_key(session_id)
    }

    /// Returns token + socket connection status for `session_id`.
    pub async fn status(&self, session_id: &str) -> AiAgentBridgeStatusResponse {
        let now_us = chrono::Utc::now().timestamp_micros();
        let rec_opt = {
            let hash_opt = self.hash_by_session.read().await.get(session_id).cloned();
            if let Some(h) = hash_opt {
                self.tokens_by_hash.read().await.get(&h).cloned()
            } else {
                None
            }
        };
        let active_rec = match rec_opt {
            Some(r) if r.expires_at_us > now_us => Some(r),
            Some(_) => {
                let _ = self.revoke_session(session_id).await;
                None
            }
            None => None,
        };
        let connected = self.is_connected(session_id).await;
        AiAgentBridgeStatusResponse {
            session_id: session_id.to_string(),
            has_token: active_rec.is_some(),
            connected,
            owner_user_id: active_rec.as_ref().map(|r| r.owner_user_id.clone()),
            expires_at_us: active_rec.map(|r| r.expires_at_us),
        }
    }

    /// Dispatches `payload` over the connected reverse bridge for `session_id`, if present.
    ///
    /// Returns `None` when no local AI GM bridge is connected for `session_id`.
    pub async fn dispatch_turn_if_connected(
        &self,
        session_id: &str,
        payload: &AiGmTurnTriggerRequest,
    ) -> Option<Result<(), String>> {
        let tx = {
            let guard = self.sockets_by_session.read().await;
            guard.get(session_id).map(|(_, tx, _)| tx.clone())
        }?;
        let frame = match serde_json::to_string(&json!({
            "type": "TURN_TRIGGER",
            "payload": payload,
        })) {
            Ok(s) => s,
            Err(err) => return Some(Err(format!("Failed to serialize bridge turn payload: {err}"))),
        };
        Some(
            tx.try_send(frame)
                .map_err(|err| format!("Local AI GM bridge channel saturated or closed: {err}")),
        )
    }
}

/// Mints a session-scoped `satya_agent_*` token for connecting a local AI GM server over `/ws/ai-agent`
/// (`POST /api/sessions/:session_id/ai-agent/token`).
pub async fn issue_ai_agent_token_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
    body: Option<Json<IssueAiAgentTokenRequest>>,
) -> Result<Json<IssueAiAgentTokenResponse>, ApiError> {
    if !SessionAccess::session_exists(&state, &session_id).await {
        return Err(ApiError::not_found(format!(
            "Session '{}' does not exist",
            session_id.trim()
        )));
    }
    if !SessionAccess::can_orchestrate_ai_session(&state, &session_id, &user).await {
        return Err(ApiError::forbidden(
            "Only the session GM or host can issue a local AI GM bridge token",
        ));
    }
    let ttl_secs = body
        .and_then(|Json(b)| b.ttl_secs)
        .unwrap_or(DEFAULT_AI_AGENT_TOKEN_TTL_SECS)
        .clamp(60, 7 * 24 * 3600);
    let (token, expires_at_us) = state
        .ai_agent_bridge
        .issue_token(&session_id, &user.user_id, ttl_secs)
        .await;
    Ok(Json(IssueAiAgentTokenResponse {
        token,
        session_id,
        ws_path: "/ws/ai-agent",
        expires_in_secs: ttl_secs,
        expires_at_us,
    }))
}

/// Returns current local AI GM bridge status for `session_id` (`GET /api/sessions/:session_id/ai-agent/status`).
pub async fn get_ai_agent_status_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Json<AiAgentBridgeStatusResponse>, ApiError> {
    let caller = CallerIdentity::Human(user);
    let _ = SessionAccess::resolve(&state, &session_id, &caller).await?;
    Ok(Json(state.ai_agent_bridge.status(&session_id).await))
}

/// Revokes the active local AI GM bridge token and closes any open bridge socket
/// (`DELETE /api/sessions/:session_id/ai-agent/token`).
pub async fn revoke_ai_agent_token_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Json<RevokeAiAgentTokenResponse>, ApiError> {
    if !SessionAccess::session_exists(&state, &session_id).await {
        return Err(ApiError::not_found(format!(
            "Session '{}' does not exist",
            session_id.trim()
        )));
    }
    if !SessionAccess::can_orchestrate_ai_session(&state, &session_id, &user).await {
        return Err(ApiError::forbidden(
            "Only the session GM or host can revoke a local AI GM bridge token",
        ));
    }
    let revoked = state.ai_agent_bridge.revoke_session(&session_id).await;
    Ok(Json(RevokeAiAgentTokenResponse {
        status: if revoked { "revoked" } else { "none" },
        session_id,
        revoked,
    }))
}

/// Upgrades an outbound connection from a GM's local AI GM server at `GET /ws/ai-agent`.
///
/// Requires `Authorization: Bearer satya_agent_<...>` (never accepts query-string tokens).
pub async fn ws_ai_agent_handler(
    ws: WebSocketUpgrade,
    headers: HeaderMap,
    State(state): State<Arc<SignalingAppState>>,
) -> impl IntoResponse {
    let Some(auth_hdr) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) else {
        return (
            StatusCode::UNAUTHORIZED,
            "Missing Authorization header for AI agent bridge",
        )
            .into_response();
    };
    let Some(record) = state
        .ai_agent_bridge
        .verify_token_any_session(auth_hdr)
        .await
    else {
        return (
            StatusCode::UNAUTHORIZED,
            "Invalid or expired AI agent bridge token",
        )
            .into_response();
    };
    ws.max_message_size(256 * 1024)
        .max_frame_size(64 * 1024)
        .on_upgrade(move |socket| handle_ai_agent_socket(socket, record, state))
}

async fn handle_ai_agent_socket(
    socket: WebSocket,
    record: AiAgentTokenRecord,
    state: Arc<SignalingAppState>,
) {
    use std::collections::VecDeque;
    use std::time::{Duration, Instant};

    let (mut ws_tx, mut ws_rx) = socket.split();
    let (tx, mut rx) = mpsc::channel::<String>(AI_AGENT_CHANNEL_CAP);
    let (cancel_tx, mut cancel_rx) = oneshot::channel::<()>();
    let (closed_tx, mut closed_rx) = oneshot::channel::<()>();

    let conn_id = state
        .ai_agent_bridge
        .register_socket(&record.session_id, tx.clone(), cancel_tx)
        .await;

    let hello_json = json!({
        "type": "HELLO",
        "session_id": record.session_id,
        "owner_user_id": record.owner_user_id,
    })
    .to_string();
    let _ = tx.try_send(hello_json);

    let forward_task = tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = &mut cancel_rx => break,
                maybe_msg = rx.recv() => match maybe_msg {
                    Some(msg) => {
                        if ws_tx.send(WsMessage::Text(msg)).await.is_err() {
                            break;
                        }
                    }
                    None => break,
                }
            }
        }
        let _ = ws_tx.send(WsMessage::Close(None)).await;
        let _ = closed_tx.send(());
    });

    let remaining_us = (record.expires_at_us - chrono::Utc::now().timestamp_micros()).max(0) as u64;
    let expiry_sleep = tokio::time::sleep(Duration::from_micros(remaining_us));
    tokio::pin!(expiry_sleep);

    let mut inbound_window: VecDeque<Instant> = VecDeque::with_capacity(64);
    const BRIDGE_FRAME_CAP: usize = 60;
    const BRIDGE_WINDOW: Duration = Duration::from_secs(10);

    loop {
        let frame_res = tokio::select! {
            _ = &mut closed_rx => break,
            _ = &mut expiry_sleep => {
                tracing::info!(session_id = %record.session_id, "Closing /ws/ai-agent socket on token expiry");
                break;
            }
            maybe_frame = ws_rx.next() => match maybe_frame {
                Some(res) => res,
                None => break,
            }
        };
        let Ok(msg) = frame_res else {
            break;
        };
        let WsMessage::Text(text) = msg else {
            continue;
        };
        if text.len() > 256 * 1024 {
            continue;
        }
        let now = Instant::now();
        while inbound_window
            .front()
            .is_some_and(|t| now.duration_since(*t) >= BRIDGE_WINDOW)
        {
            inbound_window.pop_front();
        }
        if inbound_window.len() >= BRIDGE_FRAME_CAP {
            tracing::warn!(session_id = %record.session_id, "Closing /ws/ai-agent socket due to frame flood");
            break;
        }
        inbound_window.push_back(now);

        let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        match val.get("type").and_then(|v| v.as_str()) {
            Some("PING") => {
                let _ = tx.try_send(json!({ "type": "PONG" }).to_string());
            }
            Some("TURN_ACK") => {
                if let Some(cost_usd) = val.get("turn_cost_usd").and_then(|v| v.as_f64())
                    && cost_usd.is_finite()
                    && cost_usd > 0.0
                {
                    let clamped_cost = cost_usd.min(100.0);
                    state
                        .ai_guardrails
                        .record_spend_usd(&record.session_id, clamped_cost, false)
                        .await;
                }
            }
            Some("TURN_ERROR") => {
                let raw_detail = val
                    .get("detail")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown bridge turn error");
                let safe_detail: String = raw_detail
                    .chars()
                    .map(|c| if c.is_control() { ' ' } else { c })
                    .take(512)
                    .collect();
                tracing::warn!(
                    session_id = %record.session_id,
                    "Local AI GM bridge reported turn error: {safe_detail}"
                );
            }
            _ => {}
        }
    }

    forward_task.abort();
    state
        .ai_agent_bridge
        .unregister_socket(&record.session_id, conn_id)
        .await;
}
