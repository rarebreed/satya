//! Pure-Rust Tactical Triad evaluators, Action Mode presets, and Combat Tracker HTML formatters (`satya-ui-core`).

use std::collections::BTreeMap;

use crate::character_state::CharacterSheetState;
use crate::html::{escape_html, escape_js_single_quoted_attr};
use crate::ttrpg_state::{
    CombatTabMode, CombatWorkbenchState, PlannedCombatActionState, SECONDS_PER_TICK,
};
use satya_engine::*;
use satya_schema::{
    CharacterSheetRecord, CombatantTickEntry, Participant, ParticipantKind,
    SessionNpcEntry, SessionRole,
};

// --- From ttrpg_drawer_triad.rs ---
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
    pub triad: DrawerTriadInputs<'a>,
    pub mode: CombatTabMode,
    pub morale_state: MoraleState,
    pub effective_cuf_n: Option<usize>,
    pub is_unoriented_crisis: bool,
    pub ground_role: GroundRole,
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

impl<'a> std::ops::Deref for CombatWorkbenchEvalInputs<'a> {
    type Target = DrawerTriadInputs<'a>;

    fn deref(&self) -> &Self::Target {
        &self.triad
    }
}

impl std::ops::DerefMut for CombatWorkbenchEvalInputs<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.triad
    }
}

