//! Combat Tactical Pool (`Tempo + Control + Force`), action economy, armor/ballistics, health/bleed, encumbrance & martial styles.

use satya_py_bridge::{
    PyEnum, PyJsonDict, PyJsonInput, from_py_object, merge_object_defaults, parse_coded_enum,
    parse_flexible_character_record, py_to_json_value, to_py_err, to_py_object, unwrap_py_enum_or,
};
use pyo3::prelude::*;
use satya_engine::{MoraleState, TacticalPoolEnvelope, TacticalPoolParams, TacticalTriadEvaluation};

/// Computed Combat Tactical Pool ("Fill") and Characteristic Aspect Ceilings ("Envelope").
#[pyclass(name = "TacticalPoolEnvelope")]
#[derive(Debug, Clone)]
pub struct PyTacticalPoolEnvelope {
    /// Cognitive Decision Score ("Quick Thinking"): $D_{\text{cog}} = \lfloor(\max(\text{ANA}, \text{CRE}) + \text{FOC}) / 2\rfloor$.
    #[pyo3(get)]
    pub d_cog: i32,
    /// 4-Pillar OODA Initiative rating: $\lfloor(\text{ITU} + \text{INS} + D_{\text{cog}} + \text{SPD}) / 4\rfloor$.
    #[pyo3(get)]
    pub ooda_init: i32,
    /// Combat Readiness controller: $C_{\text{combat}} = \lfloor(C_{\text{skill}} + \text{OODA}) / 2\rfloor$.
    #[pyo3(get)]
    pub combat_readiness_c: i32,
    /// Base Tactical Pool before fatigue, shock, or morale: $P_{\text{base}} = C_{\text{combat}} + 3N$.
    #[pyo3(get)]
    pub p_base: i32,
    /// Effective Tactical Pool available to allocate: $P_{\text{eff}}$.
    #[pyo3(get)]
    pub p_eff: i32,
    /// Neutral per-aspect baseline: $B = \lfloor P_{\text{base}} / 3 \rfloor$.
    #[pyo3(get)]
    pub neutral_baseline_b: i32,
    /// Maximum points allocatable to **Tempo ($T_{\max}$)**.
    #[pyo3(get)]
    pub tempo_cap: i32,
    /// Maximum points allocatable to **Control ($C_{\max}$)**.
    #[pyo3(get)]
    pub control_cap: i32,
    /// Maximum points allocatable to **Force ($F_{\max}$)**.
    #[pyo3(get)]
    pub force_cap: i32,
    /// Mastery technique overflow bonus ($\lfloor(N - 3)/2\rfloor$ for $N \ge 5$).
    #[pyo3(get)]
    pub mastery_overflow: i32,
    /// Derived kinetic Power: $\text{POW} = (\text{FOR} \times \text{SPD}) / 10.0$.
    #[pyo3(get)]
    pub power_pow: f64,
    /// Derived Momentum & Mass Factor: $\text{MMF} = (\text{MAS} / 70.0) \times \text{SPD}$.
    #[pyo3(get)]
    pub momentum_mass_factor_mmf: f64,
    /// Derived Fatigue Threshold: $\text{FT} = \text{FIT} + \lfloor\text{DIS} / 2\rfloor$.
    #[pyo3(get)]
    pub fatigue_threshold_ft: i32,
    /// Action Time Factor multiplier: $1.0 + 0.10\cdot\text{Fatigue} + 0.25\cdot\text{Shock}$.
    #[pyo3(get)]
    pub action_time_factor: f64,
    /// Active psychological Morale Condition name.
    #[pyo3(get)]
    pub morale_state: String,
    /// Minimum Force allocation required by Morale/Rage.
    #[pyo3(get)]
    pub min_force_required: i32,
    /// Maximum Control allocation permitted by Morale/Rage + Ceiling.
    #[pyo3(get)]
    pub max_control_allowed: i32,
    /// Maximum Force allocation permitted by Morale/Rage + Ceiling.
    #[pyo3(get)]
    pub max_force_allowed: i32,
    /// Whether `Force` is constrained to not exceed `Control` ($F \le C$).
    #[pyo3(get)]
    pub force_must_not_exceed_control: bool,
    /// Stature reach edge from `HGT` (`trunc((hgt_m - 1.75) / 0.15)`).
    #[pyo3(get)]
    pub height_reach_edge: i32,
    /// Baseline unarmed `Punch` Effective Reach Index (`2 + height_reach_edge + kin_reach_edge`).
    #[pyo3(get)]
    pub unarmed_reach_index: i32,
    inner: TacticalPoolEnvelope,
}

impl From<TacticalPoolEnvelope> for PyTacticalPoolEnvelope {
    fn from(e: TacticalPoolEnvelope) -> Self {
        Self {
            d_cog: e.d_cog,
            ooda_init: e.ooda_init,
            combat_readiness_c: e.combat_readiness_c,
            p_base: e.p_base,
            p_eff: e.p_eff,
            neutral_baseline_b: e.neutral_baseline_b,
            tempo_cap: e.tempo_cap,
            control_cap: e.control_cap,
            force_cap: e.force_cap,
            mastery_overflow: e.mastery_overflow,
            power_pow: e.power_pow,
            momentum_mass_factor_mmf: e.momentum_mass_factor_mmf,
            fatigue_threshold_ft: e.fatigue_threshold_ft,
            action_time_factor: e.action_time_factor,
            morale_state: e.morale_state.as_str().to_string(),
            min_force_required: e.min_force_required,
            max_control_allowed: e.max_control_allowed,
            max_force_allowed: e.max_force_allowed,
            force_must_not_exceed_control: e.force_must_not_exceed_control,
            height_reach_edge: e.height_reach_edge,
            unarmed_reach_index: e.unarmed_reach_index,
            inner: e,
        }
    }
}

