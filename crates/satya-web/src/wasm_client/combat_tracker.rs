//! Combat Tracker (`#notebook-pane-combat`) Count-Up Tick timeline, role-aware
//! combatant Health & Fatigue projection, planned `T/C/F` reflection, and
//! Character Sheet <-> Task Resolution condition auto-synchronization.

use crate::wasm_client::character_sheet::CharacterSheetState;
use crate::wasm_client::combat_targets::{
    CombatTargetResolutionContext, extract_character_cuf_rank, format_melee_weapon_options_html,
    format_melee_engagement_panel_html, format_ranged_targets_panel_html,
    format_ranged_weapon_options_html, resolve_available_melee_weapons,
    resolve_available_ranged_weapons, resolve_combat_targets, visible_aware_hostile_ids,
};
use crate::wasm_client::dom::{
    fetch_json, get_element, input_checked, input_value,
    select_value, set_button_disabled, set_class, set_display, set_html, set_input_checked,
    set_input_value, set_select_value, set_text,
};
use crate::wasm_client::map_3d::{with_map_ui, with_map_ui_mut};
use crate::wasm_client::notebook::satya_select_notebook_tab;
use crate::wasm_client::npcs::can_viewer_see_npc_secrets;
use crate::wasm_client::state::{
    CombatTabMode, CombatWorkbenchState, PlannedCombatActionState, SECONDS_PER_TICK, with_state,
    with_state_mut,
};
use crate::wasm_client::ttrpg_drawer_triad::{
    extract_character_pillar_ranks, satya_apply_triad_preset,
    satya_on_combat_tracker_technique_change, satya_update_drawer_triad_preview,
};
use satya_engine::{
    CombatPostureMode, CombatTechniqueId, EffectiveReachInput, GroundRole, MartialStyleId, MeasureBand, MeleeWeaponId, MoraleState, OpeningTier, WeaponGripMode, compute_effective_melee_reach,
};
use satya_schema::{
    CombatTrackerState, Participant, SessionRole, UpdateCombatTrackerRequest,
};
use wasm_bindgen::prelude::*;

pub use satya_ui_core::combat_views::{
    ApparentConditionTier, CombatTrackerRenderContext, append_combatant_wire_tactical_pills,
    append_self_sheet_pills, apparent_condition_pill, condition_severity_pill_class,
    default_combat_technique_catalog_html, default_combat_tick_strip_html,
    format_combat_technique_catalog_html, format_combat_tick_strip_html,
    format_combat_tracker_rich_html, format_pill, format_planned_action_pill,
    render_combatant_row_html, summarize_record_trauma_pills,
};

fn sync_combat_workbench_dom() {
    let style_raw = select_value("ttrpg-martial-style");
    let martial_style = if style_raw.trim().is_empty() {
        None
    } else {
        MartialStyleId::from_code_str(&style_raw)
    };
    let posture = CombatPostureMode::from_code_str(&select_value("ttrpg-combat-posture"))
        .unwrap_or(CombatPostureMode::Neutral);
    let measure = MeasureBand::from_code_str(&select_value("ttrpg-melee-measure"))
        .unwrap_or(MeasureBand::Pocket);
    let opening =
        OpeningTier::from_code_str(&select_value("ttrpg-melee-opening")).unwrap_or(OpeningTier::None);
    let skill_n = input_value("ttrpg-skill-level")
        .parse::<usize>()
        .unwrap_or(3)
        .clamp(1, 10);

    let (tick_html, catalog_html, wb_mode, morale_state) = with_state(|st| {
        let wb = &st.combat_workbench;
        let planned = &st.planned_combat_action;
        let chars = &st.character_sheet.characteristics;
        let hgt_m = if chars.hgt_m > 0.5 { chars.hgt_m } else { 1.75 };
        let kin = if chars.kin > 0 { chars.kin } else { 10 };
        let weapon_max_reach = wb
            .melee_weapon
            .and_then(|w| w.spec().resolve_for_grip(Some(wb.weapon_grip)).ok())
            .map_or(1, |eff| eff.max_reach);
        let reach_res = compute_effective_melee_reach(EffectiveReachInput {
            hgt_m,
            kin,
            weapon_or_tech_reach_tier: weapon_max_reach,
            elevation_diff_m: wb.elevation_diff_m,
        });
        let tick_html = format_combat_tick_strip_html(
            st.combat_round,
            st.combat_tick,
            &st.combat_combatants,
            planned.effective_tc,
        );
        let pillar_ranks = extract_character_pillar_ranks(&st.character_sheet.skills);
        let catalog_html = format_combat_technique_catalog_html(
            wb.mode,
            planned.technique,
            measure,
            wb.ground_role,
            reach_res.effective_reach_index,
            wb.opponent_reach_index,
            weapon_max_reach,
            opening,
            martial_style,
            skill_n,
            &pillar_ranks,
        );
        (tick_html, catalog_html, wb.mode, wb.morale_state)
    });

    set_html("combat-tick-strip", &tick_html);
    set_html("combat-technique-catalog-wrap", &catalog_html);

    let (melee_cls, ranged_cls, melee_disp, ranged_disp) = match wb_mode {
        CombatTabMode::Melee => (
            "btn btn-sm combat-mode-btn is-active",
            "btn btn-sm combat-mode-btn",
            "flex",
            "none",
        ),
        CombatTabMode::Ranged => (
            "btn btn-sm combat-mode-btn",
            "btn btn-sm combat-mode-btn is-active",
            "none",
            "flex",
        ),
    };
    set_class("combat-mode-btn-melee", melee_cls);
    set_class("combat-mode-btn-ranged", ranged_cls);
    set_display("combat-melee-panel", melee_disp);
    set_display("combat-ranged-panel", ranged_disp);

    for m in MeasureBand::ALL {
        let id = format!("combat-measure-btn-{}", m.as_str());
        let mut cls = String::from("btn-chip combat-measure-btn");
        if m.is_ground() {
            cls.push_str(" is-ground");
        }
        if m == measure {
            cls.push_str(" is-active");
        }
        set_class(&id, &cls);
    }
    for p in CombatPostureMode::ALL {
        let id = format!("combat-posture-btn-{}", p.as_str());
        let allowed = p.is_allowed_under_morale(morale_state);
        let mut cls = String::from("combat-posture-btn");
        if p == posture {
            cls.push_str(" is-active");
        }
        if !allowed {
            cls.push_str(" is-disabled");
        }
        set_class(&id, &cls);
        set_button_disabled(&id, !allowed);
    }
    for o in OpeningTier::ALL {
        let id = format!("combat-opening-btn-{}", o.as_str());
        let cls = if o == opening {
            "btn-chip combat-opening-btn is-active"
        } else {
            "btn-chip combat-opening-btn"
        };
        set_class(&id, cls);
    }

    sync_combat_weapon_selects_from_sheet();
    sync_combat_targets_and_render_panels();
}

/// Synchronizes `#combat-melee-weapon`, `#combat-firearm-preset`, `#combat-weapon-scope-hint`,
/// and `#map-weapon-select` with the active Character Sheet's non-stowed weapons (unless
/// `show_all_catalog_weapons` is enabled or no sheet is loaded).
pub(crate) fn sync_combat_weapon_selects_from_sheet() {
    let (
        melee_html,
        ranged_html,
        next_melee,
        next_firearm,
        show_all,
        scope_label,
        scope_cls,
    ) = with_state_mut(|st| {
        let show_all = st.combat_workbench.show_all_catalog_weapons;
        let melee_cat = resolve_available_melee_weapons(&st.character_sheet, show_all);
        let ranged_cat = resolve_available_ranged_weapons(&st.character_sheet, show_all);

        if let Some(cur_mw) = st.combat_workbench.melee_weapon {
            let code = cur_mw.as_str();
            if !melee_cat.choices.iter().any(|c| c.id == code) {
                st.combat_workbench.melee_weapon = None;
            }
        }
        if !ranged_cat.choices.is_empty()
            && !ranged_cat
                .choices
                .iter()
                .any(|c| c.id == st.combat_workbench.firearm_preset_id)
        {
            st.combat_workbench.firearm_preset_id = ranged_cat.choices[0].id.clone();
        }

        let melee_html =
            format_melee_weapon_options_html(&melee_cat, st.combat_workbench.melee_weapon);
        let ranged_html = format_ranged_weapon_options_html(
            &ranged_cat,
            &st.combat_workbench.firearm_preset_id,
        );

        let total_stowed = melee_cat.stowed_hidden_count + ranged_cat.stowed_hidden_count;
        let (scope_label, scope_cls) = if melee_cat.scoped_to_sheet || ranged_cat.scoped_to_sheet {
            if total_stowed > 0 {
                (
                    format!("Sheet Loadout ({total_stowed} stowed)"),
                    "pill pill-active",
                )
            } else {
                ("Sheet Loadout".to_string(), "pill pill-active")
            }
        } else {
            ("All Catalog".to_string(), "pill pill-muted")
        };

        (
            melee_html,
            ranged_html,
            st.combat_workbench.melee_weapon,
            st.combat_workbench.firearm_preset_id.clone(),
            show_all,
            scope_label,
            scope_cls,
        )
    });

    set_html("combat-melee-weapon", &melee_html);
    set_select_value(
        "combat-melee-weapon",
        next_melee.map(MeleeWeaponId::as_str).unwrap_or(""),
    );
    set_html("combat-firearm-preset", &ranged_html);
    if !next_firearm.is_empty() {
        set_select_value("combat-firearm-preset", &next_firearm);
    }
    set_input_checked("combat-weapons-all-catalog", show_all);
    set_text("combat-weapon-scope-hint", &scope_label);
    set_class("combat-weapon-scope-hint", scope_cls);

    if !next_firearm.is_empty() {
        with_map_ui_mut(|ui| {
            if ui.selected_weapon_id != next_firearm {
                ui.selected_weapon_id = next_firearm.clone();
                ui.recompute_overlays();
            }
        });
    }
    crate::wasm_client::map_3d::sync_map_weapon_select_from_sheet();
}

