//! Tactical Triad (`Tempo` / `Control` / `Force`) & Combat Technique helpers for `#ttrpg-drawer`
//! (`Task Resolution & Action Pool`).

use crate::wasm_client::chat_and_ttrpg::satya_update_cascade_preview;
use crate::wasm_client::dom::{
    input_value, select_value, set_display, set_html, set_input_value,
    set_select_value,
};
use crate::wasm_client::state::{
    CombatTabMode, with_state,
    with_state_mut,
};
use satya_engine::{
    CombatPostureMode, CombatTechniqueId,
    MartialStyleId, MeasureBand, MoraleState, OpeningTier, TacticalPoolEnvelope,
};
use wasm_bindgen::prelude::*;

pub use satya_ui_core::combat_views::{
    CombatWorkbenchEvalInputs, DrawerTriadInputs, DrawerTriadPreviewOutput, TriadPreset,
    compute_combat_envelope_for_chars, compute_preset_triad_allocation,
    compute_preset_triad_allocation_with_morale, default_ttrpg_triad_readout_html,
    evaluate_combat_pillar_access, evaluate_combat_workbench_preview_with_chars, evaluate_drawer_triad_preview,
    extract_character_pillar_ranks, format_combat_workbench_default_readout_html,
    format_drawer_triad_readout, resolve_combat_technique_from_select,
};

/// Computes the active character's [`TacticalPoolEnvelope`] with explicit [`MoraleState`].
/// Evaluates the Action Mode & Tactical Triad preview using active client `CharacterSheetState` characteristics.
#[must_use]
pub fn evaluate_combat_workbench_preview(
    inputs: &CombatWorkbenchEvalInputs<'_>,
) -> DrawerTriadPreviewOutput {
    let chars = with_state(|st| st.character_sheet.characteristics.clone());
    evaluate_combat_workbench_preview_with_chars(inputs, chars)
}

pub fn compute_active_combat_envelope(
    skill_c: i32,
    skill_n: usize,
    is_ranged: bool,
    fatigue_level: i32,
    wound_shock_index: f32,
    morale_state: MoraleState,
) -> TacticalPoolEnvelope {
    let chars = with_state(|st| st.character_sheet.characteristics.clone());
    compute_combat_envelope_for_chars(
        chars,
        skill_c,
        skill_n,
        is_ranged,
        fatigue_level,
        wound_shock_index,
        morale_state,
    )
}

/// Computes the active character's [`TacticalPoolEnvelope`] for the current `#ttrpg-drawer` settings.
pub fn compute_active_drawer_envelope(
    skill_c: i32,
    skill_n: usize,
    is_ranged: bool,
    fatigue_level: i32,
    wound_shock_index: f32,
) -> TacticalPoolEnvelope {
    compute_active_combat_envelope(
        skill_c,
        skill_n,
        is_ranged,
        fatigue_level,
        wound_shock_index,
        MoraleState::Steady,
    )
}

fn sync_skill_suggestion_for_technique(tech_opt: Option<CombatTechniqueId>) {
    if let Some(tid) = tech_opt {
        let spec = tid.spec();
        let current_skill = input_value("ttrpg-skill");
        if current_skill.trim().is_empty() || current_skill == "Trauma Surgery" {
            let suggested_skill = if spec.allowed_ranged && !spec.allowed_unarmed {
                "Pistols & Carbines"
            } else if spec.allowed_armed_melee && !spec.allowed_unarmed {
                "Melee Weapons"
            } else {
                "Unarmed Combat"
            };
            set_input_value("ttrpg-skill", suggested_skill);
        }
    }
}

