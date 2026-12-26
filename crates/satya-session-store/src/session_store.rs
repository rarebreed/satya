//! Persistent SQLite session metadata, AI Player configs, participant bindings,
//! visibility-filtered event replay, session rehydration, and session resume logic.

use std::collections::HashMap;

use chrono::Utc;
use satya_schema::{
    AiPlayerConfig, AiProviderKind, CharacterSheetRecord, ChatMessageEvent, CodedEnum,
    GmMapUpdateRequest, MessageVisibility, Participant, ParticipantKind, ResumeSessionRequest,
    SavedSessionSummary, SessionHistorySnapshot, SessionMode, SessionRole, TtrpgMechanicsEvent,
};
use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::auth::{AuthAndSessionManager, ProtectedSession, SessionAiGmVault, UserAccount};
use crate::crypto::verify_secret_async;
use crate::db::{DbEnum, SessionHistoryEventKind, SqliteRowExt};
use crate::error::StoreError;
use crate::validation::{validate_display_name, validate_password_upper_bound};

struct SessionHistoryInsert<'a> {
    session_id: &'a str,
    sequence_num: i64,
    kind: SessionHistoryEventKind,
    timestamp_us: i64,
    sender_user_id: &'a str,
    visibility: MessageVisibility,
    payload_json: String,
}

/// Persisted JSON envelope inside `saved_sessions.ai_provider_json` (never stores `api_key`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PersistedAiGmMeta {
    pub(crate) provider: AiProviderKind,
    pub(crate) model_id: String,
    #[serde(default)]
    pub(crate) vision_model_id: Option<String>,
    pub(crate) temperature: f32,
    pub(crate) persona_id: String,
    #[serde(default)]
    pub(crate) base_url: Option<String>,
}

impl From<&SessionAiGmVault> for PersistedAiGmMeta {
    fn from(v: &SessionAiGmVault) -> Self {
        Self {
            provider: v.provider,
            model_id: v.model_id.clone(),
            vision_model_id: v.vision_model_id.clone(),
            temperature: v.temperature,
            persona_id: v.persona_id.clone(),
            base_url: v.base_url.clone(),
        }
    }
}

impl AuthAndSessionManager {
    /// Returns the maximum `sequence_num` stored in `session_event_history` (`0` if empty).
    pub async fn max_persisted_sequence_num(&self) -> i64 {
        sqlx::query_scalar::<_, Option<i64>>("SELECT MAX(sequence_num) FROM session_event_history")
            .fetch_one(&self.db_pool)
            .await
            .ok()
            .flatten()
            .unwrap_or(0)
    }

    /// Loads `(host_user_id, password_hash, active_map, created_at_us)` for an existing saved session if present.
    pub async fn load_saved_session_meta_from_db(
        &self,
        session_id: &str,
    ) -> Option<(String, String, Option<GmMapUpdateRequest>, i64)> {
        let row = sqlx::query(
            "SELECT host_user_id, password_hash, active_map_json, created_at_us FROM saved_sessions WHERE session_id = ?1",
        )
        .bind(session_id)
        .fetch_optional(&self.db_pool)
        .await
        .ok()??;

        let host_user_id: String = row.try_get("host_user_id").ok()?;
        let password_hash: String = row.try_get("password_hash").ok()?;
        let active_map: Option<GmMapUpdateRequest> = row.get_json("active_map_json");
        let created_at_us: i64 = row.try_get("created_at_us").ok()?;
        Some((host_user_id, password_hash, active_map, created_at_us))
    }

    /// Loads the previously bound `character_id` for `(session_id, user_id)` if saved.
    pub async fn load_saved_participant_character_id(
        &self,
        session_id: &str,
        user_id: &str,
    ) -> Option<String> {
        sqlx::query_scalar::<_, Option<String>>(
            "SELECT character_id FROM session_participants WHERE session_id = ?1 AND user_id = ?2",
        )
        .bind(session_id)
        .bind(user_id)
        .fetch_optional(&self.db_pool)
        .await
        .ok()
        .flatten()
        .flatten()
        .filter(|s| !s.trim().is_empty())
    }

    /// Loads the previously saved [`SessionRole`] for `(session_id, user_id)` if present.
    pub async fn load_saved_participant_role(
        &self,
        session_id: &str,
        user_id: &str,
    ) -> Option<SessionRole> {
        sqlx::query_scalar::<_, String>(
            "SELECT role FROM session_participants WHERE session_id = ?1 AND user_id = ?2",
        )
        .bind(session_id)
        .bind(user_id)
        .fetch_optional(&self.db_pool)
        .await
        .ok()
        .flatten()
        .map(|s| SessionRole::from_code_str_or_default(&s))
    }

