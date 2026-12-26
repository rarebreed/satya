//! Persistent GM Memories CRUD, Scenario & Campaign Director, & Combat Simulator (`#notebook-pane-docs`).

use crate::wasm_client::chat_and_ttrpg::append_system_notice;
use crate::wasm_client::combat_tracker::satya_set_combat_mode;
use crate::wasm_client::dom::{
    active_session_and_token_or_feedback, escape_html, fetch_json, format_vault_item_actions_html,
    input_checked, input_value, local_storage_get, local_storage_set, select_value, set_display,
    set_feedback, set_html, set_input_value, set_select_value, set_text,
};
use crate::wasm_client::gm_docs::format_gm_documents_list_html;
pub use crate::wasm_client::gm_omnisearch::*;
use crate::wasm_client::map_3d::{apply_incoming_map_update, request_session_map_post, with_map_ui};
use crate::wasm_client::notebook::satya_select_notebook_tab;
use crate::wasm_client::state::{with_state, with_state_mut};
use satya_schema::{
    BeatPacingMode, CombatBeatPolicy, GenerateNpcRequest, GenerateNpcResponse,
    GenerateSessionMapRequest, GmMemoryCategory, GmMemoryNoteRecord, ParticipantKind,
    ScenarioDialId, ScenarioDirectorConfig, ScenarioFlowMode, ScenarioPreset,
    SessionGmMemoriesResponse, ToggleGmDocumentPersistenceRequest, UpdateCombatTrackerRequest,
    UpsertGmMemoryRequest, is_campaign_default_id,
};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;

const STORAGE_KEY_SCENARIO_DIRECTOR: &str = "satya_scenario_director_config";

/// Formats the HTML list of persistent and session GM memory notes for `#gm-memories-list`.
pub fn format_gm_memories_list_html(memories: &[GmMemoryNoteRecord]) -> String {
    if memories.is_empty() {
        return r#"<span class="pill pill-muted">No persistent GM memory notes saved for this campaign/session yet.</span>"#.to_string();
    }
    let show_controls = crate::wasm_client::gm_docs::viewer_can_manage_gm_vault();
    memories
        .iter()
        .map(|m| {
            let pin_badge = if m.is_pinned {
                r#" <span class="pill pill-active" title="Pinned into AI GM active context header">Pinned to AI GM</span>"#
            } else {
                ""
            };
            let is_default = is_campaign_default_id(&m.memory_id);
            let persist_badge = if is_default {
                r#" <span class="pill pill-muted">Campaign Default</span>"#.to_string()
            } else if m.is_persistent {
                format!(
                    r#" <span class="pill pill-iggy">Persistent ({})</span>"#,
                    escape_html(&m.campaign_tag)
                )
            } else {
                r#" <span class="pill pill-muted">Session-Only</span>"#.to_string()
            };
            let controls_html = if show_controls && !is_default {
                format_vault_item_actions_html(
                    Some("satyaToggleGmMemoryPersistence"),
                    Some("satyaDeleteGmMemory"),
                    &m.memory_id,
                    m.is_persistent,
                    "btn-chip",
                    "btn-chip btn-chip-danger",
                    "Delete",
                )
            } else {
                String::new()
            };
            format!(
                r#"<div class="gm-doc-card">
                    <div class="gm-doc-header">
                        <strong>[{}] {}</strong>
                        <div class="btn-row-compact">
                            {pin_badge}{persist_badge}
                            {controls_html}
                        </div>
                    </div>
                    <div class="subtitle">Recorded by <strong>{}</strong></div>
                    <pre class="gm-doc-body">{}</pre>
                </div>"#,
                escape_html(m.category.as_str()),
                escape_html(&m.title),
                escape_html(&m.author_display_name),
                escape_html(&m.content)
            )
        })
        .collect::<Vec<_>>()
        .join("")
}

pub(crate) fn sync_local_gm_memories_dom(memories: &[GmMemoryNoteRecord]) {
    set_html("gm-memories-list", &format_gm_memories_list_html(memories));
    set_text(
        "gm-memories-count-pill",
        &format!("{} GM Memories", memories.len()),
    );
}

/// Creates or updates a persistent GM memory note via `POST /api/sessions/:session_id/memories`.
#[wasm_bindgen]
pub fn satya_submit_gm_memory() {
    if !crate::wasm_client::gm_docs::viewer_can_manage_gm_vault() {
        set_feedback(
            "gm-doc-feedback",
            "Only the Game Master or solo Host can create or edit GM memory notes.",
            true,
        );
        return;
    }
    spawn_local(async move {
        let Some((sid, tok)) = active_session_and_token_or_feedback(
            "gm-doc-feedback",
            "Join or create an active session first before saving a GM memory note.",
        ) else {
            return;
        };
        let title = input_value("gm-memory-title").trim().to_string();
        let content = input_value("gm-memory-content").trim().to_string();
        let category = GmMemoryCategory::parse_loose(&select_value("gm-memory-category"));
        let is_pinned = input_checked("gm-memory-pinned");
        let is_persistent = input_checked("gm-memory-persistent");
        let ctag_raw = input_value("gm-doc-campaign-tag").trim().to_string();

        let req = UpsertGmMemoryRequest {
            memory_id: None,
            campaign_tag: if ctag_raw.is_empty() {
                None
            } else {
                Some(ctag_raw)
            },
            category,
            title,
            content,
            is_pinned,
            is_persistent,
        };
        let url = format!("/api/sessions/{sid}/memories");
        match fetch_json::<_, GmMemoryNoteRecord>("POST", &url, Some(&tok), Some(&req)).await {
            Ok(mem) => {
                set_input_value("gm-memory-content", "");
                set_feedback(
                    "gm-doc-feedback",
                    &format!(
                        "Saved GM memory note '{}' [{}].",
                        mem.title,
                        mem.category.as_str()
                    ),
                    false,
                );
                satya_refresh_gm_memories();
                refresh_gm_omnisearch_if_active();
            }
            Err(err) => set_feedback("gm-doc-feedback", &err, true),
        }
    });
}

