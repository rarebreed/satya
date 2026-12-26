//! # Melee Combat Postures, Standing + Ground Measure, Effective Reach, Commitment Exposure & Reflexive Openings
//!
//! Canonical Rust implementation of `docs/ttrpg/05-combat/melee_combat.md` (§2.4, §3.3, §3.4, §4):
//! - **Active Combat Postures (`CombatPostureMode`)**: `Disengaging`, `Defensive`, `Neutral`, `Aggressive`,
//!   gated by Psyche & `MoraleState`.
//! - **Unified Standing + Ground Measure Ladder (`MeasureBand`) & `GroundRole`**:
//!   `OutOfMeasure`, `OuterEdge`, `Pocket`, `Clinch`, `GroundNeutral`, `GroundAdvantage`, `GroundDominant`.
//! - **Effective Melee Reach ($R_{\text{eff}}$)**: Combines weapon/technique Reach tier with
//!   `height_reach_edge` (`HGT`), `kin_reach_edge` (`KIN`), and elevation advantage.
//! - **Range-Constrained Technique Legality (`evaluate_technique_measure_legality`)**: Enforces what moves
//!   can fire cleanly, what triggers a `ReachBlitzStopHit`, and what is forbidden in `Clinch` or under `Mount`.
//! - **Commitment Exposure (`compute_commitment_exposure`)**: Separates offensive precision (`Control`)
//!   from `post_action_guard`.
//! - **Openings (*Suki*, `OpeningTier`) & Reflex Counters (`ReflexCounterTrigger`)**: Drives probing,
//!   reflexive cash-in (`TC_decide -> 0`), and punishment of naked Tick-1 aggression.

use serde::{Deserialize, Serialize};

use crate::combat::{MeleeWeaponId, TacticalPoolEnvelope, WeaponGripMode, compute_tactical_pool};
use crate::combat_techniques::{
    CombatDomain, CombatMoveCategory, CombatTechniqueId, TechniqueExchangeContext,
    TechniqueExchangeOutcome, TechniqueTriadEvalParams, TechniqueTriadResolution,
    evaluate_technique_with_triad, resolve_technique_exchange,
};
use crate::martial_styles::{
    MartialStyleDefinition, MartialStyleId, TechniqueAccessStatus, TechniqueSkillAccessResult,
    build_martial_style, evaluate_compiled_style_access, evaluate_preset_style_access,
    style_waives_prone_tempo_penalty,
};
use satya_engine_core::action_economy::ActionTimeFactorParams;
use satya_engine_core::characteristics::{compute_height_reach_edge, compute_kin_reach_edge};
use satya_engine_core::primitives::{MoraleState, Triad};
use satya_engine_core::{define_coded_enum, impl_static_catalog};

define_coded_enum! {
    /// Active close-quarters Combat Posture governing Guard, Root, Engagement bias, and armed Reflex Counters
    /// (`docs/ttrpg/05-combat/melee_combat.md` §3.3).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "snake_case")]
    #[repr(usize)]
    pub enum CombatPostureMode [count = 4] {
        /// **Disengaging**: Breaks distance / escapes pins (`+3` Disengage, `+1` Guard [`0` in Panic], `-1` Root, strikes disallowed).
        Disengaging => {
            code: "disengaging",
            label: "Disengaging",
            aliases: ["retreat", "flee", "withdraw"]
        },
        /// **Defensive**: Tight shell & stamina conservation (`+3` Guard, `+2` Root, `-1` Exertion, `+2` Attack TC, arms Reflex Counter).
        Defensive => {
            code: "defensive",
            label: "Defensive",
            aliases: ["guarded", "shell"]
        },
        /// **Neutral**: Experienced sparrer's default (`+1` Guard, `+2` Probe/Feint Engagement, `0` Exertion on Probes, arms Reflex Counter).
        #[default]
        Neutral => {
            code: "neutral",
            label: "Neutral",
            aliases: ["opportunistic", "probing", "balanced"]
        },
        /// **Aggressive**: Pressing first-strike pressure (`+2` Engage, `-1` Attack TC, `+1` Root, `-2` Guard, `+1` Exertion on Strikes, no Reflex Counter).
        Aggressive => {
            code: "aggressive",
            label: "Aggressive",
            aliases: ["offensive", "pressing"]
        },
    }
}

/// Mechanical modifiers for a [`CombatPostureMode`] (`docs/ttrpg/05-combat/melee_combat.md` §3.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeleePostureSpec {
    pub id: CombatPostureMode,
    pub guard_mod: i32,
    pub root_mod: i32,
    pub engage_mod: i32,
    pub disengage_mod: i32,
    pub probe_feint_bonus: i32,
    pub attack_tc_mod: i32,
    pub exertion_mod: i32,
    pub allows_offensive_strikes: bool,
    pub armed_reflex_counter: bool,
}

/// Canonical 4-Posture mechanical specification table (`docs/ttrpg/05-combat/melee_combat.md` §3.3).
pub const MELEE_POSTURE_SPECS: [MeleePostureSpec; 4] = [
    MeleePostureSpec {
        id: CombatPostureMode::Disengaging,
        guard_mod: 1,
        root_mod: -1,
        engage_mod: -3,
        disengage_mod: 3,
        probe_feint_bonus: 0,
        attack_tc_mod: 2,
        exertion_mod: 0,
        allows_offensive_strikes: false,
        armed_reflex_counter: false,
    },
    MeleePostureSpec {
        id: CombatPostureMode::Defensive,
        guard_mod: 3,
        root_mod: 2,
        engage_mod: -2,
        disengage_mod: 1,
        probe_feint_bonus: 0,
        attack_tc_mod: 2,
        exertion_mod: -1,
        allows_offensive_strikes: true,
        armed_reflex_counter: true,
    },
    MeleePostureSpec {
        id: CombatPostureMode::Neutral,
        guard_mod: 1,
        root_mod: 0,
        engage_mod: 0,
        disengage_mod: 0,
        probe_feint_bonus: 2,
        attack_tc_mod: 0,
        exertion_mod: 0,
        allows_offensive_strikes: true,
        armed_reflex_counter: true,
    },
    MeleePostureSpec {
        id: CombatPostureMode::Aggressive,
        guard_mod: -2,
        root_mod: 1,
        engage_mod: 2,
        disengage_mod: -1,
        probe_feint_bonus: 0,
        attack_tc_mod: -1,
        exertion_mod: 1,
        allows_offensive_strikes: true,
        armed_reflex_counter: false,
    },
];

impl_static_catalog!(CombatPostureMode => MeleePostureSpec : MELEE_POSTURE_SPECS, id = id);