#[pymethods]
impl PyTacticalPoolEnvelope {
    /// Evaluates a `(tempo, control, force)` allocation against this envelope.
    pub fn evaluate_triad(
        &self,
        base_weapon_tc: i32,
        tempo: i32,
        control: i32,
        force: i32,
    ) -> PyTacticalTriadEvaluation {
        PyTacticalTriadEvaluation::from(satya_engine::evaluate_tactical_triad(
            &self.inner,
            base_weapon_tc,
            satya_engine::Triad::new(tempo, control, force),
        ))
    }

    /// Serializes the canonical Rust [`TacticalPoolEnvelope`] directly to a Python `dict`.
    pub fn to_dict(&self, py: Python<'_>) -> PyResult<PyJsonDict> {
        to_py_object(py, &self.inner)
    }
}

/// Evaluation of a specific `Tempo + Control + Force` Tactical Triad allocation.
#[pyclass(name = "TacticalTriadEvaluation", get_all)]
#[derive(Debug, Clone)]
pub struct PyTacticalTriadEvaluation {
    /// Points allocated to **Tempo (`T`)**.
    pub tempo: i32,
    /// Points allocated to **Control (`C`)**.
    pub control: i32,
    /// Points allocated to **Force (`F`)**.
    pub force: i32,
    /// Whether the allocation satisfies all Pool, Ceiling, and Morale/Rage constraints.
    pub valid: bool,
    /// Human-readable descriptions of any violated constraints.
    pub violations: Vec<String>,
    /// Effective Count-Up Action Tick Cost (`TC`).
    pub effective_tc: i32,
    /// Scaled melee Strike Impact ($\text{POW} \times (F / B)$).
    pub strike_impact: f64,
    /// Effective Rooted stability against throws, sweeps, and knockback ($F + \text{MMF}$).
    pub effective_root: f64,
    /// Exertion marks accumulated by this action (`0`, `1`, or `2`).
    pub exertion_marks_gained: i32,
    /// Canonical Tactical Archetype classification.
    pub archetype_label: String,
}

impl From<TacticalTriadEvaluation> for PyTacticalTriadEvaluation {
    fn from(e: TacticalTriadEvaluation) -> Self {
        Self {
            tempo: e.tempo,
            control: e.control,
            force: e.force,
            valid: e.valid,
            violations: e.violations,
            effective_tc: e.effective_tc,
            strike_impact: e.strike_impact,
            effective_root: e.effective_root,
            exertion_marks_gained: e.exertion_marks_gained,
            archetype_label: e.archetype_label,
        }
    }
}

/// Validates and scores a `(Tempo, Control, Force)` allocation against a dict-encoded [`TacticalPoolEnvelope`].
#[pyfunction]
pub fn evaluate_tactical_triad_from_dict(
    py: Python<'_>,
    envelope: PyJsonInput<'_>,
    base_weapon_tc: i32,
    tempo: i32,
    control: i32,
    force: i32,
) -> PyResult<PyJsonDict> {
    let mut env: TacticalPoolEnvelope = from_py_object(&envelope, "tactical_pool_envelope")?;
    env.caps = satya_engine::Triad::new(env.tempo_cap, env.control_cap, env.force_cap);
    let eval = satya_engine::evaluate_tactical_triad(
        &env,
        base_weapon_tc,
        satya_engine::Triad::new(tempo, control, force),
    );
    to_py_object(py, &eval)
}

/// Computes the Combat Tactical Pool ("Envelope & Fill" — Tempo, Control, Force) for a character.
#[pyfunction]
#[pyo3(signature = (
    spd=10,
    for_stat=10,
    dex=10,
    kin=10,
    sig=10,
    ins=10,
    itu=10,
    dis=10,
    fit=10,
    mass_kg=70.0,
    skill_c=10,
    skill_n=3,
    is_ranged=false,
    fatigue_level=0,
    wound_shock_index=0,
    leg_wound_penalty=0,
    arm_head_wound_penalty=0,
    torso_shoulder_wound_penalty=0,
    morale_state=None,
    ana=10,
    cre=10,
    foc=10,
    hgt_m=1.75
))]
#[allow(clippy::too_many_arguments)]
pub fn compute_tactical_pool(
    spd: i32,
    for_stat: i32,
    dex: i32,
    kin: i32,
    sig: i32,
    ins: i32,
    itu: i32,
    dis: i32,
    fit: i32,
    mass_kg: f64,
    skill_c: i32,
    skill_n: usize,
    is_ranged: bool,
    fatigue_level: i32,
    wound_shock_index: i32,
    leg_wound_penalty: i32,
    arm_head_wound_penalty: i32,
    torso_shoulder_wound_penalty: i32,
    morale_state: Option<PyEnum<MoraleState>>,
    ana: i32,
    cre: i32,
    foc: i32,
    hgt_m: f64,
) -> PyResult<PyTacticalPoolEnvelope> {
    let ms = unwrap_py_enum_or(morale_state, MoraleState::Steady);
    let params = TacticalPoolParams {
        chars: satya_engine::CharacterCharacteristics {
            spd,
            for_stat,
            dex,
            kin,
            sig,
            ins,
            itu,
            ana,
            cre,
            foc,
            dis,
            fit,
            mas_kg: mass_kg,
            hgt_m,
            ..Default::default()
        },
        skill_c,
        skill_n,
        is_ranged,
        fatigue_level,
        wound_shock_index,
        wound_cap_penalties: satya_engine::Triad::new(
            leg_wound_penalty,
            arm_head_wound_penalty,
            torso_shoulder_wound_penalty,
        ),
        condition: satya_engine::ConditionImpact::ZERO,
        morale_state: ms,
    };
    Ok(PyTacticalPoolEnvelope::from(
        satya_engine::compute_tactical_pool(&params),
    ))
}