/// Invoked when `#ttrpg-action-technique` changes in `#ttrpg-drawer`.
/// Two-way syncs `#ttrpg-stance` in the Combat Tracker, applies the Triad preset, and refreshes previews.
#[wasm_bindgen]
pub fn satya_on_drawer_technique_change() {
    let tech_raw = select_value("ttrpg-action-technique");
    let resolved = resolve_combat_technique_from_select(&tech_raw);
    set_select_value(
        "ttrpg-stance",
        resolved.map(CombatTechniqueId::as_str).unwrap_or(""),
    );
    if let Some(tid) = resolved {
        let spec = tid.spec();
        with_state_mut(|st| {
            if spec.allowed_ranged && !spec.allowed_unarmed {
                st.combat_workbench.mode = CombatTabMode::Ranged;
            } else if !spec.allowed_ranged {
                st.combat_workbench.mode = CombatTabMode::Melee;
            }
        });
    }
    sync_skill_suggestion_for_technique(resolved);
    satya_apply_triad_preset();
    satya_update_cascade_preview();
}

/// Invoked when `#ttrpg-stance` changes in `#notebook-pane-combat` (`Combat Tracker`).
/// Two-way syncs `#ttrpg-action-technique` in `#ttrpg-drawer`, applies the Triad preset, and refreshes previews.
#[wasm_bindgen]
pub fn satya_on_combat_tracker_technique_change() {
    let stance_raw = select_value("ttrpg-stance");
    let resolved = resolve_combat_technique_from_select(&stance_raw);
    set_select_value(
        "ttrpg-action-technique",
        resolved
            .map(CombatTechniqueId::as_str)
            .unwrap_or("non_combat"),
    );
    if let Some(tid) = resolved {
        let spec = tid.spec();
        with_state_mut(|st| {
            if spec.allowed_ranged && !spec.allowed_unarmed {
                st.combat_workbench.mode = CombatTabMode::Ranged;
            } else if !spec.allowed_ranged {
                st.combat_workbench.mode = CombatTabMode::Melee;
            }
        });
    }
    sync_skill_suggestion_for_technique(resolved);
    satya_apply_triad_preset();
    satya_update_cascade_preview();
}

/// DOM inputs shared across `#ttrpg-drawer` triad preset/preview handlers and `satya_roll_task`.
#[derive(Debug, Clone)]
pub(crate) struct TtrpgDrawerInputs {
    pub technique_raw: String,
    pub tempo: Option<i32>,
    pub control: Option<i32>,
    pub force: Option<i32>,
    pub skill_n: usize,
    pub control_c: i32,
    pub fatigue: i32,
    pub wound_shock: f32,
    pub posture: CombatPostureMode,
    pub measure: MeasureBand,
    pub opening: OpeningTier,
    pub martial_style: Option<MartialStyleId>,
}

impl TtrpgDrawerInputs {
    pub(crate) fn read_from_dom() -> Self {
        let style_raw = select_value("ttrpg-martial-style");
        Self {
            technique_raw: select_value("ttrpg-action-technique"),
            tempo: input_value("ttrpg-pool-tempo").parse::<i32>().ok(),
            control: input_value("ttrpg-pool-control").parse::<i32>().ok(),
            force: input_value("ttrpg-pool-force").parse::<i32>().ok(),
            skill_n: input_value("ttrpg-skill-level")
                .parse::<usize>()
                .unwrap_or(3)
                .clamp(1, 10),
            control_c: input_value("ttrpg-control-c")
                .parse::<i32>()
                .unwrap_or(12)
                .clamp(1, 20),
            fatigue: input_value("ttrpg-fatigue").parse::<i32>().unwrap_or(0),
            wound_shock: input_value("ttrpg-wound-shock")
                .parse::<f32>()
                .unwrap_or(0.0),
            posture: CombatPostureMode::from_code_str(&select_value("ttrpg-combat-posture"))
                .unwrap_or(CombatPostureMode::Neutral),
            measure: MeasureBand::from_code_str(&select_value("ttrpg-melee-measure"))
                .unwrap_or(MeasureBand::Pocket),
            opening: OpeningTier::from_code_str(&select_value("ttrpg-melee-opening"))
                .unwrap_or(OpeningTier::None),
            martial_style: if style_raw.trim().is_empty() {
                None
            } else {
                MartialStyleId::from_code_str(&style_raw)
            },
        }
    }
}

