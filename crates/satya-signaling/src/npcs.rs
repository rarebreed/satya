//! Prompt- & Template-Driven NPC Generation & Role-Filtered Session NPC Roster Endpoints
//! (`POST /api/sessions/:session_id/npcs/generate`, `GET /api/sessions/:session_id/npcs`,
//! `POST /api/gm/sessions/:session_id/npcs/generate`, `GET /api/gm/sessions/:session_id/npcs`).
//!
//! Ensures:
//! - Both Human GMs and the AI GM can roll up rules-legal Satya NPCs from a short prompt or template.
//! - Generated NPCs are audited/signed (`VerifiedOfficial`), saved to the `characters` and `session_npcs`
//!   tables, bound to the session character roster (`session_characters`) for Omnisearch, and optionally
//!   stored as a persistent `GmMemoryNoteRecord` (`NPC_SECRET`).
//! - Non-GM players in human-GM sessions see only the public NPC summary (`character_name`, `callsign_or_role`,
//!   `age_years`, `public_summary`, `apparent_condition`), whereas GMs and Solo-mode players see the full
//!   `CharacterSheetRecord`, `psyche_summary`, `top_skills`, and `gm_secret_dossier`.

use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::Utc;
use satya_campaign::{
    FactionArchetypeId, NpcGenerationParams, NpcTemplateKind, generate_npc_from_prompt_with_pack,
};
use satya_schema::{
    CharacterSheetRecord, GenerateNpcRequest, GenerateNpcResponse, GmMemoryCategory,
    GmMemoryNoteRecord, LoadStarterNpcRequest, ServerWsPacket, SessionNpcEntry,
    SessionNpcsResponse, UpdateSessionNpcRequest, UpsertGmMemoryRequest,
};
use satya_session_store::{
    audit_and_stamp_character_record, fnv1a64,
    npcs_store::{
        collect_npc_delete_targets, delete_npc_records_by_id, find_npc_ids_by_name,
        load_npc_row_for_edit, query_session_npc_rows, redact_npc_entry_for_viewer,
        sync_npc_persistence_by_name, upsert_npc_sheet_binding, upsert_session_npc_row,
    },
};
use serde_json::{Value, json};
use uuid::Uuid;

pub use crate::api_auth::SpoilerShieldQuery;
use crate::api_auth::{ApiError, CallerIdentity, SessionAccess};
use crate::campaign_lore::{
    find_pack_starter_npc, load_pack_starter_npcs, materialize_starter_npc_entry,
    resolve_pack_defaults,
};
use crate::state::SignalingAppState;

/// Broadcasts [`ServerWsPacket::NpcRosterUpdated`] to every participant in `sid`.
pub(crate) async fn broadcast_npc_roster_updated(state: &SignalingAppState, sid: &str) {
    state
        .broadcast_packet(
            sid,
            &ServerWsPacket::NpcRosterUpdated {
                session_id: sid.to_string(),
            },
        )
        .await;
}

/// Computes a short player-visible physical condition label from wound shock and fatigue.
pub(crate) fn compute_apparent_condition(sheet: &CharacterSheetRecord) -> String {
    if sheet.wound_shock_index >= 3 || sheet.fatigue_level >= 4 {
        "Critically Wounded / Exhausted".to_string()
    } else if sheet.wound_shock_index >= 1 || sheet.fatigue_level >= 2 {
        "Visibly Fatigued / Battered".to_string()
    } else {
        "Healthy & Alert".to_string()
    }
}

struct NpcVaultWriteContext<'a> {
    sid: &'a str,
    campaign_tag: &'a str,
    session_host_uid: &'a str,
    caller: &'a CallerIdentity,
    reuse_existing_id: bool,
}

async fn resolve_session_npc_scope(
    state: &SignalingAppState,
    sid: &str,
    fallback_owner: &str,
) -> (String, String) {
    if let Some(sess) = state.auth.sessions.read().await.get(sid) {
        return (sess.host_user_id.clone(), sess.campaign_tag.clone());
    }
    if let Some((host_uid, ctag)) = state.auth.load_saved_session_owner_and_tag(sid).await {
        return (host_uid, ctag);
    }
    (fallback_owner.to_string(), sid.to_string())
}

