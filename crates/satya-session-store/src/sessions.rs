//! Session lifecycle operations (`create_session_with_params`, `join_session_with_approval`,
//! `leave_session_with_options`, `configure_session_ai_gm`, `get_session_gm_context`,
//! `bind_character_to_session`, and token revocation).

use std::collections::HashMap;

use chrono::Utc;
use satya_schema::{
    AccountRole, AiGmOperatingMode, AiGmProviderConfig, CharacterSheetRecord, CodedEnum,
    CombatTrackerState, GmContextResponse, GmDocumentRecord, GmMapUpdateRequest, Participant,
    ParticipantKind, SessionMode, SessionRole,
};
use sqlx::Row;
use uuid::Uuid;

use crate::auth::{
    AuthAndSessionManager, JoinTokenClaims, ProtectedSession, SessionAiGmVault,
    SessionDisconnectSummary, UserAccount,
};
use crate::crypto::{hash_secret_async, verify_secret_async};
use crate::error::StoreError;
use crate::validation::{
    validate_api_key_header_safe, validate_display_name, validate_password_upper_bound,
    validate_session_slug, validate_title,
};

/// Parameter bundle for creating or reopening a password-protected session via
/// [`AuthAndSessionManager::create_session_with_params`].
pub struct CreateSessionParams<'a> {
    /// Requested unique session identifier slug.
    pub session_id: &'a str,
    /// Plaintext session password to hash/verify.
    pub session_password: &'a str,
    /// Session mode (`TTRPG` or `MEETING`).
    pub session_mode: SessionMode,
    /// Requested role of the session creator.
    pub role: SessionRole,
    /// Optional per-session display name override.
    pub display_name_override: Option<String>,
    /// Whether AI GM support is enabled for TTRPG mode.
    pub enable_ai_gm: bool,
    /// Optional parent campaign ID to link under.
    pub campaign_id: Option<&'a str>,
    /// Optional session title shown in directory/menus.
    pub title: Option<String>,
    /// Whether the session is listed in discoverable directory search.
    pub is_discoverable: bool,
    /// Whether external players can submit request-to-join applications.
    pub allow_join_requests: bool,
}

/// Parameter bundle for provisioning an offline approved campaign session via
/// [`AuthAndSessionManager::provision_approved_campaign_session`].
pub struct ProvisionCampaignSessionParams<'a> {
    /// Owning campaign identifier.
    pub campaign_id: &'a str,
    /// Campaign URL slug used as `campaign_tag`.
    pub campaign_slug: &'a str,
    /// New unique session identifier slug.
    pub session_id: &'a str,
    /// Session title.
    pub title: &'a str,
    /// Target session mode (`TTRPG` or `MEETING`).
    pub session_mode: SessionMode,
    /// Whether AI GM support is enabled.
    pub enable_ai_gm: bool,
}

impl AuthAndSessionManager {
    /// Formats a composite `<provider>/<model_id>` identifier if `model_id` does not already
    /// include a provider prefix.
    #[must_use]
    pub(crate) fn format_composite_model_id(provider: &str, model_id: &str) -> String {
        if model_id.contains('/') {
            model_id.to_string()
        } else {
            format!("{provider}/{model_id}")
        }
    }

    /// Mints and registers a short-lived WebSocket `join_token` for `participant` in `session_id`.
    pub(crate) async fn mint_join_token(
        &self,
        session_id: &str,
        session_mode: SessionMode,
        participant: Participant,
    ) -> String {
        let join_token = crate::crypto::generate_secure_token("join_");
        let join_expires_at_us = Utc::now().timestamp_micros()
            + (self.quotas.join_token_ttl_secs as i64).saturating_mul(1_000_000);
        self.join_tokens.write().await.insert(
            join_token.clone(),
            JoinTokenClaims {
                session_id: session_id.to_string(),
                session_mode,
                participant,
                expires_at_us: join_expires_at_us,
            },
        );
        join_token
    }

    /// Provisions a newly approved campaign session in SQLite (`saved_sessions` + owner `session_participants`)
    /// without placing an offline owner into the active live WebSocket roster.
    pub async fn provision_approved_campaign_session(
        &self,
        owner: &UserAccount,
        params: ProvisionCampaignSessionParams<'_>,
    ) -> Result<(), StoreError> {
        let sid = params.session_id.trim();
        if sid.is_empty() {
            return Err(StoreError::Validation(
                "session_id cannot be empty".to_string(),
            ));
        }
        if self.sessions.read().await.contains_key(sid)
            || self.load_saved_session_meta_from_db(sid).await.is_some()
        {
            return Err(StoreError::Conflict(format!("Session '{sid}' already exists")));
        }

        let limits = self.effective_limits_for_user(owner);
        let total_limit = limits.sessions_limit;
        let total_used: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM saved_sessions WHERE COALESCE(NULLIF(owner_user_id, ''), host_user_id) = ?1",
        )
        .bind(&owner.user_id)
        .fetch_one(&self.db_pool)
        .await
        .unwrap_or(0);
        if (total_used.max(0) as usize) >= total_limit {
            return Err(StoreError::QuotaExceeded(format!(
                "Quota exceeded: maximum {total_limit} sessions reached (delete old sessions to reclaim quota)"
            )));
        }
        let per_camp_limit = limits.sessions_per_campaign_limit;
        let camp_used: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM saved_sessions WHERE campaign_id = ?1")
                .bind(params.campaign_id)
                .fetch_one(&self.db_pool)
                .await
                .unwrap_or(0);
        if (camp_used.max(0) as usize) >= per_camp_limit {
            return Err(StoreError::QuotaExceeded(format!(
                "Quota exceeded: campaign '{}' reached the limit of {per_camp_limit} sessions",
                params.campaign_id
            )));
        }