#[derive(serde::Serialize)]
struct WithBackend<T: serde::Serialize> {
    #[serde(flatten)]
    inner: T,
    backend: &'static str,
}

#[pyfunction]
#[pyo3(signature = (
    control_c,
    skill_level,
    delta_int=0,
    delta_ext=0,
    num_successes=2,
    weapon_reach=2,
    opponent_reach=2
))]
#[allow(clippy::too_many_arguments)]
pub fn compute_tactical_pool_envelope(
    py: Python<'_>,
    control_c: i32,
    skill_level: i32,
    delta_int: i32,
    delta_ext: i32,
    num_successes: i32,
    weapon_reach: i32,
    opponent_reach: i32,
) -> PyResult<PyJsonDict> {
    let res = satya_engine::compute_tactical_pool_envelope(
        control_c,
        skill_level,
        delta_int,
        delta_ext,
        num_successes,
        weapon_reach,
        opponent_reach,
    );
    to_py_object(
        py,
        &WithBackend {
            inner: res,
            backend: "satya_py (Rust PyO3)",
        },
    )
}

/// Evaluates a Close-Quarters Tactical Triad (`Tempo`, `Control`, `Force`) contested exchange.
#[pyfunction]
#[pyo3(signature = (
    attacker_tempo,
    attacker_control,
    attacker_force,
    defender_tempo,
    defender_control,
    defender_force,
    attacker_root=12,
    defender_guard=4,
    armor_dr=3
))]
#[allow(clippy::too_many_arguments)]
pub fn evaluate_tactical_triad_contest(
    py: Python<'_>,
    attacker_tempo: i32,
    attacker_control: i32,
    attacker_force: i32,
    defender_tempo: i32,
    defender_control: i32,
    defender_force: i32,
    attacker_root: i32,
    defender_guard: i32,
    armor_dr: i32,
) -> PyResult<PyJsonDict> {
    let res = satya_engine::evaluate_tactical_triad_contest(
        satya_engine::Triad::new(attacker_tempo, attacker_control, attacker_force),
        satya_engine::Triad::new(defender_tempo, defender_control, defender_force),
        attacker_root,
        defender_guard,
        armor_dr,
    );
    to_py_object(
        py,
        &WithBackend {
            inner: res,
            backend: "satya_py (Rust PyO3)",
        },
    )
}

/// Evaluates a two-component ($\text{TC}_{\text{decide}} + \text{TC}_{\text{act}}$) action cost per `action_economy_and_ooda.md` (§2.3, §5.1–§5.3).
#[pyfunction]
#[pyo3(signature = (base_tc_decide, base_tc_act, d_cog, skill_level_n=1, apply_cognitive_offset=true, tempo_allocated=0, weapon_balance_b=0, min_total_tc_floor=2, fatigue_level=0, wound_shock_index=0.0, encumbrance_tier=0, status_time_penalty=0.0, is_concussed_or_dazed=false, morale_state=None, effective_cuf_n=None, is_unoriented_crisis=false))]
#[allow(clippy::too_many_arguments)]
pub fn evaluate_two_component_action_cost(
    py: Python<'_>,
    base_tc_decide: i32,
    base_tc_act: i32,
    d_cog: i32,
    skill_level_n: usize,
    apply_cognitive_offset: bool,
    tempo_allocated: i32,
    weapon_balance_b: i32,
    min_total_tc_floor: i32,
    fatigue_level: i32,
    wound_shock_index: f64,
    encumbrance_tier: u8,
    status_time_penalty: f64,
    is_concussed_or_dazed: bool,
    morale_state: Option<PyEnum<MoraleState>>,
    effective_cuf_n: Option<usize>,
    is_unoriented_crisis: bool,
) -> PyResult<PyJsonDict> {
    let tf = satya_engine::ActionTimeFactorParams {
        fatigue_level,
        wound_shock_index,
        encumbrance_tier: satya_engine::EncumbranceTier::from_load_tier_0_to_4(encumbrance_tier),
        status_time_penalty,
        is_concussed_or_dazed,
        morale_state: unwrap_py_enum_or(morale_state, MoraleState::Steady),
    };
    let res = satya_engine::evaluate_combat_action_cost(satya_engine::CombatActionCostInput {
        base_tc_decide,
        base_tc_act,
        d_cog,
        skill_level_n,
        apply_cognitive_offset,
        tempo_allocated,
        weapon_balance_b,
        min_total_tc_floor,
        time_factor_params: &tf,
        effective_cuf_n,
        is_unoriented_crisis,
    });
    to_py_object(py, &res)
}

/// Computes Starting Tick on the continuous timeline, including Surprise / Ambush Orientation Freeze (`action_economy_and_ooda.md` §3.1).
#[pyfunction]
#[pyo3(signature = (ooda, awareness_margin=0, base_surprise_penalty_ticks=0, d_cog=10, dis=10, domain_skill_n=0, effective_cuf_n=None, morale_state=None, is_live_crisis_shock=false))]
#[allow(clippy::too_many_arguments)]
pub fn compute_starting_tick(
    ooda: i32,
    awareness_margin: i32,
    base_surprise_penalty_ticks: i32,
    d_cog: i32,
    dis: i32,
    domain_skill_n: usize,
    effective_cuf_n: Option<usize>,
    morale_state: Option<PyEnum<MoraleState>>,
    is_live_crisis_shock: bool,
) -> i32 {
    satya_engine::compute_starting_tick_with_context(&satya_engine::StartingTickContext {
        ooda,
        awareness_margin,
        base_surprise_penalty_ticks,
        d_cog,
        dis,
        domain_skill_n,
        effective_cuf_n,
        morale_state: unwrap_py_enum_or(morale_state, MoraleState::Steady),
        is_live_crisis_shock,
    })
    .starting_tick
}

