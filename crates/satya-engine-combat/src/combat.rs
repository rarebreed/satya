//! # Tactical Triad Extensions, Melee Combat, Ranged Firepower, Armor & Arsenal (`05-combat`)
//!
//! Canonical Rust implementation of `docs/ttrpg/05-combat/`:
//! - **`docs/ttrpg/05-combat/tactical_triad_and_pools.md`**: Tactical Pool ("Envelope & Fill", `§3`),
//!   Tempo & Decision Tick Modifier ($\Delta\text{TC}_{\text{decide}} = -\lfloor(D_{\text{cog}}-10)/2\rfloor$, `§4.1`),
//!   Control (`§4.2`), Force (`§4.3`), Exertion Mark accumulation (`§4.4`), and Multi-Opponent Pool
//!   Splitting, Flanking, Elevation & Object Targeting (`§4.6`).
//! - **`docs/ttrpg/05-combat/melee_combat.md`**: Contested Melee Exchanges (`§1`), Interrupting Telegraphed
//!   Strikes (`§1.2`), Counter-Hits & Seizing the Initiative (`§2.2`), Kuzushi Throws vs. Root (`§2.3`, `§5.2`),
//!   Starting Combat Modes (`§3.3`), 22-Entry Melee Weapon & Shield Catalog (`§4–§4.1`), and Viktor vs. Elena (`§5.1`).
//! - **`docs/ttrpg/05-combat/ranged_combat_and_armor.md`** & **`arsenal_explosives_and_tactical_gear.md`**:
//!   Ranged Fire Modes, Recoil Bracing, Suppression, Armor `PR` vs. `BABT`, Malfunctions, Expanded Calibers,
//!   Muscle/Less-Lethal Systems, Explosives & Breaching, and Optics/Gear.

use std::ops::Deref;

use satya_schema::MaterialClass;
use serde::{Deserialize, Serialize};

use crate::ballistics::material_ballistic_profile;
use crate::melee_damage::MeleeAttackModeSpec;
use crate::ranged_combat::WeaponDamageType;
use satya_engine_core::action_economy::compute_delta_tc_decide;
use satya_engine_core::characteristics::{
    CharacterCharacteristics, compute_d_cog_score, compute_fatigue_threshold_score,
    compute_height_reach_edge, compute_kin_reach_edge, compute_mmf_momentum_factor,
    compute_ooda_score, compute_pow_striking_power,
};
use satya_engine_core::impl_static_catalog;
use satya_engine_core::primitives::{ConditionImpact, StaticCatalog, Triad};
// ============================================================================
// Combat Tactical Pool ("Envelope & Fill" — Tempo, Control, Force) Calculator
// ============================================================================

pub use satya_engine_core::primitives::MoraleState;

/// Character attributes, skill level, and physical/psychological state inputs for the
/// Satya Combat Tactical Pool ("Envelope & Fill") calculator (`docs/ttrpg/05-combat/tactical_triad_and_pools.md` §3–§4.4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TacticalPoolParams {
    pub chars: CharacterCharacteristics,
    /// Controlling Characteristic $C_{\text{skill}}$ of the active combat skill (`1..=20`).
    pub skill_c: i32,
    pub skill_n: usize,
    pub is_ranged: bool,
    pub fatigue_level: i32,
    pub wound_shock_index: i32,
    /// Localized structural wound penalties to `(Tempo, Control, Force)` ceilings (`(leg_wound, arm_head_wound, torso_shoulder_wound)`).
    pub wound_cap_penalties: Triad<i32>,
    pub condition: ConditionImpact,
    pub morale_state: MoraleState,
}

impl Default for TacticalPoolParams {
    fn default() -> Self {
        Self {
            chars: CharacterCharacteristics::default(),
            skill_c: 10,
            skill_n: 3,
            is_ranged: false,
            fatigue_level: 0,
            wound_shock_index: 0,
            wound_cap_penalties: Triad::ZERO,
            condition: ConditionImpact::ZERO,
            morale_state: MoraleState::Steady,
        }
    }
}

impl TacticalPoolParams {
    #[must_use]
    pub fn from_characteristics(
        chars: &CharacterCharacteristics,
        skill_c: i32,
        skill_n: usize,
        is_ranged: bool,
    ) -> Self {
        Self {
            chars: chars.clone(),
            skill_c,
            skill_n,
            is_ranged,
            ..Default::default()
        }
    }
}

/// Computed Tactical Pool ("Fill") and Characteristic Aspect Ceilings ("Envelope") for a combatant
/// (`docs/ttrpg/05-combat/tactical_triad_and_pools.md` §3–§4.4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TacticalPoolEnvelope {
    /// Cognitive Decision Score ("Quick Thinking"): $D_{\text{cog}} = \lfloor(\max(\text{ANA}, \text{CRE}) + \text{FOC}) / 2\rfloor$.
    pub d_cog: i32,
    /// 4-Pillar OODA Initiative rating: $\lfloor(\text{ITU} + \text{INS} + D_{\text{cog}} + \text{SPD}) / 4\rfloor$.
    pub ooda_init: i32,
    /// Combat Readiness controller: $C_{\text{combat}} = \lfloor(C_{\text{skill}} + \text{OODA}) / 2\rfloor$.
    pub combat_readiness_c: i32,
    pub p_base: i32,
    /// Effective Tactical Pool available to allocate: $P_{\text{eff}} = \max(0, P_{\text{base}} - 2\cdot\text{Fatigue} - 2\cdot\text{Shock} + \Delta P_{\text{morale}})$.
    pub p_eff: i32,
    /// Neutral per-aspect baseline: $B = \lfloor P_{\text{base}} / 3 \rfloor$.
    pub neutral_baseline_b: i32,
    pub caps: Triad<i32>,
    pub tempo_cap: i32,
    pub control_cap: i32,
    pub force_cap: i32,
    /// Mastery technique overflow bonus ($\lfloor(N - 3)/2\rfloor$ for $N \ge 5$) added to Control & Force caps.
    pub mastery_overflow: i32,
    /// Derived kinetic Power: $\text{POW} = (\text{FOR} \times \text{SPD}) / 10.0$.
    pub power_pow: f64,
    /// Derived Momentum & Mass Factor: $\text{MMF} = (\text{MAS} / 70.0) \times \text{SPD}$.
    pub momentum_mass_factor_mmf: f64,
    /// Derived Fatigue Threshold: $\text{FT} = \text{FIT} + \lfloor\text{DIS} / 2\rfloor$.
    pub fatigue_threshold_ft: i32,
    /// Action Time Factor multiplier: $1.0 + 0.10\cdot\text{Fatigue} + 0.25\cdot\text{Shock}$.
    pub action_time_factor: f64,
    pub morale_state: MoraleState,
    /// Minimum Force allocation required by Morale/Rage ($\lfloor P_{\text{eff}} / 2 \rfloor$ in `Rage`, else `0`).
    pub min_force_required: i32,
    pub max_control_allowed: i32,
    pub max_force_allowed: i32,
    pub force_must_not_exceed_control: bool,
    /// Stature reach edge from `HGT` (`trunc((hgt_m - 1.75) / 0.15)`).
    pub height_reach_edge: i32,
    /// Baseline unarmed `Punch` Effective Reach Index (`2 + height_reach_edge + kin_reach_edge`).
    pub unarmed_reach_index: i32,
}

impl Default for TacticalPoolEnvelope {
    fn default() -> Self {
        compute_tactical_pool(&TacticalPoolParams::default())
    }
}

impl TacticalPoolEnvelope {
    #[must_use]
    pub const fn caps_triad(&self) -> Triad<i32> {
        self.caps
    }
}

/// Evaluation of a specific `Tempo + Control + Force` Tactical Triad allocation against a [`TacticalPoolEnvelope`]
/// (`docs/ttrpg/05-combat/tactical_triad_and_pools.md` §4.1–§4.4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TacticalTriadEvaluation {
    #[serde(flatten)]
    pub alloc: Triad<i32>,
    pub valid: bool,
    pub violations: Vec<String>,
    pub effective_tc: i32,
    /// Scaled melee Strike Impact ($\text{POW} \times (F / B)$).
    pub strike_impact: f64,
    /// Effective Rooted stability against throws, sweeps, and knockback ($F + \text{MMF}$).
    pub effective_root: f64,
    pub exertion_marks_gained: i32,
    pub archetype_label: String,
}

impl Deref for TacticalTriadEvaluation {
    type Target = Triad<i32>;

    fn deref(&self) -> &Self::Target {
        &self.alloc
    }
}

impl TacticalTriadEvaluation {
    #[must_use]
    pub const fn triad(&self) -> Triad<i32> {
        self.alloc
    }
}

/// Computes the [`TacticalPoolEnvelope`] ("Envelope & Fill") for a combatant
/// (`docs/ttrpg/05-combat/tactical_triad_and_pools.md` §3).
pub fn compute_tactical_pool(params: &TacticalPoolParams) -> TacticalPoolEnvelope {
    let c = &params.chars;
    let d_cog = compute_d_cog_score(c.ana, c.cre, c.foc);
    let ooda_init = compute_ooda_score(c.itu, c.ins, d_cog, c.spd);
    let combat_readiness_c = (params.skill_c + ooda_init).div_euclid(2);
    let n_i32 = params.skill_n as i32;
    let p_base = combat_readiness_c + (3 * n_i32);
    let neutral_baseline_b = p_base.div_euclid(3).max(1);

    let morale_mod = params.morale_state.pool_modifier();
    let p_eff =
        (p_base - (2 * params.fatigue_level.max(0)) - (2 * params.wound_shock_index.max(0))
            + morale_mod
            + params.condition.tactical_pool_mod)
            .max(0);

    let mastery_overflow = if n_i32 >= 5 {
        (n_i32 - 3).div_euclid(2)
    } else {
        0
    };
    let high_morale_bonus = i32::from(params.morale_state == MoraleState::High);

    let fatigue_spd_for_cap_penalty = if params.fatigue_level >= 3 { 2 } else { 0 };
    let is_metabolic_or_shock_unconscious = params.condition.is_unconscious
        || params.fatigue_level >= 5
        || params.wound_shock_index >= 5;

    let base_control_attr = if params.is_ranged {
        (c.dex + c.sig).div_euclid(2)
    } else {
        c.kin.max(c.dex)
    };
    let caps = if is_metabolic_or_shock_unconscious {
        Triad::ZERO
    } else {
        let base_caps = Triad::new(
            c.spd - fatigue_spd_for_cap_penalty + high_morale_bonus,
            base_control_attr + mastery_overflow,
            c.for_stat - fatigue_spd_for_cap_penalty + mastery_overflow + high_morale_bonus,
        );
        (base_caps
            - params.wound_cap_penalties.clamp_min(0)
            - params.condition.triad_cap_penalty.clamp_min(0))
        .clamp_min(0)
    };

    let power_pow = compute_pow_striking_power(c.for_stat, c.spd);
    let momentum_mass_factor_mmf = compute_mmf_momentum_factor(c.mas_kg, c.spd);
    let fatigue_threshold_ft = compute_fatigue_threshold_score(c.fit, c.dis);
    let height_reach_edge = compute_height_reach_edge(c.hgt_m);
    let unarmed_reach_index = 2 + height_reach_edge + compute_kin_reach_edge(c.kin);
    let action_time_factor = 1.0
        + (0.10 * f64::from(params.fatigue_level.max(0)))
        + (0.25 * f64::from(params.wound_shock_index.max(0)))
        + params.condition.action_time_factor_delta;

    let (min_force_required, max_control_allowed, max_force_allowed, force_must_not_exceed_control) =
        match params.morale_state {
            MoraleState::High | MoraleState::Steady => (0, caps.control, caps.force, false),
            MoraleState::Rage => (
                p_eff.div_euclid(2),
                caps.control.min(p_eff.div_euclid(4)),
                caps.force,
                false,
            ),
            MoraleState::Wavering => (0, caps.control, caps.force, true),
            MoraleState::Broken => (0, caps.control, 0, false),
            MoraleState::Panic => (0, 0, 0, false),
        };

    TacticalPoolEnvelope {
        d_cog,
        ooda_init,
        combat_readiness_c,
        p_base,
        p_eff,
        neutral_baseline_b,
        caps,
        tempo_cap: caps.tempo,
        control_cap: caps.control,
        force_cap: caps.force,
        mastery_overflow,
        power_pow,
        momentum_mass_factor_mmf,
        fatigue_threshold_ft,
        action_time_factor,
        morale_state: params.morale_state,
        min_force_required,
        max_control_allowed,
        max_force_allowed,
        force_must_not_exceed_control,
        height_reach_edge,
        unarmed_reach_index,
    }
}

