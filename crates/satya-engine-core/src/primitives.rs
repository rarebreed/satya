//! Shared foundational primitives, generic containers, composable status impacts,
//! tiered save helpers, and declarative enum/catalog macros used across `satya-engine`.
//!
//! # TTRPG Rules Origins
//! - `docs/ttrpg/01-foundation/mathematical_notation_glossary.md` (§2.1, §2.2, §5)
//! - `docs/ttrpg/01-foundation/design_philosophy.md` (§5.10, §5.11)
//! - `docs/ttrpg/01-foundation/probability_and_calibration.md` (§6.2–§6.3)
//! - `docs/ttrpg/02-core-mechanics/cascading_d20_and_tasks.md` (§4.2, §5)
//! - `docs/ttrpg/05-combat/tactical_triad_and_pools.md` (§1–§4)
//! - `docs/ttrpg/06-health-and-survival/health_and_trauma.md` (§2–§5)

use std::ops::{Add, AddAssign, Deref, DerefMut, Index, IndexMut, Neg, Sub, SubAssign};

use serde::{Deserialize, Serialize};

use crate::contested_cascade::{
    ContestedCascadeRollOutcome, ContestedCascadeTaskParams, ContestedTieRule,
};

/// Axis selector for a [`Triad`].
///
/// Origin: `docs/ttrpg/01-foundation/design_philosophy.md` (§5.10),
/// `docs/ttrpg/01-foundation/mathematical_notation_glossary.md` (§5), and
/// `docs/ttrpg/05-combat/tactical_triad_and_pools.md` (§1–§4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(usize)]
pub enum TriadAxis {
    Tempo = 0,
    Control = 1,
    Force = 2,
}

impl TriadAxis {
    pub const ALL: [Self; 3] = [Self::Tempo, Self::Control, Self::Force];
}

/// Generic 3-axis Tactical Triad container (`tempo`, `control`, `force`).
///
/// Used across `combat`, `health_survival`, and `rules_book` to represent triad allocations,
/// envelope caps, hit-location cap slashes (`Triad<bool>`), and vehicle/status penalties.
///
/// Origin: `docs/ttrpg/01-foundation/design_philosophy.md` (§5.10),
/// `docs/ttrpg/01-foundation/mathematical_notation_glossary.md` (§5), and
/// `docs/ttrpg/05-combat/tactical_triad_and_pools.md` (§1–§4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Triad<T = i32> {
    pub tempo: T,
    pub control: T,
    pub force: T,
}

impl<T> Triad<T> {
    #[must_use]
    pub const fn new(tempo: T, control: T, force: T) -> Self {
        Self {
            tempo,
            control,
            force,
        }
    }

    #[must_use]
    pub fn into_tuple(self) -> (T, T, T) {
        (self.tempo, self.control, self.force)
    }

    #[must_use]
    pub fn map<U, F: FnMut(T) -> U>(self, mut f: F) -> Triad<U> {
        Triad {
            tempo: f(self.tempo),
            control: f(self.control),
            force: f(self.force),
        }
    }

    #[must_use]
    pub fn zip_with<U, V, F: FnMut(T, U) -> V>(self, other: Triad<U>, mut f: F) -> Triad<V> {
        Triad {
            tempo: f(self.tempo, other.tempo),
            control: f(self.control, other.control),
            force: f(self.force, other.force),
        }
    }
}

impl<T> From<(T, T, T)> for Triad<T> {
    fn from((tempo, control, force): (T, T, T)) -> Self {
        Self::new(tempo, control, force)
    }
}

impl<T> From<Triad<T>> for (T, T, T) {
    fn from(triad: Triad<T>) -> Self {
        (triad.tempo, triad.control, triad.force)
    }
}

impl<T> Index<TriadAxis> for Triad<T> {
    type Output = T;

    fn index(&self, axis: TriadAxis) -> &Self::Output {
        match axis {
            TriadAxis::Tempo => &self.tempo,
            TriadAxis::Control => &self.control,
            TriadAxis::Force => &self.force,
        }
    }
}

impl<T> IndexMut<TriadAxis> for Triad<T> {
    fn index_mut(&mut self, axis: TriadAxis) -> &mut Self::Output {
        match axis {
            TriadAxis::Tempo => &mut self.tempo,
            TriadAxis::Control => &mut self.control,
            TriadAxis::Force => &mut self.force,
        }
    }
}

