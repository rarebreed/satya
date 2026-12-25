//! Tactical Triad (`Tempo` / `Control` / `Force`) & Combat Technique helpers for `#ttrpg-drawer`
//! (`Task Resolution & Action Pool`).

use crate::wasm_client::chat_and_ttrpg::satya_update_cascade_preview;
use crate::wasm_client::dom::{
    escape_html, input_value, select_value, set_display, set_html, set_input_value,
    set_select_value,
};
use crate::wasm_client::state::{
    CombatTabMode, CombatWorkbenchState, PlannedCombatActionState, SECONDS_PER_TICK, with_state,
    with_state_mut,
};
use satya_engine::{
    ActionTimeFactorParams, CANONICAL_FIREARM_PRESETS, CharacterCharacteristics, CombatDomain,
    CombatMoveCategory, CombatPostureMode, CombatTechniqueId, EffectiveReachInput, GroundRole,
    MartialStyleId, MeasureBand, MeleeWeaponId, MoraleState, OpeningTier,
    PillarTechniqueAccessResult, StylePillarId, TacticalPoolEnvelope, TacticalPoolParams,
    TechniqueAccessStatus, TechniqueMeasureLegalityInput, TechniqueSkillAccessResult,
    TechniqueTriadEvalParams, Triad, WeaponErgonomicFamily, WeaponFamiliarityStatus,
    WeaponGripMode, compute_effective_melee_reach, compute_tactical_pool,
    evaluate_granular_firearm_ballistics, evaluate_pillar_skills_access,
    evaluate_technique_measure_legality, evaluate_technique_with_triad, lookup_firearm_preset,
    style_waives_prone_tempo_penalty,
};
use std::collections::BTreeMap;
use wasm_bindgen::prelude::*;

/// Inputs for evaluating the Action Mode & Tactical Triad (`T / C / F`) preview shared between
/// `#ttrpg-drawer` and `#notebook-pane-combat`.
#[derive(Debug, Clone, Copy)]
pub struct DrawerTriadInputs<'a> {
    pub technique_raw: &'a str,
    pub tempo: i32,
    pub control: i32,
    pub force: i32,
    pub skill_c: i32,
    pub skill_n: usize,
    pub fatigue_level: i32,
    pub wound_shock_index: f32,
    pub posture: CombatPostureMode,
    pub measure: MeasureBand,
    pub opening: OpeningTier,
    pub martial_style: Option<MartialStyleId>,
}

/// Extracts active 6-Pillar Tree 5 combat skill ranks `(StylePillarId, N)` from a character's skill map.
#[must_use]
pub fn extract_character_pillar_ranks(
    skills: &BTreeMap<satya_schema::SkillId, usize>,
) -> Vec<(StylePillarId, usize)> {
    let mut best: BTreeMap<StylePillarId, usize> = BTreeMap::new();
    for (skill_id, &rank) in skills {
        if rank > 0
            && let Some(pillar) = StylePillarId::from_skill_id(skill_id.as_str())
        {
            best.entry(pillar)
                .and_modify(|cur| *cur = (*cur).max(rank))
                .or_insert(rank);
        }
    }
    best.into_iter().collect()
}

/// Evaluates 6-Pillar technique access and armed ergonomic familiarity for the Combat Tab.
#[must_use]
pub fn evaluate_combat_pillar_access(
    pillar_ranks: &[(StylePillarId, usize)],
    technique: CombatTechniqueId,
    weapon_id: Option<MeleeWeaponId>,
    weapon_grip: Option<WeaponGripMode>,
) -> PillarTechniqueAccessResult {
    let armed_n = pillar_ranks
        .iter()
        .filter(|&&(p, _)| p == StylePillarId::ArmedWeaponry)
        .map(|&(_, n)| n)
        .max()
        .unwrap_or(0);
    let trained_families: Vec<WeaponErgonomicFamily> = match weapon_id {
        Some(wid) if armed_n >= 1 => {
            let spec = wid.spec();
            let fam = spec
                .resolve_for_grip(weapon_grip)
                .map_or(spec.family, |eff| eff.family);
            vec![fam]
        }
        _ => Vec::new(),
    };
    evaluate_pillar_skills_access(
        pillar_ranks,
        &trained_families,
        &[],
        true,
        &[],
        technique,
        weapon_id,
        weapon_grip,
    )
}