/// Evaluates a [`Triad`] `(tempo, control, force)` allocation against a [`TacticalPoolEnvelope`]
/// and computes the resulting Count-Up Tick Cost (`TC`), Strike Impact, Root, Exertion Marks, and Archetype
/// (`docs/ttrpg/05-combat/tactical_triad_and_pools.md` §4.1–§4.4).
pub fn evaluate_tactical_triad(
    envelope: &TacticalPoolEnvelope,
    base_weapon_tc: i32,
    alloc: Triad<i32>,
) -> TacticalTriadEvaluation {
    let mut violations = Vec::new();
    let Triad {
        tempo,
        control,
        force,
    } = alloc;

    if alloc.has_negative() {
        violations
            .push("Aspect allocations (Tempo, Control, Force) cannot be negative.".to_string());
    }
    let sum = alloc.sum();
    if sum > envelope.p_eff {
        violations.push(format!(
            "Total allocated points ({sum}) exceed Effective Tactical Pool P_eff ({}).",
            envelope.p_eff
        ));
    }
    if tempo > envelope.caps.tempo && envelope.morale_state != MoraleState::Panic {
        violations.push(format!(
            "Tempo ({tempo}) exceeds Tempo Ceiling T_max ({}).",
            envelope.caps.tempo
        ));
    }
    if control > envelope.max_control_allowed {
        violations.push(format!(
            "Control ({control}) exceeds maximum allowed Control ({}) under {:?} morale.",
            envelope.max_control_allowed, envelope.morale_state
        ));
    }
    if force > envelope.max_force_allowed {
        violations.push(format!(
            "Force ({force}) exceeds maximum allowed Force ({}) under {:?} morale.",
            envelope.max_force_allowed, envelope.morale_state
        ));
    }
    if force < envelope.min_force_required {
        violations.push(format!(
            "Force ({force}) is below minimum required Force ({}) under {:?} morale.",
            envelope.min_force_required, envelope.morale_state
        ));
    }
    if envelope.force_must_not_exceed_control && force > control {
        violations.push(format!(
            "Under Wavering morale, Force ({force}) cannot exceed Control ({control})."
        ));
    }

    let scaled_base_tc = (base_weapon_tc as f64 * envelope.action_time_factor).round() as i32;
    let effective_tc = (scaled_base_tc - (tempo - envelope.neutral_baseline_b)).max(2);

    let strike_impact = envelope.power_pow * (force as f64 / envelope.neutral_baseline_b as f64);
    let effective_root = force as f64 + envelope.momentum_mass_factor_mmf;

    let exertion_marks_gained =
        i32::from(envelope.caps.tempo > 0 && tempo * 2 > envelope.caps.tempo)
            + i32::from(envelope.caps.force > 0 && force * 2 > envelope.caps.force);

    let shares = alloc.map(|x| x as f64 / (sum.max(1) as f64));
    let archetype_label = if shares.tempo >= 0.60 {
        "Pure T — All-Out Tempo (Sprint / Snap / Evade)"
    } else if shares.control >= 0.60 {
        "Pure C — All-Out Control (Turtle Guard / Counter-Trap)"
    } else if shares.force >= 0.60 {
        "Pure F — All-Out Force (Haymaker / Mag-Dump)"
    } else if shares.tempo >= 0.35 && shares.control >= 0.35 && shares.force < 0.25 {
        "TC — Tempo + Control (The Probe / Counter)"
    } else if shares.tempo >= 0.35 && shares.force >= 0.35 && shares.control < 0.25 {
        "TF — Tempo + Force (The Blitz / Dive)"
    } else if shares.control >= 0.35 && shares.force >= 0.35 && shares.tempo < 0.25 {
        "CF — Control + Force (The Finisher / Anchor)"
    } else {
        "Balanced Triad Allocation (T / C / F)"
    }
    .to_string();

    TacticalTriadEvaluation {
        alloc,
        valid: violations.is_empty(),
        violations,
        effective_tc,
        strike_impact,
        effective_root,
        exertion_marks_gained,
        archetype_label,
    }
}

/// Summary of the Combat Tactical Pool ("Envelope & Fill") interactive lab calculation
/// (`docs/ttrpg/05-combat/tactical_triad_and_pools.md` §3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TacticalPoolEnvelopeSummary {
    pub base_envelope: i32,
    pub raw_pool: i32,
    pub effective_pool: i32,
    pub overflow_wasted: i32,
    /// Net weapon reach modifier (`-2..=+3`).
    pub reach_modifier: i32,
    pub max_tempo: i32,
    pub max_control: i32,
    pub max_force: i32,
}

/// Computes the Satya Combat Tactical Pool ("Envelope & Fill") interactive lab summary
/// (`docs/ttrpg/05-combat/tactical_triad_and_pools.md` §3).
pub fn compute_tactical_pool_envelope(
    control_c: i32,
    skill_level: i32,
    delta_int: i32,
    delta_ext: i32,
    num_successes: i32,
    weapon_reach: i32,
    opponent_reach: i32,
) -> TacticalPoolEnvelopeSummary {
    let c_clamped = control_c.clamp(1, 20);
    let n_clamped = skill_level.clamp(0, 10);
    let s_clamped = num_successes.max(0);

    let env = compute_tactical_pool(&TacticalPoolParams {
        chars: CharacterCharacteristics {
            spd: c_clamped,
            for_stat: c_clamped,
            dex: c_clamped,
            kin: c_clamped,
            sig: c_clamped,
            ins: c_clamped,
            itu: c_clamped,
            ana: c_clamped,
            cre: c_clamped,
            foc: c_clamped,
            dis: c_clamped,
            fit: c_clamped,
            ..Default::default()
        },
        skill_c: c_clamped,
        skill_n: n_clamped as usize,
        fatigue_level: delta_int.max(0).div_euclid(2),
        ..Default::default()
    });

    let base_envelope = env.caps.sum().max(1);
    let reach_delta = weapon_reach - opponent_reach;
    let reach_modifier = (reach_delta * 2).clamp(-4, 4);
    let raw_pool = (env.p_eff - delta_ext.max(0) + (s_clamped * 2) + reach_modifier).max(0);
    let effective_pool = raw_pool.min(base_envelope);
    let overflow_wasted = (raw_pool - base_envelope).max(0);

    TacticalPoolEnvelopeSummary {
        base_envelope,
        raw_pool,
        effective_pool,
        overflow_wasted,
        reach_modifier,
        max_tempo: env.caps.tempo,
        max_control: env.caps.control,
        max_force: env.caps.force,
    }
}

/// Outcome of a Close-Quarters Tactical Triad (`Tempo`, `Control`, `Force`) contested exchange
/// (`docs/ttrpg/05-combat/melee_combat.md` §1–§2.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TacticalTriadContestOutcome {
    pub net_tempo: i32,
    pub net_control: i32,
    /// Whether the attacker seizes the initiative (`net_tempo >= 2 && net_control >= 0`).
    pub seizes_initiative: bool,
    pub guard_broken: bool,
    pub throw_triggered: bool,
    pub penetrating_force: i32,
    pub next_tick_cost: i32,
    pub archetype_label: String,
    pub outcome_summary: String,
}

/// Evaluates a Close-Quarters Tactical Triad (`Tempo`, `Control`, `Force`) exchange
/// (`docs/ttrpg/05-combat/melee_combat.md` §1–§2.3).
pub fn evaluate_tactical_triad_contest(
    attacker: Triad<i32>,
    defender: Triad<i32>,
    attacker_root: i32,
    defender_guard: i32,
    armor_dr: i32,
) -> TacticalTriadContestOutcome {
    let env = compute_tactical_pool(&TacticalPoolParams {
        skill_c: 14,
        skill_n: 5,
        ..Default::default()
    });
    let eval_res = evaluate_tactical_triad(&env, 8, attacker);

    let atk = attacker.clamp_min(0);
    let def = defender.clamp_min(0);
    let def_eff_c = def.control + defender_guard;
    let delta = atk - def;

    let net_tempo = delta.tempo;
    let net_control = delta.control;
    let seizes_initiative = net_tempo >= 2 && net_control >= 0;
    let guard_broken = (atk.control + (atk.force / 2).max(0)) > def_eff_c.max(0);
    let leveraged_throw_force = atk.force + (atk.control - def_eff_c).max(0);
    let effective_defender_root = def.force + (attacker_root / 3).max(1);
    let throw_triggered = leveraged_throw_force >= effective_defender_root;
    let raw_impact = atk.force + if guard_broken { net_control.max(0) } else { 0 };
    let penetrating_force =
        (raw_impact - armor_dr.max(0) - if guard_broken { 0 } else { def.control }).max(0);
    let defender_initiative_penalty = (def_eff_c - atk.control).max(0);
    let next_tick_cost = (eval_res.effective_tc + defender_initiative_penalty).max(2);

    let outcome_summary = if throw_triggered && penetrating_force >= 3 {
        "Decisive Takedown & Armor Breach (Prone +6 Ticks + Shock)".to_string()
    } else if throw_triggered {
        "Kuzushi Throw / Sweep (Leveraged Force Overcomes Root -> Prone +6 Ticks)".to_string()
    } else if guard_broken && penetrating_force > 0 {
        "Guard Broken & Penetrating Strike".to_string()
    } else if seizes_initiative {
        "Initiative Seized (Tempo & Control Advantage on Next Exchange)".to_string()
    } else if defender_initiative_penalty > 0 && penetrating_force == 0 {
        format!(
            "Defender Seizes Initiative (+{defender_initiative_penalty} Recovery Ticks / Pool Drain on Attacker)"
        )
    } else if penetrating_force > 0 {
        "Glancing Penetrating Blow (Behind-Armor Blunt Trauma)".to_string()
    } else {
        "Deflected on Guard / Bind Equilibrium".to_string()
    };

    TacticalTriadContestOutcome {
        net_tempo,
        net_control,
        seizes_initiative,
        guard_broken,
        throw_triggered,
        penetrating_force,
        next_tick_cost,
        archetype_label: eval_res.archetype_label,
        outcome_summary,
    }
}