    /// Persists an autonomous AI Player's metadata (never secrets) into SQLite `session_ai_players`.
    pub async fn upsert_session_ai_player_to_db(&self, session_id: &str, cfg: &AiPlayerConfig) {
        let Some(uid) = cfg
            .user_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            return;
        };
        let now_us = Utc::now().timestamp_micros();
        let _ = sqlx::query(
            r#"
            INSERT INTO session_ai_players (
                session_id, user_id, display_name, character_id, persona_prompt,
                provider, model_id, service_url, auto_respond, max_rally_turns, updated_at_us
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
            ON CONFLICT(session_id, user_id) DO UPDATE SET
                display_name = excluded.display_name,
                character_id = excluded.character_id,
                persona_prompt = excluded.persona_prompt,
                provider = excluded.provider,
                model_id = excluded.model_id,
                service_url = excluded.service_url,
                auto_respond = excluded.auto_respond,
                max_rally_turns = excluded.max_rally_turns,
                updated_at_us = excluded.updated_at_us
            "#,
        )
        .bind(session_id)
        .bind(uid)
        .bind(cfg.display_name.as_deref().unwrap_or(uid))
        .bind(cfg.character_id.as_deref())
        .bind(cfg.persona_prompt.as_deref().unwrap_or(""))
        .bind(cfg.provider.unwrap_or_default().code())
        .bind(cfg.model_id.as_deref().unwrap_or("gemma4:12b"))
        .bind(cfg.service_url.as_deref())
        .bind(i64::from(cfg.auto_respond))
        .bind(i64::from(cfg.max_rally_turns))
        .bind(now_us)
        .execute(&self.db_pool)
        .await;
    }

    /// Removes a persisted AI Player configuration from `session_ai_players`.
    pub async fn delete_session_ai_player_from_db(&self, session_id: &str, player_user_id: &str) {
        let _ =
            sqlx::query("DELETE FROM session_ai_players WHERE session_id = ?1 AND user_id = ?2")
                .bind(session_id.trim())
                .bind(player_user_id.trim())
                .execute(&self.db_pool)
                .await;
    }

    /// Loads persisted [`AiPlayerConfig`] entries for `session_id` from SQLite `session_ai_players`.
    pub async fn load_session_ai_players_from_db(&self, session_id: &str) -> Vec<AiPlayerConfig> {
        let Ok(rows) = sqlx::query(
            r#"
            SELECT user_id, display_name, character_id, persona_prompt,
                   provider, model_id, service_url, auto_respond, max_rally_turns
            FROM session_ai_players
            WHERE session_id = ?1
            ORDER BY user_id ASC
            "#,
        )
        .bind(session_id.trim())
        .fetch_all(&self.db_pool)
        .await
        else {
            return Vec::new();
        };
        rows.into_iter()
            .filter_map(|r| {
                let provider = r
                    .get_enum::<AiProviderKind>("provider")
                    .or(Some(AiProviderKind::Ollama));
                Some(AiPlayerConfig {
                    user_id: Some(r.try_get::<String, _>("user_id").ok()?),
                    display_name: r.try_get::<String, _>("display_name").ok(),
                    character_id: r.get_opt_nonempty_str("character_id"),
                    persona_prompt: r.try_get::<String, _>("persona_prompt").ok(),
                    provider,
                    model_id: r.try_get::<String, _>("model_id").ok(),
                    service_url: r.get_opt_nonempty_str("service_url"),
                    auto_respond: r.get_bool("auto_respond", true),
                    max_rally_turns: r
                        .try_get::<i64, _>("max_rally_turns")
                        .unwrap_or(2)
                        .clamp(1, 10) as u32,
                })
            })
            .collect()
    }