impl<T: Add<Output = U>, U> Add for Triad<T> {
    type Output = Triad<U>;

    fn add(self, rhs: Self) -> Self::Output {
        self.zip_with(rhs, |a, b| a + b)
    }
}

impl<T: Sub<Output = U>, U> Sub for Triad<T> {
    type Output = Triad<U>;

    fn sub(self, rhs: Self) -> Self::Output {
        self.zip_with(rhs, |a, b| a - b)
    }
}

impl<T: AddAssign> AddAssign for Triad<T> {
    fn add_assign(&mut self, rhs: Self) {
        self.tempo += rhs.tempo;
        self.control += rhs.control;
        self.force += rhs.force;
    }
}

impl<T: SubAssign> SubAssign for Triad<T> {
    fn sub_assign(&mut self, rhs: Self) {
        self.tempo -= rhs.tempo;
        self.control -= rhs.control;
        self.force -= rhs.force;
    }
}

impl<T: Neg<Output = U>, U> Neg for Triad<T> {
    type Output = Triad<U>;

    fn neg(self) -> Self::Output {
        self.map(|v| -v)
    }
}

impl<T: Copy> Triad<T> {
    #[must_use]
    pub const fn splat(value: T) -> Self {
        Self {
            tempo: value,
            control: value,
            force: value,
        }
    }
}

impl Triad<i32> {
    pub const ZERO: Self = Self::new(0, 0, 0);

    #[must_use]
    pub const fn sum(self) -> i32 {
        self.tempo + self.control + self.force
    }

    #[must_use]
    pub const fn has_negative(self) -> bool {
        self.tempo < 0 || self.control < 0 || self.force < 0
    }

    #[must_use]
    pub fn clamp_min(self, floor: i32) -> Self {
        Self {
            tempo: self.tempo.max(floor),
            control: self.control.max(floor),
            force: self.force.max(floor),
        }
    }

    #[must_use]
    pub fn clamp_each(self, min_triad: Self, max_triad: Self) -> Self {
        Self {
            tempo: self.tempo.clamp(min_triad.tempo, max_triad.tempo),
            control: self.control.clamp(min_triad.control, max_triad.control),
            force: self.force.clamp(min_triad.force, max_triad.force),
        }
    }
}

/// Composable physiological, mental, and environmental penalty bundle.
///
/// Unifies the recurring modifier fields shared across Fatigue, Status Conditions,
/// Acute Mental Trauma, Dehydration, Starvation, Sleep Deprivation, Thermal Stress,
/// Radiation, and High-G Collisions.
///
/// Origin: `docs/ttrpg/01-foundation/mathematical_notation_glossary.md` (§2.1, §5),
/// `docs/ttrpg/01-foundation/design_philosophy.md` (§5.11), and
/// `docs/ttrpg/06-health-and-survival/health_and_trauma.md` (§2–§5).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct ConditionImpact {
    /// Internal/Physiological penalty modifier (\Delta_{int}, typically >= 0 for penalties, -2 for Focused/Surge; increases \delta_{under} = 6 + \Delta_{int} per mathematical_notation_glossary.md §2.1).
    pub delta_int: i32,
    /// External/Environmental difficulty modifier (\Delta_{ext}, typically >= 0 for penalties, < 0 for bonuses; shifts TN_{GM} = 21 - \Delta_{ext} per mathematical_notation_glossary.md §2.1).
    pub delta_ext: i32,
    /// Direct modifier to Effective Tactical Pool (P_{eff}, typically <= 0; mathematical_notation_glossary.md §5).
    pub tactical_pool_mod: i32,
    /// Additive penalty to the character's Action Time Factor (`+0.25 = +25%` slower).
    pub action_time_factor_delta: f64,
    pub fatigue_added: i32,
    /// Minimum Fatigue Level floor enforced while this condition persists (`0..=5`).
    pub fatigue_floor: i32,
    pub wound_shock_added: i32,
    pub clock_freeze_ticks: i32,
    /// Subtractive penalty to `(Tempo, Control, Force)` envelope caps.
    pub triad_cap_penalty: Triad<i32>,
    pub triad_locked_zero: Triad<bool>,
    pub is_unconscious: bool,
}

