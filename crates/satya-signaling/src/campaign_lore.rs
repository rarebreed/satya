//! Campaign Pack Lore Browser & Starter NPC Bridge:
//! - `GET /api/campaign/lore`, `/api/campaign/lore/chapter`
//! - `GET /api/sessions/:session_id/lore`, `/api/sessions/:session_id/lore/chapter`
//!
//! Pure pack resolution, Markdown spoiler-tier filtering, and typed starter NPC materialization
//! are delegated to [`satya_campaign`]. Omnisearch retrieval lives in [`crate::omnisearch`].

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::{
    Json,
    extract::{Path as AxumPath, Query, State},
    http::HeaderMap,
};
use satya_campaign::{
    CampaignPackSpec, StarterNpcTomlEntry, build_starter_npc_character, campaign_workspace_root,
    classify_lore_file_visibility, collect_markdown_files, extract_chapter_title,
    filter_markdown_for_viewer, find_starter_npc_entry, load_starter_npc_entries,
    parse_summary_order, resolve_campaign_pack_spec, starter_npc_to_session_entry,
};
use satya_maps::SectorPreset;
use satya_rules_book::{extract_markdown_headings, render_rules_markdown_to_html};
use satya_schema::{
    CampaignLoreCatalogResponse, CampaignLoreChapterDocument, CampaignLoreChapterSummary,
    LoreVisibility, SessionNpcEntry,
};
use satya_session_store::audit_and_stamp_character_record;
use serde::Deserialize;

use crate::api_auth::{ApiError, CallerIdentity, SessionAccess, SpoilerShieldQuery};
pub use crate::omnisearch::OmnisearchAccess;
use crate::security::rewrite_docs_asset_urls;
use crate::state::SignalingAppState;

/// Resolved configuration defaults for the active campaign pack (`config/campaign.toml`).
#[derive(Debug, Clone)]
pub struct ResolvedPackDefaults {
    /// Lowercase active pack identifier (`awakened`, `generic_modern`, etc.).
    pub pack_name: String,
    /// Default tactical sector preset used when auto-generating maps.
    pub default_sector_preset: SectorPreset,
    /// Hostile placeholder token label.
    pub hostile_token_label: String,
    /// Friendly/ally placeholder token label.
    pub ally_token_label: String,
    /// Default display name for seeded AI Party companions.
    pub default_ai_player_name: String,
    /// Ordered relative Markdown lore directories searched for compendium chapters & Omnisearch.
    pub lore_dirs: Vec<String>,
    /// Relative path to `data/npcs/*.toml` starter NPC definitions.
    pub npc_toml_file: String,
}

impl ResolvedPackDefaults {
    fn from_spec(pack_name: String, spec: &CampaignPackSpec) -> Self {
        Self {
            pack_name,
            default_sector_preset: SectorPreset::from_code_str(&spec.default_sector_preset)
                .unwrap_or_default(),
            hostile_token_label: spec.default_hostile_token.label.clone(),
            ally_token_label: spec.default_ally_token.label.clone(),
            default_ai_player_name: spec.default_ai_player.character_name.clone(),
            lore_dirs: spec.lore_dirs.clone(),
            npc_toml_file: spec.npc_toml_file.clone(),
        }
    }
}

/// Resolves the active [`ResolvedPackDefaults`] honoring env/server/config overrides.
#[must_use]
pub fn resolve_pack_defaults(explicit_pack: Option<&str>) -> ResolvedPackDefaults {
    let (pack_name, spec) = resolve_campaign_pack_spec(explicit_pack);
    ResolvedPackDefaults::from_spec(pack_name, spec)
}

/// Loads all role-filtered starter NPC entries defined by `explicit_pack`.
#[must_use]
pub fn load_pack_starter_npcs(explicit_pack: Option<&str>, is_gm: bool) -> Vec<SessionNpcEntry> {
    let pack = resolve_pack_defaults(explicit_pack);
    if pack.npc_toml_file.trim().is_empty() {
        return Vec::new();
    }
    let path = campaign_workspace_root().join(&pack.npc_toml_file);
    load_starter_npc_entries(&path)
        .iter()
        .filter_map(|e| starter_npc_to_session_entry(e, is_gm))
        .collect()
}