    /// Persists session metadata to SQLite `saved_sessions` (never storing BYOK API keys).
    pub async fn persist_session_metadata_to_db(
        &self,
        session: &ProtectedSession,
        enable_ai_gm: bool,
    ) {
        let now_us = Utc::now().timestamp_micros();
        let active_map_json = session
            .active_map
            .as_ref()
            .and_then(|m| serde_json::to_string(m).ok());
        let ai_meta_json = session
            .ai_gm_vault
            .as_ref()
            .and_then(|v| serde_json::to_string(&PersistedAiGmMeta::from(v)).ok());
        let has_ai_gm =
            enable_ai_gm || session.roster.values().any(|p| p.role == SessionRole::AiGm);

        let _ = sqlx::query(
            r#"
            INSERT INTO saved_sessions (
                session_id, password_hash, session_mode, host_user_id, owner_user_id,
                campaign_id, title, is_discoverable, allow_join_requests, campaign_tag,
                enable_ai_gm, ai_provider_json, active_map_json, created_at_us, updated_at_us
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
            ON CONFLICT(session_id) DO UPDATE SET
                password_hash = excluded.password_hash,
                session_mode = excluded.session_mode,
                owner_user_id = COALESCE(NULLIF(excluded.owner_user_id, ''), saved_sessions.owner_user_id, saved_sessions.host_user_id),
                campaign_id = COALESCE(excluded.campaign_id, saved_sessions.campaign_id),
                title = COALESCE(excluded.title, saved_sessions.title),
                is_discoverable = excluded.is_discoverable,
                allow_join_requests = excluded.allow_join_requests,
                campaign_tag = excluded.campaign_tag,
                enable_ai_gm = excluded.enable_ai_gm,
                ai_provider_json = COALESCE(excluded.ai_provider_json, saved_sessions.ai_provider_json),
                active_map_json = COALESCE(excluded.active_map_json, saved_sessions.active_map_json),
                updated_at_us = excluded.updated_at_us
            "#,
        )
        .bind(&session.session_id)
        .bind(&session.password_hash)
        .bind(DbEnum(session.session_mode))
        .bind(&session.host_user_id)
        .bind(&session.owner_user_id)
        .bind(&session.campaign_id)
        .bind(&session.title)
        .bind(i64::from(session.is_discoverable))
        .bind(i64::from(session.allow_join_requests))
        .bind(&session.campaign_tag)
        .bind(i64::from(has_ai_gm))
        .bind(ai_meta_json)
        .bind(active_map_json)
        .bind(session.created_at_us)
        .bind(now_us)
        .execute(&self.db_pool)
        .await;
    }

    /// Updates the persisted non-secret AI GM provider configuration on `saved_sessions`.
    pub async fn persist_session_ai_gm_meta_to_db(
        &self,
        session_id: &str,
        vault: &SessionAiGmVault,
    ) {
        let now_us = Utc::now().timestamp_micros();
        let ai_meta_json = serde_json::to_string(&PersistedAiGmMeta::from(vault)).ok();
        let _ = sqlx::query(
            "UPDATE saved_sessions SET enable_ai_gm = 1, ai_provider_json = ?1, updated_at_us = ?2 WHERE session_id = ?3",
        )
        .bind(ai_meta_json)
        .bind(now_us)
        .bind(session_id)
        .execute(&self.db_pool)
        .await;
    }

    /// Updates `active_map_json` on `saved_sessions`.
    pub async fn persist_session_active_map_to_db(
        &self,
        session_id: &str,
        map: &GmMapUpdateRequest,
    ) {
        let now_us = Utc::now().timestamp_micros();
        if let Ok(json_str) = serde_json::to_string(map) {
            let _ = sqlx::query(
                "UPDATE saved_sessions SET active_map_json = ?1, updated_at_us = ?2 WHERE session_id = ?3",
            )
            .bind(json_str)
            .bind(now_us)
            .bind(session_id)
            .execute(&self.db_pool)
            .await;
        }
    }

    /// Upserts a human participant's membership and character binding in `session_participants`.
    pub async fn persist_session_participant_to_db(
        &self,
        session_id: &str,
        participant: &Participant,
    ) {
        if participant.participant_kind != ParticipantKind::Human {
            return;
        }
        let now_us = Utc::now().timestamp_micros();
        let _ = sqlx::query(
            r#"
            INSERT INTO session_participants (
                session_id, user_id, username, display_name, role, character_id, updated_at_us
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            ON CONFLICT(session_id, user_id) DO UPDATE SET
                username = excluded.username,
                display_name = excluded.display_name,
                role = excluded.role,
                character_id = COALESCE(excluded.character_id, session_participants.character_id),
                updated_at_us = excluded.updated_at_us
            "#,
        )
        .bind(session_id)
        .bind(&participant.user_id)
        .bind(&participant.username)
        .bind(&participant.display_name)
        .bind(DbEnum(participant.role))
        .bind(&participant.character_id)
        .bind(now_us)
        .execute(&self.db_pool)
        .await;

        let _ = sqlx::query("UPDATE saved_sessions SET updated_at_us = ?1 WHERE session_id = ?2")
            .bind(now_us)
            .bind(session_id)
            .execute(&self.db_pool)
            .await;
    }

    /// Lazily rehydrates a [`ProtectedSession`] from SQLite into `self.sessions` if not currently in memory.
    pub async fn rehydrate_session_from_db(&self, session_id: &str) -> Option<ProtectedSession> {
        let sid = session_id.trim();
        if let Some(existing) = self.sessions.read().await.get(sid).cloned() {
            return Some(existing);
        }

        let row = sqlx::query(
            r#"
            SELECT session_id, password_hash, session_mode, host_user_id, owner_user_id,
                   campaign_id, title, is_discoverable, allow_join_requests, campaign_tag,
                   enable_ai_gm, ai_provider_json, active_map_json, created_at_us
            FROM saved_sessions
            WHERE session_id = ?1
            "#,
        )
        .bind(sid)
        .fetch_optional(&self.db_pool)
        .await
        .ok()??;

        let password_hash: String = row.try_get("password_hash").ok()?;
        let mode_str: String = row.try_get("session_mode").ok()?;
        let session_mode = SessionMode::from_code_str_or_default(&mode_str);
        let host_user_id: String = row.try_get("host_user_id").ok()?;
        let owner_user_id = row
            .get_opt_nonempty_str("owner_user_id")
            .unwrap_or_else(|| host_user_id.clone());
        let campaign_id = row.get_opt_nonempty_str("campaign_id");
        let title = row.get_opt_nonempty_str("title");
        let is_discoverable = row.get_bool("is_discoverable", true);
        let allow_join_requests = row.get_bool("allow_join_requests", true);
        let campaign_tag: String = row.try_get("campaign_tag").ok()?;
        let enable_ai_gm = row.get_bool("enable_ai_gm", false);
        let ai_meta: Option<PersistedAiGmMeta> = row.get_json("ai_provider_json");
        let active_map: Option<GmMapUpdateRequest> = row.get_json("active_map_json");
        let created_at_us: i64 = row
            .try_get("created_at_us")
            .unwrap_or_else(|_| Utc::now().timestamp_micros());

        let mut roster = HashMap::new();
        let mut ai_gm_vault = None;
        if session_mode == SessionMode::Ttrpg && enable_ai_gm {
            if let Some(meta) = ai_meta {
                let composite_model_id =
                    Self::format_composite_model_id(meta.provider.code(), &meta.model_id);
                let mut ai_p = Participant::ai_gm(sid, &composite_model_id, &meta.persona_id);
                if let Some(info) = ai_p.ai_agent_info.as_mut() {
                    info.temperature = meta.temperature;
                }
                roster.insert(ai_p.user_id.clone(), ai_p);
                ai_gm_vault = Some(SessionAiGmVault {
                    sponsor_user_id: host_user_id.clone(),
                    provider: meta.provider,
                    model_id: meta.model_id,
                    vision_model_id: meta.vision_model_id,
                    temperature: meta.temperature,
                    persona_id: meta.persona_id,
                    base_url: meta.base_url,
                    api_key: None,
                });
            } else {
                let ai_p = Participant::ai_gm(sid, "satya-gm-v1", "harsh-reality-arbiter");
                roster.insert(ai_p.user_id.clone(), ai_p);
            }
        }

        for ai_cfg in &self.load_session_ai_players_from_db(sid).await {
            let Some(uid) = ai_cfg
                .user_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let display_name = ai_cfg.display_name.as_deref().unwrap_or(uid);
            let prov = ai_cfg.provider.unwrap_or_default().code();
            let model = ai_cfg.model_id.as_deref().unwrap_or("gemma4:12b");
            let composite = Self::format_composite_model_id(prov, model);
            let ai_part = Participant::ai_player(
                uid,
                display_name,
                ai_cfg.character_id.clone(),
                &composite,
                "tactical-party-player",
            );
            roster.insert(uid.to_string(), ai_part);
        }

        let roster_vec: Vec<Participant> = roster.values().cloned().collect();
        let mut gm_documents = self
            .load_persistent_gm_docs_from_db(sid, Some(&host_user_id))
            .await;
        let mut gm_memories = self
            .load_persistent_gm_memories_from_db(sid, Some(&host_user_id))
            .await;
        if !campaign_tag.trim().is_empty() && !campaign_tag.eq_ignore_ascii_case(sid) {
            for doc in self
                .load_persistent_gm_docs_from_db(&campaign_tag, Some(&host_user_id))
                .await
            {
                if !gm_documents.iter().any(|d| d.doc_id == doc.doc_id) {
                    gm_documents.push(doc);
                }
            }
            for mem in self
                .load_persistent_gm_memories_from_db(&campaign_tag, Some(&host_user_id))
                .await
            {
                Self::push_memory_dedup_npc(&mut gm_memories, mem);
            }
        }
        let combat_tracker = self.load_or_init_combat_tracker(sid, &roster_vec).await;

        let rehydrated = ProtectedSession {
            session_id: sid.to_string(),
            password_hash,
            session_mode,
            host_user_id,
            owner_user_id,
            campaign_id,
            title,
            is_discoverable,
            allow_join_requests,
            roster,
            ai_gm_vault,
            active_map,
            gm_documents,
            campaign_tag,
            gm_memories,
            combat_tracker,
            created_at_us,
        };

        let mut guard = self.sessions.write().await;
        let entry = guard
            .entry(sid.to_string())
            .or_insert_with(|| rehydrated.clone());
        Some(entry.clone())
    }

    /// Unified writer for both chat and mechanics events into SQLite `session_event_history`.
    async fn record_session_history_event_to_db(&self, row: SessionHistoryInsert<'_>) {
        let sid = row.session_id.trim();
        let _ = sqlx::query(
            r#"
            INSERT OR REPLACE INTO session_event_history (
                session_id, sequence_num, event_kind, timestamp_us, sender_user_id, visibility, payload_json
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            "#,
        )
        .bind(sid)
        .bind(row.sequence_num)
        .bind(DbEnum(row.kind))
        .bind(row.timestamp_us)
        .bind(row.sender_user_id)
        .bind(DbEnum(row.visibility))
        .bind(row.payload_json)
        .execute(&self.db_pool)
        .await;

        let _ = sqlx::query("UPDATE saved_sessions SET updated_at_us = ?1 WHERE session_id = ?2")
            .bind(row.timestamp_us)
            .bind(sid)
            .execute(&self.db_pool)
            .await;
    }

    /// Appends a [`ChatMessageEvent`] to SQLite `session_event_history`.
    pub async fn record_chat_event_to_db(&self, session_id: &str, ev: &ChatMessageEvent) {
        let Ok(payload_json) = serde_json::to_string(ev) else {
            return;
        };
        self.record_session_history_event_to_db(SessionHistoryInsert {
            session_id,
            sequence_num: ev.metadata.sequence_num,
            kind: SessionHistoryEventKind::Chat,
            timestamp_us: ev.metadata.effective_timestamp_us(),
            sender_user_id: &ev.sender.user_id,
            visibility: ev.visibility,
            payload_json,
        })
        .await;
    }

    /// Appends a [`TtrpgMechanicsEvent`] to SQLite `session_event_history`.
    pub async fn record_mechanics_event_to_db(&self, session_id: &str, ev: &TtrpgMechanicsEvent) {
        let Ok(payload_json) = serde_json::to_string(ev) else {
            return;
        };
        self.record_session_history_event_to_db(SessionHistoryInsert {
            session_id,
            sequence_num: ev.metadata.sequence_num,
            kind: SessionHistoryEventKind::Mechanics,
            timestamp_us: ev.metadata.effective_timestamp_us(),
            sender_user_id: &ev.actor.user_id,
            visibility: MessageVisibility::Public,
            payload_json,
        })
        .await;
    }

    /// Evaluates whether `ev` is authorized to be viewed by `(user_id, role)` under Satya's visibility rules.
    #[must_use]
    pub fn is_chat_event_visible_to(
        ev: &ChatMessageEvent,
        user_id: &str,
        role: SessionRole,
        has_human_gm: bool,
    ) -> bool {
        match ev.visibility {
            MessageVisibility::Public => true,
            MessageVisibility::Private => {
                ev.sender.user_id == user_id || ev.recipients.iter().any(|r| r.user_id == user_id)
            }
            MessageVisibility::GmOnly => {
                ev.sender.user_id == user_id
                    || role.is_human_gm_or_co_gm()
                    || (!has_human_gm && ev.recipients.iter().any(|r| r.user_id == user_id))
            }
            MessageVisibility::HostOnly => {
                ev.sender.user_id == user_id
                    || role == SessionRole::Host
                    || ev.recipients.iter().any(|r| r.user_id == user_id)
            }
        }
    }

    /// Queries SQLite for historical chat and mechanics events in `session_id` visible to
    /// `(user_id, role)` (bounded to latest 2000 rows).
    pub async fn load_visible_events_from_db(
        &self,
        session_id: &str,
        user_id: &str,
        role: SessionRole,
        has_human_gm: bool,
    ) -> (Vec<ChatMessageEvent>, Vec<TtrpgMechanicsEvent>) {
        let mut rows = sqlx::query(
            r#"
            SELECT event_kind, payload_json
            FROM session_event_history
            WHERE session_id = ?1
            ORDER BY sequence_num DESC, timestamp_us DESC
            LIMIT 2000
            "#,
        )
        .bind(session_id.trim())
        .fetch_all(&self.db_pool)
        .await
        .unwrap_or_default();
        rows.reverse();

        let mut chat_events = Vec::new();
        let mut mechanics_events = Vec::new();
        for row in rows {
            let Some(kind) = row.get_enum::<SessionHistoryEventKind>("event_kind") else {
                continue;
            };
            let Ok(payload_json) = row.try_get::<String, _>("payload_json") else {
                continue;
            };
            match kind {
                SessionHistoryEventKind::Chat => {
                    if let Ok(ev) = serde_json::from_str::<ChatMessageEvent>(&payload_json)
                        && Self::is_chat_event_visible_to(&ev, user_id, role, has_human_gm)
                    {
                        chat_events.push(ev);
                    }
                }
                SessionHistoryEventKind::Mechanics => {
                    if let Ok(ev) = serde_json::from_str::<TtrpgMechanicsEvent>(&payload_json) {
                        mechanics_events.push(ev);
                    }
                }
            }
        }

        (chat_events, mechanics_events)
    }

    /// Checks whether any human GM is registered in `session_id` (active roster or `session_participants`).
    pub async fn session_has_human_gm(&self, session_id: &str) -> bool {
        let sid = session_id.trim();
        if let Some(session) = self.sessions.read().await.get(sid)
            && session
                .roster
                .values()
                .any(|p| p.participant_kind == ParticipantKind::Human && p.role == SessionRole::Gm)
        {
            return true;
        }
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM session_participants WHERE session_id = ?1 AND role = 'GM'",
        )
        .bind(sid)
        .fetch_one(&self.db_pool)
        .await
        .unwrap_or(0);
        count > 0
    }

    /// Builds a visibility-filtered [`SessionHistorySnapshot`] for `participant` entering or resuming `session_id`.
    pub async fn build_session_history_snapshot(
        &self,
        session_id: &str,
        participant: &Participant,
    ) -> SessionHistorySnapshot {
        let sid = session_id.trim();
        let has_human_gm = self.session_has_human_gm(sid).await;
        let (chat_events, mechanics_events) = self
            .load_visible_events_from_db(sid, &participant.user_id, participant.role, has_human_gm)
            .await;

        let can_see_gm_secrets = participant.role.is_gm_or_co_gm();
        let (active_map, combat_tracker) = {
            let guard = self.sessions.read().await;
            if let Some(s) = guard.get(sid) {
                let filtered_tracker = Self::filter_combat_tracker_for_viewer(
                    &s.combat_tracker,
                    s.active_map.as_ref(),
                    can_see_gm_secrets,
                );
                (
                    s.active_map
                        .as_ref()
                        .map(|m| m.filtered_for_role(participant.role)),
                    Some(filtered_tracker),
                )
            } else {
                (None, None)
            }
        };

        let bound_character = if let Some(cid) = participant.character_id.as_deref() {
            sqlx::query_scalar::<_, String>(
                "SELECT sheet_json FROM characters WHERE character_id = ?1",
            )
            .bind(cid)
            .fetch_optional(&self.db_pool)
            .await
            .ok()
            .flatten()
            .and_then(|raw| serde_json::from_str::<CharacterSheetRecord>(&raw).ok())
        } else {
            None
        };

        SessionHistorySnapshot {
            chat_events,
            mechanics_events,
            active_map,
            combat_tracker,
            bound_character,
        }
    }

    /// Lists all saved sessions in which `user_id` has participated or hosted, ordered by `updated_at_us DESC`.
    pub async fn list_saved_sessions_for_user(&self, user_id: &str) -> Vec<SavedSessionSummary> {
        let rows = sqlx::query(
            r#"
            SELECT s.session_id,
                   s.session_mode,
                   s.host_user_id,
                   COALESCE(NULLIF(s.owner_user_id, ''), s.host_user_id) AS owner_user_id,
                   s.campaign_id,
                   c.title AS campaign_title,
                   s.title AS session_title,
                   s.is_discoverable,
                   s.campaign_tag,
                   s.enable_ai_gm,
                   s.created_at_us,
                   s.updated_at_us,
                   COALESCE(sp.role, CASE WHEN s.session_mode = 'MEETING' THEN 'HOST' ELSE 'GM' END) AS user_role,
                   COALESCE(sp.display_name, '') AS user_display_name,
                   sp.character_id AS user_character_id,
                   (SELECT COUNT(*) FROM session_event_history h WHERE h.session_id = s.session_id AND h.event_kind = 'CHAT') AS chat_count,
                   (SELECT COUNT(*) FROM session_event_history h WHERE h.session_id = s.session_id AND h.event_kind = 'MECHANICS') AS mech_count
            FROM saved_sessions s
            LEFT JOIN campaigns c
                ON c.campaign_id = s.campaign_id
            LEFT JOIN session_participants sp
                ON sp.session_id = s.session_id AND sp.user_id = ?1
            WHERE s.host_user_id = ?1 OR s.owner_user_id = ?1 OR sp.user_id IS NOT NULL
            ORDER BY s.updated_at_us DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.db_pool)
        .await
        .unwrap_or_default();

        let active_guard = self.sessions.read().await;
        let mut summaries = Vec::with_capacity(rows.len());
        for row in rows {
            let Ok(sid) = row.try_get::<String, _>("session_id") else {
                continue;
            };
            let mode_str: String = row.try_get("session_mode").unwrap_or_default();
            let role_str: String = row.try_get("user_role").unwrap_or_default();
            let active_human_count = active_guard
                .get(&sid)
                .map(|s| {
                    s.roster
                        .values()
                        .filter(|p| p.participant_kind == ParticipantKind::Human)
                        .count()
                })
                .unwrap_or(0);

            summaries.push(SavedSessionSummary {
                session_id: sid,
                session_mode: SessionMode::from_code_str_or_default(&mode_str),
                role: SessionRole::from_code_str_or_default(&role_str),
                display_name: row.try_get("user_display_name").unwrap_or_default(),
                host_user_id: row.try_get("host_user_id").unwrap_or_default(),
                owner_user_id: row.try_get("owner_user_id").unwrap_or_default(),
                campaign_id: row.get_opt_nonempty_str("campaign_id"),
                campaign_title: row.get_opt_nonempty_str("campaign_title"),
                title: row.get_opt_nonempty_str("session_title"),
                is_discoverable: row.get_bool("is_discoverable", true),
                campaign_tag: row.try_get("campaign_tag").unwrap_or_default(),
                has_ai_gm: row.get_bool("enable_ai_gm", false),
                character_id: row.try_get("user_character_id").ok().flatten(),
                chat_event_count: row.try_get::<i64, _>("chat_count").unwrap_or(0).max(0) as usize,
                mechanics_event_count: row.try_get::<i64, _>("mech_count").unwrap_or(0).max(0)
                    as usize,
                active_human_count,
                created_at_us: row.try_get("created_at_us").unwrap_or(0),
                updated_at_us: row.try_get("updated_at_us").unwrap_or(0),
            });
        }
        summaries
    }

    /// Resumes a saved or active session for `user`, rehydrating from SQLite if needed.
    pub async fn resume_session(
        &self,
        user: &UserAccount,
        req: &ResumeSessionRequest,
    ) -> Result<
        (
            String,
            SessionMode,
            Participant,
            Vec<Participant>,
            SessionHistorySnapshot,
        ),
        StoreError,
    > {
        let sid = req.session_id.trim();
        if sid.is_empty() {
            return Err(StoreError::Validation(
                "session_id cannot be empty".to_string(),
            ));
        }
        if let Some(pwd) = req.session_password.as_deref() {
            validate_password_upper_bound(pwd).map_err(StoreError::Validation)?;
        }
        if let Some(dname) = req
            .display_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            validate_display_name(dname).map_err(StoreError::Validation)?;
        }

        if !self.sessions.read().await.contains_key(sid) {
            self.rehydrate_session_from_db(sid)
                .await
                .ok_or_else(|| {
                    StoreError::NotFound(format!("Saved session '{sid}' does not exist"))
                })?;
        }

        let saved_part_row = sqlx::query(
            "SELECT display_name, role, character_id FROM session_participants WHERE session_id = ?1 AND user_id = ?2",
        )
        .bind(sid)
        .bind(&user.user_id)
        .fetch_optional(&self.db_pool)
        .await
        .ok()
        .flatten();

        let saved_display_name = saved_part_row
            .as_ref()
            .and_then(|r| r.get_opt_nonempty_str("display_name"));
        let saved_role: Option<SessionRole> = saved_part_row
            .as_ref()
            .and_then(|r| r.try_get::<String, _>("role").ok())
            .map(|s| SessionRole::from_code_str_or_default(&s));
        let saved_cid = saved_part_row
            .as_ref()
            .and_then(|r| r.get_opt_nonempty_str("character_id"));

        let has_valid_join_token = if let Some(jtok) = req
            .join_token
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            self.verify_join_token(jtok)
                .await
                .is_some_and(|c| c.session_id == sid && c.participant.user_id == user.user_id)
        } else {
            false
        };

        let (needs_pw_check, stored_pw_hash) = {
            let guard = self.sessions.read().await;
            let session = guard
                .get(sid)
                .ok_or_else(|| StoreError::NotFound(format!("Session '{sid}' does not exist")))?;
            let is_known_member = session.host_user_id == user.user_id
                || saved_part_row.is_some()
                || session.roster.contains_key(&user.user_id);
            (
                !has_valid_join_token && !is_known_member,
                session.password_hash.clone(),
            )
        };

        if needs_pw_check {
            match req.session_password.as_deref().filter(|s| !s.is_empty()) {
                Some(pwd) => {
                    if !verify_secret_async(pwd.to_string(), stored_pw_hash).await {
                        return Err(StoreError::Unauthorized(format!(
                            "Invalid session password for session '{sid}'"
                        )));
                    }
                }
                None => {
                    return Err(StoreError::Unauthorized(format!(
                        "Session password is required to join session '{sid}' for the first time"
                    )));
                }
            }
        }

        let (mode, self_participant, roster_vec) = {
            let mut guard = self.sessions.write().await;
            let session = guard
                .get_mut(sid)
                .ok_or_else(|| StoreError::NotFound(format!("Session '{sid}' does not exist")))?;

            let resolved_role = req.role.or(saved_role).unwrap_or_else(|| {
                if session.host_user_id == user.user_id {
                    match session.session_mode {
                        SessionMode::Ttrpg => SessionRole::Gm,
                        SessionMode::Meeting => SessionRole::Host,
                    }
                } else {
                    match session.session_mode {
                        SessionMode::Ttrpg => SessionRole::Player,
                        SessionMode::Meeting => SessionRole::Participant,
                    }
                }
            });
            if resolved_role == SessionRole::AiGm {
                return Err(StoreError::Forbidden(
                    "Human participants cannot resume with the AI_GM role".to_string(),
                ));
            }
            if saved_role == Some(SessionRole::Observer)
                && resolved_role != SessionRole::Observer
                && session.host_user_id != user.user_id
            {
                return Err(StoreError::Forbidden(
                    "Observers cannot escalate their role on session resume".to_string(),
                ));
            }
            if matches!(resolved_role, SessionRole::Gm | SessionRole::Host)
                && !matches!(saved_role, Some(SessionRole::Gm | SessionRole::Host))
            {
                return Err(StoreError::Forbidden(
                    "Cannot escalate role to GM/HOST on session resume".to_string(),
                ));
            }
            if resolved_role == SessionRole::SoloGm
                && !matches!(saved_role, Some(SessionRole::SoloGm))
            {
                let has_ai_gm = session.roster.values().any(|p| p.role == SessionRole::AiGm);
                let has_other_human_actor = session.roster.values().any(|p| {
                    p.user_id != user.user_id
                        && p.participant_kind == ParticipantKind::Human
                        && matches!(
                            p.role,
                            SessionRole::Gm | SessionRole::Player | SessionRole::SoloGm
                        )
                });
                if session.host_user_id != user.user_id || !has_ai_gm || has_other_human_actor {
                    return Err(StoreError::Forbidden(
                        "Cannot switch to SOLO_GM unless you are the host of a solo AI GM session"
                            .to_string(),
                    ));
                }
            }

            let resolved_display_name = req
                .display_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
                .or(saved_display_name);

            let mut self_participant =
                user.as_participant(resolved_role, resolved_display_name.as_deref());
            if let Some(cid) = saved_cid {
                self_participant.character_id = Some(cid);
            }

            session
                .roster
                .insert(self_participant.user_id.clone(), self_participant.clone());
            Self::sync_combatant_into_tracker(&mut session.combat_tracker, &self_participant);
            let roster_vec: Vec<Participant> = session.roster.values().cloned().collect();
            (session.session_mode, self_participant, roster_vec)
        };

        self.persist_session_participant_to_db(sid, &self_participant)
            .await;

        let join_token = self
            .mint_join_token(sid, mode, self_participant.clone())
            .await;

        let history = self
            .build_session_history_snapshot(sid, &self_participant)
            .await;

        Ok((join_token, mode, self_participant, roster_vec, history))
    }