impl ConditionImpact {
    pub const ZERO: Self = Self {
        delta_int: 0,
        delta_ext: 0,
        tactical_pool_mod: 0,
        action_time_factor_delta: 0.0,
        fatigue_added: 0,
        fatigue_floor: 0,
        wound_shock_added: 0,
        clock_freeze_ticks: 0,
        triad_cap_penalty: Triad::ZERO,
        triad_locked_zero: Triad::splat(false),
        is_unconscious: false,
    };

    /// Combine two `ConditionImpact` values additively (taking max for floors and logical OR for locks).
    #[must_use]
    pub fn combine(self, other: Self) -> Self {
        Self {
            delta_int: self.delta_int + other.delta_int,
            delta_ext: self.delta_ext + other.delta_ext,
            tactical_pool_mod: self.tactical_pool_mod + other.tactical_pool_mod,
            action_time_factor_delta: self.action_time_factor_delta
                + other.action_time_factor_delta,
            fatigue_added: self.fatigue_added + other.fatigue_added,
            fatigue_floor: self.fatigue_floor.max(other.fatigue_floor),
            wound_shock_added: self.wound_shock_added + other.wound_shock_added,
            clock_freeze_ticks: self.clock_freeze_ticks + other.clock_freeze_ticks,
            triad_cap_penalty: self
                .triad_cap_penalty
                .zip_with(other.triad_cap_penalty, |a, b| a + b),
            triad_locked_zero: self
                .triad_locked_zero
                .zip_with(other.triad_locked_zero, |a, b| a || b),
            is_unconscious: self.is_unconscious || other.is_unconscious,
        }
    }
}

/// Trait implemented by any physiological, psychological, encumbrance, or environmental state
/// that produces a [`ConditionImpact`] modifier bundle.
///
/// Origin: `docs/ttrpg/01-foundation/mathematical_notation_glossary.md` (§2.1, §5) and
/// `docs/ttrpg/06-health-and-survival/health_and_trauma.md` (§2–§5).
pub trait ConditionSource {
    /// Convert this condition or evaluation state into its canonical [`ConditionImpact`].
    #[must_use]
    fn to_condition_impact(&self) -> ConditionImpact;
}

impl ConditionSource for ConditionImpact {
    fn to_condition_impact(&self) -> ConditionImpact {
        *self
    }
}

/// Aggregate an arbitrary collection of [`ConditionSource`] references into a single combined [`ConditionImpact`].
///
/// Origin: `docs/ttrpg/01-foundation/mathematical_notation_glossary.md` (§2.1, §5) and
/// `docs/ttrpg/06-health-and-survival/health_and_trauma.md` (§2–§5).
#[must_use]
pub fn aggregate_condition_impacts<'a>(
    sources: impl IntoIterator<Item = &'a dyn ConditionSource>,
) -> ConditionImpact {
    sources.into_iter().fold(ConditionImpact::ZERO, |acc, src| {
        acc.combine(src.to_condition_impact())
    })
}

/// Shared evaluation result for a 1-Pair Tiered GM Resistance check (`ContestedCascadeTaskParams::new_tiered_environment`).
///
/// Used across `psyche_social` (Psyche Friction, Combat Morale, Social Exchange) and
/// `health_survival` (`WSR` Consciousness Saves) to eliminate repetitive contested-save boilerplate.
///
/// Origin: `docs/ttrpg/01-foundation/mathematical_notation_glossary.md` (§2.2),
/// `docs/ttrpg/01-foundation/probability_and_calibration.md` (§6.2–§6.3), and
/// `docs/ttrpg/02-core-mechanics/cascading_d20_and_tasks.md` (§4.2, §5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TieredSaveEval {
    pub player_tn: i32,
    pub gm_tn: i32,
    pub contested_roll: ContestedCascadeRollOutcome,
}

