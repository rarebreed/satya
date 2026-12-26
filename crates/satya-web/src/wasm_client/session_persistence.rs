//! Browser `sessionStorage` tab-scoped session persistence, automatic same-tab session resume on refresh,
//! visibility-filtered chat & mechanics history replay, portable `.satyasession` export/import,
//! and Markdown (`.md`) / JSON (`.json`) chat transcript export.

use crate::wasm_client::auth_session::{apply_auth_success, enter_session, perform_login};
use crate::wasm_client::character_sheet::render_character_sheet;
use crate::wasm_client::chat_and_ttrpg::{
    append_system_notice, render_chat_event, render_mechanics_event_bubble_only,
};
use crate::wasm_client::dom::{
    fetch_json, fetch_text, get_element, input_value, local_storage_remove, prompt_save_bytes,
    read_first_file_bytes, select_value, session_storage_get, session_storage_remove, set_feedback,
    set_html, set_input_value, set_text,
};
use crate::wasm_client::gm_docs::{satya_refresh_gm_documents, satya_refresh_gm_memories};
use crate::wasm_client::notebook::{render_combat_tracker, render_map_updated};
use crate::wasm_client::npcs::satya_refresh_npcs_tab;
use crate::wasm_client::options::parse_session_role;
use crate::wasm_client::state::{
    SECONDS_PER_TICK, SessionSelectionKey, with_state, with_state_mut,
};
use satya_schema::{
    AuthSuccessResponse, ChatMessageEvent, ImportSessionSnapshotRequest, ResumeSessionRequest,
    SavedSessionsListResponse, SessionEnterResponse, SessionHistorySnapshot, SessionRole,
    SessionSnapshotBundle, SessionTranscriptResponse, TtrpgMechanicsEvent,
};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;

/// Legacy `localStorage` key scrubbed on startup so raw bearer tokens are never persisted in Web Storage.
pub const AUTH_TOKEN_STORAGE_KEY: &str = "satya.auth.token";

/// `sessionStorage` marker indicating the current browser tab explicitly authenticated
/// (prevents new tabs or newly opened browser windows from silently auto-logging in).
pub const TAB_AUTH_ACTIVE_STORAGE_KEY: &str = "satya.auth.tab_active";

/// `sessionStorage` key storing the active session reference for automatic same-tab reconnect on refresh.
pub const ACTIVE_SESSION_STORAGE_KEY: &str = "satya.session.active";

/// Lightweight reference to the user's active session persisted in tab-scoped `sessionStorage`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedActiveSessionRef {
    /// Active session room identifier.
    pub session_id: String,
    /// Last issued WebSocket join token for this session.
    #[serde(default)]
    pub join_token: Option<String>,
    /// Last active role in the session.
    #[serde(default)]
    pub role: Option<SessionRole>,
}

/// Interleaved chronological item in a replayed [`SessionHistorySnapshot`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HistoryReplayItem<'a> {
    /// Persisted chat message (`ChatMessageEvent`).
    Chat(&'a ChatMessageEvent),
    /// Persisted TTRPG task/mechanics roll (`TtrpgMechanicsEvent`).
    Mechanics(&'a TtrpgMechanicsEvent),
}

impl<'a> HistoryReplayItem<'a> {
    /// Monotonic session event `sequence_num` used for deterministic replay ordering.
    #[must_use]
    pub fn sequence_num(&self) -> i64 {
        match self {
            Self::Chat(ev) => ev.metadata.sequence_num,
            Self::Mechanics(ev) => ev.metadata.sequence_num,
        }
    }
}

/// Merges a snapshot's `chat_events` and `mechanics_events` into a single vector sorted by
/// ascending `metadata.sequence_num`.
#[must_use]
pub fn merge_history_events_by_sequence(
    history: &SessionHistorySnapshot,
) -> Vec<HistoryReplayItem<'_>> {
    let mut merged: Vec<HistoryReplayItem<'_>> =
        Vec::with_capacity(history.chat_events.len() + history.mechanics_events.len());
    for ev in &history.chat_events {
        merged.push(HistoryReplayItem::Chat(ev));
    }
    for ev in &history.mechanics_events {
        merged.push(HistoryReplayItem::Mechanics(ev));
    }
    merged.sort_by_key(HistoryReplayItem::sequence_num);
    merged
}