/// Toggles `is_persistent` on a GM memory note via `POST /api/sessions/:session_id/memories/:memory_id/persist`.
#[wasm_bindgen]
pub fn satya_toggle_gm_memory_persistence(memory_id: String, is_persistent: bool) {
    if !crate::wasm_client::gm_docs::viewer_can_manage_gm_vault() {
        set_feedback(
            "gm-doc-feedback",
            "Only the Game Master or solo Host can change GM memory persistence.",
            true,
        );
        return;
    }
    let Some((sid, tok)) = active_session_and_token_or_feedback("", "") else {
        let updated = with_state_mut(|st| {
            let mut label = None;
            if let Some(mem) = st.gm_memories.iter_mut().find(|m| m.memory_id == memory_id) {
                mem.is_persistent = is_persistent;
                label = Some(mem.title.clone());
            }
            if let Some(npc_id) = memory_id.strip_prefix("mem_")
                && let Some(npc) = st
                    .session_npcs
                    .iter_mut()
                    .find(|n| n.character_id == npc_id)
            {
                npc.is_persistent = is_persistent;
            }
            (st.gm_memories.clone(), label)
        });
        sync_local_gm_memories_dom(&updated.0);
        crate::wasm_client::npcs::render_npcs_tab_dom();
        if let Some(title) = updated.1 {
            set_feedback(
                "gm-doc-feedback",
                &format!(
                    "Updated '{title}': {}",
                    if is_persistent {
                        "Marked Persistent in GM Vault"
                    } else {
                        "Set to Session-Only"
                    }
                ),
                false,
            );
        }
        refresh_gm_omnisearch_if_active();
        return;
    };

    spawn_local(async move {
        let ctag = input_value("gm-doc-campaign-tag").trim().to_string();
        let req = ToggleGmDocumentPersistenceRequest {
            is_persistent,
            campaign_tag: if ctag.is_empty() { None } else { Some(ctag) },
        };
        let url = format!("/api/sessions/{sid}/memories/{memory_id}/persist");
        match fetch_json::<_, GmMemoryNoteRecord>("POST", &url, Some(&tok), Some(&req)).await {
            Ok(mem) => {
                set_feedback(
                    "gm-doc-feedback",
                    &format!(
                        "Updated '{}': {}",
                        mem.title,
                        if mem.is_persistent {
                            "Marked Persistent in GM Vault"
                        } else {
                            "Set to Session-Only"
                        }
                    ),
                    false,
                );
                satya_refresh_gm_memories();
                crate::wasm_client::npcs::satya_refresh_npcs_tab();
                refresh_gm_omnisearch_if_active();
            }
            Err(err) => set_feedback("gm-doc-feedback", &err, true),
        }
    });
}

/// Deletes a `GM_ONLY` document via `DELETE /api/sessions/:session_id/docs/:doc_id`.
#[wasm_bindgen]
pub fn satya_delete_gm_document(doc_id: String) {
    if is_campaign_default_id(&doc_id) {
        set_feedback(
            "gm-doc-feedback",
            "Built-in campaign default documents cannot be deleted.",
            true,
        );
        return;
    }
    let can_delete = crate::wasm_client::state::with_state(|st| {
        let uploader = st
            .gm_documents
            .iter()
            .find(|d| d.doc_id == doc_id)
            .map(|d| d.uploader_user_id.as_str())
            .unwrap_or("");
        crate::wasm_client::gm_docs::viewer_can_manage_gm_doc(
            st.session_id.as_deref(),
            st.self_participant.as_ref(),
            &st.roster,
            uploader,
        )
    });
    if !can_delete {
        set_feedback(
            "gm-doc-feedback",
            "Only the Game Master, Solo Co-GM, or original document uploader can delete this document.",
            true,
        );
        return;
    }
    let apply_local = |id: &str| {
        let docs = with_state_mut(|st| {
            st.gm_documents.retain(|d| d.doc_id != id);
            st.gm_documents.clone()
        });
        set_html("gm-docs-list", &format_gm_documents_list_html(&docs));
        set_text("gm-docs-count-pill", &format!("{} GM Docs", docs.len()));
        close_archivist_modal_if_matching(id);
        refresh_gm_omnisearch_if_active();
    };

    let Some((sid, tok)) = active_session_and_token_or_feedback("", "") else {
        apply_local(&doc_id);
        set_feedback("gm-doc-feedback", "Deleted GM_ONLY document.", false);
        return;
    };

    spawn_local(async move {
        let url = format!("/api/sessions/{sid}/docs/{doc_id}");
        match fetch_json::<(), serde_json::Value>("DELETE", &url, Some(&tok), None).await {
            Ok(_) => {
                apply_local(&doc_id);
                set_feedback("gm-doc-feedback", "Deleted GM_ONLY document.", false);
            }
            Err(err) => set_feedback("gm-doc-feedback", &err, true),
        }
    });
}

/// Deletes a GM memory note via `DELETE /api/sessions/:session_id/memories/:memory_id`.
#[wasm_bindgen]
pub fn satya_delete_gm_memory(memory_id: String) {
    if is_campaign_default_id(&memory_id) {
        set_feedback(
            "gm-doc-feedback",
            "Built-in campaign default notes cannot be deleted.",
            true,
        );
        return;
    }
    if !crate::wasm_client::gm_docs::viewer_can_manage_gm_vault() {
        set_feedback(
            "gm-doc-feedback",
            "Only the Game Master, Solo Co-GM, or solo Host can delete GM memory notes.",
            true,
        );
        return;
    }
    let Some((sid, tok)) = active_session_and_token_or_feedback("", "") else {
        let mems = with_state_mut(|st| {
            st.gm_memories.retain(|m| m.memory_id != memory_id);
            st.gm_memories.clone()
        });
        sync_local_gm_memories_dom(&mems);
        close_archivist_modal_if_matching(&memory_id);
        refresh_gm_omnisearch_if_active();
        return;
    };
    spawn_local(async move {
        let url = format!("/api/sessions/{sid}/memories/{memory_id}");
        match fetch_json::<(), serde_json::Value>("DELETE", &url, Some(&tok), None).await {
            Ok(_) => {
                set_feedback("gm-doc-feedback", "Deleted GM memory note.", false);
                close_archivist_modal_if_matching(&memory_id);
                satya_refresh_gm_memories();
                crate::wasm_client::npcs::satya_refresh_npcs_tab();
                refresh_gm_omnisearch_if_active();
            }
            Err(err) => set_feedback("gm-doc-feedback", &err, true),
        }
    });
}

