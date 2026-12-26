//! Exact combinatorial & DP dice PMFs, `2d20xN` Cascade task resolution, contested odds, task gates, lifepath & psyche friction checks.

use satya_py_bridge::{
    PyEnum, PyJsonDict, impl_from_fields, parse_coded_enum, to_py_err, to_py_object,
    unwrap_py_enum_or,
};
use pyo3::prelude::*;
use pyo3::types::PyDict;
use satya_engine::{
    BotchRule, CarryMode, CascadeRollOutcome, CascadeStepTrace, CascadeTaskParams,
    CenterDistanceMode, ComplementarySynergyResult, ContestedCascadeOdds,
    ContestedCascadeRollOutcome, ContestedCascadeTaskParams, ContestedTieRule,
    DistributionStats, ExtendedProjectClock, ExtendedProjectStepResult, GmResistanceMode,
    MarginAggregation, Pmf, SignedCascadeResult, TaskGateClass, TaskGateResolution,
    ToolDependency, ToolQualityTier, compute_contested_cascade_odds_with_mode,
};

/// Summary moments of a discrete probability mass function (`PMF`).
#[pyclass(name = "DistributionStats", get_all)]
#[derive(Debug, Clone)]
pub struct PyDistributionStats {
    /// Expected value $E[X] = \mu$.
    pub mean: f64,
    /// Variance $\text{Var}(X) = \sigma^2$.
    pub variance: f64,
    /// Standard deviation $\sigma = \sqrt{\text{Var}(X)}$.
    pub std: f64,
    /// Alias for standard deviation $\sigma$.
    pub std_dev: f64,
    /// Standardized third central moment (skewness $\gamma_1$).
    pub skewness: f64,
    /// Standardized fourth central moment minus 3 (excess kurtosis $\gamma_2$).
    pub excess_kurtosis: f64,
}

impl From<DistributionStats> for PyDistributionStats {
    fn from(s: DistributionStats) -> Self {
        Self {
            mean: s.mean,
            variance: s.variance,
            std: s.std,
            std_dev: s.std,
            skewness: s.skewness,
            excess_kurtosis: s.excess_kurtosis,
        }
    }
}

#[pymethods]
impl PyDistributionStats {
    /// Computes Sarle's Bimodality Coefficient $\text{BC} = (\gamma_1^2 + 1) / (\kappa_2 + 3)$.
    #[getter]
    pub fn bimodality_coefficient(&self) -> f64 {
        DistributionStats {
            mean: self.mean,
            variance: self.variance,
            std: self.std,
            skewness: self.skewness,
            excess_kurtosis: self.excess_kurtosis,
        }
        .bimodality_coefficient()
    }

    fn __repr__(&self) -> String {
        format!(
            "DistributionStats(mean={:.4}, variance={:.4}, std={:.4}, skewness={:.4}, excess_kurtosis={:.4})",
            self.mean, self.variance, self.std, self.skewness, self.excess_kurtosis
        )
    }
}

/// Complete PMF and summary probabilities for a signed `2d20xN` Cascade roll.
#[pyclass(name = "SignedCascadeResult", get_all)]
#[derive(Debug, Clone)]
pub struct PySignedCascadeResult {
    /// Unified signed outcome PMF over `-n_pairs..=+n_pairs`.
    pub signed_margin_pmf: Pmf,
    /// Positive success count PMF (`0..=n_pairs`).
    pub success_count_pmf: Pmf,
    /// Botch count PMF (`0..=n_pairs`).
    pub botch_count_pmf: Pmf,
    /// Final step modified roll $Y_N$ PMF.
    pub final_pair_value_pmf: Pmf,
    /// Conditional overshoot PMF given zero successes.
    pub failure_overshoot_pmf: Pmf,
    /// Probability of scoring at least 1 success (`S >= 1`).
    pub prob_any_success: f64,
    /// Probability of a clean failure (`S == 0` and `B_eff == 0`).
    pub prob_clean_failure: f64,
    /// Probability of a botch failure (`S == 0` and `B_eff >= 1`).
    pub prob_botch_failure: f64,
    /// Probability of succeeding with a complication (`S >= 1` and `B_raw >= 1`).
    pub prob_success_with_complication: f64,
}

impl_from_fields!(SignedCascadeResult => PySignedCascadeResult {
    signed_margin_pmf,
    success_count_pmf,
    botch_count_pmf,
    final_pair_value_pmf,
    failure_overshoot_pmf,
    prob_any_success,
    prob_clean_failure,
    prob_botch_failure,
    prob_success_with_complication,
});

/// Trace of a single sequential pair $n \in \{1, \dots, N\}$ in a Satya `2d20` cascade roll.
#[pyclass(name = "CascadeStepTrace", get_all)]
#[derive(Debug, Clone)]
pub struct PyCascadeStepTrace {
    /// 1-based pair index (`1..=N`).
    pub pair_index: usize,
    /// First die roll $A_n \in [1, K]$.
    pub die_a: i32,
    /// Second die roll $B_n \in [1, K]$.
    pub die_b: i32,
    /// Unmodified pair sum $A_n + B_n$.
    pub raw_sum: i32,
    /// Carry-over modifier entering step $n$.
    pub carry_in: i32,
    /// Effective pair total $Y_n = A_n + B_n + \text{carry\_in}$.
    pub effective_y: i32,
    /// Effective Roll-Over Target Number $\text{TN}_{\text{eff}}$ compared against $Y_n$.
    pub tn_eff: i32,
    /// Whether step $n$ achieved a success ($Y_n > \text{TN}_{\text{eff}}$).
    pub succeeded: bool,
    /// Whether step $n$ breached the Skill-buffered physical floor ($Y_n < 2 - N$).
    pub step_botch: bool,
    /// Non-negative miss distance from $\text{TN}_{\text{eff}}$.
    pub miss_distance: i32,
    /// Carry-over modifier passed to step $n + 1$.
    pub carry_out: i32,
}

impl_from_fields!(CascadeStepTrace => PyCascadeStepTrace {
    pair_index,
    die_a,
    die_b,
    raw_sum,
    carry_in,
    effective_y,
    tn_eff,
    succeeded,
    step_botch,
    miss_distance,
    carry_out,
});

