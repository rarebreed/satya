//! Unified GM & Player Omnisearch engine across all 8 authoritative tabletop knowledge sources:
//! 1. Core Rules Book (`satya-rules-book`)
//! 2. Session & Campaign `GM_ONLY` Documents (`gm_documents`)
//! 3. Session & Campaign `GM_ONLY` Memories (`gm_memories`)
//! 4. Bound Player Character Sheets (`characters`)
//! 5. Combat Tracker Timeline (`session_combat_state`)
//! 6. Active Tactical Battlemap (`active_map`)
//! 7. Campaign Lore Markdown Chapters (`satya-campaign`)
//! 8. Session & Starter NPCs (`session_npcs` + `starter_npcs`) and World Ledger Clocks/Heat.
//!
//! Uses a single [`KeywordQuery`] scorer, [`OmnisearchProvider`] pipeline, `mem_<id>`/`mem_npc_`
//! deduplication against authoritative `SessionNpc` rows, and one final sort + `25`-hit truncation.

use std::collections::{BTreeSet, HashSet};

use satya_campaign::{
    campaign_workspace_root, collect_markdown_files, filter_world_ledger_for_viewer,
    is_public_campaign_lore, resolve_campaign_pack_spec,
};
use satya_schema::{
    CombatTrackerState, GmDocumentRecord, GmLookupHit, GmLookupSourceKind, GmMapUpdateRequest,
    GmMemoryNoteRecord, GmOmnisearchResponse, MessageVisibility, OmnisearchScope, Participant,
    SessionNpcEntry, is_campaign_default_id,
};
use satya_session_store::{
    extract_npc_name_from_memory_title, get_or_init_world_ledger, query_session_npc_rows,
};

use crate::api_auth::{ApiError, CallerIdentity, SessionAccess};
use crate::state::SignalingAppState;

const MAX_OMNISEARCH_HITS: usize = 25;

/// Parsed keyword query and scoring helper shared by all [`OmnisearchProvider`] implementations.
#[derive(Debug, Clone)]
pub struct KeywordQuery {
    /// Original trimmed query string echoed in [`GmOmnisearchResponse`].
    pub raw: String,
    /// Lowercased trimmed full-phrase query.
    pub lowered: String,
    /// Extracted token terms (`len >= 2`) used for weighted substring matching.
    pub terms: Vec<String>,
}

impl KeywordQuery {
    /// Builds a [`KeywordQuery`] from user/AI lookup text.
    #[must_use]
    pub fn parse(raw_query: &str) -> Self {
        let raw = raw_query.trim().to_string();
        let lowered = raw.to_ascii_lowercase();
        let terms = lowered
            .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
            .filter(|w| w.len() >= 2)
            .map(ToString::to_string)
            .collect();
        Self {
            raw,
            lowered,
            terms,
        }
    }

    /// Computes a deterministic relevance score (`0` when non-matching).
    #[must_use]
    pub fn score(&self, title: &str, body: &str) -> usize {
        if self.lowered.is_empty() {
            return 10;
        }
        let title_low = title.to_ascii_lowercase();
        let body_low = body.to_ascii_lowercase();
        let mut score = 0usize;
        if title_low.contains(&self.lowered) {
            score += 40;
        } else if body_low.contains(&self.lowered) {
            score += 22;
        }
        for kw in &self.terms {
            if title_low.contains(kw.as_str()) {
                score += 25;
            }
            if body_low.contains(kw.as_str()) {
                score += 12;
            }
        }
        score
    }
}

/// Shared caller authorization envelope passed into every [`OmnisearchProvider`].
#[derive(Debug, Clone, Copy)]
pub struct OmnisearchAccess {
    /// Whether `GM_ONLY` documents, secret memories, NPC dossiers, and hidden clocks are visible.
    pub can_see_secrets: bool,
    /// Whether delete/manage affordances (`can_delete`) should be exposed to the caller.
    pub can_manage: bool,
}