/// Evaluates Map $\to$ Combat target LoS, distance, cover, awareness, and melee proximity,
/// auto-syncs primary target range/cover/elevation/measure (when not manually overridden),
/// and renders `#combat-melee-engagements-wrap` and `#combat-ranged-targets-wrap`.
pub(crate) fn sync_combat_targets_and_render_panels() {
    let (map_snap, selected_map_id) =
        with_map_ui(|ui| (ui.map.clone(), ui.selected_entity_id.clone()));

    let (
        melee_panel_html,
        ranged_panel_html,
        sync_dist,
        sync_cov,
        sync_elev,
        sync_measure,
        sync_opp_reach,
        sync_opp_guard,
        sync_poised,
    ) = with_state_mut(|st| {
        let can_see_gm = can_viewer_see_npc_secrets(
            st.session_id.as_deref(),
            st.self_participant.as_ref(),
            &st.roster,
            st.viewer_can_see_gm_secrets,
        );
        let weapon_max_reach = st
            .combat_workbench
            .melee_weapon
            .and_then(|w| {
                w.spec()
                    .resolve_for_grip(Some(st.combat_workbench.weapon_grip))
                    .ok()
            })
            .map_or(1, |eff| eff.max_reach);

        let mut res = resolve_combat_targets(&CombatTargetResolutionContext {
            map: &map_snap,
            selected_map_entity_id: selected_map_id.as_deref(),
            self_participant: st.self_participant.as_ref(),
            roster: &st.roster,
            character_sheet: &st.character_sheet,
            combatants: &st.combat_combatants,
            session_npcs: &st.session_npcs,
            workbench: &st.combat_workbench,
            can_see_gm_secrets: can_see_gm,
            weapon_max_reach,
        });

        let mut dirty = false;
        for id in &res.auto_clear_disengaged_ids {
            if st.combat_workbench.manual_disengaged_entity_ids.remove(id) {
                dirty = true;
            }
        }
        for id in &res.auto_engage_ids {
            if !st
                .combat_workbench
                .engaged_opponent_ids
                .iter()
                .any(|x| x == id)
            {
                st.combat_workbench.engaged_opponent_ids.push(id.clone());
                if let Some(opp) = res.opponents.iter().find(|o| o.entity_id == *id)
                    && let Some(m) = opp.suggested_measure
                {
                    st.combat_workbench.engaged_measures.insert(id.clone(), m);
                }
                if st.combat_workbench.primary_target_id.is_none() {
                    st.combat_workbench.primary_target_id = Some(id.clone());
                    st.combat_workbench.ranged_distance_manual_override = false;
                    st.combat_workbench.ranged_cover_manual_override = false;
                }
                dirty = true;
            }
        }

        if let Some(ref pid) = st.combat_workbench.primary_target_id
            && !res.opponents.iter().any(|o| o.entity_id == *pid)
        {
            st.combat_workbench.primary_target_id = None;
            dirty = true;
        }
        if st.combat_workbench.primary_target_id.is_none() {
            let fallback_id = if st.combat_workbench.mode == CombatTabMode::Melee {
                st.combat_workbench
                    .engaged_opponent_ids
                    .first()
                    .cloned()
                    .or_else(|| {
                        res.opponents
                            .iter()
                            .find(|o| o.disposition == crate::wasm_client::combat_targets::TargetDispositionKind::Hostile)
                            .map(|o| o.entity_id.clone())
                    })
            } else {
                st.combat_workbench
                    .selected_ranged_target_ids
                    .first()
                    .cloned()
                    .or_else(|| visible_aware_hostile_ids(&res.opponents).into_iter().next())
                    .or_else(|| res.opponents.first().map(|o| o.entity_id.clone()))
            };
            if let Some(fid) = fallback_id {
                st.combat_workbench.primary_target_id = Some(fid);
                dirty = true;
            }
        }

        if dirty {
            res = resolve_combat_targets(&CombatTargetResolutionContext {
                map: &map_snap,
                selected_map_entity_id: selected_map_id.as_deref(),
                self_participant: st.self_participant.as_ref(),
                roster: &st.roster,
                character_sheet: &st.character_sheet,
                combatants: &st.combat_combatants,
                session_npcs: &st.session_npcs,
                workbench: &st.combat_workbench,
                can_see_gm_secrets: can_see_gm,
                weapon_max_reach,
            });
        }

        let mut sync_dist = None;
        let mut sync_cov = None;
        let mut sync_elev = None;
        let mut sync_measure = None;
        let mut sync_opp_reach = None;
        let mut sync_opp_guard = None;
        let mut sync_poised = None;

        if let Some(primary) = res.opponents.iter().find(|o| o.is_primary) {
            if !st.combat_workbench.ranged_distance_manual_override
                && let Some(dist_m) = primary.distance_m
            {
                let rounded = f64::from((dist_m * 10.0).round() / 10.0);
                if (st.combat_workbench.ranged_distance_m - rounded).abs() > 0.05 {
                    st.combat_workbench.ranged_distance_m = rounded;
                    sync_dist = Some(rounded);
                }
            }
            if !st.combat_workbench.ranged_cover_manual_override
                && primary.on_map
                && st.combat_workbench.ranged_cover_mod != primary.cover_delta_ext
            {
                st.combat_workbench.ranged_cover_mod = primary.cover_delta_ext;
                sync_cov = Some(primary.cover_delta_ext);
            }
            if primary.on_map {
                let snapped_elev = if primary.elevation_diff_m >= 0.75 {
                    1.5
                } else if primary.elevation_diff_m <= -0.75 {
                    -1.5
                } else {
                    0.0
                };
                if (st.combat_workbench.elevation_diff_m - snapped_elev).abs() > 0.05 {
                    st.combat_workbench.elevation_diff_m = snapped_elev;
                    sync_elev = Some(snapped_elev);
                }
            }
            if st.combat_workbench.mode == CombatTabMode::Melee
                && primary.is_engaged_melee
                && st.planned_combat_action.measure != primary.engaged_measure
            {
                st.planned_combat_action.measure = primary.engaged_measure;
                sync_measure = Some(primary.engaged_measure);
            }
            if let Some(r) = primary.known_reach_index
                && st.combat_workbench.opponent_reach_index != r
            {
                st.combat_workbench.opponent_reach_index = r;
                sync_opp_reach = Some(r);
            }
            if let Some(g) = primary.known_guard
                && st.combat_workbench.defender_guard_ref != g
            {
                st.combat_workbench.defender_guard_ref = g;
                sync_opp_guard = Some(g);
            }
            if let Some(p) = primary.known_poised
                && st.combat_workbench.is_poised_opponent != p
            {
                st.combat_workbench.is_poised_opponent = p;
                sync_poised = Some(p);
            }
        }

        let melee_html = format_melee_engagement_panel_html(&res);
        let ranged_html = format_ranged_targets_panel_html(
            &res,
            &st.combat_workbench.firearm_preset_id,
            st.combat_workbench.ranged_braced,
            st.combat_workbench.ranged_distance_manual_override,
            st.combat_workbench.ranged_cover_manual_override,
        );
        (
            melee_html,
            ranged_html,
            sync_dist,
            sync_cov,
            sync_elev,
            sync_measure,
            sync_opp_reach,
            sync_opp_guard,
            sync_poised,
        )
    });

    if let Some(d) = sync_dist {
        set_input_value("combat-ranged-distance", &format!("{d:.1}"));
    }
    if let Some(cov) = sync_cov {
        set_select_value("combat-ranged-cover", &cov.to_string());
    }
    if let Some(elev) = sync_elev {
        let elev_str = if elev > 0.5 {
            "1.5"
        } else if elev < -0.5 {
            "-1.5"
        } else {
            "0"
        };
        set_select_value("combat-elevation", elev_str);
    }
    if let Some(m) = sync_measure {
        set_select_value("ttrpg-melee-measure", m.as_str());
    }
    if let Some(r) = sync_opp_reach {
        set_input_value("combat-opp-reach", &r.to_string());
    }
    if let Some(g) = sync_opp_guard {
        set_input_value("combat-def-guard", &g.to_string());
    }
    if let Some(p) = sync_poised {
        set_input_checked("combat-poised-opp", p);
    }

    set_html("combat-melee-engagements-wrap", &melee_panel_html);
    set_html("combat-ranged-targets-wrap", &ranged_panel_html);
}

