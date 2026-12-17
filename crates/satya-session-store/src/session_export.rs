//! Axum-free session transcript formatting and portable `.satyasession` snapshot export/import
//! helpers for [`AuthAndSessionManager`].

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use satya_maps::sanitize_and_validate_map;
use satya_schema::{
    AccountRole, ImportSessionSnapshotRequest, MessageVisibility, Participant, SavedSessionSummary,
    SessionHistorySnapshot, SessionMode, SessionRole, SessionSnapshotBundle, SessionTranscriptItem,
    SessionTranscriptItemKind, SessionTranscriptResponse,
};

use crate::auth::{AuthAndSessionManager, ProtectedSession, UserAccount};
use crate::error::StoreError;
use crate::validation::sanitize_and_guard_gm_document;

fn format_timestamp_us_iso(ts_us: i64) -> String {
    DateTime::<Utc>::from_timestamp_micros(ts_us)
        .map(|dt| dt.format("%Y-%m-%d %H:%M:%S UTC").to_string())
        .unwrap_or_else(|| ts_us.to_string())
}

impl AuthAndSessionManager {
    /// Resolves `(session_mode, role, campaign_tag)` for `user` in `session_id`, rehydrating
    /// from SQLite if needed and denying unauthorized callers with [`StoreError`].
    pub async fn resolve_authorized_member_role(
        &self,
        session_id: &str,
        user: &UserAccount,
    ) -> Result<(SessionMode, SessionRole, String), StoreError> {
        let sid = session_id.trim();
        if !self.sessions.read().await.contains_key(sid) {
            self.rehydrate_session_from_db(sid)
                .await
                .ok_or_else(|| StoreError::NotFound(format!("Session '{sid}' does not exist")))?;
        }

        let (mode, host_user_id, live_role, campaign_tag) = {
            let guard = self.sessions.read().await;
            let s = guard
                .get(sid)
                .ok_or_else(|| StoreError::NotFound(format!("Session '{sid}' does not exist")))?;
            (
                s.session_mode,
                s.host_user_id.clone(),
                s.roster.get(&user.user_id).map(|p| p.role),
                s.campaign_tag.clone(),
            )
        };

        let role = if let Some(r) = live_role {
            r
        } else if let Some(saved_role) = self.load_saved_participant_role(sid, &user.user_id).await
        {
            saved_role
        } else if host_user_id == user.user_id {
            match mode {
                SessionMode::Ttrpg => SessionRole::Gm,
                SessionMode::Meeting => SessionRole::Host,
            }
        } else {
            return Err(StoreError::Forbidden(format!(
                "User '{}' is not a member of session '{sid}'",
                user.username
            )));
        };

        Ok((mode, role, campaign_tag))
    }

    /// Builds a chronological, visibility-filtered [`SessionTranscriptResponse`] for `user` in `session_id`.
    pub async fn build_session_transcript(
        &self,
        session_id: &str,
        user: &UserAccount,
    ) -> Result<SessionTranscriptResponse, StoreError> {
        let sid = session_id.trim();
        let (session_mode, role, _campaign_tag) =
            self.resolve_authorized_member_role(sid, user).await?;
        let has_human_gm = self.session_has_human_gm(sid).await;
        let (chat_events, mechanics_events) = self
            .load_visible_events_from_db(sid, &user.user_id, role, has_human_gm)
            .await;

        let mut items: Vec<SessionTranscriptItem> =
            Vec::with_capacity(chat_events.len() + mechanics_events.len());
        for ev in chat_events {
            items.push(SessionTranscriptItem {
                sequence_num: ev.metadata.sequence_num,
                timestamp_us: ev.metadata.effective_timestamp_us(),
                kind: SessionTranscriptItemKind::Chat,
                actor_display_name: ev.sender.display_name.clone(),
                actor_role: ev.sender.role,
                visibility: ev.visibility,
                summary_markdown: ev.body.clone(),
                chat_event: Some(ev),
                mechanics_event: None,
            });
        }
        for ev in mechanics_events {
            let n_pairs = (ev.dice_rolled_d20.len() / 2).max(1);
            let summary = format!(
                "**{}** rolled `{}` (`N={}x2d20`, `Control C={}`, `TN_eff={}`) -> **{}** (`{}` successes, cost `{}` ticks){}",
                ev.actor.display_name,
                ev.skill_name.as_deref().unwrap_or("Action"),
                n_pairs,
                ev.attribute_tn.unwrap_or(10),
                ev.difficulty_rating.unwrap_or(20),
                ev.outcome_tier.code(),
                ev.successes_counted,
                ev.action_count_cost.unwrap_or(0),
                ev.notes
                    .as_deref()
                    .filter(|n| !n.is_empty())
                    .map(|n| format!(" — _{n}_"))
                    .unwrap_or_default()
            );
            items.push(SessionTranscriptItem {
                sequence_num: ev.metadata.sequence_num,
                timestamp_us: ev.metadata.effective_timestamp_us(),
                kind: SessionTranscriptItemKind::MechanicsRoll,
                actor_display_name: ev.actor.display_name.clone(),
                actor_role: ev.actor.role,
                visibility: MessageVisibility::Public,
                summary_markdown: summary,
                chat_event: None,
                mechanics_event: Some(ev),
            });
        }

        items.sort_by(|a, b| {
            a.sequence_num
                .cmp(&b.sequence_num)
                .then_with(|| a.timestamp_us.cmp(&b.timestamp_us))
        });

        Ok(SessionTranscriptResponse {
            session_id: sid.to_string(),
            session_mode,
            exported_at_us: Utc::now().timestamp_micros(),
            exported_by_user_id: user.user_id.clone(),
            exported_by_role: role,
            total_items: items.len(),
            items,
        })
    }