/// Complete step-by-step evaluation result of a concrete Satya `2d20` cascade roll.
#[pyclass(name = "CascadeRollOutcome")]
#[derive(Debug, Clone)]
pub struct PyCascadeRollOutcome {
    /// Per-pair trace across all $N$ rolled pairs.
    #[pyo3(get)]
    pub steps: Vec<PyCascadeStepTrace>,
    /// Total successes scored across all $N$ pairs (`0..=N`).
    #[pyo3(get)]
    pub total_successes: i32,
    /// Raw Skill-buffered floor breaches ($Y_n < 2 - N$) across all $N$ pairs.
    #[pyo3(get)]
    pub raw_botches: i32,
    /// Effective botch severity (`0..=N`) under the active botch rule when `total_successes == 0`.
    #[pyo3(get)]
    pub effective_botches: i32,
    /// Closest-miss tier (`0..=5`) below $\text{TN}_{\text{eff}}$.
    #[pyo3(get)]
    pub min_miss_tier: i32,
    /// Unified signed outcome margin in `-N..=+N`.
    #[pyo3(get)]
    pub signed_margin: i32,
    /// Effective value $Y_N$ of the final pair in the chain.
    #[pyo3(get)]
    pub final_pair_y: i32,
    /// High-level cascade outcome classification (`"SUCCESS"`, `"SUCCESS_WITH_COMPLICATION"`, `"CLEAN_FAILURE"`, `"BOTCH_FAILURE"`).
    #[pyo3(get)]
    pub outcome_kind: String,
    /// Canonical Avro `OutcomeTier` string (`"EXTRAORDINARY_SUCCESS"`, `"SUCCESS"`, `"PARTIAL_SUCCESS"`, `"FAILURE"`, `"CRITICAL_FAILURE"`).
    #[pyo3(get)]
    pub outcome_tier: String,
    inner: CascadeRollOutcome,
}

impl From<CascadeRollOutcome> for PyCascadeRollOutcome {
    fn from(o: CascadeRollOutcome) -> Self {
        let outcome_tier = o.outcome_tier.code().to_string();
        let outcome_kind = o.outcome_kind.code().to_string();
        Self {
            steps: o
                .steps
                .iter()
                .cloned()
                .map(PyCascadeStepTrace::from)
                .collect(),
            total_successes: o.total_successes,
            raw_botches: o.raw_botches,
            effective_botches: o.effective_botches,
            min_miss_tier: o.min_miss_tier,
            signed_margin: o.signed_margin,
            final_pair_y: o.final_pair_y,
            outcome_kind,
            outcome_tier,
            inner: o,
        }
    }
}

#[pymethods]
impl PyCascadeRollOutcome {
    /// Serializes the canonical Rust [`CascadeRollOutcome`] directly to a Python `dict`.
    pub fn to_dict(&self, py: Python<'_>) -> PyResult<PyJsonDict> {
        to_py_object(py, &self.inner)
    }
}

/// Canonical Four-Factor Satya `2d20` Cascading Task configuration (`Skill N`, `Control C`, `Internal Mod`, `External Mod`).
#[pyclass(name = "CascadeTaskParams")]
#[derive(Debug, Clone)]
pub struct PyCascadeTaskParams {
    inner: CascadeTaskParams,
}

#[pymethods]
impl PyCascadeTaskParams {
    /// Creates a new `K = 20` (`2d20`) Satya task parameter set with $\text{TN}_{\text{eff}} = 31 - C + \Delta_{\text{ext}}$.
    #[new]
    #[pyo3(signature = (skill_level=3, control_c=10, internal_mod=0, external_mod=0, carry_mode=None, botch_rule=None))]
    pub fn new(
        skill_level: usize,
        control_c: i32,
        internal_mod: i32,
        external_mod: i32,
        carry_mode: Option<PyEnum<CarryMode>>,
        botch_rule: Option<PyEnum<BotchRule>>,
    ) -> PyResult<Self> {
        let mut inner =
            CascadeTaskParams::new_k20(skill_level, control_c, internal_mod, external_mod);
        inner.carry_mode = unwrap_py_enum_or(carry_mode, CarryMode::MarkovStep);
        inner.botch_rule = unwrap_py_enum_or(botch_rule, BotchRule::ClosestMiss);
        Ok(Self { inner })
    }

    /// Skill Level $N$ (number of `2d20` pairs rolled).
    #[getter]
    pub fn skill_level(&self) -> usize {
        self.inner.skill_level
    }

    /// Controlling Characteristic $C \in [1, 20]$.
    #[getter]
    pub fn control_c(&self) -> i32 {
        self.inner.control_c
    }

    /// Internal modifier $\Delta_{\text{int}}$ (fatigue, wound shock, strain).
    #[getter]
    pub fn internal_mod(&self) -> i32 {
        self.inner.internal_mod
    }

    /// External modifier $\Delta_{\text{ext}}$ (environmental difficulty, range, tools).
    #[getter]
    pub fn external_mod(&self) -> i32 {
        self.inner.external_mod
    }

    /// Effective Roll-Over Target Number $\text{TN}_{\text{eff}} = 31 - C + \Delta_{\text{ext}}$.
    pub fn tn_eff(&self) -> i32 {
        self.inner.tn_eff()
    }

    /// Effective negative carry penalty $\delta_{\text{under}} = 6 + \Delta_{\text{int}}$.
    pub fn effective_delta_under(&self) -> i32 {
        self.inner.effective_delta_under()
    }

    /// Computes the exact analytical PMF and odds for this task configuration.
    pub fn exact_odds(&self) -> PySignedCascadeResult {
        PySignedCascadeResult::from(self.inner.exact_odds())
    }

    /// Evaluates a concrete list of rolled `(die_a, die_b)` `d20` pairs against this task.
    pub fn evaluate_pairs(&self, pairs: Vec<(i32, i32)>) -> PyCascadeRollOutcome {
        PyCascadeRollOutcome::from(self.inner.evaluate_pairs(&pairs))
    }
}