impl<'a> From<&DrawerTriadInputs<'a>> for CombatWorkbenchEvalInputs<'a> {
    fn from(d: &DrawerTriadInputs<'a>) -> Self {
        Self {
            triad: *d,
            mode: CombatTabMode::Melee,
            morale_state: MoraleState::Steady,
            effective_cuf_n: None,
            is_unoriented_crisis: false,
            ground_role: if d.measure.is_ground() {
                GroundRole::NeutralGround
            } else {
                GroundRole::Standing
            },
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

satya_schema::define_flexible_wire_enum! {
    /// Quick Tactical Triad (`T / C / F`) allocation preset in `#ttrpg-triad-preset`.
    #[derive(Default)]
    pub enum TriadPreset {
        #[default]
        Balanced => ("balanced", "Balanced (B / B / B)"),
        BlitzTempo => ("blitz_tempo", "Blitz Tempo (Max T)"),
        MaxControl => ("max_control", "Precision & Guard (Max C)"),
        HeavyForce => ("heavy_force", "Heavy Force (Max F)"),
    }
}

impl TriadPreset {
    /// Parses a UI preset slug (`"balanced"`, `"blitz_tempo"`, `"max_control"`, `"heavy_force"`).
    #[must_use]
    pub fn from_slug(raw: &str) -> Self {
        Self::from_code_str(raw).unwrap_or_default()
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

/// Pure host/SSR evaluation of the Action Mode & Tactical Triad preview using default character stats.
#[must_use]
pub fn evaluate_combat_workbench_preview(
    inputs: &CombatWorkbenchEvalInputs<'_>,
) -> DrawerTriadPreviewOutput {
    evaluate_combat_workbench_preview_with_chars(inputs, CharacterCharacteristics::default())
}

/// Evaluates the Action Mode & Tactical Triad preview with explicit [`CharacterCharacteristics`].
#[must_use]
pub fn evaluate_combat_workbench_preview_with_chars(
    inputs: &CombatWorkbenchEvalInputs<'_>,
    chars: CharacterCharacteristics,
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

    let env = compute_combat_envelope_for_chars(
        chars,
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
        outcome: satya_engine::TechniqueAccessOutcome {
            weapon_familiarity: WeaponFamiliarityStatus::Trained,
            ..p.outcome.clone()
        },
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
        triad: DrawerTriadInputs {
            technique_raw: "punch",
            tempo: 6,
            control: 6,
            force: 6,
            skill_c: 12,
            skill_n: 3,
            fatigue_level: 0,
            wound_shock_index: 0.0,
            posture: CombatPostureMode::Neutral,
            measure: MeasureBand::Pocket,
            opening: OpeningTier::None,
            martial_style: None,
        },
        mode: wb.mode,
        morale_state: wb.morale_state,
        effective_cuf_n: Some(wb.effective_cuf_n),
        is_unoriented_crisis: wb.is_unoriented_crisis,
        ground_role: wb.ground_role,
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

// --- From combat_tracker.rs ---
/// Inputs needed to render the Combat Tracker combatant list (`#combat-tracker-list`).
pub struct CombatTrackerRenderContext<'a> {
    pub in_session: bool,
    pub round: u32,
    pub tick: u32,
    pub combatants: &'a [CombatantTickEntry],
    pub roster: &'a [Participant],
    pub self_participant: Option<&'a Participant>,
    pub character_sheet: &'a CharacterSheetState,
    pub session_npcs: &'a [SessionNpcEntry],
    pub can_see_gm_secrets: bool,
    pub planned_action: &'a PlannedCombatActionState,
}

pub fn condition_severity_pill_class(level: i32) -> &'static str {
    if level <= 0 {
        "pill-muted"
    } else if level <= 2 {
        "pill-warn"
    } else {
        "pill-danger"
    }
}

fn summarize_trauma_counts(
    injured_zones: usize,
    max_wound_tier: u8,
    max_bleed_grade: i32,
    fractures: usize,
    blood_units_lost: f64,
) -> Vec<(&'static str, String)> {
    if injured_zones == 0 && blood_units_lost < 1.0 && fractures == 0 && max_bleed_grade <= 0 {
        return vec![("pill-muted", "Intact".to_string())];
    }

    let mut pills = Vec::new();
    if injured_zones > 0 {
        let cls = if max_wound_tier >= 3 || fractures > 0 {
            "pill-danger"
        } else {
            "pill-warn"
        };
        let suffix = if injured_zones == 1 { "" } else { "s" };
        let mut lbl = format!("{injured_zones} Wound{suffix} (T{max_wound_tier}");
        if fractures > 0 {
            lbl.push_str(&format!(", {fractures} Fx"));
        }
        lbl.push(')');
        pills.push((cls, lbl));
    } else if fractures > 0 {
        pills.push(("pill-danger", format!("{fractures} Fx")));
    }

    if max_bleed_grade > 0 {
        pills.push(("pill-danger", format!("Bleed G{max_bleed_grade}")));
    }
    if blood_units_lost >= 1.0 {
        pills.push(("pill-danger", format!("Blood -{blood_units_lost:.1}U")));
    }
    pills
}

fn summarize_sheet_trauma_pills(sheet: &CharacterSheetState) -> Vec<(&'static str, String)> {
    let mut injured_zones = 0usize;
    let mut max_tier = 0u8;
    let mut max_bleed = 0i32;
    let mut fractures = 0usize;
    for z in &sheet.hit_zones {
        if z.is_injured() {
            injured_zones += 1;
        }
        max_tier = max_tier.max(z.wound_tier);
        max_bleed = max_bleed.max(z.bleed_grade.grade_number());
        if !matches!(z.bone_status, BoneFractureStatus::Intact) {
            fractures += 1;
        }
    }
    summarize_trauma_counts(
        injured_zones,
        max_tier,
        max_bleed,
        fractures,
        sheet.blood_units_lost,
    )
}

pub fn summarize_record_trauma_pills(rec: &CharacterSheetRecord) -> Vec<(&'static str, String)> {
    let mut injured_zones = 0usize;
    let mut max_tier = 0u8;
    let mut max_bleed = 0i32;
    let mut fractures = 0usize;
    for z in &rec.hit_zones {
        let bone = BoneFractureStatus::from_code(&z.bone_status);
        let bleed = HemorrhageGrade::from_grade_number(z.bleed_grade);
        let has_fx = !matches!(bone, BoneFractureStatus::Intact);
        if z.wound_tier > 0 || has_fx || bleed != HemorrhageGrade::Grade0None {
            injured_zones += 1;
        }
        max_tier = max_tier.max(z.wound_tier.clamp(0, 5) as u8);
        max_bleed = max_bleed.max(bleed.grade_number());
        if has_fx {
            fractures += 1;
        }
    }
    summarize_trauma_counts(
        injured_zones,
        max_tier,
        max_bleed,
        fractures,
        rec.blood_units_lost,
    )
}

/// Semantic apparent-condition severity tier shared across Combat Tracker and NPC cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ApparentConditionTier {
    Critical,
    InjuredOrFatigued,
    Healthy,
}

impl ApparentConditionTier {
    /// Classifies an apparent-condition label paired with `(fatigue, shock)` counters.
    #[must_use]
    pub fn classify(label: &str, fatigue: i32, shock: i32) -> Self {
        let low = label.to_ascii_lowercase();
        if shock >= 3
            || fatigue >= 4
            || low.contains("severe")
            || low.contains("critical")
            || low.contains("bleed")
            || low.contains("unconscious")
            || low.contains("incapacitated")
        {
            Self::Critical
        } else if shock >= 1
            || fatigue >= 2
            || low.contains("winded")
            || low.contains("wounded")
            || low.contains("injured")
            || low.contains("fatigued")
            || low.contains("exhausted")
        {
            Self::InjuredOrFatigued
        } else {
            Self::Healthy
        }
    }

    /// Classifies a standalone apparent-condition label string.
    #[must_use]
    pub fn from_label(label: &str) -> Self {
        Self::classify(label, 0, 0)
    }

    /// Compact pill CSS class used inside Combat Tracker rows.
    #[must_use]
    pub const fn tracker_pill_class(self) -> &'static str {
        match self {
            Self::Critical => "pill-danger",
            Self::InjuredOrFatigued => "pill-warn",
            Self::Healthy => "pill-muted",
        }
    }

    /// Full pill CSS class used inside NPC cards.
    #[must_use]
    pub const fn npc_pill_class(self) -> &'static str {
        match self {
            Self::Critical => "pill pill-danger",
            Self::InjuredOrFatigued => "pill pill-iggy",
            Self::Healthy => "pill pill-active",
        }
    }
}

pub fn apparent_condition_pill(
    apparent: Option<&str>,
    fatigue: i32,
    shock: i32,
) -> (&'static str, String) {
    let label = apparent
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            if shock >= 3 || fatigue >= 4 {
                "Severely Injured / Critical".to_string()
            } else if shock >= 1 || fatigue >= 2 {
                "Winded / Wounded".to_string()
            } else {
                "Healthy & Alert".to_string()
            }
        });
    let cls = ApparentConditionTier::classify(&label, fatigue, shock).tracker_pill_class();
    (cls, label)
}