/// Refreshes linked Combat targets/range/cover when Map state changes (tokens moved/rotated/loaded).
pub(crate) fn notify_map_state_changed() {
    let in_combat_tab =
        with_state(|st| st.active_notebook_tab == crate::wasm_client::notebook::NotebookTab::Combat);
    if in_combat_tab {
        satya_update_drawer_triad_preview();
    } else {
        sync_combat_targets_and_render_panels();
    }
}

/// Re-renders `#combat-tracker-list` and Combat Workbench interactive controls from [`SatyaWasmState`].
pub(crate) fn render_combat_tracker() {
    sync_combat_workbench_dom();
    let html = with_state(|st| {
        let can_see_gm = can_viewer_see_npc_secrets(
            st.session_id.as_deref(),
            st.self_participant.as_ref(),
            &st.roster,
            st.viewer_can_see_gm_secrets,
        );
        let ctx = CombatTrackerRenderContext {
            in_session: st.session_id.is_some(),
            round: st.combat_round,
            tick: st.combat_tick,
            combatants: &st.combat_combatants,
            roster: &st.roster,
            self_participant: st.self_participant.as_ref(),
            character_sheet: &st.character_sheet,
            session_npcs: &st.session_npcs,
            can_see_gm_secrets: can_see_gm,
            planned_action: &st.planned_combat_action,
        };
        format_combat_tracker_rich_html(&ctx)
    });
    if let Some(el) = get_element("combat-tracker-list") {
        el.set_inner_html(&html);
    }
}

/// Host-testable DOM patch computed when hydrating [`CombatTrackerState`] into the local workbench.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemoteCombatSyncDomPatch {
    pub combat_mode: Option<CombatTabMode>,
    pub measure_band: Option<MeasureBand>,
    pub ranged_distance_m: Option<i32>,
    pub ranged_cover_mod: Option<i32>,
    pub posture: Option<CombatPostureMode>,
    pub ground_role: Option<GroundRole>,
    pub opening_tier: Option<OpeningTier>,
    pub morale_state: Option<MoraleState>,
    pub effective_cuf_n: Option<u8>,
    pub is_unoriented_crisis: Option<bool>,
    pub active_technique: Option<CombatTechniqueId>,
    pub triad: Option<(i32, i32, i32)>,
    pub melee_weapon_id: Option<String>,
    pub weapon_grip: Option<WeaponGripMode>,
    pub firearm_preset_id: Option<String>,
    pub ranged_braced: Option<bool>,
}

/// Applies an authoritative server [`CombatTrackerState`] to local workbench/sheet/planned state
/// and returns the matching DOM control patch (host-testable without `web_sys`).
pub fn apply_remote_combat_tracker_to_workbench(
    ct: &CombatTrackerState,
    self_user_id: Option<&str>,
    self_display_name: Option<&str>,
    wb: &mut CombatWorkbenchState,
    sheet: &mut CharacterSheetState,
    planned: &mut PlannedCombatActionState,
) -> RemoteCombatSyncDomPatch {
    let mut patch = RemoteCombatSyncDomPatch::default();
    if let Some(raw_mode) = ct.combat_mode.as_deref() {
        let low = raw_mode.trim().to_ascii_lowercase();
        if let Some(mode) = CombatTabMode::from_code_str(&low) {
            wb.mode = mode;
            patch.combat_mode = Some(mode);
        }
    }
    if let Some(m) = ct.measure_band.as_deref().and_then(MeasureBand::from_code_str) {
        planned.measure = m;
        patch.measure_band = Some(m);
    }
    if let Some(dist_m) = ct.ranged_distance_m {
        let clamped = dist_m.clamp(0, 2000);
        wb.ranged_distance_m = f64::from(clamped);
        patch.ranged_distance_m = Some(clamped);
    }
    if let Some(cover) = ct.ranged_cover_mod {
        let clamped = cover.clamp(0, 10);
        wb.ranged_cover_mod = clamped;
        patch.ranged_cover_mod = Some(clamped);
    }

    let self_entry = ct.combatants.iter().find(|c| {
        self_user_id.is_some_and(|uid| c.entity_id == uid)
            || self_display_name.is_some_and(|name| {
                !name.trim().is_empty() && c.display_name.eq_ignore_ascii_case(name)
            })
    });
    if let Some(c) = self_entry {
        if let Some(p) = c.posture.as_deref().and_then(CombatPostureMode::from_code_str) {
            planned.posture = p;
            patch.posture = Some(p);
        }
        if let Some(gr) = c.ground_role.as_deref().and_then(GroundRole::from_code_str) {
            wb.ground_role = gr;
            patch.ground_role = Some(gr);
        }
        if let Some(o) = c.opening_tier.as_deref().and_then(OpeningTier::from_code_str) {
            planned.opening = o;
            patch.opening_tier = Some(o);
        }
        if let Some(m) = c.morale_state.as_deref().and_then(MoraleState::from_code_str) {
            wb.morale_state = m;
            sheet.morale_state = m;
            patch.morale_state = Some(m);
        }
        if let Some(cuf) = c.effective_cuf_n {
            let clamped = cuf.min(6);
            wb.effective_cuf_n = usize::from(clamped);
            patch.effective_cuf_n = Some(clamped);
        }
        wb.is_unoriented_crisis = c.is_unoriented_crisis;
        patch.is_unoriented_crisis = Some(c.is_unoriented_crisis);
        if let Some(tid) = c
            .active_technique
            .as_deref()
            .and_then(CombatTechniqueId::from_code_str)
        {
            planned.technique = Some(tid);
            patch.active_technique = Some(tid);
        }
        if let (Some(t), Some(ctrl), Some(f)) = (c.triad_t, c.triad_c, c.triad_f) {
            let trio = (t.max(0), ctrl.max(0), f.max(0));
            planned.triad = satya_engine::Triad::new(trio.0, trio.1, trio.2);
            patch.triad = Some(trio);
        }
        if let Some(pag) = c.post_action_guard {
            planned.post_action_guard = Some(pag);
        }
        if let Some(exp) = c.commitment_exposure {
            planned.commitment_exposure = exp;
        }
        if let Some(wid) = c
            .melee_weapon_id
            .as_deref()
            .and_then(MeleeWeaponId::from_code_str)
        {
            wb.melee_weapon = Some(wid);
            patch.melee_weapon_id = Some(wid.as_str().to_string());
        }
        if let Some(grip) = c.weapon_grip.as_deref().and_then(WeaponGripMode::from_code_str) {
            wb.weapon_grip = grip;
            patch.weapon_grip = Some(grip);
        }
        if let Some(ref fid) = c.firearm_preset_id
            && !fid.trim().is_empty()
        {
            wb.firearm_preset_id = fid.clone();
            patch.firearm_preset_id = Some(fid.clone());
        }
        wb.ranged_braced = c.ranged_braced;
        patch.ranged_braced = Some(c.ranged_braced);
        if let Some(ref pt) = c.primary_target_id {
            wb.primary_target_id = Some(pt.clone());
        }
        if !c.engaged_opponent_ids.is_empty() {
            wb.engaged_opponent_ids = c.engaged_opponent_ids.clone();
        }
        if !c.selected_target_ids.is_empty() {
            wb.selected_ranged_target_ids = c.selected_target_ids.clone();
        }
    }
    patch
}

fn apply_dom_patch_from_remote_sync(patch: &RemoteCombatSyncDomPatch) {
    if let Some(m) = patch.measure_band {
        set_select_value("ttrpg-melee-measure", m.as_str());
    }
    if let Some(dist) = patch.ranged_distance_m {
        set_input_value("combat-ranged-distance", &dist.to_string());
    }
    if let Some(cov) = patch.ranged_cover_mod {
        set_select_value("combat-ranged-cover", &cov.to_string());
    }
    if let Some(p) = patch.posture {
        set_select_value("ttrpg-combat-posture", p.as_str());
    }
    if let Some(gr) = patch.ground_role {
        set_select_value("combat-ground-role", gr.as_str());
    }
    if let Some(o) = patch.opening_tier {
        set_select_value("ttrpg-melee-opening", o.as_str());
    }
    if let Some(m) = patch.morale_state {
        set_select_value("combat-morale-select", m.as_str());
    }
    if let Some(cuf) = patch.effective_cuf_n {
        set_input_value("combat-cuf-rank", &cuf.to_string());
    }
    if let Some(crisis) = patch.is_unoriented_crisis {
        set_input_checked("combat-unoriented-crisis", crisis);
    }
    if let Some(tid) = patch.active_technique {
        set_select_value("ttrpg-stance", tid.as_str());
        set_select_value("ttrpg-action-technique", tid.as_str());
    }
    if let Some((t, c, f)) = patch.triad {
        set_select_value("ttrpg-triad-preset", "custom");
        set_select_value("combat-triad-preset", "custom");
        set_input_value("ttrpg-pool-tempo", &t.to_string());
        set_input_value("ttrpg-pool-control", &c.to_string());
        set_input_value("ttrpg-pool-force", &f.to_string());
        set_input_value("combat-pool-tempo", &t.to_string());
        set_input_value("combat-pool-control", &c.to_string());
        set_input_value("combat-pool-force", &f.to_string());
    }
    if let Some(ref wid) = patch.melee_weapon_id {
        set_select_value("combat-melee-weapon", wid);
    }
    if let Some(grip) = patch.weapon_grip {
        set_select_value("combat-weapon-grip", grip.as_str());
    }
    if let Some(ref fid) = patch.firearm_preset_id {
        set_select_value("combat-firearm-preset", fid);
    }
    if let Some(braced) = patch.ranged_braced {
        set_input_checked("combat-ranged-braced", braced);
    }
}