impl OmnisearchAccess {
    /// Strict player/AI-player access mask (no GM secrets, no delete affordances).
    #[must_use]
    pub const fn player() -> Self {
        Self {
            can_see_secrets: false,
            can_manage: false,
        }
    }

    /// Derives [`OmnisearchAccess`] from [`SessionAccess`] and the `?spoiler_shield=` flag.
    #[must_use]
    pub fn from_session_access(access: &SessionAccess, spoiler_shield: bool) -> Self {
        Self {
            can_see_secrets: access.can_view_gm_secrets(spoiler_shield),
            can_manage: access.can_manage_gm_table,
        }
    }
}

/// Borrowed per-request snapshot shared across all [`OmnisearchProvider`] sources.
pub struct OmnisearchContext<'a> {
    pub state: &'a SignalingAppState,
    pub session_id: &'a str,
    pub campaign_tag: &'a str,
    pub session_owner_user_id: Option<&'a str>,
    pub caller_user_id: Option<&'a str>,
    pub access: OmnisearchAccess,
    pub scope: OmnisearchScope,
    pub query: &'a KeywordQuery,
    pub roster: &'a [Participant],
    pub gm_docs: &'a [GmDocumentRecord],
    pub gm_memories: &'a [GmMemoryNoteRecord],
    pub combat_tracker: &'a CombatTrackerState,
    pub active_map: Option<&'a GmMapUpdateRequest>,
}

/// Modular source adapter contributing ranked [`GmLookupHit`]s into Unified Omnisearch.
pub trait OmnisearchProvider: Send + Sync {
    /// Returns `true` when this source matches `ctx.scope`.
    fn matches_scope(&self, scope: OmnisearchScope) -> bool;

    /// Collects matching [`GmLookupHit`] records into `hits`.
    fn collect<'a>(
        &'a self,
        ctx: &'a OmnisearchContext<'a>,
        hits: &'a mut Vec<GmLookupHit>,
    ) -> impl std::future::Future<Output = ()> + Send + 'a;
}

struct RulesBookProvider;
struct GmDocsProvider;
struct GmMemoriesProvider;
struct CharacterSheetsProvider;
struct CombatAndMapProvider;
struct CampaignLoreProvider;
struct SessionNpcsProvider;
struct WorldLedgerProvider;

impl OmnisearchProvider for RulesBookProvider {
    fn matches_scope(&self, scope: OmnisearchScope) -> bool {
        matches!(scope, OmnisearchScope::All | OmnisearchScope::RulesBook)
    }

    async fn collect<'a>(&'a self, ctx: &'a OmnisearchContext<'a>, hits: &'a mut Vec<GmLookupHit>) {
        let rule_query = if ctx.query.raw.is_empty() {
            "cascade"
        } else {
            ctx.query.raw.as_str()
        };
        for r in satya_rules_book::search_rules_book(rule_query, 5) {
            let excerpt: String = r.snippet.chars().take(360).collect();
            hits.push(GmLookupHit {
                source_kind: GmLookupSourceKind::RulesBook,
                item_id: r.chapter_id,
                title: format!("{} — {}", r.chapter_title, r.section_heading),
                subtitle: format!("Rules Book ({})", r.relative_path),
                snippet: excerpt,
                is_persistent: true,
                score: r.score + 15,
                section_anchor: Some(satya_rules_book::slugify_heading(&r.section_heading)),
                can_delete: false,
                is_campaign_default: true,
                ..Default::default()
            });
        }
    }
}

impl OmnisearchProvider for GmDocsProvider {
    fn matches_scope(&self, scope: OmnisearchScope) -> bool {
        matches!(scope, OmnisearchScope::All | OmnisearchScope::GmDocuments)
    }