/// Exact combinatorial probability breakdown and net margin PMF for a Contested Cascade check.
#[pyclass(name = "ContestedCascadeOdds", get_all)]
#[derive(Debug, Clone)]
pub struct PyContestedCascadeOdds {
    /// Exact PMF of the net signed margin $\Delta M = M_P - M_{GM}$.
    pub net_signed_margin_pmf: Pmf,
    /// Exact PMF of the net success count $\Delta S = S_P - S_{GM}$.
    pub net_success_pmf: Pmf,
    /// Total probability of achieving any success tier (`ExtraordinarySuccess + CleanSuccess + PartialSuccess`).
    pub prob_total_win: f64,
    /// Probability of an unblemished win ($S_P > S_{GM}$ without complication).
    pub prob_clean_or_extraordinary_win: f64,
    /// Probability of `OutcomeTier::ExtraordinarySuccess`.
    pub prob_extraordinary_success: f64,
    /// Probability of standard `OutcomeTier::Success`.
    pub prob_clean_success: f64,
    /// Total probability of `OutcomeTier::PartialSuccess`.
    pub prob_partial_success: f64,
    /// Sub-probability of `PartialSuccess` caused by a player floor breach ($B_P \ge 1$) on a winning roll.
    pub prob_floor_breach_partial: f64,
    /// Sub-probability of `PartialSuccess` caused by a positive tie ($S_P == S_{GM} \ge 1$).
    pub prob_grazing_tie_partial: f64,
    /// Sub-probability of `PartialSuccess` caused by a GM botch ($M_{GM} < 0$) rescuing a player's Clean Miss ($M_P == 0$).
    pub prob_lucky_break_partial: f64,
    /// Probability of `OutcomeTier::Failure` (`CleanFailure`).
    pub prob_clean_failure: f64,
    /// Probability of `OutcomeTier::CriticalFailure` (`BotchFailure`).
    pub prob_botch_failure: f64,
    /// Summary moments of `net_signed_margin_pmf`.
    pub net_margin_stats: PyDistributionStats,
    /// Sarle's Bimodality Coefficient $\text{BC} = (\gamma_1^2 + 1) / (\kappa_2 + 3)$.
    pub bimodality_coefficient: f64,
}

impl From<ContestedCascadeOdds> for PyContestedCascadeOdds {
    fn from(o: ContestedCascadeOdds) -> Self {
        Self {
            net_signed_margin_pmf: o.net_signed_margin_pmf,
            net_success_pmf: o.net_success_pmf,
            prob_total_win: o.prob_total_win,
            prob_clean_or_extraordinary_win: o.prob_clean_or_extraordinary_win,
            prob_extraordinary_success: o.prob_extraordinary_success,
            prob_clean_success: o.prob_clean_success,
            prob_partial_success: o.prob_partial_success,
            prob_floor_breach_partial: o.prob_floor_breach_partial,
            prob_grazing_tie_partial: o.prob_grazing_tie_partial,
            prob_lucky_break_partial: o.prob_lucky_break_partial,
            prob_clean_failure: o.prob_clean_failure,
            prob_botch_failure: o.prob_botch_failure,
            net_margin_stats: PyDistributionStats::from(o.net_margin_stats),
            bimodality_coefficient: o.bimodality_coefficient,
        }
    }
}

/// Complete live roll outcome for a Contested Cascade task check.
#[pyclass(name = "ContestedCascadeRollOutcome", get_all)]
#[derive(Debug, Clone)]
pub struct PyContestedCascadeRollOutcome {
    /// Step-by-step cascade outcome for the Player.
    pub player_outcome: PyCascadeRollOutcome,
    /// Step-by-step cascade outcome for the GM / Opponent.
    pub gm_outcome: PyCascadeRollOutcome,
    /// Difference in raw positive successes ($S_P - S_{GM}$).
    pub net_successes: i32,
    /// Difference in unified signed margins ($M_P - M_{GM}$).
    pub net_signed_margin: i32,
    /// Detailed 7-way contested outcome classification (`SCREAMING_SNAKE_CASE`).
    pub contested_kind: String,
    /// Canonical 5-tier `OutcomeTier` (`SCREAMING_SNAKE_CASE`).
    pub outcome_tier: String,
    /// Task duration / Tick Cost (`TC`) multiplier per §5 of `cascading_d20_and_tasks.md`.
    pub duration_multiplier: f64,
    /// External difficulty modifier ($\Delta_{\text{ext}}$) granted to the next linked action (`-4`, `0`, or `+4`).
    pub next_linked_action_delta_ext: i32,
    /// Physical or mental Strain cost inflicted by a Grazing Tie (`1` on `GRAZING_TIE_SUCCESS`, `0` otherwise).
    pub grazing_strain_cost: i32,
}

impl From<ContestedCascadeRollOutcome> for PyContestedCascadeRollOutcome {
    fn from(o: ContestedCascadeRollOutcome) -> Self {
        let duration_multiplier = o.contested_kind.duration_multiplier(o.net_successes);
        let next_linked_action_delta_ext = o.contested_kind.next_linked_action_delta_ext();
        let grazing_strain_cost = o.contested_kind.grazing_strain_cost();
        Self {
            player_outcome: PyCascadeRollOutcome::from(o.player_outcome),
            gm_outcome: PyCascadeRollOutcome::from(o.gm_outcome),
            net_successes: o.net_successes,
            net_signed_margin: o.net_signed_margin,
            contested_kind: o.contested_kind.as_str().to_string(),
            outcome_tier: o.outcome_tier.code().to_string(),
            duration_multiplier,
            next_linked_action_delta_ext,
            grazing_strain_cost,
        }
    }
}

/// Always-Contested `2d20xN` Cascade task configuration (Player vs. 1-Pair Tiered GM Resistance or Full Cascade NPC).
#[pyclass(name = "ContestedCascadeTaskParams")]
#[derive(Debug, Clone)]
pub struct PyContestedCascadeTaskParams {
    inner: ContestedCascadeTaskParams,
}