/// Resolved tactical setup for launching a Melee or Ranged Combat Simulator session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CombatSimLaunchSpec {
    pub flow_mode: ScenarioFlowMode,
    pub combat_mode: &'static str,
    pub use_current_map: bool,
    pub sector_preset: String,
    pub map_title: String,
    pub opponent_template: String,
    pub opponent_prompt: String,
    pub measure_band: Option<String>,
    pub ranged_distance_m: Option<i32>,
    pub ranged_cover_mod: Option<i32>,
    pub initial_stance: String,
    pub zone_label: String,
    pub dx_from_player: i32,
    pub dy_from_player: i32,
}

/// Resolves arena preset, opponent archetype, and starting engagement parameters for Melee or Ranged Combat Sim.
#[must_use]
pub fn resolve_combat_sim_setup(
    flow_mode: ScenarioFlowMode,
    preset_override: &str,
    opponent_override: &str,
    range_override: &str,
) -> CombatSimLaunchSpec {
    let sim_mode = if flow_mode == ScenarioFlowMode::RangedCombatSim {
        ScenarioFlowMode::RangedCombatSim
    } else {
        ScenarioFlowMode::MeleeCombatSim
    };
    let is_ranged = sim_mode == ScenarioFlowMode::RangedCombatSim;
    let trimmed_preset = preset_override.trim();
    let use_current_map = trimmed_preset.eq_ignore_ascii_case("current_map");
    let sector_preset = if !trimmed_preset.is_empty() && !use_current_map {
        trimmed_preset.to_string()
    } else if is_ranged {
        "parking_garage".to_string()
    } else {
        "urban_back_alley".to_string()
    };
    let opponent_template = {
        let t = opponent_override.trim();
        if t.is_empty() {
            "COMBAT_SOLDIER".to_string()
        } else {
            t.to_string()
        }
    };
    let range_code = range_override.trim().to_ascii_lowercase();

    if is_ranged {
        let (ranged_distance_m, ranged_cover_mod, zone_label, dx, dy) = match range_code.as_str() {
            "ranged_close_12m" => (12, 2, "Close Firefight Lane (12m)".to_string(), 6, 1),
            "ranged_long_45m" => (45, 4, "Long Overpass Lane (45m)".to_string(), 14, 2),
            _ => (25, 2, "Mid Cover Firefight (25m)".to_string(), 10, 2),
        };
        CombatSimLaunchSpec {
            flow_mode: sim_mode,
            combat_mode: "ranged",
            use_current_map,
            sector_preset,
            map_title: "Ranged Firefight Simulator Arena".to_string(),
            opponent_template,
            opponent_prompt: "Hostile tactical rifleman armed with an HK416 5.56mm carbine and sidearm, holding cover for a Satya ranged firefight.".to_string(),
            measure_band: None,
            ranged_distance_m: Some(ranged_distance_m),
            ranged_cover_mod: Some(ranged_cover_mod),
            initial_stance: "COMBAT_SIGHTED_SHOT".to_string(),
            zone_label,
            dx_from_player: dx,
            dy_from_player: dy,
        }
    } else {
        let (measure_band, zone_label, dx, dy) = match range_code.as_str() {
            "clinch" => ("clinch".to_string(), "Clinch Brawl (0.5m)".to_string(), 1, 0),
            "outer_edge" => (
                "outer_edge".to_string(),
                "Outer Edge Footwork (3m)".to_string(),
                3,
                0,
            ),
            _ => ("pocket".to_string(), "Pocket Exchange (1.5m)".to_string(), 2, 0),
        };
        CombatSimLaunchSpec {
            flow_mode: sim_mode,
            combat_mode: "melee",
            use_current_map,
            sector_preset,
            map_title: "Melee Combat Simulator Arena".to_string(),
            opponent_template,
            opponent_prompt: "Hostile close-quarters combatant armed with a tactical knife and baton, ready for a Satya melee duel.".to_string(),
            measure_band: Some(measure_band),
            ranged_distance_m: None,
            ranged_cover_mod: None,
            initial_stance: "PROBE".to_string(),
            zone_label,
            dx_from_player: dx,
            dy_from_player: dy,
        }
    }
}

/// Inputs used to format the Scenario & Campaign Director status pill (`#scenario-dials-summary-pill`).
#[derive(Debug, Clone, Copy)]
pub struct ScenarioDirectorSummaryInput<'a> {
    pub flow_mode: ScenarioFlowMode,
    pub pacing_mode: BeatPacingMode,
    pub narrative_minutes: u32,
    pub combat_policy: CombatBeatPolicy,
    pub combat_interval_sec: u32,
    pub legacy_prob_pct: u32,
    pub legacy_interval_turns: u32,
    pub top_active_preview: &'a [String],
}