pub fn format_planned_action_pill(planned: &PlannedCombatActionState) -> String {
    if let Some(tech_name) = planned.technique_name() {
        let tc_part = planned
            .effective_tc
            .map(|tc| format!(" · {tc}t"))
            .unwrap_or_default();
        let (cls, violation_tag) = if planned.valid {
            ("pill-active", "")
        } else {
            ("pill-danger", " · Pool Violation")
        };
        let mut html = format!(
            r#"<span class="pill {cls}">Planned: {} (T{}/C{}/F{}{tc_part}{violation_tag})</span>"#,
            escape_html(tech_name),
            planned.triad.tempo,
            planned.triad.control,
            planned.triad.force,
        );
        let has_melee_state = planned.post_action_guard.is_some()
            || planned.posture != satya_engine::CombatPostureMode::Neutral
            || planned.measure != satya_engine::MeasureBand::Pocket
            || planned.opening != satya_engine::OpeningTier::None
            || planned.style_access != satya_engine::TechniqueAccessStatus::Unlocked;
        if has_melee_state {
            let mut parts = vec![
                planned.posture.label().to_string(),
                planned.measure.label().to_string(),
            ];
            if planned.opening != satya_engine::OpeningTier::None {
                parts.push(format!("{} Opening", planned.opening.label()));
            }
            if let Some(pag) = planned.post_action_guard {
                if planned.commitment_exposure > 0 {
                    parts.push(format!("PAG {pag} (Exp -{})", planned.commitment_exposure));
                } else {
                    parts.push(format!("PAG {pag}"));
                }
            }
            let state_cls = if planned.measure_illegal {
                parts.push("Illegal Measure".to_string());
                "pill-danger"
            } else {
                match planned.style_access {
                    satya_engine::TechniqueAccessStatus::LockedRequiresTraining => {
                        parts.push("Locked".to_string());
                        "pill-danger"
                    }
                    satya_engine::TechniqueAccessStatus::ImprovisedPenalty => {
                        parts.push("Improvised".to_string());
                        "pill-warn"
                    }
                    satya_engine::TechniqueAccessStatus::Unlocked => {
                        if planned.reach_blitz_warning {
                            parts.push("Reach Blitz!".to_string());
                            "pill-warn"
                        } else {
                            "pill-muted"
                        }
                    }
                }
            };
            html.push_str(&format_pill(state_cls, &parts.join(" · ")));
        }
        html
    } else if planned.p_eff > 0 {
        format!(
            r#"<span class="pill pill-muted">T{}/C{}/F{}</span>"#,
            planned.triad.tempo, planned.triad.control, planned.triad.force,
        )
    } else {
        String::new()
    }
}