    async fn collect<'a>(&'a self, ctx: &'a OmnisearchContext<'a>, hits: &'a mut Vec<GmLookupHit>) {
        for doc in ctx.gm_docs {
            if !ctx.access.can_see_secrets
                && Some(doc.uploader_user_id.as_str()) != ctx.caller_user_id
            {
                continue;
            }
            let sc = ctx.query.score(&doc.title, &doc.sanitized_content);
            if sc > 0 {
                let is_default_doc = is_campaign_default_id(&doc.doc_id);
                hits.push(GmLookupHit {
                    source_kind: GmLookupSourceKind::GmDocument,
                    item_id: doc.doc_id.clone(),
                    title: doc.title.clone(),
                    subtitle: format!(
                        "GM Doc by {} · {} chars{}",
                        doc.uploader_display_name,
                        doc.char_count,
                        if doc.is_persistent {
                            " · Persistent"
                        } else {
                            ""
                        }
                    ),
                    snippet: doc.sanitized_content.chars().take(420).collect(),
                    is_persistent: doc.is_persistent,
                    score: sc + 20,
                    section_anchor: None,
                    can_delete: !is_default_doc
                        && (ctx.access.can_manage
                            || Some(doc.uploader_user_id.as_str()) == ctx.caller_user_id),
                    is_campaign_default: is_default_doc,
                    ..Default::default()
                });
            }
        }
    }
}

impl OmnisearchProvider for GmMemoriesProvider {
    fn matches_scope(&self, scope: OmnisearchScope) -> bool {
        matches!(scope, OmnisearchScope::All | OmnisearchScope::GmMemories)
    }

    async fn collect<'a>(&'a self, ctx: &'a OmnisearchContext<'a>, hits: &'a mut Vec<GmLookupHit>) {
        if !ctx.access.can_see_secrets {
            return;
        }
        for mem in ctx.gm_memories {
            let sc = ctx.query.score(&mem.title, &mem.content);
            if sc > 0 {
                let is_default_mem = is_campaign_default_id(&mem.memory_id);
                hits.push(GmLookupHit {
                    source_kind: GmLookupSourceKind::GmMemory,
                    item_id: mem.memory_id.clone(),
                    title: mem.title.clone(),
                    subtitle: format!(
                        "GM Memory [{}] by {}{}",
                        mem.category.as_str(),
                        mem.author_display_name,
                        if mem.is_pinned { " · Pinned" } else { "" }
                    ),
                    snippet: mem.content.chars().take(420).collect(),
                    is_persistent: mem.is_persistent,
                    score: sc + if mem.is_pinned { 35 } else { 25 },
                    section_anchor: None,
                    can_delete: !is_default_mem && ctx.access.can_manage,
                    is_campaign_default: is_default_mem,
                    ..Default::default()
                });
            }
        }
    }
}

impl OmnisearchProvider for CharacterSheetsProvider {
    fn matches_scope(&self, scope: OmnisearchScope) -> bool {
        matches!(scope, OmnisearchScope::All | OmnisearchScope::Characters)
    }

    async fn collect<'a>(&'a self, ctx: &'a OmnisearchContext<'a>, hits: &'a mut Vec<GmLookupHit>) {
        let sheets = ctx
            .state
            .auth
            .load_session_characters_from_db(ctx.session_id, ctx.roster)
            .await;
        for ch in sheets {
            if !ctx.access.can_see_secrets && Some(ch.owner_user_id.as_str()) != ctx.caller_user_id
            {
                continue;
            }
            let top_skills: Vec<String> = ch
                .skills
                .iter()
                .map(|(k, v)| format!("{k} N={v}"))
                .take(8)
                .collect();
            let summary = format!(
                "Role: {} | Origin: {} | SPD={} FOR={} DEX={} INS={} FOC={} | Fatigue={} WoundShock={} | Skills: {} | Notes: {}",
                ch.callsign_or_role,
                ch.origin_label,
                ch.characteristics.spd,
                ch.characteristics.for_stat,
                ch.characteristics.dex,
                ch.characteristics.ins,
                ch.characteristics.foc,
                ch.fatigue_level,
                ch.wound_shock_index,
                top_skills.join(", "),
                ch.notes.as_deref().unwrap_or("none")
            );
            let sc = ctx.query.score(&ch.character_name, &summary);
            if sc > 0 {
                hits.push(GmLookupHit {
                    source_kind: GmLookupSourceKind::CharacterSheet,
                    item_id: ch.character_id.clone(),
                    title: format!("{} ({})", ch.character_name, ch.callsign_or_role),
                    subtitle: format!("Character Sheet · {:?}", ch.verification_status),
                    snippet: summary,
                    is_persistent: true,
                    score: sc + 22,
                    section_anchor: None,
                    can_delete: false,
                    is_campaign_default: false,
                    ..Default::default()
                });
            }
        }
    }
}