// ============================================================================
// Tactical Triad Extensions (Decision Tick Modifier & Exertion Progression)
// ============================================================================

/// Computes the **Cognitive Decision Tick Modifier ($\Delta\text{TC}_{\text{decide}}$)** from
/// `docs/ttrpg/05-combat/tactical_triad_and_pools.md` §4.1.
pub fn compute_decision_tick_modifier(d_cog: i32, is_complex_or_feint: bool) -> i32 {
    if is_complex_or_feint {
        compute_delta_tc_decide(d_cog)
    } else {
        0
    }
}

/// Evaluates a `Tempo + Control + Force` [`Triad`] allocation including the optional `is_complex_or_feint`
/// Cognitive Decision Tick Modifier $\Delta\text{TC}_{\text{decide}}$
/// (`docs/ttrpg/05-combat/tactical_triad_and_pools.md` §4.1).
pub fn evaluate_tactical_triad_with_decision(
    envelope: &TacticalPoolEnvelope,
    base_weapon_tc: i32,
    alloc: Triad<i32>,
    is_complex_or_feint: bool,
) -> TacticalTriadEvaluation {
    let mut eval = evaluate_tactical_triad(envelope, base_weapon_tc, alloc);
    let delta_decide = compute_decision_tick_modifier(envelope.d_cog, is_complex_or_feint);
    let scaled_base_tc = (base_weapon_tc as f64 * envelope.action_time_factor).round() as i32;
    eval.effective_tc =
        (scaled_base_tc - (alloc.tempo - envelope.neutral_baseline_b) + delta_decide).max(2);
    eval
}

/// Result of accumulating Exertion Marks after a combat exchange
/// (`docs/ttrpg/05-combat/tactical_triad_and_pools.md` §4.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExertionProgressionResult {
    pub remaining_exertion_marks: i32,
    /// Updated systemic Fatigue Level (`-2` $P_{\text{eff}}$, `+2` $\Delta_{\text{int}}$, `+10%` `action_time_factor` per level).
    pub new_fatigue_level: i32,
    pub fatigue_levels_gained: i32,
}

/// Accumulates `exertion_marks_gained` against the combatant's Fatigue Threshold
/// $\text{FT} = \text{FIT} + \lfloor\text{DIS}/2\rfloor$ (`docs/ttrpg/05-combat/tactical_triad_and_pools.md` §4.4).
pub fn accumulate_exertion_marks(
    current_exertion_marks: i32,
    exertion_marks_gained: i32,
    current_fatigue_level: i32,
    fatigue_threshold_ft: i32,
) -> ExertionProgressionResult {
    let ft = fatigue_threshold_ft.max(1);
    let total_marks = (current_exertion_marks.max(0) + exertion_marks_gained.max(0)).max(0);
    let fatigue_levels_gained = total_marks.div_euclid(ft);
    let remaining_exertion_marks = total_marks.rem_euclid(ft);
    let new_fatigue_level = current_fatigue_level.max(0) + fatigue_levels_gained;

    ExertionProgressionResult {
        remaining_exertion_marks,
        new_fatigue_level,
        fatigue_levels_gained,
    }
}

// ============================================================================
// Melee Combat: Starting Modes, Weapon Catalog, Reach & Clinch, Exchanges
// ============================================================================

/// Backward-compatible type alias for [`CombatPostureMode`](crate::melee_engagement::CombatPostureMode)
/// (`docs/ttrpg/05-combat/melee_combat.md` §3.3).
pub type CombatEngagementMode = crate::melee_engagement::CombatPostureMode;

satya_engine_core::define_coded_enum! {
    /// Biomechanical mass-distribution and grip-fulcrum class for melee weapons
    /// (`docs/ttrpg/05-combat/melee_combat.md` §4.3).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "snake_case")]
    #[repr(usize)]
    pub enum WeaponErgonomicFamily [count = 9] {
        /// Natural limbs, boxing wraps, brass knuckles, sap gloves.
        #[default]
        Unarmed => { code: "unarmed", label: "Unarmed / Fist-Loaded", aliases: ["fists"] },
        /// Mass inside the hand; wrist-axis cuts, thrusts, and close traps (knives, karambit, stiletto).
        ShortBlades => { code: "short_blades", label: "Short Blades & Knives", aliases: ["knives", "knife"] },
        /// Uniformly distributed 1H shaft; rapid wrist snaps & redirection (rattan stick, baton, tonfa, la canne).
        SticksAndBatons => { code: "sticks_and_batons", label: "Sticks, Batons & Canes", aliases: ["sticks", "batons", "canes"] },
        /// Tip-weighted 1H head on a haft; rotational inertia and impact/hooking (1H mace, war hammer, tomahawk, wrench).
        OneHandedHafted => { code: "one_handed_hafted", label: "1H Hafted (Mace / Hatchet)", aliases: ["mace", "hatchet", "1h_hafted"] },
        /// Extended 1H blade balanced near guard/lower third; edge alignment & point control (sabre, rapier, machete, wakizashi, kukri).
        OneHandedSwords => { code: "one_handed_swords", label: "1H Swords & Blades", aliases: ["1h_swords", "sabre", "rapier", "machete"] },
        /// Balanced 2H blade (`1.1–1.5 kg`, fulcrum near guard); agile point/bind/winding control (katana, bastard longsword).
        TwoHandedSwords => { code: "two_handed_swords", label: "2H Balanced Swords (Katana / Longsword)", aliases: ["2h_swords", "katana", "longsword"] },
        /// Tip-weighted or heavy 2H hafted/club; high kinetic inertia and guard-crush (2H axe, sledgehammer, war club, bat, crowbar).
        TwoHandedHeavyHafted => { code: "two_handed_heavy_hafted", label: "2H Heavy Hafted & War Clubs", aliases: ["2h_heavy", "heavy_clubs", "sledge", "fire_axe"] },
        /// Long sliding 2H grip; two-ended leverage and Keep-Out measure (bo/jo staff, spear, polearm).
        PolearmsAndStaves => { code: "polearms_and_staves", label: "Polearms & Staves", aliases: ["staff", "polearm", "spear"] },
        /// Strapped or center-grip defensive wall & bash (riot shield, ballistic breacher shield).
        Shields => { code: "shields", label: "Riot & Ballistic Shields", aliases: ["shield"] },
    }
}

satya_engine_core::define_coded_enum! {
    /// Active gripping mode for melee weapons supporting hand-and-a-half ("bastard") or ricasso (*Halbschwert*) handling
    /// (`docs/ttrpg/05-combat/melee_combat.md` §4).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "snake_case")]
    pub enum WeaponGripMode [count = 3] {
        /// Single-handed grip (also *katate-uchi* / bastard one-handed handling, leaving off-hand free).
        #[default]
        OneHanded => { code: "one_handed", label: "One-Handed Grip", aliases: ["1h", "katate_uchi"] },
        /// Standard two-handed grip for balanced or heavy two-handed weapons.
        TwoHanded => { code: "two_handed", label: "Two-Handed Grip", aliases: ["2h"] },
        /// Choked forward grip on the dull ricasso / *Parierhaken* lugs (*Halbschwert* / half-swording).
        HalfSwordRicasso => {
            code: "half_sword_ricasso",
            label: "Half-Sword / Ricasso Grip (Halbschwert)",
            aliases: ["half_sword", "ricasso", "halbschwert"]
        },
    }
}

satya_engine_core::define_coded_enum! {
    /// Weight distribution and ergonomic purpose sub-profile within a weapon family
    /// (`docs/ttrpg/05-combat/melee_combat.md` §4.3).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "snake_case")]
    pub enum WeaponBalanceProfile [count = 5] {
        /// Balanced / uniform hafted, unarmed, shield, or symmetric staff handling (no sub-profile drift).
        #[default]
        Neutral => { code: "neutral", label: "Neutral / Uniform Balance", aliases: ["uniform", "standard"] },
        /// Guard/hilt-balanced point control for linear lunges and armor-gap thrusts (foil, rapier, jian, longsword, spear).
        Thruster => { code: "thruster", label: "Thruster (Hilt-Balanced Point Control)", aliases: ["thrust", "point"] },
        /// Agile curved blade tuned for fast draw cuts and sweeping parries (sabre, scimitar, karambit).
        Slasher => { code: "slasher", label: "Slasher (Agile Curved Edge)", aliases: ["slash", "cut"] },
        /// Forward-weighted heavy cleaver/blade trading draw speed (`+1 TC_act`) for chopping momentum (machete, falchion, dadao, kampilan, naginata).
        Chopper => { code: "chopper", label: "Chopper (Forward-Weighted Cleaver)", aliases: ["chop", "heavy_blade"] },
        /// Harmonized cut-and-thrust blade geometry agile enough for both fluid slashes and committed thrusts (katana, miaodao, kris/keris, combat knife).
        HybridCutThrust => { code: "hybrid_cut_thrust", label: "Hybrid Cut-and-Thrust", aliases: ["hybrid", "cut_and_thrust"] },
    }
}

satya_engine_core::define_coded_enum! {
    /// Biomechanical balance & weight familiarity status between a style's trained weapon families and a held weapon
    /// (`docs/ttrpg/05-combat/melee_combat.md` §4.3).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "snake_case")]
    pub enum WeaponFamiliarityStatus [count = 4] {
        #[default]
        Trained => { code: "trained", label: "Trained Family & Balance (0 Penalty)" },
        BalanceShift => { code: "balance_shift", label: "Trained Family / Unfamiliar Balance (+1 Δ_ext)" },
        ErgonomicCousin => { code: "ergonomic_cousin", label: "Ergonomic Cousin (+2 Δ_ext, +1 TC_act)" },
        Foreign => { code: "foreign", label: "Foreign Balance Class (+4 Δ_ext, +2 TC_decide, +1 Exposure)" },
    }
}

/// Evaluation of weight, balance, and grip familiarity for a [`WeaponErgonomicFamily`] and [`WeaponBalanceProfile`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeaponFamiliarityResult {
    pub weapon_family: WeaponErgonomicFamily,
    pub balance_profile: WeaponBalanceProfile,
    pub status: WeaponFamiliarityStatus,
    pub delta_ext_penalty: i32,
    pub tc_act_penalty: i32,
    pub tc_decide_penalty: i32,
    pub exposure_penalty: i32,
}