/// Formats the status summary pill text for `#scenario-dials-summary-pill`.
#[must_use]
pub fn format_scenario_director_summary(input: ScenarioDirectorSummaryInput<'_>) -> String {
    match input.flow_mode {
        ScenarioFlowMode::Disabled => {
            "Scenario Director Disabled — Pure Player-Driven / Manual Beats Only".to_string()
        }
        ScenarioFlowMode::MeleeCombatSim => {
            "Melee Combat Simulator Active — Action Mode Referee · No Story Beats".to_string()
        }
        ScenarioFlowMode::RangedCombatSim => {
            "Ranged Combat Simulator Active — Ballistic Firefight Referee · No Story Beats"
                .to_string()
        }
        ScenarioFlowMode::Hybrid | ScenarioFlowMode::ScenarioDriven | ScenarioFlowMode::FreeForm => {
            let combat_str = match input.combat_policy {
                CombatBeatPolicy::Paused => "Combat: Paused".to_string(),
                CombatBeatPolicy::StrictGameTime => {
                    format!("Combat: {}s strict", input.combat_interval_sec)
                }
            };
            let pacing_str = match input.pacing_mode {
                BeatPacingMode::GameTimeSubjective => {
                    format!(
                        "Subjective Game Time (~{}m narrative · {combat_str})",
                        input.narrative_minutes
                    )
                }
                BeatPacingMode::TurnCount => format!(
                    "Beat Odds: {}%/turn (Cap {}t · {combat_str})",
                    input.legacy_prob_pct, input.legacy_interval_turns
                ),
            };
            if input.top_active_preview.is_empty() {
                format!("{pacing_str} · All Emergent Dials Off (0%)")
            } else {
                let preview = input
                    .top_active_preview
                    .iter()
                    .take(3)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" · ");
                format!("{pacing_str} · Top: {preview}")
            }
        }
    }
}

/// Updates the percentage readouts (`#scenario-dial-val-{slug}`), visibility of mode-specific subpanels,
/// and summary pill (`#scenario-dials-summary-pill`) whenever Scenario Director controls change.
#[wasm_bindgen]
pub fn satya_update_scenario_dial_readouts() {
    let flow_mode = ScenarioFlowMode::from_code_str(&select_value("scenario-flow-mode")).unwrap_or_default();
    let pacing_mode = BeatPacingMode::from_code_str(&select_value("scenario-pacing-mode")).unwrap_or_default();
    let combat_policy =
        CombatBeatPolicy::from_code_str(&select_value("scenario-combat-beat-policy")).unwrap_or_default();

    let is_sim = flow_mode.is_combat_simulator();
    let is_disabled = flow_mode.is_director_disabled();
    set_display(
        "scenario-combat-sim-panel",
        if is_sim { "block" } else { "none" },
    );
    set_display(
        "scenario-director-pacing-controls",
        if is_disabled { "none" } else { "block" },
    );
    set_display(
        "scenario-director-dials-section",
        if is_disabled { "none" } else { "block" },
    );
    set_display(
        "scenario-narrative-minutes-wrap",
        if pacing_mode == BeatPacingMode::GameTimeSubjective {
            "flex"
        } else {
            "none"
        },
    );
    set_display(
        "scenario-legacy-turn-controls",
        if pacing_mode == BeatPacingMode::TurnCount {
            "grid"
        } else {
            "none"
        },
    );
    set_display(
        "scenario-combat-interval-wrap",
        if combat_policy == CombatBeatPolicy::StrictGameTime {
            "flex"
        } else {
            "none"
        },
    );

    let mut weights: Vec<(ScenarioDialId, u32)> = Vec::with_capacity(ScenarioDialId::ALL.len());
    let mut total: u32 = 0;
    for dial in ScenarioDialId::ALL {
        let id = format!("scenario-dial-{}", dial.slug());
        let w = input_value(&id)
            .parse::<u32>()
            .unwrap_or_else(|_| dial.default_weight())
            .min(100);
        total += w;
        weights.push((dial, w));
    }
    let mut top_active: Vec<String> = Vec::new();
    for (dial, w) in &weights {
        let share_pct = if total > 0 {
            (*w as f64 / total as f64) * 100.0
        } else {
            0.0
        };
        let readout_id = format!("scenario-dial-val-{}", dial.slug());
        if *w == 0 {
            set_text(&readout_id, "0 (Off)");
        } else {
            set_text(&readout_id, &format!("{w} ({share_pct:.0}%)"));
            top_active.push(format!("{}: {share_pct:.0}%", dial.label()));
        }
    }
    let prob = input_value("scenario-beat-prob")
        .parse::<u32>()
        .unwrap_or(35)
        .min(100);
    let interval = input_value("scenario-beat-interval")
        .parse::<u32>()
        .unwrap_or(3)
        .clamp(1, 20);
    let narrative_minutes = input_value("scenario-narrative-minutes")
        .parse::<u32>()
        .unwrap_or(20)
        .clamp(5, 240);
    let combat_interval_sec = input_value("scenario-combat-interval-sec")
        .parse::<u32>()
        .unwrap_or(60)
        .clamp(10, 600);
    set_text("scenario-beat-prob-val", &format!("{prob}% / turn"));
    let summary = format_scenario_director_summary(ScenarioDirectorSummaryInput {
        flow_mode,
        pacing_mode,
        narrative_minutes,
        combat_policy,
        combat_interval_sec,
        legacy_prob_pct: prob,
        legacy_interval_turns: interval,
        top_active_preview: &top_active,
    });
    set_text("scenario-dials-summary-pill", &summary);
}

/// Applies sensible Combat Simulator defaults when `#scenario-flow-mode` changes and refreshes DOM visibility.
#[wasm_bindgen]
pub fn satya_on_scenario_flow_mode_changed() {
    let flow_mode = ScenarioFlowMode::from_code_str(&select_value("scenario-flow-mode")).unwrap_or_default();
    if flow_mode == ScenarioFlowMode::MeleeCombatSim {
        if select_value("scenario-sim-start-range").starts_with("ranged_") {
            set_select_value("scenario-sim-start-range", "auto");
        }
    } else if flow_mode == ScenarioFlowMode::RangedCombatSim {
        let cur_range = select_value("scenario-sim-start-range");
        if matches!(cur_range.as_str(), "clinch" | "pocket" | "outer_edge") {
            set_select_value("scenario-sim-start-range", "auto");
        }
    }
    satya_update_scenario_dial_readouts();
}

/// Selects a Scenario Director `flow_mode` from a Quick Mode chip (`"disabled"`, `"melee_combat_sim"`, etc.).
#[wasm_bindgen]
pub fn satya_select_scenario_flow_mode(mode: String) {
    let flow_mode = ScenarioFlowMode::from_code_str(&mode).unwrap_or_default();
    set_select_value("scenario-flow-mode", flow_mode.as_str());
    satya_on_scenario_flow_mode_changed();
}