impl CombatPostureMode {
    /// Whether this posture is permitted under the combatant's active [`MoraleState`]
    /// (`docs/ttrpg/05-combat/melee_combat.md` §3.3).
    #[must_use]
    pub const fn is_allowed_under_morale(self, morale: MoraleState) -> bool {
        match morale {
            MoraleState::Rage => matches!(self, Self::Aggressive),
            MoraleState::Panic => matches!(self, Self::Disengaging),
            MoraleState::Broken => matches!(self, Self::Defensive | Self::Disengaging),
            MoraleState::Wavering => {
                matches!(self, Self::Neutral | Self::Defensive | Self::Disengaging)
            }
            MoraleState::High | MoraleState::Steady => true,
        }
    }

    /// Effective passive Guard modifier (`0` during `Panic`, otherwise `self.spec().guard_mod`).
    #[must_use]
    pub const fn effective_guard_mod(self, morale: MoraleState) -> i32 {
        if matches!(morale, MoraleState::Panic) {
            0
        } else {
            self.spec().guard_mod
        }
    }

    /// Recommended AI GM / NPC starting posture derived from `AGG`, `DIS`, and [`MoraleState`].
    #[must_use]
    pub const fn recommended_for_psyche(agg: i32, dis: i32, morale: MoraleState) -> Self {
        match morale {
            MoraleState::Rage => Self::Aggressive,
            MoraleState::Panic => Self::Disengaging,
            MoraleState::Broken => Self::Defensive,
            MoraleState::Wavering => {
                if dis < 10 {
                    Self::Defensive
                } else {
                    Self::Neutral
                }
            }
            MoraleState::High | MoraleState::Steady => {
                if agg >= 14 && dis <= 11 {
                    Self::Aggressive
                } else if agg <= 7 {
                    Self::Defensive
                } else {
                    Self::Neutral
                }
            }
        }
    }

    /// Standalone tick cost to switch posture without folding it into a `Maneuver`
    /// (`1` tick for quick thinkers/veterans $D_{\text{cog}} \ge 14$ or $N \ge 4$, else `2`).
    #[must_use]
    pub const fn standalone_switch_ticks(d_cog: i32, skill_n: usize) -> i32 {
        if d_cog >= 14 || skill_n >= 4 { 1 } else { 2 }
    }
}

define_coded_enum! {
    /// Unified 7-state Standing + Ground Engagement Measure Ladder
    /// (`docs/ttrpg/05-combat/melee_combat.md` §4).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "snake_case")]
    #[repr(usize)]
    pub enum MeasureBand [count = 7] {
        /// Beyond both fighters' melee striking range; must Engage closer or use Maneuver/Ranged.
        OutOfMeasure => { code: "out_of_measure", label: "Out of Measure (Standoff)" },
        /// Long-weapon / Kick / tall-jab perimeter (*Maai*): only strictly longer $R_{\text{eff}}$ threatens cleanly.
        OuterEdge => { code: "outer_edge", label: "Outer Edge (Maai)" },
        /// Standard standing exchange distance where both fighters can strike.
        #[default]
        Pocket => { code: "pocket", label: "Pocket (Exchange Range)" },
        /// Chest-to-chest standing grapple, collar-tie, or Thai plum; kicks disallowed.
        Clinch => { code: "clinch", label: "Clinch (Inside Tie-Up)" },
        /// Symmetric floor position: Open/Closed Guard, Scramble, or *Silat Buaya* low base.
        GroundNeutral => { code: "ground_neutral", label: "Ground Neutral (Guard / Scramble)" },
        /// Dominant grappling pin: Half-Guard, Side Control, Knee-on-Belly.
        GroundAdvantage => { code: "ground_advantage", label: "Ground Advantage (Side Control / Pin)" },
        /// Overwhelming control: Full Mount, Back Control, or Crucifix.
        GroundDominant => { code: "ground_dominant", label: "Ground Dominant (Mount / Back Control)" },
    }
}

impl MeasureBand {
    /// Numeric ladder index (`0..=6`).
    #[must_use]
    pub const fn rank(self) -> usize {
        self as usize
    }

    /// True when the exchange takes place on the ground (`GroundNeutral..=GroundDominant`).
    #[must_use]
    pub const fn is_ground(self) -> bool {
        matches!(
            self,
            Self::GroundNeutral | Self::GroundAdvantage | Self::GroundDominant
        )
    }

    /// True when standing kicks and long weapons (`Reach 3+`) are crowded (`Clinch` or Ground).
    #[must_use]
    pub const fn is_clinch_or_ground(self) -> bool {
        self.rank() >= Self::Clinch.rank()
    }

    /// Advance one step deeper (closing standing Measure or passing guard on the ground).
    #[must_use]
    pub const fn step_engage(self) -> Self {
        match self {
            Self::OutOfMeasure => Self::OuterEdge,
            Self::OuterEdge => Self::Pocket,
            Self::Pocket => Self::Clinch,
            Self::Clinch => Self::GroundNeutral,
            Self::GroundNeutral => Self::GroundAdvantage,
            Self::GroundAdvantage | Self::GroundDominant => Self::GroundDominant,
        }
    }

    /// Create space by stepping one band outward (`GroundNeutral` stands back up into `Pocket`).
    #[must_use]
    pub const fn step_disengage(self) -> Self {
        match self {
            Self::OutOfMeasure | Self::OuterEdge => Self::OutOfMeasure,
            Self::Pocket => Self::OuterEdge,
            Self::Clinch => Self::Pocket,
            Self::GroundNeutral => Self::Pocket,
            Self::GroundAdvantage => Self::GroundNeutral,
            Self::GroundDominant => Self::GroundAdvantage,
        }
    }
}

define_coded_enum! {
    /// Asymmetric role when fighting on the ground (`MeasureBand::is_ground()`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "snake_case")]
    pub enum GroundRole [count = 4] {
        #[default]
        Standing => { code: "standing", label: "Standing" },
        NeutralGround => { code: "neutral_ground", label: "Neutral Ground (Guard / Scramble)" },
        Top => { code: "top", label: "Top (Pinning / Mounted)" },
        Bottom => { code: "bottom", label: "Bottom (Pinned / Mounted)" },
    }
}

define_coded_enum! {
    /// Tactical Opening (*Suki*) tier created by Probing, Feinting, Engagement wins, or Reflex Counters
    /// (`docs/ttrpg/05-combat/melee_combat.md` §3.4).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "snake_case")]
    pub enum OpeningTier [count = 3] {
        /// Opponent's Guard is intact; direct committed strikes face full Guard and Commitment Exposure.
        #[default]
        None => { code: "none", label: "None (Guard Intact)" },
        /// Minor off-balancing or angle (`-1` TC, `-2` $\Delta_{\text{ext}}$, removes Naked penalty).
        Minor => { code: "minor", label: "Minor Opening (-1 TC, -2 Δ_ext)" },
        /// Full *Suki*: trained reflexes take over (`TC_decide -> 0`, `-2` TC, `-4` $\Delta_{\text{ext}}$, halves Exposure).
        Clean => { code: "clean", label: "Clean Opening / Suki (Reflex Cash-In)" },
    }
}