#[must_use]
const fn is_ergonomic_cousin(a: WeaponErgonomicFamily, b: WeaponErgonomicFamily) -> bool {
    use WeaponErgonomicFamily as F;
    matches!(
        (a, b),
        (F::ShortBlades, F::OneHandedSwords)
            | (F::OneHandedSwords, F::ShortBlades)
            | (F::SticksAndBatons, F::OneHandedSwords)
            | (F::OneHandedSwords, F::SticksAndBatons)
            | (F::SticksAndBatons, F::OneHandedHafted)
            | (F::OneHandedHafted, F::SticksAndBatons)
            | (F::OneHandedHafted, F::TwoHandedHeavyHafted)
            | (F::TwoHandedHeavyHafted, F::OneHandedHafted)
            | (F::OneHandedHafted, F::OneHandedSwords)
            | (F::OneHandedSwords, F::OneHandedHafted)
            | (F::OneHandedSwords, F::TwoHandedSwords)
            | (F::TwoHandedSwords, F::OneHandedSwords)
            | (F::TwoHandedSwords, F::PolearmsAndStaves)
            | (F::PolearmsAndStaves, F::TwoHandedSwords)
            | (F::TwoHandedHeavyHafted, F::PolearmsAndStaves)
            | (F::PolearmsAndStaves, F::TwoHandedHeavyHafted)
    )
}

/// Evaluates weapon family + [`WeaponBalanceProfile`] familiarity (`docs/ttrpg/05-combat/melee_combat.md` §4.3):
/// - Same family and matching balance (or `broad_family_mastery_at_n3 && skill_n >= 3`): `Trained` (`0` penalty).
/// - Same family with unfamiliar `balance_profile` while narrow or `skill_n < 3`: `BalanceShift` (`+1 Δ_ext`, plus `+1 TC_act` if either trained or wielded balance is `Chopper`).
/// - Adjacent ergonomic family: `ErgonomicCousin` (`+2 Δ_ext, +1 TC_act`).
/// - Unrelated family: `Foreign` (`+4 Δ_ext, +2 TC_decide, +1 Exposure`).
#[must_use]
pub fn evaluate_weapon_familiarity(
    trained_families: &[WeaponErgonomicFamily],
    trained_balance_focus: &[(WeaponErgonomicFamily, WeaponBalanceProfile)],
    broad_family_mastery_at_n3: bool,
    skill_n: i32,
    weapon_family: WeaponErgonomicFamily,
    balance_profile: WeaponBalanceProfile,
) -> WeaponFamiliarityResult {
    if weapon_family == WeaponErgonomicFamily::Unarmed {
        return WeaponFamiliarityResult {
            weapon_family,
            balance_profile,
            status: WeaponFamiliarityStatus::Trained,
            delta_ext_penalty: 0,
            tc_act_penalty: 0,
            tc_decide_penalty: 0,
            exposure_penalty: 0,
        };
    }
    if trained_families.contains(&weapon_family) {
        let mut has_focus_for_family = false;
        let mut matched_exact = false;
        let mut trained_chopper_in_family = false;
        for &(fam, bal) in trained_balance_focus {
            if fam == weapon_family {
                has_focus_for_family = true;
                if bal == balance_profile {
                    matched_exact = true;
                }
                if bal == WeaponBalanceProfile::Chopper {
                    trained_chopper_in_family = true;
                }
            }
        }
        if !has_focus_for_family || matched_exact || (broad_family_mastery_at_n3 && skill_n >= 3) {
            return WeaponFamiliarityResult {
                weapon_family,
                balance_profile,
                status: WeaponFamiliarityStatus::Trained,
                delta_ext_penalty: 0,
                tc_act_penalty: 0,
                tc_decide_penalty: 0,
                exposure_penalty: 0,
            };
        }
        let chopper_shift =
            balance_profile == WeaponBalanceProfile::Chopper || trained_chopper_in_family;
        return WeaponFamiliarityResult {
            weapon_family,
            balance_profile,
            status: WeaponFamiliarityStatus::BalanceShift,
            delta_ext_penalty: 1,
            tc_act_penalty: if chopper_shift { 1 } else { 0 },
            tc_decide_penalty: 0,
            exposure_penalty: 0,
        };
    }
    if trained_families
        .iter()
        .any(|&f| is_ergonomic_cousin(f, weapon_family))
    {
        return WeaponFamiliarityResult {
            weapon_family,
            balance_profile,
            status: WeaponFamiliarityStatus::ErgonomicCousin,
            delta_ext_penalty: 2,
            tc_act_penalty: 1,
            tc_decide_penalty: 0,
            exposure_penalty: 0,
        };
    }
    WeaponFamiliarityResult {
        weapon_family,
        balance_profile,
        status: WeaponFamiliarityStatus::Foreign,
        delta_ext_penalty: 4,
        tc_act_penalty: 0,
        tc_decide_penalty: 2,
        exposure_penalty: 1,
    }
}

/// Evaluates pure [`WeaponErgonomicFamily`] familiarity without balance sub-profile penalties
/// (wrapper around [`evaluate_weapon_familiarity`]).
#[must_use]
pub fn evaluate_weapon_family_familiarity(
    trained_families: &[WeaponErgonomicFamily],
    weapon_family: WeaponErgonomicFamily,
) -> WeaponFamiliarityResult {
    evaluate_weapon_familiarity(
        trained_families,
        &[],
        true,
        3,
        weapon_family,
        WeaponBalanceProfile::Neutral,
    )
}

satya_engine_core::define_coded_enum! {
    /// Canonical Melee Weapon / Unarmed Strike identifier (`33` entries)
    /// (`docs/ttrpg/05-combat/melee_combat.md` §4–§4.1).
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum MeleeWeaponId [count = 33] {
        UnarmedJabLowKickClinchKnee => { code: "unarmed_jab_low_kick_clinch_knee", label: "Unarmed (Jab / Low Kick / Clinch Knee)" },
        UnarmedHaymakerHighKickThrow => { code: "unarmed_haymaker_high_kick_throw", label: "Unarmed (Haymaker / High Kick / Throw)" },
        CombatKnifeKarambitShiv => {
            code: "combat_knife_karambit_shiv",
            label: "Combat Knife / Tactical Dagger / Shiv",
            aliases: ["combat_knife", "dagger"]
        },
        ExpandableBatonTonfaClub => { code: "expandable_baton_tonfa_club", label: "Expandable Baton / Tonfa / Club" },
        MacheteWakizashiTacticalBlade => { code: "machete_wakizashi_tactical_blade", label: "Machete / Wakizashi / Tactical Blade" },
        TwoHandedStaffSpearRiotShield => { code: "two_handed_staff_spear_riot_shield", label: "Two-Handed Staff / Spear / Riot Shield" },
        BrassKnucklesSapGloves => { code: "brass_knuckles_sap_gloves", label: "Brass Knuckles / Weighted Sap Gloves" },
        ImprovisedBottleBrickWrench => { code: "improvised_bottle_brick_wrench", label: "Improvised Bottle / Brick / Mechanic Wrench" },
        FoldingPocketKnifeBoxCutter => { code: "folding_pocket_knife_box_cutter", label: "Folding Pocket Knife / Box Cutter" },
        StilettoIcepickDirk => { code: "stiletto_icepick_dirk", label: "Stiletto / Icepick / Armor-Gap Dirk" },
        TacticalTomahawkHatchet => { code: "tactical_tomahawk_hatchet", label: "Tactical Tomahawk / Hatchet" },
        HeavyFlashlightMaglite => { code: "heavy_flashlight_maglite", label: "Heavy Flashlight / D-Cell Torch" },
        BaseballBatLeadPipe => { code: "baseball_bat_lead_pipe", label: "Baseball Bat / Lead Pipe" },
        CrowbarPrybar => { code: "crowbar_prybar", label: "Steel Crowbar / Prybar" },
        TwoHandedSledgehammerFireAxe => { code: "two_handed_sledgehammer_fire_axe", label: "Two-Handed Sledgehammer / Fire Axe" },
        HalliganBreachingBar => { code: "halligan_breaching_bar", label: "Halligan Entry & Breaching Bar" },
        KatanaLongsword => {
            code: "katana_longsword",
            label: "Katana / Miaodao (Hand-and-a-Half Curved Blade)",
            aliases: ["katana", "miaodao"]
        },
        KukriBoloChopper => { code: "kukri_bolo_chopper", label: "Heavy Kukri / Bolo Field Chopper" },
        StunBatonShockProd => { code: "stun_baton_shock_prod", label: "High-Voltage Stun Baton / Shock Prod" },
        BoStaffSteelPipeLong => { code: "bo_staff_steel_pipe_long", label: "Bo Staff / Long Steel Pole" },
        PolycarbonateRiotShield => { code: "polycarbonate_riot_shield", label: "Clear Polycarbonate Riot Shield" },
        BallisticBreacherShieldNij3 => { code: "ballistic_breacher_shield_nij3", label: "NIJ III Ballistic Breacher Shield" },
        KarambitCurvedClaw => {
            code: "karambit_curved_claw",
            label: "Karambit (Curved Claw Retention Knife)",
            aliases: ["karambit", "kerambit"]
        },
        RattanStickEskrimaCane => {
            code: "rattan_stick_eskrima_cane",
            label: "Rattan Eskrima Stick / La Canne Walking Stick",
            aliases: ["rattan_stick", "eskrima_stick", "la_canne", "cane"]
        },
        MaceWarHammer => {
            code: "mace_war_hammer",
            label: "1H Tactical Mace / War Hammer",
            aliases: ["mace", "war_hammer", "morningstar"]
        },
        SabreArmingSword => {
            code: "sabre_arming_sword",
            label: "Sabre / Scimitar / Cutlass (Slasher)",
            aliases: ["sabre", "saber", "scimitar", "cutlass"]
        },
        RapierFoilEpee => {
            code: "rapier_foil_epee",
            label: "Rapier / Foil / Épée (Thrusting Blade)",
            aliases: ["rapier", "foil", "epee", "smallsword"]
        },
        BastardLongswordRicasso => {
            code: "bastard_longsword_ricasso",
            label: "European Bastard / Longsword (w/ Ricasso & Lugs)",
            aliases: ["longsword", "bastard_sword", "halbschwert"]
        },
        JianStraightSword => {
            code: "jian_straight_sword",
            label: "Chinese Jian / Straight Arming Sword (Thruster)",
            aliases: ["jian", "arming_sword"]
        },
        KrisKerisWaveBlade => {
            code: "kris_keris_wave_blade",
            label: "Kris / Keris / Ginunting (Hybrid Cut-and-Thrust)",
            aliases: ["kris", "keris", "ginunting"]
        },
        FalchionDadaoKampilan => {
            code: "falchion_dadao_kampilan",
            label: "Falchion / Chinese Dadao / Filipino Kampilan (Chopper)",
            aliases: ["falchion", "dadao", "kampilan"]
        },
        SpearLongThrust => {
            code: "spear_long_thrust",
            label: "Tactical / Winged Spear (Thruster Polearm)",
            aliases: ["spear", "yari", "sibat"]
        },
        NaginataPoleaxeHalberd => {
            code: "naginata_poleaxe_halberd",
            label: "Naginata / Poleaxe / Halberd (Chopper Polearm)",
            aliases: ["naginata", "poleaxe", "halberd"]
        },
    }
}