#[pymethods]
impl PyContestedCascadeTaskParams {
    /// Creates a Contested Cascade task configuration (`1-Pair Tiered GM Resistance` by default).
    #[new]
    #[pyo3(signature = (
        player_skill_n,
        player_control_c,
        player_internal_mod=0,
        player_known_tool_mod=0,
        hidden_external_difficulty=0,
        gm_mode="tiered_single_pair",
        gm_pairs=1,
        tie_rule=None,
        delta_over=6,
    ))]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        player_skill_n: usize,
        player_control_c: i32,
        player_internal_mod: i32,
        player_known_tool_mod: i32,
        hidden_external_difficulty: i32,
        gm_mode: &str,
        gm_pairs: usize,
        tie_rule: Option<PyEnum<ContestedTieRule>>,
        delta_over: i32,
    ) -> Self {
        let parsed_tie = unwrap_py_enum_or(tie_rule, ContestedTieRule::HybridSignedMargin);
        let mut inner = if gm_mode.trim().eq_ignore_ascii_case("full_cascade") {
            ContestedCascadeTaskParams::new_hybrid_environment(
                player_skill_n.clamp(1, 10),
                player_control_c.clamp(1, 20),
                player_internal_mod,
                player_known_tool_mod,
                gm_pairs.clamp(1, 10),
                hidden_external_difficulty,
                parsed_tie,
            )
        } else {
            ContestedCascadeTaskParams::new_tiered_environment(
                player_skill_n.clamp(1, 10),
                player_control_c.clamp(1, 20),
                player_internal_mod,
                player_known_tool_mod,
                hidden_external_difficulty,
                parsed_tie,
            )
        };
        inner.player.delta_over = delta_over;
        Self { inner }
    }

    /// Loads one of the 6 canonical worked task presets (`"sarah_lockpick"`, `"marcus_surgery"`, `"elena_hack"`, etc.).
    #[staticmethod]
    pub fn from_preset(preset_id: &str) -> Self {
        let p = satya_engine::get_canonical_task_preset(preset_id);
        Self {
            inner: p.to_contested_params(),
        }
    }

    /// Player's known personal target number $\text{TN}_P = 31 - C_P + \Delta_{\text{tool}}$.
    pub fn tn_player(&self) -> i32 {
        self.inner.player.tn_eff()
    }

    /// GM's hidden resistance target number $\text{TN}_{GM} = 21 - \Delta_{\text{ext}}$.
    pub fn tn_gm(&self) -> i32 {
        self.inner.gm.tn_eff()
    }

    /// Computes the exact combinatorial [`PyContestedCascadeOdds`] for this contested task.
    pub fn exact_contested_odds(&self) -> PyContestedCascadeOdds {
        PyContestedCascadeOdds::from(self.inner.exact_contested_odds())
    }

    /// Evaluates concrete `(die_a, die_b)` `2d20` pairs for both the Player and the GM.
    pub fn evaluate_contested_pairs(
        &self,
        player_pairs: Vec<(i32, i32)>,
        gm_pairs: Vec<(i32, i32)>,
    ) -> PyContestedCascadeRollOutcome {
        PyContestedCascadeRollOutcome::from(
            self.inner
                .evaluate_contested_pairs(&player_pairs, &gm_pairs),
        )
    }
}

/// Resolved eligibility, effective pair pool $N$, known $\Delta_{\text{tool}}$, and hidden $\Delta_{\text{ext}}$ gate penalty.
#[pyclass(name = "TaskGateResolution", get_all)]
#[derive(Debug, Clone)]
pub struct PyTaskGateResolution {
    /// Whether the character is permitted to roll the task (`false` means `[Locked]`).
    pub allowed: bool,
    /// Effective number of `2d20` cascade pairs $N$ to roll (`0` if `[Locked]`).
    pub effective_skill_n: usize,
    /// Additional external difficulty penalty ($\Delta_{\text{ext}}$) from untrained or sibling defaulting.
    pub gate_delta_ext: i32,
    /// Known player tool modifier ($\Delta_{\text{tool}}$) shifting $\text{TN}_P = 31 - C_P + \Delta_{\text{tool}}$.
    pub tool_delta_mod: i32,
    /// Whether any Skill-buffered Floor Breach ($Y_n < 2 - N$) automatically inflicts 1 step of equipment wear/degradation.
    pub improvised_wear_on_floor_breach: bool,
    /// Whether the character used Talent (`Class A`) or sibling-skill (`Class B`) defaulting.
    pub used_defaulting: bool,
    /// Human-readable reason if `allowed == false` (`[Locked]`).
    pub lock_reason: Option<String>,
}

impl_from_fields!(TaskGateResolution => PyTaskGateResolution {
    allowed,
    effective_skill_n,
    gate_delta_ext,
    tool_delta_mod,
    improvised_wear_on_floor_breach,
    used_defaulting,
    lock_reason,
});

/// Mechanical synergy transferred from a preliminary analytical (`KNO` / `LOG`) setup roll
/// to a subsequent physical or technical execution roll per §6.1 of `cascading_d20_and_tasks.md`.
#[pyclass(name = "ComplementarySynergyResult", get_all)]
#[derive(Debug, Clone)]
pub struct PyComplementarySynergyResult {
    /// External difficulty modifier ($\Delta_{\text{ext}}$) applied to the execution task (`-4`, `-2`, `0`, or `+4`).
    pub delta_ext_mod: i32,
    /// Over-target step carry bonus $\delta_{\text{over}}$ for the execution task (`8` on `ExtraordinarySuccess`, `6` otherwise).
    pub delta_over_carry: i32,
    /// Canonical description of the setup synergy tier.
    pub summary: String,
}

impl From<ComplementarySynergyResult> for PyComplementarySynergyResult {
    fn from(s: ComplementarySynergyResult) -> Self {
        Self {
            delta_ext_mod: s.delta_ext_mod,
            delta_over_carry: s.delta_over_carry,
            summary: s.summary.to_string(),
        }
    }
}

/// Result of applying a single interval roll to an [`PyExtendedProjectClock`].
#[pyclass(name = "ExtendedProjectStepResult", get_all)]
#[derive(Debug, Clone)]
pub struct PyExtendedProjectStepResult {
    /// Net progress delta added (or subtracted on a botch) during this interval.
    pub progress_delta: i32,
    /// Updated cumulative net successes on the project clock (`>= 0`).
    pub accumulated_successes: i32,
    /// Target net successes required to complete the project (`10`, `20`, or `40`).
    pub target_net_successes: i32,
    /// Total work intervals rolled so far.
    pub intervals_rolled: u32,
    /// Cumulative Heat / detection risk generated by floor-breach complications.
    pub heat_generated: i32,
    /// Cumulative extra material consumption percentage (`+25%` per floor-breach complication).
    pub extra_material_pct: i32,
    /// Whether the project has reached or exceeded `target_net_successes`.
    pub is_completed: bool,
}

impl_from_fields!(ExtendedProjectStepResult => PyExtendedProjectStepResult {
    progress_delta,
    accumulated_successes,
    target_net_successes,
    intervals_rolled,
    heat_generated,
    extra_material_pct,
    is_completed,
});