impl OmnisearchProvider for CombatAndMapProvider {
    fn matches_scope(&self, scope: OmnisearchScope) -> bool {
        matches!(
            scope,
            OmnisearchScope::All | OmnisearchScope::CombatTracker | OmnisearchScope::TacticalMap
        )
    }

    async fn collect<'a>(&'a self, ctx: &'a OmnisearchContext<'a>, hits: &'a mut Vec<GmLookupHit>) {
        let include_combat = matches!(
            ctx.scope,
            OmnisearchScope::All | OmnisearchScope::CombatTracker
        );
        let include_map = matches!(
            ctx.scope,
            OmnisearchScope::All | OmnisearchScope::TacticalMap
        );

        if include_combat {
            let visible_tracker =
                satya_session_store::AuthAndSessionManager::filter_combat_tracker_for_viewer(
                    ctx.combat_tracker,
                    ctx.active_map,
                    ctx.access.can_see_secrets,
                );
            let combat_summary = format!(
                "Window {} · Tick {} ({:.2}s) | Active: {} | Combatants: {}",
                visible_tracker.round,
                visible_tracker.tick,
                f64::from(visible_tracker.tick) * 0.25,
                visible_tracker.combat_active,
                visible_tracker
                    .combatants
                    .iter()
                    .map(|c| format!(
                        "{} (OODA {}, Next @ Tick {}, Stance: {})",
                        c.display_name,
                        c.ooda_score,
                        c.next_action_tick,
                        c.active_stance.as_deref().unwrap_or("STABILITY")
                    ))
                    .collect::<Vec<_>>()
                    .join("; ")
            );
            let sc = ctx
                .query
                .score("Combat Tracker Initiative Tick Timeline", &combat_summary);
            if sc > 0 || ctx.scope == OmnisearchScope::CombatTracker {
                hits.push(GmLookupHit {
                    source_kind: GmLookupSourceKind::CombatTracker,
                    item_id: format!("combat_{}", ctx.session_id),
                    title: format!(
                        "Combat Tracker — Window {} · Tick {}",
                        visible_tracker.round, visible_tracker.tick
                    ),
                    subtitle: format!(
                        "{} Combatants on Timeline",
                        visible_tracker.combatants.len()
                    ),
                    snippet: combat_summary,
                    is_persistent: true,
                    score: sc.max(15),
                    section_anchor: None,
                    can_delete: false,
                    is_campaign_default: false,
                    ..Default::default()
                });
            }
        }