/// Applies the selected `#ttrpg-triad-preset` (`"balanced"`, `"blitz_tempo"`, `"max_control"`, `"heavy_force"`)
/// to `#ttrpg-pool-tempo`, `#ttrpg-pool-control`, and `#ttrpg-pool-force` (and `#combat-pool-*`), obeying active [`MoraleState`].
#[wasm_bindgen]
pub fn satya_apply_triad_preset() {
    let preset = select_value("ttrpg-triad-preset");
    set_select_value(
        "combat-triad-preset",
        if preset.is_empty() {
            "balanced"
        } else {
            &preset
        },
    );
    if preset == "custom" {
        satya_update_drawer_triad_preview();
        return;
    }
    let inputs = TtrpgDrawerInputs::read_from_dom();
    let (morale_state, wb_mode) =
        with_state(|st| (st.combat_workbench.morale_state, st.combat_workbench.mode));
    let is_ranged = resolve_combat_technique_from_select(&inputs.technique_raw)
        .map(|tid| tid.spec().allowed_ranged && !tid.spec().allowed_unarmed)
        .unwrap_or(wb_mode == CombatTabMode::Ranged);

    let env = compute_active_combat_envelope(
        inputs.control_c,
        inputs.skill_n,
        is_ranged,
        inputs.fatigue,
        inputs.wound_shock,
        morale_state,
    );
    let (t, c, f) = compute_preset_triad_allocation_with_morale(
        &env,
        if preset.is_empty() {
            "balanced"
        } else {
            &preset
        },
        morale_state,
    );
    set_input_value("ttrpg-pool-tempo", &t.to_string());
    set_input_value("ttrpg-pool-control", &c.to_string());
    set_input_value("ttrpg-pool-force", &f.to_string());
    set_input_value("combat-pool-tempo", &t.to_string());
    set_input_value("combat-pool-control", &c.to_string());
    set_input_value("combat-pool-force", &f.to_string());
    satya_update_drawer_triad_preview();
}