fn lock_campaign_tag_to_session(
    requested: Option<&str>,
    session_ctag: &str,
    sid: &str,
) -> String {
    if let Some(req_tag) = requested.map(str::trim).filter(|s| !s.is_empty())
        && (req_tag.eq_ignore_ascii_case(session_ctag) || req_tag.eq_ignore_ascii_case(sid))
    {
        return req_tag.to_string();
    }
    if session_ctag.trim().is_empty() {
        sid.to_string()
    } else {
        session_ctag.to_string()
    }
}

async fn persist_npc_entry_to_vault(
    state: &SignalingAppState,
    ctx: &NpcVaultWriteContext<'_>,
    mut full_entry: SessionNpcEntry,
    full_dossier: &str,
    now_us: i64,
) -> Result<(SessionNpcEntry, Option<GmMemoryNoteRecord>), ApiError> {
    let pool = state.auth.db_pool();
    let caller_uid = ctx.caller.human().map(|u| u.user_id.as_str());
    let owner_uid = ctx.session_host_uid;
    let author_name = ctx
        .caller
        .human()
        .map(|u| u.display_name.as_str())
        .unwrap_or("Satya AI GM");
    let is_gm_service = ctx.caller.is_ai_service();

    let existing_ids = find_npc_ids_by_name(
        pool,
        ctx.sid,
        ctx.campaign_tag,
        Some(owner_uid),
        &full_entry.character_name,
    )
    .await;

    if ctx.reuse_existing_id
        && let Some(primary_id) = existing_ids.first()
    {
        full_entry.character_id = primary_id.clone();
        if let Some(ref mut ch) = full_entry.gm_character {
            ch.character_id = primary_id.clone();
        }
    }
    for dup_id in existing_ids {
        if dup_id != full_entry.character_id {
            delete_npc_records_by_id(
                &state.auth,
                ctx.sid,
                Some(owner_uid),
                caller_uid,
                is_gm_service,
                &dup_id,
            )
            .await;
        }
    }

    if let Some(ref mut ch) = full_entry.gm_character {
        audit_and_stamp_character_record(ch, true);
        let _ = upsert_npc_sheet_binding(pool, ctx.sid, ch, now_us).await;
    }

    upsert_session_npc_row(
        pool,
        ctx.sid,
        ctx.campaign_tag,
        owner_uid,
        &full_entry,
        now_us,
    )
    .await
    .map_err(|err| ApiError::internal(format!("Failed to persist NPC to session_npcs: {err}")))?;

    let mem_id = format!("mem_{}", full_entry.character_id);
    let gm_memory = if full_entry.is_persistent && !full_dossier.trim().is_empty() {
        state
            .auth
            .upsert_session_gm_memory(
                ctx.sid,
                owner_uid,
                author_name,
                is_gm_service,
                UpsertGmMemoryRequest {
                    memory_id: Some(mem_id),
                    campaign_tag: Some(ctx.campaign_tag.to_string()),
                    category: GmMemoryCategory::NpcSecret,
                    title: format!(
                        "NPC: {} ({})",
                        full_entry.character_name, full_entry.callsign_or_role
                    ),
                    content: full_dossier.to_string(),
                    is_pinned: true,
                    is_persistent: true,
                },
            )
            .await
            .ok()
    } else {
        let _ = state
            .auth
            .delete_session_gm_memory(ctx.sid, caller_uid, is_gm_service, &mem_id)
            .await;
        None
    };

    broadcast_npc_roster_updated(state, ctx.sid).await;
    Ok((full_entry, gm_memory))
}