/// Finds a typed [`StarterNpcTomlEntry`] in the active pack matching `npc_id_or_name`.
#[must_use]
pub fn find_pack_starter_npc(
    explicit_pack: Option<&str>,
    npc_id_or_name: &str,
) -> Option<StarterNpcTomlEntry> {
    let pack = resolve_pack_defaults(explicit_pack);
    if pack.npc_toml_file.trim().is_empty() {
        return None;
    }
    let path = campaign_workspace_root().join(&pack.npc_toml_file);
    let entries = load_starter_npc_entries(&path);
    find_starter_npc_entry(&entries, npc_id_or_name).cloned()
}

/// Materializes a typed [`StarterNpcTomlEntry`] into a rules-audited & signed [`SessionNpcEntry`].
#[must_use]
pub fn materialize_starter_npc_entry(
    entry: &StarterNpcTomlEntry,
    owner_user_id: &str,
    is_persistent: bool,
) -> Option<SessionNpcEntry> {
    let pack = resolve_pack_defaults(None);
    let now_us = chrono::Utc::now().timestamp_micros();
    let mut session_npc =
        build_starter_npc_character(entry, &pack.pack_name, owner_user_id, now_us, is_persistent)?;
    if let Some(ref mut sheet) = session_npc.gm_character {
        audit_and_stamp_character_record(sheet, true);
    }
    Some(session_npc)
}

fn collect_all_pack_lore_entries(
    pack: &ResolvedPackDefaults,
    root: &Path,
) -> Vec<(CampaignLoreChapterSummary, PathBuf)> {
    let mut ordered_rel: Vec<(String, String)> = Vec::new();
    let mut seen_paths = BTreeSet::new();
    for rel_dir in &pack.lore_dirs {
        for (p, part) in parse_summary_order(root, rel_dir) {
            if seen_paths.insert(p.clone()) {
                ordered_rel.push((p, part));
            }
        }
    }
    for rel_dir in &pack.lore_dirs {
        let mut md_files = Vec::new();
        collect_markdown_files(&root.join(rel_dir), &mut md_files);
        for abs in md_files {
            let rel_label = abs
                .strip_prefix(root)
                .unwrap_or(&abs)
                .to_string_lossy()
                .replace('\\', "/");
            if seen_paths.insert(rel_label.clone()) {
                ordered_rel.push((rel_label, "Additional Lore".to_string()));
            }
        }
    }

    let mut out = Vec::with_capacity(ordered_rel.len());
    for (rel_label, part) in ordered_rel {
        let abs = root.join(&rel_label);
        let Ok(raw) = std::fs::read_to_string(&abs) else {
            continue;
        };
        let visibility = classify_lore_file_visibility(&rel_label);
        let title = extract_chapter_title(&raw, &rel_label);
        let headings = extract_markdown_headings(&raw);
        let summary = CampaignLoreChapterSummary {
            relative_path: rel_label,
            part,
            title,
            visibility,
            headings,
        };
        out.push((summary, abs));
    }
    out
}

fn build_lore_catalog_response(
    pack: &ResolvedPackDefaults,
    root: &Path,
    can_see_secrets: bool,
) -> CampaignLoreCatalogResponse {
    let chapters = collect_all_pack_lore_entries(pack, root)
        .into_iter()
        .map(|(s, _)| s)
        .filter(|s| can_see_secrets || s.visibility == LoreVisibility::Public)
        .collect();
    CampaignLoreCatalogResponse {
        pack_name: pack.pack_name.clone(),
        chapters,
    }
}

fn read_allowed_lore_chapter(
    pack: &ResolvedPackDefaults,
    root: &Path,
    requested_path: &str,
    can_see_secrets: bool,
    docs_assets_base_url: Option<&str>,
) -> Result<CampaignLoreChapterDocument, ApiError> {
    let norm_req = requested_path.trim().replace('\\', "/");
    if norm_req.is_empty() {
        return Err(ApiError::bad_request("path query is required"));
    }
    let entries = collect_all_pack_lore_entries(pack, root);
    let (mut summary, abs_path) = entries
        .into_iter()
        .find(|(s, _)| s.relative_path == norm_req)
        .ok_or_else(|| {
            ApiError::not_found(format!("Campaign lore chapter '{norm_req}' was not found"))
        })?;

    if !can_see_secrets && summary.visibility != LoreVisibility::Public {
        return Err(ApiError::forbidden(
            "Campaign lore chapter requires GM/Co-GM clearance without Spoiler Shield",
        ));
    }
    let raw = std::fs::read_to_string(&abs_path)
        .map_err(|e| ApiError::internal(format!("Failed to read campaign lore chapter: {e}")))?;
    let markdown = filter_markdown_for_viewer(&summary.relative_path, &raw, can_see_secrets);
    summary.headings = extract_markdown_headings(&markdown);
    let rendered_html = rewrite_docs_asset_urls(
        &render_rules_markdown_to_html(&markdown),
        docs_assets_base_url,
    );
    Ok(CampaignLoreChapterDocument {
        pack_name: pack.pack_name.clone(),
        summary,
        markdown,
        rendered_html,
    })
}