/// Recalculates and updates `#combat-action-mode-readout`, `#ttrpg-triad-warning`,
/// `SatyaWasmState::planned_combat_action`, Combat Workbench controls, and `#combat-tracker-list`
/// when `T`, `C`, `F`, or any drawer/workbench stat changes.
#[wasm_bindgen]
pub fn satya_update_drawer_triad_preview() {
    let inputs = TtrpgDrawerInputs::read_from_dom();
    let tempo = inputs.tempo.unwrap_or(7).max(0);
    let control = inputs.control.unwrap_or(7).max(0);
    let force = inputs.force.unwrap_or(7).max(0);

    set_input_value("combat-pool-tempo", &tempo.to_string());
    set_input_value("combat-pool-control", &control.to_string());
    set_input_value("combat-pool-force", &force.to_string());
    let drawer_preset = select_value("ttrpg-triad-preset");
    if !drawer_preset.is_empty() {
        set_select_value("combat-triad-preset", &drawer_preset);
    }

    let (wb, hgt_m, kin, pillar_ranks) = with_state(|st| {
        let chars = &st.character_sheet.characteristics;
        let hgt = if chars.hgt_m > 0.5 { chars.hgt_m } else { 1.75 };
        let k = if chars.kin > 0 { chars.kin } else { 10 };
        let ranks = extract_character_pillar_ranks(&st.character_sheet.skills);
        (st.combat_workbench.clone(), hgt, k, ranks)
    });

    let out = evaluate_combat_workbench_preview(&CombatWorkbenchEvalInputs {
        triad: DrawerTriadInputs {
            technique_raw: &inputs.technique_raw,
            tempo,
            control,
            force,
            skill_c: inputs.control_c,
            skill_n: inputs.skill_n,
            fatigue_level: inputs.fatigue,
            wound_shock_index: inputs.wound_shock,
            posture: inputs.posture,
            measure: inputs.measure,
            opening: inputs.opening,
            martial_style: inputs.martial_style,
        },
        mode: wb.mode,
        morale_state: wb.morale_state,
        effective_cuf_n: Some(wb.effective_cuf_n),
        is_unoriented_crisis: wb.is_unoriented_crisis,
        ground_role: wb.ground_role,
        pillar_ranks: &pillar_ranks,
        melee_weapon: wb.melee_weapon,
        weapon_grip: wb.weapon_grip,
        hgt_m,
        kin,
        elevation_diff_m: wb.elevation_diff_m,
        opponent_reach_index: wb.opponent_reach_index,
        defender_guard_ref: wb.defender_guard_ref,
        is_poised_opponent: wb.is_poised_opponent,
        firearm_preset_id: &wb.firearm_preset_id,
        ranged_distance_m: wb.ranged_distance_m,
        ranged_braced: wb.ranged_braced,
        ranged_cover_mod: wb.ranged_cover_mod,
    });
    set_html("combat-action-mode-readout", &out.combat_tracker_html);
    if let Some(warn) = out.drawer_warning_html {
        set_html("ttrpg-triad-warning", &warn);
        set_display("ttrpg-triad-warning", "flex");
    } else {
        set_html("ttrpg-triad-warning", "");
        set_display("ttrpg-triad-warning", "none");
    }
    let effective_mode = out.planned_action.combat_mode;
    with_state_mut(|st| {
        st.combat_workbench.mode = effective_mode;
        st.planned_combat_action = out.planned_action;
    });
    crate::wasm_client::notebook::render_combat_tracker();
}

#[cfg(test)]
mod tests {
    use super::*;
    use satya_engine::{GroundRole, TechniqueAccessStatus, WeaponGripMode};

    #[test]
    fn test_compute_preset_triad_allocation_respects_caps_and_p_eff() {
        let mut env = compute_active_drawer_envelope(12, 3, false, 0, 0.0);
        for preset in ["balanced", "blitz_tempo", "max_control", "heavy_force"] {
            let (t, c, f) = compute_preset_triad_allocation(&env, preset);
            assert!(
                t >= 0 && t <= env.tempo_cap,
                "tempo cap violated for {preset}"
            );
            assert!(
                c >= 0 && c <= env.control_cap,
                "control cap violated for {preset}"
            );
            assert!(
                f >= 0 && f <= env.force_cap,
                "force cap violated for {preset}"
            );
            assert!(
                t + c + f <= env.p_eff,
                "sum {} exceeded p_eff {} for {preset}",
                t + c + f,
                env.p_eff
            );
        }

        // Verify tight fatigue/wound-shock clamping when 3 * neutral_baseline_b > p_eff
        env.p_eff = 8;
        env.tempo_cap = 5;
        env.control_cap = 6;
        env.force_cap = 4;
        env.neutral_baseline_b = 5;
        let (tb, cb, fb) = compute_preset_triad_allocation(&env, "balanced");
        assert!(tb <= 5 && cb <= 6 && fb <= 4);
        assert_eq!(tb + cb + fb, 8);
    }

    #[test]
    fn test_format_drawer_triad_readout_non_combat_and_technique_modes() {
        let non_combat = format_drawer_triad_readout("non_combat", 7, 7, 7, 12, 3, 0, 0.0);
        assert!(non_combat.contains("Non-Combat Task"));
        assert!(non_combat.contains("Tactical Pool P_eff"));

        let env = compute_active_drawer_envelope(12, 3, false, 0, 0.0);
        let (t, c, f) = compute_preset_triad_allocation(&env, "balanced");
        let punch_ok = format_drawer_triad_readout("punch", t, c, f, 12, 3, 0, 0.0);
        assert!(punch_ok.contains("Valid T/C/F"));
        assert!(punch_ok.contains("Effective"));
        assert!(punch_ok.contains("Ticks ("));

        let punch_over = format_drawer_triad_readout("punch", 30, 30, 30, 12, 3, 0, 0.0);
        assert!(punch_over.contains("Violation"));
    }

