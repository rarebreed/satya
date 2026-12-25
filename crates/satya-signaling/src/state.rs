//! Shared application state (`SignalingAppState`), message target routing, WebSocket fanout,
//! and session disconnect lifecycle processing for the Satya signaling server.

use crate::ai_agent_bridge::AiAgentBridgeHub;
use crate::ai_client::{AiServiceClient, SignalingTlsHint};
use crate::email_notifier::{EmailNotifier, build_email_notifier};
use crate::gm_guardrails::AiGmGuardrailsManager;
use crate::player_ai_api::SessionAiPlayerEntry;
use crate::rate_limit::RateLimiter;
use satya_schema::{
    AccountWsPacket, ChatMessageEvent, LifecycleEventType, MessageVisibility, Participant,
    ServerWsPacket, SessionLifecycleEvent, SessionMode, SessionRole, TtrpgMechanicsEvent,
    WebRtcEventKind, WebRtcTelemetryEvent, WgpuDiceSpec, subjects,
};
use satya_session_store::{
    AuthAndSessionManager, JoinTokenClaims, SessionDisconnectSummary, UserAccount,
};
use satya_storage::{EventLogRouter, StorageConfig};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicI64, AtomicU64, Ordering},
};
use tokio::sync::{RwLock, mpsc};

/// Hard ceiling on consecutive autonomous AI-to-AI rally rounds before pausing for human input.
pub const MAX_AUTONOMOUS_RALLY_ROUNDS: u32 = 10;
/// Bounded per-socket outbound WebSocket channel capacity to prevent slow-consumer OOM.
pub const WS_OUTBOUND_CHANNEL_CAP: usize = 256;
/// Maximum concurrent WebSocket connections per account per endpoint.
pub const MAX_WS_SOCKETS_PER_ACCOUNT: usize = 8;

/// Single-use, short-lived WebSocket upgrade ticket payload.
#[derive(Debug, Clone)]
pub enum WsTicketKind {
    /// Ticket authorizing `/ws/notifications` for `user`.
    Notifications(UserAccount),
    /// Ticket authorizing `/ws/session` for `claims` + underlying `join_token`.
    Session {
        claims: JoinTokenClaims,
        join_token: String,
    },
}

/// Stored WebSocket ticket entry with expiration timestamp.
#[derive(Debug, Clone)]
pub struct WsTicketEntry {
    /// Target WebSocket stream and authenticated identity/claims.
    pub kind: WsTicketKind,
    /// UTC microsecond expiration timestamp.
    pub expires_at_us: i64,
}

/// Per-session autonomous AI Player rally scheduler state.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct SessionRallyState {
    /// Complete AI GM narration rounds dispatched so far since last human turn or reset.
    pub rounds_used: u32,
    /// Maximum rounds allowed before pausing (`1..=MAX_AUTONOMOUS_RALLY_ROUNDS`).
    pub max_rounds: u32,
    /// Whether autonomous rally progression is paused by an Observer/GM/Host.
    pub paused: bool,
}

impl Default for SessionRallyState {
    fn default() -> Self {
        Self {
            rounds_used: 0,
            max_rounds: 3,
            paused: false,
        }
    }
}

/// Monotonic connection token paired with a bounded WebSocket outbound channel (`(conn_id, tx)`).
pub type SessionSocketEntry = (u64, mpsc::Sender<String>);

/// Active WebSocket map keyed by `session_id -> (user_id -> (conn_id, tx))`.
pub type SessionSocketMap = HashMap<String, HashMap<String, SessionSocketEntry>>;