impl OpeningTier {
    #[must_use]
    pub const fn collapses_tc_decide(self) -> bool {
        matches!(self, Self::Clean)
    }

    #[must_use]
    pub const fn tc_reduction(self) -> i32 {
        match self {
            Self::None => 0,
            Self::Minor => 1,
            Self::Clean => 2,
        }
    }

    #[must_use]
    pub const fn delta_ext_bonus(self) -> i32 {
        match self {
            Self::None => 0,
            Self::Minor => -2,
            Self::Clean => -4,
        }
    }

    #[must_use]
    pub const fn halves_exposure(self) -> bool {
        matches!(self, Self::Clean)
    }
}

define_coded_enum! {
    /// Direction of an intentional Engagement footwork or ground-position contest.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "snake_case")]
    pub enum EngagementDirection [count = 2] {
        /// Step closer standing (`OutOfMeasure -> OuterEdge -> Pocket -> Clinch`) or advance ground pin.
        #[default]
        Engage => { code: "engage", label: "Engage (Close / Advance)" },
        /// Create space standing (`Clinch -> Pocket -> OuterEdge -> OutOfMeasure`) or escape ground pin.
        Disengage => { code: "disengage", label: "Disengage (Create Space / Escape)" },
    }
}

define_coded_enum! {
    /// Cause of an armed Reflex Counter / Stop-Hit window (`docs/ttrpg/05-combat/melee_combat.md` §3.4).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum ReflexCounterTrigger [count = 3] {
        /// Shorter fighter blitzed straight across `OuterEdge` against a longer fighter without winning Engagement.
        ReachBlitzStopHit => {
            code: "reach_blitz_stop_hit",
            label: "Reach Blitz Stop-Hit"
        },
        /// Attacker threw a naked committed move (`OpeningTier::None`) against an armed `Neutral`/`Defensive` fighter.
        NakedAttackCounter => {
            code: "naked_attack_counter",
            label: "Naked Attack Reflex Counter"
        },
        /// Attacker whiffed an overextended blow against a higher-Guard defender.
        OverextendedMissCounter => {
            code: "overextended_miss_counter",
            label: "Overextended Miss Counter"
        },
    }
}

// ============================================================================
// Effective Melee Reach (HGT + KIN + Weapon/Technique + Elevation)
// ============================================================================

/// Inputs to [`compute_effective_melee_reach`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EffectiveReachInput {
    /// Height in meters (`1.75 m` baseline; every `0.15 m` shifts `height_reach_edge` by `1`).
    pub hgt_m: f64,
    /// Kinesthesis (`1..=20`, adds `floor((KIN - 10) / 4)`).
    pub kin: i32,
    /// Weapon or unarmed technique Reach tier (`0` Clinch, `1` Punch, `2` Kick/Baton, `3` Longsword, `4` Spear/Staff).
    pub weapon_or_tech_reach_tier: i32,
    /// Vertical height differential (`actor_elevation_m - target_elevation_m`; `>= 1.5 m` grants `+1`).
    pub elevation_diff_m: f64,
}

impl Default for EffectiveReachInput {
    fn default() -> Self {
        Self {
            hgt_m: 1.75,
            kin: 10,
            weapon_or_tech_reach_tier: 1,
            elevation_diff_m: 0.0,
        }
    }
}

/// Effective Reach breakdown combining stature, Kinesthesis, weapon/technique length, and elevation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectiveReachResult {
    pub height_reach_edge: i32,
    pub kin_reach_edge: i32,
    pub elevation_reach_bonus: i32,
    /// Total Effective Reach Index: `(2 * weapon_or_tech_reach_tier) + height_reach_edge + kin_reach_edge + elevation_reach_bonus`.
    pub effective_reach_index: i32,
    /// Reference unarmed `Punch` reach index (`weapon_or_tech_reach_tier = 1`, no elevation).
    pub unarmed_punch_reach_index: i32,
}

/// Computes canonical Effective Melee Reach ($R_{\text{eff}}$) reusing `characteristics.rs` reach helpers.
#[must_use]
pub fn compute_effective_melee_reach(input: EffectiveReachInput) -> EffectiveReachResult {
    let height_reach_edge = compute_height_reach_edge(input.hgt_m);
    let kin_reach_edge = compute_kin_reach_edge(input.kin);
    let elevation_reach_bonus = i32::from(input.elevation_diff_m >= 1.5);
    let tier = input.weapon_or_tech_reach_tier.max(0);
    let effective_reach_index =
        (2 * tier) + height_reach_edge + kin_reach_edge + elevation_reach_bonus;
    let unarmed_punch_reach_index = 2 + height_reach_edge + kin_reach_edge;
    EffectiveReachResult {
        height_reach_edge,
        kin_reach_edge,
        elevation_reach_bonus,
        effective_reach_index,
        unarmed_punch_reach_index,
    }
}

// ============================================================================
// Range-Constrained Technique Legality (MeasureBand + GroundRole + Reach)
// ============================================================================

/// Inputs for [`evaluate_technique_measure_legality`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TechniqueMeasureLegalityInput {
    pub technique: CombatTechniqueId,
    pub measure: MeasureBand,
    pub ground_role: GroundRole,
    pub attacker_tech_reach_index: i32,
    pub defender_outer_reach_index: i32,
    pub weapon_max_reach: i32,
    pub opening_tier: OpeningTier,
}

impl Default for TechniqueMeasureLegalityInput {
    fn default() -> Self {
        Self {
            technique: CombatTechniqueId::Punch,
            measure: MeasureBand::Pocket,
            ground_role: GroundRole::Standing,
            attacker_tech_reach_index: 2,
            defender_outer_reach_index: 2,
            weapon_max_reach: 1,
            opening_tier: OpeningTier::None,
        }
    }
}

/// Outcome of validating whether a technique can execute at the current [`MeasureBand`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TechniqueMeasureLegality {
    pub legal: bool,
    /// True when a shorter-reach Strike/Control attacks across `OuterEdge`, triggering a `ReachBlitzStopHit`.
    pub requires_reach_blitz: bool,
    pub crowding_delta_ext: i32,
    pub positional_delta_ext: i32,
    pub persistent_clean_opening: bool,
    pub reason: Option<String>,
}