/// Returns `true` only when the current tab carries the explicit `"1"` authentication marker.
#[must_use]
pub fn should_restore_tab_auth(tab_active_marker: Option<&str>) -> bool {
    tab_active_marker == Some("1")
}

/// Restores an already-authenticated tab's `HttpOnly` cookie session and active room metadata
/// when the Wasm client boots after a same-tab refresh.
///
/// Fresh tabs or reopened browser windows lack `TAB_AUTH_ACTIVE_STORAGE_KEY` in `sessionStorage`
/// and therefore land on the `#auth-card` login gate without auto-logging in.
pub(crate) fn restore_saved_auth_and_session() {
    local_storage_remove(AUTH_TOKEN_STORAGE_KEY);
    local_storage_remove(ACTIVE_SESSION_STORAGE_KEY);

    if !should_restore_tab_auth(session_storage_get(TAB_AUTH_ACTIVE_STORAGE_KEY).as_deref()) {
        session_storage_remove(TAB_AUTH_ACTIVE_STORAGE_KEY);
        session_storage_remove(ACTIVE_SESSION_STORAGE_KEY);
        return;
    }

    spawn_local(async move {
        let Ok(auth_data) =
            fetch_json::<(), AuthSuccessResponse>("GET", "/api/auth/me", None, None).await
        else {
            session_storage_remove(TAB_AUTH_ACTIVE_STORAGE_KEY);
            session_storage_remove(ACTIVE_SESSION_STORAGE_KEY);
            return;
        };

        apply_auth_success(auth_data);

        let Some(active_raw) = session_storage_get(ACTIVE_SESSION_STORAGE_KEY) else {
            return;
        };
        let Ok(active_ref) = serde_json::from_str::<PersistedActiveSessionRef>(&active_raw) else {
            session_storage_remove(ACTIVE_SESSION_STORAGE_KEY);
            return;
        };
        if active_ref.session_id.trim().is_empty() {
            return;
        }

        let req = ResumeSessionRequest {
            session_id: active_ref.session_id.clone(),
            session_password: None,
            join_token: active_ref.join_token,
            role: active_ref.role,
            display_name: None,
        };
        match fetch_json::<_, SessionEnterResponse>(
            "POST",
            "/api/sessions/resume",
            None,
            Some(&req),
        )
        .await
        {
            Ok(enter_data) => {
                let sid = enter_data.session_id.clone();
                set_input_value("session-id-input", &sid);
                set_feedback(
                    "session-feedback",
                    &format!("Automatically resumed session '{sid}'"),
                    false,
                );
                enter_session(enter_data);
            }
            Err(_) => {
                session_storage_remove(ACTIVE_SESSION_STORAGE_KEY);
            }
        }
    });
}