fn apply_server_combat_tracker_response(ct: CombatTrackerState) {
    let tick = ct.tick;
    let round = ct.round.max(1);
    let patch = with_state_mut(|st| {
        st.combat_tick = tick;
        st.combat_round = round;
        let self_uid = st.self_participant.as_ref().map(|p| p.user_id.clone());
        let self_name = st.self_participant.as_ref().map(|p| p.display_name.clone());
        let patch = apply_remote_combat_tracker_to_workbench(
            &ct,
            self_uid.as_deref(),
            self_name.as_deref(),
            &mut st.combat_workbench,
            &mut st.character_sheet,
            &mut st.planned_combat_action,
        );
        st.combat_combatants = ct.combatants;
        patch
    });
    let elapsed_sec = f64::from(tick) * SECONDS_PER_TICK;
    set_text(
        "combat-round-pill",
        &format!("Window {round} · Tick {tick} ({elapsed_sec:.2}s)"),
    );
    if patch != RemoteCombatSyncDomPatch::default() {
        apply_dom_patch_from_remote_sync(&patch);
        satya_update_drawer_triad_preview();
    }
    render_combat_tracker();
}

/// Builds a role-gated [`UpdateCombatTrackerRequest`] for the current Combat Workbench state:
/// table-wide fields (`combat_mode`, `measure_band`, `ranged_distance_m`, `ranged_cover_mod`) are
/// populated only for GM/Co-GM roles so player pushes remain valid self-sync requests.
#[must_use]
pub fn build_combat_workbench_sync_request(
    me: &Participant,
    wb: &CombatWorkbenchState,
    planned: &PlannedCombatActionState,
) -> UpdateCombatTrackerRequest {
    let can_manage_table = me.role.is_human_gm_or_co_gm();
    UpdateCombatTrackerRequest {
        entity_id: Some(me.user_id.clone()),
        table: satya_schema::CombatTableContext {
            combat_mode: can_manage_table.then(|| {
                match wb.mode {
                    CombatTabMode::Melee => "melee",
                    CombatTabMode::Ranged => "ranged",
                }
                .to_string()
            }),
            measure_band: can_manage_table.then(|| planned.measure.as_str().to_string()),
            ranged_distance_m: can_manage_table.then(|| wb.ranged_distance_m.round() as i32),
            ranged_cover_mod: can_manage_table.then_some(wb.ranged_cover_mod),
        },
        tactical: satya_schema::CombatantTacticalState {
            posture: Some(planned.posture.as_str().to_string()),
            ground_role: Some(wb.ground_role.as_str().to_string()),
            opening_tier: Some(planned.opening.as_str().to_string()),
            morale_state: Some(wb.morale_state.as_str().to_string()),
            effective_cuf_n: Some(wb.effective_cuf_n.min(6) as u8),
            active_technique: planned.technique.map(|t| t.as_str().to_string()),
            triad_t: Some(planned.triad.tempo),
            triad_c: Some(planned.triad.control),
            triad_f: Some(planned.triad.force),
            post_action_guard: planned.post_action_guard,
            commitment_exposure: Some(planned.commitment_exposure),
            melee_weapon_id: wb.melee_weapon.map(|w| w.as_str().to_string()),
            weapon_grip: Some(wb.weapon_grip.as_str().to_string()),
            firearm_preset_id: if wb.firearm_preset_id.trim().is_empty() {
                None
            } else {
                Some(wb.firearm_preset_id.clone())
            },
            primary_target_id: Some(wb.primary_target_id.clone().unwrap_or_default()),
        },
        is_unoriented_crisis: Some(wb.is_unoriented_crisis),
        ranged_braced: Some(wb.ranged_braced),
        engaged_opponent_ids: Some(wb.engaged_opponent_ids.clone()),
        selected_target_ids: Some(wb.selected_ranged_target_ids.clone()),
        ..Default::default()
    }
}

fn push_combat_workbench_to_session() {
    let payload = with_state(|st| {
        let (sid, tok, me) = (
            st.session_id.as_ref()?,
            st.auth_token.as_ref()?,
            st.self_participant.as_ref()?,
        );
        if me.role == SessionRole::Observer {
            return None;
        }
        let req = build_combat_workbench_sync_request(
            me,
            &st.combat_workbench,
            &st.planned_combat_action,
        );
        Some((sid.clone(), tok.clone(), req))
    });
    if let Some((sid, tok, req)) = payload {
        wasm_bindgen_futures::spawn_local(async move {
            let url = format!("/api/sessions/{sid}/combat");
            if let Ok(ct) = fetch_json::<_, CombatTrackerState>(
                "POST",
                &url,
                Some(&tok),
                Some(&req),
            )
            .await
            {
                let tick = ct.tick;
                let round = ct.round.max(1);
                with_state_mut(|st| {
                    st.combat_tick = tick;
                    st.combat_round = round;
                    st.combat_combatants = ct.combatants;
                });
                render_combat_tracker();
            }
        });
    }
}

/// Fetches the latest authoritative [`satya_schema::CombatTrackerState`] when in a live session and re-renders `#combat-tracker-list`.
pub(crate) fn refresh_combat_tracker() {
    render_combat_tracker();
    let (session_opt, token_opt) = with_state(|st| (st.session_id.clone(), st.auth_token.clone()));
    if let (Some(sid), Some(tok)) = (session_opt, token_opt) {
        wasm_bindgen_futures::spawn_local(async move {
            let url = format!("/api/sessions/{sid}/combat");
            if let Ok(ct) =
                fetch_json::<(), satya_schema::CombatTrackerState>("GET", &url, Some(&tok), None)
                    .await
            {
                apply_server_combat_tracker_response(ct);
            }
        });
    }
}

/// Advances (or resets when `delta == 0`) the Satya Count-Up Tick Timeline (`1 Tick = 0.25s`, `20 Ticks = 5.0s`) in the `Combat Tracker` notebook tab and persists the updated state to SQLite when in a live session.
#[wasm_bindgen]
pub fn satya_advance_combat_tick(delta: i32) {
    if with_state(crate::wasm_client::state::SatyaWasmState::is_active_observer) {
        return;
    }
    let (round, tick, session_opt, token_opt) = with_state_mut(|st| {
        if delta <= 0 {
            st.combat_round = 1;
            st.combat_tick = 1;
        } else {
            let next = st.combat_tick + (delta as u32);
            st.combat_tick = next;
            st.combat_round = 1 + (next / 20);
        }
        (
            st.combat_round,
            st.combat_tick,
            st.session_id.clone(),
            st.auth_token.clone(),
        )
    });
    let elapsed_sec = f64::from(tick) * SECONDS_PER_TICK;
    set_text(
        "combat-round-pill",
        &format!("Window {round} · Tick {tick} ({elapsed_sec:.2}s)"),
    );
    render_combat_tracker();

    if let (Some(sid), Some(token)) = (session_opt, token_opt) {
        let req = satya_schema::UpdateCombatTrackerRequest {
            tick_delta: Some(delta),
            combat_active: Some(true),
            ..Default::default()
        };
        wasm_bindgen_futures::spawn_local(async move {
            let url = format!("/api/sessions/{sid}/combat");
            if let Ok(ct) = fetch_json::<_, satya_schema::CombatTrackerState>(
                "POST",
                &url,
                Some(&token),
                Some(&req),
            )
            .await
            {
                apply_server_combat_tracker_response(ct);
            }
        });
    }
}

/// Opens the inspected combatant's canonical sheet (`"self"` -> `Character Sheet/Status`)
/// or NPC dossier (`"npc"` -> `NPC List` with `selected_npc_id` preselected).
#[wasm_bindgen]
pub fn satya_open_combatant_details(kind: String, target_id: String) {
    if kind.eq_ignore_ascii_case("npc") && !target_id.trim().is_empty() {
        let tid = target_id.trim().to_string();
        with_state_mut(|st| {
            st.selected_npc_id = Some(tid);
        });
        satya_select_notebook_tab("npcs".to_string());
        crate::wasm_client::npcs::render_npcs_tab_dom();
        return;
    }
    with_state_mut(|st| {
        if !st
            .character_sheet
            .section_filter
            .eq_ignore_ascii_case("ALL")
        {
            st.character_sheet.section_filter = "STATUS".to_string();
        }
    });
    satya_select_notebook_tab("character".to_string());
}

fn ensure_posture_allowed_for_morale(morale: MoraleState) {
    let current = CombatPostureMode::from_code_str(&select_value("ttrpg-combat-posture"))
        .unwrap_or(CombatPostureMode::Neutral);
    if !current.is_allowed_under_morale(morale) {
        let fallback = CombatPostureMode::recommended_for_psyche(10, 10, morale);
        set_select_value("ttrpg-combat-posture", fallback.as_str());
    }
}