impl MeleeWeaponId {
    /// Canonical carried physical mass in kilograms (`kg`) for encumbrance calculations.
    #[must_use]
    pub const fn mass_kg(self) -> f64 {
        self.spec().mass_kg
    }

    /// Passive shield ballistic & edged resistance `(PR_Edged, PR_Ballistic, BTD)` when actively held
    /// (`docs/ttrpg/05-combat/melee_combat.md` §4.1).
    #[must_use]
    pub const fn shield_ballistic_protection(self) -> Option<(i32, i32, i32)> {
        match self {
            Self::PolycarbonateRiotShield | Self::TwoHandedStaffSpearRiotShield => Some((5, 1, 4)),
            Self::BallisticBreacherShieldNij3 => Some((6, 6, 6)),
            _ => None,
        }
    }
}

/// Resolved weapon handling stats after applying an active [`WeaponGripMode`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EffectiveMeleeWeaponStats {
    pub family: WeaponErgonomicFamily,
    pub balance_profile: WeaponBalanceProfile,
    pub grip: WeaponGripMode,
    pub min_reach: i32,
    pub max_reach: i32,
    pub base_tc: i32,
    pub guard_bonus: i32,
    pub pow_multiplier: f64,
    pub swing_mode: Option<MeleeAttackModeSpec>,
    pub thrust_mode: Option<MeleeAttackModeSpec>,
    pub trap_bind_bonus: i32,
    pub disarm_bonus: i32,
    pub block_sweep_force_bonus: i32,
    pub has_keep_out_property: bool,
}

/// Canonical profile for a Melee Weapon or Unarmed Attack (`docs/ttrpg/05-combat/melee_combat.md` §4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeleeWeaponProfile {
    pub id: MeleeWeaponId,
    pub name: &'static str,
    pub family: WeaponErgonomicFamily,
    pub balance_profile: WeaponBalanceProfile,
    pub default_grip: WeaponGripMode,
    pub allows_one_handed_grip: bool,
    pub allows_two_handed_grip: bool,
    pub allows_half_sword_ricasso: bool,
    pub min_reach: i32,
    pub max_reach: i32,
    pub base_tc: i32,
    /// Passive Guard bonus added to `Control` when parrying/defending (`-1..=+4`).
    pub guard_bonus: i32,
    /// Multiplier applied to $\text{POW} \times (F / B)$ strike impact (`0.9`, `1.0`, `1.2`, `1.6`, etc.).
    pub pow_multiplier: f64,
    /// Flat bonus added to base trauma or bleed (`+2` knife bleed, `+4` tactical blade trauma).
    pub flat_trauma_or_bleed_bonus: i32,
    pub swing_mode: Option<MeleeAttackModeSpec>,
    pub thrust_mode: Option<MeleeAttackModeSpec>,
    pub trap_bind_bonus: i32,
    pub disarm_bonus: i32,
    pub block_sweep_force_bonus: i32,
    /// Whether this weapon imposes a `+4` $\Delta_{\text{ext}}$ keep-out penalty on shorter-reach attackers.
    pub has_keep_out_property: bool,
    /// Canonical carried physical mass in kilograms (`kg`).
    pub mass_kg: f64,
}

impl MeleeWeaponProfile {
    /// Resolves effective weapon statistics under an optional [`WeaponGripMode`] override
    /// (`OneHanded` *katate-uchi*/bastard handling, `TwoHanded` heavy chopper brace, or `HalfSwordRicasso` *Halbschwert*).
    pub fn resolve_for_grip(
        &self,
        grip: Option<WeaponGripMode>,
    ) -> Result<EffectiveMeleeWeaponStats, String> {
        let active_grip = grip.unwrap_or(self.default_grip);
        if active_grip == self.default_grip {
            return Ok(EffectiveMeleeWeaponStats {
                family: self.family,
                balance_profile: self.balance_profile,
                grip: active_grip,
                min_reach: self.min_reach,
                max_reach: self.max_reach,
                base_tc: self.base_tc,
                guard_bonus: self.guard_bonus,
                pow_multiplier: self.pow_multiplier,
                swing_mode: self.swing_mode,
                thrust_mode: self.thrust_mode,
                trap_bind_bonus: self.trap_bind_bonus,
                disarm_bonus: self.disarm_bonus,
                block_sweep_force_bonus: self.block_sweep_force_bonus,
                has_keep_out_property: self.has_keep_out_property,
            });
        }
        match active_grip {
            WeaponGripMode::OneHanded
                if self.default_grip == WeaponGripMode::TwoHanded && self.allows_one_handed_grip =>
            {
                Ok(EffectiveMeleeWeaponStats {
                    family: WeaponErgonomicFamily::OneHandedSwords,
                    balance_profile: self.balance_profile,
                    grip: active_grip,
                    min_reach: self.min_reach,
                    max_reach: self.max_reach,
                    base_tc: self.base_tc + 1,
                    guard_bonus: self.guard_bonus - 1,
                    pow_multiplier: (self.pow_multiplier - 0.25).max(0.85),
                    swing_mode: self.swing_mode,
                    thrust_mode: self.thrust_mode,
                    trap_bind_bonus: self.trap_bind_bonus,
                    disarm_bonus: self.disarm_bonus,
                    block_sweep_force_bonus: self.block_sweep_force_bonus,
                    has_keep_out_property: self.has_keep_out_property,
                })
            }
            WeaponGripMode::TwoHanded
                if self.default_grip == WeaponGripMode::OneHanded && self.allows_two_handed_grip =>
            {
                Ok(EffectiveMeleeWeaponStats {
                    family: if self.family == WeaponErgonomicFamily::OneHandedSwords {
                        WeaponErgonomicFamily::TwoHandedSwords
                    } else {
                        self.family
                    },
                    balance_profile: self.balance_profile,
                    grip: active_grip,
                    min_reach: self.min_reach,
                    max_reach: self.max_reach,
                    base_tc: self.base_tc,
                    guard_bonus: self.guard_bonus + 1,
                    pow_multiplier: self.pow_multiplier + 0.15,
                    swing_mode: self.swing_mode,
                    thrust_mode: self.thrust_mode,
                    trap_bind_bonus: self.trap_bind_bonus,
                    disarm_bonus: self.disarm_bonus,
                    block_sweep_force_bonus: self.block_sweep_force_bonus,
                    has_keep_out_property: self.has_keep_out_property,
                })
            }
            WeaponGripMode::HalfSwordRicasso if self.allows_half_sword_ricasso => {
                Ok(EffectiveMeleeWeaponStats {
                    family: self.family,
                    balance_profile: WeaponBalanceProfile::Thruster,
                    grip: active_grip,
                    min_reach: 1,
                    max_reach: 2,
                    base_tc: self.base_tc,
                    guard_bonus: self.guard_bonus + 1,
                    pow_multiplier: self.pow_multiplier,
                    swing_mode: Some(MeleeAttackModeSpec {
                        damage_type: WeaponDamageType::Blunt,
                        pow_multiplier_override: Some(0.95),
                        base_pen: 0,
                        trauma_bonus: 2,
                        bleed_grade_bonus: 0,
                        heavy_chopper_babt: false,
                    }),
                    thrust_mode: Some(MeleeAttackModeSpec {
                        damage_type: WeaponDamageType::IcepickOrFlechette,
                        pow_multiplier_override: Some(1.00),
                        base_pen: 4,
                        trauma_bonus: 3,
                        bleed_grade_bonus: 0,
                        heavy_chopper_babt: false,
                    }),
                    trap_bind_bonus: self.trap_bind_bonus + 2,
                    disarm_bonus: self.disarm_bonus + 1,
                    block_sweep_force_bonus: self.block_sweep_force_bonus,
                    has_keep_out_property: false,
                })
            }
            _ => Err(format!(
                "Weapon '{}' does not support {} grip.",
                self.name,
                active_grip.label()
            )),
        }
    }
}

const fn m_mode(
    damage_type: WeaponDamageType,
    pow_override: Option<f64>,
    base_pen: i32,
    trauma_bonus: i32,
    bleed_grade_bonus: i32,
    heavy_chopper_babt: bool,
) -> MeleeAttackModeSpec {
    MeleeAttackModeSpec {
        damage_type,
        pow_multiplier_override: pow_override,
        base_pen,
        trauma_bonus,
        bleed_grade_bonus,
        heavy_chopper_babt,
    }
}

macro_rules! mw {
    (
        $id:ident, $name:literal, $fam:ident, $bal:ident,
        grip: ($def_grip:ident, $one_h:expr, $two_h:expr, $half:expr),
        reach: ($min_r:expr, $max_r:expr), $tc:expr, $guard:expr, $pow:expr, $flat:expr,
        modes: ($swing:expr, $thrust:expr),
        geom: (trap: $trap:expr, disarm: $disarm:expr, blk: $blk:expr, keep: $keep:expr),
        mass: $mass:expr
    ) => {
        MeleeWeaponProfile {
            id: MeleeWeaponId::$id,
            name: $name,
            family: WeaponErgonomicFamily::$fam,
            balance_profile: WeaponBalanceProfile::$bal,
            default_grip: WeaponGripMode::$def_grip,
            allows_one_handed_grip: $one_h,
            allows_two_handed_grip: $two_h,
            allows_half_sword_ricasso: $half,
            min_reach: $min_r,
            max_reach: $max_r,
            base_tc: $tc,
            guard_bonus: $guard,
            pow_multiplier: $pow,
            flat_trauma_or_bleed_bonus: $flat,
            swing_mode: $swing,
            thrust_mode: $thrust,
            trap_bind_bonus: $trap,
            disarm_bonus: $disarm,
            block_sweep_force_bonus: $blk,
            has_keep_out_property: $keep,
            mass_kg: $mass,
        }
    };
}