/// Replays a [`SessionHistorySnapshot`] into `#chat-log`, the tactical map canvas, the combat tracker,
/// and the character sheet when entering or resuming a session.
pub(crate) fn replay_session_history_snapshot(history: Option<SessionHistorySnapshot>) {
    if let Some(hist) = history {
        set_html("chat-log", "");

        for item in merge_history_events_by_sequence(&hist) {
            match item {
                HistoryReplayItem::Chat(ev) => render_chat_event(ev),
                HistoryReplayItem::Mechanics(ev) => render_mechanics_event_bubble_only(ev),
            }
        }

        if let Some(map) = hist.active_map.as_ref() {
            render_map_updated(map);
        }
        if let Some(ct) = hist.combat_tracker {
            let tick = ct.tick;
            let round = ct.round.max(1);
            let combatants = ct.combatants;
            with_state_mut(|st| {
                st.combat_tick = tick;
                st.combat_round = round;
                st.combat_combatants = combatants;
            });
            let elapsed_sec = f64::from(tick) * SECONDS_PER_TICK;
            set_text(
                "combat-round-pill",
                &format!("Window {round} · Tick {tick} ({elapsed_sec:.2}s)"),
            );
            render_combat_tracker();
        }
        if let Some(sheet) = hist.bound_character.as_ref() {
            with_state_mut(|st| {
                st.character_sheet.apply_character_sheet_record(sheet);
                st.character_sheet.bound_session_id = st.session_id.clone();
                st.character_sheet.vault_panel_open = false;
                st.character_sheet.upsert_vault_record(sheet.clone());
            });
            render_character_sheet();
            crate::wasm_client::combat_tracker::sync_character_sheet_conditions_locally();
        } else {
            with_state_mut(|st| {
                let saved_vault = std::mem::take(&mut st.character_sheet.saved_vault_list);
                st.character_sheet =
                    crate::wasm_client::character_sheet::CharacterSheetState::empty();
                st.character_sheet.saved_vault_list = saved_vault;
            });
            render_character_sheet();
        }

        if !hist.chat_events.is_empty() || !hist.mechanics_events.is_empty() {
            append_system_notice(&format!(
                "Replayed saved session history: **{}** chat messages and **{}** task checks restored.",
                hist.chat_events.len(),
                hist.mechanics_events.len()
            ));
        }
    }

    satya_refresh_gm_documents();
    satya_refresh_gm_memories();
    satya_refresh_npcs_tab();
    crate::wasm_client::character_sheet_vault::refresh_character_vault(false);
}

/// Fetches the authenticated user's saved sessions from `GET /api/sessions/saved`,
/// stores them in client state, and refreshes the Campaign & Session lobby UI.
#[wasm_bindgen]
pub fn satya_refresh_saved_sessions() {
    spawn_local(async move {
        let Some(token) = with_state(|st| st.auth_token.clone()) else {
            return;
        };
        if let Ok(resp) = fetch_json::<(), SavedSessionsListResponse>(
            "GET",
            "/api/sessions/saved",
            Some(&token),
            None,
        )
        .await
        {
            with_state_mut(|st| st.saved_sessions = resp.sessions);
            crate::wasm_client::campaigns_directory::render_session_lobby_ui();
        }
    });
}

fn resolve_target_session_id() -> String {
    let from_state = with_state(|st| {
        st.session_id
            .clone()
            .or_else(|| match &st.lobby.selected_session_key {
                SessionSelectionKey::Existing(sid) => Some(sid.clone()),
                _ => None,
            })
    });
    from_state
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| input_value("session-id-input").trim().to_string())
}

/// Resumes a saved session by `session_id` (from the lobby UI) via `POST /api/sessions/resume`.
pub(crate) fn resume_session_by_id(session_id: String, role_override: Option<SessionRole>) {
    spawn_resume_saved_session(session_id, role_override);
}

/// Builds a [`ResumeSessionRequest`] for a saved/owned/joined session from the lobby,
/// omitting `#session-password-input` (which belongs to the hidden Create New Session form).
pub(crate) fn build_resume_saved_session_request(
    session_id: String,
    role_override: Option<SessionRole>,
    display_name: Option<String>,
) -> ResumeSessionRequest {
    ResumeSessionRequest {
        session_id,
        session_password: None,
        join_token: None,
        role: role_override,
        display_name,
    }
}