    #[test]
    fn test_resolve_combat_technique_and_drawer_warning_behavior() {
        assert_eq!(resolve_combat_technique_from_select(""), None);
        assert_eq!(resolve_combat_technique_from_select("non_combat"), None);
        assert_eq!(
            resolve_combat_technique_from_select("POWER"),
            Some(CombatTechniqueId::Swing)
        );
        assert_eq!(
            resolve_combat_technique_from_select("RANGED_SNAP"),
            Some(CombatTechniqueId::SnapShot)
        );
        assert_eq!(
            resolve_combat_technique_from_select("punch"),
            Some(CombatTechniqueId::Punch)
        );

        let non_combat_out = evaluate_drawer_triad_preview(&DrawerTriadInputs {
            technique_raw: "non_combat",
            tempo: 7,
            control: 7,
            force: 7,
            skill_c: 12,
            skill_n: 3,
            fatigue_level: 0,
            wound_shock_index: 0.0,
            posture: CombatPostureMode::Neutral,
            measure: MeasureBand::Pocket,
            opening: OpeningTier::None,
            martial_style: None,
        });
        assert!(non_combat_out.drawer_warning_html.is_none());
        assert_eq!(non_combat_out.planned_action.technique, None);
        assert!(non_combat_out.planned_action.valid);

        let env = compute_active_drawer_envelope(12, 3, false, 0, 0.0);
        let (t, c, f) = compute_preset_triad_allocation(&env, "balanced");
        let valid_out = evaluate_drawer_triad_preview(&DrawerTriadInputs {
            technique_raw: "punch",
            tempo: t,
            control: c,
            force: f,
            skill_c: 12,
            skill_n: 3,
            fatigue_level: 0,
            wound_shock_index: 0.0,
            posture: CombatPostureMode::Neutral,
            measure: MeasureBand::Pocket,
            opening: OpeningTier::None,
            martial_style: None,
        });
        assert!(valid_out.drawer_warning_html.is_none());
        assert_eq!(valid_out.planned_action.technique_code(), Some("punch"));
        assert!(valid_out.planned_action.effective_tc.is_some());
        assert!(valid_out.planned_action.valid);

        let bad_out = evaluate_drawer_triad_preview(&DrawerTriadInputs {
            technique_raw: "punch",
            tempo: 25,
            control: 25,
            force: 25,
            skill_c: 12,
            skill_n: 3,
            fatigue_level: 0,
            wound_shock_index: 0.0,
            posture: CombatPostureMode::Neutral,
            measure: MeasureBand::Pocket,
            opening: OpeningTier::None,
            martial_style: None,
        });
        let warn = bad_out
            .drawer_warning_html
            .expect("violation warning must emit on illegal T/C/F");
        assert!(warn.contains("T/C/F Violation"));
        assert!(warn.contains("window.satyaSelectNotebookTab('combat')"));
        assert!(!bad_out.planned_action.valid);
    }