        if include_map && let Some(map) = ctx.active_map {
            let tok_str = map
                .tokens
                .iter()
                .filter(|t| ctx.access.can_see_secrets || t.visibility != MessageVisibility::GmOnly)
                .map(|t| format!("{} at ({},{})", t.label, t.x, t.y))
                .collect::<Vec<_>>()
                .join(", ");
            let map_summary = format!(
                "Map: {} ({}x{}) | Tokens: {} | Notes: {}",
                map.title,
                map.grid_width,
                map.grid_height,
                if tok_str.is_empty() { "none" } else { &tok_str },
                if ctx.access.can_see_secrets {
                    map.notes.as_deref().unwrap_or("none")
                } else {
                    "none"
                }
            );
            let map_sc = ctx.query.score(&map.title, &map_summary);
            if map_sc > 0 || ctx.scope == OmnisearchScope::TacticalMap {
                hits.push(GmLookupHit {
                    source_kind: GmLookupSourceKind::TacticalMap,
                    item_id: map.map_id.clone(),
                    title: format!("Tactical Map — {}", map.title),
                    subtitle: format!("{}x{} Grid", map.grid_width, map.grid_height),
                    snippet: map_summary,
                    is_persistent: false,
                    score: map_sc.max(15),
                    section_anchor: None,
                    can_delete: false,
                    is_campaign_default: false,
                    ..Default::default()
                });
            }
        }
    }
}

impl OmnisearchProvider for CampaignLoreProvider {
    fn matches_scope(&self, scope: OmnisearchScope) -> bool {
        matches!(
            scope,
            OmnisearchScope::All | OmnisearchScope::CampaignLore | OmnisearchScope::GmDocuments
        )
    }

    async fn collect<'a>(&'a self, ctx: &'a OmnisearchContext<'a>, hits: &'a mut Vec<GmLookupHit>) {
        let (pack_name, pack) = resolve_campaign_pack_spec(Some(ctx.state.campaign_pack.as_str()));
        let root = campaign_workspace_root();
        for rel_dir in &pack.lore_dirs {
            let mut md_files = Vec::new();
            collect_markdown_files(&root.join(rel_dir), &mut md_files);
            for path in md_files {
                let Ok(content) = std::fs::read_to_string(&path) else {
                    continue;
                };
                let rel_label = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                for (sec_idx, section) in content.split("\n## ").enumerate() {
                    let body = if sec_idx == 0 {
                        section.trim().to_string()
                    } else {
                        format!("## {}", section.trim())
                    };
                    if body.is_empty()
                        || (!ctx.access.can_see_secrets
                            && !is_public_campaign_lore(&rel_label, &body))
                    {
                        continue;
                    }
                    let heading = body
                        .lines()
                        .next()
                        .unwrap_or(&rel_label)
                        .trim_start_matches('#')
                        .trim();
                    let score = ctx.query.score(heading, &body);
                    if score > 0 {
                        hits.push(GmLookupHit {
                            source_kind: GmLookupSourceKind::CampaignLore,
                            item_id: format!("{rel_label}#{sec_idx}"),
                            title: heading.to_string(),
                            subtitle: format!("Campaign Lore ({pack_name}) · {rel_label}"),
                            snippet: body.chars().take(420).collect(),
                            is_persistent: true,
                            score,
                            section_anchor: Some(satya_rules_book::slugify_heading(heading)),
                            can_delete: false,
                            is_campaign_default: true,
                            ..Default::default()
                        });
                    }
                }
            }
        }
    }
}

impl OmnisearchProvider for SessionNpcsProvider {
    fn matches_scope(&self, scope: OmnisearchScope) -> bool {
        matches!(
            scope,
            OmnisearchScope::All
                | OmnisearchScope::SessionNpcs
                | OmnisearchScope::Characters
                | OmnisearchScope::CampaignLore
        )
    }

    async fn collect<'a>(&'a self, ctx: &'a OmnisearchContext<'a>, hits: &'a mut Vec<GmLookupHit>) {
        let is_gm = ctx.access.can_see_secrets;
        let (pack_name, _) = resolve_campaign_pack_spec(Some(ctx.state.campaign_pack.as_str()));
        let db_npcs: Vec<SessionNpcEntry> = query_session_npc_rows(
            ctx.state.auth.db_pool(),
            ctx.session_id,
            ctx.session_owner_user_id,
            is_gm,
        )
        .await
        .unwrap_or_default();