/// Full Combat Workbench evaluation inputs supporting both Melee geometry/Reach/Exposure/Morale/CUF
/// and Ranged firearm ballistics/bracing/cover (`#notebook-pane-combat`).
#[derive(Debug, Clone, Copy)]
pub struct CombatWorkbenchEvalInputs<'a> {
    pub technique_raw: &'a str,
    pub mode: CombatTabMode,
    pub tempo: i32,
    pub control: i32,
    pub force: i32,
    pub skill_c: i32,
    pub skill_n: usize,
    pub fatigue_level: i32,
    pub wound_shock_index: f32,
    pub morale_state: MoraleState,
    pub effective_cuf_n: Option<usize>,
    pub is_unoriented_crisis: bool,
    pub posture: CombatPostureMode,
    pub measure: MeasureBand,
    pub ground_role: GroundRole,
    pub opening: OpeningTier,
    pub martial_style: Option<MartialStyleId>,
    pub pillar_ranks: &'a [(StylePillarId, usize)],
    pub melee_weapon: Option<MeleeWeaponId>,
    pub weapon_grip: WeaponGripMode,
    pub hgt_m: f64,
    pub kin: i32,
    pub elevation_diff_m: f64,
    pub opponent_reach_index: i32,
    pub defender_guard_ref: i32,
    pub is_poised_opponent: bool,
    pub firearm_preset_id: &'a str,
    pub ranged_distance_m: f64,
    pub ranged_braced: bool,
    pub ranged_cover_mod: i32,
}

impl<'a> From<&DrawerTriadInputs<'a>> for CombatWorkbenchEvalInputs<'a> {
    fn from(d: &DrawerTriadInputs<'a>) -> Self {
        Self {
            technique_raw: d.technique_raw,
            mode: CombatTabMode::Melee,
            tempo: d.tempo,
            control: d.control,
            force: d.force,
            skill_c: d.skill_c,
            skill_n: d.skill_n,
            fatigue_level: d.fatigue_level,
            wound_shock_index: d.wound_shock_index,
            morale_state: MoraleState::Steady,
            effective_cuf_n: None,
            is_unoriented_crisis: false,
            posture: d.posture,
            measure: d.measure,
            ground_role: if d.measure.is_ground() {
                GroundRole::NeutralGround
            } else {
                GroundRole::Standing
            },
            opening: d.opening,
            martial_style: d.martial_style,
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
            ranged_distance_m: 25.0,
            ranged_braced: false,
            ranged_cover_mod: 0,
        }
    }
}

/// Pure output of [`evaluate_drawer_triad_preview`] for Combat Tracker display,
/// Task Roller pool-violation warnings, and [`PlannedCombatActionState`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawerTriadPreviewOutput {
    pub combat_tracker_html: String,
    pub drawer_warning_html: Option<String>,
    pub planned_action: PlannedCombatActionState,
}

/// Resolves a `<select>` option value (either a legacy [`satya_schema::CombatStance`] code or a
/// canonical [`CombatTechniqueId`] code) into an optional [`CombatTechniqueId`].
#[must_use]
pub fn resolve_combat_technique_from_select(raw: &str) -> Option<CombatTechniqueId> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("non_combat")
        || trimmed.eq_ignore_ascii_case("none")
    {
        return None;
    }
    match trimmed {
        "POWER" => Some(CombatTechniqueId::Swing),
        "MANEUVER" => Some(CombatTechniqueId::Probe),
        "STABILITY" => Some(CombatTechniqueId::Parry),
        "RANGED_AIMED" => Some(CombatTechniqueId::DeliberateAimedShot),
        "RANGED_SNAP" => Some(CombatTechniqueId::SnapShot),
        _ => CombatTechniqueId::from_code_str(trimmed),
    }
}

/// Pure envelope computation from explicit [`CharacterCharacteristics`], Morale, and condition sliders.
#[must_use]
pub fn compute_combat_envelope_for_chars(
    mut chars: CharacterCharacteristics,
    skill_c: i32,
    skill_n: usize,
    is_ranged: bool,
    fatigue_level: i32,
    wound_shock_index: f32,
    morale_state: MoraleState,
) -> TacticalPoolEnvelope {
    if chars.spd <= 0 {
        chars.spd = skill_c.clamp(8, 18);
    }
    if chars.for_stat <= 0 {
        chars.for_stat = skill_c.clamp(8, 18);
    }
    if chars.dex <= 0 {
        chars.dex = skill_c.clamp(8, 18);
    }
    let params = TacticalPoolParams {
        chars,
        skill_c: skill_c.clamp(1, 20),
        skill_n: skill_n.clamp(1, 10),
        is_ranged,
        fatigue_level: fatigue_level.max(0),
        wound_shock_index: wound_shock_index.round() as i32,
        morale_state,
        ..Default::default()
    };
    compute_tactical_pool(&params)
}

/// Computes the active character's [`TacticalPoolEnvelope`] with explicit [`MoraleState`].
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

/// Quick Tactical Triad (`T / C / F`) allocation preset in `#ttrpg-triad-preset`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TriadPreset {
    #[default]
    Balanced,
    BlitzTempo,
    MaxControl,
    HeavyForce,
}

impl TriadPreset {
    /// Parses a UI preset slug (`"balanced"`, `"blitz_tempo"`, `"max_control"`, `"heavy_force"`).
    #[must_use]
    pub fn from_slug(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "blitz_tempo" => Self::BlitzTempo,
            "max_control" => Self::MaxControl,
            "heavy_force" => Self::HeavyForce,
            _ => Self::Balanced,
        }
    }
}