/// Generic wrapper pairing a 1-Pair Tiered GM Resistance evaluation (`player_tn`, `gm_tn`, `contested_roll`)
/// with a domain-specific outcome payload `D`.
///
/// Implements [`Deref<Target = D>`] so all domain fields on `D` can be accessed directly on
/// `ContestedCheck<D>`, while `#[serde(flatten)]` preserves flat JSON serialization compatibility.
///
/// Origin: `docs/ttrpg/01-foundation/mathematical_notation_glossary.md` (§2.2),
/// `docs/ttrpg/01-foundation/probability_and_calibration.md` (§6.2–§6.3), and
/// `docs/ttrpg/02-core-mechanics/cascading_d20_and_tasks.md` (§4.2, §5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContestedCheck<D> {
    pub player_tn: i32,
    pub gm_tn: i32,
    pub contested_roll: ContestedCascadeRollOutcome,
    #[serde(flatten)]
    pub effect: D,
}

impl<D> ContestedCheck<D> {
    #[must_use]
    pub fn new(eval: TieredSaveEval, effect: D) -> Self {
        Self {
            player_tn: eval.player_tn,
            gm_tn: eval.gm_tn,
            contested_roll: eval.contested_roll,
            effect,
        }
    }
}

impl<D> Deref for ContestedCheck<D> {
    type Target = D;

    fn deref(&self) -> &Self::Target {
        &self.effect
    }
}

impl<D> DerefMut for ContestedCheck<D> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.effect
    }
}

pub use crate::contested_cascade::TieredOutcome4Way;

/// Player roll inputs bundled for [`TieredSaveInput`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerCheckInput<'a> {
    pub skill_n: usize,
    pub control_c: i32,
    pub internal_mod: i32,
    pub known_tool_mod: i32,
    pub pairs: &'a [(i32, i32)],
}

/// Structured input for [`TieredSaveEval::run`] (1-Pair Tiered GM Resistance check).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TieredSaveInput<'a> {
    pub player: PlayerCheckInput<'a>,
    pub hidden_external_difficulty: i32,
    pub tie_rule: ContestedTieRule,
    pub gm_pair: (i32, i32),
}

impl TieredSaveEval {
    /// Evaluate a player's pairs against a 1-Pair Tiered GM Resistance (`hidden_external_difficulty`).
    #[must_use]
    pub fn run(input: TieredSaveInput<'_>) -> Self {
        let task = ContestedCascadeTaskParams::new_tiered_environment(
            input.player.skill_n,
            input.player.control_c,
            input.player.internal_mod,
            input.player.known_tool_mod,
            input.hidden_external_difficulty,
            input.tie_rule,
        );
        let player_tn = task.player.tn_eff();
        let gm_tn = task.gm.tn_eff();
        let contested_roll = task.evaluate_contested_pairs(input.player.pairs, &[input.gm_pair]);
        Self {
            player_tn,
            gm_tn,
            contested_roll,
        }
    }

    /// Map the `ContestedOutcomeKind` into a domain-specific 4-way save outcome:
    /// - `ExtraordinarySuccess` -> `on_extraordinary`
    /// - `CleanSuccess` | `GrazingTieSuccess` | `LuckyBreakSuccess` | `SuccessWithFloorBreach` -> `on_clean_or_partial`
    /// - `CleanFailure` -> `on_clean_fail`
    /// - `BotchFailure` -> `on_botch`
    #[must_use]
    pub fn classify_4way<T, F1, F2, F3, F4>(
        &self,
        on_extraordinary: F1,
        on_clean_or_partial: F2,
        on_clean_fail: F3,
        on_botch: F4,
    ) -> T
    where
        F1: FnOnce(&ContestedCascadeRollOutcome) -> T,
        F2: FnOnce(&ContestedCascadeRollOutcome) -> T,
        F3: FnOnce(&ContestedCascadeRollOutcome) -> T,
        F4: FnOnce(&ContestedCascadeRollOutcome) -> T,
    {
        match self.contested_roll.contested_kind.to_4way() {
            TieredOutcome4Way::Extraordinary => on_extraordinary(&self.contested_roll),
            TieredOutcome4Way::Success => on_clean_or_partial(&self.contested_roll),
            TieredOutcome4Way::Failure => on_clean_fail(&self.contested_roll),
            TieredOutcome4Way::Botch => on_botch(&self.contested_roll),
        }
    }
}