    #[test]
    fn test_melee_engagement_posture_measure_opening_and_style_gates() {
        // Note: Default thread-local CharacterSheetState::empty() has 10 across base characteristics
        // (T_max=10, C_max=10, F_max=10, OODA=10 -> for C=13, N=3: C_combat=11, P_eff=20, B=6).
        // 1. Neutral Probe at OuterEdge costs 0 Exertion and builds high Post-Action Guard
        let probe_out = evaluate_drawer_triad_preview(&DrawerTriadInputs {
            technique_raw: "probe",
            tempo: 7,
            control: 10,
            force: 3,
            skill_c: 13,
            skill_n: 3,
            fatigue_level: 0,
            wound_shock_index: 0.0,
            posture: CombatPostureMode::Neutral,
            measure: MeasureBand::OuterEdge,
            opening: OpeningTier::None,
            martial_style: Some(MartialStyleId::MuayThaiKickboxing),
        });
        assert!(probe_out.planned_action.valid);
        assert!(probe_out.combat_tracker_html.contains("Exertion=<strong>+0</strong>"));
        assert_eq!(probe_out.planned_action.commitment_exposure, 0);
        assert_eq!(
            probe_out.planned_action.style_access,
            TechniqueAccessStatus::Unlocked
        );

        // 2. Kick in Clinch triggers a Measure legality violation
        let clinch_kick = evaluate_drawer_triad_preview(&DrawerTriadInputs {
            technique_raw: "kick",
            tempo: 7,
            control: 7,
            force: 6,
            skill_c: 12,
            skill_n: 3,
            fatigue_level: 0,
            wound_shock_index: 0.0,
            posture: CombatPostureMode::Neutral,
            measure: MeasureBand::Clinch,
            opening: OpeningTier::None,
            martial_style: Some(MartialStyleId::MuayThaiKickboxing),
        });
        assert!(!clinch_kick.planned_action.valid);
        assert!(clinch_kick.combat_tracker_html.contains("Clinch"));

        // 3. Lock under MuayThaiKickboxing N=3 is LockedRequiresTraining
        let locked_lock = evaluate_drawer_triad_preview(&DrawerTriadInputs {
            technique_raw: "lock",
            tempo: 5,
            control: 9,
            force: 6,
            skill_c: 12,
            skill_n: 3,
            fatigue_level: 0,
            wound_shock_index: 0.0,
            posture: CombatPostureMode::Neutral,
            measure: MeasureBand::Clinch,
            opening: OpeningTier::Clean,
            martial_style: Some(MartialStyleId::MuayThaiKickboxing),
        });
        assert!(!locked_lock.planned_action.valid);
        assert_eq!(
            locked_lock.planned_action.style_access,
            TechniqueAccessStatus::LockedRequiresTraining
        );
        assert!(locked_lock.combat_tracker_html.contains("LOCKED"));

        // 4. Clean Opening halves Commitment Exposure on Punch
        let clean_punch = evaluate_drawer_triad_preview(&DrawerTriadInputs {
            technique_raw: "punch",
            tempo: 9,
            control: 9,
            force: 2,
            skill_c: 13,
            skill_n: 3,
            fatigue_level: 0,
            wound_shock_index: 0.0,
            posture: CombatPostureMode::Neutral,
            measure: MeasureBand::Pocket,
            opening: OpeningTier::Clean,
            martial_style: Some(MartialStyleId::MuayThaiKickboxing),
        });
        assert!(clean_punch.planned_action.valid);
        assert_eq!(clean_punch.planned_action.commitment_exposure, 1);
        assert_eq!(clean_punch.planned_action.post_action_guard, Some(9));
    }