/// Computes a valid `(Tempo, Control, Force)` integer split for a preset mode obeying
/// `envelope.p_eff`, aspect ceilings, and [`MoraleState`] allocation rules.
#[must_use]
pub fn compute_preset_triad_allocation_with_morale(
    envelope: &TacticalPoolEnvelope,
    preset: &str,
    morale_state: MoraleState,
) -> (i32, i32, i32) {
    let b = envelope.neutral_baseline_b;
    let p_eff = envelope.p_eff.max(0);
    let t_cap = envelope.tempo_cap.max(0);
    let c_cap = envelope.control_cap.max(0);
    let f_cap = envelope.force_cap.max(0);
    let preset_kind = TriadPreset::from_slug(preset);

    match morale_state {
        MoraleState::Panic => {
            return (t_cap.min(p_eff), 0, 0);
        }
        MoraleState::Broken => {
            let (t, c) = if preset_kind == TriadPreset::BlitzTempo {
                let t0 = t_cap.min(p_eff);
                let c0 = (p_eff - t0).min(c_cap);
                (t0, c0)
            } else {
                let c0 = c_cap.min(p_eff);
                let t0 = (p_eff - c0).min(t_cap);
                (t0, c0)
            };
            return (t, c, 0);
        }
        _ => {}
    }

    let (mut t, mut c, mut f) = match preset_kind {
        TriadPreset::BlitzTempo => {
            let t0 = t_cap.min(p_eff);
            let rem = (p_eff - t0).max(0);
            let c0 = (rem / 2).min(c_cap);
            let f0 = (rem - c0).min(f_cap);
            (t0, c0, f0)
        }
        TriadPreset::MaxControl => {
            let c0 = c_cap.min(p_eff);
            let rem = (p_eff - c0).max(0);
            let t0 = (rem / 2).min(t_cap);
            let f0 = (rem - t0).min(f_cap);
            (t0, c0, f0)
        }
        TriadPreset::HeavyForce => {
            let f0 = f_cap.min(p_eff);
            let rem = (p_eff - f0).max(0);
            let c0 = (rem / 2).min(c_cap);
            let t0 = (rem - c0).min(t_cap);
            (t0, c0, f0)
        }
        TriadPreset::Balanced => (b.min(t_cap), b.min(c_cap), b.min(f_cap)),
    };

    if morale_state == MoraleState::Rage {
        let min_f = (p_eff / 2).min(f_cap);
        let max_c = (p_eff / 4).min(c_cap);
        c = c.min(max_c);
        f = f.max(min_f).min(f_cap);
        t = (p_eff - f - c).clamp(0, t_cap);
        let rem = (p_eff - t - c - f).max(0);
        f += rem.min(f_cap - f);
    } else if morale_state == MoraleState::Wavering && f > c {
        let avg = (f + c) / 2;
        c = avg.min(c_cap);
        f = avg.min(c);
        let rem = (p_eff - t - c - f).max(0);
        t += rem.min(t_cap - t);
    }

    while t + c + f > p_eff && (t > 0 || c > 0 || f > 0) {
        if f >= c && f >= t && f > 0 && morale_state != MoraleState::Rage {
            f -= 1;
        } else if t >= c && t > 0 {
            t -= 1;
        } else if c > 0 {
            c -= 1;
        } else if f > 0 {
            f -= 1;
        }
    }
    (t, c, f)
}

/// Computes a valid `(Tempo, Control, Force)` integer split for a preset mode (`"balanced"`,
/// `"blitz_tempo"`, `"max_control"`, or `"heavy_force"`) bounded by `envelope.p_eff` and aspect caps.
pub fn compute_preset_triad_allocation(
    envelope: &TacticalPoolEnvelope,
    preset: &str,
) -> (i32, i32, i32) {
    compute_preset_triad_allocation_with_morale(envelope, preset, MoraleState::Steady)
}

/// Returns the default SSR HTML for `#combat-action-mode-readout`.
pub fn default_ttrpg_triad_readout_html() -> String {
    format_drawer_triad_readout("non_combat", 7, 7, 7, 12, 3, 1, 0.0)
}