/// Canonical 33-entry Melee Weapon, Breaching Tool & Shield Catalog
/// (`docs/ttrpg/05-combat/melee_combat.md` §4–§4.1).
pub const MELEE_WEAPON_CATALOG: [MeleeWeaponProfile; 33] = [
    mw!(
        UnarmedJabLowKickClinchKnee, "Unarmed (Jab / Low Kick / Clinch Knee)", Unarmed, Neutral,
        grip: (OneHanded, true, false, false), reach: (1, 1), 8, 0, 1.0, 0,
        modes: (Some(m_mode(WeaponDamageType::Blunt, None, 0, 0, 0, false)), None),
        geom: (trap: 0, disarm: 0, blk: 0, keep: false), mass: 0.0
    ),
    mw!(
        UnarmedHaymakerHighKickThrow, "Unarmed (Haymaker / High Kick / Throw)", Unarmed, Neutral,
        grip: (OneHanded, true, false, false), reach: (1, 2), 10, -1, 1.25, 0,
        modes: (Some(m_mode(WeaponDamageType::Blunt, None, 0, 0, 0, false)), None),
        geom: (trap: 0, disarm: 0, blk: 0, keep: false), mass: 0.0
    ),
    mw!(
        CombatKnifeKarambitShiv, "Combat Knife / Tactical Dagger / Shiv", ShortBlades, HybridCutThrust,
        grip: (OneHanded, true, false, false), reach: (1, 1), 7, -1, 1.0, 2,
        modes: (
            Some(m_mode(WeaponDamageType::Cutting, None, 1, 2, 1, false)),
            Some(m_mode(WeaponDamageType::Impaling, None, 2, 2, 0, false))
        ),
        geom: (trap: 0, disarm: 0, blk: 0, keep: false), mass: 0.35
    ),
    mw!(
        ExpandableBatonTonfaClub, "Expandable Baton / Tonfa / Club", SticksAndBatons, Neutral,
        grip: (OneHanded, true, false, false), reach: (2, 2), 8, 2, 1.2, 0,
        modes: (
            Some(m_mode(WeaponDamageType::Blunt, None, 0, 0, 0, false)),
            Some(m_mode(WeaponDamageType::Blunt, Some(0.65), 0, 0, 0, false))
        ),
        geom: (trap: 1, disarm: 0, blk: 0, keep: false), mass: 0.65
    ),
    mw!(
        MacheteWakizashiTacticalBlade, "Machete / Wakizashi / Tactical Blade", OneHandedSwords, Chopper,
        grip: (OneHanded, true, false, false), reach: (2, 3), 9, 1, 1.15, 4,
        modes: (
            Some(m_mode(WeaponDamageType::Cutting, None, 1, 4, 1, true)),
            Some(m_mode(WeaponDamageType::Impaling, Some(0.95), 2, 2, 0, false))
        ),
        geom: (trap: 0, disarm: 0, blk: 0, keep: false), mass: 0.95
    ),
    mw!(
        TwoHandedStaffSpearRiotShield, "Two-Handed Staff / Spear / Riot Shield", PolearmsAndStaves, Neutral,
        grip: (TwoHanded, false, true, false), reach: (4, 4), 10, 3, 1.2, 0,
        modes: (
            Some(m_mode(WeaponDamageType::Blunt, None, 0, 0, 0, false)),
            Some(m_mode(WeaponDamageType::Impaling, None, 2, 2, 0, false))
        ),
        geom: (trap: 1, disarm: 0, blk: 2, keep: true), mass: 3.40
    ),
    mw!(
        BrassKnucklesSapGloves, "Brass Knuckles / Weighted Sap Gloves", Unarmed, Neutral,
        grip: (OneHanded, true, false, false), reach: (1, 1), 7, 0, 1.15, 1,
        modes: (Some(m_mode(WeaponDamageType::Blunt, None, 0, 1, 0, false)), None),
        geom: (trap: 0, disarm: 0, blk: 0, keep: false), mass: 0.25
    ),
    mw!(
        ImprovisedBottleBrickWrench, "Improvised Bottle / Brick / Mechanic Wrench", OneHandedHafted, Neutral,
        grip: (OneHanded, true, false, false), reach: (1, 1), 8, -1, 1.10, 1,
        modes: (Some(m_mode(WeaponDamageType::Blunt, None, 0, 1, 0, false)), None),
        geom: (trap: 0, disarm: 0, blk: 0, keep: false), mass: 0.70
    ),
    mw!(
        FoldingPocketKnifeBoxCutter, "Folding Pocket Knife / Box Cutter", ShortBlades, Neutral,
        grip: (OneHanded, true, false, false), reach: (1, 1), 6, -1, 0.90, 1,
        modes: (
            Some(m_mode(WeaponDamageType::Cutting, None, 0, 1, 1, false)),
            Some(m_mode(WeaponDamageType::Impaling, Some(0.75), 1, 1, 0, false))
        ),
        geom: (trap: 0, disarm: 0, blk: 0, keep: false), mass: 0.12
    ),
    mw!(
        StilettoIcepickDirk, "Stiletto / Icepick / Armor-Gap Dirk", ShortBlades, Thruster,
        grip: (OneHanded, true, false, false), reach: (1, 1), 6, -1, 0.95, 3,
        modes: (
            None,
            Some(m_mode(WeaponDamageType::IcepickOrFlechette, None, 3, 2, 0, false))
        ),
        geom: (trap: 0, disarm: 0, blk: 0, keep: false), mass: 0.22
    ),
    mw!(
        TacticalTomahawkHatchet, "Tactical Tomahawk / Camp Hatchet", OneHandedHafted, Neutral,
        grip: (OneHanded, true, false, false), reach: (2, 2), 9, 0, 1.30, 3,
        modes: (
            Some(m_mode(WeaponDamageType::Cutting, None, 2, 3, 1, true)),
            Some(m_mode(WeaponDamageType::Impaling, Some(0.90), 2, 2, 0, false))
        ),
        geom: (trap: 1, disarm: 0, blk: 1, keep: false), mass: 0.85
    ),
    mw!(
        HeavyFlashlightMaglite, "Heavy Aircraft-Aluminum Flashlight / D-Cell Torch", SticksAndBatons, Neutral,
        grip: (OneHanded, true, false, false), reach: (1, 2), 8, 0, 1.15, 1,
        modes: (
            Some(m_mode(WeaponDamageType::Blunt, None, 0, 1, 0, false)),
            Some(m_mode(WeaponDamageType::Blunt, Some(0.65), 0, 0, 0, false))
        ),
        geom: (trap: 0, disarm: 0, blk: 0, keep: false), mass: 0.85
    ),
    mw!(
        BaseballBatLeadPipe, "Aluminum Baseball Bat / Lead Pipe", TwoHandedHeavyHafted, Neutral,
        grip: (TwoHanded, false, true, false), reach: (2, 2), 9, 0, 1.30, 2,
        modes: (Some(m_mode(WeaponDamageType::Blunt, None, 0, 2, 0, false)), None),
        geom: (trap: 0, disarm: 0, blk: 1, keep: false), mass: 1.10
    ),
    mw!(
        CrowbarPrybar, "Hardened Steel Crowbar / Wrecking Prybar", TwoHandedHeavyHafted, Neutral,
        grip: (TwoHanded, false, true, false), reach: (2, 2), 9, 1, 1.25, 2,
        modes: (
            Some(m_mode(WeaponDamageType::Blunt, None, 0, 2, 0, false)),
            Some(m_mode(WeaponDamageType::Impaling, Some(0.85), 1, 1, 0, false))
        ),
        geom: (trap: 1, disarm: 0, blk: 1, keep: false), mass: 1.80
    ),
    mw!(
        TwoHandedSledgehammerFireAxe, "Two-Handed Sledgehammer / Fire Axe", TwoHandedHeavyHafted, Neutral,
        grip: (TwoHanded, false, true, false), reach: (2, 3), 12, -1, 1.60, 4,
        modes: (
            Some(m_mode(WeaponDamageType::Cutting, None, 2, 4, 1, true)),
            Some(m_mode(WeaponDamageType::Blunt, Some(1.00), 0, 4, 0, false))
        ),
        geom: (trap: 0, disarm: 0, blk: 1, keep: false), mass: 4.50
    ),
    mw!(
        HalliganBreachingBar, "Halligan Entry & Breaching Bar", TwoHandedHeavyHafted, Neutral,
        grip: (TwoHanded, false, true, false), reach: (2, 3), 11, 1, 1.45, 3,
        modes: (
            Some(m_mode(WeaponDamageType::Blunt, None, 0, 3, 0, false)),
            Some(m_mode(WeaponDamageType::Impaling, Some(0.90), 3, 2, 0, false))
        ),
        geom: (trap: 1, disarm: 0, blk: 2, keep: false), mass: 4.20
    ),
    mw!(
        KatanaLongsword, "Katana / Miaodao (Hand-and-a-Half Curved Blade)", TwoHandedSwords, HybridCutThrust,
        grip: (TwoHanded, true, true, false), reach: (3, 3), 9, 2, 1.30, 4,
        modes: (
            Some(m_mode(WeaponDamageType::Cutting, None, 2, 4, 1, false)),
            Some(m_mode(WeaponDamageType::Impaling, None, 2, 3, 0, false))
        ),
        geom: (trap: 1, disarm: 0, blk: 1, keep: false), mass: 1.25
    ),
    mw!(
        KukriBoloChopper, "Heavy Kukri / Bolo Field Chopper", OneHandedSwords, Chopper,
        grip: (OneHanded, true, false, false), reach: (2, 2), 8, 0, 1.25, 3,
        modes: (
            Some(m_mode(WeaponDamageType::Cutting, None, 1, 3, 1, true)),
            Some(m_mode(WeaponDamageType::Impaling, Some(0.85), 1, 2, 0, false))
        ),
        geom: (trap: 0, disarm: 0, blk: 0, keep: false), mass: 0.75
    ),
    mw!(
        StunBatonShockProd, "High-Voltage Stun Baton / Shock Prod", SticksAndBatons, Neutral,
        grip: (OneHanded, true, false, false), reach: (2, 2), 8, 1, 1.05, 2,
        modes: (
            Some(m_mode(WeaponDamageType::Blunt, None, 0, 2, 0, false)),
            Some(m_mode(WeaponDamageType::Blunt, Some(0.75), 0, 2, 0, false))
        ),
        geom: (trap: 0, disarm: 0, blk: 0, keep: false), mass: 0.75
    ),
    mw!(
        BoStaffSteelPipeLong, "Bo Staff / 1.8m Long Steel Rebar Pole", PolearmsAndStaves, Neutral,
        grip: (TwoHanded, false, true, false), reach: (3, 4), 9, 3, 1.15, 0,
        modes: (
            Some(m_mode(WeaponDamageType::Blunt, None, 0, 0, 0, false)),
            Some(m_mode(WeaponDamageType::Blunt, Some(0.85), 0, 0, 0, false))
        ),
        geom: (trap: 1, disarm: 1, blk: 2, keep: true), mass: 1.40
    ),
    mw!(
        PolycarbonateRiotShield, "Clear Polycarbonate Riot Shield (PR 5 Edged / PR 1 Ballistic)", Shields, Neutral,
        grip: (OneHanded, true, false, false), reach: (1, 2), 9, 4, 0.90, 0,
        modes: (Some(m_mode(WeaponDamageType::Blunt, None, 0, 0, 0, false)), None),
        geom: (trap: 0, disarm: 0, blk: 4, keep: false), mass: 3.20
    ),
    mw!(
        BallisticBreacherShieldNij3, "NIJ III/RF1 Ballistic Breacher Shield (PR 6 Ballistic / BTD 6)", Shields, Neutral,
        grip: (OneHanded, true, false, false), reach: (1, 2), 11, 4, 1.05, 1,
        modes: (Some(m_mode(WeaponDamageType::Blunt, None, 0, 1, 0, false)), None),
        geom: (trap: 0, disarm: 0, blk: 6, keep: false), mass: 9.80
    ),
    mw!(
        KarambitCurvedClaw, "Karambit (Curved Claw Retention Knife)", ShortBlades, Slasher,
        grip: (OneHanded, true, false, false), reach: (1, 1), 6, 0, 0.95, 2,
        modes: (
            Some(m_mode(WeaponDamageType::Cutting, None, 1, 2, 1, false)),
            None
        ),
        geom: (trap: 2, disarm: 1, blk: 0, keep: false), mass: 0.24
    ),
    mw!(
        RattanStickEskrimaCane, "Rattan Eskrima Stick / La Canne Walking Stick", SticksAndBatons, Neutral,
        grip: (OneHanded, true, false, false), reach: (2, 2), 7, 2, 1.10, 1,
        modes: (
            Some(m_mode(WeaponDamageType::Blunt, None, 0, 1, 0, false)),
            Some(m_mode(WeaponDamageType::Blunt, Some(0.65), 0, 0, 0, false))
        ),
        geom: (trap: 1, disarm: 1, blk: 0, keep: false), mass: 0.38
    ),
    mw!(
        MaceWarHammer, "1H Tactical Mace / War Hammer", OneHandedHafted, Neutral,
        grip: (OneHanded, true, false, false), reach: (2, 2), 9, 0, 1.35, 3,
        modes: (
            Some(m_mode(WeaponDamageType::Blunt, None, 0, 3, 0, false)),
            Some(m_mode(WeaponDamageType::Impaling, Some(0.85), 2, 2, 0, false))
        ),
        geom: (trap: 0, disarm: 0, blk: 1, keep: false), mass: 1.25
    ),
    mw!(
        SabreArmingSword, "Sabre / Scimitar / Cutlass (Slasher)", OneHandedSwords, Slasher,
        grip: (OneHanded, true, false, false), reach: (2, 3), 8, 2, 1.20, 3,
        modes: (
            Some(m_mode(WeaponDamageType::Cutting, None, 1, 3, 1, false)),
            Some(m_mode(WeaponDamageType::Impaling, None, 2, 2, 0, false))
        ),
        geom: (trap: 1, disarm: 0, blk: 0, keep: false), mass: 0.85
    ),
    mw!(
        RapierFoilEpee, "Rapier / Foil / Épée (Thrusting Blade)", OneHandedSwords, Thruster,
        grip: (OneHanded, true, false, false), reach: (3, 3), 7, 2, 1.00, 2,
        modes: (
            None,
            Some(m_mode(WeaponDamageType::IcepickOrFlechette, None, 3, 2, 0, false))
        ),
        geom: (trap: 1, disarm: 1, blk: 0, keep: false), mass: 0.95
    ),
    mw!(
        BastardLongswordRicasso, "European Bastard / Longsword (w/ Ricasso & Lugs)", TwoHandedSwords, Thruster,
        grip: (TwoHanded, true, true, true), reach: (3, 3), 9, 2, 1.30, 4,
        modes: (
            Some(m_mode(WeaponDamageType::Cutting, None, 2, 4, 1, false)),
            Some(m_mode(WeaponDamageType::Impaling, None, 2, 3, 0, false))
        ),
        geom: (trap: 1, disarm: 1, blk: 1, keep: false), mass: 1.40
    ),
    mw!(
        JianStraightSword, "Chinese Jian / Straight Arming Sword (Thruster)", OneHandedSwords, Thruster,
        grip: (OneHanded, true, false, false), reach: (2, 3), 7, 2, 1.10, 2,
        modes: (
            Some(m_mode(WeaponDamageType::Cutting, None, 1, 2, 1, false)),
            Some(m_mode(WeaponDamageType::Impaling, None, 2, 3, 0, false))
        ),
        geom: (trap: 1, disarm: 1, blk: 0, keep: false), mass: 0.90
    ),
    mw!(
        KrisKerisWaveBlade, "Kris / Keris / Ginunting (Hybrid Cut-and-Thrust)", OneHandedSwords, HybridCutThrust,
        grip: (OneHanded, true, false, false), reach: (2, 2), 7, 1, 1.15, 3,
        modes: (
            Some(m_mode(WeaponDamageType::Cutting, None, 1, 3, 1, false)),
            Some(m_mode(WeaponDamageType::Impaling, None, 2, 3, 0, false))
        ),
        geom: (trap: 1, disarm: 0, blk: 0, keep: false), mass: 0.75
    ),
    mw!(
        FalchionDadaoKampilan, "Falchion / Chinese Dadao / Filipino Kampilan (Chopper)", OneHandedSwords, Chopper,
        grip: (OneHanded, true, true, false), reach: (2, 3), 10, 1, 1.35, 4,
        modes: (
            Some(m_mode(WeaponDamageType::Cutting, None, 2, 4, 1, true)),
            Some(m_mode(WeaponDamageType::Impaling, Some(0.85), 1, 2, 0, false))
        ),
        geom: (trap: 0, disarm: 0, blk: 1, keep: false), mass: 1.35
    ),
    mw!(
        SpearLongThrust, "Tactical / Winged Spear (Thruster Polearm)", PolearmsAndStaves, Thruster,
        grip: (TwoHanded, false, true, false), reach: (4, 5), 9, 2, 1.25, 3,
        modes: (
            Some(m_mode(WeaponDamageType::Blunt, Some(0.80), 0, 1, 0, false)),
            Some(m_mode(WeaponDamageType::Impaling, None, 3, 3, 0, false))
        ),
        geom: (trap: 1, disarm: 0, blk: 2, keep: true), mass: 1.90
    ),
    mw!(
        NaginataPoleaxeHalberd, "Naginata / Poleaxe / Halberd (Chopper Polearm)", PolearmsAndStaves, Chopper,
        grip: (TwoHanded, false, true, false), reach: (4, 5), 11, 2, 1.45, 4,
        modes: (
            Some(m_mode(WeaponDamageType::Cutting, None, 2, 4, 1, true)),
            Some(m_mode(WeaponDamageType::Impaling, Some(0.95), 2, 3, 0, false))
        ),
        geom: (trap: 2, disarm: 1, blk: 2, keep: true), mass: 2.60
    ),
];