/// Computes the OODA Reset / Action Pivot Penalty in ticks (`action_economy_and_ooda.md` §5.5).
#[pyfunction]
#[pyo3(signature = (d_cog, itu, domain_skill_n=0, effective_cuf_n=None, morale_state=None, is_unoriented_crisis=false))]
pub fn compute_ooda_reset_pivot_ticks(
    d_cog: i32,
    itu: i32,
    domain_skill_n: usize,
    effective_cuf_n: Option<usize>,
    morale_state: Option<PyEnum<MoraleState>>,
    is_unoriented_crisis: bool,
) -> i32 {
    satya_engine::compute_ooda_reset_pivot_with_context(
        d_cog,
        itu,
        domain_skill_n,
        effective_cuf_n,
        unwrap_py_enum_or(morale_state, MoraleState::Steady),
        is_unoriented_crisis,
    )
}

/// Evaluates Ranged Recoil Bracing ($F \ge R$) and Suppressive Fire Morale Shock ($\Delta_{\text{morale}} = \lfloor F / 2 \rfloor$, `ranged_combat_and_armor.md` §1.2–§1.3).
#[pyfunction]
pub fn evaluate_ranged_recoil_and_suppression(
    py: Python<'_>,
    allocated_tempo: i32,
    allocated_control: i32,
    allocated_force: i32,
    weapon_recoil_r: i32,
    is_bounding_on_move: bool,
    is_suppressive_or_full_auto: bool,
) -> PyResult<PyJsonDict> {
    let _ = (allocated_tempo, allocated_control);
    let res = satya_engine::evaluate_ranged_recoil_and_suppression(
        allocated_force,
        weapon_recoil_r,
        is_bounding_on_move,
        is_suppressive_or_full_auto,
    );
    to_py_object(py, &res)
}

#[derive(serde::Serialize)]
struct ArmorImpactDict<'a> {
    armor_name: &'a str,
    #[serde(flatten)]
    outcome: satya_engine::ArmorImpactOutcome,
}

/// Resolves Armor Penetration (`PR`) vs. Behind-Armor Blunt Trauma (`BABT`) against one of the 6 canonical armor profiles (`ranged_combat_and_armor.md` §2.1–§2.2).
#[pyfunction]
pub fn resolve_canonical_armor_impact(
    py: Python<'_>,
    armor_index: usize,
    damage_type: PyEnum<satya_engine::WeaponDamageType>,
    raw_impact: i32,
    base_pen: i32,
    net_successes: i32,
    hits_visor_weak_spot: bool,
) -> PyResult<PyJsonDict> {
    let catalog = satya_engine::canonical_armor_catalog();
    let armor = catalog.get(armor_index).ok_or_else(|| {
        to_py_err(format!(
            "armor_index {armor_index} out of range (0..{})",
            catalog.len()
        ))
    })?;
    let out = satya_engine::resolve_armor_impact(
        armor,
        damage_type.0,
        raw_impact,
        base_pen,
        net_successes,
        hits_visor_weak_spot,
    );
    to_py_object(
        py,
        &ArmorImpactDict {
            armor_name: armor.name,
            outcome: out,
        },
    )
}

#[derive(serde::Serialize)]
struct HitLocationDict<'a> {
    #[serde(flatten)]
    spec: &'a satya_engine::HitLocationSpec,
    broad_called_shot_delta_ext: i32,
}

/// Resolves a `1d20` Anatomical Hit Location roll and Called Shot $\Delta_{\text{ext}}$ (`health_and_trauma.md` §1).
#[pyfunction]
#[pyo3(signature = (d20_roll, attacker_control=10, defender_control=10))]
pub fn resolve_hit_location_d20(
    py: Python<'_>,
    d20_roll: i32,
    attacker_control: i32,
    defender_control: i32,
) -> PyResult<PyJsonDict> {
    let spec = satya_engine::resolve_hit_location_d20(d20_roll);
    let broad_called_shot_delta_ext = satya_engine::compute_called_shot_delta_ext(
        satya_engine::CalledShotZoneTier::BroadZone,
        attacker_control,
        defender_control,
    );
    to_py_object(
        py,
        &HitLocationDict {
            spec: &spec,
            broad_called_shot_delta_ext,
        },
    )
}

#[derive(serde::Serialize)]
struct HealthFatigueAndBleedDict {
    fatigue_condition: &'static str,
    fatigue_delta_int: i32,
    fatigue_pool_drain: i32,
    fatigue_time_factor: f64,
    spd_and_for_cap_penalty: i32,
    can_sprint: bool,
    breath_holding_capacity_ticks: i32,
    resulting_fatigue_level: i32,
    is_unconscious: bool,
    remaining_blood_units: f64,
    hypovolemic_shock_added: i32,
}