        let random_pw = format!("satya-aprv-{}", Uuid::new_v4());
        let password_hash = hash_secret_async(random_pw).await?;
        let now_us = Utc::now().timestamp_micros();
        let owner_role = match params.session_mode {
            SessionMode::Ttrpg => SessionRole::Gm,
            SessionMode::Meeting => SessionRole::Host,
        };
        let owner_part = owner.as_participant(owner_role, None);
        let clean_title = params.title.trim();
        let session_obj = ProtectedSession {
            session_id: sid.to_string(),
            password_hash,
            session_mode: params.session_mode,
            host_user_id: owner.user_id.clone(),
            owner_user_id: owner.user_id.clone(),
            campaign_id: Some(params.campaign_id.to_string()),
            title: if clean_title.is_empty() {
                None
            } else {
                Some(clean_title.to_string())
            },
            is_discoverable: true,
            allow_join_requests: true,
            roster: HashMap::new(),
            ai_gm_vault: None,
            active_map: None,
            gm_documents: Vec::new(),
            campaign_tag: params.campaign_slug.to_string(),
            gm_memories: Vec::new(),
            combat_tracker: CombatTrackerState::default(),
            created_at_us: now_us,
        };
        self.persist_session_metadata_to_db(&session_obj, params.enable_ai_gm)
            .await;
        self.persist_session_participant_to_db(sid, &owner_part)
            .await;
        Ok(())
    }

    /// Creates or reopens a password-protected, GM-owned session with optional parent campaign binding
    /// and anti-bot quota enforcement.
    pub async fn create_session_with_params(
        &self,
        user: &UserAccount,
        params: CreateSessionParams<'_>,
    ) -> Result<(String, Participant, Vec<Participant>), StoreError> {
        if !user.account_role.can_host_sessions() {
            return Err(StoreError::Forbidden(format!(
                "Account role '{}' cannot host campaigns or sessions; GM or Admin privilege is required",
                user.account_role.as_db_str()
            )));
        }

        let sid = validate_session_slug(params.session_id).map_err(StoreError::Validation)?;
        if params.session_password.is_empty() {
            return Err(StoreError::Validation(
                "session_password cannot be empty".to_string(),
            ));
        }
        validate_password_upper_bound(params.session_password).map_err(StoreError::Validation)?;
        let clean_display_override = match params
            .display_name_override
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(d) => Some(validate_display_name(d).map_err(StoreError::Validation)?),
            None => None,
        };
        let clean_title = match params
            .title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(t) => Some(validate_title("Session title", t, 128).map_err(StoreError::Validation)?),
            None => None,
        };
        let sid = sid.as_str();

        match params.session_mode {
            SessionMode::Ttrpg => {
                if !matches!(
                    params.role,
                    SessionRole::Gm
                        | SessionRole::SoloGm
                        | SessionRole::Player
                        | SessionRole::Observer
                ) {
                    return Err(StoreError::Validation(
                        "TTRPG session creator must be GM, SOLO_GM, or PLAYER/OBSERVER with AI GM enabled"
                            .to_string(),
                    ));
                }
                if matches!(params.role, SessionRole::SoloGm | SessionRole::Observer)
                    && !params.enable_ai_gm
                {
                    return Err(StoreError::Validation(
                        "SOLO_GM and OBSERVER TTRPG session creators require AI GM enabled"
                            .to_string(),
                    ));
                }
            }
            SessionMode::Meeting => {
                if params.role != SessionRole::Host {
                    return Err(StoreError::Validation(
                        "Meeting creator must have the HOST role".to_string(),
                    ));
                }
            }
        }

        let live_meta = {
            let guard = self.sessions.read().await;
            guard.get(sid).map(|s| {
                let has_active_participants = s.roster.values().any(|p| {
                    p.participant_kind == ParticipantKind::Human
                        || (p.participant_kind == ParticipantKind::AiAgent
                            && p.role == SessionRole::Player)
                });
                (
                    s.host_user_id.clone(),
                    s.password_hash.clone(),
                    s.active_map.clone(),
                    s.created_at_us,
                    has_active_participants,
                )
            })
        };
        if let Some((_, _, _, _, true)) = live_meta {
            return Err(StoreError::Conflict(format!(
                "Session '{sid}' is already live; use /api/sessions/join or /api/sessions/resume"
            )));
        }

        let db_meta = self.load_saved_session_meta_from_db(sid).await;
        let existing_meta = db_meta.or_else(|| live_meta.map(|(h, pw, am, cr, _)| (h, pw, am, cr)));

        let clean_campaign_id = params
            .campaign_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);

        let campaign_slug = if let Some(ref cid) = clean_campaign_id {
            let row = sqlx::query(
                "SELECT owner_user_id, slug, is_archived FROM campaigns WHERE campaign_id = ?1",
            )
            .bind(cid)
            .fetch_optional(&self.db_pool)
            .await?;
            let Some(row) = row else {
                return Err(StoreError::NotFound(format!(
                    "Campaign '{cid}' does not exist"
                )));
            };
            let camp_owner: String = row.try_get("owner_user_id")?;
            let slug: String = row.try_get("slug")?;
            let is_archived: i64 = row.try_get("is_archived").unwrap_or(0);
            if camp_owner != user.user_id && user.account_role != AccountRole::Admin {
                return Err(StoreError::Forbidden(format!(
                    "Campaign '{cid}' is owned by another GM"
                )));
            }
            if is_archived != 0 {
                return Err(StoreError::Conflict(format!(
                    "Cannot create a new session in archived campaign '{cid}'"
                )));
            }
            Some(slug)
        } else {
            None
        };

        let is_new_session = existing_meta.is_none();
        if is_new_session {
            let limits = self.effective_limits_for_user(user);
            let total_limit = limits.sessions_limit;
            let total_used: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM saved_sessions WHERE COALESCE(NULLIF(owner_user_id, ''), host_user_id) = ?1",
            )
            .bind(&user.user_id)
            .fetch_one(&self.db_pool)
            .await
            .unwrap_or(0);
            if (total_used.max(0) as usize) >= total_limit {
                return Err(StoreError::QuotaExceeded(format!(
                    "Quota exceeded: maximum {total_limit} sessions per GM reached (delete old sessions to reclaim quota)"
                )));
            }
            if let Some(ref cid) = clean_campaign_id {
                let per_camp_limit = limits.sessions_per_campaign_limit;
                let camp_used: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM saved_sessions WHERE campaign_id = ?1",
                )
                .bind(cid)
                .fetch_one(&self.db_pool)
                .await
                .unwrap_or(0);
                if (camp_used.max(0) as usize) >= per_camp_limit {
                    return Err(StoreError::QuotaExceeded(format!(
                        "Quota exceeded: campaign '{cid}' reached the limit of {per_camp_limit} sessions"
                    )));
                }
            }
        }

        let (password_hash, saved_active_map, created_at_us) = if let Some((
            saved_host,
            saved_pw_hash,
            saved_map,
            saved_created_at,
        )) = existing_meta
        {
            let password_ok =
                verify_secret_async(params.session_password.to_string(), saved_pw_hash.clone())
                    .await;
            let saved_role = self.load_saved_participant_role(sid, &user.user_id).await;
            let role_ok = !params.role.is_human_gm_or_co_gm()
                || saved_role.is_some_and(SessionRole::is_human_gm_or_co_gm)
                || (params.role == SessionRole::SoloGm && params.enable_ai_gm);
            if saved_host != user.user_id || !password_ok || !role_ok {
                return Err(StoreError::Conflict(format!(
                    "Session '{sid}' already exists; use /api/sessions/join or /api/sessions/resume"
                )));
            }
            (saved_pw_hash, saved_map, saved_created_at)
        } else {
            (
                hash_secret_async(params.session_password.to_string()).await?,
                None,
                Utc::now().timestamp_micros(),
            )
        };

        let mut self_participant =
            user.as_participant(params.role, clean_display_override.as_deref());
        if let Some(bound_cid) = self
            .load_saved_participant_character_id(sid, &user.user_id)
            .await
        {
            self_participant.character_id = Some(bound_cid);
        }

        let mut roster = HashMap::new();
        roster.insert(self_participant.user_id.clone(), self_participant.clone());

        if params.session_mode == SessionMode::Ttrpg && params.enable_ai_gm {
            let ai_gm = Participant::ai_gm(sid, "satya-gm-v1", "harsh-reality-arbiter");
            roster.insert(ai_gm.user_id.clone(), ai_gm);
        }

        let roster_vec: Vec<Participant> = roster.values().cloned().collect();
        let effective_campaign_tag = campaign_slug.unwrap_or_else(|| sid.to_string());
        let mut persisted_docs = self
            .load_persistent_gm_docs_from_db(sid, Some(&user.user_id))
            .await;
        if !effective_campaign_tag.eq_ignore_ascii_case(sid) {
            for doc in self
                .load_persistent_gm_docs_from_db(&effective_campaign_tag, Some(&user.user_id))
                .await
            {
                if !persisted_docs.iter().any(|d| d.doc_id == doc.doc_id) {
                    persisted_docs.push(doc);
                }
            }
        }
        let mut persisted_memories = self
            .load_persistent_gm_memories_from_db(sid, Some(&user.user_id))
            .await;
        if !effective_campaign_tag.eq_ignore_ascii_case(sid) {
            for mem in self
                .load_persistent_gm_memories_from_db(&effective_campaign_tag, Some(&user.user_id))
                .await
            {
                if !persisted_memories
                    .iter()
                    .any(|m| m.memory_id == mem.memory_id)
                {
                    persisted_memories.push(mem);
                }
            }
        }
        let combat_tracker = self.load_or_init_combat_tracker(sid, &roster_vec).await;

        let session_obj = ProtectedSession {
            session_id: sid.to_string(),
            password_hash,
            session_mode: params.session_mode,
            host_user_id: user.user_id.clone(),
            owner_user_id: user.user_id.clone(),
            campaign_id: clean_campaign_id,
            title: clean_title,
            is_discoverable: params.is_discoverable,
            allow_join_requests: params.allow_join_requests,
            roster,
            ai_gm_vault: None,
            active_map: saved_active_map,
            gm_documents: persisted_docs,
            campaign_tag: effective_campaign_tag,
            gm_memories: persisted_memories,
            combat_tracker,
            created_at_us,
        };

        self.persist_session_metadata_to_db(&session_obj, params.enable_ai_gm)
            .await;
        self.persist_session_participant_to_db(sid, &self_participant)
            .await;

        self.sessions
            .write()
            .await
            .insert(sid.to_string(), session_obj);

        let join_token = self
            .mint_join_token(sid, params.session_mode, self_participant.clone())
            .await;

        Ok((join_token, self_participant, roster_vec))
    }

    /// Verifies `session_id` + `session_password` and adds the authenticated user as a `Participant`.
    pub async fn join_session(
        &self,
        user: &UserAccount,
        session_id: &str,
        session_password: &str,
        role: SessionRole,
        display_name_override: Option<String>,
    ) -> Result<(String, SessionMode, Participant, Vec<Participant>), StoreError> {
        let (join_token, mode, part, roster, _) = self
            .join_session_with_approval(
                user,
                session_id,
                session_password,
                None,
                role,
                display_name_override,
            )
            .await?;
        Ok((join_token, mode, part, roster))
    }

    /// Verifies `session_id` via either a user-bound `approval_token` OR `session_password`,
    /// returning `(join_token, session_mode, self_participant, roster, consumed_request_id)`.
    pub async fn join_session_with_approval(
        &self,
        user: &UserAccount,
        session_id: &str,
        session_password: &str,
        approval_token: Option<&str>,
        role: SessionRole,
        display_name_override: Option<String>,
    ) -> Result<
        (
            String,
            SessionMode,
            Participant,
            Vec<Participant>,
            Option<String>,
        ),
        StoreError,
    > {
        if role == SessionRole::AiGm {
            return Err(StoreError::Forbidden(
                "Human participants cannot join with the AI_GM role".to_string(),
            ));
        }
        validate_password_upper_bound(session_password).map_err(StoreError::Validation)?;
        let clean_display_override = match display_name_override
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(d) => Some(validate_display_name(d).map_err(StoreError::Validation)?),
            None => None,
        };
        let sid = session_id.trim();
        if !self.sessions.read().await.contains_key(sid) {
            let _ = self.rehydrate_session_from_db(sid).await;
        }
        let saved_cid = self
            .load_saved_participant_character_id(sid, &user.user_id)
            .await;
        let saved_role = self.load_saved_participant_role(sid, &user.user_id).await;

        let clean_approval = approval_token.map(str::trim).filter(|s| !s.is_empty());
        let mut consumed_request_id: Option<String> = None;

        if let Some(tok) = clean_approval {
            if matches!(
                role,
                SessionRole::Gm | SessionRole::Host | SessionRole::SoloGm | SessionRole::AiGm
            ) {
                return Err(StoreError::Forbidden(
                    "Approval tokens cannot grant privileged GM/HOST/SOLO_GM roles".to_string(),
                ));
            }
            let now_us = Utc::now().timestamp_micros();
            let row = sqlx::query(
                r#"
                SELECT request_id, requested_role, status, expires_at_us
                FROM session_join_requests
                WHERE approval_token = ?1 AND session_id = ?2 AND requester_user_id = ?3
                "#,
            )
            .bind(tok)
            .bind(sid)
            .bind(&user.user_id)
            .fetch_optional(&self.db_pool)
            .await?;

            let Some(row) = row else {
                return Err(StoreError::Forbidden(format!(
                    "Invalid or unauthorized approval token for session '{sid}'"
                )));
            };
            let req_id: String = row.try_get("request_id")?;
            let status: String = row.try_get("status")?;
            let expires_at_us: i64 = row.try_get("expires_at_us")?;
            let approved_role_str: String = row.try_get("requested_role")?;
            let approved_role = SessionRole::from_code_str_or_default(&approved_role_str);

            if status != "APPROVED" {
                return Err(StoreError::Forbidden(format!(
                    "Approval token has already been {status}"
                )));
            }
            if expires_at_us <= now_us {
                let _ = sqlx::query(
                    "UPDATE session_join_requests SET status = 'EXPIRED', updated_at_us = ?1 WHERE request_id = ?2",
                )
                .bind(now_us)
                .bind(&req_id)
                .execute(&self.db_pool)
                .await;
                return Err(StoreError::Forbidden(
                    "Approval token has expired; please submit a new join request".to_string(),
                ));
            }
            if role != approved_role && role != SessionRole::Observer {
                return Err(StoreError::Forbidden(format!(
                    "Approval token is scoped to role {:?}, not {:?}",
                    approved_role, role
                )));
            }

            let update_res = sqlx::query(
                r#"
                UPDATE session_join_requests
                SET status = 'CONSUMED', updated_at_us = ?1
                WHERE request_id = ?2 AND status = 'APPROVED'
                "#,
            )
            .bind(now_us)
            .bind(&req_id)
            .execute(&self.db_pool)
            .await?;
            if update_res.rows_affected() != 1 {
                return Err(StoreError::Forbidden(
                    "Approval token was already consumed".to_string(),
                ));
            }
            consumed_request_id = Some(req_id);
        }

        let password_hash_opt = {
            let sessions = self.sessions.read().await;
            let session = sessions
                .get(sid)
                .ok_or_else(|| StoreError::NotFound(format!("Session '{sid}' does not exist")))?;
            let is_session_owner = session.host_user_id == user.user_id;
            if consumed_request_id.is_none() && !is_session_owner {
                Some(session.password_hash.clone())
            } else {
                None
            }
        };
        if let Some(pw_hash) = password_hash_opt
            && !verify_secret_async(session_password.to_string(), pw_hash).await
        {
            return Err(StoreError::Forbidden(format!(
                "Invalid session password for session '{sid}'"
            )));
        }

        let (mode, self_participant, roster_vec) = {
            let mut sessions = self.sessions.write().await;
            let session = sessions
                .get_mut(sid)
                .ok_or_else(|| StoreError::NotFound(format!("Session '{sid}' does not exist")))?;

            let has_other_solo_gm = session.roster.values().any(|p| {
                p.user_id != user.user_id
                    && p.participant_kind == ParticipantKind::Human
                    && p.role == SessionRole::SoloGm
            });
            if has_other_solo_gm && role != SessionRole::Observer {
                return Err(StoreError::Forbidden(
                    "Solo Co-GM sessions allow only one human player (plus AI GM, AI Players, and optional Observers)"
                        .to_string(),
                ));
            }

            if role == SessionRole::SoloGm {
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
                        "Cannot join as SOLO_GM unless you are the host of a solo AI GM session"
                            .to_string(),
                    ));
                }
            }

            if matches!(role, SessionRole::Gm | SessionRole::Host) {
                let existing_role = session
                    .roster
                    .get(&user.user_id)
                    .map(|p| p.role)
                    .or(saved_role);
                if session.host_user_id != user.user_id
                    || !matches!(existing_role, Some(SessionRole::Gm | SessionRole::Host))
                {
                    return Err(StoreError::Forbidden(
                        "Cannot join as GM/HOST without existing session GM/HOST authorization"
                            .to_string(),
                    ));
                }
            }

            let mut self_participant = user.as_participant(role, clean_display_override.as_deref());
            if let Some(cid) = saved_cid {
                self_participant.character_id = Some(cid);
            }

            session
                .roster
                .insert(self_participant.user_id.clone(), self_participant.clone());
            Self::sync_combatant_into_tracker(&mut session.combat_tracker, &self_participant);
            let roster_vec: Vec<Participant> = session.roster.values().cloned().collect();
            let mode = session.session_mode;
            (mode, self_participant, roster_vec)
        };

        self.persist_session_participant_to_db(sid, &self_participant)
            .await;

        let join_token = self
            .mint_join_token(sid, mode, self_participant.clone())
            .await;

        Ok((
            join_token,
            mode,
            self_participant,
            roster_vec,
            consumed_request_id,
        ))
    }

    /// Verifies a live WebSocket `join_token`, returning its claims if unexpired.
    pub async fn verify_join_token(&self, join_token: &str) -> Option<JoinTokenClaims> {
        let now_us = Utc::now().timestamp_micros();
        let guard = self.join_tokens.read().await;
        guard
            .get(join_token)
            .filter(|claims| claims.expires_at_us > now_us)
            .cloned()
    }

    /// Returns the live participant roster snapshot for `session_id`.
    pub async fn get_session_roster(&self, session_id: &str) -> Vec<Participant> {
        let guard = self.sessions.read().await;
        guard
            .get(session_id.trim())
            .map(|s| s.roster.values().cloned().collect())
            .unwrap_or_default()
    }

    /// Returns `true` when `user_id` is the recorded creator/owner host of `session_id`.
    pub async fn is_session_host(&self, session_id: &str, user_id: &str) -> bool {
        let sid = session_id.trim();
        if let Some(s) = self.sessions.read().await.get(sid) {
            return s.host_user_id == user_id || s.owner_user_id == user_id;
        }
        self.load_saved_session_meta_from_db(sid)
            .await
            .is_some_and(|(host_uid, _, _, _)| host_uid == user_id)
    }

    /// Configures or updates the live session's ephemeral BYOK AI GM provider settings and
    /// updates the `Participant::ai_gm` entry in the session roster (without exposing `api_key`).
    pub async fn configure_session_ai_gm(
        &self,
        session_id: &str,
        sponsor_user_id: &str,
        cfg: AiGmProviderConfig,
    ) -> Result<(Participant, Vec<Participant>), StoreError> {
        let sid = session_id.trim();
        let mut sessions = self.sessions.write().await;
        let session = sessions
            .get_mut(sid)
            .ok_or_else(|| StoreError::NotFound(format!("Session '{sid}' does not exist")))?;

        if session.session_mode != SessionMode::Ttrpg {
            return Err(StoreError::Validation(
                "AI GM configuration is only supported for TTRPG sessions".to_string(),
            ));
        }

        let clean_provider = cfg.provider;
        let clean_model = if cfg.model_id.trim().is_empty() {
            "gemma4:12b".to_string()
        } else {
            cfg.model_id.trim().to_string()
        };
        let clean_persona = if cfg.persona_id.trim().is_empty() {
            "harsh-reality-arbiter".to_string()
        } else {
            cfg.persona_id.trim().to_string()
        };
        let composite_model_id =
            Self::format_composite_model_id(clean_provider.code(), &clean_model);

        let new_api_key = if let Some(explicit_key) = cfg
            .api_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let safe_key = validate_api_key_header_safe(explicit_key).map_err(StoreError::Validation)?;
            Some(zeroize::Zeroizing::new(safe_key))
        } else if cfg.clear_api_key {
            None
        } else {
            session
                .ai_gm_vault
                .as_ref()
                .filter(|v| v.provider == clean_provider)
                .and_then(|v| v.api_key.clone())
        };

        session.ai_gm_vault = Some(SessionAiGmVault {
            sponsor_user_id: sponsor_user_id.to_string(),
            provider: clean_provider,
            model_id: clean_model,
            vision_model_id: cfg.vision_model_id.filter(|s| !s.trim().is_empty()),
            temperature: cfg.temperature,
            persona_id: clean_persona.clone(),
            base_url: cfg.base_url.filter(|s| !s.trim().is_empty()),
            api_key: new_api_key,
        });

        let ai_uid = format!("ai-gm-{sid}");
        let mut ai_participant = Participant::ai_gm(sid, &composite_model_id, &clean_persona);
        if let Some(info) = ai_participant.ai_agent_info.as_mut() {
            info.temperature = cfg.temperature;
        }
        session.roster.insert(ai_uid, ai_participant.clone());
        let roster_vec: Vec<Participant> = session.roster.values().cloned().collect();
        let vault_snap = session.ai_gm_vault.clone();
        drop(sessions);

        if let Some(v) = vault_snap.as_ref() {
            self.persist_session_ai_gm_meta_to_db(sid, v).await;
        }

        Ok((ai_participant, roster_vec))
    }

    /// Retrieves the authoritative [`GmContextResponse`] and in-memory [`SessionAiGmVault`] for `session_id`.
    pub async fn get_session_gm_context(
        &self,
        session_id: &str,
    ) -> Option<(GmContextResponse, Option<SessionAiGmVault>)> {
        let sid = session_id.trim();
        let (
            session_id_val,
            session_mode,
            roster,
            active_map,
            gm_documents,
            gm_memories,
            combat_tracker,
            campaign_tag,
            vault,
        ) = {
            let guard = self.sessions.read().await;
            let session = guard.get(sid)?;
            (
                session.session_id.clone(),
                session.session_mode,
                session
                    .roster
                    .values()
                    .cloned()
                    .collect::<Vec<Participant>>(),
                session.active_map.clone(),
                session.gm_documents.clone(),
                session.gm_memories.clone(),
                session.combat_tracker.clone(),
                session.campaign_tag.clone(),
                session.ai_gm_vault.clone(),
            )
        };

        let pure_human_gm_uid = roster
            .iter()
            .find(|p| p.participant_kind == ParticipantKind::Human && p.role == SessionRole::Gm)
            .map(|p| p.user_id.clone());
        let solo_co_gm_uid = roster
            .iter()
            .find(|p| p.participant_kind == ParticipantKind::Human && p.role == SessionRole::SoloGm)
            .map(|p| p.user_id.clone());
        let (operating_mode, human_gm_user_id) = if let Some(uid) = pure_human_gm_uid {
            (AiGmOperatingMode::CoPilot, Some(uid))
        } else if let Some(uid) = solo_co_gm_uid {
            (AiGmOperatingMode::SoloCoGm, Some(uid))
        } else {
            (AiGmOperatingMode::Autonomous, None)
        };
        let ai_gm_participant = roster.iter().find(|p| p.role == SessionRole::AiGm).cloned();
        let session_characters: Vec<CharacterSheetRecord> =
            self.load_session_characters_from_db(sid, &roster).await;

        let ctx = GmContextResponse {
            session_id: session_id_val,
            session_mode,
            operating_mode,
            ai_gm_participant,
            human_gm_user_id,
            roster,
            active_map,
            gm_documents,
            gm_memories,
            combat_tracker: Some(combat_tracker),
            session_characters,
            campaign_tag: Some(campaign_tag),
        };

        Some((ctx, vault))
    }

    /// Appends a sanitized `GM_ONLY` [`GmDocumentRecord`] to `session_id` and returns both the stored
    /// record and authorized recipient `user_id`s (strictly the session's Human GM/Host and uploader).
    pub async fn add_session_gm_document(
        &self,
        session_id: &str,
        uploader_user_id: &str,
        mut doc: GmDocumentRecord,
    ) -> Result<(GmDocumentRecord, Participant, Vec<String>), StoreError> {
        let sid = session_id.trim();
        let mut guard = self.sessions.write().await;
        let session = guard
            .get_mut(sid)
            .ok_or_else(|| StoreError::NotFound(format!("Session '{sid}' does not exist")))?;

        let uploader = session.roster.get(uploader_user_id).cloned().ok_or_else(|| {
            StoreError::Forbidden(format!("Caller is not an active participant in '{sid}'"))
        })?;

        let can_set_campaign_tag = uploader.role.is_gm_or_co_gm();
        doc.uploader_user_id = uploader.user_id.clone();
        doc.uploader_display_name = uploader.display_name.clone();
        if !can_set_campaign_tag
            || doc
                .campaign_tag
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .is_empty()
        {
            doc.campaign_tag = Some(session.campaign_tag.clone());
        }
        if let Some(existing) = session
            .gm_documents
            .iter_mut()
            .find(|d| d.doc_id == doc.doc_id)
        {
            *existing = doc.clone();
        } else {
            session.gm_documents.push(doc.clone());
        }

        let mut delivery_ids: Vec<String> = session
            .roster
            .values()
            .filter(|p| {
                p.participant_kind == ParticipantKind::Human
                    && (p.role.is_human_gm_or_co_gm() || p.user_id == uploader.user_id)
            })
            .map(|p| p.user_id.clone())
            .collect();
        delivery_ids.sort();
        delivery_ids.dedup();
        drop(guard);

        if doc.is_persistent {
            let _ = self.persist_gm_doc_to_db(&doc).await;
        }

        Ok((doc, uploader, delivery_ids))
    }

    /// Lists `GM_ONLY` documents in `session_id` visible to `caller_user_id`.
    pub async fn list_session_gm_documents_for_user(
        &self,
        session_id: &str,
        caller_user_id: &str,
    ) -> Result<Vec<GmDocumentRecord>, StoreError> {
        let sid = session_id.trim();
        let guard = self.sessions.read().await;
        let session = guard
            .get(sid)
            .ok_or_else(|| StoreError::NotFound(format!("Session '{sid}' does not exist")))?;

        let caller = session.roster.get(caller_user_id).ok_or_else(|| {
            StoreError::Forbidden(format!("Caller is not an active participant in '{sid}'"))
        })?;

        if caller.role.is_human_gm_or_co_gm() {
            Ok(session.gm_documents.clone())
        } else {
            Ok(session
                .gm_documents
                .iter()
                .filter(|d| d.uploader_user_id == caller_user_id)
                .cloned()
                .collect())
        }
    }

    /// Updates the active tactical map stored in `session_id` and persists it to SQLite.
    pub async fn set_session_active_map(
        &self,
        session_id: &str,
        map: GmMapUpdateRequest,
    ) -> Result<(), StoreError> {
        let sid = session_id.trim();
        {
            let mut guard = self.sessions.write().await;
            let session = guard
                .get_mut(sid)
                .ok_or_else(|| StoreError::NotFound(format!("Session '{sid}' does not exist")))?;
            session.active_map = Some(map.clone());
        }
        self.persist_session_active_map_to_db(sid, &map).await;
        Ok(())
    }

    /// Removes a user from a session's active roster and invalidates their join token(s).
    pub async fn leave_session(
        &self,
        session_id: &str,
        user_id: &str,
    ) -> Option<SessionDisconnectSummary> {
        self.leave_session_with_options(session_id, user_id, true, None)
            .await
    }

    /// Removes `user_id` from `session_id` with control over explicit leaves vs. transient WS drops.
    pub async fn leave_session_with_options(
        &self,
        session_id: &str,
        user_id: &str,
        explicit_leave: bool,
        closing_join_token: Option<&str>,
    ) -> Option<SessionDisconnectSummary> {
        let sid = session_id.trim();
        let summary = {
            let mut sessions = self.sessions.write().await;
            let session = sessions.get_mut(sid)?;
            let departed_participant = session.roster.remove(user_id)?;
            let remaining_roster: Vec<Participant> = session.roster.values().cloned().collect();
            let remaining_human_count = remaining_roster
                .iter()
                .filter(|p| p.participant_kind == ParticipantKind::Human)
                .count();
            let has_active_ai_players = remaining_roster.iter().any(|p| {
                p.participant_kind == ParticipantKind::AiAgent && p.role == SessionRole::Player
            });

            let defer_byok_scrub = !explicit_leave && has_active_ai_players;
            if !defer_byok_scrub
                && let Some(vault) = session.ai_gm_vault.as_mut()
                && vault.sponsor_user_id == user_id
            {
                vault.api_key = None;
            }
            if remaining_human_count == 0 && !has_active_ai_players {
                session.ai_gm_vault = None;
                session.gm_documents.retain(|d| d.is_persistent);
                session.gm_memories.retain(|m| m.is_persistent);
            }

            SessionDisconnectSummary {
                session_id: sid.to_string(),
                session_mode: session.session_mode,
                departed_participant,
                remaining_roster,
                remaining_human_count,
                has_active_ai_players,
            }
        };

        let mut jtok_guard = self.join_tokens.write().await;
        if explicit_leave {
            jtok_guard.retain(|_, claims| {
                !(claims.session_id == sid && claims.participant.user_id == user_id)
            });
        } else if let Some(tok) = closing_join_token {
            jtok_guard.remove(tok);
        }

        Some(summary)
    }

    /// Scrubs a departed sponsor's BYOK key if they have not rejoined `session_id`.
    pub async fn scrub_sponsor_byok_key_if_absent(&self, session_id: &str, sponsor_user_id: &str) {
        let mut sessions = self.sessions.write().await;
        let Some(session) = sessions.get_mut(session_id.trim()) else {
            return;
        };
        if session.roster.contains_key(sponsor_user_id) {
            return;
        }
        if let Some(vault) = session.ai_gm_vault.as_mut()
            && vault.sponsor_user_id == sponsor_user_id
        {
            vault.api_key = None;
        }
    }

    /// Revokes an authentication token and disconnects the user from active sessions.
    pub async fn logout_user(
        &self,
        token: &str,
    ) -> Option<(UserAccount, Vec<SessionDisconnectSummary>)> {
        let token_hash = crate::crypto::hash_auth_token(token);
        let entry = self.auth_tokens.write().await.remove(&token_hash)?;
        let account = entry.account;
        let _ = sqlx::query("DELETE FROM auth_tokens WHERE token = ?1")
            .bind(&token_hash)
            .execute(&self.db_pool)
            .await;
        self.join_tokens
            .write()
            .await
            .retain(|_, claims| claims.participant.user_id != account.user_id);
        if let Some(g) = self.google_links.write().await.get_mut(&account.user_id) {
            g.1 = None;
        }

        let session_ids: Vec<String> = {
            let sessions = self.sessions.read().await;
            sessions
                .values()
                .filter(|s| s.roster.contains_key(&account.user_id))
                .map(|s| s.session_id.clone())
                .collect()
        };
        let mut disconnected = Vec::new();
        for sid in session_ids {
            if let Some(summary) = self.leave_session(&sid, &account.user_id).await {
                disconnected.push(summary);
            }
        }
        Some((account, disconnected))
    }

    /// Revokes all active bearer/join tokens and Google tokens belonging to `user_id`.
    pub async fn revoke_all_user_tokens(&self, user_id: &str) -> Vec<SessionDisconnectSummary> {
        self.auth_tokens
            .write()
            .await
            .retain(|_, entry| entry.account.user_id != user_id);
        let _ = sqlx::query("DELETE FROM auth_tokens WHERE user_id = ?1")
            .bind(user_id)
            .execute(&self.db_pool)
            .await;
        self.join_tokens
            .write()
            .await
            .retain(|_, claims| claims.participant.user_id != user_id);
        if let Some(entry) = self.google_links.write().await.get_mut(user_id) {
            entry.1 = None;
        }

        let session_ids: Vec<String> = {
            let sessions = self.sessions.read().await;
            sessions
                .values()
                .filter(|s| s.roster.contains_key(user_id))
                .map(|s| s.session_id.clone())
                .collect()
        };
        let mut disconnected = Vec::new();
        for sid in session_ids {
            if let Some(summary) = self.leave_session(&sid, user_id).await {
                disconnected.push(summary);
            }
        }
        disconnected
    }

    /// Removes expired `auth_tokens`, `join_tokens`, `password_reset_tokens`, and email logs.
    pub async fn prune_expired_tokens(&self) {
        let now_us = Utc::now().timestamp_micros();
        self.auth_tokens
            .write()
            .await
            .retain(|_, entry| entry.expires_at_us > now_us);
        let _ =
            sqlx::query("DELETE FROM auth_tokens WHERE expires_at_us > 0 AND expires_at_us <= ?1")
                .bind(now_us)
                .execute(&self.db_pool)
                .await;
        self.join_tokens
            .write()
            .await
            .retain(|_, claims| claims.expires_at_us > now_us);
        let _ = sqlx::query(
            "DELETE FROM password_reset_tokens WHERE expires_at_us <= ?1 OR used_at_us IS NOT NULL",
        )
        .bind(now_us)
        .execute(&self.db_pool)
        .await;
        let email_cutoff_us = now_us.saturating_sub(
            (self.quotas.recovery_email_window_mins.max(1) as i64).saturating_mul(60_000_000),
        );
        let _ = sqlx::query("DELETE FROM recovery_email_attempts WHERE created_at_us <= ?1")
            .bind(email_cutoff_us)
            .execute(&self.db_pool)
            .await;
    }

    /// Drains all active sessions for graceful shutdown lifecycle logging.
    pub async fn drain_active_sessions(&self) -> Vec<ProtectedSession> {
        let mut sessions = self.sessions.write().await;
        self.join_tokens.write().await.clear();
        sessions.drain().map(|(_, s)| s).collect()
    }

    /// Binds `character_id` (and optionally updates `display_name`) on the caller's [`Participant`]
    /// record in `session_id`.
    pub async fn bind_character_to_session(
        &self,
        session_id: &str,
        user_id: &str,
        character_id: &str,
        character_name: &str,
    ) -> Result<(Participant, Vec<Participant>), StoreError> {
        let sid = session_id.trim();
        let updated = {
            let mut guard = self.sessions.write().await;
            let session = guard
                .get_mut(sid)
                .ok_or_else(|| StoreError::NotFound(format!("Session '{sid}' does not exist")))?;
            let part = session.roster.get_mut(user_id).ok_or_else(|| {
                StoreError::Forbidden(format!("Caller is not an active participant in '{sid}'"))
            })?;
            if part.role == SessionRole::Observer {
                return Err(StoreError::Forbidden(
                    "Observers cannot bind character sheets to a session".to_string(),
                ));
            }
            part.character_id = Some(character_id.to_string());
            if !character_name.trim().is_empty() {
                part.display_name = character_name.trim().to_string();
            }
            let updated_part = part.clone();
            let roster_vec: Vec<Participant> = session.roster.values().cloned().collect();
            (updated_part, roster_vec)
        };

        let mut join_guard = self.join_tokens.write().await;
        for claims in join_guard.values_mut() {
            if claims.session_id == sid && claims.participant.user_id == user_id {
                claims.participant = updated.0.clone();
            }
        }
        drop(join_guard);

        self.persist_session_participant_to_db(sid, &updated.0)
            .await;

        Ok(updated)
    }
}