impl_static_catalog!(MeleeWeaponId => MeleeWeaponProfile : MELEE_WEAPON_CATALOG);

#[must_use]
pub const fn canonical_melee_weapon_catalog() -> &'static [MeleeWeaponProfile] {
    MeleeWeaponId::CATALOG
}

/// Computes the **Reach Advantage & Clinch Polarity Flip** external penalty $\Delta_{\text{ext}}$
/// (`docs/ttrpg/05-combat/melee_combat.md` §4).
pub fn compute_reach_and_clinch_delta_ext(
    attacker_reach: i32,
    defender_reach: i32,
    in_clinch: bool,
    attacker_tempo: i32,
    defender_tempo: i32,
    defender_has_keep_out_weapon: bool,
) -> i32 {
    if in_clinch {
        if attacker_reach >= 3 { 4 } else { 0 }
    } else if attacker_reach < defender_reach {
        let raw = 2 * (defender_reach - attacker_reach);
        let base_penalty = if defender_has_keep_out_weapon {
            raw.max(4)
        } else {
            raw
        };
        if attacker_tempo > defender_tempo {
            // Superior Tempo helps slip in by at most half the reach gap, never erasing a longer weapon to 0.
            let mitigation = (attacker_tempo - defender_tempo).min(base_penalty / 2);
            base_penalty - mitigation
        } else {
            base_penalty
        }
    } else {
        0
    }
}

/// Situational weapon, reach, root, and clinch parameters for [`resolve_contested_melee_exchange`]
/// (`docs/ttrpg/05-combat/melee_combat.md` §1, §2.2, §2.3).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MeleeExchangeContext {
    /// Passive weapon guard bonus added to the defender's `Control`.
    pub defender_guard_bonus: i32,
    /// Defender's Momentum & Mass Factor ($\text{MMF}_{\text{def}}$).
    pub defender_mmf: f64,
    pub attacker_reach: i32,
    pub defender_reach: i32,
    pub in_clinch: bool,
    pub defender_has_keep_out_weapon: bool,
    pub attacker_net_successes: i32,
    pub is_throw_or_sweep: bool,
    pub redirect_opponent_blitz_in_clinch: bool,
}

/// Outcome of a Contested Melee Exchange (`docs/ttrpg/05-combat/melee_combat.md` §1, §2.2, §2.3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeleeExchangeResolution {
    pub defender_effective_control: i32,
    /// Control Differential $\Delta_{\text{control}} = (C_{\text{def}} + \text{Guard}_{\text{def}}) - C_{\text{att}}$.
    pub delta_control: i32,
    /// External penalty $\Delta_{\text{ext}}$ imposed on the attacker by the defender's superior Control ($\max(0, \Delta_{\text{control}})$).
    pub control_delta_ext_on_attacker: i32,
    /// External penalty $\Delta_{\text{ext}}$ from Reach disadvantage or Clinch crowding.
    pub reach_clinch_delta_ext: i32,
    pub strike_lands: bool,
    /// Whether the defender **Seizes the Initiative** (`attacker_net_successes <= 0` and $C_{\text{def}} > C_{\text{att}}$, `§2.2`).
    pub defender_seizes_initiative: bool,
    pub initiative_seized_penalty: i32,
    pub leveraged_throw_force: f64,
    /// Defender's Effective Root ($F_{\text{def}} + \text{MMF}_{\text{def}}$).
    pub defender_effective_root: f64,
    pub kuzushi_throw_succeeded: bool,
    pub prone_recovery_ticks: i32,
}