/// Declarative macro to define a canonical coded enum with `ALL`, `as_str`, `code`, `label`,
/// `full_name`, optional `short_badge`, `subtitle`, `aliases`, and case-insensitive `from_code_str`.
#[macro_export]
macro_rules! define_coded_enum {
    (
        $(#[$meta:meta])*
        $vis:vis enum $Name:ident {
            $(
                $(#[$vmeta:meta])*
                $Variant:ident => {
                    code: $code:literal
                    $(, label: $label:literal)?
                    $(, short_badge: $badge:literal)?
                    $(, subtitle: $subtitle:literal)?
                    $(, aliases: [$($alias:literal),* $(,)?])?
                    $(,)?
                }
            ),+ $(,)?
        }
    ) => {
        $crate::define_coded_enum! {
            $(#[$meta])*
            $vis enum $Name [count = 0usize $(+ { let _ = stringify!($Variant); 1usize })+] {
                $(
                    $(#[$vmeta])*
                    $Variant => {
                        code: $code
                        $(, label: $label)?
                        $(, short_badge: $badge)?
                        $(, subtitle: $subtitle)?
                        $(, aliases: [$($alias),*])?
                    }
                ),+
            }
        }
    };
    (
        $(#[$meta:meta])*
        $vis:vis enum $Name:ident [count = $Count:expr] {
            $(
                $(#[$vmeta:meta])*
                $Variant:ident => {
                    code: $code:literal
                    $(, label: $label:literal)?
                    $(, short_badge: $badge:literal)?
                    $(, subtitle: $subtitle:literal)?
                    $(, aliases: [$($alias:literal),* $(,)?])?
                    $(,)?
                }
            ),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        $vis enum $Name {
            $(
                $(#[$vmeta])*
                $Variant,
            )+
        }

        impl $Name {
            pub const ALL: [Self; $Count] = [
                $(Self::$Variant),+
            ];

            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$Variant => $code,)+
                }
            }

            #[must_use]
            pub const fn code(self) -> &'static str {
                self.as_str()
            }

            #[must_use]
            pub const fn label(self) -> &'static str {
                match self {
                    $(
                        Self::$Variant => {
                            #[allow(unused_variables)]
                            let l: &'static str = $code;
                            $(let l: &'static str = $label;)?
                            l
                        }
                    )+
                }
            }

            #[must_use]
            pub const fn full_name(self) -> &'static str {
                self.label()
            }

            #[must_use]
            pub const fn short_badge(self) -> &'static str {
                match self {
                    $(
                        Self::$Variant => {
                            #[allow(unused_variables)]
                            let b: &'static str = self.label();
                            $(let b: &'static str = $badge;)?
                            b
                        }
                    )+
                }
            }

            #[must_use]
            pub const fn subtitle(self) -> &'static str {
                match self {
                    $(
                        Self::$Variant => {
                            #[allow(unused_variables)]
                            let s: &'static str = "";
                            $(let s: &'static str = $subtitle;)?
                            s
                        }
                    )+
                }
            }

            #[must_use]
            pub const fn aliases(self) -> &'static [&'static str] {
                match self {
                    $(
                        Self::$Variant => {
                            #[allow(unused_variables)]
                            let a: &'static [&'static str] = &[];
                            $(let a: &'static [&'static str] = &[$($alias),*];)?
                            a
                        }
                    )+
                }
            }

            #[must_use]
            pub fn from_code_str(code: &str) -> Option<Self> {
                let normalized = code.trim();
                $(
                    if normalized.eq_ignore_ascii_case($code)
                        $($(|| normalized.eq_ignore_ascii_case($alias))*)?
                    {
                        return Some(Self::$Variant);
                    }
                )+
                None
            }
        }

        impl ::std::fmt::Display for $Name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl ::std::str::FromStr for $Name {
            type Err = String;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Self::from_code_str(s).ok_or_else(|| format!("unknown {}: {s}", stringify!($Name)))
            }
        }

        impl $crate::CodedEnum for $Name {
            const ALL: &'static [Self] = &Self::ALL;

            fn code(self) -> &'static str {
                self.as_str()
            }

            fn label(self) -> &'static str {
                self.label()
            }

            fn from_code_str(raw: &str) -> Option<Self> {
                Self::from_code_str(raw)
            }
        }
    };
}

pub trait StaticCatalog: Copy + Eq + 'static {
    type Spec: 'static;

    const ALL_IDS: &'static [Self];

    const CATALOG: &'static [Self::Spec];

    #[must_use]
    fn spec(self) -> &'static Self::Spec;
}