/// Applies a quick Scenario Director probability dial preset (`"balanced"`, `"combat_heavy"`,
/// `"intrigue_drama"`, or `"investigation_heist"`).
#[wasm_bindgen]
pub fn satya_apply_scenario_preset(preset: String) {
    let parsed_preset = ScenarioPreset::from_slug(&preset);
    for dial in ScenarioDialId::ALL {
        let w = dial.preset_weight(parsed_preset);
        set_input_value(&format!("scenario-dial-{}", dial.slug()), &w.to_string());
    }
    satya_update_scenario_dial_readouts();
}

/// Applies a serialized `mem-scenario-director` JSON string onto the Scenario Designer DOM controls.
pub fn apply_scenario_director_json_to_dom(raw_json: &str) {
    let Ok(cfg) = serde_json::from_str::<ScenarioDirectorConfig>(raw_json) else {
        return;
    };
    set_select_value("scenario-flow-mode", cfg.flow_mode.as_str());
    set_select_value("scenario-pacing-mode", cfg.pacing_mode.as_str());
    set_input_value(
        "scenario-narrative-minutes",
        &cfg.narrative_beat_target_minutes.clamp(5, 240).to_string(),
    );
    set_select_value("scenario-combat-beat-policy", cfg.combat_beat_policy.as_str());
    set_input_value(
        "scenario-combat-interval-sec",
        &cfg.combat_beat_interval_sec.clamp(10, 600).to_string(),
    );
    if !cfg.combat_sim_opponent_template.trim().is_empty() {
        set_select_value("scenario-sim-opponent", &cfg.combat_sim_opponent_template);
    }
    set_select_value("scenario-sim-map-preset", &cfg.combat_sim_sector_preset);
    set_input_value("scenario-premise", &cfg.campaign_premise);
    set_input_value("scenario-planned-beats", &cfg.planned_beats.join("\n"));
    let pct = (cfg.beat_probability_per_turn * 100.0)
        .round()
        .clamp(0.0, 100.0) as u32;
    set_input_value("scenario-beat-prob", &pct.to_string());
    set_input_value(
        "scenario-beat-interval",
        &cfg.beat_interval_turns.clamp(1, 20).to_string(),
    );
    for dial in ScenarioDialId::ALL {
        if let Some(w) = cfg.event_weights.get(dial.slug()) {
            let clamped = w.round().clamp(0.0, 100.0) as u32;
            set_input_value(
                &format!("scenario-dial-{}", dial.slug()),
                &clamped.to_string(),
            );
        }
    }
    satya_update_scenario_dial_readouts();
}

/// Full configuration inputs serialized into [`ScenarioDirectorConfig`].
#[derive(Debug, Clone)]
pub struct ScenarioDirectorConfigDraft<'a> {
    pub flow_mode: &'a str,
    pub pacing_mode: &'a str,
    pub narrative_beat_target_minutes: u32,
    pub combat_beat_policy: &'a str,
    pub combat_beat_interval_sec: u32,
    pub combat_sim_opponent_template: &'a str,
    pub combat_sim_sector_preset: &'a str,
    pub campaign_premise: &'a str,
    pub planned_beats_raw: &'a str,
    pub beat_prob_pct: u32,
    pub beat_interval_turns: u32,
    pub event_weights: &'a [(String, f64)],
}

/// Serializes full Scenario & Campaign Director controls into a JSON configuration string.
#[must_use]
pub fn build_scenario_director_config_json_full(draft: ScenarioDirectorConfigDraft<'_>) -> String {
    let planned_beats: Vec<String> = draft
        .planned_beats_raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(ToString::to_string)
        .collect();
    let mut weights_map = std::collections::BTreeMap::new();
    let mut player_desires = Vec::new();
    for (slug, w) in draft.event_weights {
        weights_map.insert(slug.clone(), *w);
        if *w > 0.0 {
            player_desires.push(slug.clone());
        }
    }
    let sim_opp = draft.combat_sim_opponent_template.trim();
    let cfg = ScenarioDirectorConfig {
        flow_mode: ScenarioFlowMode::from_code_str(draft.flow_mode).unwrap_or_default(),
        campaign_premise: draft.campaign_premise.trim().to_string(),
        planned_beats,
        player_desires,
        beat_probability_per_turn: (draft.beat_prob_pct.min(100) as f64) / 100.0,
        beat_interval_turns: draft.beat_interval_turns.clamp(1, 20),
        event_weights: weights_map,
        pacing_mode: BeatPacingMode::from_code_str(draft.pacing_mode).unwrap_or_default(),
        narrative_beat_target_minutes: draft.narrative_beat_target_minutes.clamp(5, 240),
        combat_beat_policy: CombatBeatPolicy::from_code_str(draft.combat_beat_policy).unwrap_or_default(),
        combat_beat_interval_sec: draft.combat_beat_interval_sec.clamp(10, 600),
        combat_sim_opponent_template: if sim_opp.is_empty() {
            "COMBAT_SOLDIER".to_string()
        } else {
            sim_opp.to_string()
        },
        combat_sim_sector_preset: draft.combat_sim_sector_preset.trim().to_string(),
    };
    serde_json::to_string(&cfg).unwrap_or_else(|_| "{}".to_string())
}

/// Serializes the core Scenario & Campaign Director UI controls into a JSON configuration string.
pub fn build_scenario_director_config_json(
    flow_mode: &str,
    campaign_premise: &str,
    planned_beats_raw: &str,
    beat_prob_pct: u32,
    beat_interval_turns: u32,
    event_weights: &[(String, f64)],
) -> String {
    build_scenario_director_config_json_full(ScenarioDirectorConfigDraft {
        flow_mode,
        pacing_mode: "game_time_subjective",
        narrative_beat_target_minutes: 20,
        combat_beat_policy: "paused",
        combat_beat_interval_sec: 60,
        combat_sim_opponent_template: "COMBAT_SOLDIER",
        combat_sim_sector_preset: "",
        campaign_premise,
        planned_beats_raw,
        beat_prob_pct,
        beat_interval_turns,
        event_weights,
    })
}