/// Validates whether a [`CombatTechniqueId`] is legal in the current [`MeasureBand`] and [`GroundRole`]
/// (`docs/ttrpg/05-combat/melee_combat.md` §4.1).
#[must_use]
pub fn evaluate_technique_measure_legality(
    input: TechniqueMeasureLegalityInput,
) -> TechniqueMeasureLegality {
    let spec = input.technique.spec();
    let is_maneuver_or_intercept = matches!(
        spec.category,
        CombatMoveCategory::Maneuver | CombatMoveCategory::Intercept
    );
    let is_ranged = matches!(
        spec.category,
        CombatMoveCategory::RangedShot | CombatMoveCategory::RangedManeuver
    );

    let mut out = TechniqueMeasureLegality {
        legal: true,
        requires_reach_blitz: false,
        crowding_delta_ext: 0,
        positional_delta_ext: 0,
        persistent_clean_opening: false,
        reason: None,
    };

    if is_ranged {
        return out;
    }

    match input.measure {
        MeasureBand::OutOfMeasure => {
            if !is_maneuver_or_intercept {
                out.legal = false;
                out.reason = Some(format!(
                    "{} is Out of Measure: Engage closer or use Maneuver/Probe first.",
                    input.technique.label()
                ));
            }
        }
        MeasureBand::OuterEdge => {
            if is_maneuver_or_intercept {
                return out;
            }
            if matches!(
                input.technique,
                CombatTechniqueId::HeadButt
                    | CombatTechniqueId::Lock
                    | CombatTechniqueId::Elbow
                    | CombatTechniqueId::Knee
                    | CombatTechniqueId::Throw
                    | CombatTechniqueId::Grab
            ) {
                out.legal = false;
                out.reason = Some(format!(
                    "{} requires Pocket or Clinch distance; cannot execute from Outer Edge.",
                    input.technique.label()
                ));
            } else if input.attacker_tech_reach_index < input.defender_outer_reach_index {
                out.requires_reach_blitz = true;
            }
        }
        MeasureBand::Pocket => {
            if matches!(
                input.technique,
                CombatTechniqueId::HeadButt | CombatTechniqueId::Lock
            ) {
                out.legal = false;
                out.reason = Some(format!(
                    "{} requires Clinch or Ground distance; cannot execute from Pocket.",
                    input.technique.label()
                ));
            }
        }
        MeasureBand::Clinch => {
            if input.technique == CombatTechniqueId::Kick {
                out.legal = false;
                out.reason =
                    Some("Kick is disallowed in Clinch (no room to extend leg).".to_string());
            } else if input.technique == CombatTechniqueId::Swing && input.weapon_max_reach >= 3 {
                out.legal = false;
                out.reason = Some(
                    "Long weapon (Reach 3+) cannot Swing in Clinch; use short Thrust or Escape."
                        .to_string(),
                );
            } else if input.weapon_max_reach >= 3 && !is_maneuver_or_intercept {
                out.crowding_delta_ext = 4;
            }
        }
        MeasureBand::GroundNeutral => {
            if matches!(
                input.technique,
                CombatTechniqueId::Kick | CombatTechniqueId::Takedown
            ) {
                out.legal = false;
                out.reason = Some(format!(
                    "{} is disallowed on the ground.",
                    input.technique.label()
                ));
            } else if input.weapon_max_reach >= 3 && !is_maneuver_or_intercept {
                out.legal = false;
                out.reason = Some(
                    "Long melee weapons (Reach 3+) cannot be wielded effectively on the ground."
                        .to_string(),
                );
            }
        }
        MeasureBand::GroundAdvantage => {
            if matches!(
                input.technique,
                CombatTechniqueId::Kick | CombatTechniqueId::Takedown
            ) {
                out.legal = false;
                out.reason = Some(format!(
                    "{} is disallowed on the ground.",
                    input.technique.label()
                ));
            } else if input.weapon_max_reach >= 3 && !is_maneuver_or_intercept {
                out.legal = false;
                out.reason = Some(
                    "Long melee weapons (Reach 3+) cannot be wielded effectively on the ground."
                        .to_string(),
                );
            } else {
                match input.ground_role {
                    GroundRole::Top => out.positional_delta_ext = -2,
                    GroundRole::Bottom => {
                        out.positional_delta_ext = 2;
                        let allowed_bottom = is_maneuver_or_intercept
                            || matches!(
                                input.technique,
                                CombatTechniqueId::Grab
                                    | CombatTechniqueId::Trap
                                    | CombatTechniqueId::Push
                            )
                            || (input.technique == CombatTechniqueId::Lock
                                && input.opening_tier != OpeningTier::None);
                        if !allowed_bottom {
                            out.legal = false;
                            out.reason = Some(format!(
                                "{} is blocked from bottom of Ground Advantage without escaping or earning a Counter-Opening.",
                                input.technique.label()
                            ));
                        }
                    }
                    GroundRole::Standing | GroundRole::NeutralGround => {}
                }
            }
        }
        MeasureBand::GroundDominant => {
            if matches!(
                input.technique,
                CombatTechniqueId::Kick | CombatTechniqueId::Takedown
            ) {
                out.legal = false;
                out.reason = Some(format!(
                    "{} is disallowed on the ground.",
                    input.technique.label()
                ));
            } else if input.weapon_max_reach >= 3 && !is_maneuver_or_intercept {
                out.legal = false;
                out.reason = Some(
                    "Long melee weapons (Reach 3+) cannot be wielded effectively on the ground."
                        .to_string(),
                );
            } else {
                match input.ground_role {
                    GroundRole::Top => {
                        out.positional_delta_ext = -4;
                        out.persistent_clean_opening = true;
                    }
                    GroundRole::Bottom => {
                        out.positional_delta_ext = 4;
                        let allowed_bottom = is_maneuver_or_intercept
                            || matches!(
                                input.technique,
                                CombatTechniqueId::Trap | CombatTechniqueId::Push
                            );
                        if !allowed_bottom {
                            out.legal = false;
                            out.reason = Some(format!(
                                "{} is disallowed from bottom of Mount/Back Control until Escape downgrades position.",
                                input.technique.label()
                            ));
                        }
                    }
                    GroundRole::Standing | GroundRole::NeutralGround => {}
                }
            }
        }
    }

    out
}

// ============================================================================
// Commitment Exposure (Decoupling Attack Precision from Post-Action Guard)
// ============================================================================