/// Extended Project Progress Clock per §6.3 of `cascading_d20_and_tasks.md`.
#[pyclass(name = "ExtendedProjectClock")]
#[derive(Debug, Clone)]
pub struct PyExtendedProjectClock {
    inner: ExtendedProjectClock,
}

#[pymethods]
impl PyExtendedProjectClock {
    /// Creates a new [`PyExtendedProjectClock`] with `target_net_successes` (`10`, `20`, or `40`).
    #[new]
    pub fn new(project_name: String, target_net_successes: i32) -> Self {
        Self {
            inner: ExtendedProjectClock::new(project_name, target_net_successes),
        }
    }

    /// Returns `true` if `accumulated_successes >= target_net_successes`.
    pub fn is_completed(&self) -> bool {
        self.inner.is_completed()
    }

    /// Current accumulated net successes (`>= 0`).
    #[getter]
    pub fn accumulated_successes(&self) -> i32 {
        self.inner.accumulated_successes
    }

    /// Applies a single interval roll to the extended project clock.
    #[pyo3(signature = (positive_successes, signed_margin, had_floor_breach_complication=false, is_botch=false))]
    pub fn apply_interval(
        &mut self,
        positive_successes: i32,
        signed_margin: i32,
        had_floor_breach_complication: bool,
        is_botch: bool,
    ) -> PyExtendedProjectStepResult {
        PyExtendedProjectStepResult::from(self.inner.apply_interval(
            positive_successes,
            signed_margin,
            had_floor_breach_complication,
            is_botch,
        ))
    }
}

/// Normalizes a map of outcome weights so that all probabilities sum to `1.0`.
#[pyfunction]
#[pyo3(signature = (pmf))]
pub fn normalize_pmf(pmf: Pmf) -> Pmf {
    satya_engine::normalize_pmf(&pmf)
}

/// Computes exact mean, variance, standard deviation, skewness, and excess kurtosis of a PMF.
#[pyfunction]
#[pyo3(signature = (pmf))]
pub fn compute_stats(pmf: Pmf) -> PyDistributionStats {
    PyDistributionStats::from(satya_engine::compute_stats(&pmf))
}

/// Computes the discrete convolution $P(Z = x + y)$ of two independent PMFs.
#[pyfunction]
#[pyo3(signature = (pmf_a, pmf_b))]
pub fn convolve_pmfs(pmf_a: Pmf, pmf_b: Pmf) -> Pmf {
    satya_engine::convolve_pmfs(&pmf_a, &pmf_b)
}

/// Uniform PMF for a single `sides`-sided die ($1 \dots \text{sides}$, or $-\text{sides} \dots -1$ if `negative=True`).
#[pyfunction]
#[pyo3(signature = (sides, negative=false))]
pub fn single_die_pmf(sides: i32, negative: bool) -> Pmf {
    satya_engine::single_die_pmf(sides, negative)
}

/// Exact PMF for the sum of `pos_dice` positive `dK` dice and `neg_dice` negative `dK` dice.
#[pyfunction]
#[pyo3(signature = (pos_dice, sides, neg_dice=0))]
pub fn sum_dice_pool_pmf(pos_dice: usize, sides: i32, neg_dice: usize) -> Pmf {
    satya_engine::sum_dice_pool_pmf(pos_dice, sides, neg_dice)
}

/// Exact PMF for counting successes in an $N\text{d}K$ pool.
#[pyfunction]
#[pyo3(signature = (pool_size, sides, target_num, roll_under=true, crit_on_one_double=false))]
pub fn count_successes_pmf(
    pool_size: usize,
    sides: i32,
    target_num: i32,
    roll_under: bool,
    crit_on_one_double: bool,
) -> Pmf {
    satya_engine::count_successes_pmf(pool_size, sides, target_num, roll_under, crit_on_one_double)
}

/// Exact PMF for a single exploding die (`dK`) up to `max_explosions`.
#[pyfunction]
#[pyo3(signature = (sides, explode_min=None, max_explosions=4))]
pub fn single_exploding_die_pmf(
    sides: i32,
    explode_min: Option<i32>,
    max_explosions: usize,
) -> Pmf {
    satya_engine::single_exploding_die_pmf(sides, explode_min, max_explosions)
}

/// Exact PMF for the maximum of `pool_size` exploding `dK` dice (Gumbel extreme-value distribution).
#[pyfunction]
#[pyo3(signature = (pool_size, sides, explode_min=None, max_explosions=4))]
pub fn exploding_pool_keep_highest_pmf(
    pool_size: usize,
    sides: i32,
    explode_min: Option<i32>,
    max_explosions: usize,
) -> Pmf {
    satya_engine::exploding_pool_keep_highest_pmf(pool_size, sides, explode_min, max_explosions)
}

/// Exact PMF of the `k_rank_from_lowest`-th order statistic ($X_{(k)}$, 1-indexed from lowest) of $N\text{d}K$.
#[pyfunction]
#[pyo3(signature = (pool_size, sides, k_rank_from_lowest))]
pub fn order_statistic_pmf(
    pool_size: usize,
    sides: i32,
    k_rank_from_lowest: usize,
) -> PyResult<Pmf> {
    satya_engine::try_order_statistic_pmf(pool_size, sides, k_rank_from_lowest).map_err(to_py_err)
}

/// Exact PMF when rolling $N\text{d}K$ and selecting the die closest to (`"closest"`) or furthest from (`"furthest"`) the midpoint.
#[pyfunction]
#[pyo3(signature = (pool_size, sides, mode=None))]
pub fn center_distance_selection_pmf(
    pool_size: usize,
    sides: i32,
    mode: Option<PyEnum<CenterDistanceMode>>,
) -> PyResult<Pmf> {
    let m = unwrap_py_enum_or(mode, CenterDistanceMode::Furthest);
    Ok(satya_engine::center_distance_selection_pmf(
        pool_size, sides, m,
    ))
}

/// Exact PMF for a Regime-Switching (Median-Gated) pool of $N\text{d}K$.
#[pyfunction]
#[pyo3(signature = (pool_size, sides, gate_tn, roll_under=false))]
pub fn median_gated_bimodal_pmf(
    pool_size: usize,
    sides: i32,
    gate_tn: i32,
    roll_under: bool,
) -> PyResult<Pmf> {
    satya_engine::try_median_gated_bimodal_pmf(pool_size, sides, gate_tn, roll_under)
        .map_err(to_py_err)
}