/// Evaluates Fatigue Level (`0–5`), Breath-Holding, Asphyxiation, and Bloodloss Hypovolemic Shock (`health_and_trauma.md` §2–§3).
#[pyfunction]
#[pyo3(signature = (fatigue_level=0, fit=10, took_full_breath=true, is_vigorous_activity=false, asphyxia_ticks=0, is_vascular_blood_choke=false, blood_units_lost=0.0))]
#[allow(clippy::too_many_arguments)]
pub fn evaluate_health_fatigue_and_bleed(
    py: Python<'_>,
    fatigue_level: i32,
    fit: i32,
    took_full_breath: bool,
    is_vigorous_activity: bool,
    asphyxia_ticks: i32,
    is_vascular_blood_choke: bool,
    blood_units_lost: f64,
) -> PyResult<PyJsonDict> {
    let fat = satya_engine::evaluate_fatigue_level(fatigue_level);
    let asph = satya_engine::evaluate_breath_holding_and_asphyxiation(
        fit,
        fatigue_level,
        took_full_breath,
        is_vigorous_activity,
        asphyxia_ticks,
        is_vascular_blood_choke,
    );
    let bleed = satya_engine::evaluate_blood_loss_progression(blood_units_lost, &[], 0);
    to_py_object(
        py,
        &HealthFatigueAndBleedDict {
            fatigue_condition: fat.condition_name,
            fatigue_delta_int: fat.delta_int,
            fatigue_pool_drain: fat.tactical_pool_drain,
            fatigue_time_factor: fat.action_time_factor,
            spd_and_for_cap_penalty: fat.spd_and_for_cap_penalty,
            can_sprint: fat.can_sprint,
            breath_holding_capacity_ticks: asph.breath_holding_capacity_ticks,
            resulting_fatigue_level: asph.resulting_fatigue_level,
            is_unconscious: fat.is_unconscious
                || asph.is_unconscious
                || bleed.immediate_unconsciousness_and_coma,
            remaining_blood_units: bleed.remaining_blood_units,
            hypovolemic_shock_added: bleed.added_wound_shock_index,
        },
    )
}

#[derive(serde::Serialize)]
struct MovementAndEncumbranceDict {
    #[serde(flatten)]
    sprint: satya_engine::SprintVelocityMetrics,
    #[serde(flatten)]
    enc: satya_engine::EncumbranceEvaluation,
    encumbrance_tier_0_to_4: u8,
}

/// Evaluates Sprint Velocity ($V_{\text{sprint}}$) and Load-Bearing Encumbrance (`Tiers 0–4`, `movement_encumbrance_and_vehicles.md` §1–§2).
#[pyfunction]
#[pyo3(signature = (spd_eff=10, hgt_m=1.75, mas_kg=70.0, for_stat=10, carried_mass_kg=12.0, exo_offset_kg=0.0))]
pub fn evaluate_movement_and_encumbrance(
    py: Python<'_>,
    spd_eff: i32,
    hgt_m: f64,
    mas_kg: f64,
    for_stat: i32,
    carried_mass_kg: f64,
    exo_offset_kg: f64,
) -> PyResult<PyJsonDict> {
    let sprint = satya_engine::compute_stride_and_sprint_velocity(spd_eff, hgt_m);
    let enc = satya_engine::evaluate_encumbrance_load(
        mas_kg,
        for_stat,
        &[satya_engine::CarriedLoadItem {
            mass_kg: carried_mass_kg,
            carry_method: satya_engine::CarryErgonomicMethod::BalancedWebbingOrRucksack,
        }],
        exo_offset_kg,
    );
    let encumbrance_tier_0_to_4 = enc.tier.tier_number();
    to_py_object(
        py,
        &MovementAndEncumbranceDict {
            sprint,
            enc,
            encumbrance_tier_0_to_4,
        },
    )
}

#[derive(serde::Serialize)]
struct CombatTechniqueCatalogEntry<'a> {
    #[serde(flatten)]
    spec: &'a satya_engine::CombatTechniqueSpec,
    category_label: &'static str,
}

/// Lists the canonical 30-move Combat Technique catalog (`combat_techniques.rs`), optionally filtered
/// by `domain` (`"unarmed_martial_arts"`, `"armed_melee"`, `"ranged"`) and/or `category`
/// (`"control"`, `"strike"`, `"intercept"`, `"maneuver"`, `"ranged_shot"`, `"ranged_maneuver"`).
#[pyfunction]
#[pyo3(signature = (domain=None, category=None))]
pub fn list_combat_techniques(
    py: Python<'_>,
    domain: Option<&str>,
    category: Option<&str>,
) -> PyResult<Vec<PyJsonDict>> {
    let domain_filter = domain
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|raw| parse_coded_enum::<satya_engine::CombatDomain>(raw, "combat domain"))
        .transpose()?;
    let category_filter = category
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|raw| {
            parse_coded_enum::<satya_engine::CombatMoveCategory>(raw, "combat move category")
        })
        .transpose()?;

    let mut out = Vec::new();
    for spec in satya_engine::canonical_combat_technique_catalog() {
        if let Some(dom) = domain_filter
            && !satya_engine::is_technique_allowed_in_domain(spec.id, dom)
        {
            continue;
        }
        if let Some(cat) = category_filter
            && spec.category != cat
        {
            continue;
        }
        out.push(to_py_object(
            py,
            &CombatTechniqueCatalogEntry {
                spec,
                category_label: spec.category.label(),
            },
        )?);
    }
    Ok(out)
}

#[derive(serde::Serialize)]
struct TechniqueTriadEvalDict {
    technique_id: &'static str,
    technique_name: &'static str,
    #[serde(flatten)]
    res: satya_engine::TechniqueTriadResolution,
}