/// Base structural commitment penalty for throwing a technique (`0` for Maneuvers/Intercepts, `1..=3` for Strikes/Controls).
#[must_use]
pub const fn technique_base_commitment(technique: CombatTechniqueId) -> i32 {
    match technique {
        CombatTechniqueId::Block
        | CombatTechniqueId::Parry
        | CombatTechniqueId::Counter
        | CombatTechniqueId::Feint
        | CombatTechniqueId::Dodge
        | CombatTechniqueId::Escape
        | CombatTechniqueId::Probe
        | CombatTechniqueId::Root
        | CombatTechniqueId::SnapShot
        | CombatTechniqueId::CombatSightedShot
        | CombatTechniqueId::DeliberateAimedShot
        | CombatTechniqueId::ControlledDoubleTapBurst
        | CombatTechniqueId::SuppressiveFullAuto
        | CombatTechniqueId::BraceWeapon
        | CombatTechniqueId::CoverPeekSlicePie
        | CombatTechniqueId::BoundingShootOnMove
        | CombatTechniqueId::OverwatchHoldSector => 0,
        CombatTechniqueId::Elbow
        | CombatTechniqueId::Thrust
        | CombatTechniqueId::HeadButt
        | CombatTechniqueId::Grab
        | CombatTechniqueId::Trap => 1,
        CombatTechniqueId::Punch
        | CombatTechniqueId::Knee
        | CombatTechniqueId::Push
        | CombatTechniqueId::Disarm
        | CombatTechniqueId::Lock => 2,
        CombatTechniqueId::Kick
        | CombatTechniqueId::Swing
        | CombatTechniqueId::Takedown
        | CombatTechniqueId::Throw => 3,
    }
}

/// Inputs for [`compute_commitment_exposure`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitmentExposureInput {
    pub technique: CombatTechniqueId,
    pub control_allocated: i32,
    pub force_allocated: i32,
    pub neutral_baseline_b: i32,
    pub tech_guard_mod: i32,
    pub weapon_guard_bonus: i32,
    pub posture_guard_mod: i32,
    pub opening_tier: OpeningTier,
    pub is_against_poised_opponent: bool,
    pub style_improvised_exposure: i32,
}

/// Commitment Exposure breakdown separating offensive precision (`Control`) from `post_action_guard`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitmentExposureResult {
    pub base_commitment: i32,
    pub force_overextension: i32,
    pub naked_attack_penalty: i32,
    pub total_exposure: i32,
    /// Guard remaining after throwing the technique (`max(0, EffectiveGuard - total_exposure)`).
    pub post_action_guard: i32,
}

/// Computes `total_exposure` and `post_action_guard` (`docs/ttrpg/05-combat/melee_combat.md` §2.4).
#[must_use]
pub fn compute_commitment_exposure(input: CommitmentExposureInput) -> CommitmentExposureResult {
    let base_commitment = technique_base_commitment(input.technique);
    let effective_guard = (input.control_allocated
        + input.tech_guard_mod
        + input.weapon_guard_bonus
        + input.posture_guard_mod)
        .max(0);

    if base_commitment == 0 {
        return CommitmentExposureResult {
            base_commitment: 0,
            force_overextension: 0,
            naked_attack_penalty: 0,
            total_exposure: 0,
            post_action_guard: effective_guard,
        };
    }

    let force_overextension = (input.force_allocated - input.neutral_baseline_b).max(0);
    let naked_attack_penalty =
        if input.is_against_poised_opponent && input.opening_tier == OpeningTier::None {
            2
        } else {
            0
        };
    let raw = base_commitment
        + force_overextension
        + naked_attack_penalty
        + input.style_improvised_exposure.max(0);
    let total_exposure = if input.opening_tier.halves_exposure() {
        raw / 2
    } else {
        raw
    };
    let post_action_guard = (effective_guard - total_exposure).max(0);

    CommitmentExposureResult {
        base_commitment,
        force_overextension,
        naked_attack_penalty,
        total_exposure,
        post_action_guard,
    }
}

// ============================================================================
// Engagement Contests (Engage / Disengage Standing & Ground Positions)
// ============================================================================

/// Inputs for [`resolve_engagement_contest`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngagementContestParams {
    pub direction: EngagementDirection,
    pub current_measure: MeasureBand,
    pub attacker_triad: Triad<i32>,
    pub defender_triad: Triad<i32>,
    pub attacker_posture: CombatPostureMode,
    pub defender_posture: CombatPostureMode,
    pub attacker_reach_index: i32,
    pub defender_reach_index: i32,
    pub defender_has_keep_out_weapon: bool,
    pub defender_cornered: bool,
    pub attacker_net_successes: i32,
}

/// Outcome of an intentional Engagement footwork or ground-position contest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngagementContestOutcome {
    pub shifted: bool,
    pub new_measure: MeasureBand,
    pub attacker_score: i32,
    pub defender_score: i32,
    pub margin: i32,
    pub cornered_evasion_penalty: i32,
    pub opening_earned: OpeningTier,
    pub summary: String,
}

/// Resolves an Engagement (Engage closer / pass guard vs. Disengage / escape) positioning beat
/// (`docs/ttrpg/05-combat/melee_combat.md` §3.3, §4).
#[must_use]
pub fn resolve_engagement_contest(params: EngagementContestParams) -> EngagementContestOutcome {
    if params.direction == EngagementDirection::Disengage
        && params.defender_cornered
        && matches!(
            params.current_measure,
            MeasureBand::Pocket | MeasureBand::Clinch
        )
    {
        return EngagementContestOutcome {
            shifted: false,
            new_measure: params.current_measure,
            attacker_score: 0,
            defender_score: 0,
            margin: -2,
            cornered_evasion_penalty: 2,
            opening_earned: OpeningTier::None,
            summary: format!(
                "Cornered against wall/ropes: cannot Disengage from {}; -2 evasive mobility.",
                params.current_measure.label()
            ),
        };
    }

    let att_spec = params.attacker_posture.spec();
    let def_spec = params.defender_posture.spec();
    let att_dir_mod = match params.direction {
        EngagementDirection::Engage => att_spec.engage_mod,
        EngagementDirection::Disengage => att_spec.disengage_mod,
    };
    let attacker_score = params.attacker_triad.tempo.max(0)
        + params.attacker_triad.control.max(0)
        + att_dir_mod
        + (params.attacker_net_successes.max(0) * 2);

    let reach_hold_bonus = if params.direction == EngagementDirection::Engage
        && !params.current_measure.is_ground()
        && params.defender_reach_index > params.attacker_reach_index
    {
        (params.defender_reach_index - params.attacker_reach_index)
            + i32::from(params.defender_has_keep_out_weapon) * 2
    } else {
        0
    };
    let ground_pin_root_bonus =
        if params.direction == EngagementDirection::Disengage && params.current_measure.is_ground()
        {
            params.defender_triad.force.max(0) / 2
        } else {
            0
        };
    let def_counter_bias = match params.direction {
        EngagementDirection::Engage => def_spec.disengage_mod.max(0),
        EngagementDirection::Disengage => def_spec.engage_mod.max(0),
    };
    let defender_score = params.defender_triad.tempo.max(0)
        + params.defender_triad.control.max(0)
        + reach_hold_bonus
        + ground_pin_root_bonus
        + def_counter_bias;

    let margin = attacker_score - defender_score;
    let shifted = margin > 0;
    let new_measure = if shifted {
        match params.direction {
            EngagementDirection::Engage => params.current_measure.step_engage(),
            EngagementDirection::Disengage => params.current_measure.step_disengage(),
        }
    } else {
        params.current_measure
    };
    let opening_earned = if margin >= 4 {
        OpeningTier::Clean
    } else if margin >= 2 {
        OpeningTier::Minor
    } else {
        OpeningTier::None
    };

    let summary = if shifted {
        format!(
            "{} won ({} -> {}, margin +{margin}, Opening: {})",
            params.direction.label(),
            params.current_measure.label(),
            new_measure.label(),
            opening_earned.label()
        )
    } else {
        format!(
            "{} held at {} (margin {margin})",
            params.direction.label(),
            params.current_measure.label()
        )
    };

    EngagementContestOutcome {
        shifted,
        new_measure,
        attacker_score,
        defender_score,
        margin,
        cornered_evasion_penalty: 0,
        opening_earned,
        summary,
    }
}