fn collect_scenario_director_json_from_dom() -> String {
    let flow_mode = select_value("scenario-flow-mode");
    let pacing_mode = select_value("scenario-pacing-mode");
    let narrative_minutes = input_value("scenario-narrative-minutes")
        .parse::<u32>()
        .unwrap_or(20)
        .clamp(5, 240);
    let combat_policy = select_value("scenario-combat-beat-policy");
    let combat_interval_sec = input_value("scenario-combat-interval-sec")
        .parse::<u32>()
        .unwrap_or(60)
        .clamp(10, 600);
    let sim_opponent = select_value("scenario-sim-opponent");
    let sim_preset = select_value("scenario-sim-map-preset");
    let premise = input_value("scenario-premise");
    let planned_raw = input_value("scenario-planned-beats");
    let prob_pct = input_value("scenario-beat-prob")
        .parse::<u32>()
        .unwrap_or(35)
        .min(100);
    let interval = input_value("scenario-beat-interval")
        .parse::<u32>()
        .unwrap_or(3)
        .clamp(1, 20);

    let mut weights = Vec::with_capacity(ScenarioDialId::ALL.len());
    for dial in ScenarioDialId::ALL {
        let slug = dial.slug();
        let w = input_value(&format!("scenario-dial-{slug}"))
            .parse::<f64>()
            .unwrap_or_else(|_| f64::from(dial.default_weight()))
            .clamp(0.0, 100.0);
        weights.push((slug.to_string(), w));
    }
    satya_update_scenario_dial_readouts();
    build_scenario_director_config_json_full(ScenarioDirectorConfigDraft {
        flow_mode: &flow_mode,
        pacing_mode: &pacing_mode,
        narrative_beat_target_minutes: narrative_minutes,
        combat_beat_policy: &combat_policy,
        combat_beat_interval_sec: combat_interval_sec,
        combat_sim_opponent_template: &sim_opponent,
        combat_sim_sector_preset: &sim_preset,
        campaign_premise: &premise,
        planned_beats_raw: &planned_raw,
        beat_prob_pct: prob_pct,
        beat_interval_turns: interval,
        event_weights: &weights,
    })
}

/// Saves the Scenario & Campaign Director configuration (`flow_mode`, `pacing_mode`, game-time targets,
/// combat policy, simulator defaults, `campaign_premise`, `planned_beats`, and all 12 `event_weights` dials)
/// to browser `localStorage` and (when in an active session) persists it as pinned GM Memory
/// `mem-scenario-director` in the SQLite GM Vault (`POST /api/sessions/:session_id/memories`).
#[wasm_bindgen]
pub fn satya_save_scenario_director_config() {
    if !crate::wasm_client::gm_docs::viewer_can_manage_gm_vault() {
        set_feedback(
            "gm-doc-feedback",
            "Only the Game Master or solo Host can save Scenario Director configuration.",
            true,
        );
        return;
    }
    let is_persistent = input_checked("scenario-persistent");
    let ctag_raw = input_value("gm-doc-campaign-tag").trim().to_string();
    let content_json = collect_scenario_director_json_from_dom();

    local_storage_set(STORAGE_KEY_SCENARIO_DIRECTOR, &content_json);

    spawn_local(async move {
        let Some((sid, tok)) = active_session_and_token_or_feedback("", "") else {
            set_feedback(
                "gm-doc-feedback",
                "Saved Scenario Director configuration & pacing settings locally (`localStorage`). Join a session to sync to the SQLite GM Vault.",
                false,
            );
            return;
        };

        let scoped_mem_id = format!("mem-scenario-director-{sid}");
        let req = UpsertGmMemoryRequest {
            memory_id: Some(scoped_mem_id.clone()),
            campaign_tag: if ctag_raw.is_empty() {
                None
            } else {
                Some(ctag_raw)
            },
            category: GmMemoryCategory::QuestHook,
            title: "Scenario Director & Campaign Pacing Guide".to_string(),
            content: content_json,
            is_pinned: true,
            is_persistent,
        };
        let url = format!("/api/sessions/{sid}/memories");
        match fetch_json::<_, GmMemoryNoteRecord>("POST", &url, Some(&tok), Some(&req)).await {
            Ok(_) => {
                set_feedback(
                    "gm-doc-feedback",
                    &format!(
                        "Saved & pinned Scenario Director configuration (`{scoped_mem_id}`) to the Campaign/Session SQLite GM Vault."
                    ),
                    false,
                );
                satya_refresh_gm_memories();
            }
            Err(err) => set_feedback("gm-doc-feedback", &err, true),
        }
    });
}