/// Switches `#notebook-pane-combat` between **Melee** and **Ranged** combat workbenches.
#[wasm_bindgen]
pub fn satya_set_combat_mode(mode_raw: String) {
    let target = CombatTabMode::from_code_str(&mode_raw).unwrap_or_default();
    with_state_mut(|st| {
        st.combat_workbench.mode = target;
    });
    let current_code = select_value("ttrpg-action-technique");
    let current_tid = CombatTechniqueId::from_code_str(&current_code);
    let next_code = match (target, current_tid) {
        (CombatTabMode::Ranged, Some(tid))
            if !tid.spec().allowed_ranged
                && !matches!(tid, CombatTechniqueId::Dodge | CombatTechniqueId::Escape) =>
        {
            Some("combat_sighted_shot")
        }
        (CombatTabMode::Ranged, None) => Some("combat_sighted_shot"),
        (CombatTabMode::Melee, Some(tid))
            if tid.spec().allowed_ranged && !tid.spec().allowed_unarmed =>
        {
            Some("punch")
        }
        (CombatTabMode::Melee, None) => Some("punch"),
        _ => None,
    };
    if let Some(code) = next_code {
        set_select_value("ttrpg-stance", code);
        set_select_value("ttrpg-action-technique", code);
        satya_on_combat_tracker_technique_change();
    } else {
        satya_apply_triad_preset();
    }
    push_combat_workbench_to_session();
}

/// Selects a Combat Technique directly from a clickable catalog row inside `#notebook-pane-combat`.
#[wasm_bindgen]
pub fn satya_select_combat_technique(code: String) {
    if let Some(tid) = CombatTechniqueId::from_code_str(&code) {
        let spec = tid.spec();
        with_state_mut(|st| {
            if spec.allowed_ranged && !spec.allowed_unarmed {
                st.combat_workbench.mode = CombatTabMode::Ranged;
            } else if !spec.allowed_ranged {
                st.combat_workbench.mode = CombatTabMode::Melee;
            }
        });
        set_select_value("ttrpg-stance", tid.as_str());
        set_select_value("ttrpg-action-technique", tid.as_str());
        satya_on_combat_tracker_technique_change();
        push_combat_workbench_to_session();
    }
}

/// Selects an active `CombatPostureMode` from the Combat tab posture pad.
#[wasm_bindgen]
pub fn satya_set_combat_posture(code: String) {
    if let Some(posture) = CombatPostureMode::from_code_str(&code) {
        let allowed = with_state(|st| posture.is_allowed_under_morale(st.combat_workbench.morale_state));
        if allowed {
            set_select_value("ttrpg-combat-posture", posture.as_str());
            satya_update_drawer_triad_preview();
            push_combat_workbench_to_session();
        }
    }
}

/// Selects a `MeasureBand` rung on the Combat tab Measure ladder (auto-syncing `GroundRole`).
#[wasm_bindgen]
pub fn satya_set_combat_measure(code: String) {
    if let Some(measure) = MeasureBand::from_code_str(&code) {
        set_select_value("ttrpg-melee-measure", measure.as_str());
        let next_role = with_state_mut(|st| {
            let role = if measure.is_ground() {
                if st.combat_workbench.ground_role == GroundRole::Standing {
                    GroundRole::NeutralGround
                } else {
                    st.combat_workbench.ground_role
                }
            } else {
                GroundRole::Standing
            };
            st.combat_workbench.ground_role = role;
            role
        });
        set_select_value("combat-ground-role", next_role.as_str());
        satya_update_drawer_triad_preview();
        push_combat_workbench_to_session();
    }
}

/// Selects an `OpeningTier` (*Suki*) inside the Combat tab.
#[wasm_bindgen]
pub fn satya_set_combat_opening(code: String) {
    if let Some(opening) = OpeningTier::from_code_str(&code) {
        set_select_value("ttrpg-melee-opening", opening.as_str());
        satya_update_drawer_triad_preview();
        push_combat_workbench_to_session();
    }
}

/// Increments or decrements `T`, `C`, or `F` directly inside `#notebook-pane-combat`,
/// switches the preset to `"custom"`, and syncs with `#ttrpg-drawer`.
#[wasm_bindgen]
pub fn satya_nudge_combat_triad(axis: String, delta: i32) {
    let mut t = input_value("combat-pool-tempo")
        .parse::<i32>()
        .or_else(|_| input_value("ttrpg-pool-tempo").parse::<i32>())
        .unwrap_or(6);
    let mut c = input_value("combat-pool-control")
        .parse::<i32>()
        .or_else(|_| input_value("ttrpg-pool-control").parse::<i32>())
        .unwrap_or(6);
    let mut f = input_value("combat-pool-force")
        .parse::<i32>()
        .or_else(|_| input_value("ttrpg-pool-force").parse::<i32>())
        .unwrap_or(6);

    match axis.trim().to_ascii_lowercase().as_str() {
        "t" | "tempo" => t = (t + delta).clamp(0, 30),
        "c" | "control" => c = (c + delta).clamp(0, 30),
        _ => f = (f + delta).clamp(0, 30),
    }

    set_select_value("ttrpg-triad-preset", "custom");
    set_select_value("combat-triad-preset", "custom");
    set_input_value("ttrpg-pool-tempo", &t.to_string());
    set_input_value("ttrpg-pool-control", &c.to_string());
    set_input_value("ttrpg-pool-force", &f.to_string());
    set_input_value("combat-pool-tempo", &t.to_string());
    set_input_value("combat-pool-control", &c.to_string());
    set_input_value("combat-pool-force", &f.to_string());
    satya_update_drawer_triad_preview();
    push_combat_workbench_to_session();
}

/// Syncs Combat Workbench selects/inputs (`Morale`, `CUF`, `GroundRole`, `MeleeWeapon`, `Grip`,
/// `Elevation`, `Opp R_eff`, `Defender Guard`, `Firearm`, `Distance`, `Braced`, `Cover`,
/// `Triad`) into `SatyaWasmState` + `#ttrpg-*` drawer controls and re-evaluates the exchange.
#[wasm_bindgen]
pub fn satya_on_combat_workbench_input() {
    let morale_raw = select_value("combat-morale-select");
    let morale = MoraleState::from_code_str(&morale_raw).unwrap_or(MoraleState::Steady);
    let cuf_n = input_value("combat-cuf-rank")
        .parse::<usize>()
        .unwrap_or(1)
        .clamp(0, 6);
    let crisis = input_checked("combat-unoriented-crisis");
    let ground_role = GroundRole::from_code_str(&select_value("combat-ground-role"))
        .unwrap_or(GroundRole::Standing);
    let weapon_raw = select_value("combat-melee-weapon");
    let melee_weapon = if weapon_raw.trim().is_empty() {
        None
    } else {
        MeleeWeaponId::from_code_str(&weapon_raw)
    };
    let mut grip = WeaponGripMode::from_code_str(&select_value("combat-weapon-grip"))
        .unwrap_or(WeaponGripMode::OneHanded);
    if let Some(wid) = melee_weapon {
        let prof = wid.spec();
        if prof.resolve_for_grip(Some(grip)).is_err() {
            grip = prof.default_grip;
            set_select_value("combat-weapon-grip", grip.as_str());
        }
    }
    let elev = select_value("combat-elevation").parse::<f64>().unwrap_or(0.0);
    let opp_reach = input_value("combat-opp-reach")
        .parse::<i32>()
        .unwrap_or(2)
        .clamp(0, 14);
    let def_guard = input_value("combat-def-guard")
        .parse::<i32>()
        .unwrap_or(7)
        .clamp(0, 25);
    let poised_opp = input_checked("combat-poised-opp");

    let firearm_id = select_value("combat-firearm-preset");
    let dist_m = input_value("combat-ranged-distance")
        .parse::<f64>()
        .unwrap_or(25.0)
        .clamp(0.0, 2000.0);
    let braced = input_checked("combat-ranged-braced");
    let cover_mod = select_value("combat-ranged-cover")
        .parse::<i32>()
        .unwrap_or(0)
        .clamp(0, 10);

    let wb_preset = select_value("combat-triad-preset");
    if !wb_preset.is_empty() {
        set_select_value("ttrpg-triad-preset", &wb_preset);
    }
    if wb_preset == "custom" {
        if let Ok(t) = input_value("combat-pool-tempo").parse::<i32>() {
            set_input_value("ttrpg-pool-tempo", &t.max(0).to_string());
        }
        if let Ok(c) = input_value("combat-pool-control").parse::<i32>() {
            set_input_value("ttrpg-pool-control", &c.max(0).to_string());
        }
        if let Ok(f) = input_value("combat-pool-force").parse::<i32>() {
            set_input_value("ttrpg-pool-force", &f.max(0).to_string());
        }
    }

    with_state_mut(|st| {
        if (st.combat_workbench.ranged_distance_m - dist_m).abs() > 0.05 {
            st.combat_workbench.ranged_distance_manual_override = true;
        }
        if st.combat_workbench.ranged_cover_mod != cover_mod {
            st.combat_workbench.ranged_cover_manual_override = true;
        }
        st.character_sheet.morale_state = morale;
        st.combat_workbench.morale_state = morale;
        st.combat_workbench.effective_cuf_n = cuf_n;
        st.combat_workbench.is_unoriented_crisis = crisis;
        st.combat_workbench.ground_role = ground_role;
        st.combat_workbench.melee_weapon = melee_weapon;
        st.combat_workbench.weapon_grip = grip;
        st.combat_workbench.elevation_diff_m = elev;
        st.combat_workbench.opponent_reach_index = opp_reach;
        st.combat_workbench.defender_guard_ref = def_guard;
        st.combat_workbench.is_poised_opponent = poised_opp;
        if !firearm_id.trim().is_empty() {
            st.combat_workbench.firearm_preset_id = firearm_id.clone();
        }
        st.combat_workbench.ranged_distance_m = dist_m;
        st.combat_workbench.ranged_braced = braced;
        st.combat_workbench.ranged_cover_mod = cover_mod;
    });

    if !firearm_id.trim().is_empty() {
        let changed = with_map_ui_mut(|ui| {
            if ui.selected_weapon_id != firearm_id {
                ui.selected_weapon_id = firearm_id.clone();
                ui.recompute_overlays();
                true
            } else {
                false
            }
        });
        if changed {
            crate::wasm_client::map_3d::refresh_map_dom_and_wgpu();
        }
    }

    ensure_posture_allowed_for_morale(morale);
    if wb_preset == "custom" {
        satya_update_drawer_triad_preview();
    } else {
        satya_apply_triad_preset();
    }
    push_combat_workbench_to_session();
}