// ============================================================================
// Reflex Counter / Stop-Hit Window Evaluator
// ============================================================================

/// Inputs for [`evaluate_reflex_counter_window`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReflexCounterInput {
    pub reach_blitz: bool,
    pub is_naked_attack: bool,
    pub attack_succeeded: bool,
    pub attacker_net_successes: i32,
    pub attacker_commitment_exposure: i32,
    pub attacker_post_action_guard: i32,
    pub defender_effective_guard: i32,
    pub defender_posture: CombatPostureMode,
    pub defender_technique: CombatTechniqueId,
}

/// Reflex Counter / Stop-Hit outcome triggered by Reach Blitzes, Naked Attacks, or Whiffs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReflexCounterWindow {
    pub triggered: bool,
    pub trigger: Option<ReflexCounterTrigger>,
    pub counter_opening: OpeningTier,
    pub counter_tc_decide_override: Option<i32>,
    pub counter_tc_reduction: i32,
    pub interrupts_before_impact: bool,
    pub summary: String,
}

/// Evaluates whether the defender earns an immediate Reflex Counter / Stop-Hit window
/// (`docs/ttrpg/05-combat/melee_combat.md` §3.4).
#[must_use]
pub fn evaluate_reflex_counter_window(input: ReflexCounterInput) -> ReflexCounterWindow {
    if input.reach_blitz {
        return ReflexCounterWindow {
            triggered: true,
            trigger: Some(ReflexCounterTrigger::ReachBlitzStopHit),
            counter_opening: OpeningTier::Clean,
            counter_tc_decide_override: Some(0),
            counter_tc_reduction: 2,
            interrupts_before_impact: true,
            summary: "Reach Blitz Stop-Hit! Shorter attacker crossed Outer Edge naked -> Defender gains Clean Counter-Opening (TC_decide=0, -2 TC).".to_string(),
        };
    }

    let armed = input.defender_posture.spec().armed_reflex_counter;
    let guard_gap = input.defender_effective_guard - input.attacker_post_action_guard;

    if input.is_naked_attack && armed {
        if !input.attack_succeeded {
            return ReflexCounterWindow {
                triggered: true,
                trigger: Some(ReflexCounterTrigger::NakedAttackCounter),
                counter_opening: OpeningTier::Clean,
                counter_tc_decide_override: Some(0),
                counter_tc_reduction: 2,
                interrupts_before_impact: false,
                summary: "Naked Attack Defeated! Poised defender earns Clean Reflex Counter-Opening (TC_decide=0, -2 TC).".to_string(),
            };
        }
        if input.attacker_net_successes == 1
            && input.attacker_commitment_exposure >= 4
            && guard_gap > 0
        {
            return ReflexCounterWindow {
                triggered: true,
                trigger: Some(ReflexCounterTrigger::NakedAttackCounter),
                counter_opening: OpeningTier::Minor,
                counter_tc_decide_override: Some(0),
                counter_tc_reduction: 1,
                interrupts_before_impact: false,
                summary: "Check-Counter Window! Overexposed naked graze leaves line open -> Defender gains Minor Reflex Counter-Opening (-1 TC).".to_string(),
            };
        }
    }

    if !input.attack_succeeded && guard_gap > 0 {
        let clean = guard_gap >= 4 || input.defender_technique == CombatTechniqueId::Parry;
        let opening = if clean {
            OpeningTier::Clean
        } else {
            OpeningTier::Minor
        };
        return ReflexCounterWindow {
            triggered: true,
            trigger: Some(ReflexCounterTrigger::OverextendedMissCounter),
            counter_opening: opening,
            counter_tc_decide_override: if clean { Some(0) } else { None },
            counter_tc_reduction: opening.tc_reduction(),
            interrupts_before_impact: false,
            summary: format!(
                "Overextended Miss Counter ({}) -> Defender gains {} Counter-Opening.",
                input.defender_technique.label(),
                opening.label()
            ),
        };
    }

    ReflexCounterWindow {
        triggered: false,
        trigger: None,
        counter_opening: OpeningTier::None,
        counter_tc_decide_override: None,
        counter_tc_reduction: 0,
        interrupts_before_impact: false,
        summary: "No Reflex Counter window opened.".to_string(),
    }
}

// ============================================================================
// Unified Stateful Melee Beat Resolver
// ============================================================================

/// Combatant snapshot for a single beat in [`resolve_melee_engagement_beat`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MeleeBeatCombatant {
    pub envelope: TacticalPoolEnvelope,
    pub posture: CombatPostureMode,
    pub technique: CombatTechniqueId,
    pub alloc: Triad<i32>,
    pub skill_level_n: usize,
    pub hgt_m: f64,
    pub weapon_reach_tier: i32,
    pub weapon_base_tc: i32,
    pub weapon_pow_mult: f64,
    pub weapon_guard_bonus: i32,
    pub weapon_block_bonus: i32,
    pub weapon_has_keep_out: bool,
    pub armor_dr: i32,
    pub elevation_m: f64,
    pub styles: Vec<(MartialStyleId, usize)>,
    pub weapon_id: Option<MeleeWeaponId>,
    pub weapon_grip: Option<WeaponGripMode>,
    pub custom_styles: Vec<(MartialStyleDefinition, usize)>,
}

impl Default for MeleeBeatCombatant {
    fn default() -> Self {
        let envelope = compute_tactical_pool(&Default::default());
        let b = envelope.neutral_baseline_b;
        Self {
            envelope,
            posture: CombatPostureMode::Neutral,
            technique: CombatTechniqueId::Punch,
            alloc: Triad::new(b, b, b),
            skill_level_n: 3,
            hgt_m: 1.75,
            weapon_reach_tier: 1,
            weapon_base_tc: 0,
            weapon_pow_mult: 1.0,
            weapon_guard_bonus: 0,
            weapon_block_bonus: 0,
            weapon_has_keep_out: false,
            armor_dr: 0,
            elevation_m: 0.0,
            styles: Vec::new(),
            weapon_id: None,
            weapon_grip: None,
            custom_styles: Vec::new(),
        }
    }
}