/// Evaluates a Contested Melee Exchange (`docs/ttrpg/05-combat/melee_combat.md` §1, §2.2, §2.3).
pub fn resolve_contested_melee_exchange(
    attacker: Triad<i32>,
    defender: Triad<i32>,
    ctx: &MeleeExchangeContext,
) -> MeleeExchangeResolution {
    let defender_effective_control = (defender.control + ctx.defender_guard_bonus).max(0);
    let delta_control = defender_effective_control - attacker.control;
    let control_delta_ext_on_attacker = delta_control.max(0);
    let reach_clinch_delta_ext = compute_reach_and_clinch_delta_ext(
        ctx.attacker_reach,
        ctx.defender_reach,
        ctx.in_clinch,
        attacker.tempo,
        defender.tempo,
        ctx.defender_has_keep_out_weapon,
    );

    let strike_lands = ctx.attacker_net_successes > 0;
    let defender_seizes_initiative = !strike_lands && defender_effective_control > attacker.control;
    let initiative_seized_penalty = if defender_seizes_initiative {
        defender_effective_control - attacker.control
    } else {
        0
    };

    let redirected_momentum =
        if ctx.is_throw_or_sweep && ctx.in_clinch && ctx.redirect_opponent_blitz_in_clinch {
            defender.tempo.max(0) as f64
        } else {
            0.0
        };
    let leveraged_throw_force = attacker.force as f64
        + (attacker.control - defender_effective_control).max(0) as f64
        + redirected_momentum;
    let defender_effective_root = defender.force as f64 + ctx.defender_mmf;

    let kuzushi_throw_succeeded =
        ctx.is_throw_or_sweep && strike_lands && leveraged_throw_force >= defender_effective_root;
    let prone_recovery_ticks = if kuzushi_throw_succeeded { 6 } else { 0 };

    MeleeExchangeResolution {
        defender_effective_control,
        delta_control,
        control_delta_ext_on_attacker,
        reach_clinch_delta_ext,
        strike_lands,
        defender_seizes_initiative,
        initiative_seized_penalty,
        leveraged_throw_force,
        defender_effective_root,
        kuzushi_throw_succeeded,
        prone_recovery_ticks,
    }
}

/// Checks whether a counter-attacker's strike interrupts an opponent's telegraphed attack before impact
/// (`docs/ttrpg/05-combat/melee_combat.md` §1.2).
pub fn check_melee_interrupt_before_impact(
    telegraphed_land_tick: i32,
    counter_start_tick: i32,
    counter_effective_tc: i32,
    counter_inflicts_shock_or_knockback: bool,
) -> (bool, i32) {
    let counter_land_tick = counter_start_tick + counter_effective_tc;
    let interrupted =
        counter_land_tick < telegraphed_land_tick && counter_inflicts_shock_or_knockback;
    (interrupted, counter_land_tick)
}

// ============================================================================
// Multi-Opponent Pool Splitting, Flanking, Elevation & Object Targeting (§4.6)
// ============================================================================

/// Multi-opponent engagement geometry and verticality context
/// (`docs/ttrpg/05-combat/tactical_triad_and_pools.md` §4.6).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MultiOpponentThreatContext {
    /// Total simultaneous foes currently pressing or engaging the combatant (`1..`).
    pub simultaneous_opponents: usize,
    /// True if doorway, narrow stairwell, or wall behind the defender prevents surround vectors.
    pub in_chokepoint_or_wall_at_back: bool,
    /// True if an attack originates outside the defender's forward visual arc (`> 90 deg` flank or rear).
    pub flanked_rear_or_blindside: bool,
    /// Vertical height differential (`actor_elevation_m - target_elevation_m`; positive = high ground).
    pub elevation_diff_m: f64,
}

/// Output of validating split Triad allocations across multiple simultaneous threats or attacks
/// (`docs/ttrpg/05-combat/tactical_triad_and_pools.md` §4.6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultiOpponentPoolEvaluation {
    /// Cognitive attention tax deducted from `P_eff` (`-2` per foe past the first, cap `-6`, `-2` in chokepoint).
    pub attention_tax_pool_penalty: i32,
    /// Remaining Tactical Pool available to split across separate foe actions/defenses.
    pub available_split_pool: i32,
    /// Subtractive penalty to `Control Cap` against blindside/flanking attacks (`4` when flanked, else `0`).
    pub flank_control_cap_penalty: i32,
    /// Defense penalty ($\Delta_{\text{ext}}$) against a flanking/rear strike (`4` when flanked, else `0`).
    pub flank_defender_delta_ext: i32,
    /// Aim / defense shift from elevation (`-2` high ground bonus, `+2` low ground penalty, `0` level).
    pub elevation_delta_ext_mod: i32,
    /// Extra melee Reach tier granted when attacking downward from `>= 1.5 m` elevation (`+1`).
    pub elevation_melee_reach_bonus: i32,
    pub total_allocated: i32,
    pub allocation_valid: bool,
    pub violations: Vec<String>,
}

impl satya_engine_core::primitives::ConditionSource for MultiOpponentPoolEvaluation {
    fn to_condition_impact(&self) -> ConditionImpact {
        ConditionImpact {
            delta_ext: self.flank_defender_delta_ext + self.elevation_delta_ext_mod,
            triad_cap_penalty: Triad::new(0, self.flank_control_cap_penalty, 0),
            ..ConditionImpact::ZERO
        }
    }
}

/// Evaluate Multi-Opponent Pool Splitting, Flanking penalties, and Elevation advantages
/// (`docs/ttrpg/05-combat/tactical_triad_and_pools.md` §4.6).
#[must_use]
pub fn evaluate_multi_opponent_pool_split(
    env: &TacticalPoolEnvelope,
    ctx: &MultiOpponentThreatContext,
    split_allocations: &[Triad<i32>],
) -> MultiOpponentPoolEvaluation {
    let raw_tax = ((ctx.simultaneous_opponents.saturating_sub(1) as i32) * 2).min(6);
    let attention_tax_pool_penalty = if ctx.in_chokepoint_or_wall_at_back {
        (raw_tax - 2).max(0)
    } else {
        raw_tax
    };
    let available_split_pool = (env.p_eff - attention_tax_pool_penalty).max(0);
    let flank_control_cap_penalty = if ctx.flanked_rear_or_blindside { 4 } else { 0 };
    let flank_defender_delta_ext = flank_control_cap_penalty;
    let effective_control_cap = (env.caps.control - flank_control_cap_penalty).max(0);

    let (elevation_delta_ext_mod, elevation_melee_reach_bonus) = if ctx.elevation_diff_m >= 1.5 {
        (-2, 1)
    } else if ctx.elevation_diff_m <= -1.5 {
        (2, 0)
    } else {
        (0, 0)
    };

    let mut total_allocated = 0;
    let mut violations = Vec::new();
    for (idx, alloc) in split_allocations.iter().enumerate() {
        if alloc.has_negative() {
            violations.push(format!("Split #{idx} contains a negative axis value."));
        }
        if alloc.tempo > env.caps.tempo {
            violations.push(format!(
                "Split #{idx} Tempo {} exceeds Tempo Cap {}.",
                alloc.tempo, env.caps.tempo
            ));
        }
        if alloc.control > effective_control_cap {
            violations.push(format!(
                "Split #{idx} Control {} exceeds flanked Control Cap {}.",
                alloc.control, effective_control_cap
            ));
        }
        if alloc.force > env.caps.force {
            violations.push(format!(
                "Split #{idx} Force {} exceeds Force Cap {}.",
                alloc.force, env.caps.force
            ));
        }
        total_allocated += alloc.sum();
    }
    if total_allocated > available_split_pool {
        violations.push(format!(
            "Total split allocation {total_allocated} exceeds available post-tax pool {available_split_pool}."
        ));
    }

    MultiOpponentPoolEvaluation {
        attention_tax_pool_penalty,
        available_split_pool,
        flank_control_cap_penalty,
        flank_defender_delta_ext,
        elevation_delta_ext_mod,
        elevation_melee_reach_bonus,
        total_allocated,
        allocation_valid: violations.is_empty(),
        violations,
    }
}

/// Physical size and Structural Integrity (`SI`) category of an inanimate object target
/// (`docs/ttrpg/05-combat/tactical_triad_and_pools.md` §4.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ObjectTargetClass {
    /// Padlock shackle, CCTV lens, optic housing, handgun slide (`+4` $\Delta_{\text{ext}}$, `SI 2`).
    SmallPrecisionTarget,
    /// Deadbolt strike plate, door hinge, drone rotor, vehicle tire (`+2` $\Delta_{\text{ext}}$, `SI 4`).
    MediumComponentTarget,
    /// Timber door slab, interior bulkhead, car door panel (`+0` $\Delta_{\text{ext}}$, `SI 8`).
    LargeStructuralTarget,
    /// Concrete pillar, safe hinge, vault frame, engine block (`-2` $\Delta_{\text{ext}}$, `SI 14`).
    HeavyFortifiedBarrier,
}

impl ObjectTargetClass {
    /// Angular aim penalty/bonus ($\Delta_{\text{ext}}$) based on target physical size.
    #[must_use]
    pub const fn size_delta_ext(self) -> i32 {
        match self {
            Self::SmallPrecisionTarget => 4,
            Self::MediumComponentTarget => 2,
            Self::LargeStructuralTarget => 0,
            Self::HeavyFortifiedBarrier => -2,
        }
    }

    /// Default Structural Integrity (`SI`) threshold before destruction, snapping, or breach.
    #[must_use]
    pub const fn structural_integrity(self) -> i32 {
        match self {
            Self::SmallPrecisionTarget => 2,
            Self::MediumComponentTarget => 4,
            Self::LargeStructuralTarget => 8,
            Self::HeavyFortifiedBarrier => 14,
        }
    }
}

/// Terminal outcome of shooting, striking, or prying an inanimate object or barrier
/// (`docs/ttrpg/05-combat/tactical_triad_and_pools.md` §4.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectDamageEvaluation {
    pub target_class: ObjectTargetClass,
    pub material: MaterialClass,
    pub size_delta_ext: i32,
    pub barrier_pr: i32,
    pub effective_pen: i32,
    pub effective_impact: i32,
    pub structural_damage: i32,
    pub remaining_integrity: i32,
    pub destroyed_or_breached: bool,
    pub deflected_or_bounced: bool,
}

/// Evaluate shooting or striking an object, lock, sensor, or door using `MaterialClass`
/// `barrier_pr` and [`ObjectTargetClass`] `Structural Integrity`
/// (`docs/ttrpg/05-combat/tactical_triad_and_pools.md` §4.6).
#[must_use]
pub fn evaluate_object_targeting(
    target_class: ObjectTargetClass,
    material: MaterialClass,
    base_pen: i32,
    raw_impact: i32,
    net_successes: i32,
    current_integrity_override: Option<i32>,
) -> ObjectDamageEvaluation {
    let barrier_pr = material_ballistic_profile(material).barrier_pr;
    let bonus = net_successes.max(0).div_euclid(2);
    let effective_pen = base_pen + bonus;
    let effective_impact = raw_impact + bonus;

    let structural_damage = if effective_pen > barrier_pr {
        (effective_impact - barrier_pr).max(1)
    } else if effective_impact >= barrier_pr + 4 {
        (effective_impact - barrier_pr - 2).max(1)
    } else {
        0
    };

    let start_si = current_integrity_override
        .unwrap_or_else(|| target_class.structural_integrity())
        .max(0);
    let remaining_integrity = (start_si - structural_damage).max(0);

    ObjectDamageEvaluation {
        target_class,
        material,
        size_delta_ext: target_class.size_delta_ext(),
        barrier_pr,
        effective_pen,
        effective_impact,
        structural_damage,
        remaining_integrity,
        destroyed_or_breached: remaining_integrity == 0,
        deflected_or_bounced: structural_damage == 0,
    }
}