/// Query parameters for `GET /api/campaign/lore/chapter` and `GET /api/sessions/:session_id/lore/chapter`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct LoreChapterQuery {
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub spoiler_shield: bool,
}

/// Lists `PUBLIC` campaign lore chapters (`GET /api/campaign/lore`).
pub async fn list_public_lore_handler(
    State(state): State<Arc<SignalingAppState>>,
) -> Json<CampaignLoreCatalogResponse> {
    let pack = resolve_pack_defaults(Some(state.campaign_pack.as_str()));
    Json(build_lore_catalog_response(
        &pack,
        campaign_workspace_root(),
        false,
    ))
}

/// Reads an allow-listed `PUBLIC` campaign lore chapter (`GET /api/campaign/lore/chapter?path=...`).
pub async fn get_public_lore_chapter_handler(
    State(state): State<Arc<SignalingAppState>>,
    Query(query): Query<LoreChapterQuery>,
) -> Result<Json<CampaignLoreChapterDocument>, ApiError> {
    let pack = resolve_pack_defaults(Some(state.campaign_pack.as_str()));
    let base_url = state.docs_assets_base_url();
    read_allowed_lore_chapter(
        &pack,
        campaign_workspace_root(),
        &query.path,
        false,
        base_url.as_deref(),
    )
    .map(Json)
}

async fn authorize_session_lore_viewer(
    state: &SignalingAppState,
    headers: &HeaderMap,
    session_id: &str,
    spoiler_shield: bool,
) -> Result<bool, ApiError> {
    let sid = session_id.trim();
    if sid.is_empty() {
        return Err(ApiError::bad_request("session_id cannot be empty"));
    }
    let lore_path = format!("/api/sessions/{sid}/lore");
    let caller = if crate::api_auth::verify_ai_service_or_agent_headers(state, headers, &lore_path)
        .await
        .is_ok()
    {
        CallerIdentity::AiService
    } else {
        let user = crate::api_auth::verify_bearer_user(state, headers).await?;
        CallerIdentity::Human(user)
    };
    let access = SessionAccess::resolve(state, sid, &caller).await?;
    Ok(access.can_view_gm_secrets(spoiler_shield))
}

/// Lists role- and Spoiler-Shield-filtered campaign lore chapters for a session
/// (`GET /api/sessions/:session_id/lore`).
pub async fn list_session_lore_handler(
    State(state): State<Arc<SignalingAppState>>,
    AxumPath(session_id): AxumPath<String>,
    Query(shield): Query<SpoilerShieldQuery>,
    headers: HeaderMap,
) -> Result<Json<CampaignLoreCatalogResponse>, ApiError> {
    let can_see_secrets =
        authorize_session_lore_viewer(&state, &headers, &session_id, shield.spoiler_shield).await?;
    let pack = resolve_pack_defaults(Some(state.campaign_pack.as_str()));
    Ok(Json(build_lore_catalog_response(
        &pack,
        campaign_workspace_root(),
        can_see_secrets,
    )))
}

/// Reads a role- and Spoiler-Shield-filtered campaign lore chapter for a session
/// (`GET /api/sessions/:session_id/lore/chapter?path=...`).
pub async fn get_session_lore_chapter_handler(
    State(state): State<Arc<SignalingAppState>>,
    AxumPath(session_id): AxumPath<String>,
    Query(query): Query<LoreChapterQuery>,
    headers: HeaderMap,
) -> Result<Json<CampaignLoreChapterDocument>, ApiError> {
    let can_see_secrets =
        authorize_session_lore_viewer(&state, &headers, &session_id, query.spoiler_shield).await?;
    let pack = resolve_pack_defaults(Some(state.campaign_pack.as_str()));
    let base_url = state.docs_assets_base_url();
    read_allowed_lore_chapter(
        &pack,
        campaign_workspace_root(),
        &query.path,
        can_see_secrets,
        base_url.as_deref(),
    )
    .map(Json)
}