    /// Formats a chronological slice of [`SessionTranscriptItem`]s into Markdown using canonical wire codes.
    #[must_use]
    pub fn format_session_transcript_markdown(
        session_id: &str,
        session_mode: SessionMode,
        exported_at_us: i64,
        items: &[SessionTranscriptItem],
    ) -> String {
        let exported_iso = format_timestamp_us_iso(exported_at_us);
        let mut out = String::with_capacity(2048 + items.len() * 160);
        out.push_str(&format!("# Satya Session Transcript: `{session_id}`\n\n"));
        out.push_str(&format!(
            "- **Session Mode**: `{}`\n- **Exported At (UTC)**: `{}`\n- **Total Events**: `{}`\n\n---\n\n",
            session_mode.code(),
            exported_iso,
            items.len()
        ));

        for item in items {
            let ts = format_timestamp_us_iso(item.timestamp_us);
            let vis_tag = match item.visibility {
                MessageVisibility::Public => "",
                MessageVisibility::Private => " `[PRIVATE]`",
                MessageVisibility::GmOnly => " `[GM_ONLY]`",
                MessageVisibility::HostOnly => " `[HOST_ONLY]`",
            };
            let kind_tag = match item.kind {
                SessionTranscriptItemKind::Chat => "",
                SessionTranscriptItemKind::MechanicsRoll => " `[ROLL]`",
            };
            out.push_str(&format!(
                "### `#{} · {} · {} ({})`{}{}\n\n{}\n\n",
                item.sequence_num,
                ts,
                item.actor_display_name,
                item.actor_role.code(),
                vis_tag,
                kind_tag,
                item.summary_markdown
            ));
        }

        out
    }

    /// Exports a role-filtered portable `.satyasession` [`SessionSnapshotBundle`].
    pub async fn export_session_snapshot(
        &self,
        session_id: &str,
        user: &UserAccount,
    ) -> Result<SessionSnapshotBundle, StoreError> {
        let sid = session_id.trim();
        let (session_mode, role, campaign_tag) =
            self.resolve_authorized_member_role(sid, user).await?;
        let has_human_gm = self.session_has_human_gm(sid).await;
        let (chat_events, mechanics_events) = self
            .load_visible_events_from_db(sid, &user.user_id, role, has_human_gm)
            .await;

        let (roster, active_map, combat_tracker, gm_memories) = {
            let guard = self.sessions.read().await;
            let session = guard
                .get(sid)
                .ok_or_else(|| StoreError::NotFound(format!("Session '{sid}' not found")))?;
            let is_gm = role.is_human_gm_or_co_gm();
            let roster_vec: Vec<Participant> = session.roster.values().cloned().collect();
            let memories = if is_gm {
                session.gm_memories.clone()
            } else {
                Vec::new()
            };
            let filtered_map = session.active_map.as_ref().map(|m| {
                if is_gm {
                    m.clone()
                } else {
                    m.filtered_for_role(role)
                }
            });
            let filtered_tracker = Self::filter_combat_tracker_for_viewer(
                &session.combat_tracker,
                session.active_map.as_ref(),
                is_gm,
            );
            (roster_vec, filtered_map, Some(filtered_tracker), memories)
        };

        let gm_documents = if role == SessionRole::Observer {
            Vec::new()
        } else {
            self.list_session_gm_documents_for_user(sid, &user.user_id)
                .await
                .unwrap_or_default()
        };

        let is_gm = role.is_human_gm_or_co_gm();
        let mut session_characters = self.load_session_characters_from_db(sid, &roster).await;
        if !is_gm {
            for sheet in &mut session_characters {
                if sheet.owner_user_id != user.user_id {
                    sheet.notes = None;
                }
            }
        }
        let ai_players = self.load_session_ai_players_from_db(sid).await;

        Ok(SessionSnapshotBundle {
            format_version: 1,
            exported_at_us: Utc::now().timestamp_micros(),
            session_id: sid.to_string(),
            session_mode,
            campaign_tag,
            roster,
            active_map,
            combat_tracker,
            gm_documents,
            gm_memories,
            session_characters,
            chat_events,
            mechanics_events,
            ai_players,
        })
    }