/// Shared application state for the Satya HTTP and WebSocket signaling server.
pub struct SignalingAppState {
    /// Persistent Argon2id user authentication and password-protected session manager.
    pub auth: AuthAndSessionManager,
    /// Multi-topic Apache Iggy and Avro container batch storage router.
    pub storage: Arc<EventLogRouter>,
    /// Active default campaign pack configured via `config/ai.toml` / `config/campaign.toml`.
    pub campaign_pack: String,
    /// Whether native TLS (`SATYA_TLS_CERT`/`SATYA_TLS_KEY`) is enabled on this server instance.
    pub tls_enabled: bool,
    /// Monotonically increasing sequence counter for emitted Avro event envelopes.
    pub sequence_counter: AtomicI64,
    /// Monotonically increasing WebSocket connection identifier to prevent reload disconnect races.
    pub next_conn_id: AtomicU64,
    /// Active WebSocket connections per `session_id -> (user_id -> (conn_id, tx))`.
    pub active_sockets: RwLock<SessionSocketMap>,
    /// Account-level notification WebSocket connections keyed by `user_id -> (conn_id -> tx)`.
    pub account_sockets: RwLock<HashMap<String, HashMap<u64, mpsc::Sender<String>>>>,
    /// Short-lived single-use WebSocket upgrade tickets keyed by `wst_<uuid>`.
    pub ws_tickets: RwLock<HashMap<String, WsTicketEntry>>,
    /// Sliding-window anti-bot rate limiter.
    pub rate_limiter: RateLimiter,
    /// Outbound email notifier for offline GM join-request alerts.
    pub email_notifier: Arc<dyn EmailNotifier>,
    /// Shared pooled internal HTTP client for AI GM, AI Player, and Google Workspace calls.
    pub ai_client: AiServiceClient,
    /// Session-scoped outbound reverse WebSocket bridge for user-hosted local AI GM servers.
    pub ai_agent_bridge: AiAgentBridgeHub,
    /// Per-session BYOK anti-abuse guardrails (pause switch, cooldowns, turn/spend caps).
    pub ai_guardrails: AiGmGuardrailsManager,
    /// Configured AI Player agents per `session_id -> (player_user_id -> SessionAiPlayerEntry)`.
    pub ai_players: RwLock<HashMap<String, HashMap<String, SessionAiPlayerEntry>>>,
    /// Per-session autonomous AI rally scheduler state (`session_id -> SessionRallyState`).
    pub ai_rally_counters: RwLock<HashMap<String, SessionRallyState>>,
}

impl SignalingAppState {
    /// Initializes a new [`SignalingAppState`] with persistent user accounts and topic storage sinks.
    pub async fn new(
        config: StorageConfig,
        base_dir: impl Into<PathBuf>,
    ) -> anyhow::Result<Arc<Self>> {
        Self::new_with_tls(config, base_dir, None).await
    }

    /// Initializes a new [`SignalingAppState`] with optional native TLS callback metadata
    /// configured before the background token-pruner task acquires a `Weak` reference.
    pub async fn new_with_tls(
        #[cfg_attr(not(test), allow(unused_mut))] mut config: StorageConfig,
        base_dir: impl Into<PathBuf>,
        tls_hint: Option<SignalingTlsHint>,
    ) -> anyhow::Result<Arc<Self>> {
        #[cfg(test)]
        if config.auth.seed_demo_accounts.is_none() {
            config.auth.seed_demo_accounts = Some(true);
        }
        let base_dir = base_dir.into();
        let campaign_pack = config.ai_gm.campaign_pack.clone();
        let auth =
            AuthAndSessionManager::new_with_quotas(&base_dir, &config.auth, config.quotas.clone())
                .await?;
        #[cfg(test)]
        if std::env::var_os("SATYA_CLOUD_MODE").is_none() {
            auth.set_cloud_mode(false);
        }
        let start_seq = auth.max_persisted_sequence_num().await.saturating_add(1);
        let email_notifier = build_email_notifier(&config.email, auth.db_pool().clone());
        let mut ai_client = AiServiceClient::new();
        let tls_enabled = if let Some(hint) = tls_hint {
            ai_client.set_signaling_tls_hint(hint.port, hint.leaf_cert_der_b64);
            true
        } else {
            false
        };
        let storage = Arc::new(EventLogRouter::new(config, &base_dir).await?);

        let app_state = Arc::new(Self {
            auth,
            storage,
            campaign_pack,
            tls_enabled,
            sequence_counter: AtomicI64::new(start_seq),
            next_conn_id: AtomicU64::new(1),
            active_sockets: RwLock::new(HashMap::new()),
            account_sockets: RwLock::new(HashMap::new()),
            ws_tickets: RwLock::new(HashMap::new()),
            rate_limiter: RateLimiter::new(),
            email_notifier,
            ai_client,
            ai_agent_bridge: AiAgentBridgeHub::new(),
            ai_guardrails: AiGmGuardrailsManager::new(),
            ai_players: RwLock::new(HashMap::new()),
            ai_rally_counters: RwLock::new(HashMap::new()),
        });

        let weak_state = Arc::downgrade(&app_state);
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(async move {
                let mut interval = tokio::time::interval(std::time::Duration::from_secs(600));
                interval.tick().await;
                loop {
                    interval.tick().await;
                    let Some(st) = weak_state.upgrade() else {
                        break;
                    };
                    st.auth.prune_expired_tokens().await;
                    let now_us = chrono::Utc::now().timestamp_micros();
                    st.ws_tickets
                        .write()
                        .await
                        .retain(|_, entry| entry.expires_at_us > now_us);
                }
            });
        }