/// Context and inputs for [`resolve_melee_engagement_beat`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MeleeEngagementBeatParams {
    pub measure: MeasureBand,
    pub attacker_ground_role: GroundRole,
    pub attacker_opening: OpeningTier,
    pub attacker_net_successes: i32,
    pub defender_cornered: bool,
    pub attacker: MeleeBeatCombatant,
    pub defender: MeleeBeatCombatant,
}

impl Default for MeleeEngagementBeatParams {
    fn default() -> Self {
        Self {
            measure: MeasureBand::Pocket,
            attacker_ground_role: GroundRole::Standing,
            attacker_opening: OpeningTier::None,
            attacker_net_successes: 1,
            defender_cornered: false,
            attacker: MeleeBeatCombatant::default(),
            defender: MeleeBeatCombatant {
                technique: CombatTechniqueId::Parry,
                ..Default::default()
            },
        }
    }
}

/// Complete stateful output of one Melee Engagement Beat (`docs/ttrpg/05-combat/melee_combat.md` §1–§4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeleeEngagementBeatOutcome {
    pub legal: bool,
    pub legality_violations: Vec<String>,
    pub attacker_effective_reach: i32,
    pub defender_effective_reach: i32,
    pub attacker_resolution: TechniqueTriadResolution,
    pub defender_resolution: TechniqueTriadResolution,
    pub exchange: TechniqueExchangeOutcome,
    pub new_measure: MeasureBand,
    pub attacker_next_opening: OpeningTier,
    pub defender_counter_opening: OpeningTier,
    pub attacker_exertion_delta: i32,
    pub defender_exertion_delta: i32,
    pub summary: String,
}

fn effective_combatant_reach_tier(c: &MeleeBeatCombatant) -> i32 {
    let spec = c.technique.spec();
    if matches!(
        spec.category,
        CombatMoveCategory::Intercept | CombatMoveCategory::Maneuver
    ) || matches!(
        c.technique,
        CombatTechniqueId::Thrust | CombatTechniqueId::Swing
    ) || !spec.allowed_unarmed
    {
        c.weapon_reach_tier.clamp(1, 4)
    } else {
        spec.max_reach
    }
}

fn combatant_effective_reach_index(
    c: &MeleeBeatCombatant,
    other_elevation_m: f64,
    reach_tier: i32,
) -> i32 {
    let kin_edge = c.envelope.unarmed_reach_index - 2 - c.envelope.height_reach_edge;
    let hgt_edge = compute_height_reach_edge(c.hgt_m);
    let elev_bonus = i32::from(c.elevation_m - other_elevation_m >= 1.5);
    (2 * reach_tier.max(0)) + hgt_edge + kin_edge + elev_bonus
}

fn combatant_domain(c: &MeleeBeatCombatant) -> CombatDomain {
    let spec = c.technique.spec();
    if matches!(
        c.technique,
        CombatTechniqueId::Thrust | CombatTechniqueId::Swing
    ) || !spec.allowed_unarmed
        || ((c.weapon_id.is_some() || c.weapon_reach_tier >= 2) && spec.allowed_armed_melee)
    {
        CombatDomain::ArmedMelee
    } else {
        CombatDomain::UnarmedMartialArts
    }
}

fn select_best_style_access(
    iter: impl IntoIterator<Item = TechniqueSkillAccessResult>,
) -> Option<TechniqueSkillAccessResult> {
    let rank = |r: &TechniqueSkillAccessResult| -> (u8, i32) {
        let tier = match r.status {
            TechniqueAccessStatus::Unlocked => 0,
            TechniqueAccessStatus::ImprovisedPenalty => 1,
            TechniqueAccessStatus::LockedRequiresTraining => 2,
        };
        (tier, r.delta_ext_penalty + r.tc_act_penalty)
    };
    iter.into_iter().min_by_key(rank)
}

fn resolve_combatant_style_access(c: &MeleeBeatCombatant) -> Option<TechniqueSkillAccessResult> {
    if !c.custom_styles.is_empty() {
        return select_best_style_access(c.custom_styles.iter().map(|(def, n)| {
            let compiled = build_martial_style(def);
            evaluate_compiled_style_access(&compiled, *n, c.technique, c.weapon_id, c.weapon_grip)
        }));
    }
    select_best_style_access(c.styles.iter().map(|(s, n)| {
        evaluate_preset_style_access(*s, *n, c.technique, c.weapon_id, c.weapon_grip)
    }))
}

fn combatant_waives_prone(c: &MeleeBeatCombatant, measure: MeasureBand) -> bool {
    if !matches!(
        measure,
        MeasureBand::GroundNeutral | MeasureBand::GroundAdvantage
    ) {
        return false;
    }
    c.styles
        .iter()
        .any(|(s, _)| style_waives_prone_tempo_penalty(*s, measure))
        || c.custom_styles
            .iter()
            .any(|(def, _)| build_martial_style(def).ground_trained)
}