/// Generates a rules-legal Satya NPC from a natural-language prompt and/or template, persists it
/// to the session/campaign, and optionally creates a persistent `GmMemoryNoteRecord`
/// (`POST /api/sessions/:session_id/npcs/generate`).
pub async fn generate_session_npc_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    Query(shield): Query<SpoilerShieldQuery>,
    caller: CallerIdentity,
    Json(req): Json<GenerateNpcRequest>,
) -> Result<Json<GenerateNpcResponse>, ApiError> {
    let sid = session_id.trim();
    let access = SessionAccess::resolve(&state, sid, &caller).await?;
    access.require_gm_manager().map_err(|_| {
        ApiError::forbidden("Only the Game Master or Solo Co-GM can modify NPC state")
    })?;
    let can_see_gm = access.can_view_gm_secrets(shield.spoiler_shield);

    let owner_uid = caller
        .human()
        .map(|u| u.user_id.as_str())
        .unwrap_or("ai_gm_service")
        .to_string();

    let faction_archetype = req
        .template
        .as_deref()
        .and_then(FactionArchetypeId::from_code_str);
    let template = if faction_archetype.is_some() {
        NpcTemplateKind::Auto
    } else {
        req.template
            .as_deref()
            .and_then(NpcTemplateKind::from_code_str)
            .unwrap_or(NpcTemplateKind::Auto)
    };

    let seed = if req.seed != 0 {
        req.seed
    } else {
        fnv1a64(format!("{}|{}|{}", sid, req.prompt.trim(), Uuid::new_v4()).as_bytes())
    };

    let pack = resolve_pack_defaults(Some(state.campaign_pack.as_str()));
    let gen_res = generate_npc_from_prompt_with_pack(
        &NpcGenerationParams {
            prompt: req.prompt.clone(),
            name_override: req.name_override.clone(),
            template,
            faction_archetype,
            career_terms: req.career_terms.clamp(1, 4),
            seed,
            owner_user_id: owner_uid.clone(),
        },
        &pack.pack_name,
    );

    let mut character = gen_res.character;
    let now_us = Utc::now().timestamp_micros();
    character.updated_at_us = now_us;

    let disposition = if character.characteristics.agg >= 14 {
        "guarded".to_string()
    } else if character.characteristics.trs <= 4 && character.characteristics.cps <= 6 {
        "suspicious".to_string()
    } else if character.characteristics.cps >= 14 || character.characteristics.slf <= 7 {
        "compassionate".to_string()
    } else {
        "wary".to_string()
    };

    let mut full_dossier = gen_res.gm_secret_dossier.clone();
    if let Some(extra_secret) = req
        .gm_secret_notes
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        full_dossier.push_str("\nGM Secret Notes: ");
        full_dossier.push_str(extra_secret);
        character.notes = Some(full_dossier.clone());
    }

    let (session_host_uid, session_ctag) =
        resolve_session_npc_scope(&state, sid, &owner_uid).await;
    let campaign_tag =
        lock_campaign_tag_to_session(req.campaign_tag.as_deref(), &session_ctag, sid);

    let psyche_summary: Vec<String> = gen_res
        .psyche_traits
        .iter()
        .map(|p| format!("{} {} ({})", p.code, p.score, p.descriptor))
        .collect();
    let top_skills: Vec<String> = gen_res
        .top_skills
        .iter()
        .map(|(_, name, rank)| format!("{name} (N={rank})"))
        .collect();
    let apparent_condition = compute_apparent_condition(&character);
    let faction_id = character.faction_id.clone();

    let full_entry = SessionNpcEntry {
        character_id: character.character_id.clone(),
        character_name: character.character_name.clone(),
        callsign_or_role: character.callsign_or_role.clone(),
        age_years: character.age_years,
        public_summary: gen_res.public_summary,
        apparent_condition,
        is_persistent: req.is_persistent,
        gm_character: Some(character),
        psyche_summary,
        top_skills,
        gm_secret_dossier: Some(full_dossier.clone()),
        disposition: Some(disposition),
        faction_id,
        immediate_agenda: Some(gen_res.motivation.immediate_agenda),
        core_drive: Some(gen_res.motivation.core_drive),
        dual_psyche_wedge_hint: Some(gen_res.motivation.dual_psyche_wedge),
    };

    let ctx = NpcVaultWriteContext {
        sid,
        campaign_tag: &campaign_tag,
        session_host_uid: &session_host_uid,
        caller: &caller,
        reuse_existing_id: true,
    };
    let (saved_entry, gm_memory) =
        persist_npc_entry_to_vault(&state, &ctx, full_entry, &full_dossier, now_us).await?;

    Ok(Json(GenerateNpcResponse {
        npc: redact_npc_entry_for_viewer(saved_entry, can_see_gm),
        gm_memory: gm_memory.filter(|_| can_see_gm),
    }))
}

