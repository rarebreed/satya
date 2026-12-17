//! Per-session BYOK AI GM anti-abuse guardrails (pause kill switch, per-player trigger
//! cooldowns, turn limits, and spend caps) preventing public-table bill draining.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::{
    Json,
    extract::{Path, State},
};
use satya_session_store::UserAccount;
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;

use crate::api_auth::{ApiError, AuthUser, CallerIdentity, SessionAccess};
use crate::state::SignalingAppState;

/// Default per-player cooldown (`5s`) applied automatically when a session uses a BYOK API key.
pub const DEFAULT_BYOK_PLAYER_COOLDOWN_SECS: u64 = 5;
/// Hard upper bound (`300s`) for per-player trigger cooldown.
pub const MAX_PLAYER_COOLDOWN_SECS: u64 = 300;
/// Hard upper bound (`10_000`) for per-session AI GM turn cap.
pub const MAX_SESSION_TURN_CAP: u32 = 10_000;

/// Per-session AI GM guardrail configuration.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiGmGuardrailsConfig {
    /// Kill switch pausing all automatic AI GM turn dispatches for the session.
    pub paused: bool,
    /// Optional explicit per-player trigger cooldown in seconds (`None` => 5s when BYOK active, 0s otherwise).
    pub per_player_cooldown_secs: Option<u64>,
    /// Optional cap on total AI GM turns dispatched during the session.
    pub max_turns_per_session: Option<u32>,
    /// Optional spend cap in USD based on reported session token usage.
    pub max_spend_usd: Option<f64>,
}

/// Request payload for `POST /api/sessions/:session_id/gm-config/guardrails`.
#[derive(Debug, Default, Deserialize)]
pub struct UpdateAiGmGuardrailsRequest {
    /// Optional pause toggle (`true` halts AI GM dispatches immediately).
    #[serde(default)]
    pub paused: Option<bool>,
    /// Optional per-player trigger cooldown in seconds (`0..=300`).
    #[serde(default)]
    pub per_player_cooldown_secs: Option<u64>,
    /// Optional max AI GM turns (`Some(0)` clears the cap).
    #[serde(default)]
    pub max_turns_per_session: Option<u32>,
    /// Optional max spend cap in USD (`Some(0.0)` or negative clears the cap).
    #[serde(default)]
    pub max_spend_usd: Option<f64>,
    /// Optional flag resetting `turns_used`, `reported_spend_usd`, and cooldown timers.
    #[serde(default)]
    pub reset_counters: bool,
}

/// Public snapshot of a session's AI GM guardrail configuration and live counters.
#[derive(Debug, Clone, Serialize)]
pub struct AiGmGuardrailsSnapshot {
    /// Session ID inspected.
    pub session_id: String,
    /// Active guardrail configuration.
    pub config: AiGmGuardrailsConfig,
    /// Total AI GM turns dispatched since session start or last counter reset.
    pub turns_used: u32,
    /// Cumulative reported AI GM spend in USD.
    pub reported_spend_usd: f64,
}

/// Reason an AI GM turn dispatch was blocked by [`AiGmGuardrailsManager`].
#[derive(Debug, Clone, PartialEq)]
pub enum AiGmGuardrailBlock {
    /// Session GM/Host paused the AI GM.
    Paused,
    /// Session reached its configured maximum turn count.
    TurnCapReached { limit: u32 },
    /// Session reached or exceeded its configured USD spend cap.
    SpendCapReached { limit_usd: f64, spent_usd: f64 },
    /// Triggering non-GM player is still within the per-player cooldown window.
    PlayerCooldown { retry_after_secs: u64 },
}

impl AiGmGuardrailBlock {
    /// Formats a concise user-facing system notice describing why the AI GM turn did not run.
    #[must_use]
    pub fn notice_message(&self) -> String {
        match self {
            Self::Paused => "[AI GM Paused] The session GM has paused AI GM replies.".to_string(),
            Self::TurnCapReached { limit } => format!(
                "[AI GM Guardrail] Session turn cap reached ({limit} turns). The GM can raise or reset the limit in AI GM settings."
            ),
            Self::SpendCapReached {
                limit_usd,
                spent_usd,
            } => format!(
                "[AI GM Guardrail] Session spend cap reached (${spent_usd:.4} / ${limit_usd:.2}). AI GM replies paused to protect BYOK budget."
            ),
            Self::PlayerCooldown { retry_after_secs } => format!(
                "[AI GM Cooldown] Please wait {retry_after_secs}s before triggering the AI GM again."
            ),
        }
    }
}

#[derive(Debug, Default)]
struct SessionGuardrailState {
    config: AiGmGuardrailsConfig,
    turns_used: u32,
    reported_spend_usd: f64,
    last_player_trigger: HashMap<String, Instant>,
}

/// In-memory manager enforcing per-session BYOK anti-abuse guardrails.
pub struct AiGmGuardrailsManager {
    sessions: RwLock<HashMap<String, SessionGuardrailState>>,
}

impl Default for AiGmGuardrailsManager {
    fn default() -> Self {
        Self::new()
    }
}