/// Exact PMF for the product of $N\text{d}K$ ($Z = \prod_{i=1}^N X_i$).
#[pyfunction]
#[pyo3(signature = (pool_size, sides))]
pub fn multiplicative_pool_pmf(pool_size: usize, sides: i32) -> Pmf {
    satya_engine::multiplicative_pool_pmf(pool_size, sides)
}

/// Exact PMF for the `2d20xN` Cascade (positive feedback or "Recoil" inverted) mechanic, returning `(success_pmf, final_y_pmf)`.
#[pyfunction]
#[pyo3(signature = (num_pairs, sides, characteristic_c, delta_over=3, delta_under=3, mode=None, count_under_as_success=false, invert_feedback=false))]
#[allow(clippy::too_many_arguments)]
pub fn paired_list_cascade_pmfs(
    num_pairs: usize,
    sides: i32,
    characteristic_c: i32,
    delta_over: i32,
    delta_under: i32,
    mode: Option<PyEnum<CarryMode>>,
    count_under_as_success: bool,
    invert_feedback: bool,
) -> PyResult<(Pmf, Pmf)> {
    let cm = unwrap_py_enum_or(mode, CarryMode::MarkovStep);
    Ok(satya_engine::paired_list_cascade_pmfs(
        num_pairs,
        &satya_engine::CascadeRollConfig::simple(
            sides,
            characteristic_c,
            delta_over,
            delta_under,
            cm,
            count_under_as_success,
            invert_feedback,
        ),
    ))
}

/// Exact PMF for the Signed `2d20xN` Cascade (positive feedback or "Recoil" inverted) mechanic over `-num_pairs..=+num_pairs`.
#[pyfunction]
#[pyo3(signature = (num_pairs, sides, characteristic_c, delta_over=3, delta_under=3, mode=None, count_under_as_success=true, invert_feedback=false, botch_rule=None, margin_aggregation=None))]
#[allow(clippy::too_many_arguments)]
pub fn paired_list_signed_margin_pmfs(
    num_pairs: usize,
    sides: i32,
    characteristic_c: i32,
    delta_over: i32,
    delta_under: i32,
    mode: Option<PyEnum<CarryMode>>,
    count_under_as_success: bool,
    invert_feedback: bool,
    botch_rule: Option<PyEnum<BotchRule>>,
    margin_aggregation: Option<PyEnum<MarginAggregation>>,
) -> PyResult<PySignedCascadeResult> {
    let cm = unwrap_py_enum_or(mode, CarryMode::MarkovStep);
    let br = unwrap_py_enum_or(botch_rule, BotchRule::ClosestMiss);
    let ma = unwrap_py_enum_or(margin_aggregation, MarginAggregation::PiecewiseZeroFloor);
    Ok(PySignedCascadeResult::from(
        satya_engine::paired_list_signed_margin_pmfs(
            num_pairs,
            &satya_engine::CascadeRollConfig {
                sides,
                characteristic_c,
                delta_over,
                delta_under,
                mode: cm,
                count_under_as_success,
                invert_feedback,
                botch_rule: br,
                margin_aggregation: ma,
            },
        ),
    ))
}

/// Evaluates a concrete list of `(die_a, die_b)` `d20` pairs against a Four-Factor Satya task.
#[pyfunction]
#[pyo3(signature = (skill_level, control_c, internal_mod, external_mod, pairs, carry_mode=None, botch_rule=None))]
pub fn evaluate_cascade_roll(
    skill_level: usize,
    control_c: i32,
    internal_mod: i32,
    external_mod: i32,
    pairs: Vec<(i32, i32)>,
    carry_mode: Option<PyEnum<CarryMode>>,
    botch_rule: Option<PyEnum<BotchRule>>,
) -> PyResult<PyCascadeRollOutcome> {
    let params = PyCascadeTaskParams::new(
        skill_level,
        control_c,
        internal_mod,
        external_mod,
        carry_mode,
        botch_rule,
    )?;
    Ok(params.evaluate_pairs(pairs))
}

/// Classifies a single `(player, gm)` state realization into a contested outcome kind and net margin.
#[pyfunction]
#[pyo3(signature = (sp, bp, mp, sg, bg, mg, tie_rule=None))]
pub fn classify_contested_outcome(
    sp: i32,
    bp: i32,
    mp: i32,
    sg: i32,
    bg: i32,
    mg: i32,
    tie_rule: Option<PyEnum<ContestedTieRule>>,
) -> PyResult<(String, i32)> {
    let tr = unwrap_py_enum_or(tie_rule, ContestedTieRule::HybridSignedMargin);
    let (kind, net_margin) = satya_engine::classify_contested_outcome(sp, bp, mp, sg, bg, mg, tr);
    Ok((kind.as_str().to_string(), net_margin))
}

/// Computes exact combinatorial probabilities for a Contested `2d20xN` Cascade check.
#[pyfunction]
#[pyo3(signature = (
    player_skill_n,
    player_control_c=10,
    player_internal_mod=0,
    player_known_tool_mod=0,
    gm_pairs=1,
    hidden_external_difficulty=0,
    tie_rule=None,
    carry_mode=None,
    gm_mode="tiered_single_pair",
    gm_over_tier_step=4
))]
#[allow(clippy::too_many_arguments)]
pub fn compute_contested_cascade_odds(
    py: Python<'_>,
    player_skill_n: usize,
    player_control_c: i32,
    player_internal_mod: i32,
    player_known_tool_mod: i32,
    gm_pairs: usize,
    hidden_external_difficulty: i32,
    tie_rule: Option<PyEnum<ContestedTieRule>>,
    carry_mode: Option<PyEnum<CarryMode>>,
    gm_mode: &str,
    gm_over_tier_step: i32,
) -> PyResult<PyJsonDict> {
    let cm = unwrap_py_enum_or(carry_mode, CarryMode::MarkovStep);
    let tr = unwrap_py_enum_or(tie_rule, ContestedTieRule::HybridSignedMargin);
    let gm_res_mode = match gm_mode.trim().to_ascii_lowercase().as_str() {
        "tiered_single_pair" => GmResistanceMode::TieredSinglePair {
            step_size: gm_over_tier_step,
        },
        "full_cascade" => GmResistanceMode::FullCascade,
        other => {
            return Err(to_py_err(format!(
                "Unknown gm_mode: '{other}' (expected 'tiered_single_pair' or 'full_cascade')"
            )));
        }
    };

    let mut player = CascadeTaskParams::new_k20(
        player_skill_n,
        player_control_c,
        player_internal_mod,
        player_known_tool_mod,
    );
    player.carry_mode = cm;

    let mut gm = CascadeTaskParams::new_k20(1.max(gm_pairs), 10 + hidden_external_difficulty, 0, 0);
    gm.carry_mode = cm;

    let odds = compute_contested_cascade_odds_with_mode(&player, &gm, gm_res_mode, tr);

    let obj = to_py_object(py, &odds)?;
    {
        let dict = obj.bind(py).cast::<PyDict>()?;
        dict.set_item("net_signed_margin_pmf", odds.net_signed_margin_pmf)?;
        dict.set_item("net_success_pmf", odds.net_success_pmf)?;
    }
    Ok(obj)
}