/// Materializes a canonical universal campaign starter NPC (`data/npcs/*.toml`)
/// with a full rules-legal `CharacterSheetRecord` into the session
/// (`POST /api/(gm/)sessions/:session_id/npcs/load-starter`).
pub async fn load_starter_npc_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    Query(shield): Query<SpoilerShieldQuery>,
    caller: CallerIdentity,
    Json(req): Json<LoadStarterNpcRequest>,
) -> Result<Json<GenerateNpcResponse>, ApiError> {
    let sid = session_id.trim();
    let needle = req.npc_id.trim();
    if needle.is_empty() {
        return Err(ApiError::bad_request("npc_id is required"));
    }
    let access = SessionAccess::resolve(&state, sid, &caller).await?;
    access.require_gm_manager().map_err(|_| {
        ApiError::forbidden("Only the Game Master or Solo Co-GM can modify NPC state")
    })?;
    let can_see_gm = access.can_view_gm_secrets(shield.spoiler_shield);

    let owner_uid = caller
        .human()
        .map(|u| u.user_id.as_str())
        .unwrap_or("ai_gm_service");

    let starter_entry = find_pack_starter_npc(Some(state.campaign_pack.as_str()), needle)
        .ok_or_else(|| {
            ApiError::not_found(format!(
                "Campaign starter NPC '{needle}' not found in active pack"
            ))
        })?;
    let full_entry = materialize_starter_npc_entry(&starter_entry, owner_uid, req.is_persistent)
        .ok_or_else(|| {
            ApiError::internal(format!("Failed to materialize starter NPC '{needle}'"))
        })?;

    let (session_host_uid, session_ctag) =
        resolve_session_npc_scope(&state, sid, owner_uid).await;
    let campaign_tag =
        lock_campaign_tag_to_session(req.campaign_tag.as_deref(), &session_ctag, sid);
    let full_dossier = full_entry
        .gm_secret_dossier
        .clone()
        .unwrap_or_else(|| full_entry.public_summary.clone());
    let now_us = Utc::now().timestamp_micros();
    let ctx = NpcVaultWriteContext {
        sid,
        campaign_tag: &campaign_tag,
        session_host_uid: &session_host_uid,
        caller: &caller,
        reuse_existing_id: false,
    };
    let (saved_entry, gm_memory) =
        persist_npc_entry_to_vault(&state, &ctx, full_entry, &full_dossier, now_us).await?;

    Ok(Json(GenerateNpcResponse {
        npc: redact_npc_entry_for_viewer(saved_entry, can_see_gm),
        gm_memory: gm_memory.filter(|_| can_see_gm),
    }))
}

/// Lists all NPCs for `session_id` (and matching persistent `campaign_tag`) alongside the active pack's
/// universal Campaign Starter NPC catalog, automatically redacting GM-only stats/secrets when hidden
/// (`GET /api/sessions/:session_id/npcs`).
pub async fn list_session_npcs_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    Query(shield): Query<SpoilerShieldQuery>,
    caller: CallerIdentity,
) -> Result<Json<SessionNpcsResponse>, ApiError> {
    let sid = session_id.trim();
    let access = SessionAccess::resolve(&state, sid, &caller).await?;
    let can_see_gm = access.can_view_gm_secrets(shield.spoiler_shield);

    let (session_host_uid, session_ctag) =
        resolve_session_npc_scope(&state, sid, "").await;
    let owner_opt = (!session_host_uid.is_empty()).then_some(session_host_uid.as_str());
    let npcs = query_session_npc_rows(state.auth.db_pool(), sid, owner_opt, can_see_gm)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let pack = resolve_pack_defaults(Some(state.campaign_pack.as_str()));
    let campaign_npcs = load_pack_starter_npcs(Some(state.campaign_pack.as_str()), can_see_gm);

    Ok(Json(SessionNpcsResponse {
        session_id: sid.to_string(),
        campaign_tag: session_ctag,
        viewer_can_see_gm_secrets: can_see_gm,
        npcs,
        campaign_pack: pack.pack_name,
        campaign_npcs,
    }))
}