        // Single deduplication pass dropping redundant `mem_<npc>` / `mem_npc_<name>` memory hits.
        let db_npc_ids: BTreeSet<String> = db_npcs.iter().map(|n| n.character_id.clone()).collect();
        let db_npc_names: BTreeSet<String> = db_npcs
            .iter()
            .map(|n| n.character_name.trim().to_ascii_lowercase())
            .filter(|n| !n.is_empty())
            .collect();
        hits.retain(|h| {
            if h.source_kind != GmLookupSourceKind::GmMemory {
                return true;
            }
            if let Some(npc_id) = h.item_id.strip_prefix("mem_")
                && db_npc_ids.contains(npc_id)
            {
                return false;
            }
            if h.item_id.starts_with("mem_npc_")
                && let Some(npc_name) = extract_npc_name_from_memory_title(&h.title)
                && db_npc_names.contains(&npc_name)
            {
                return false;
            }
            true
        });

        let starter_npcs = crate::campaign_lore::load_pack_starter_npcs(
            Some(ctx.state.campaign_pack.as_str()),
            is_gm,
        );
        let mut seen_ids = HashSet::new();
        let mut seen_names = HashSet::new();
        for (is_db, npc) in db_npcs
            .into_iter()
            .map(|n| (true, n))
            .chain(starter_npcs.into_iter().map(|n| (false, n)))
        {
            let norm_name = npc.character_name.trim().to_ascii_lowercase();
            if !seen_ids.insert(npc.character_id.clone())
                || (!norm_name.is_empty() && !seen_names.insert(norm_name))
            {
                continue;
            }
            let searchable = format!(
                "{} {} {} {} {} {}",
                npc.callsign_or_role,
                npc.faction_id.as_deref().unwrap_or(""),
                npc.disposition.as_deref().unwrap_or(""),
                npc.public_summary,
                npc.immediate_agenda.as_deref().unwrap_or(""),
                npc.gm_secret_dossier.as_deref().unwrap_or(""),
            );
            let base_score = ctx.query.score(&npc.character_name, &searchable);
            if base_score > 0 {
                let score = if is_db { base_score + 24 } else { base_score };
                let kind_prefix = if is_db {
                    "Session NPC".to_string()
                } else {
                    format!("Campaign NPC ({pack_name} · Not Loaded)")
                };
                let mut snippet = npc.public_summary.clone();
                if is_gm && let Some(agenda) = &npc.immediate_agenda {
                    snippet.push_str(&format!("\nAgenda: {agenda}"));
                }
                if is_gm && let Some(dossier) = &npc.gm_secret_dossier {
                    snippet.push_str(&format!("\n{dossier}"));
                }
                hits.push(GmLookupHit {
                    source_kind: GmLookupSourceKind::SessionNpc,
                    item_id: npc.character_id.clone(),
                    title: npc.character_name.clone(),
                    subtitle: format!(
                        "{kind_prefix} · {} · {}",
                        npc.callsign_or_role, npc.apparent_condition
                    ),
                    snippet: snippet.chars().take(420).collect(),
                    is_persistent: is_db && npc.is_persistent,
                    score,
                    section_anchor: None,
                    can_delete: is_db && ctx.access.can_manage,
                    is_campaign_default: !is_db,
                    is_unloaded_campaign_npc: !is_db,
                });
            }
        }
    }
}

impl OmnisearchProvider for WorldLedgerProvider {
    fn matches_scope(&self, scope: OmnisearchScope) -> bool {
        matches!(
            scope,
            OmnisearchScope::All | OmnisearchScope::CampaignLore | OmnisearchScope::WorldClocks
        )
    }