/// Toggles between Character Sheet-scoped weapons and the full engine weapon catalog.
#[wasm_bindgen]
pub fn satya_toggle_combat_weapon_catalog_scope() {
    let checked = input_checked("combat-weapons-all-catalog");
    with_state_mut(|st| {
        st.combat_workbench.show_all_catalog_weapons = checked;
    });
    sync_combat_weapon_selects_from_sheet();
    satya_update_drawer_triad_preview();
    push_combat_workbench_to_session();
}

/// Focuses an opponent as the primary Combat target, clearing manual range/cover overrides
/// and syncing Range, Cover, Elevation, and Melee Measure from the active Map.
#[wasm_bindgen]
pub fn satya_combat_select_primary_target(entity_id: String) {
    let eid = entity_id.trim().to_string();
    if eid.is_empty() {
        return;
    }
    with_state_mut(|st| {
        st.combat_workbench.primary_target_id = Some(eid.clone());
        st.combat_workbench.ranged_distance_manual_override = false;
        st.combat_workbench.ranged_cover_manual_override = false;
        if st.combat_workbench.mode == CombatTabMode::Melee
            && let Some(m) = st.combat_workbench.engaged_measures.get(&eid).copied()
        {
            st.planned_combat_action.measure = m;
        }
    });
    sync_combat_targets_and_render_panels();
    satya_update_drawer_triad_preview();
    push_combat_workbench_to_session();
}

/// Engages or disengages an opponent in close-quarters Melee (`1v1` or `1vMany`).
#[wasm_bindgen]
pub fn satya_combat_toggle_melee_engage(entity_id: String) {
    let eid = entity_id.trim().to_string();
    if eid.is_empty() {
        return;
    }
    with_state_mut(|st| {
        if let Some(pos) = st
            .combat_workbench
            .engaged_opponent_ids
            .iter()
            .position(|x| x == &eid)
        {
            st.combat_workbench.engaged_opponent_ids.remove(pos);
            st.combat_workbench.engaged_measures.remove(&eid);
            st.combat_workbench.manual_disengaged_entity_ids.insert(eid.clone());
            if st.combat_workbench.primary_target_id.as_deref() == Some(eid.as_str()) {
                st.combat_workbench.primary_target_id =
                    st.combat_workbench.engaged_opponent_ids.first().cloned();
            }
        } else {
            st.combat_workbench.engaged_opponent_ids.push(eid.clone());
            st.combat_workbench.manual_disengaged_entity_ids.remove(&eid);
            st.combat_workbench.primary_target_id = Some(eid);
            st.combat_workbench.ranged_distance_manual_override = false;
            st.combat_workbench.ranged_cover_manual_override = false;
        }
    });
    sync_combat_targets_and_render_panels();
    satya_update_drawer_triad_preview();
    push_combat_workbench_to_session();
}

/// Toggles an opponent in the Ranged Firefight multi-target selection list.
#[wasm_bindgen]
pub fn satya_combat_toggle_ranged_target(entity_id: String) {
    let eid = entity_id.trim().to_string();
    if eid.is_empty() {
        return;
    }
    with_state_mut(|st| {
        if let Some(pos) = st
            .combat_workbench
            .selected_ranged_target_ids
            .iter()
            .position(|x| x == &eid)
        {
            st.combat_workbench.selected_ranged_target_ids.remove(pos);
            if st.combat_workbench.primary_target_id.as_deref() == Some(eid.as_str()) {
                st.combat_workbench.primary_target_id = st
                    .combat_workbench
                    .selected_ranged_target_ids
                    .first()
                    .cloned();
            }
        } else {
            st.combat_workbench.selected_ranged_target_ids.push(eid.clone());
            st.combat_workbench.primary_target_id = Some(eid);
            st.combat_workbench.ranged_distance_manual_override = false;
            st.combat_workbench.ranged_cover_manual_override = false;
        }
    });
    sync_combat_targets_and_render_panels();
    satya_update_drawer_triad_preview();
    push_combat_workbench_to_session();
}

/// Selects all visible & aware opponents on the active Map in Ranged Firefight mode.
#[wasm_bindgen]
pub fn satya_combat_select_all_visible_ranged_targets() {
    let (map_snap, selected_map_id) =
        with_map_ui(|ui| (ui.map.clone(), ui.selected_entity_id.clone()));
    with_state_mut(|st| {
        let can_see_gm = can_viewer_see_npc_secrets(
            st.session_id.as_deref(),
            st.self_participant.as_ref(),
            &st.roster,
            st.viewer_can_see_gm_secrets,
        );
        let res = resolve_combat_targets(&CombatTargetResolutionContext {
            map: &map_snap,
            selected_map_entity_id: selected_map_id.as_deref(),
            self_participant: st.self_participant.as_ref(),
            roster: &st.roster,
            character_sheet: &st.character_sheet,
            combatants: &st.combat_combatants,
            session_npcs: &st.session_npcs,
            workbench: &st.combat_workbench,
            can_see_gm_secrets: can_see_gm,
            weapon_max_reach: 1,
        });
        let ids = visible_aware_hostile_ids(&res.opponents);
        st.combat_workbench.selected_ranged_target_ids = ids.clone();
        if let Some(first) = ids.first() {
            st.combat_workbench.primary_target_id = Some(first.clone());
            st.combat_workbench.ranged_distance_manual_override = false;
            st.combat_workbench.ranged_cover_manual_override = false;
        }
    });
    sync_combat_targets_and_render_panels();
    satya_update_drawer_triad_preview();
    push_combat_workbench_to_session();
}

/// Clears all selected Ranged Firefight targets.
#[wasm_bindgen]
pub fn satya_combat_clear_ranged_targets() {
    with_state_mut(|st| {
        st.combat_workbench.selected_ranged_target_ids.clear();
    });
    sync_combat_targets_and_render_panels();
    satya_update_drawer_triad_preview();
    push_combat_workbench_to_session();
}

/// Toggles manual awareness for an opponent (e.g. hearing a flanker in the rear blindspot).
#[wasm_bindgen]
pub fn satya_combat_toggle_target_awareness(entity_id: String) {
    let eid = entity_id.trim().to_string();
    if eid.is_empty() {
        return;
    }
    let (map_snap, selected_map_id) =
        with_map_ui(|ui| (ui.map.clone(), ui.selected_entity_id.clone()));
    with_state_mut(|st| {
        let can_see_gm = can_viewer_see_npc_secrets(
            st.session_id.as_deref(),
            st.self_participant.as_ref(),
            &st.roster,
            st.viewer_can_see_gm_secrets,
        );
        let res = resolve_combat_targets(&CombatTargetResolutionContext {
            map: &map_snap,
            selected_map_entity_id: selected_map_id.as_deref(),
            self_participant: st.self_participant.as_ref(),
            roster: &st.roster,
            character_sheet: &st.character_sheet,
            combatants: &st.combat_combatants,
            session_npcs: &st.session_npcs,
            workbench: &st.combat_workbench,
            can_see_gm_secrets: can_see_gm,
            weapon_max_reach: 1,
        });
        let currently_aware = res
            .opponents
            .iter()
            .find(|o| o.entity_id == eid)
            .is_some_and(|o| o.is_visible_and_aware);
        if currently_aware {
            st.combat_workbench.manual_aware_entity_ids.remove(&eid);
            st.combat_workbench.manual_unaware_entity_ids.insert(eid);
        } else {
            st.combat_workbench.manual_unaware_entity_ids.remove(&eid);
            st.combat_workbench.manual_aware_entity_ids.insert(eid);
        }
    });
    sync_combat_targets_and_render_panels();
    satya_update_drawer_triad_preview();
}

/// Clears manual Range/Cover overrides and re-syncs geometry from the active Map.
#[wasm_bindgen]
pub fn satya_combat_sync_from_map() {
    with_state_mut(|st| {
        st.combat_workbench.ranged_distance_manual_override = false;
        st.combat_workbench.ranged_cover_manual_override = false;
    });
    sync_combat_targets_and_render_panels();
    satya_update_drawer_triad_preview();
    push_combat_workbench_to_session();
}