/// Resolves one full melee beat with Posture, Standing/Ground Measure, Effective Reach,
/// Martial Style Access, Commitment Exposure, and Reflexive Openings.
#[must_use]
pub fn resolve_melee_engagement_beat(
    params: &MeleeEngagementBeatParams,
) -> MeleeEngagementBeatOutcome {
    let att_wpn_eff = params
        .attacker
        .weapon_id
        .and_then(|wid| wid.spec().resolve_for_grip(params.attacker.weapon_grip).ok());
    let def_wpn_eff = params
        .defender
        .weapon_id
        .and_then(|wid| wid.spec().resolve_for_grip(params.defender.weapon_grip).ok());

    let att_reach_tier_base = att_wpn_eff.map_or(params.attacker.weapon_reach_tier, |w| w.max_reach);
    let def_reach_tier_base = def_wpn_eff.map_or(params.defender.weapon_reach_tier, |w| w.max_reach);

    let att_tech_tier = if att_wpn_eff.is_some()
        && (matches!(
            params.attacker.technique.spec().category,
            CombatMoveCategory::Intercept | CombatMoveCategory::Maneuver
        ) || matches!(
            params.attacker.technique,
            CombatTechniqueId::Thrust | CombatTechniqueId::Swing
        ) || !params.attacker.technique.spec().allowed_unarmed)
    {
        att_reach_tier_base.clamp(1, 4)
    } else {
        effective_combatant_reach_tier(&params.attacker)
    };
    let def_tech_tier = def_reach_tier_base
        .max(effective_combatant_reach_tier(&params.defender))
        .max(1);

    let att_eff_reach = combatant_effective_reach_index(
        &params.attacker,
        params.defender.elevation_m,
        att_tech_tier,
    );
    let def_eff_reach = combatant_effective_reach_index(
        &params.defender,
        params.attacker.elevation_m,
        def_tech_tier,
    );

    let mut legality_violations = Vec::new();
    let att_legality = evaluate_technique_measure_legality(TechniqueMeasureLegalityInput {
        technique: params.attacker.technique,
        measure: params.measure,
        ground_role: params.attacker_ground_role,
        attacker_tech_reach_index: att_eff_reach,
        defender_outer_reach_index: def_eff_reach,
        weapon_max_reach: att_reach_tier_base,
        opening_tier: params.attacker_opening,
    });
    if !att_legality.legal
        && let Some(reason) = &att_legality.reason
    {
        legality_violations.push(reason.clone());
    }

    let att_style_access = resolve_combatant_style_access(&params.attacker);
    if let Some(access) = &att_style_access
        && !access.allowed
        && let Some(reason) = &access.reason
    {
        legality_violations.push(reason.clone());
    }
    let att_waives_prone = combatant_waives_prone(&params.attacker, params.measure);
    let def_waives_prone = combatant_waives_prone(&params.defender, params.measure);

    let effective_opening = if att_legality.persistent_clean_opening {
        OpeningTier::Clean
    } else {
        params.attacker_opening
    };

    let att_domain = combatant_domain(&params.attacker);
    let def_domain = combatant_domain(&params.defender);

    let attacker_resolution = evaluate_technique_with_triad(&TechniqueTriadEvalParams {
        technique: params.attacker.technique,
        domain: att_domain,
        envelope: params.attacker.envelope.clone(),
        alloc: params.attacker.alloc,
        skill_level_n: params.attacker.skill_level_n,
        time_factor_params: ActionTimeFactorParams::default(),
        armed_weapon_base_tc: params.attacker.weapon_base_tc,
        armed_weapon_pow_mult: params.attacker.weapon_pow_mult,
        weapon_guard_bonus: params.attacker.weapon_guard_bonus,
        weapon_block_force_bonus: params.attacker.weapon_block_bonus,
        posture: params.attacker.posture,
        opening_tier: effective_opening,
        is_against_poised_opponent: true,
        martial_style: params.attacker.styles.first().map(|(s, _)| *s),
        style_access_override: att_style_access,
        measure: Some(params.measure),
        ground_role: params.attacker_ground_role,
        waives_ground_prone_penalty: att_waives_prone,
        positional_delta_ext_override: Some(
            att_legality.crowding_delta_ext + att_legality.positional_delta_ext,
        ),
        weapon_id: params.attacker.weapon_id,
        weapon_grip: params.attacker.weapon_grip,
        custom_style: params.attacker.custom_styles.first().map(|(d, _)| d.clone()),
        ..Default::default()
    });

    let def_role = match params.attacker_ground_role {
        GroundRole::Top => GroundRole::Bottom,
        GroundRole::Bottom => GroundRole::Top,
        other => other,
    };
    let def_style_access = resolve_combatant_style_access(&params.defender);
    let defender_resolution = evaluate_technique_with_triad(&TechniqueTriadEvalParams {
        technique: params.defender.technique,
        domain: def_domain,
        envelope: params.defender.envelope.clone(),
        alloc: params.defender.alloc,
        skill_level_n: params.defender.skill_level_n,
        time_factor_params: ActionTimeFactorParams::default(),
        armed_weapon_base_tc: params.defender.weapon_base_tc,
        armed_weapon_pow_mult: params.defender.weapon_pow_mult,
        weapon_guard_bonus: params.defender.weapon_guard_bonus,
        weapon_block_force_bonus: params.defender.weapon_block_bonus,
        posture: params.defender.posture,
        opening_tier: OpeningTier::None,
        is_against_poised_opponent: false,
        martial_style: params.defender.styles.first().map(|(s, _)| *s),
        style_access_override: def_style_access,
        measure: Some(params.measure),
        ground_role: def_role,
        waives_ground_prone_penalty: def_waives_prone,
        weapon_id: params.defender.weapon_id,
        weapon_grip: params.defender.weapon_grip,
        custom_style: params.defender.custom_styles.first().map(|(d, _)| d.clone()),
        ..Default::default()
    });

    let exchange = resolve_technique_exchange(
        &attacker_resolution,
        &defender_resolution,
        &TechniqueExchangeContext {
            attacker_reach: att_tech_tier,
            defender_reach: def_tech_tier,
            in_clinch: params.measure == MeasureBand::Clinch,
            defender_has_keep_out_weapon: def_wpn_eff
                .map_or(params.defender.weapon_has_keep_out, |w| w.has_keep_out_property),
            attacker_net_successes: params.attacker_net_successes,
            defender_armor_dr: params.defender.armor_dr,
            measure: params.measure,
            attacker_posture: params.attacker.posture,
            defender_posture: params.defender.posture,
            opening_tier: effective_opening,
            attacker_reach_index: Some(att_eff_reach),
            defender_reach_index: Some(def_eff_reach),
            defender_cornered: params.defender_cornered,
        },
    );

    let new_measure = if !exchange.attack_succeeded {
        if att_legality.requires_reach_blitz {
            MeasureBand::Pocket
        } else {
            params.measure
        }
    } else if exchange.target_knocked_prone {
        MeasureBand::GroundNeutral
    } else if params.attacker.technique == CombatTechniqueId::Grab
        && !params.measure.is_clinch_or_ground()
    {
        MeasureBand::Clinch
    } else if params.attacker.technique == CombatTechniqueId::Escape
        || (params.attacker.technique == CombatTechniqueId::Push
            && !params.defender_cornered
            && !params.measure.is_ground())
    {
        params.measure.step_disengage()
    } else if att_legality.requires_reach_blitz {
        MeasureBand::Pocket
    } else {
        params.measure
    };

    let attacker_exertion_delta = attacker_resolution.exertion_marks_gained;
    let defender_exertion_delta =
        defender_resolution.exertion_marks_gained - exchange.defender_exertion_recovered;

    let legal = legality_violations.is_empty() && attacker_resolution.valid;
    let summary = format!(
        "{} | Measure: {} -> {} | Next Opening: Att={}, Def={}",
        exchange.outcome_summary,
        params.measure.label(),
        new_measure.label(),
        exchange.attacker_next_opening.label(),
        exchange.counter_opening_awarded.label()
    );

    MeleeEngagementBeatOutcome {
        legal,
        legality_violations,
        attacker_effective_reach: att_eff_reach,
        defender_effective_reach: def_eff_reach,
        attacker_resolution,
        defender_resolution,
        attacker_next_opening: exchange.attacker_next_opening,
        defender_counter_opening: exchange.counter_opening_awarded,
        exchange,
        new_measure,
        attacker_exertion_delta,
        defender_exertion_delta,
        summary,
    }
}