    /// Resolves a session's owner user ID from live memory or `saved_sessions` in SQLite.
    pub async fn get_saved_session_owner_user_id(&self, session_id: &str) -> Option<String> {
        let sid = session_id.trim();
        if let Some(owner_id) = self
            .sessions
            .read()
            .await
            .get(sid)
            .map(|s| s.owner_user_id.clone())
        {
            return Some(owner_id);
        }
        let row = sqlx::query(
            "SELECT COALESCE(NULLIF(owner_user_id, ''), host_user_id) AS owner_id FROM saved_sessions WHERE session_id = ?1",
        )
        .bind(sid)
        .fetch_optional(&self.db_pool)
        .await
        .ok()
        .flatten()?;
        row.try_get::<String, _>("owner_id")
            .ok()
            .filter(|s| !s.trim().is_empty())
    }

    /// Opaque handle for recording outbound email audit entries without exposing `sqlx`.
    #[must_use]
    pub fn email_outbox_store(&self) -> EmailOutboxStore {
        EmailOutboxStore {
            pool: self.db_pool.clone(),
        }
    }

    /// Inserts an outbound email delivery or local-outbox audit row into `email_outbox`.
    pub async fn record_email_outbox(
        &self,
        to_email: &str,
        subject: &str,
        body_text: &str,
        request_id: &str,
        status: &str,
    ) -> Result<String, StoreError> {
        self.email_outbox_store()
            .record_email_outbox(to_email, subject, body_text, request_id, status)
            .await
    }
}

/// Cloneable, `sqlx`-encapsulated handle for persisting rows into `email_outbox`.
#[derive(Debug, Clone)]
pub struct EmailOutboxStore {
    pool: sqlx::SqlitePool,
}

impl EmailOutboxStore {
    /// Inserts an outbound email delivery or local-outbox audit row into `email_outbox`.
    pub async fn record_email_outbox(
        &self,
        to_email: &str,
        subject: &str,
        body_text: &str,
        request_id: &str,
        status: &str,
    ) -> Result<String, StoreError> {
        let outbox_id = format!("mail_{}", uuid::Uuid::now_v7());
        let now_us = Utc::now().timestamp_micros();
        sqlx::query(
            r#"
            INSERT INTO email_outbox (outbox_id, to_email, subject, body_text, request_id, status, created_at_us)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            "#,
        )
        .bind(&outbox_id)
        .bind(to_email)
        .bind(subject)
        .bind(body_text)
        .bind(request_id)
        .bind(status)
        .bind(now_us)
        .execute(&self.pool)
        .await?;
        Ok(outbox_id)
    }
}