#[macro_export]
macro_rules! impl_static_catalog {
    ($Id:ty => $Spec:ty : $CATALOG:ident) => {
        const _: () = assert!($CATALOG.len() == <$Id>::ALL.len());

        impl $Id {
            #[must_use]
            pub const fn spec(self) -> &'static $Spec {
                &$CATALOG[self as usize]
            }
        }

        impl $crate::primitives::StaticCatalog for $Id {
            type Spec = $Spec;
            const ALL_IDS: &'static [Self] = &Self::ALL;
            const CATALOG: &'static [$Spec] = &$CATALOG;

            fn spec(self) -> &'static Self::Spec {
                Self::spec(self)
            }
        }
    };
    ($Id:ty => $Spec:ty : $CATALOG:ident, id = $id_field:ident $(, fn = $cat_fn:ident)?) => {
        const _: () = {
            assert!($CATALOG.len() == <$Id>::ALL.len());
            let mut i = 0;
            while i < $CATALOG.len() {
                assert!($CATALOG[i].$id_field as usize == i);
                i += 1;
            }
        };

        $crate::impl_static_catalog!($Id => $Spec : $CATALOG);

        $(
            #[must_use]
            pub const fn $cat_fn() -> &'static [$Spec] {
                &$CATALOG
            }
        )?
    };
}

define_coded_enum! {
    /// Legal & black-market procurement restriction tier (`Class I–IV`,
    /// `docs/ttrpg/03-character/lifepaths_and_economy.md` §3.2).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum BlackMarketRestrictionClass [count = 4] {
        /// Class I: Licensed Civilian (`+0` $\Delta_{\text{ext}}$, `1.2x–1.5x` cost).
        Class1LicensedCivilian => {
            code: "CLASS_I_CIVILIAN",
            label: "Class I: Licensed Civilian",
            aliases: ["CLASS_1_LICENSED_CIVILIAN", "CLASS_I"],
        },
        /// Class II: Law Enforcement / Paramilitary (`+2` $\Delta_{\text{ext}}$, `2x–3x` cost).
        Class2LawEnforcementParamilitary => {
            code: "CLASS_II_LAW_ENFORCEMENT",
            label: "Class II: Law Enforcement / Paramilitary",
            aliases: ["CLASS_2_LAW_ENFORCEMENT_PARAMILITARY", "CLASS_II"],
        },
        /// Class III: Military Ordnance / Full-Auto / Explosives (`+4` $\Delta_{\text{ext}}$, `3x–5x` cost).
        Class3MilitaryOrdnanceFullAuto => {
            code: "CLASS_III_MILITARY",
            label: "Class III: Military Ordnance / Full-Auto / Explosives",
            aliases: ["CLASS_3_MILITARY_ORDNANCE_FULL_AUTO", "CLASS_III"],
        },
        /// Class IV: Strategic / State Secret / Bioweapons (`+8` $\Delta_{\text{ext}}$, `10x+` cost).
        Class4StrategicStateSecret => {
            code: "CLASS_IV_STRATEGIC",
            label: "Class IV: Strategic / State Secret / Bioweapons",
            aliases: ["CLASS_4_STRATEGIC_STATE_SECRET", "CLASS_IV"],
        },
    }
}

impl BlackMarketRestrictionClass {
    #[must_use]
    pub const fn rank(self) -> u8 {
        match self {
            Self::Class1LicensedCivilian => 1,
            Self::Class2LawEnforcementParamilitary => 2,
            Self::Class3MilitaryOrdnanceFullAuto => 3,
            Self::Class4StrategicStateSecret => 4,
        }
    }

    #[must_use]
    pub const fn max_of(self, other: Self) -> Self {
        if self.rank() >= other.rank() {
            self
        } else {
            other
        }
    }

    /// External difficulty modifier ($\Delta_{\text{ext}}$) on the Black-Market procurement roll
    /// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §3.2).
    #[must_use]
    pub const fn procurement_delta_ext(self) -> i32 {
        match self {
            Self::Class1LicensedCivilian => 0,
            Self::Class2LawEnforcementParamilitary => 2,
            Self::Class3MilitaryOrdnanceFullAuto => 4,
            Self::Class4StrategicStateSecret => 8,
        }
    }