/// Computes non-linear skill level `N` (`0..10`) from study hours using Chapter 6's exponential curve.
#[pyfunction]
#[pyo3(signature = (
    hours_studied,
    difficulty_multiplier=1.0,
    instruction_quality=1.0,
    aptitude_bonus=0
))]
pub fn compute_lifepath_skill_progression(
    py: Python<'_>,
    hours_studied: f64,
    difficulty_multiplier: f64,
    instruction_quality: f64,
    aptitude_bonus: i32,
) -> PyResult<PyJsonDict> {
    let res = satya_engine::compute_lifepath_skill_progression(
        hours_studied,
        difficulty_multiplier,
        instruction_quality,
        aptitude_bonus,
    );
    let obj = to_py_object(py, &res)?;
    obj.bind(py)
        .cast::<PyDict>()?
        .set_item("cumulative_thresholds", res.cumulative_thresholds)?;
    Ok(obj)
}

/// Computes Cognitive Dissonance pressure and belief-shift outcome from Chapter 9.
#[pyfunction]
#[pyo3(signature = (
    argument_margin,
    target_conviction,
    evidence_tier,
    shared_values_bonus=0,
    public_audience_pressure=0
))]
pub fn compute_social_dissonance_check(
    py: Python<'_>,
    argument_margin: i32,
    target_conviction: i32,
    evidence_tier: i32,
    shared_values_bonus: i32,
    public_audience_pressure: i32,
) -> PyResult<PyJsonDict> {
    let res = satya_engine::compute_social_dissonance_check(
        argument_margin,
        target_conviction,
        evidence_tier,
        shared_values_bonus,
        public_audience_pressure,
    );
    to_py_object(py, &res)
}
/// Evaluates Step 1 of the Satya Task Resolution Procedure (§2.1 Task Gate Classifications & §2.2 Tool Dependency Tiers).
#[pyfunction]
#[pyo3(signature = (
    gate_class="class_a",
    trained_skill_n=0,
    talent_or_parent_n=0,
    default_penalty_ext=4,
    tool_dependency="none",
    tool_tier="standard_kit",
    min_skill_n=1,
))]
pub fn resolve_task_gate_and_tools(
    gate_class: &str,
    trained_skill_n: usize,
    talent_or_parent_n: usize,
    default_penalty_ext: i32,
    tool_dependency: &str,
    tool_tier: &str,
    min_skill_n: usize,
) -> PyTaskGateResolution {
    let gate = match gate_class.trim().to_ascii_lowercase().as_str() {
        "class_b" | "b" => TaskGateClass::ClassB,
        "class_c" | "c" => TaskGateClass::ClassC {
            min_skill_n: min_skill_n.max(1),
        },
        _ => TaskGateClass::ClassA,
    };
    let dep = parse_coded_enum::<ToolDependency>(tool_dependency, "tool_dependency")
        .unwrap_or(ToolDependency::None);
    let tier = ToolQualityTier::from_key(tool_tier);
    PyTaskGateResolution::from(satya_engine::resolve_task_gate_and_tools(
        gate,
        trained_skill_n,
        talent_or_parent_n,
        default_penalty_ext,
        dep,
        tier,
    ))
}

/// Computes a Composite Controlling Characteristic $C = \lfloor (C_1 + C_2) / 2 \rfloor$.
#[pyfunction]
pub fn compute_composite_characteristic(c1: i32, c2: i32) -> i32 {
    satya_engine::compute_composite_characteristic(c1, c2)
}

/// Computes the Gated Supporting Characteristic shortfall penalty ($+2$ to $\Delta_{\text{ext}}$ per point below `min_required_c`).
#[pyfunction]
pub fn compute_supporting_characteristic_shortfall_penalty(
    supporting_c: i32,
    min_required_c: i32,
) -> i32 {
    satya_engine::compute_supporting_characteristic_shortfall_penalty(supporting_c, min_required_c)
}

/// Evaluates a preliminary `KNO` / `LOG` complementary setup roll per §6.1 of `cascading_d20_and_tasks.md`.
#[pyfunction]
pub fn evaluate_complementary_setup_synergy(
    setup_total_successes: i32,
    setup_signed_margin: i32,
) -> PyComplementarySynergyResult {
    PyComplementarySynergyResult::from(satya_engine::evaluate_complementary_setup_synergy(
        setup_total_successes,
        setup_signed_margin,
    ))
}

/// Computes the effective cascade pool size $N_{\text{eff}}$ for a Simultaneous Dual-Skill Gate per §6.2.
#[pyfunction]
pub fn compute_dual_skill_pool(skill_n1: usize, skill_n2: usize) -> usize {
    satya_engine::compute_dual_skill_pool(skill_n1, skill_n2)
}

/// Evaluates a Lifepath Educational Advancement Roll (`2d20` with $N=2$ pairs against $\text{TN}_{\text{edu}} = 31 - C_{\text{study}} + \text{SQM}$; `lifepaths_and_economy.md` §1.2).
#[pyfunction]
pub fn evaluate_educational_advancement_roll(
    py: Python<'_>,
    dis: i32,
    c_mental: i32,
    aptitude_domain: i32,
    school_quality_modifier_sqm: i32,
    pair1: (i32, i32),
    pair2: (i32, i32),
) -> PyResult<PyJsonDict> {
    let res = satya_engine::evaluate_educational_advancement_roll(
        dis,
        c_mental,
        aptitude_domain,
        school_quality_modifier_sqm,
        [pair1, pair2],
    );
    to_py_object(py, &res)
}