/// Launches or resets a Melee or Ranged Combat Simulator session: persists the mode, generates
/// a tactical arena map, spawns a hostile opponent NPC, activates Action Mode on the Count-Up Tick
/// clock, and triggers an AI GM tactical opening briefing when an AI GM is in the session.
#[wasm_bindgen]
pub fn satya_launch_combat_simulator() {
    if !crate::wasm_client::gm_docs::viewer_can_manage_gm_vault() {
        set_feedback(
            "gm-doc-feedback",
            "Only the Game Master or solo Host can launch the Combat Simulator.",
            true,
        );
        return;
    }
    let mut flow_mode = ScenarioFlowMode::from_code_str(&select_value("scenario-flow-mode")).unwrap_or_default();
    if !flow_mode.is_combat_simulator() {
        flow_mode = ScenarioFlowMode::MeleeCombatSim;
        set_select_value("scenario-flow-mode", flow_mode.as_str());
    }
    let spec = resolve_combat_sim_setup(
        flow_mode,
        &select_value("scenario-sim-map-preset"),
        &select_value("scenario-sim-opponent"),
        &select_value("scenario-sim-start-range"),
    );

    let is_persistent = input_checked("scenario-persistent");
    let ctag_raw = input_value("gm-doc-campaign-tag").trim().to_string();
    let content_json = collect_scenario_director_json_from_dom();
    local_storage_set(STORAGE_KEY_SCENARIO_DIRECTOR, &content_json);
    satya_set_combat_mode(spec.combat_mode.to_string());

    spawn_local(async move {
        let Some((sid, tok)) = active_session_and_token_or_feedback("", "") else {
            satya_select_notebook_tab("combat".to_string());
            set_feedback(
                "gm-doc-feedback",
                &format!(
                    "{} saved locally and Combat tab set to {}. Join or create a session with an AI GM to spawn the live arena & opponent.",
                    spec.map_title, spec.combat_mode
                ),
                false,
            );
            return;
        };

        set_feedback(
            "gm-doc-feedback",
            &format!("Launching {} (saving config, generating arena, spawning opponent)...", spec.map_title),
            false,
        );

        let scoped_mem_id = format!("mem-scenario-director-{sid}");
        let mem_req = UpsertGmMemoryRequest {
            memory_id: Some(scoped_mem_id),
            campaign_tag: if ctag_raw.is_empty() {
                None
            } else {
                Some(ctag_raw)
            },
            category: GmMemoryCategory::QuestHook,
            title: "Scenario Director & Campaign Pacing Guide".to_string(),
            content: content_json,
            is_pinned: true,
            is_persistent,
        };
        if let Err(err) = fetch_json::<_, GmMemoryNoteRecord>(
            "POST",
            &format!("/api/sessions/{sid}/memories"),
            Some(&tok),
            Some(&mem_req),
        )
        .await
        {
            set_feedback("gm-doc-feedback", &err, true);
            return;
        }

        let existing_map = with_map_ui(|ui| {
            (!ui.map.map_id.trim().is_empty()).then(|| ui.map.clone())
        });
        let generated_map = if spec.use_current_map
            && let Some(cur_map) = existing_map
        {
            cur_map
        } else {
            let map_req = GenerateSessionMapRequest {
                preset: spec.sector_preset.clone(),
                title: Some(spec.map_title.clone()),
                populate_roster_tokens: true,
                populate_default_hostile: false,
                ..Default::default()
            };
            match request_session_map_post(&sid, &tok, &map_req).await {
                Ok(m) => {
                    apply_incoming_map_update(&m);
                    m
                }
                Err(err) => {
                    set_feedback("gm-doc-feedback", &err, true);
                    return;
                }
            }
        };

        let npc_req = GenerateNpcRequest {
            prompt: spec.opponent_prompt.clone(),
            name_override: None,
            template: Some(spec.opponent_template.clone()),
            career_terms: 2,
            seed: 0,
            gm_secret_notes: Some("Combat Simulator hostile adversary.".to_string()),
            is_persistent: false,
            campaign_tag: None,
        };
        let spawned_npc = match fetch_json::<_, GenerateNpcResponse>(
            "POST",
            &format!("/api/sessions/{sid}/npcs/generate"),
            Some(&tok),
            Some(&npc_req),
        )
        .await
        {
            Ok(resp) => resp.npc,
            Err(err) => {
                set_feedback("gm-doc-feedback", &err, true);
                return;
            }
        };

        let (base_x, base_y) = generated_map
            .tokens
            .first()
            .map(|t| (t.x, t.y))
            .unwrap_or((generated_map.grid_width / 3, generated_map.grid_height / 2));
        let max_x = (generated_map.grid_width - 2).max(1);
        let max_y = (generated_map.grid_height - 2).max(1);
        let gx = (base_x + spec.dx_from_player).clamp(1, max_x);
        let gy = (base_y + spec.dy_from_player).clamp(1, max_y);

        let combat_req = UpdateCombatTrackerRequest {
            tick_delta: Some(0),
            combat_active: Some(true),
            entity_id: Some(spawned_npc.character_id.clone()),
            active_stance: Some(spec.initial_stance.clone()),
            next_action_tick: Some(5),
            grid_x: Some(gx),
            grid_y: Some(gy),
            zone_label: Some(spec.zone_label.clone()),
            table: satya_schema::CombatTableContext {
                combat_mode: Some(spec.combat_mode.to_string()),
                measure_band: spec.measure_band.clone(),
                ranged_distance_m: spec.ranged_distance_m,
                ranged_cover_mod: spec.ranged_cover_mod,
            },
            reset_non_player_combatants: true,
            ..Default::default()
        };
        if let Err(err) = fetch_json::<_, serde_json::Value>(
            "POST",
            &format!("/api/sessions/{sid}/combat"),
            Some(&tok),
            Some(&combat_req),
        )
        .await
        {
            set_feedback("gm-doc-feedback", &err, true);
            return;
        }

        let has_ai_gm = with_state(|st| {
            st.roster
                .iter()
                .any(|p| p.participant_kind == ParticipantKind::AiAgent)
        });
        if has_ai_gm {
            let _ = fetch_json::<(), serde_json::Value>(
                "POST",
                &format!("/api/sessions/{sid}/ai-gm/opening-scene"),
                Some(&tok),
                None,
            )
            .await;
        }

        satya_refresh_gm_memories();
        crate::wasm_client::npcs::satya_refresh_npcs_tab();
        satya_select_notebook_tab("maps".to_string());
        let notice = format!(
            "{} launched: spawned {} ({}) at ({gx}, {gy}) · Action Mode Tick 1 active.",
            spec.map_title, spawned_npc.character_name, spawned_npc.callsign_or_role
        );
        set_feedback("gm-doc-feedback", &notice, false);
        append_system_notice(&notice);
    });
}