/// Evaluates a canonical Combat Technique combined with a concrete `Tempo + Control + Force` (`TCF`)
/// Triad allocation, demonstrating the orthogonality between **What You Do** (Technique) and
/// **How You Execute It** (`TCF` Triad).
#[pyfunction]
#[pyo3(signature = (
    technique_id,
    tempo,
    control,
    force,
    domain=None,
    skill_level_n=3,
    armed_weapon_base_tc=0,
    armed_weapon_pow_mult=1.0,
    weapon_guard_bonus=0,
    weapon_block_force_bonus=0,
    weapon_recoil_r=0,
    weapon_acc=0,
    weapon_is_braced=false,
    fatigue_level=0,
    wound_shock_index=0.0,
    encumbrance_tier=0,
    skill_c=10,
    spd=10,
    for_stat=10,
    dex=10,
    kin=10,
    ins=10,
    foc=10,
    mas_kg=70.0,
    morale_state=None,
    hgt_m=1.75,
    posture=None,
    opening_tier=None,
    martial_style=None
))]
#[allow(clippy::too_many_arguments)]
pub fn evaluate_combat_technique_triad(
    py: Python<'_>,
    technique_id: PyEnum<satya_engine::CombatTechniqueId>,
    tempo: i32,
    control: i32,
    force: i32,
    domain: Option<PyEnum<satya_engine::CombatDomain>>,
    skill_level_n: usize,
    armed_weapon_base_tc: i32,
    armed_weapon_pow_mult: f64,
    weapon_guard_bonus: i32,
    weapon_block_force_bonus: i32,
    weapon_recoil_r: i32,
    weapon_acc: i32,
    weapon_is_braced: bool,
    fatigue_level: i32,
    wound_shock_index: f64,
    encumbrance_tier: u8,
    skill_c: i32,
    spd: i32,
    for_stat: i32,
    dex: i32,
    kin: i32,
    ins: i32,
    foc: i32,
    mas_kg: f64,
    morale_state: Option<PyEnum<MoraleState>>,
    hgt_m: f64,
    posture: Option<PyEnum<satya_engine::CombatPostureMode>>,
    opening_tier: Option<PyEnum<satya_engine::OpeningTier>>,
    martial_style: Option<PyEnum<satya_engine::MartialStyleId>>,
) -> PyResult<PyJsonDict> {
    let tech_id = technique_id.0;
    let dom = unwrap_py_enum_or(domain, satya_engine::CombatDomain::UnarmedMartialArts);
    let chars = satya_engine::CharacterCharacteristics {
        spd,
        for_stat,
        dex,
        kin,
        ins,
        foc,
        mas_kg,
        hgt_m,
        ..Default::default()
    };
    let morale = unwrap_py_enum_or(morale_state, MoraleState::Steady);
    let posture_val = unwrap_py_enum_or(posture, satya_engine::CombatPostureMode::Neutral);
    let opening_val = unwrap_py_enum_or(opening_tier, satya_engine::OpeningTier::None);
    let style_opt = martial_style.map(|PyEnum(s)| s);
    let envelope = satya_engine::compute_tactical_pool(&satya_engine::TacticalPoolParams {
        chars,
        skill_c,
        skill_n: skill_level_n,
        is_ranged: dom == satya_engine::CombatDomain::Ranged,
        fatigue_level,
        wound_shock_index: wound_shock_index.round() as i32,
        morale_state: morale,
        ..Default::default()
    });
    let res =
        satya_engine::evaluate_technique_with_triad(&satya_engine::TechniqueTriadEvalParams {
            technique: tech_id,
            domain: dom,
            envelope,
            alloc: satya_engine::Triad::new(tempo, control, force),
            skill_level_n,
            time_factor_params: satya_engine::ActionTimeFactorParams {
                fatigue_level,
                wound_shock_index,
                encumbrance_tier: satya_engine::EncumbranceTier::from_load_tier_0_to_4(
                    encumbrance_tier,
                ),
                status_time_penalty: 0.0,
                is_concussed_or_dazed: false,
                morale_state: morale,
            },
            armed_weapon_base_tc,
            armed_weapon_pow_mult,
            weapon_guard_bonus,
            weapon_block_force_bonus,
            weapon_recoil_r,
            weapon_acc,
            weapon_is_braced,
            posture: posture_val,
            opening_tier: opening_val,
            martial_style: style_opt,
            ..Default::default()
        });
    to_py_object(
        py,
        &TechniqueTriadEvalDict {
            technique_id: res.technique.as_str(),
            technique_name: res.technique.label(),
            res,
        },
    )
}

/// Computes canonical Effective Melee Reach ($R_{\text{eff}}$) from stature (`hgt_m`), `kin`, weapon/technique Reach tier, and elevation.
#[pyfunction]
#[pyo3(signature = (hgt_m=1.75, kin=10, weapon_or_tech_reach_tier=1, elevation_diff_m=0.0))]
pub fn compute_effective_melee_reach(
    py: Python<'_>,
    hgt_m: f64,
    kin: i32,
    weapon_or_tech_reach_tier: i32,
    elevation_diff_m: f64,
) -> PyResult<PyJsonDict> {
    let res = satya_engine::compute_effective_melee_reach(satya_engine::EffectiveReachInput {
        hgt_m,
        kin,
        weapon_or_tech_reach_tier,
        elevation_diff_m,
    });
    to_py_object(py, &res)
}