/// Evaluates the full Combat Workbench preview (Melee Geometry/Reach/Exposure/Morale/CUF or
/// Ranged Ballistics/Recoil/Cover + Morale & CUF OODA), returning `#combat-action-mode-readout`,
/// optional Task Roller warning pill, and [`PlannedCombatActionState`].
#[must_use]
pub fn evaluate_combat_workbench_preview(
    inputs: &CombatWorkbenchEvalInputs<'_>,
) -> DrawerTriadPreviewOutput {
    let tech_opt = resolve_combat_technique_from_select(inputs.technique_raw);
    let domain = match tech_opt {
        Some(tid) => {
            let spec = tid.spec();
            if spec.allowed_ranged && !spec.allowed_unarmed {
                CombatDomain::Ranged
            } else if spec.allowed_armed_melee
                && (!spec.allowed_unarmed || inputs.melee_weapon.is_some())
            {
                CombatDomain::ArmedMelee
            } else {
                CombatDomain::UnarmedMartialArts
            }
        }
        None => match inputs.mode {
            CombatTabMode::Ranged => CombatDomain::Ranged,
            CombatTabMode::Melee => CombatDomain::UnarmedMartialArts,
        },
    };
    let effective_mode = if domain == CombatDomain::Ranged {
        CombatTabMode::Ranged
    } else {
        CombatTabMode::Melee
    };

    let env = compute_active_combat_envelope(
        inputs.skill_c,
        inputs.skill_n,
        domain == CombatDomain::Ranged,
        inputs.fatigue_level,
        inputs.wound_shock_index,
        inputs.morale_state,
    );
    let tempo = inputs.tempo;
    let control = inputs.control;
    let force = inputs.force;
    let sum = tempo + control + force;

    let morale_ooda_note = format!(
        "Morale=<strong>{}</strong> (D_cog {:+}, Ori {:+}, Pivot {:+})",
        escape_html(inputs.morale_state.label()),
        inputs.morale_state.d_cog_modifier(),
        inputs.morale_state.orient_ins_modifier(),
        inputs.morale_state.ooda_reset_tick_delta(),
    );

    let (firearm_id_used, firearm_spec) = lookup_firearm_preset(inputs.firearm_preset_id)
        .map(|s| (inputs.firearm_preset_id, s))
        .unwrap_or_else(|| {
            let (id, s) = &CANONICAL_FIREARM_PRESETS[0];
            (*id, s)
        });
    let ballistics = evaluate_granular_firearm_ballistics(firearm_spec, inputs.ranged_distance_m);

    let weapon_stats_opt = inputs
        .melee_weapon
        .and_then(|wid| wid.spec().resolve_for_grip(Some(inputs.weapon_grip)).ok());
    let weapon_max_reach = weapon_stats_opt.as_ref().map_or(1, |w| w.max_reach);

    let Some(tech_id) = tech_opt else {
        let domain_hint = if effective_mode == CombatTabMode::Ranged {
            format!(
                "Firearm: <strong>{}</strong> @ {:.0}m · Imp {} · Pen {} · Recoil R {} · Acc {:+} · Cover {:+} &Delta;_ext",
                escape_html(firearm_spec.name),
                inputs.ranged_distance_m.max(0.0),
                ballistics.raw_ballistic_impact,
                ballistics.base_armor_pen,
                ballistics.base_recoil_r,
                ballistics.accuracy_acc,
                inputs.ranged_cover_mod,
            )
        } else {
            let r_eff = compute_effective_melee_reach(EffectiveReachInput {
                hgt_m: inputs.hgt_m,
                kin: inputs.kin,
                weapon_or_tech_reach_tier: weapon_max_reach,
                elevation_diff_m: inputs.elevation_diff_m,
            });
            format!(
                "Melee Ready · {morale_ooda_note} · R_eff=<strong>{}</strong> vs Opp {} · Posture=<strong>{}</strong> · Measure=<strong>{}</strong>",
                r_eff.effective_reach_index,
                inputs.opponent_reach_index,
                escape_html(inputs.posture.label()),
                escape_html(inputs.measure.label()),
            )
        };
        let combat_tracker_html = format!(
            r#"<div class="cascade-summary-header">
                <span><strong>Action Mode:</strong> Non-Combat Task (Standard 2d20 Skill Check)</span>
                <span class="mono">Tactical Pool P_eff = <strong>{}/{}</strong> · Neutral B = <strong>{}</strong> · Caps: T&le;{} · C&le;{} · F&le;{}</span>
            </div>
            <div class="mono" style="font-size:0.78rem;opacity:0.9;">
                Planned Triad: T=<strong>{tempo}</strong> · C=<strong>{control}</strong> · F=<strong>{force}</strong> (Sum {sum}/{}). {domain_hint}.
            </div>"#,
            env.p_eff,
            env.p_base,
            env.neutral_baseline_b,
            env.tempo_cap,
            env.control_cap,
            env.force_cap,
            env.p_eff,
        );
        return DrawerTriadPreviewOutput {
            combat_tracker_html,
            drawer_warning_html: None,
            planned_action: PlannedCombatActionState {
                technique: None,
                combat_mode: effective_mode,
                triad: Triad::new(tempo, control, force),
                p_eff: env.p_eff,
                effective_tc: None,
                valid: true,
                archetype_label: None,
                morale_state: inputs.morale_state,
                posture: inputs.posture,
                measure: inputs.measure,
                opening: inputs.opening,
                martial_style: inputs.martial_style,
                ..Default::default()
            },
        };
    };

    let spec = tech_id.spec();
    let tech_reach_tier = if inputs.melee_weapon.is_some()
        && matches!(
            tech_id,
            CombatTechniqueId::Thrust
                | CombatTechniqueId::Swing
                | CombatTechniqueId::Parry
                | CombatTechniqueId::Block
                | CombatTechniqueId::Counter
                | CombatTechniqueId::Trap
                | CombatTechniqueId::Disarm
                | CombatTechniqueId::Push
                | CombatTechniqueId::Probe
                | CombatTechniqueId::Feint
        ) {
        weapon_max_reach
    } else {
        spec.max_reach
    };

    let reach_res = compute_effective_melee_reach(EffectiveReachInput {
        hgt_m: inputs.hgt_m,
        kin: inputs.kin,
        weapon_or_tech_reach_tier: tech_reach_tier,
        elevation_diff_m: inputs.elevation_diff_m,
    });

    let effective_ground_role = if inputs.measure.is_ground() {
        if inputs.ground_role == GroundRole::Standing {
            GroundRole::NeutralGround
        } else {
            inputs.ground_role
        }
    } else {
        GroundRole::Standing
    };

    let legality = if domain == CombatDomain::Ranged {
        evaluate_technique_measure_legality(TechniqueMeasureLegalityInput {
            technique: tech_id,
            ..Default::default()
        })
    } else {
        evaluate_technique_measure_legality(TechniqueMeasureLegalityInput {
            technique: tech_id,
            measure: inputs.measure,
            ground_role: effective_ground_role,
            attacker_tech_reach_index: reach_res.effective_reach_index,
            defender_outer_reach_index: inputs.opponent_reach_index,
            weapon_max_reach,
            opening_tier: inputs.opening,
        })
    };

    let active_weapon_grip = inputs.melee_weapon.and_then(|wid| {
        let prof = wid.spec();
        if prof.resolve_for_grip(Some(inputs.weapon_grip)).is_ok() {
            Some(inputs.weapon_grip)
        } else {
            None
        }
    });

    let pillar_eval = if inputs.martial_style.is_none() && !inputs.pillar_ranks.is_empty() {
        Some(evaluate_combat_pillar_access(
            inputs.pillar_ranks,
            tech_id,
            inputs.melee_weapon,
            active_weapon_grip,
        ))
    } else {
        None
    };

    let waives_ground_prone_penalty = inputs
        .martial_style
        .is_some_and(|s| style_waives_prone_tempo_penalty(s, inputs.measure))
        || pillar_eval.as_ref().is_some_and(|p| {
            p.ground_trained
                && matches!(
                    inputs.measure,
                    MeasureBand::GroundNeutral | MeasureBand::GroundAdvantage
                )
        });

    let style_access_override = pillar_eval.as_ref().map(|p| TechniqueSkillAccessResult {
        style: MartialStyleId::MmaCqcHybrid,
        style_name: p
            .governing_pillar
            .map_or("6-Pillar Training", |pil| pil.label())
            .to_string(),
        technique: p.technique,
        status: p.status,
        allowed: p.allowed,
        required_skill_n: p.required_skill_n,
        delta_ext_penalty: p.delta_ext_penalty,
        tc_decide_penalty: p.tc_decide_penalty,
        tc_act_penalty: p.tc_act_penalty,
        exposure_penalty: p.exposure_penalty,
        weapon_familiarity: WeaponFamiliarityStatus::Trained,
        reason: p.reason.clone(),
    });

    let eval_params = TechniqueTriadEvalParams {
        technique: tech_id,
        domain,
        envelope: env.clone(),
        alloc: Triad::new(tempo, control, force),
        skill_level_n: inputs.skill_n.clamp(1, 10),
        time_factor_params: ActionTimeFactorParams {
            fatigue_level: inputs.fatigue_level.max(0),
            wound_shock_index: f64::from(inputs.wound_shock_index.max(0.0)),
            morale_state: inputs.morale_state,
            ..Default::default()
        },
        weapon_recoil_r: if domain == CombatDomain::Ranged {
            ballistics.base_recoil_r
        } else {
            0
        },
        weapon_acc: if domain == CombatDomain::Ranged {
            ballistics.accuracy_acc
        } else {
            0
        },
        weapon_is_braced: inputs.ranged_braced,
        posture: inputs.posture,
        opening_tier: inputs.opening,
        is_against_poised_opponent: inputs.is_poised_opponent,
        martial_style: inputs.martial_style,
        style_access_override,
        measure: if domain == CombatDomain::Ranged {
            None
        } else {
            Some(inputs.measure)
        },
        ground_role: effective_ground_role,
        waives_ground_prone_penalty,
        positional_delta_ext_override: if domain == CombatDomain::Ranged {
            None
        } else {
            Some(legality.crowding_delta_ext + legality.positional_delta_ext)
        },
        weapon_id: inputs.melee_weapon,
        weapon_grip: active_weapon_grip,
        effective_cuf_n: inputs.effective_cuf_n,
        is_unoriented_crisis: inputs.is_unoriented_crisis,
        ..Default::default()
    };
    let res = evaluate_technique_with_triad(&eval_params);
    let eff_secs = f64::from(res.effective_tc) * SECONDS_PER_TICK;

    let mut combined_violations = res.violations.clone();
    if let Some(reason) = legality.reason.as_ref()
        && !combined_violations.iter().any(|v| v == reason)
    {
        combined_violations.push(reason.clone());
    }
    let overall_valid = res.valid && legality.legal;

    let status_html = if overall_valid {
        if legality.requires_reach_blitz {
            format!(
                r#"<span class="pill pill-warn">Valid ({sum}/{}) · Reach Blitz Stop-Hit Risk!</span>"#,
                env.p_eff,
            )
        } else {
            format!(
                r#"<span class="pill pill-active">Valid T/C/F ({sum}/{}) · {}</span>"#,
                env.p_eff,
                escape_html(&res.archetype_label)
            )
        }
    } else {
        format!(
            r#"<span class="pill pill-danger">Violation ({sum}/{}): {}</span>"#,
            env.p_eff,
            escape_html(&combined_violations.join(" · "))
        )
    };

    let cuf_tag = match inputs.effective_cuf_n {
        Some(cuf) if inputs.is_unoriented_crisis && cuf <= 1 => {
            format!(" · <span class=\"pill pill-danger\">CUF {cuf} Crisis Freeze</span>")
        }
        Some(cuf) => format!(" · CUF <strong>{cuf}</strong>"),
        None => String::new(),
    };

    let detail_block_html = if domain != CombatDomain::Ranged {
        let guard_display = if res.commitment_exposure > 0 {
            let over_b = (force - env.neutral_baseline_b).max(0);
            let naked_tag = if inputs.is_poised_opponent
                && inputs.opening == OpeningTier::None
                && matches!(
                    spec.category,
                    CombatMoveCategory::Strike | CombatMoveCategory::Control
                ) {
                "+2 Naked"
            } else {
                "0 Naked"
            };
            format!(
                "<strong>{}</strong> &rarr; PAG <strong>{}</strong> (Exp -{} [F-B={}, {naked_tag}])",
                res.effective_guard,
                res.post_action_guard,
                res.commitment_exposure,
                over_b,
            )
        } else {
            format!("<strong>{}</strong> (0 Exp)", res.effective_guard)
        };
        let style_label = if let Some(ref p_acc) = pillar_eval {
            let gate = match p_acc.status {
                TechniqueAccessStatus::Unlocked => "Unlocked",
                TechniqueAccessStatus::ImprovisedPenalty => {
                    "Improvised (+4 Δ_ext, +2 TC_d, +2 Exp)"
                }
                TechniqueAccessStatus::LockedRequiresTraining => "LOCKED (Requires Pillar Training)",
            };
            let pillar_tag = p_acc
                .governing_pillar
                .map_or("Untrained", |pil| pil.label());
            let ground_note = if p_acc.ground_trained {
                " · Ground Trained"
            } else {
                ""
            };
            format!(
                " · <strong>6-Pillar:</strong> {} [{}]{ground_note}",
                escape_html(pillar_tag),
                gate
            )
        } else if let Some(style) = inputs.martial_style {
            let gate = match res.style_access_status {
                TechniqueAccessStatus::Unlocked => "Unlocked",
                TechniqueAccessStatus::ImprovisedPenalty => {
                    "Improvised (+4 Δ_ext, +2 TC_d, +2 Exp)"
                }
                TechniqueAccessStatus::LockedRequiresTraining => "LOCKED (Requires Training)",
            };
            format!(" · <strong>Style:</strong> {} [{}]", escape_html(style.label()), gate)
        } else {
            String::new()
        };
        let wpn_label = match inputs.melee_weapon {
            Some(wid) => format!(
                " · <strong>Wpn:</strong> {} ({})",
                escape_html(wid.label()),
                escape_html(active_weapon_grip.unwrap_or(inputs.weapon_grip).label())
            ),
            None => " · <strong>Unarmed</strong>".to_string(),
        };
        let reach_alert = if !legality.legal {
            format!(
                r#"<div class="combat-alert-row"><span class="pill pill-danger">ILLEGAL IN {}: {}</span></div>"#,
                escape_html(inputs.measure.label()),
                escape_html(legality.reason.as_deref().unwrap_or("Out of range")),
            )
        } else if legality.requires_reach_blitz {
            format!(
                r#"<div class="combat-alert-row"><span class="pill pill-warn">REACH BLITZ STOP-HIT: Your R_eff ({}) &lt; Opp R_eff ({}) at Outer Edge — Armed defender gets Clean Counter!</span></div>"#,
                reach_res.effective_reach_index, inputs.opponent_reach_index
            )
        } else if res.commitment_exposure > 0 && inputs.defender_guard_ref > res.post_action_guard {
            let seize = inputs.defender_guard_ref - res.post_action_guard;
            format!(
                r#"<div class="combat-alert-row"><span class="pill pill-warn">COUNTER EXPOSURE: Opp Guard {} &gt; PAG {} — On Miss: +{seize}t Seize Init (2&times; Parry); Naked Attack arms Reflex Counter!</span></div>"#,
                inputs.defender_guard_ref, res.post_action_guard
            )
        } else {
            String::new()
        };
        let control_diff = inputs.defender_guard_ref - control;
        let top_clean_note = if legality.persistent_clean_opening {
            " · <span class=\"pill pill-active\">Ground Dominant Persistent Clean Suki!</span>"
        } else {
            ""
        };
        format!(
            r#"<br/><strong>Combat Output:</strong> Guard={guard_display} · Opp Guard-C=<strong>{control_diff:+}</strong> · Root=<strong>{:.1}</strong> · Impact=<strong>{:.1}</strong> · Tech &Delta;_ext=<strong>{:+}</strong> · Exertion=<strong>+{}</strong>
            <br/><strong>Geometry &amp; Posture:</strong> R_eff=<strong>{}</strong> (vs Opp <strong>{}</strong>) · Posture=<strong>{}</strong> · Measure=<strong>{}</strong> ({}) · Opening=<strong>{}</strong>{wpn_label}{style_label}{top_clean_note}{reach_alert}"#,
            res.effective_root,
            res.strike_impact,
            res.technique_delta_ext,
            res.exertion_marks_gained,
            reach_res.effective_reach_index,
            inputs.opponent_reach_index,
            escape_html(inputs.posture.label()),
            escape_html(inputs.measure.label()),
            escape_html(effective_ground_role.label()),
            escape_html(inputs.opening.label()),
        )
    } else {
        let suppression = if matches!(
            tech_id,
            CombatTechniqueId::ControlledDoubleTapBurst
                | CombatTechniqueId::SuppressiveFullAuto
        ) {
            format!(" · Supp Morale Shock=<strong>{}</strong>", force / 2)
        } else {
            String::new()
        };
        let total_ranged_dext = res.technique_delta_ext + inputs.ranged_cover_mod;
        let brace_lbl = if inputs.ranged_braced {
            "Braced (-3 R)"
        } else {
            "Unbraced"
        };
        let acc_mode_lbl = if spec.uses_full_weapon_acc {
            "Full Acc Active"
        } else {
            "Pos Acc Ignored"
        };
        format!(
            r#"<br/><strong>Firearm [{id}]:</strong> {name} @ <strong>{dist:.0}m</strong> ({brace_lbl}) · Impact=<strong>{imp}</strong> · Base Pen=<strong>PR {pen}</strong> · Acc=<strong>{acc:+}</strong> ({acc_mode_lbl}) · Rel=<strong>{rel:+}</strong> · CQB Crowd=<strong>+{cqb}</strong>
            <br/><strong>Ranged Triad:</strong> Recoil R_eff=<strong>{reff}</strong> vs F=<strong>{force}</strong> (Unbraced &Delta;_ext=<strong>{unb:+}</strong>) · Cover=<strong>+{cov}</strong> &rarr; Net &Delta;_ext=<strong>{net:+}</strong>{suppression} · Exertion=<strong>+{ex}</strong>"#,
            id = escape_html(firearm_id_used),
            name = escape_html(firearm_spec.name),
            dist = inputs.ranged_distance_m.max(0.0),
            imp = ballistics.raw_ballistic_impact,
            pen = ballistics.base_armor_pen,
            acc = ballistics.accuracy_acc,
            rel = ballistics.reliability_rel,
            cqb = ballistics.cqb_length_crowding_penalty,
            reff = res.ranged_effective_recoil_r,
            unb = res.ranged_unbraced_dispersion_delta_ext,
            cov = inputs.ranged_cover_mod,
            net = total_ranged_dext,
            ex = res.exertion_marks_gained,
        )
    };

    let combat_tracker_html = format!(
        r#"<div class="cascade-summary-header">
            <span><strong>Action:</strong> {} <span class="mono">[{}]</span></span>
            {status_html}
        </div>
        <div class="mono" style="font-size:0.79rem;line-height:1.45;">
            <strong>Clock &amp; Tick Cost:</strong> Base <strong>{} TC</strong> (Decide {} + Act {}) &rarr; <strong>Effective {} Ticks ({eff_secs:.2}s)</strong> (Wind-Up {}t / Recov {}t) · {morale_ooda_note}{cuf_tag}<br/>
            <strong>Triad:</strong> T=<strong>{tempo}</strong> (&le;{}) · C=<strong>{control}</strong> (&le;{}) · F=<strong>{force}</strong> (&le;{}) [Pool {sum}/{}/{} · Neutral B={}]{detail_block_html}
        </div>"#,
        escape_html(spec.name),
        escape_html(domain.label()),
        res.action_cost.base_total_tc,
        res.action_cost.effective_tc_decide,
        res.action_cost.effective_tc_act,
        res.effective_tc,
        res.action_cost.wind_up_ticks,
        res.action_cost.recovery_ticks,
        env.tempo_cap,
        env.control_cap,
        env.force_cap,
        env.p_eff,
        env.p_base,
        env.neutral_baseline_b,
    );

    let drawer_warning_html = (!overall_valid).then(|| {
        format!(
            r#"<span class="pill pill-danger">T/C/F Violation ({sum}/{}): {}</span><button type="button" class="btn-chip" onclick="window.satyaSelectNotebookTab('combat')">Combat Tracker ↗</button>"#,
            env.p_eff,
            escape_html(&combined_violations.join(" "))
        )
    });

    let planned_action = PlannedCombatActionState {
        technique: Some(tech_id),
        combat_mode: effective_mode,
        triad: Triad::new(tempo, control, force),
        p_eff: env.p_eff,
        effective_tc: Some(res.effective_tc),
        valid: overall_valid,
        archetype_label: Some(res.archetype_label),
        morale_state: inputs.morale_state,
        posture: inputs.posture,
        measure: inputs.measure,
        opening: inputs.opening,
        martial_style: inputs.martial_style,
        style_access: res.style_access_status,
        post_action_guard: Some(res.post_action_guard),
        commitment_exposure: res.commitment_exposure,
        reach_blitz_warning: legality.requires_reach_blitz,
        measure_illegal: !legality.legal,
    };

    DrawerTriadPreviewOutput {
        combat_tracker_html,
        drawer_warning_html,
        planned_action,
    }
}