/// Refreshes the list of persistent & session GM memory notes from `GET /api/sessions/:session_id/memories`.
#[wasm_bindgen]
pub fn satya_refresh_gm_memories() {
    spawn_local(async move {
        let Some((sid, tok)) = active_session_and_token_or_feedback("", "") else {
            if let Some(saved) = local_storage_get(STORAGE_KEY_SCENARIO_DIRECTOR) {
                apply_scenario_director_json_to_dom(&saved);
            }
            return;
        };
        let shielded = with_state(|st| st.solo_spoiler_shield);
        let q = if shielded { "?spoiler_shield=true" } else { "" };
        let url = format!("/api/sessions/{sid}/memories{q}");
        if let Ok(resp) =
            fetch_json::<(), SessionGmMemoriesResponse>("GET", &url, Some(&tok), None).await
        {
            let scoped_id = format!("mem-scenario-director-{sid}");
            if let Some(dir_mem) = resp.memories.iter().find(|m| {
                m.memory_id == scoped_id
                    || m.memory_id == "mem-scenario-director"
                    || m.title == "Scenario Director & Campaign Pacing Guide"
            }) {
                apply_scenario_director_json_to_dom(&dir_mem.content);
            }
            with_state_mut(|st| {
                st.gm_memories = resp.memories.clone();
            });
            set_html(
                "gm-memories-list",
                &format_gm_memories_list_html(&resp.memories),
            );
            set_text(
                "gm-memories-count-pill",
                &format!("{} GM Memories", resp.memories.len()),
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_gm_memories_list_html_empty_and_pinned_notes() {
        assert!(format_gm_memories_list_html(&[]).contains("No persistent GM memory notes"));

        let notes = vec![GmMemoryNoteRecord {
            memory_id: "mem_vance's_1".to_string(),
            session_id: "sector-4".to_string(),
            campaign_tag: "orbital-arc".to_string(),
            author_user_id: "u-sean".to_string(),
            author_display_name: "Sean (GM)".to_string(),
            category: GmMemoryCategory::NpcSecret,
            title: "Vance's Override Key".to_string(),
            content: "Hidden inside EVA helmet lining.".to_string(),
            is_pinned: true,
            is_persistent: true,
            updated_at_us: 1_793_644_935_000_000,
        }];
        let html = format_gm_memories_list_html(&notes);
        assert!(html.contains("[NPC_SECRET] Vance&#39;s Override Key"));
        assert!(html.contains("Pinned to AI GM"));
        assert!(html.contains("Persistent (orbital-arc)"));
        assert!(html.contains("window.satyaToggleGmMemoryPersistence('mem_vance\\'s_1', false)"));
        assert!(html.contains("window.satyaDeleteGmMemory('mem_vance\\'s_1')"));
        assert!(html.contains("Hidden inside EVA helmet lining."));
    }

    #[test]
    fn test_resolve_combat_sim_setup_melee_and_ranged_defaults() {
        let melee = resolve_combat_sim_setup(ScenarioFlowMode::MeleeCombatSim, "", "", "auto");
        assert_eq!(melee.combat_mode, "melee");
        assert!(!melee.use_current_map);
        assert_eq!(melee.sector_preset, "urban_back_alley");
        assert_eq!(melee.measure_band.as_deref(), Some("pocket"));
        assert_eq!(melee.ranged_distance_m, None);
        assert_eq!(melee.opponent_template, "COMBAT_SOLDIER");

        let keep_cur = resolve_combat_sim_setup(
            ScenarioFlowMode::MeleeCombatSim,
            "current_map",
            "",
            "auto",
        );
        assert!(keep_cur.use_current_map);
        assert_eq!(keep_cur.sector_preset, "urban_back_alley");

        let melee_clinch = resolve_combat_sim_setup(
            ScenarioFlowMode::MeleeCombatSim,
            "warehouse",
            "SYNDICATE_ENFORCER",
            "clinch",
        );
        assert_eq!(melee_clinch.sector_preset, "warehouse");
        assert_eq!(melee_clinch.measure_band.as_deref(), Some("clinch"));
        assert_eq!(melee_clinch.opponent_template, "SYNDICATE_ENFORCER");

        let ranged = resolve_combat_sim_setup(ScenarioFlowMode::RangedCombatSim, "", "", "auto");
        assert_eq!(ranged.combat_mode, "ranged");
        assert_eq!(ranged.sector_preset, "parking_garage");
        assert_eq!(ranged.measure_band, None);
        assert_eq!(ranged.ranged_distance_m, Some(25));
        assert_eq!(ranged.ranged_cover_mod, Some(2));

        let ranged_long = resolve_combat_sim_setup(
            ScenarioFlowMode::RangedCombatSim,
            "",
            "",
            "ranged_long_45m",
        );
        assert_eq!(ranged_long.ranged_distance_m, Some(45));
        assert_eq!(ranged_long.ranged_cover_mod, Some(4));
    }

    #[test]
    fn test_format_scenario_director_summary_modes() {
        assert!(
            format_scenario_director_summary(ScenarioDirectorSummaryInput {
                flow_mode: ScenarioFlowMode::Disabled,
                pacing_mode: BeatPacingMode::GameTimeSubjective,
                narrative_minutes: 20,
                combat_policy: CombatBeatPolicy::Paused,
                combat_interval_sec: 60,
                legacy_prob_pct: 35,
                legacy_interval_turns: 3,
                top_active_preview: &[],
            })
            .contains("Disabled")
        );
        assert!(
            format_scenario_director_summary(ScenarioDirectorSummaryInput {
                flow_mode: ScenarioFlowMode::MeleeCombatSim,
                pacing_mode: BeatPacingMode::GameTimeSubjective,
                narrative_minutes: 20,
                combat_policy: CombatBeatPolicy::Paused,
                combat_interval_sec: 60,
                legacy_prob_pct: 35,
                legacy_interval_turns: 3,
                top_active_preview: &[],
            })
            .contains("Melee Combat Simulator")
        );
        let subj = format_scenario_director_summary(ScenarioDirectorSummaryInput {
            flow_mode: ScenarioFlowMode::Hybrid,
            pacing_mode: BeatPacingMode::GameTimeSubjective,
            narrative_minutes: 25,
            combat_policy: CombatBeatPolicy::StrictGameTime,
            combat_interval_sec: 90,
            legacy_prob_pct: 35,
            legacy_interval_turns: 3,
            top_active_preview: &["Combat & Ambush: 20%".to_string()],
        });
        assert!(subj.contains("Subjective Game Time (~25m narrative"));
        assert!(subj.contains("Combat: 90s strict"));
        assert!(subj.contains("Combat & Ambush: 20%"));
    }
}