fn spawn_resume_saved_session(session_id: String, role_override: Option<SessionRole>) {
    spawn_local(async move {
        let has_token = with_state(|st| st.auth_token.is_some());
        if !has_token && !perform_login().await {
            return;
        }
        let Some(token) = with_state(|st| st.auth_token.clone()) else {
            return;
        };

        let session_id = session_id.trim().to_string();
        if session_id.is_empty() {
            set_feedback(
                "session-feedback",
                "Select a saved session to resume.",
                true,
            );
            return;
        }

        let display_raw = input_value("auth-display-name").trim().to_string();
        let display_name = if display_raw.is_empty() {
            None
        } else {
            Some(display_raw)
        };

        let req = build_resume_saved_session_request(session_id, role_override, display_name);

        match fetch_json::<_, SessionEnterResponse>(
            "POST",
            "/api/sessions/resume",
            Some(&token),
            Some(&req),
        )
        .await
        {
            Ok(data) => {
                let chat_count = data
                    .history
                    .as_ref()
                    .map(|h| h.chat_events.len())
                    .unwrap_or(0);
                let mech_count = data
                    .history
                    .as_ref()
                    .map(|h| h.mechanics_events.len())
                    .unwrap_or(0);
                set_feedback(
                    "session-feedback",
                    &format!(
                        "Resumed session '{}' ({chat_count} chat msgs, {mech_count} rolls restored)",
                        data.session_id
                    ),
                    false,
                );
                enter_session(data);
            }
            Err(err) => set_feedback("session-feedback", &err, true),
        }
    });
}

/// Exports the active or selected session as a portable `.satyasession` JSON bundle via `GET /api/sessions/:id/export`.
#[wasm_bindgen]
pub fn satya_export_session_snapshot() {
    spawn_local(async move {
        let Some(token) = with_state(|st| st.auth_token.clone()) else {
            set_feedback(
                "session-feedback",
                "Log in first to export a session.",
                true,
            );
            return;
        };
        let session_id = resolve_target_session_id();
        if session_id.is_empty() {
            set_feedback(
                "session-feedback",
                "Select or enter a Session ID to export.",
                true,
            );
            return;
        }

        let url = format!("/api/sessions/{session_id}/export");
        match fetch_json::<(), SessionSnapshotBundle>("GET", &url, Some(&token), None).await {
            Ok(bundle) => {
                if let Ok(pretty_bytes) = serde_json::to_vec_pretty(&bundle) {
                    let filename = format!("{session_id}.satyasession");
                    let _ = prompt_save_bytes(&filename, &pretty_bytes).await;
                    set_feedback(
                        "session-feedback",
                        &format!("Exported session snapshot '{filename}'"),
                        false,
                    );
                }
            }
            Err(err) => set_feedback("session-feedback", &err, true),
        }
    });
}

/// Imports a `.satyasession` JSON bundle from `#session-import-file-input` via `POST /api/sessions/import`.
#[wasm_bindgen]
pub fn satya_import_session_snapshot() {
    spawn_local(async move {
        let has_token = with_state(|st| st.auth_token.is_some());
        if !has_token && !perform_login().await {
            return;
        }
        let Some(token) = with_state(|st| st.auth_token.clone()) else {
            return;
        };

        let Some((file_name, _mime, bytes)) =
            read_first_file_bytes("session-import-file-input").await
        else {
            set_feedback(
                "session-feedback",
                "Select a `.satyasession` file first.",
                true,
            );
            return;
        };

        let Ok(bundle) = serde_json::from_slice::<SessionSnapshotBundle>(&bytes) else {
            set_feedback(
                "session-feedback",
                &format!("'{file_name}' is not a valid .satyasession JSON bundle."),
                true,
            );
            return;
        };

        let sid_input = input_value("session-id-input").trim().to_string();
        let session_id_override = if sid_input.is_empty() {
            None
        } else {
            Some(sid_input)
        };
        let pwd_raw = input_value("session-password-input");
        let session_password = if pwd_raw.trim().is_empty() {
            "satya-room-2026".to_string()
        } else {
            pwd_raw
        };
        let role = Some(parse_session_role(&select_value("session-role-select")));

        let req = ImportSessionSnapshotRequest {
            bundle,
            session_id_override,
            session_password,
            role,
        };

        match fetch_json::<_, SessionEnterResponse>(
            "POST",
            "/api/sessions/import",
            Some(&token),
            Some(&req),
        )
        .await
        {
            Ok(data) => {
                set_input_value("session-id-input", &data.session_id);
                set_feedback(
                    "session-feedback",
                    &format!(
                        "Imported & resumed session '{}' from '{file_name}'",
                        data.session_id
                    ),
                    false,
                );
                enter_session(data);
            }
            Err(err) => set_feedback("session-feedback", &err, true),
        }
    });
}