impl AiGmGuardrailsManager {
    /// Constructs a new [`AiGmGuardrailsManager`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            sessions: RwLock::new(HashMap::new()),
        }
    }

    /// Returns the current guardrail configuration and counters for `session_id`.
    pub async fn get_snapshot(&self, session_id: &str) -> AiGmGuardrailsSnapshot {
        let guard = self.sessions.read().await;
        let st = guard.get(session_id);
        AiGmGuardrailsSnapshot {
            session_id: session_id.to_string(),
            config: st.map(|s| s.config.clone()).unwrap_or_default(),
            turns_used: st.map_or(0, |s| s.turns_used),
            reported_spend_usd: st.map_or(0.0, |s| s.reported_spend_usd),
        }
    }

    /// Applies guardrail updates for `session_id` and returns the updated snapshot.
    pub async fn update_config(
        &self,
        session_id: &str,
        req: UpdateAiGmGuardrailsRequest,
    ) -> AiGmGuardrailsSnapshot {
        let mut guard = self.sessions.write().await;
        let entry = guard.entry(session_id.to_string()).or_default();
        if let Some(paused) = req.paused {
            entry.config.paused = paused;
        }
        if let Some(cd) = req.per_player_cooldown_secs {
            entry.config.per_player_cooldown_secs = Some(cd.min(MAX_PLAYER_COOLDOWN_SECS));
        }
        if let Some(max_turns) = req.max_turns_per_session {
            entry.config.max_turns_per_session = if max_turns == 0 {
                None
            } else {
                Some(max_turns.min(MAX_SESSION_TURN_CAP))
            };
        }
        if let Some(max_spend) = req.max_spend_usd {
            entry.config.max_spend_usd = if max_spend.is_finite() && max_spend > 0.0 {
                Some(max_spend)
            } else {
                None
            };
        }
        if req.reset_counters {
            entry.turns_used = 0;
            entry.reported_spend_usd = 0.0;
            entry.last_player_trigger.clear();
        }
        AiGmGuardrailsSnapshot {
            session_id: session_id.to_string(),
            config: entry.config.clone(),
            turns_used: entry.turns_used,
            reported_spend_usd: entry.reported_spend_usd,
        }
    }

    /// Records reported AI GM spend in USD for `session_id`.
    pub async fn record_spend_usd(
        &self,
        session_id: &str,
        amount_usd: f64,
        is_cumulative: bool,
    ) {
        if !amount_usd.is_finite() || amount_usd < 0.0 {
            return;
        }
        let mut guard = self.sessions.write().await;
        let entry = guard.entry(session_id.to_string()).or_default();
        if is_cumulative {
            let clamped = amount_usd.min(10_000.0);
            if clamped > entry.reported_spend_usd {
                entry.reported_spend_usd = clamped;
            }
        } else {
            let clamped = amount_usd.min(100.0);
            entry.reported_spend_usd = (entry.reported_spend_usd + clamped).min(10_000.0);
        }
    }

    /// Checks all session guardrails and, if permitted, records the turn and player timestamp.
    pub async fn check_and_record_turn(
        &self,
        session_id: &str,
        actor_user_id: &str,
        is_orchestrator: bool,
        has_byok_key: bool,
    ) -> Result<(), AiGmGuardrailBlock> {
        let mut guard = self.sessions.write().await;
        let entry = guard.entry(session_id.to_string()).or_default();

        if entry.config.paused {
            return Err(AiGmGuardrailBlock::Paused);
        }
        if let Some(limit) = entry.config.max_turns_per_session
            && entry.turns_used >= limit
        {
            return Err(AiGmGuardrailBlock::TurnCapReached { limit });
        }
        if let Some(limit_usd) = entry.config.max_spend_usd
            && entry.reported_spend_usd >= limit_usd
        {
            return Err(AiGmGuardrailBlock::SpendCapReached {
                limit_usd,
                spent_usd: entry.reported_spend_usd,
            });
        }

        let effective_cooldown = entry
            .config
            .per_player_cooldown_secs
            .unwrap_or(if has_byok_key {
                DEFAULT_BYOK_PLAYER_COOLDOWN_SECS
            } else {
                0
            });
        let now = Instant::now();
        if !is_orchestrator
            && effective_cooldown > 0
            && let Some(prev) = entry.last_player_trigger.get(actor_user_id)
        {
            let window = Duration::from_secs(effective_cooldown);
            let elapsed = now.saturating_duration_since(*prev);
            if elapsed < window {
                let remaining = window.saturating_sub(elapsed);
                let retry_after_secs = remaining.as_secs().max(1);
                return Err(AiGmGuardrailBlock::PlayerCooldown { retry_after_secs });
            }
        }

        entry.turns_used = entry.turns_used.saturating_add(1);
        if !is_orchestrator && effective_cooldown > 0 {
            entry
                .last_player_trigger
                .insert(actor_user_id.to_string(), now);
        }
        Ok(())
    }

    /// Removes all guardrail state for `session_id` when the session is deleted.
    pub async fn clear_session(&self, session_id: &str) {
        self.sessions.write().await.remove(session_id);
    }
}

/// Returns current AI GM guardrails & usage counters at `GET /api/sessions/:session_id/gm-config/guardrails`.
pub async fn get_session_gm_guardrails_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Json<AiGmGuardrailsSnapshot>, ApiError> {
    let caller = CallerIdentity::Human(user);
    let _ = SessionAccess::resolve(&state, &session_id, &caller).await?;
    Ok(Json(state.ai_guardrails.get_snapshot(&session_id).await))
}

/// Updates AI GM pause switch, cooldowns, or turn/spend caps at
/// `POST /api/sessions/:session_id/gm-config/guardrails`.
pub async fn update_session_gm_guardrails_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
    Json(req): Json<UpdateAiGmGuardrailsRequest>,
) -> Result<Json<AiGmGuardrailsSnapshot>, ApiError> {
    if !SessionAccess::session_exists(&state, &session_id).await {
        return Err(ApiError::not_found(format!(
            "Session '{}' does not exist",
            session_id.trim()
        )));
    }
    let is_orch = SessionAccess::can_orchestrate_ai_session(&state, &session_id, &user).await;
    let _user_ref: &UserAccount = &user;
    if !is_orch {
        return Err(ApiError::forbidden(
            "Only the session GM or host can update AI GM guardrails",
        ));
    }
    Ok(Json(
        state.ai_guardrails.update_config(&session_id, req).await,
    ))
}