pub fn append_combatant_wire_tactical_pills(
    pills: &mut Vec<String>,
    c: &CombatantTickEntry,
    include_secrets: bool,
) {
    if let Some(p) = c
        .posture
        .as_deref()
        .and_then(CombatPostureMode::from_code_str)
    {
        pills.push(format_pill("pill-muted", p.label()));
    }
    if let Some(o) = c
        .opening_tier
        .as_deref()
        .and_then(OpeningTier::from_code_str)
        && o != OpeningTier::None
    {
        pills.push(format_pill("pill-warn", &format!("Suki: {}", o.label())));
    }
    if !include_secrets {
        return;
    }
    if let Some(m) = c
        .morale_state
        .as_deref()
        .and_then(MoraleState::from_code_str)
    {
        let cls = match m {
            MoraleState::Steady | MoraleState::High => "pill-muted",
            MoraleState::Rage | MoraleState::Wavering => "pill-warn",
            MoraleState::Broken | MoraleState::Panic => "pill-danger",
        };
        pills.push(format_pill(cls, &format!("Morale: {}", m.label())));
    }
    if let Some(pag) = c.post_action_guard {
        let exp = c.commitment_exposure.unwrap_or(0);
        let exp_str = if exp > 0 {
            format!("-{exp}")
        } else {
            "0".to_string()
        };
        let cls = if pag <= 2 { "pill-warn" } else { "pill-muted" };
        pills.push(format_pill(cls, &format!("PAG {pag} (Exp {exp_str})")));
    }
}