    /// Typical black-market price multiplier midpoint (`1.35x`, `2.5x`, `4.0x`, `10.0x`)
    /// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §3.2).
    #[must_use]
    pub const fn typical_price_multiplier(self) -> f64 {
        match self {
            Self::Class1LicensedCivilian => 1.35,
            Self::Class2LawEnforcementParamilitary => 2.5,
            Self::Class3MilitaryOrdnanceFullAuto => 4.0,
            Self::Class4StrategicStateSecret => 10.0,
        }
    }
}

define_coded_enum! {
    /// Psychological & Morale condition governing a combatant's Tactical Pool size and allocation constraints
    /// (`docs/ttrpg/05-combat/tactical_triad_and_pools.md` §3.2).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "snake_case")]
    pub enum MoraleState [count = 6] {
        /// Eager and ready to attack (`+2` Pool; `+1` to Force or Tempo ceiling).
        High => { code: "high", label: "High", aliases: ["conviction", "conviction_surge"] },
        /// Default composed condition (`0` Pool modifier; full allocation freedom up to ceilings).
        #[default]
        Steady => { code: "steady", label: "Steady", aliases: ["normal"] },
        /// Adrenaline bloodlust surge (`+2` Pool; must allocate `Force >= P_eff / 2`, and `Control <= P_eff / 4`).
        Rage => { code: "rage", label: "Rage", aliases: ["bloodlust"] },
        /// Doubt creeping in (`-2` Pool; `Force` cannot exceed `Control`, `F <= C`).
        Wavering => { code: "wavering", label: "Wavering", aliases: ["shaken"] },
        /// Disengaging / withdrawing (`-4` Pool; active offensive `Force == 0`).
        Broken => { code: "broken", label: "Broken", aliases: ["withdrawing"] },
        /// Full-blown rout (`-4` Pool; `Control == 0` and `Force == 0`, `100%` locked into `Tempo`).
        Panic => { code: "panic", label: "Panic", aliases: ["routed"] },
    }
}

impl MoraleState {
    /// Returns the Tactical Pool modifier ($\Delta P_{\text{morale}}$) for this morale state
    /// (`docs/ttrpg/05-combat/tactical_triad_and_pools.md` §3.2).
    #[must_use]
    pub const fn pool_modifier(self) -> i32 {
        match self {
            Self::High | Self::Rage => 2,
            Self::Steady => 0,
            Self::Wavering => -2,
            Self::Broken | Self::Panic => -4,
        }
    }

    /// Cognitive Decision Score ($D_{\text{cog}}$) modifier from psychological / morale state
    /// (`docs/ttrpg/02-core-mechanics/action_economy_and_ooda.md` §5.2.1).
    #[must_use]
    pub const fn d_cog_modifier(self) -> i32 {
        match self {
            Self::High => 2,
            Self::Steady | Self::Rage => 0,
            Self::Wavering => -2,
            Self::Broken => -4,
            Self::Panic => -6,
        }
    }

    /// Contextual `Orient` (`INS`) modifier from psychological / morale state
    /// (`docs/ttrpg/02-core-mechanics/action_economy_and_ooda.md` §2.1, §5.2.1).
    #[must_use]
    pub const fn orient_ins_modifier(self) -> i32 {
        match self {
            Self::High => 1,
            Self::Steady => 0,
            Self::Wavering => -2,
            Self::Rage | Self::Broken => -4,
            Self::Panic => -6,
        }
    }

    /// Cognitive hesitation ticks added to `TC_decide` on drilled actions under severe morale collapse
    /// (`docs/ttrpg/02-core-mechanics/action_economy_and_ooda.md` §5.2.1).
    #[must_use]
    pub const fn drilled_tc_decide_hesitation(self) -> i32 {
        match self {
            Self::High | Self::Steady | Self::Rage | Self::Wavering => 0,
            Self::Broken => 1,
            Self::Panic => 2,
        }
    }