/// Advances the Count-Up Clock by the planned action's `Effective TC` (minimum `1` tick).
#[wasm_bindgen]
pub fn satya_commit_planned_combat_action() {
    let tc = with_state(|st| st.planned_combat_action.effective_tc.unwrap_or(1).max(1));
    satya_advance_combat_tick(tc);
}

fn sync_conditions_inner(push_to_server: bool) {
    let (delta_int, fatigue, shock, morale_state, cuf_opt, sync_target) = with_state_mut(|st| {
        let delta_int = st.character_sheet.total_task_delta_int();
        let fatigue = st.character_sheet.effective_fatigue_level();
        let shock = st.character_sheet.effective_wound_shock_index();
        let morale_state = st.character_sheet.morale_state;
        st.combat_workbench.morale_state = morale_state;
        let cuf_opt = extract_character_cuf_rank(&st.character_sheet);
        if let Some(cuf) = cuf_opt {
            st.combat_workbench.effective_cuf_n = cuf;
        }
        let target = if let (Some(sid), Some(tok), Some(me)) = (
            st.session_id.as_ref(),
            st.auth_token.as_ref(),
            st.self_participant.as_ref(),
        ) {
            if let Some(entry) = st
                .combat_combatants
                .iter_mut()
                .find(|c| c.entity_id == me.user_id)
            {
                entry.fatigue_level = fatigue;
                entry.wound_shock = shock;
            }
            let can_push = push_to_server
                && me.role != SessionRole::Observer
                && (me.role.is_player_actor()
                    || st
                        .combat_combatants
                        .iter()
                        .any(|c| c.entity_id == me.user_id));
            can_push.then(|| (sid.clone(), tok.clone(), me.user_id.clone()))
        } else {
            None
        };
        (delta_int, fatigue, shock, morale_state, cuf_opt, target)
    });

    if let Some(cuf) = cuf_opt {
        set_input_value("combat-cuf-rank", &cuf.to_string());
    }
    sync_combat_weapon_selects_from_sheet();
    set_select_value("combat-morale-select", morale_state.as_str());
    ensure_posture_allowed_for_morale(morale_state);
    set_input_value("ttrpg-internal-mod", &delta_int.to_string());
    set_input_value("ttrpg-fatigue", &fatigue.to_string());
    set_input_value("ttrpg-wound-shock", &shock.to_string());
    if select_value("ttrpg-triad-preset") != "custom" {
        crate::wasm_client::ttrpg_drawer_triad::satya_apply_triad_preset();
    }
    crate::wasm_client::ttrpg_drawer_cascade::satya_update_cascade_preview();

    if let Some((sid, tok, uid)) = sync_target {
        wasm_bindgen_futures::spawn_local(async move {
            let req = satya_schema::UpdateCombatTrackerRequest {
                entity_id: Some(uid),
                fatigue_level: Some(fatigue),
                wound_shock: Some(shock),
                ..Default::default()
            };
            let url = format!("/api/sessions/{sid}/combat");
            if let Ok(ct) = fetch_json::<_, satya_schema::CombatTrackerState>(
                "POST",
                &url,
                Some(&tok),
                Some(&req),
            )
            .await
            {
                let tick = ct.tick;
                let round = ct.round.max(1);
                with_state_mut(|st| {
                    st.combat_tick = tick;
                    st.combat_round = round;
                    st.combat_combatants = ct.combatants;
                });
                render_combat_tracker();
            }
        });
    }
}

/// Auto-syncs Character Sheet Fatigue, Wound Shock, and `Δ_int` into `#ttrpg-drawer`,
/// updates local Combat Tracker state, and persists self condition updates to the server in live sessions.
pub(crate) fn sync_character_sheet_conditions_to_roller_and_tracker() {
    sync_conditions_inner(true);
}

/// Syncs Character Sheet Fatigue, Wound Shock, and `Δ_int` into `#ttrpg-drawer` and local
/// Combat Tracker projections without issuing an extra server POST (used after history replay).
pub(crate) fn sync_character_sheet_conditions_locally() {
    sync_conditions_inner(false);
}

#[cfg(test)]
mod tests {
    use super::*;
    use satya_ui_core::html::escape_html;
    use satya_engine::{HemorrhageGrade, StylePillarId};
    use satya_schema::{
        AnatomicalZoneRecord, CombatantTickEntry, MessageVisibility, ParticipantKind,
        SessionNpcEntry,
    };

    #[test]
    fn test_format_combat_tracker_rich_html_pc_npc_redaction_and_offline() {
        let mut sheet = CharacterSheetState {
            character_name: "Sara (Valkyrie)".to_string(),
            fatigue_level: 2,
            ..Default::default()
        };
        sheet.hit_zones[6].wound_tier = 2;
        sheet.hit_zones[6].bleed_grade = HemorrhageGrade::Grade2Venous;

        let self_part =
            Participant::human("u-sara", "sara", "Sara (Valkyrie)", SessionRole::Player);
        let mut npc_sheet = sheet.to_character_sheet_record("gm");
        npc_sheet.character_id = "npc-guard".to_string();
        npc_sheet.character_name = "Gate Sentry".to_string();
        npc_sheet.fatigue_level = 3;
        npc_sheet.wound_shock_index = 2;
        npc_sheet.hit_zones = vec![AnatomicalZoneRecord {
            location_code: "ZONE_6".to_string(),
            wound_tier: 3,
            bone_status: "FRACTURED".to_string(),
            bleed_grade: 1,
        }];

        let npc_entry = SessionNpcEntry {
            character_id: "npc-guard".to_string(),
            character_name: "Gate Sentry".to_string(),
            callsign_or_role: "SecOps".to_string(),
            age_years: 30,
            public_summary: "Armored sentry".to_string(),
            apparent_condition: "Winded / Wounded".to_string(),
            is_persistent: false,
            gm_character: Some(npc_sheet),
            ..Default::default()
        };

        let combatants = vec![
            CombatantTickEntry {
                entity_id: "u-sara".to_string(),
                display_name: "Sara (Valkyrie)".to_string(),
                role_or_faction: "Player".to_string(),
                ooda_score: 13,
                next_action_tick: 8,
                active_stance: Some("PUNCH (T7/C7/F7)".to_string()),
                fatigue_level: 0,
                wound_shock: 0,
                grid_x: Some(4),
                grid_y: Some(6),
                zone_label: Some("Core Sector".to_string()),
                visibility: MessageVisibility::Public,
                ..Default::default()
            },
            CombatantTickEntry {
                entity_id: "npc-guard".to_string(),
                display_name: "Gate Sentry".to_string(),
                role_or_faction: "Enemy".to_string(),
                ooda_score: 11,
                next_action_tick: 12,
                active_stance: Some("STABILITY".to_string()),
                fatigue_level: 3,
                wound_shock: 2,
                grid_x: Some(10),
                grid_y: Some(6),
                zone_label: Some("Gate".to_string()),
                visibility: MessageVisibility::Public,
                tactical: satya_schema::CombatantTacticalState {
                    posture: Some("defensive".to_string()),
                    opening_tier: Some("minor".to_string()),
                    morale_state: Some("wavering".to_string()),
                    post_action_guard: Some(6),
                    commitment_exposure: Some(1),
                    ..Default::default()
                },
                ..Default::default()
            },
        ];

        let planned = PlannedCombatActionState {
            technique: Some(satya_engine::CombatTechniqueId::Punch),
            triad: satya_engine::Triad::new(8, 6, 5),
            p_eff: 19,
            effective_tc: Some(7),
            valid: true,
            archetype_label: Some("Balanced".to_string()),
            posture: satya_engine::CombatPostureMode::Neutral,
            measure: satya_engine::MeasureBand::Pocket,
            opening: satya_engine::OpeningTier::Clean,
            post_action_guard: Some(5),
            commitment_exposure: 1,
            ..Default::default()
        };

        // 1. GM / Solo view exposes exact NPC Fatigue/Shock/Wounds + both inspect buttons
        let gm_html = format_combat_tracker_rich_html(&CombatTrackerRenderContext {
            in_session: true,
            round: 1,
            tick: 4,
            combatants: &combatants,
            roster: std::slice::from_ref(&self_part),
            self_participant: Some(&self_part),
            character_sheet: &sheet,
            session_npcs: std::slice::from_ref(&npc_entry),
            can_see_gm_secrets: true,
            planned_action: &planned,
        });
        assert!(gm_html.contains("Fatigue L2/5"));
        assert!(gm_html.contains("1 Wound (T2)"));
        assert!(gm_html.contains("Bleed G2"));
        assert!(gm_html.contains("Planned: Punch (Jab / Cross / Hook / Uppercut) (T8/C6/F5 · 7t)"));
        assert!(gm_html.contains("PAG 5 (Exp -1)"));
        assert!(gm_html.contains("window.satyaOpenCombatantDetails('self', '')"));
        assert!(gm_html.contains("Fatigue L3/5"));
        assert!(gm_html.contains("Shock 2/5"));
        assert!(gm_html.contains("1 Wound (T3, 1 Fx)"));
        assert!(gm_html.contains("Morale: Wavering"));
        assert!(gm_html.contains("PAG 6 (Exp -1)"));
        assert!(gm_html.contains("window.satyaOpenCombatantDetails('npc', 'npc-guard')"));

        // 2. Non-GM player view shows qualitative apparent condition ONLY for NPCs (never numeric Fatigue/Shock/PAG/Morale)
        let player_html = format_combat_tracker_rich_html(&CombatTrackerRenderContext {
            in_session: true,
            round: 1,
            tick: 4,
            combatants: &combatants,
            roster: std::slice::from_ref(&self_part),
            self_participant: Some(&self_part),
            character_sheet: &sheet,
            session_npcs: std::slice::from_ref(&npc_entry),
            can_see_gm_secrets: false,
            planned_action: &planned,
        });
        assert!(player_html.contains("Fatigue L2/5")); // Own PC stats visible
        assert!(player_html.contains("Winded / Wounded"));
        assert!(!player_html.contains("Fatigue L3/5"));
        assert!(!player_html.contains("Shock 2/5"));
        assert!(!player_html.contains("1 Wound (T3, 1 Fx)"));
        assert!(!player_html.contains("Morale: Wavering"));
        assert!(!player_html.contains("PAG 6 (Exp -1)"));

        // 3. Offline fallback with empty roster & empty combatants renders active CharacterSheetState
        let healthy_sheet = CharacterSheetState::default();
        let offline_html = format_combat_tracker_rich_html(&CombatTrackerRenderContext {
            in_session: false,
            round: 1,
            tick: 1,
            combatants: &[],
            roster: &[],
            self_participant: None,
            character_sheet: &healthy_sheet,
            session_npcs: &[],
            can_see_gm_secrets: true,
            planned_action: &PlannedCombatActionState::default(),
        });
        assert!(offline_html.contains(&escape_html(&healthy_sheet.character_name)));
        assert!(offline_html.contains("Local PC"));
        assert!(offline_html.contains("Fatigue L"));
        assert!(offline_html.contains("Intact"));
        assert!(offline_html.contains("Sheet ↗"));
    }