/// Renders `#combat-action-mode-readout` cleanly from [`SatyaWasmState::combat_workbench`] defaults.
#[must_use]
pub fn format_combat_workbench_default_readout_html(
    wb: &CombatWorkbenchState,
    hgt_m: f64,
    kin: i32,
) -> String {
    evaluate_combat_workbench_preview(&CombatWorkbenchEvalInputs {
        technique_raw: "punch",
        mode: wb.mode,
        tempo: 6,
        control: 6,
        force: 6,
        skill_c: 12,
        skill_n: 3,
        fatigue_level: 0,
        wound_shock_index: 0.0,
        morale_state: wb.morale_state,
        effective_cuf_n: Some(wb.effective_cuf_n),
        is_unoriented_crisis: wb.is_unoriented_crisis,
        posture: CombatPostureMode::Neutral,
        measure: MeasureBand::Pocket,
        ground_role: wb.ground_role,
        opening: OpeningTier::None,
        martial_style: None,
        pillar_ranks: &[],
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
    })
    .combat_tracker_html
}
/// Evaluates the Action Mode & Tactical Triad (`T / C / F`) preview HTML for the Combat Tracker,
/// an optional compact Task Roller warning pill (only when a combat technique has a T/C/F violation),
/// and the [`PlannedCombatActionState`] snapshot.
#[must_use]
pub fn evaluate_drawer_triad_preview(inputs: &DrawerTriadInputs<'_>) -> DrawerTriadPreviewOutput {
    let wb = CombatWorkbenchEvalInputs::from(inputs);
    evaluate_combat_workbench_preview(&wb)
}