    #[test]
    fn test_combat_workbench_morale_clamps_reach_blitz_and_ranged_ballistics() {
        let base_env = compute_active_combat_envelope(12, 3, false, 0, 0.0, MoraleState::Steady);
        let rage_env = compute_active_combat_envelope(12, 3, false, 0, 0.0, MoraleState::Rage);
        assert_eq!(rage_env.p_eff, base_env.p_eff + 2);

        let (rt, rc, rf) =
            compute_preset_triad_allocation_with_morale(&rage_env, "balanced", MoraleState::Rage);
        assert!(rf >= (rage_env.p_eff / 2).min(rage_env.force_cap));
        assert!(rc <= (rage_env.p_eff / 4).min(rage_env.control_cap));
        assert_eq!(rt + rc + rf, rage_env.p_eff);

        let broken_env =
            compute_active_combat_envelope(12, 3, false, 0, 0.0, MoraleState::Broken);
        let (_, _, bf) = compute_preset_triad_allocation_with_morale(
            &broken_env,
            "heavy_force",
            MoraleState::Broken,
        );
        assert_eq!(bf, 0);

        let panic_env = compute_active_combat_envelope(12, 3, false, 0, 0.0, MoraleState::Panic);
        let (pt, pc, pf) =
            compute_preset_triad_allocation_with_morale(&panic_env, "balanced", MoraleState::Panic);
        assert_eq!((pc, pf), (0, 0));
        assert!(pt > 0);

        // OuterEdge Reach Blitz warning + Naked Counter risk
        let blitz_out = evaluate_combat_workbench_preview(&CombatWorkbenchEvalInputs {
            triad: DrawerTriadInputs {
                technique_raw: "punch",
                tempo: 7,
                control: 4,
                force: 9,
                skill_c: 12,
                skill_n: 3,
                fatigue_level: 0,
                wound_shock_index: 0.0,
                posture: CombatPostureMode::Neutral,
                measure: MeasureBand::OuterEdge,
                opening: OpeningTier::None,
                martial_style: None,
            },
            mode: CombatTabMode::Melee,
            morale_state: MoraleState::Steady,
            effective_cuf_n: Some(1),
            is_unoriented_crisis: true,
            ground_role: GroundRole::Standing,
            pillar_ranks: &[],
            melee_weapon: None,
            weapon_grip: WeaponGripMode::OneHanded,
            hgt_m: 1.75,
            kin: 10,
            elevation_diff_m: 0.0,
            opponent_reach_index: 6,
            defender_guard_ref: 8,
            is_poised_opponent: true,
            firearm_preset_id: "hk416_carbine_556",
            ranged_distance_m: 25.0,
            ranged_braced: false,
            ranged_cover_mod: 0,
        });
        assert!(blitz_out.planned_action.reach_blitz_warning);
        assert!(blitz_out.combat_tracker_html.contains("REACH BLITZ STOP-HIT"));
        assert!(blitz_out.combat_tracker_html.contains("CUF 1 Crisis Freeze"));

        // Ranged firearm ballistics + cover + bracing
        let ranged_out = evaluate_combat_workbench_preview(&CombatWorkbenchEvalInputs {
            triad: DrawerTriadInputs {
                technique_raw: "deliberate_aimed_shot",
                tempo: 6,
                control: 8,
                force: 6,
                skill_c: 12,
                skill_n: 3,
                fatigue_level: 0,
                wound_shock_index: 0.0,
                posture: CombatPostureMode::Neutral,
                measure: MeasureBand::OutOfMeasure,
                opening: OpeningTier::None,
                martial_style: None,
            },
            mode: CombatTabMode::Ranged,
            morale_state: MoraleState::Steady,
            effective_cuf_n: Some(2),
            is_unoriented_crisis: false,
            ground_role: GroundRole::Standing,
            pillar_ranks: &[],
            melee_weapon: None,
            weapon_grip: WeaponGripMode::OneHanded,
            hgt_m: 1.75,
            kin: 10,
            elevation_diff_m: 0.0,
            opponent_reach_index: 2,
            defender_guard_ref: 7,
            is_poised_opponent: true,
            firearm_preset_id: "hk416_carbine_556",
            ranged_distance_m: 100.0,
            ranged_braced: true,
            ranged_cover_mod: 4,
        });
        assert!(ranged_out.planned_action.valid);
        assert_eq!(ranged_out.planned_action.combat_mode, CombatTabMode::Ranged);
        assert!(ranged_out.combat_tracker_html.contains("hk416_carbine_556"));
        assert!(ranged_out.combat_tracker_html.contains("Braced (-3 R)"));
        assert!(ranged_out.combat_tracker_html.contains("Full Acc Active"));
    }
}