/// Exports the current session's chat & mechanics transcript in Markdown (`"md"`) or JSON (`"json"`).
#[wasm_bindgen]
pub fn satya_export_chat_transcript(format: String) {
    spawn_local(async move {
        let fmt = if format.trim().eq_ignore_ascii_case("md")
            || format.trim().eq_ignore_ascii_case("markdown")
        {
            "md"
        } else {
            "json"
        };

        let auth_token = with_state(|st| st.auth_token.clone());
        let resolved_sid = resolve_target_session_id();
        let session_id = if resolved_sid.is_empty() {
            "satya-session".to_string()
        } else {
            resolved_sid
        };

        if let Some(tok) = auth_token {
            let url = format!("/api/sessions/{session_id}/transcript?format={fmt}");
            if fmt == "md" {
                if let Ok(md_text) = fetch_text("GET", &url, Some(&tok)).await {
                    let filename = format!("{session_id}-transcript.md");
                    let _ = prompt_save_bytes(&filename, md_text.as_bytes()).await;
                    append_system_notice(&format!(
                        "Exported Markdown session transcript `{filename}`."
                    ));
                    return;
                }
            } else if let Ok(tx_resp) =
                fetch_json::<(), SessionTranscriptResponse>("GET", &url, Some(&tok), None).await
                && let Ok(pretty_bytes) = serde_json::to_vec_pretty(&tx_resp)
            {
                let filename = format!("{session_id}-transcript.json");
                let _ = prompt_save_bytes(&filename, &pretty_bytes).await;
                append_system_notice(&format!(
                    "Exported JSON session transcript `{filename}` ({} items).",
                    tx_resp.total_items
                ));
                return;
            }
        }

        // Offline/DOM fallback if not connected to a server session
        let dom_text = get_element("chat-log")
            .and_then(|el| el.text_content())
            .unwrap_or_default();
        if fmt == "md" {
            let md = format!(
                "# Satya Chat Transcript (`{session_id}`)\n\n{}\n",
                dom_text.trim()
            );
            let filename = format!("{session_id}-transcript.md");
            let _ = prompt_save_bytes(&filename, md.as_bytes()).await;
        } else {
            let fallback_json = serde_json::json!({
                "session_id": session_id,
                "raw_dom_transcript": dom_text.trim(),
            });
            if let Ok(bytes) = serde_json::to_vec_pretty(&fallback_json) {
                let filename = format!("{session_id}-transcript.json");
                let _ = prompt_save_bytes(&filename, &bytes).await;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use satya_schema::{
        ChannelContext, EventMetadata, MessageVisibility, Participant, SessionMode,
    };

    fn dummy_meta(seq: i64) -> EventMetadata {
        EventMetadata {
            event_id: format!("ev-{seq}"),
            sequence_num: seq,
            client_timestamp_us: 1_793_644_935_000_000 + seq * 1_000,
            ingest_timestamp_us: 1_793_644_935_000_000 + seq * 1_000,
            timezone_offset_min: 0,
            schema_subject: "io.satya.events.v1.ChatMessageEvent".to_string(),
            schema_version: 1,
            schema_fingerprint_crc64: vec![0; 8],
            session_id: "sector-4".to_string(),
            session_mode: SessionMode::Ttrpg,
        }
    }

    #[test]
    fn test_merge_history_events_by_sequence_interleaves_chat_and_mechanics() {
        let sara = Participant::human("u-sara", "sara", "Sara", SessionRole::Player);
        let chat_1 = ChatMessageEvent {
            metadata: dummy_meta(1),
            message_id: "m-1".to_string(),
            sender: sara.clone(),
            visibility: MessageVisibility::Public,
            recipients: vec![],
            channel_context: ChannelContext::InCharacter,
            reply_to_message_id: None,
            body: "Slicing the airlock keypad...".to_string(),
            char_count: 29,
            word_count: 4,
            composition_time_ms: 400,
            is_edited: false,
        };
        let chat_4 = ChatMessageEvent {
            metadata: dummy_meta(4),
            message_id: "m-4".to_string(),
            body: "We're through!".to_string(),
            ..chat_1.clone()
        };
        let mech_2 = TtrpgMechanicsEvent {
            metadata: dummy_meta(2),
            mechanic_type: satya_schema::MechanicEventType::TaskResolution,
            actor: sara.clone(),
            target_participants: vec![],
            skill_name: Some("Intrusion".to_string()),
            attribute_tn: Some(13),
            difficulty_rating: Some(18),
            dice_rolled_d20: vec![8, 12],
            successes_counted: 1,
            outcome_tier: satya_schema::OutcomeTier::Success,
            action_time_factor: Some(1.0),
            action_time_cost: Some(10),
            action_count_cost: Some(10),
            combat_stance: None,
            fatigue_level: 0,
            wound_shock_index: 0.0,
            notes: None,
        };
        let mech_3 = TtrpgMechanicsEvent {
            metadata: dummy_meta(3),
            mechanic_type: satya_schema::MechanicEventType::TaskResolution,
            actor: sara,
            target_participants: vec![],
            skill_name: Some("Athletics".to_string()),
            attribute_tn: Some(12),
            difficulty_rating: Some(19),
            dice_rolled_d20: vec![15, 9],
            successes_counted: 1,
            outcome_tier: satya_schema::OutcomeTier::Success,
            action_time_factor: Some(1.0),
            action_time_cost: Some(10),
            action_count_cost: Some(10),
            combat_stance: None,
            fatigue_level: 0,
            wound_shock_index: 0.0,
            notes: None,
        };

        let snap = SessionHistorySnapshot {
            chat_events: vec![chat_4, chat_1],
            mechanics_events: vec![mech_3, mech_2],
            ..Default::default()
        };

        let merged = merge_history_events_by_sequence(&snap);
        let seqs: Vec<(i64, bool)> = merged
            .iter()
            .map(|item| {
                (
                    item.sequence_num(),
                    matches!(item, HistoryReplayItem::Chat(_)),
                )
            })
            .collect();
        assert_eq!(seqs, vec![(1, true), (2, false), (3, false), (4, true)]);
    }

    #[test]
    fn test_build_resume_saved_session_request_omits_password() {
        let req = build_resume_saved_session_request(
            "daise-awakened-v1".to_string(),
            Some(SessionRole::SoloGm),
            Some("Sean".to_string()),
        );
        assert_eq!(req.session_id, "daise-awakened-v1");
        assert_eq!(req.session_password, None);
        assert_eq!(req.join_token, None);
        assert_eq!(req.role, Some(SessionRole::SoloGm));
        assert_eq!(req.display_name.as_deref(), Some("Sean"));
    }

    #[test]
    fn test_should_restore_tab_auth_requires_explicit_marker() {
        assert!(!should_restore_tab_auth(None));
        assert!(!should_restore_tab_auth(Some("")));
        assert!(!should_restore_tab_auth(Some("0")));
        assert!(!should_restore_tab_auth(Some("true")));
        assert!(should_restore_tab_auth(Some("1")));
    }
}