#[derive(serde::Serialize)]
struct MartialStyleEntryDict {
    id: &'static str,
    name: &'static str,
    governing_skill_id: &'static str,
    ground_trained: bool,
    weapon_families: Vec<&'static str>,
    weapon_balance_focus: Vec<(&'static str, &'static str)>,
    broad_family_mastery_at_n3: bool,
    techniques: Vec<(&'static str, usize)>,
}

/// Lists all 17 canonical Martial Arts Style Curricula (`MartialStyleId`), trained weapon families, balance profiles, and technique unlock levels `N`.
#[pyfunction]
pub fn list_martial_styles(py: Python<'_>) -> PyResult<Vec<PyJsonDict>> {
    satya_engine::canonical_martial_styles()
        .iter()
        .map(|spec| {
            let techniques = spec
                .techniques
                .iter()
                .map(|(t, req_n)| (t.as_str(), *req_n))
                .collect();
            let weapon_families = spec
                .weapon_families
                .iter()
                .map(|f| f.as_str())
                .collect();
            let weapon_balance_focus = spec
                .weapon_balance_focus
                .iter()
                .map(|(f, b)| (f.as_str(), b.as_str()))
                .collect();
            to_py_object(
                py,
                &MartialStyleEntryDict {
                    id: spec.id.as_str(),
                    name: spec.name,
                    governing_skill_id: spec.governing_skill_id,
                    ground_trained: spec.ground_trained,
                    weapon_families,
                    weapon_balance_focus,
                    broad_family_mastery_at_n3: spec.broad_family_mastery_at_n3,
                    techniques,
                },
            )
        })
        .collect()
}

/// Compiles and validates a custom Pillar-Driven Martial Style Builder [`MartialStyleDefinition`].
#[pyfunction]
pub fn build_martial_style(py: Python<'_>, definition: PyJsonInput<'_>) -> PyResult<PyJsonDict> {
    let val = py_to_json_value(&definition, "martial_style_definition")?;
    let def: satya_engine::MartialStyleDefinition =
        merge_object_defaults(Some(&val), &[], "martial_style_definition")?;
    let compiled = satya_engine::build_martial_style(&def);
    to_py_object(py, &compiled)
}

/// Evaluates whether a custom [`MartialStyleDefinition`] at skill level `N` unlocks `technique_id`
/// and checks weapon ergonomic familiarity when `weapon_id` is supplied.
#[pyfunction]
#[pyo3(signature = (definition, skill_n, technique_id, weapon_id=None, weapon_grip=None))]
pub fn evaluate_custom_style_access(
    py: Python<'_>,
    definition: PyJsonInput<'_>,
    skill_n: usize,
    technique_id: PyEnum<satya_engine::CombatTechniqueId>,
    weapon_id: Option<PyEnum<satya_engine::MeleeWeaponId>>,
    weapon_grip: Option<PyEnum<satya_engine::WeaponGripMode>>,
) -> PyResult<PyJsonDict> {
    let val = py_to_json_value(&definition, "martial_style_definition")?;
    let def: satya_engine::MartialStyleDefinition =
        merge_object_defaults(Some(&val), &[], "martial_style_definition")?;
    let compiled = satya_engine::build_martial_style(&def);
    let res = satya_engine::evaluate_compiled_style_access(
        &compiled,
        skill_n,
        technique_id.0,
        weapon_id.map(|PyEnum(w)| w),
        weapon_grip.map(|PyEnum(g)| g),
    );
    to_py_object(py, &res)
}

/// Resolves a melee strike's damage type (`Cutting`, `Impaling`, `IcepickOrFlechette`, `Blunt`)
/// through Armor `PR`/`BABT` and Satya's Zero-HP anatomical trauma/hemorrhage/fracture tracks.
#[pyfunction]
pub fn resolve_melee_wound(py: Python<'_>, params: PyJsonInput<'_>) -> PyResult<PyJsonDict> {
    let val = py_to_json_value(&params, "melee_wound_input")?;
    let input: satya_engine::MeleeWoundInput =
        merge_object_defaults(Some(&val), &[], "melee_wound_input")?;
    let out = satya_engine::resolve_melee_wound(&input);
    to_py_object(py, &out)
}

/// Evaluates whether a martial style at skill level `N` unlocks a specific `CombatTechniqueId`.
#[pyfunction]
#[pyo3(signature = (style, skill_n, technique_id))]
pub fn evaluate_technique_skill_access(
    py: Python<'_>,
    style: PyEnum<satya_engine::MartialStyleId>,
    skill_n: usize,
    technique_id: PyEnum<satya_engine::CombatTechniqueId>,
) -> PyResult<PyJsonDict> {
    let res = satya_engine::evaluate_technique_skill_access(style.0, skill_n, technique_id.0);
    to_py_object(py, &res)
}

/// Resolves one full Melee Engagement Beat (Posture, Standing/Ground Measure, Effective Reach, Style Access, Exposure, and Reflexive Openings).
#[pyfunction]
pub fn resolve_melee_engagement_beat(
    py: Python<'_>,
    params: PyJsonInput<'_>,
) -> PyResult<PyJsonDict> {
    let val = py_to_json_value(&params, "melee_engagement_beat")?;
    let beat_params: satya_engine::MeleeEngagementBeatParams =
        merge_object_defaults(Some(&val), &[], "melee_engagement_beat")?;
    let out = satya_engine::resolve_melee_engagement_beat(&beat_params);
    to_py_object(py, &out)
}

#[derive(serde::Serialize)]
struct CharacterTacticalEnvelopeDict {
    p_base: i32,
    p_eff: i32,
    neutral_baseline: i32,
    max_tempo: i32,
    max_control: i32,
    max_force: i32,
    ooda: i32,
    starting_tick: i32,
}

/// Computes a normalized character sheet's Satya Tactical Pool and OODA `starting_tick` via Rust.
#[pyfunction]
pub fn compute_character_tactical_envelope(
    py: Python<'_>,
    character: PyJsonInput<'_>,
) -> PyResult<PyJsonDict> {
    let raw_val = py_to_json_value(&character, "character")?;
    let extra_skill_n = raw_val
        .get("combat_skill_n")
        .or_else(|| raw_val.get("skill_n"))
        .and_then(|v| v.as_i64());
    let extra_skill_c = raw_val
        .get("combat_skill_c")
        .or_else(|| raw_val.get("skill_c"))
        .and_then(|v| v.as_i64());
    let leg_pen = raw_val
        .get("leg_wound_penalty")
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
        .max(0) as i32;
    let arm_pen = raw_val
        .get("arm_head_wound_penalty")
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
        .max(0) as i32;
    let torso_pen = raw_val
        .get("torso_shoulder_wound_penalty")
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
        .max(0) as i32;
    let is_ranged = raw_val
        .get("is_ranged")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let record = parse_flexible_character_record(raw_val, 0).map_err(to_py_err)?;
    let ch = &record.characteristics;
    let combat_ranks: Vec<i32> = record
        .skills
        .iter()
        .filter(|(k, _)| {
            let lk = k.as_str().to_ascii_lowercase();
            [
                "unarmed",
                "melee",
                "firearms",
                "ballistics",
                "archery",
                "tactics",
                "cqc",
                "marksmanship",
                "blades",
                "brawling",
                "pistols",
                "rifles",
                "striking",
                "grappling",
            ]
            .iter()
            .any(|tok| lk.contains(tok))
        })
        .map(|(_, &v)| v)
        .collect();
    let max_combat = combat_ranks.into_iter().max();
    let max_any = record.skills.values().copied().max();
    let skill_n = extra_skill_n
        .map(|v| v.max(0) as usize)
        .unwrap_or_else(|| max_combat.or(max_any).unwrap_or(2).max(0) as usize);
    let skill_c = extra_skill_c
        .map(|v| v as i32)
        .unwrap_or_else(|| (ch.spd + ch.dex) / 2 + (skill_n as i32).min(4));
    let morale = MoraleState::from_code_str(&record.morale_state).unwrap_or(MoraleState::Steady);
    let chars = satya_engine::CharacterCharacteristics {
        spd: ch.spd,
        for_stat: ch.for_stat,
        dex: ch.dex,
        kin: ch.kin,
        sig: ch.sig,
        ins: ch.ins,
        itu: ch.itu,
        ana: ch.ana,
        cre: ch.cre,
        foc: ch.foc,
        dis: ch.dis,
        fit: ch.fit,
        hgt_m: ch.hgt_m,
        mas_kg: ch.mas_kg,
        ..Default::default()
    };
    let env = satya_engine::compute_tactical_pool(&TacticalPoolParams {
        chars,
        skill_c,
        skill_n,
        is_ranged,
        fatigue_level: record.fatigue_level.max(0),
        wound_shock_index: record.wound_shock_index.max(0),
        wound_cap_penalties: satya_engine::Triad::new(leg_pen, arm_pen, torso_pen),
        morale_state: morale,
        ..Default::default()
    });
    let start_tick = satya_engine::compute_starting_tick(
        env.ooda_init,
        record.fatigue_level.max(0),
        record.wound_shock_index.max(0),
        skill_c,
        ch.dis,
    );
    to_py_object(
        py,
        &CharacterTacticalEnvelopeDict {
            p_base: env.p_base,
            p_eff: env.p_eff,
            neutral_baseline: env.neutral_baseline_b,
            max_tempo: env.tempo_cap,
            max_control: env.control_cap,
            max_force: env.force_cap,
            ooda: env.ooda_init,
            starting_tick: start_tick,
        },
    )
}

pub(crate) fn register_combat_functions(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(compute_character_tactical_envelope, m)?)?;
    m.add_class::<PyTacticalPoolEnvelope>()?;
    m.add_class::<PyTacticalTriadEvaluation>()?;
    m.add_function(wrap_pyfunction!(evaluate_tactical_triad_from_dict, m)?)?;
    m.add_function(wrap_pyfunction!(compute_tactical_pool, m)?)?;
    m.add_function(wrap_pyfunction!(compute_tactical_pool_envelope, m)?)?;
    m.add_function(wrap_pyfunction!(evaluate_tactical_triad_contest, m)?)?;
    m.add_function(wrap_pyfunction!(evaluate_two_component_action_cost, m)?)?;
    m.add_function(wrap_pyfunction!(compute_starting_tick, m)?)?;
    m.add_function(wrap_pyfunction!(compute_ooda_reset_pivot_ticks, m)?)?;
    m.add_function(wrap_pyfunction!(evaluate_ranged_recoil_and_suppression, m)?)?;
    m.add_function(wrap_pyfunction!(resolve_canonical_armor_impact, m)?)?;
    m.add_function(wrap_pyfunction!(resolve_hit_location_d20, m)?)?;
    m.add_function(wrap_pyfunction!(evaluate_health_fatigue_and_bleed, m)?)?;
    m.add_function(wrap_pyfunction!(evaluate_movement_and_encumbrance, m)?)?;
    m.add_function(wrap_pyfunction!(list_combat_techniques, m)?)?;
    m.add_function(wrap_pyfunction!(evaluate_combat_technique_triad, m)?)?;
    m.add_function(wrap_pyfunction!(compute_effective_melee_reach, m)?)?;
    m.add_function(wrap_pyfunction!(list_martial_styles, m)?)?;
    m.add_function(wrap_pyfunction!(build_martial_style, m)?)?;
    m.add_function(wrap_pyfunction!(evaluate_custom_style_access, m)?)?;
    m.add_function(wrap_pyfunction!(resolve_melee_wound, m)?)?;
    m.add_function(wrap_pyfunction!(evaluate_technique_skill_access, m)?)?;
    m.add_function(wrap_pyfunction!(resolve_melee_engagement_beat, m)?)?;
    Ok(())
}