    #[test]
    fn test_combat_tick_strip_and_mode_filtered_technique_catalog() {
        assert_eq!(
            CombatTabMode::from_code_str("ranged"),
            Some(CombatTabMode::Ranged)
        );
        assert_eq!(
            CombatTabMode::from_code_str("melee"),
            Some(CombatTabMode::Melee)
        );

        let combatants = vec![CombatantTickEntry {
            entity_id: "u-sara".to_string(),
            display_name: "Sara".to_string(),
            role_or_faction: "Player".to_string(),
            ooda_score: 13,
            next_action_tick: 17,
            active_stance: None,
            fatigue_level: 0,
            wound_shock: 0,
            grid_x: None,
            grid_y: None,
            zone_label: None,
            visibility: MessageVisibility::Public,
            ..Default::default()
        }];
        let strip = format_combat_tick_strip_html(1, 17, &combatants, Some(7));
        assert!(strip.contains("is-now"));
        assert!(strip.contains("is-planned"));
        assert!(strip.contains("Planned completion: <strong>Tick 24</strong> (W2, 6.00s)"));

        let melee_outer = format_combat_technique_catalog_html(
            CombatTabMode::Melee,
            Some(CombatTechniqueId::Punch),
            MeasureBand::OuterEdge,
            GroundRole::Standing,
            2,
            4,
            1,
            OpeningTier::None,
            Some(MartialStyleId::Boxing),
            3,
            &[],
        );
        assert!(melee_outer.contains("Melee Technique"));
        assert!(melee_outer.contains("Blitz!"));
        assert!(melee_outer.contains("Blocked"));
        assert!(melee_outer.contains("is-selected"));
        assert!(!melee_outer.contains("Deliberate Aimed Shot"));

        let pillar_ranks = [(StylePillarId::HandStriking, 2)];
        let melee_pillar = format_combat_technique_catalog_html(
            CombatTabMode::Melee,
            Some(CombatTechniqueId::Punch),
            MeasureBand::Pocket,
            GroundRole::Standing,
            2,
            2,
            1,
            OpeningTier::None,
            None,
            2,
            &pillar_ranks,
        );
        assert!(melee_pillar.contains("Pillar OK"));
        assert!(melee_pillar.contains("Improv") || melee_pillar.contains("Locked"));

        let ranged_cat = format_combat_technique_catalog_html(
            CombatTabMode::Ranged,
            Some(CombatTechniqueId::DeliberateAimedShot),
            MeasureBand::OutOfMeasure,
            GroundRole::Standing,
            2,
            2,
            1,
            OpeningTier::None,
            None,
            3,
            &[],
        );
        assert!(ranged_cat.contains("Ranged Technique"));
        assert!(ranged_cat.contains("Deliberate Aimed Shot"));
        assert!(ranged_cat.contains("Full Acc"));
        assert!(!ranged_cat.contains("Head Butt"));

        let ct = CombatTrackerState {
            session_id: "s-1".to_string(),
            combat_active: true,
            round: 2,
            tick: 24,
            table: satya_schema::CombatTableContext {
                combat_mode: Some("ranged".to_string()),
                measure_band: Some("clinch".to_string()),
                ranged_distance_m: Some(85),
                ranged_cover_mod: Some(4),
            },
            combatants: vec![CombatantTickEntry {
                entity_id: "u-sara".to_string(),
                display_name: "Sara".to_string(),
                role_or_faction: "Player".to_string(),
                ooda_score: 13,
                next_action_tick: 24,
                tactical: satya_schema::CombatantTacticalState {
                    posture: Some("aggressive".to_string()),
                    ground_role: Some("top".to_string()),
                    opening_tier: Some("clean".to_string()),
                    morale_state: Some("rage".to_string()),
                    effective_cuf_n: Some(3),
                    active_technique: Some("punch".to_string()),
                    triad_t: Some(8),
                    triad_c: Some(6),
                    triad_f: Some(5),
                    post_action_guard: Some(5),
                    commitment_exposure: Some(2),
                    melee_weapon_id: Some("two_handed_staff_spear_riot_shield".to_string()),
                    weapon_grip: Some("two_handed".to_string()),
                    firearm_preset_id: Some("wpn_suppressed_300blk".to_string()),
                    ..Default::default()
                },
                is_unoriented_crisis: true,
                ranged_braced: true,
                ..Default::default()
            }],
            updated_at_us: 100,
        };
        let mut wb = CombatWorkbenchState::default();
        let mut sheet = CharacterSheetState::default();
        let mut planned = PlannedCombatActionState::default();
        let patch = apply_remote_combat_tracker_to_workbench(
            &ct,
            Some("u-sara"),
            Some("Sara"),
            &mut wb,
            &mut sheet,
            &mut planned,
        );
        assert_eq!(patch.combat_mode, Some(CombatTabMode::Ranged));
        assert_eq!(patch.measure_band, Some(MeasureBand::Clinch));
        assert_eq!(patch.ranged_distance_m, Some(85));
        assert_eq!(patch.ranged_cover_mod, Some(4));
        assert_eq!(patch.posture, Some(CombatPostureMode::Aggressive));
        assert_eq!(patch.ground_role, Some(GroundRole::Top));
        assert_eq!(patch.opening_tier, Some(OpeningTier::Clean));
        assert_eq!(patch.morale_state, Some(MoraleState::Rage));
        assert_eq!(sheet.morale_state, MoraleState::Rage);
        assert_eq!(patch.effective_cuf_n, Some(3));
        assert_eq!(patch.is_unoriented_crisis, Some(true));
        assert_eq!(patch.active_technique, Some(CombatTechniqueId::Punch));
        assert_eq!(patch.triad, Some((8, 6, 5)));
        assert_eq!(planned.post_action_guard, Some(5));
        assert_eq!(planned.commitment_exposure, 2);
        assert_eq!(
            wb.melee_weapon,
            Some(MeleeWeaponId::TwoHandedStaffSpearRiotShield)
        );
        assert_eq!(wb.weapon_grip, WeaponGripMode::TwoHanded);
        assert_eq!(wb.firearm_preset_id, "wpn_suppressed_300blk");
        assert!(wb.ranged_braced);

        let player_part = Participant {
            user_id: "u-sara".to_string(),
            username: "sara".to_string(),
            display_name: "Sara".to_string(),
            participant_kind: ParticipantKind::Human,
            role: SessionRole::Player,
            character_id: None,
            ai_agent_info: None,
        };
        let player_req = build_combat_workbench_sync_request(&player_part, &wb, &planned);
        assert!(player_req.is_condition_only());
        assert!(player_req.has_self_tactical_or_condition_fields());
        assert!(player_req.table.combat_mode.is_none());
        assert!(player_req.table.measure_band.is_none());
        assert!(player_req.table.ranged_distance_m.is_none());
        assert!(player_req.table.ranged_cover_mod.is_none());

        let gm_part = Participant {
            role: SessionRole::Gm,
            ..player_part
        };
        let gm_req = build_combat_workbench_sync_request(&gm_part, &wb, &planned);
        assert_eq!(gm_req.table.combat_mode.as_deref(), Some("ranged"));
        assert_eq!(gm_req.table.measure_band.as_deref(), Some("clinch"));
        assert_eq!(gm_req.table.ranged_distance_m, Some(85));
        assert_eq!(gm_req.table.ranged_cover_mod, Some(4));
    }
}