/// Audits a skill unlock attempt against a canonical Lifepath preset (`"mateo_vance"`, `"priya_nair"`, `"amara_okafor"`, or `"linnea_cho"`, `lifepaths_and_economy.md` §2.1–§2.3 & `lifepath_events_hobbies_and_factions.md` §4.4).
#[pyfunction]
pub fn audit_canonical_lifepath_character(
    py: Python<'_>,
    preset_name: &str,
    skill_id: &str,
    target_level: usize,
) -> PyResult<PyJsonDict> {
    let profile = match preset_name.trim().to_ascii_lowercase().as_str() {
        "mateo" | "mateo_vance" => satya_engine::build_mateo_vance_lifepath(),
        "priya" | "priya_nair" | "dr_priya_nair" => satya_engine::build_priya_nair_lifepath(),
        "amara" | "amara_okafor" => satya_engine::build_amara_okafor_lifepath(),
        "linnea" | "linnea_cho" => satya_engine::build_linnea_cho_lifepath(),
        other => {
            return Err(to_py_err(format!(
                "unknown lifepath preset '{other}'; expected 'mateo_vance', 'priya_nair', 'amara_okafor', or 'linnea_cho'"
            )));
        }
    };
    let validation = profile.audit_skill_unlock(skill_id, target_level);
    to_py_object(py, &validation)
}

/// Evaluates a Contested Psyche Friction Check (`psyche_morale_and_social_combat.md` §1.2) and returns a native dict report.
#[pyfunction]
#[pyo3(signature = (trait_code, trait_score, violates_high_pole, dis, has_sere_training, delta_int, delta_ext, player_pairs, gm_pair))]
#[allow(clippy::too_many_arguments)]
pub fn evaluate_psyche_friction_check(
    py: Python<'_>,
    trait_code: PyEnum<satya_engine::PsycheTraitId>,
    trait_score: i32,
    violates_high_pole: bool,
    dis: i32,
    has_sere_training: bool,
    delta_int: i32,
    delta_ext: i32,
    player_pairs: Vec<(i32, i32)>,
    gm_pair: (i32, i32),
) -> PyResult<PyJsonDict> {
    let trait_id = trait_code.0;
    let pole = if violates_high_pole {
        satya_engine::PsycheViolationPole::HighPole
    } else {
        satya_engine::PsycheViolationPole::LowPole
    };
    let params = satya_engine::PsycheFrictionCheckParams {
        trait_id,
        trait_score,
        violated_pole: pole,
        dis,
        has_sere_training,
        delta_int,
        delta_ext,
    };
    let out = satya_engine::evaluate_psyche_friction_roll(&params, &player_pairs, gm_pair);
    to_py_object(py, &out)
}

/// Returns Sarle's uniform-distribution bimodality threshold ($5/9 \approx 0.5556$).
#[pyfunction]
pub fn sarle_bimodal_threshold() -> f64 {
    satya_engine::SARLE_BIMODAL_THRESHOLD
}

pub(crate) fn register_dice_functions(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(sarle_bimodal_threshold, m)?)?;
    m.add_class::<PyDistributionStats>()?;
    m.add_class::<PySignedCascadeResult>()?;
    m.add_class::<PyCascadeStepTrace>()?;
    m.add_class::<PyCascadeRollOutcome>()?;
    m.add_class::<PyCascadeTaskParams>()?;
    m.add_class::<PyContestedCascadeOdds>()?;
    m.add_class::<PyContestedCascadeRollOutcome>()?;
    m.add_class::<PyContestedCascadeTaskParams>()?;
    m.add_class::<PyTaskGateResolution>()?;
    m.add_class::<PyComplementarySynergyResult>()?;
    m.add_class::<PyExtendedProjectStepResult>()?;
    m.add_class::<PyExtendedProjectClock>()?;
    m.add_function(wrap_pyfunction!(normalize_pmf, m)?)?;
    m.add_function(wrap_pyfunction!(compute_stats, m)?)?;
    m.add_function(wrap_pyfunction!(convolve_pmfs, m)?)?;
    m.add_function(wrap_pyfunction!(single_die_pmf, m)?)?;
    m.add_function(wrap_pyfunction!(sum_dice_pool_pmf, m)?)?;
    m.add_function(wrap_pyfunction!(count_successes_pmf, m)?)?;
    m.add_function(wrap_pyfunction!(single_exploding_die_pmf, m)?)?;
    m.add_function(wrap_pyfunction!(exploding_pool_keep_highest_pmf, m)?)?;
    m.add_function(wrap_pyfunction!(order_statistic_pmf, m)?)?;
    m.add_function(wrap_pyfunction!(center_distance_selection_pmf, m)?)?;
    m.add_function(wrap_pyfunction!(median_gated_bimodal_pmf, m)?)?;
    m.add_function(wrap_pyfunction!(multiplicative_pool_pmf, m)?)?;
    m.add_function(wrap_pyfunction!(paired_list_cascade_pmfs, m)?)?;
    m.add_function(wrap_pyfunction!(paired_list_signed_margin_pmfs, m)?)?;
    m.add_function(wrap_pyfunction!(evaluate_cascade_roll, m)?)?;
    m.add_function(wrap_pyfunction!(classify_contested_outcome, m)?)?;
    m.add_function(wrap_pyfunction!(compute_contested_cascade_odds, m)?)?;
    m.add_function(wrap_pyfunction!(compute_lifepath_skill_progression, m)?)?;
    m.add_function(wrap_pyfunction!(compute_social_dissonance_check, m)?)?;
    m.add_function(wrap_pyfunction!(resolve_task_gate_and_tools, m)?)?;
    m.add_function(wrap_pyfunction!(compute_composite_characteristic, m)?)?;
    m.add_function(wrap_pyfunction!(compute_supporting_characteristic_shortfall_penalty, m)?)?;
    m.add_function(wrap_pyfunction!(evaluate_complementary_setup_synergy, m)?)?;
    m.add_function(wrap_pyfunction!(compute_dual_skill_pool, m)?)?;
    m.add_function(wrap_pyfunction!(evaluate_educational_advancement_roll, m)?)?;
    m.add_function(wrap_pyfunction!(audit_canonical_lifepath_character, m)?)?;
    m.add_function(wrap_pyfunction!(evaluate_psyche_friction_check, m)?)?;
    Ok(())
}