/// Formats the live Action Mode & Tactical Triad HTML readout for `#combat-action-mode-readout`.
#[allow(clippy::too_many_arguments)]
pub fn format_drawer_triad_readout(
    technique_raw: &str,
    tempo: i32,
    control: i32,
    force: i32,
    skill_c: i32,
    skill_n: usize,
    fatigue_level: i32,
    wound_shock_index: f32,
) -> String {
    evaluate_drawer_triad_preview(&DrawerTriadInputs {
        technique_raw,
        tempo,
        control,
        force,
        skill_c,
        skill_n,
        fatigue_level,
        wound_shock_index,
        posture: CombatPostureMode::Neutral,
        measure: MeasureBand::Pocket,
        opening: OpeningTier::None,
        martial_style: None,
    })
    .combat_tracker_html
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
        technique_raw: &inputs.technique_raw,
        mode: wb.mode,
        tempo,
        control,
        force,
        skill_c: inputs.control_c,
        skill_n: inputs.skill_n,
        fatigue_level: inputs.fatigue,
        wound_shock_index: inputs.wound_shock,
        morale_state: wb.morale_state,
        effective_cuf_n: Some(wb.effective_cuf_n),
        is_unoriented_crisis: wb.is_unoriented_crisis,
        posture: inputs.posture,
        measure: inputs.measure,
        ground_role: wb.ground_role,
        opening: inputs.opening,
        martial_style: inputs.martial_style,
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
            technique_raw: "punch",
            mode: CombatTabMode::Melee,
            tempo: 7,
            control: 4,
            force: 9,
            skill_c: 12,
            skill_n: 3,
            fatigue_level: 0,
            wound_shock_index: 0.0,
            morale_state: MoraleState::Steady,
            effective_cuf_n: Some(1),
            is_unoriented_crisis: true,
            posture: CombatPostureMode::Neutral,
            measure: MeasureBand::OuterEdge,
            ground_role: GroundRole::Standing,
            opening: OpeningTier::None,
            martial_style: None,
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
            technique_raw: "deliberate_aimed_shot",
            mode: CombatTabMode::Ranged,
            tempo: 6,
            control: 8,
            force: 6,
            skill_c: 12,
            skill_n: 3,
            fatigue_level: 0,
            wound_shock_index: 0.0,
            morale_state: MoraleState::Steady,
            effective_cuf_n: Some(2),
            is_unoriented_crisis: false,
            posture: CombatPostureMode::Neutral,
            measure: MeasureBand::OutOfMeasure,
            ground_role: GroundRole::Standing,
            opening: OpeningTier::None,
            martial_style: None,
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