    /// Imports a portable `.satyasession` [`ImportSessionSnapshotRequest`], persisting its state
    /// and history into SQLite and joining `user` into the restored session.
    pub async fn import_session_snapshot(
        &self,
        user: &UserAccount,
        req: ImportSessionSnapshotRequest,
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
        if !user.account_role.can_host_sessions() {
            return Err(StoreError::Forbidden(format!(
                "Account role '{}' cannot host or import sessions; GM or Admin privilege is required",
                user.account_role.as_db_str()
            )));
        }

        let target_sid = req
            .session_id_override
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| req.bundle.session_id.trim())
            .to_string();

        crate::validation::validate_session_slug(&target_sid)
            .map_err(|e| StoreError::Validation(format!("Invalid imported session_id: {e}")))?;
        if req.session_password.trim().is_empty() {
            return Err(StoreError::Validation(
                "session_password cannot be empty when importing a session".to_string(),
            ));
        }
        crate::validation::validate_password_upper_bound(&req.session_password)
            .map_err(|e| StoreError::Validation(e.to_string()))?;

        if req.bundle.chat_events.len() > 5_000
            || req.bundle.mechanics_events.len() > 5_000
            || req.bundle.gm_documents.len() > 200
            || req.bundle.gm_memories.len() > 1_000
            || req.bundle.roster.len() > 100
            || req.bundle.ai_players.len() > 16
        {
            return Err(StoreError::Validation(
                "Imported session bundle exceeds maximum allowed record counts".to_string(),
            ));
        }

        let live_owner = self
            .sessions
            .read()
            .await
            .get(&target_sid)
            .map(|s| (s.owner_user_id.clone(), s.host_user_id.clone()));
        let saved_meta = self.load_saved_session_meta_from_db(&target_sid).await;
        if live_owner.is_some() || saved_meta.is_some() {
            let is_owner = user.account_role == AccountRole::Admin
                || live_owner
                    .as_ref()
                    .is_some_and(|(o, h)| o == &user.user_id || h == &user.user_id)
                || saved_meta
                    .as_ref()
                    .is_some_and(|(h, _, _, _)| h == &user.user_id);
            if !is_owner {
                return Err(StoreError::Forbidden(format!(
                    "Session '{target_sid}' already exists; only the session owner or Admin may import over it"
                )));
            }
        } else {
            let quota = self.compute_account_quota_usage(user).await;
            if quota.sessions_used >= quota.sessions_limit {
                return Err(StoreError::QuotaExceeded(format!(
                    "Quota exceeded: maximum {} sessions per GM reached (delete old sessions to reclaim quota)",
                    quota.sessions_limit
                )));
            }
        }

        let password_hash = Self::hash_secret_async(req.session_password.clone()).await?;
        let session_mode = req.bundle.session_mode;
        let role = req.role.unwrap_or(match session_mode {
            SessionMode::Ttrpg => SessionRole::Gm,
            SessionMode::Meeting => SessionRole::Host,
        });
        if role == SessionRole::AiGm {
            return Err(StoreError::Validation(
                "Human participants cannot import a session with the AI_GM role".to_string(),
            ));
        }

        let mut self_participant = user.as_participant(role, None);
        for sheet_rec in &req.bundle.session_characters {
            if sheet_rec.owner_user_id == user.user_id {
                self_participant.character_id = Some(sheet_rec.character_id.clone());
            }
        }

        let mut roster = HashMap::new();
        roster.insert(self_participant.user_id.clone(), self_participant.clone());
        for p in &req.bundle.roster {
            if p.role == SessionRole::AiGm {
                let mut ai_p = p.clone();
                ai_p.user_id = format!("ai-gm-{target_sid}");
                roster.insert(ai_p.user_id.clone(), ai_p);
            }
        }
        for mut ai_cfg in req.bundle.ai_players.clone() {
            let raw_uid = ai_cfg
                .user_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("ai-player-1");
            if !raw_uid.starts_with("ai-player-") {
                continue;
            }
            let uid = raw_uid.to_string();
            ai_cfg.user_id = Some(uid.clone());
            // Strip untrusted service URLs from portable `.satyasession` bundles to block SSRF smuggling.
            ai_cfg.service_url = None;
            self.upsert_session_ai_player_to_db(&target_sid, &ai_cfg)
                .await;
            let prov = ai_cfg.provider.unwrap_or_default().code();
            let model = ai_cfg.model_id.as_deref().unwrap_or("gemma4:12b");
            let composite = Self::format_composite_model_id(prov, model);
            let ai_p = Participant::ai_player(
                &uid,
                ai_cfg.display_name.as_deref().unwrap_or(&uid),
                ai_cfg.character_id.clone(),
                &composite,
                "tactical-party-player",
            );
            roster.insert(uid, ai_p);
        }
        let roster_vec: Vec<Participant> = roster.values().cloned().collect();