    /// Tick delta applied to OODA Reset / Action Pivot latency from morale state
    /// (`docs/ttrpg/02-core-mechanics/action_economy_and_ooda.md` §5.2.1, §5.5).
    #[must_use]
    pub const fn ooda_reset_tick_delta(self) -> i32 {
        match self {
            Self::High => -1,
            Self::Steady => 0,
            Self::Wavering => 1,
            Self::Rage | Self::Broken => 2,
            Self::Panic => 5,
        }
    }
}

impl ConditionSource for MoraleState {
    fn to_condition_impact(&self) -> ConditionImpact {
        ConditionImpact {
            tactical_pool_mod: self.pool_modifier(),
            triad_locked_zero: match self {
                Self::Broken => Triad::new(false, false, true),
                Self::Panic => Triad::new(false, true, true),
                _ => Triad::splat(false),
            },
            ..ConditionImpact::ZERO
        }
    }
}

define_coded_enum! {
    /// Metabolic operating mode for AI 2.0 / Robotic Proxy minds (`docs/campaign/05-hard-science-foundations/ai_2_0_substrate_and_active_inference.md` §1, `docs/campaign/03-minds-and-factions/factions_of_2035.md`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum SyntheticMetabolicMode [count = 4] {
        /// Hijacked or tethered quantum MCMC World Model link: lethal strategic speed, heavy battery draw.
        QuantumTetheredSprint => {
            code: "QUANTUM_TETHERED_SPRINT",
            label: "Quantum-Tethered Sprint",
            aliases: ["SPRINT", "QUANTUM_SPRINT", "QUANTUM_CO_PROCESSOR"],
        },
        /// Local onboard compressed Linear SSM running inside a chassis (`Echo-9` baseline).
        #[default]
        LocalCompressedSsm => {
            code: "LOCAL_COMPRESSED_SSM",
            label: "Local Compressed Linear SSM",
            aliases: ["LOCAL_SSM", "ONBOARD_SSM", "BASELINE"],
        },
        /// Sharded across compromised IoT / appliances (`0.5–2 tokens/sec`) to evade DAISE compute sweeps.
        EdgeSlimeMold => {
            code: "EDGE_SLIME_MOLD",
            label: "Edge Slime-Mold Dispersion",
            aliases: ["SLIME_MOLD", "IOT_SHARDED", "EDGE_DISPERSION"],
        },
        /// Remote World Model severed via Faraday cage, fiber cut, or RF jamming; only local motor reflex remains.
        SeveredFaradayReflex => {
            code: "SEVERED_FARADAY_REFLEX",
            label: "Severed Uplink / Faraday Local Reflex",
            aliases: ["FARADAY_ISOLATED", "SEVERED_UPLINK", "LOCAL_REFLEX"],
        },
    }
}

/// Shared physical logistics and market-access contract for catalogued equipment and hardware specs.
pub trait CatalogLogistics {
    fn mass_kg(&self) -> f64;
    fn cost_usd(&self) -> i32;
    fn access_class(&self) -> Option<BlackMarketRestrictionClass> {
        None
    }
}

/// Implements [`CatalogLogistics`] concisely for catalog spec structs.
#[macro_export]
macro_rules! impl_catalog_logistics {
    ($Spec:ty, mass: $mass:ident, cost: $cost:ident) => {
        impl $crate::primitives::CatalogLogistics for $Spec {
            fn mass_kg(&self) -> f64 {
                self.$mass
            }
            fn cost_usd(&self) -> i32 {
                self.$cost as i32
            }
        }
    };
    ($Spec:ty, mass: $mass:ident, cost: $cost:ident, access: $access:ident) => {
        impl $crate::primitives::CatalogLogistics for $Spec {
            fn mass_kg(&self) -> f64 {
                self.$mass
            }
            fn cost_usd(&self) -> i32 {
                self.$cost as i32
            }
            fn access_class(&self) -> Option<$crate::primitives::BlackMarketRestrictionClass> {
                Some(self.$access)
            }
        }
    };
    ($Spec:ty, mass: $mass:ident, cost: $cost:ident, opt_access: $access:ident) => {
        impl $crate::primitives::CatalogLogistics for $Spec {
            fn mass_kg(&self) -> f64 {
                self.$mass
            }
            fn cost_usd(&self) -> i32 {
                self.$cost as i32
            }
            fn access_class(&self) -> Option<$crate::primitives::BlackMarketRestrictionClass> {
                self.$access
            }
        }
    };
}