        Ok(app_state)
    }

    /// Returns `true` if `user_id` currently has an open `/ws/notifications` or `/ws/session` socket.
    pub async fn is_user_online(&self, user_id: &str) -> bool {
        let has_acct_ws = self
            .account_sockets
            .read()
            .await
            .get(user_id)
            .is_some_and(|m| !m.is_empty());
        if has_acct_ws {
            return true;
        }
        let guard = self.active_sockets.read().await;
        guard.values().any(|room| room.contains_key(user_id))
    }

    /// Pushes an [`AccountWsPacket`] to every active `/ws/notifications` socket belonging to `user_id`.
    pub async fn send_account_notification(&self, user_id: &str, pkt: &AccountWsPacket) {
        let Ok(payload) = serde_json::to_string(pkt) else {
            return;
        };
        let guard = self.account_sockets.read().await;
        if let Some(conns) = guard.get(user_id) {
            for tx in conns.values() {
                let _ = tx.try_send(payload.clone());
            }
        }
    }

    /// Drops all active `/ws/notifications` outbound channels for `user_id` (closing those sockets).
    pub async fn disconnect_account_sockets(&self, user_id: &str) {
        self.account_sockets.write().await.remove(user_id);
    }

    /// Drops all active `/ws/session` sockets belonging to `user_id` across all rooms.
    pub async fn disconnect_user_session_sockets(&self, user_id: &str) {
        let mut guard = self.active_sockets.write().await;
        for room_map in guard.values_mut() {
            room_map.remove(user_id);
        }
    }

    /// Pushes a [`ServerWsPacket`] to `owner_user_id` across any active `/ws/session` room they are in.
    pub async fn send_user_live_session_packet(&self, user_id: &str, pkt: &ServerWsPacket) {
        let Ok(payload) = serde_json::to_string(pkt) else {
            return;
        };
        let guard = self.active_sockets.read().await;
        for room_map in guard.values() {
            if let Some((_, tx)) = room_map.get(user_id) {
                let _ = tx.try_send(payload.clone());
            }
        }
    }

    /// Returns the next monotonically increasing sequence number for event metadata.
    pub fn next_seq(&self) -> i64 {
        self.sequence_counter.fetch_add(1, Ordering::SeqCst)
    }

    /// Resolves which `Participant` records are stored in `ChatMessageEvent.recipients`
    /// and which `user_id`s should receive the live WebSocket frame.
    pub fn resolve_message_targets(
        sender: &Participant,
        visibility: MessageVisibility,
        requested_recipient_ids: &[String],
        roster: &[Participant],
    ) -> (Vec<Participant>, Vec<String>) {
        let mut recipient_records = Vec::new();
        let mut delivery_user_ids = vec![sender.user_id.clone()];

        match visibility {
            MessageVisibility::Public => {
                for p in roster {
                    recipient_records.push(p.clone());
                    if !delivery_user_ids.contains(&p.user_id) {
                        delivery_user_ids.push(p.user_id.clone());
                    }
                }
            }
            MessageVisibility::Private => {
                for p in roster {
                    if requested_recipient_ids.contains(&p.user_id) {
                        recipient_records.push(p.clone());
                        if !delivery_user_ids.contains(&p.user_id) {
                            delivery_user_ids.push(p.user_id.clone());
                        }
                    }
                }
            }
            MessageVisibility::GmOnly => {
                for p in roster {
                    if matches!(p.role, SessionRole::Gm | SessionRole::AiGm) {
                        recipient_records.push(p.clone());
                        if !delivery_user_ids.contains(&p.user_id) {
                            delivery_user_ids.push(p.user_id.clone());
                        }
                    }
                }
            }
            MessageVisibility::HostOnly => {
                for p in roster {
                    if p.role == SessionRole::Host {
                        recipient_records.push(p.clone());
                        if !delivery_user_ids.contains(&p.user_id) {
                            delivery_user_ids.push(p.user_id.clone());
                        }
                    }
                }
            }
        }

        (recipient_records, delivery_user_ids)
    }

    /// Sends a serialized JSON WebSocket packet to a targeted subset of `user_id`s in `session_id`.
    pub async fn send_to_users(
        &self,
        session_id: &str,
        target_user_ids: &[String],
        payload_json: &str,
    ) {
        let guard = self.active_sockets.read().await;
        if let Some(room_map) = guard.get(session_id) {
            for uid in target_user_ids {
                if let Some((_, tx)) = room_map.get(uid) {
                    let _ = tx.try_send(payload_json.to_string());
                }
            }
        }
    }

    /// Serializes and broadcasts `pkt` to every connected socket in `session_id`.
    pub async fn broadcast_packet(&self, session_id: &str, pkt: &ServerWsPacket) {
        if let Ok(payload) = serde_json::to_string(pkt) {
            self.broadcast_to_session(session_id, &payload).await;
        }
    }

    /// Serializes and sends `pkt` to a targeted subset of `recipient_ids` in `session_id`.
    pub async fn send_packet_to_users(
        &self,
        session_id: &str,
        recipient_ids: &[String],
        pkt: &ServerWsPacket,
    ) {
        if !recipient_ids.is_empty()
            && let Ok(payload) = serde_json::to_string(pkt)
        {
            self.send_to_users(session_id, recipient_ids, &payload)
                .await;
        }
    }

    /// Broadcasts `ServerWsPacket::RosterSync` to all sockets connected to `session_id`.
    pub async fn broadcast_roster_sync(&self, session_id: &str, roster: &[Participant]) {
        self.broadcast_packet(
            session_id,
            &ServerWsPacket::RosterSync {
                roster: roster.to_vec(),
            },
        )
        .await;
    }

    /// Broadcasts a serialized JSON WebSocket packet to every connected socket in `session_id`.
    pub async fn broadcast_to_session(&self, session_id: &str, payload_json: &str) {
        let guard = self.active_sockets.read().await;
        if let Some(room_map) = guard.get(session_id) {
            for (_, tx) in room_map.values() {
                let _ = tx.try_send(payload_json.to_string());
            }
        }
    }

    /// Persists `ev` to Apache Iggy (`chat-messages`) + SQLite (`session_event_history`) and delivers
    /// `ServerWsPacket::ChatEvent` strictly to authorized targets (`Public` -> all, otherwise
    /// targeted delivery list).
    pub async fn publish_chat_message(
        &self,
        session_id: &str,
        ev: &ChatMessageEvent,
        delivery_user_ids: &[String],
    ) {
        let _ = self.storage.log_chat_message(ev).await;
        self.auth.record_chat_event_to_db(session_id, ev).await;
        let pkt = ServerWsPacket::ChatEvent {
            event: Box::new(ev.clone()),
        };
        if ev.visibility == MessageVisibility::Public {
            self.broadcast_packet(session_id, &pkt).await;
        } else {
            self.send_packet_to_users(session_id, delivery_user_ids, &pkt)
                .await;
        }
    }

    /// Logs a [`TtrpgMechanicsEvent`] to Apache Iggy + SQLite and delivers
    /// `ServerWsPacket::TtrpgMechanicsEvent` + optional `ServerWsPacket::WgpuDiceRoll`
    /// either to the whole room (`target_user_ids: None`) or strictly to authorized GM recipients.
    pub async fn publish_mechanics_and_dice(
        &self,
        session_id: &str,
        event: &TtrpgMechanicsEvent,
        dice: Option<(&Participant, &WgpuDiceSpec)>,
        target_user_ids: Option<&[String]>,
    ) {
        let _ = self.storage.log_ttrpg_mechanics(event).await;
        self.auth
            .record_mechanics_event_to_db(session_id, event)
            .await;
        let mech_pkt = ServerWsPacket::TtrpgMechanicsEvent {
            event: Box::new(event.clone()),
        };
        match target_user_ids {
            Some(ids) => self.send_packet_to_users(session_id, ids, &mech_pkt).await,
            None => self.broadcast_packet(session_id, &mech_pkt).await,
        }
        if let Some((actor, spec)) = dice {
            let dice_pkt = ServerWsPacket::WgpuDiceRoll {
                actor: actor.clone(),
                spec: spec.clone(),
            };
            match target_user_ids {
                Some(ids) => self.send_packet_to_users(session_id, ids, &dice_pkt).await,
                None => self.broadcast_packet(session_id, &dice_pkt).await,
            }
        }
    }

    /// Sends an account-scoped `PendingCountSync` packet refreshing pending join-request badge counts.
    pub async fn push_pending_count_sync(&self, owner_user_id: &str) {
        let count = satya_session_store::count_pending_incoming_requests(
            self.auth.db_pool(),
            owner_user_id,
        )
        .await;
        self.send_account_notification(
            owner_user_id,
            &AccountWsPacket::PendingCountSync {
                pending_incoming_count: count,
            },
        )
        .await;
    }

    /// Broadcasts an out-of-band `SYSTEM_NOTICE` chat packet to all connected human participants
    /// (including `Observer`s) in `session_id` without failing silently when AI Agents have no socket.
    pub async fn broadcast_system_notice_to_humans(
        &self,
        session_id: &str,
        session_mode: SessionMode,
        sender: &Participant,
        roster: &[Participant],
        notice_body: &str,
    ) {
        let human_ids: Vec<String> = roster
            .iter()
            .filter(|p| p.participant_kind == satya_schema::ParticipantKind::Human)
            .map(|p| p.user_id.clone())
            .collect();
        if human_ids.is_empty() {
            return;
        }
        let Ok(meta) = self.storage.registry().build_metadata(
            self.next_seq(),
            subjects::CHAT_MESSAGE,
            1,
            session_id,
            session_mode,
        ) else {
            return;
        };
        let ev = satya_schema::ChatMessageEvent {
            metadata: meta,
            message_id: uuid::Uuid::now_v7().to_string(),
            sender: sender.clone(),
            visibility: MessageVisibility::Public,
            recipients: roster
                .iter()
                .filter(|p| p.participant_kind == satya_schema::ParticipantKind::Human)
                .cloned()
                .collect(),
            channel_context: satya_schema::ChannelContext::SystemNotice,
            reply_to_message_id: None,
            body: notice_body.to_string(),
            char_count: notice_body.chars().count() as i32,
            word_count: notice_body.split_whitespace().count() as i32,
            composition_time_ms: 0,
            is_edited: false,
        };
        let _ = self.storage.log_chat_message(&ev).await;
        self.auth.record_chat_event_to_db(session_id, &ev).await;
        let pkt_str = serde_json::json!({
            "type": "CHAT_EVENT",
            "event": ev
        })
        .to_string();
        self.send_to_users(session_id, &human_ids, &pkt_str).await;
    }

    /// Sends a private `SYSTEM_NOTICE` chat packet strictly to the specified user(s) in `session_id`
    /// without persisting it as public conversation history.
    pub async fn send_private_system_notice(
        &self,
        session_id: &str,
        session_mode: SessionMode,
        actor: &Participant,
        recipient_ids: &[String],
        message: impl Into<String>,
    ) {
        let notice_text = message.into();
        let Ok(meta) = self.storage.registry().build_metadata(
            self.next_seq(),
            subjects::CHAT_MESSAGE,
            1,
            session_id,
            session_mode,
        ) else {
            return;
        };
        let err_ev = ChatMessageEvent {
            metadata: meta,
            message_id: uuid::Uuid::now_v7().to_string(),
            sender: actor.clone(),
            visibility: MessageVisibility::Private,
            recipients: vec![actor.clone()],
            channel_context: satya_schema::ChannelContext::SystemNotice,
            reply_to_message_id: None,
            char_count: notice_text.chars().count() as i32,
            word_count: notice_text.split_whitespace().count() as i32,
            body: notice_text,
            composition_time_ms: 0,
            is_edited: false,
        };
        let pkt = ServerWsPacket::ChatEvent {
            event: Box::new(err_ev),
        };
        if recipient_ids.is_empty() {
            self.broadcast_packet(session_id, &pkt).await;
        } else {
            self.send_packet_to_users(session_id, recipient_ids, &pkt)
                .await;
        }
    }

    /// Removes the socket for `(session_id, user_id)` ONLY if its active `conn_id` matches `expected_conn_id`.
    /// Returns `true` if this socket was still the active connection (or `false` if superseded by a newer tab/reconnect).
    pub async fn unregister_ws_socket(
        &self,
        session_id: &str,
        user_id: &str,
        expected_conn_id: u64,
    ) -> bool {
        let mut guard = self.active_sockets.write().await;
        let Some(room_map) = guard.get_mut(session_id) else {
            return true;
        };
        match room_map.get(user_id) {
            Some((current_conn_id, _)) if *current_conn_id != expected_conn_id => false,
            Some(_) => {
                room_map.remove(user_id);
                true
            }
            None => true,
        }
    }

    /// Returns `true` if `(session_id, user_id)` currently has an open WebSocket connection.
    pub async fn has_active_ws_socket(&self, session_id: &str, user_id: &str) -> bool {
        let guard = self.active_sockets.read().await;
        guard
            .get(session_id)
            .is_some_and(|room_map| room_map.contains_key(user_id))
    }

    /// Cleans up active WebSocket state, logs `WebRtcTelemetryEvent` (`PEER_DISCONNECTED`) and
    /// `SessionLifecycleEvent` (`PARTICIPANT_LEFT` / `PARTICIPANT_DISCONNECTED`, plus `SESSION_ENDED`
    /// if no human or active AI Player participants remain), and broadcasts `PEER_DISCONNECTED` + `ROSTER_SYNC` to peers.
    pub async fn process_session_disconnect(
        &self,
        summary: &SessionDisconnectSummary,
        lifecycle_type: LifecycleEventType,
        reason: &str,
    ) {
        {
            let mut guard = self.active_sockets.write().await;
            if let Some(room_map) = guard.get_mut(&summary.session_id) {
                room_map.remove(&summary.departed_participant.user_id);
            }
        }

        // 1. Log WebRTC peer disconnect telemetry event
        if let Ok(meta) = self.storage.registry().build_metadata(
            self.next_seq(),
            subjects::WEBRTC_TELEMETRY,
            1,
            &summary.session_id,
            summary.session_mode,
        ) {
            let tel_ev = WebRtcTelemetryEvent {
                metadata: meta,
                local_participant: summary.departed_participant.clone(),
                remote_participant: None,
                event_kind: WebRtcEventKind::PeerDisconnected,
                ice_candidate_type: None,
                rtt_ms: None,
                jitter_ms: None,
                packet_loss_rate: None,
                available_outgoing_bitrate_bps: None,
                audio_muted: true,
                video_muted: true,
            };
            let _ = self.storage.log_webrtc_telemetry(&tel_ev).await;
        }

        // 2. Log SessionLifecycleEvent (PARTICIPANT_LEFT or PARTICIPANT_DISCONNECTED)
        if let Ok(meta) = self.storage.registry().build_metadata(
            self.next_seq(),
            subjects::SESSION_LIFECYCLE,
            1,
            &summary.session_id,
            summary.session_mode,
        ) {
            let ev = SessionLifecycleEvent {
                metadata: meta,
                lifecycle_type,
                actor: summary.departed_participant.clone(),
                target_participant: None,
                password_protected: true,
                roster_snapshot: summary.remaining_roster.clone(),
                reason: Some(reason.to_string()),
            };
            let _ = self.storage.log_session_lifecycle(&ev).await;
        }

        // 3. If no human participants or active autonomous AI Players remain, also log SESSION_ENDED
        if summary.remaining_human_count == 0
            && !summary.has_active_ai_players
            && let Ok(meta) = self.storage.registry().build_metadata(
                self.next_seq(),
                subjects::SESSION_LIFECYCLE,
                1,
                &summary.session_id,
                summary.session_mode,
            )
        {
            let ended_ev = SessionLifecycleEvent {
                metadata: meta,
                lifecycle_type: LifecycleEventType::SessionEnded,
                actor: summary.departed_participant.clone(),
                target_participant: None,
                password_protected: true,
                roster_snapshot: summary.remaining_roster.clone(),
                reason: Some("Last human participant disconnected from session".to_string()),
            };
            let _ = self.storage.log_session_lifecycle(&ended_ev).await;
        }

        // 4. Broadcast PEER_DISCONNECTED and updated ROSTER_SYNC to remaining connected peers
        if let Ok(peer_disc_msg) = serde_json::to_string(&ServerWsPacket::PeerDisconnected {
            participant: summary.departed_participant.clone(),
            reason: Some(reason.to_string()),
        }) {
            self.broadcast_to_session(&summary.session_id, &peer_disc_msg)
                .await;
        }

        if let Ok(sync_msg) = serde_json::to_string(&ServerWsPacket::RosterSync {
            roster: summary.remaining_roster.clone(),
        }) {
            self.broadcast_to_session(&summary.session_id, &sync_msg)
                .await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn new_with_tls_sets_tls_enabled_and_ai_client_hint_despite_weak_pruner() {
        let temp_dir = std::env::temp_dir().join(format!(
            "satya_state_tls_test_{}_{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        let temp_dir_plain = std::env::temp_dir().join(format!(
            "satya_state_plain_test_{}_{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));

        let expected_hint = SignalingTlsHint {
            port: 3443,
            leaf_cert_der_b64: "AQID".to_string(),
        };
        let state = SignalingAppState::new_with_tls(
            StorageConfig::default(),
            &temp_dir,
            Some(expected_hint.clone()),
        )
        .await
        .expect("SignalingAppState::new_with_tls succeeds");

        assert!(
            Arc::weak_count(&state) >= 1,
            "background pruner task holds a Weak pointer, which previously broke Arc::get_mut"
        );
        assert!(state.tls_enabled);
        assert_eq!(state.ai_client.signaling_tls_hint(), Some(&expected_hint));

        let plain_state = SignalingAppState::new(StorageConfig::default(), &temp_dir_plain)
            .await
            .expect("SignalingAppState::new succeeds");
        assert!(!plain_state.tls_enabled);
        assert!(plain_state.ai_client.signaling_tls_hint().is_none());

        drop(state);
        drop(plain_state);
        let _ = std::fs::remove_dir_all(&temp_dir);
        let _ = std::fs::remove_dir_all(&temp_dir_plain);
    }
}