/// Patches an existing session NPC (or materializes a pack starter NPC into `session_npcs`)
/// via `PATCH /api/(gm/)sessions/:session_id/npcs/:character_id`.
pub async fn update_session_npc_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path((session_id, character_id)): Path<(String, String)>,
    caller: CallerIdentity,
    Json(req): Json<UpdateSessionNpcRequest>,
) -> Result<Json<SessionNpcEntry>, ApiError> {
    let sid = session_id.trim();
    let cid = character_id.trim();
    if cid.is_empty() {
        return Err(ApiError::bad_request("character_id is required"));
    }
    SessionAccess::resolve(&state, sid, &caller)
        .await?
        .require_gm_manager()
        .map_err(|_| {
            ApiError::forbidden("Only the Game Master or Solo Co-GM can modify NPC state")
        })?;

    let owner_uid = caller
        .human()
        .map(|u| u.user_id.as_str())
        .unwrap_or("ai_gm_service");
    let (session_host_uid, session_ctag) =
        resolve_session_npc_scope(&state, sid, owner_uid).await;

    let (row_sid, row_ctag, mut entry) =
        if let Some(found) = load_npc_row_for_edit(
            state.auth.db_pool(),
            sid,
            Some(&session_host_uid),
            cid,
        )
        .await
        {
            found
        } else if let Some(starter) = find_pack_starter_npc(Some(state.campaign_pack.as_str()), cid)
            && let Some(materialized) =
                materialize_starter_npc_entry(&starter, &session_host_uid, true)
        {
            (sid.to_string(), session_ctag.clone(), materialized)
        } else {
            return Err(ApiError::not_found(format!(
                "NPC '{cid}' not found in session '{sid}'"
            )));
        };

    if let Some(d) = req.disposition {
        entry.disposition = Some(d);
    }
    if let Some(cond) = req.apparent_condition {
        entry.apparent_condition = cond;
    }
    if let Some(pub_sum) = req.public_summary {
        entry.public_summary = pub_sum;
    }
    if let Some(agenda) = req.immediate_agenda {
        entry.immediate_agenda = Some(agenda);
    }
    if let Some(append_txt) = req
        .gm_secret_dossier_append
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let mut dossier = entry.gm_secret_dossier.take().unwrap_or_default();
        if !dossier.is_empty() {
            dossier.push('\n');
        }
        dossier.push_str(append_txt);
        entry.gm_secret_dossier = Some(dossier);
    }
    if let Some(persist) = req.is_persistent {
        entry.is_persistent = persist;
    }

    let now_us = Utc::now().timestamp_micros();
    upsert_session_npc_row(
        state.auth.db_pool(),
        &row_sid,
        &row_ctag,
        &session_host_uid,
        &entry,
        now_us,
    )
    .await
    .map_err(|err| {
        ApiError::internal(format!(
            "Failed to persist updated NPC to session_npcs: {err}"
        ))
    })?;

    if let Some(persist) = req.is_persistent {
        let _ = sync_npc_persistence_by_name(
            state.auth.db_pool(),
            sid,
            Some(&session_host_uid),
            &entry.character_name,
            persist,
        )
        .await;
        let caller_uid = caller.human().map(|u| u.user_id.as_str());
        let _ = state
            .auth
            .toggle_session_gm_memory_persistence(
                sid,
                caller_uid,
                caller.is_ai_service(),
                &format!("mem_{}", entry.character_id),
                persist,
                None,
            )
            .await;
    }

    broadcast_npc_roster_updated(&state, sid).await;
    Ok(Json(entry))
}

/// Deletes a session NPC (plus any same-name duplicate rows, `characters`/`session_characters` links,
/// and companion `mem_<character_id>` GM Memory note) via
/// `DELETE /api/(gm/)sessions/:session_id/npcs/:character_id`.
pub async fn delete_session_npc_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path((session_id, character_id)): Path<(String, String)>,
    caller: CallerIdentity,
) -> Result<Json<Value>, ApiError> {
    let sid = session_id.trim();
    let cid = character_id.trim();
    if cid.is_empty() {
        return Err(ApiError::bad_request("character_id is required"));
    }
    SessionAccess::resolve(&state, sid, &caller)
        .await?
        .require_gm_manager()
        .map_err(|_| {
            ApiError::forbidden("Only the Game Master or Solo Co-GM can modify NPC state")
        })?;

    let (session_host_uid, _) = resolve_session_npc_scope(&state, sid, "").await;
    let owner_opt = (!session_host_uid.is_empty()).then_some(session_host_uid.as_str());
    let target_ids =
        collect_npc_delete_targets(state.auth.db_pool(), sid, owner_opt, cid).await;
    let caller_uid = caller.human().map(|u| u.user_id.as_str());
    let mut deleted = false;
    for id in target_ids {
        deleted |= delete_npc_records_by_id(
            &state.auth,
            sid,
            owner_opt,
            caller_uid,
            caller.is_ai_service(),
            &id,
        )
        .await;
    }

    if deleted {
        broadcast_npc_roster_updated(&state, sid).await;
    }

    Ok(Json(
        json!({ "status": "ok", "character_id": cid, "deleted": deleted }),
    ))
}