    async fn collect<'a>(&'a self, ctx: &'a OmnisearchContext<'a>, hits: &'a mut Vec<GmLookupHit>) {
        let is_gm = ctx.access.can_see_secrets;
        let raw_ledger =
            get_or_init_world_ledger(&ctx.state.auth, &ctx.state.campaign_pack, ctx.session_id)
                .await;
        let ledger = filter_world_ledger_for_viewer(&raw_ledger, is_gm);
        for clock in &ledger.faction_clocks {
            let mut body = format!(
                "{} {}/{} standing {:+} {}",
                clock.faction_id,
                clock.progress,
                clock.segments,
                clock.party_standing,
                clock.public_rumor
            );
            if is_gm && let Some(agenda) = &clock.gm_secret_agenda {
                body.push_str(&format!(" Agenda: {agenda}"));
            }
            let title = format!("{} — {}", clock.faction_name, clock.clock_title);
            let mut score = ctx.query.score(&title, &body);
            if ctx.scope == OmnisearchScope::WorldClocks
                && score == 0
                && ctx.query.lowered.is_empty()
            {
                score = 5;
            }
            if score > 0 {
                let mut snippet = format!(
                    "Progress: {}/{} · Party Standing: {:+}\nRumor: {}",
                    clock.progress, clock.segments, clock.party_standing, clock.public_rumor
                );
                if is_gm && let Some(agenda) = &clock.gm_secret_agenda {
                    snippet.push_str(&format!("\nGM Secret Agenda: {agenda}"));
                }
                hits.push(GmLookupHit {
                    source_kind: GmLookupSourceKind::CampaignLore,
                    item_id: format!("faction-clock:{}", clock.faction_id),
                    title,
                    subtitle: format!(
                        "Faction Clock ({}/{}) · Standing {:+}",
                        clock.progress, clock.segments, clock.party_standing
                    ),
                    snippet: snippet.chars().take(420).collect(),
                    is_persistent: true,
                    score,
                    section_anchor: None,
                    can_delete: false,
                    is_campaign_default: true,
                    ..Default::default()
                });
            }
        }

        let heat_title = format!(
            "Operational Heat {}/10 ({})",
            ledger.operational_heat, ledger.heat_tier_code
        );
        let heat_body = format!(
            "operational heat jurisdiction {} {} {} black market police delta_ext {}",
            ledger.active_economic_tier.as_str(),
            ledger.active_zoning.as_str(),
            ledger.jurisdiction_response_profile,
            ledger.heat_description
        );
        let mut heat_score = ctx.query.score(&heat_title, &heat_body);
        if ctx.scope == OmnisearchScope::WorldClocks
            && heat_score == 0
            && ctx.query.lowered.is_empty()
        {
            heat_score = 5;
        }
        if heat_score > 0 {
            hits.push(GmLookupHit {
                source_kind: GmLookupSourceKind::CampaignLore,
                item_id: "world-operational-heat".to_string(),
                title: heat_title,
                subtitle: "World Ledger · Jurisdiction & Heat".to_string(),
                snippet: format!(
                    "Tier: {} ({}) · Public Delta_ext: {:+} · Accounts Frozen: {} · Black Market Delta_ext: {:+}\nResponse: {}",
                    ledger.active_economic_tier.as_str(),
                    ledger.active_zoning.as_str(),
                    ledger.heat_public_check_delta_ext,
                    ledger.legal_bank_accounts_frozen,
                    ledger.black_market_delta_ext_mod,
                    ledger.jurisdiction_response_profile
                )
                .chars()
                .take(420)
                .collect(),
                is_persistent: true,
                score: heat_score,
                section_anchor: None,
                can_delete: false,
                is_campaign_default: true,
                ..Default::default()
            });
        }
    }
}