        let mut combat_tracker = match req.bundle.combat_tracker {
            Some(ct) => ct,
            None => {
                self.load_or_init_combat_tracker(&target_sid, &roster_vec)
                    .await
            }
        };
        combat_tracker.session_id = target_sid.clone();
        Self::sync_combatant_into_tracker(&mut combat_tracker, &self_participant);
        self.persist_combat_tracker_to_db(&target_sid, &combat_tracker)
            .await;

        let mut gm_documents = req.bundle.gm_documents;
        for doc in &mut gm_documents {
            let (clean_title, clean_body, flagged) =
                sanitize_and_guard_gm_document(&doc.title, &doc.sanitized_content)?;
            doc.title = clean_title;
            doc.sanitized_content = clean_body;
            doc.char_count = doc.sanitized_content.chars().count();
            doc.safety_flagged = doc.safety_flagged || flagged;
            doc.session_id = target_sid.clone();
            doc.campaign_tag = Some(target_sid.clone());
            doc.uploader_user_id = user.user_id.clone();
            doc.uploader_display_name = user.display_name.clone();
            let sid_prefix = format!("{target_sid}::");
            if !doc.doc_id.starts_with(&sid_prefix) {
                doc.doc_id = format!("{sid_prefix}{}", doc.doc_id);
            }
            if doc.is_persistent {
                let _ = self.persist_gm_doc_to_db(doc).await;
            }
        }

        let mut gm_memories = req.bundle.gm_memories;
        for mem in &mut gm_memories {
            let (clean_title, clean_content, _) =
                sanitize_and_guard_gm_document(&mem.title, &mem.content)?;
            mem.title = clean_title;
            mem.content = clean_content;
            mem.session_id = target_sid.clone();
            mem.campaign_tag = target_sid.clone();
            mem.author_user_id = user.user_id.clone();
            mem.author_display_name = user.display_name.clone();
            let sid_prefix = format!("{target_sid}::");
            if !mem.memory_id.starts_with(&sid_prefix) {
                mem.memory_id = format!("{sid_prefix}{}", mem.memory_id);
            }
            if mem.is_persistent {
                let _ = self.persist_gm_memory_to_db(mem).await;
            }
        }

        let mut active_map = req.bundle.active_map;
        if let Some(ref mut map) = active_map {
            sanitize_and_validate_map(map).map_err(StoreError::Validation)?;
        }

        let has_ai_gm = roster.values().any(|p| p.role == SessionRole::AiGm);
        let session_obj = ProtectedSession {
            session_id: target_sid.clone(),
            password_hash,
            session_mode,
            host_user_id: user.user_id.clone(),
            owner_user_id: user.user_id.clone(),
            campaign_id: None,
            title: None,
            is_discoverable: true,
            allow_join_requests: true,
            roster,
            ai_gm_vault: None,
            active_map,
            gm_documents,
            campaign_tag: target_sid.clone(),
            gm_memories,
            combat_tracker,
            created_at_us: Utc::now().timestamp_micros(),
        };

        self.persist_session_metadata_to_db(&session_obj, has_ai_gm)
            .await;
        self.persist_session_participant_to_db(&target_sid, &self_participant)
            .await;

        for mut chat_ev in req.bundle.chat_events {
            chat_ev.metadata.session_id = target_sid.clone();
            self.record_chat_event_to_db(&target_sid, &chat_ev).await;
        }
        for mut mech_ev in req.bundle.mechanics_events {
            mech_ev.metadata.session_id = target_sid.clone();
            self.record_mechanics_event_to_db(&target_sid, &mech_ev, MessageVisibility::Public)
                .await;
        }

        self.sessions
            .write()
            .await
            .insert(target_sid.clone(), session_obj);

        let join_token = self
            .mint_join_token(&target_sid, session_mode, self_participant.clone())
            .await;

        let history = self
            .build_session_history_snapshot(&target_sid, &self_participant)
            .await;

        Ok((
            join_token,
            session_mode,
            self_participant,
            roster_vec,
            history,
        ))
    }

    /// Convenience helper listing saved session summaries for `user`.
    pub async fn list_saved_sessions_for_account(
        &self,
        user: &UserAccount,
    ) -> Vec<SavedSessionSummary> {
        self.list_saved_sessions_for_user(&user.user_id).await
    }
}