pub fn format_pill(cls: &str, text: &str) -> String {
    format!(r#"<span class="pill {cls}">{}</span>"#, escape_html(text))
}

pub fn render_combatant_row_html(row_cls: &str, main_html: &str, pills_html: &[String]) -> String {
    let joined_pills = pills_html.join("");
    format!(
        r#"<div class="{row_cls}"><div class="combatant-main">{main_html}</div><div class="combatant-status-pills">{joined_pills}</div></div>"#
    )
}

pub fn append_self_sheet_pills(
    pills: &mut Vec<String>,
    sheet: &CharacterSheetState,
    planned: &PlannedCombatActionState,
) {
    let fat = sheet.effective_fatigue_level();
    let shock = sheet.effective_wound_shock_index();
    pills.push(format_pill(
        condition_severity_pill_class(fat),
        &format!("Fatigue L{fat}/5"),
    ));
    pills.push(format_pill(
        condition_severity_pill_class(shock),
        &format!("Shock {shock}/5"),
    ));
    for (cls, lbl) in summarize_sheet_trauma_pills(sheet) {
        pills.push(format_pill(cls, &lbl));
    }
    let planned_pill = format_planned_action_pill(planned);
    if !planned_pill.is_empty() {
        pills.push(planned_pill);
    }
    pills.push(
        r#"<button type="button" class="btn-chip combatant-inspect-btn" onclick="window.satyaOpenCombatantDetails('self', '')">Sheet ↗</button>"#
            .to_string(),
    );
}

/// Formats the rich, role-aware Combat Tracker combatant list (`#combat-tracker-list`),
/// combining Count-Up Tick readiness, live Health & Fatigue summary pills, planned `T/C/F`,
/// and one-click Character Sheet / NPC List navigation.
#[must_use]
pub fn format_combat_tracker_rich_html(ctx: &CombatTrackerRenderContext<'_>) -> String {
    if ctx.in_session || !ctx.combatants.is_empty() {
        if ctx.combatants.is_empty() {
            return r#"<span class="pill pill-muted">No active combatants recorded in session tracker.</span>"#
                .to_string();
        }
        let mut ordered: Vec<&CombatantTickEntry> = ctx.combatants.iter().collect();
        ordered.sort_by_key(|c| (c.next_action_tick, c.display_name.as_str()));
        return ordered
            .into_iter()
            .map(|c| {
                let actor_sec = f64::from(c.next_action_tick) * SECONDS_PER_TICK;
                let role_low = c.role_or_faction.to_ascii_lowercase();
                let is_self = ctx.self_participant.is_some_and(|me| {
                    me.role != SessionRole::Observer
                        && (c.entity_id == me.user_id
                            || (me.role.is_player_actor()
                                && c.display_name.eq_ignore_ascii_case(&me.display_name)))
                });
                let matched_npc = if is_self {
                    None
                } else {
                    ctx.session_npcs.iter().find(|n| {
                        n.character_id == c.entity_id
                            || n.character_name.eq_ignore_ascii_case(&c.display_name)
                            || n.character_name.eq_ignore_ascii_case(&c.entity_id)
                    })
                };
                let is_npc_or_ai = matched_npc.is_some()
                    || c.entity_id.starts_with("ai-")
                    || c.entity_id.starts_with("npc")
                    || role_low.contains("ai")
                    || role_low.contains("npc")
                    || role_low.contains("enemy")
                    || role_low.contains("hostile");

                let mut row_cls = String::from("combatant-row");
                if is_npc_or_ai {
                    row_cls.push_str(" ai");
                }
                if is_self {
                    row_cls.push_str(" is-self");
                }

                let stance = c
                    .active_stance
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| format!(" · {}", escape_html(s)))
                    .unwrap_or_default();
                let zone = c
                    .zone_label
                    .as_deref()
                    .map(str::trim)
                    .filter(|z| !z.is_empty())
                    .map(|z| format!(" · {}", escape_html(z)))
                    .unwrap_or_default();

                let main_html = format!(
                    r#"<strong>{}</strong> [{}] · OODA {} · Next Action @ Tick {} ({actor_sec:.2}s · W{}){stance}{zone}"#,
                    escape_html(&c.display_name),
                    escape_html(&c.role_or_faction),
                    c.ooda_score,
                    c.next_action_tick,
                    ctx.round,
                );

                let mut pills = Vec::new();
                if is_self {
                    append_self_sheet_pills(&mut pills, ctx.character_sheet, ctx.planned_action);
                } else if is_npc_or_ai {
                    if ctx.can_see_gm_secrets {
                        let (fat, shock, gm_char_opt) = match matched_npc
                            .and_then(|n| n.gm_character.as_ref())
                        {
                            Some(rec) => (
                                rec.fatigue_level.max(c.fatigue_level),
                                rec.wound_shock_index.max(c.wound_shock),
                                Some(rec),
                            ),
                            None => (c.fatigue_level, c.wound_shock, None),
                        };
                        pills.push(format_pill(
                            condition_severity_pill_class(fat),
                            &format!("Fatigue L{fat}/5"),
                        ));
                        pills.push(format_pill(
                            condition_severity_pill_class(shock),
                            &format!("Shock {shock}/5"),
                        ));
                        if let Some(rec) = gm_char_opt {
                            for (cls, lbl) in summarize_record_trauma_pills(rec) {
                                pills.push(format_pill(cls, &lbl));
                            }
                        }
                        append_combatant_wire_tactical_pills(&mut pills, c, true);
                    } else {
                        let (cls, lbl) = apparent_condition_pill(
                            matched_npc.map(|n| n.apparent_condition.as_str()),
                            c.fatigue_level,
                            c.wound_shock,
                        );
                        pills.push(format_pill(cls, &lbl));
                        append_combatant_wire_tactical_pills(&mut pills, c, false);
                    }
                    if let Some(npc) = matched_npc {
                        let js_id = escape_js_single_quoted_attr(&npc.character_id);
                        pills.push(format!(
                            r#"<button type="button" class="btn-chip combatant-inspect-btn" onclick="window.satyaOpenCombatantDetails('npc', '{js_id}')">NPC ↗</button>"#
                        ));
                    }
                } else {
                    pills.push(format_pill(
                        condition_severity_pill_class(c.fatigue_level),
                        &format!("Fatigue L{}/5", c.fatigue_level),
                    ));
                    pills.push(format_pill(
                        condition_severity_pill_class(c.wound_shock),
                        &format!("Shock {}/5", c.wound_shock),
                    ));
                    append_combatant_wire_tactical_pills(&mut pills, c, true);
                }

                if !is_self {
                    let js_eid = escape_js_single_quoted_attr(&c.entity_id);
                    pills.push(format!(
                        r#"<button type="button" class="btn-chip" onclick="window.satyaCombatSelectPrimaryTarget('{js_eid}')">Target</button>"#
                    ));
                    pills.push(format!(
                        r#"<button type="button" class="btn-chip" onclick="window.satyaCombatToggleMeleeEngage('{js_eid}')">Engage</button>"#
                    ));
                }

                render_combatant_row_html(&row_cls, &main_html, &pills)
            })
            .collect::<Vec<_>>()
            .join("");
    }

    let combatants: Vec<&Participant> = ctx
        .roster
        .iter()
        .filter(|p| p.role.is_player_actor())
        .collect();
    if !combatants.is_empty() {
        return combatants
            .into_iter()
            .enumerate()
            .map(|(idx, p)| {
                let ooda = (13 - (idx as i32)).clamp(8, 16);
                let start_tick = satya_engine::compute_starting_tick(ooda, 0, 0, ooda + 1, 12) as u32;
                let actor_tick = ctx.tick.max(start_tick) + (idx as u32) * 2;
                let actor_sec = f64::from(actor_tick) * SECONDS_PER_TICK;
                let is_self = ctx
                    .self_participant
                    .map(|me| p.user_id == me.user_id)
                    .unwrap_or(idx == 0);
                let mut row_cls = String::from("combatant-row");
                if p.participant_kind == ParticipantKind::AiAgent {
                    row_cls.push_str(" ai");
                }
                if is_self {
                    row_cls.push_str(" is-self");
                }
                let main_html = format!(
                    r#"<strong>{}</strong> [{:?}] · OODA {ooda} · Next Action @ Tick {actor_tick} ({actor_sec:.2}s · W{})"#,
                    escape_html(&p.display_name),
                    p.role,
                    ctx.round,
                );
                let mut pills = Vec::new();
                if is_self {
                    append_self_sheet_pills(&mut pills, ctx.character_sheet, ctx.planned_action);
                } else {
                    pills.push(format_pill("pill-muted", "Fatigue L0/5"));
                    pills.push(format_pill("pill-muted", "Shock 0/5"));
                }
                render_combatant_row_html(&row_cls, &main_html, &pills)
            })
            .collect::<Vec<_>>()
            .join("");
    }

    let derived = ctx.character_sheet.characteristics.compute_derived(0);
    let ooda = derived.ooda_initiative;
    let d_cog = derived.d_cog_quick_thinking;
    let start_tick = satya_engine::compute_starting_tick(
        ooda,
        ctx.character_sheet.effective_fatigue_level(),
        ctx.character_sheet.effective_wound_shock_index(),
        d_cog,
        12,
    ) as u32;
    let actor_tick = ctx.tick.max(start_tick);
    let actor_sec = f64::from(actor_tick) * SECONDS_PER_TICK;
    let main_html = format!(
        r#"<strong>{}</strong> [Local PC] · OODA {ooda} · Next Action @ Tick {actor_tick} ({actor_sec:.2}s · W{})"#,
        escape_html(&ctx.character_sheet.character_name),
        ctx.round,
    );
    let mut pills = Vec::new();
    append_self_sheet_pills(&mut pills, ctx.character_sheet, ctx.planned_action);
    render_combatant_row_html("combatant-row is-self", &main_html, &pills)
}