/// Runs unified Omnisearch across all 8 authoritative Satya sources, applies Spoiler-Shield /
/// RBAC filtering, deduplicates `mem_<npc>` notes against `session_npcs`, sorts descending by
/// score (then ascending by title), and truncates once to [`MAX_OMNISEARCH_HITS`].
pub async fn run_omnisearch(
    state: &SignalingAppState,
    session_id: &str,
    caller: &CallerIdentity,
    access: OmnisearchAccess,
    query: &str,
    scope_raw: &str,
) -> Result<GmOmnisearchResponse, ApiError> {
    let sid = session_id.trim();
    let scope = OmnisearchScope::parse_loose(scope_raw);
    let parsed_query = KeywordQuery::parse(query);
    let caller_user_id = caller.human().map(|u| u.user_id.as_str());

    let (campaign_tag, session_owner_uid, roster, gm_docs, gm_memories, combat_tracker, active_map) = {
        let guard = state.auth.sessions.read().await;
        if let Some(session) = guard.get(sid) {
            let roster_vec: Vec<Participant> = session.roster.values().cloned().collect();
            if let Some(uid) = caller_user_id
                && !session.roster.contains_key(uid)
            {
                return Err(ApiError::forbidden(format!(
                    "Caller is not in session '{sid}'"
                )));
            }
            (
                session.campaign_tag.clone(),
                session.host_user_id.clone(),
                roster_vec,
                session.gm_documents.clone(),
                session.gm_memories.clone(),
                session.combat_tracker.clone(),
                session.active_map.clone(),
            )
        } else if caller_user_id.is_none() && access.can_see_secrets {
            drop(guard);
            let Some((host_uid, saved_ctag)) =
                state.auth.load_saved_session_owner_and_tag(sid).await
            else {
                return Err(ApiError::not_found(format!(
                    "Session '{sid}' does not exist"
                )));
            };
            let docs = state
                .auth
                .load_persistent_gm_docs_from_db(sid, Some(&host_uid))
                .await;
            let mems = state
                .auth
                .load_persistent_gm_memories_from_db(sid, Some(&host_uid))
                .await;
            let tracker = state.auth.load_or_init_combat_tracker(sid, &[]).await;
            (saved_ctag, host_uid, Vec::new(), docs, mems, tracker, None)
        } else {
            return Err(ApiError::not_found(format!(
                "Session '{sid}' does not exist"
            )));
        }
    };

    let ctx = OmnisearchContext {
        state,
        session_id: sid,
        campaign_tag: &campaign_tag,
        session_owner_user_id: Some(session_owner_uid.as_str()),
        caller_user_id,
        access,
        scope,
        query: &parsed_query,
        roster: &roster,
        gm_docs: &gm_docs,
        gm_memories: &gm_memories,
        combat_tracker: &combat_tracker,
        active_map: active_map.as_ref(),
    };

    let mut hits = Vec::new();
    if RulesBookProvider.matches_scope(scope) {
        RulesBookProvider.collect(&ctx, &mut hits).await;
    }
    if GmDocsProvider.matches_scope(scope) {
        GmDocsProvider.collect(&ctx, &mut hits).await;
    }
    if GmMemoriesProvider.matches_scope(scope) {
        GmMemoriesProvider.collect(&ctx, &mut hits).await;
    }
    if CharacterSheetsProvider.matches_scope(scope) {
        CharacterSheetsProvider.collect(&ctx, &mut hits).await;
    }
    if CombatAndMapProvider.matches_scope(scope) {
        CombatAndMapProvider.collect(&ctx, &mut hits).await;
    }
    if CampaignLoreProvider.matches_scope(scope) {
        CampaignLoreProvider.collect(&ctx, &mut hits).await;
    }
    if SessionNpcsProvider.matches_scope(scope) {
        SessionNpcsProvider.collect(&ctx, &mut hits).await;
    }
    if WorldLedgerProvider.matches_scope(scope) {
        WorldLedgerProvider.collect(&ctx, &mut hits).await;
    }

    hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.title.cmp(&b.title)));
    hits.truncate(MAX_OMNISEARCH_HITS);

    Ok(GmOmnisearchResponse {
        session_id: sid.to_string(),
        campaign_tag,
        query: parsed_query.raw,
        scope: scope.code().to_string(),
        hits,
    })
}