/// Formats the 20-Tick Count-Up Clock Strip (`0..=19` per 5.0s window) highlighting `current_tick`,
/// planned completion tick (`current_tick + planned_tc`), and combatant tick pips.
#[must_use]
pub fn format_combat_tick_strip_html(
    round: u32,
    current_tick: u32,
    combatants: &[CombatantTickEntry],
    planned_tc: Option<i32>,
) -> String {
    let window = round.max(1);
    let now_slot = current_tick % 20;
    let planned_abs = planned_tc
        .filter(|&tc| tc > 0)
        .map(|tc| current_tick + (tc as u32));
    let planned_slot = planned_abs.map(|t| t % 20);
    let window_start = (current_tick / 20) * 20;

    let mut cells = String::with_capacity(20 * 140);
    for slot in 0..20u32 {
        let abs_tick = window_start + slot;
        let is_now = slot == now_slot;
        let is_planned = planned_slot == Some(slot);
        let is_sec_end = slot % 4 == 3;
        let mut cls = String::from("combat-tick-cell");
        if is_sec_end {
            cls.push_str(" sec-end");
        }
        if is_now {
            cls.push_str(" is-now");
        }
        if is_planned {
            cls.push_str(" is-planned");
        }
        let sec_tag = if slot == 0 {
            format!("W{window}")
        } else if is_sec_end {
            format!("{}s", (slot + 1) / 4)
        } else {
            String::new()
        };
        let now_badge = if is_now {
            r#"<span class="tick-badge tick-now">NOW</span>"#
        } else if is_planned {
            r#"<span class="tick-badge tick-act">ACT</span>"#
        } else {
            ""
        };
        let pips: Vec<String> = combatants
            .iter()
            .filter(|c| c.next_action_tick % 20 == slot)
            .take(3)
            .map(|c| {
                let initial = c
                    .display_name
                    .chars()
                    .next()
                    .unwrap_or('?')
                    .to_ascii_uppercase();
                format!(
                    r#"<span class="tick-pip" title="{} (Tick {})">{initial}</span>"#,
                    escape_html(&c.display_name),
                    c.next_action_tick
                )
            })
            .collect();
        let pips_html = if pips.is_empty() {
            String::new()
        } else {
            format!(r#"<span class="tick-pips">{}</span>"#, pips.join(""))
        };
        cells.push_str(&format!(
            r#"<div class="{cls}" title="Tick {abs_tick}"><span class="tick-num">{abs_tick}</span>{now_badge}{pips_html}<span class="tick-sec">{sec_tag}</span></div>"#
        ));
    }

    let wrap_note = planned_abs
        .map(|end_tick| {
            let next_w = (end_tick / 20) + 1;
            format!(
                " · Planned completion: <strong>Tick {end_tick}</strong> (W{next_w}, {:.2}s)",
                f64::from(end_tick) * SECONDS_PER_TICK
            )
        })
        .unwrap_or_default();

    format!(
        r#"<div class="combat-tick-strip-head">
            <span><strong>Count-Up Tick Clock (0.25s/Tick · 20 Ticks = 5.0s)</strong>{wrap_note}</span>
            <span class="mono">Lowest Tick Acts First</span>
        </div>
        <div class="combat-tick-grid">{cells}</div>"#
    )
}

/// Default SSR HTML for `#combat-tick-strip`.
#[must_use]
pub fn default_combat_tick_strip_html() -> String {
    format_combat_tick_strip_html(1, 0, &[], None)
}

/// Formats the mode-filtered clickable Technique Reference Table inside `#combat-technique-catalog-wrap`.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn format_combat_technique_catalog_html(
    mode: CombatTabMode,
    selected: Option<CombatTechniqueId>,
    measure: MeasureBand,
    ground_role: GroundRole,
    attacker_reach_idx: i32,
    opponent_reach_idx: i32,
    weapon_max_reach: i32,
    opening: OpeningTier,
    martial_style: Option<MartialStyleId>,
    skill_n: usize,
    pillar_ranks: &[(StylePillarId, usize)],
) -> String {
    let mut rows = String::with_capacity(4096);
    for spec in canonical_combat_technique_catalog() {
        let include = match mode {
            CombatTabMode::Melee => matches!(
                spec.category,
                CombatMoveCategory::Control
                    | CombatMoveCategory::Strike
                    | CombatMoveCategory::Intercept
                    | CombatMoveCategory::Maneuver
            ),
            CombatTabMode::Ranged => {
                matches!(
                    spec.category,
                    CombatMoveCategory::RangedShot | CombatMoveCategory::RangedManeuver
                ) || matches!(
                    spec.id,
                    CombatTechniqueId::Dodge | CombatTechniqueId::Escape
                )
            }
        };
        if !include {
            continue;
        }

        let code = spec.id.as_str();
        let js_code = escape_js_single_quoted_attr(code);
        let is_selected = selected == Some(spec.id);

        if mode == CombatTabMode::Melee {
            let eff_role = if measure.is_ground() && ground_role == GroundRole::Standing {
                GroundRole::NeutralGround
            } else if measure.is_ground() {
                ground_role
            } else {
                GroundRole::Standing
            };
            let leg = evaluate_technique_measure_legality(TechniqueMeasureLegalityInput {
                technique: spec.id,
                measure,
                ground_role: eff_role,
                attacker_tech_reach_index: attacker_reach_idx,
                defender_outer_reach_index: opponent_reach_idx,
                weapon_max_reach,
                opening_tier: opening,
            });
            let (status_cls, status_lbl) = if !leg.legal {
                ("pill-danger", "Blocked")
            } else if leg.requires_reach_blitz {
                ("pill-warn", "Blitz!")
            } else if leg.crowding_delta_ext > 0 {
                ("pill-warn", "Crowd +4")
            } else {
                ("pill-active", "OK")
            };
            let style_badge = if let Some(st) = martial_style {
                let acc = evaluate_preset_style_access(st, skill_n, spec.id, None, None);
                match acc.status {
                    TechniqueAccessStatus::Unlocked => {
                        r#" <span class="pill pill-muted">Style OK</span>"#
                    }
                    TechniqueAccessStatus::ImprovisedPenalty => {
                        r#" <span class="pill pill-warn">Improv</span>"#
                    }
                    TechniqueAccessStatus::LockedRequiresTraining => {
                        r#" <span class="pill pill-danger">Locked</span>"#
                    }
                }
            } else if !pillar_ranks.is_empty() {
                match evaluate_combat_pillar_access(pillar_ranks, spec.id, None, None).status {
                    TechniqueAccessStatus::Unlocked => {
                        r#" <span class="pill pill-muted">Pillar OK</span>"#
                    }
                    TechniqueAccessStatus::ImprovisedPenalty => {
                        r#" <span class="pill pill-warn">Improv</span>"#
                    }
                    TechniqueAccessStatus::LockedRequiresTraining => {
                        r#" <span class="pill pill-danger">Locked</span>"#
                    }
                }
            } else {
                ""
            };
            let mut row_cls = String::from("combat-tech-row");
            if is_selected {
                row_cls.push_str(" is-selected");
            }
            if !leg.legal {
                row_cls.push_str(" is-illegal");
            }
            let cmt = technique_base_commitment(spec.id);
            rows.push_str(&format!(
                r#"<tr class="{row_cls}" onclick="window.satyaSelectCombatTechnique('{js_code}')">
                    <td><strong>{}: {}</strong></td>
                    <td><span class="pill {status_cls}">{status_lbl}</span>{style_badge}</td>
                    <td class="mono">{} TC ({}d+{}a)</td>
                    <td class="mono">{cmt}</td>
                    <td class="mono">{:.2}&times; (G {:+}, R {:+})</td>
                    <td>{}</td>
                </tr>"#,
                escape_html(spec.category.label()),
                escape_html(spec.name),
                spec.base_total_tc,
                spec.base_tc_decide,
                spec.base_tc_act,
                spec.pow_multiplier,
                spec.guard_mod,
                spec.root_mod,
                escape_html(spec.tcf_interplay_notes),
            ));
        } else {
            let mut row_cls = String::from("combat-tech-row");
            if is_selected {
                row_cls.push_str(" is-selected");
            }
            let acc_lbl = if spec.uses_full_weapon_acc {
                "Full Acc"
            } else {
                "Pos Acc 0"
            };
            rows.push_str(&format!(
                r#"<tr class="{row_cls}" onclick="window.satyaSelectCombatTechnique('{js_code}')">
                    <td><strong>{}: {}</strong></td>
                    <td class="mono">{} TC ({}d+{}a)</td>
                    <td class="mono">R {:+} · {acc_lbl}</td>
                    <td class="mono">{:+}</td>
                    <td>{}</td>
                </tr>"#,
                escape_html(spec.category.label()),
                escape_html(spec.name),
                spec.base_total_tc,
                spec.base_tc_decide,
                spec.base_tc_act,
                spec.recoil_adder,
                spec.delta_ext_mod,
                escape_html(spec.tcf_interplay_notes),
            ));
        }
    }

    if mode == CombatTabMode::Melee {
        format!(
            r#"<table class="metrics-table">
                <thead>
                    <tr>
                        <th>Melee Technique (Click to Select)</th>
                        <th>Measure / Style</th>
                        <th>Base TC</th>
                        <th>Cmt</th>
                        <th>POW&times; / G / R</th>
                        <th>TCF Triad Notes</th>
                    </tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>"#
        )
    } else {
        format!(
            r#"<table class="metrics-table">
                <thead>
                    <tr>
                        <th>Ranged Technique (Click to Select)</th>
                        <th>Base TC</th>
                        <th>Recoil / Acc</th>
                        <th>&Delta;_ext</th>
                        <th>TCF Triad Notes</th>
                    </tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>"#
        )
    }
}

/// Default SSR HTML for `#combat-technique-catalog-wrap` (Melee mode at `Pocket`).
#[must_use]
pub fn default_combat_technique_catalog_html() -> String {
    format_combat_technique_catalog_html(
        CombatTabMode::Melee,
        None,
        MeasureBand::Pocket,
        GroundRole::Standing,
        2,
        2,
        1,
        OpeningTier::None,
        None,
        3,
        &[],
    )
}
