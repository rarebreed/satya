//! # Engineering, Workshops & Custom Weapon/Armor Design (`07-engineering-and-tech`)
//!
//! Canonical Rust implementation of
//! `docs/ttrpg/07-engineering-and-tech/engineering_and_weapon_design.md`:
//! - **§1 Workshops, Project Clocks & Prototype Quirks**: `WorkshopFacilityTier`,
//!   `ProjectClockComplexity`, and `PrototypeQuirkId`.
//! - **§2 Custom Firearm & Ammunition Designer**: `BulletConstructionKind`,
//!   `build_custom_ammunition_profile`, and `build_custom_firearm_design` wrapping
//!   [`satya_engine_combat::ballistics::evaluate_granular_firearm_ballistics`] with zero duplicate physics math.
//! - **§3 Custom Melee Weapon & Body Armor Designer**: `evaluate_custom_melee_design`
//!   and `evaluate_custom_armor_design`.

use serde::{Deserialize, Serialize};
use std::ops::{Deref, DerefMut};

use crate::loadout_carry::CarrySlotKind;
use satya_engine_combat::ballistics::{
    AmmoCaliberId, AmmunitionProfile, BarrelMountingType, CenterOfGravityProfile,
    FirearmActionType, FirearmCategory, GranularBallisticsEvaluation, GranularFirearmSpec,
    MuzzleDeviceType, WeaponFeedType, evaluate_granular_firearm_ballistics,
};
use satya_engine_combat::explosives_and_arsenal::TacticalOpticOrGearId;
use satya_engine_core::primitives::BlackMarketRestrictionClass;
use satya_engine_core::{define_coded_enum, impl_static_catalog};

// ============================================================================
// §1 Workshops, Project Clocks & Prototype Quirks
// ============================================================================

define_coded_enum! {
    /// Workshop or Manufacturing Facility Tier governing machining tolerance ceiling ($\tau_{\max}$),
    /// manufacturing quality ceiling ($Q_{\text{mfg},\max}$), and $\Delta_{\text{tool}}$ modifier
    /// (`docs/ttrpg/07-engineering-and-tech/engineering_and_weapon_design.md` §1.1).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum WorkshopFacilityTier [count = 4] {
        /// Improvised vice, rotary tool, and hand files (`+4` $\Delta_{\text{tool}}$, $\tau_{\max}=-0.5$, $Q_{\text{mfg},\max}=-1$).
        FieldBenchImprovised => {
            code: "FIELD_BENCH",
            label: "Field Bench / Improvised Hand Tools",
            aliases: ["FIELD_BENCH_IMPROVISED", "IMPROVISED"],
        },
        /// Home garage lathe, mill, TIG welder, and 3D printer (`0` $\Delta_{\text{tool}}$, $\tau_{\max}=0.0$, $Q_{\text{mfg},\max}=0$).
        #[default]
        HomeGarageShop => {
            code: "HOME_GARAGE",
            label: "Home Garage Machine Shop",
            aliases: ["HOME_GARAGE_SHOP", "GARAGE"],
        },
        /// Commercial 5-axis CNC, EDM, heat-treat kiln, and clean bench (`-2` $\Delta_{\text{tool}}$, $\tau_{\max}=1.0$, $Q_{\text{mfg},\max}=1$).
        CommercialCncMachineShop => {
            code: "COMMERCIAL_CNC",
            label: "Commercial 5-Axis CNC Machine Shop",
            aliases: ["COMMERCIAL_CNC_MACHINE_SHOP", "CNC_SHOP"],
        },
        /// Aerospace cleanroom, metrology CMM, DMLS metal printer, and RF chamber (`-4` $\Delta_{\text{tool}}$, $\tau_{\max}=1.5$, $Q_{\text{mfg},\max}=2$).
        AerospaceCleanroomLab => {
            code: "AEROSPACE_LAB",
            label: "Aerospace Cleanroom & Metrology Lab",
            aliases: ["AEROSPACE_CLEANROOM_LAB", "CLEANROOM"],
        },
    }
}

/// Complete capability specification for a [`WorkshopFacilityTier`]
/// (`docs/ttrpg/07-engineering-and-tech/engineering_and_weapon_design.md` §1.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkshopFacilityProfile {
    pub id: WorkshopFacilityTier,
    pub name: &'static str,
    pub tool_delta_mod: i32,
    pub max_tolerance_tau: f64,
    pub max_barrel_quality_q: f64,
    pub max_mfg_quality_q: i32,
    pub setup_cost_usd: i32,
}

macro_rules! wf {
    ($id:ident, $name:literal, $tool:expr, $tau:expr, $bbl:expr, $mfg:expr, $cost:expr) => {
        WorkshopFacilityProfile {
            id: WorkshopFacilityTier::$id,
            name: $name,
            tool_delta_mod: $tool,
            max_tolerance_tau: $tau,
            max_barrel_quality_q: $bbl,
            max_mfg_quality_q: $mfg,
            setup_cost_usd: $cost,
        }
    };
}

/// Canonical 4-tier Workshop & Facility catalog.
pub const WORKSHOP_FACILITY_CATALOG: [WorkshopFacilityProfile; 4] = [
    wf!(
        FieldBenchImprovised,
        "Field Bench / Improvised Hand Tools",
        4,
        -0.5,
        -1.0,
        -1,
        400
    ),
    wf!(
        HomeGarageShop,
        "Home Garage Machine Shop",
        0,
        0.0,
        0.0,
        0,
        4500
    ),
    wf!(
        CommercialCncMachineShop,
        "Commercial 5-Axis CNC Machine Shop",
        -2,
        1.0,
        1.0,
        1,
        45000
    ),
    wf!(
        AerospaceCleanroomLab,
        "Aerospace Cleanroom & Metrology Lab",
        -4,
        1.5,
        1.5,
        2,
        450000
    ),
];

impl_static_catalog!(WorkshopFacilityTier => WorkshopFacilityProfile : WORKSHOP_FACILITY_CATALOG, id = id, fn = canonical_workshop_facility_catalog);

define_coded_enum! {
    /// Engineering Extended Project Clock Complexity Tier
    /// (`docs/ttrpg/07-engineering-and-tech/engineering_and_weapon_design.md` §1.2).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum ProjectClockComplexity [count = 4] {
        /// `4` net successes, `2 h` intervals (`1.0×` parts cost): trigger job, glass bedding, rail swap.
        #[default]
        FieldModification => {
            code: "FIELD_MODIFICATION",
            label: "Field Modification / Conversion (4 Successes)",
            aliases: ["MODIFICATION", "MINOR_MOD"],
        },
        /// `8` net successes, `8 h` intervals (`1.35×` parts cost): custom upper, suppressor, armor carrier.
        CustomSubassembly => {
            code: "CUSTOM_SUBASSEMBLY",
            label: "Custom Subassembly / Upper (8 Successes)",
            aliases: ["SUBASSEMBLY"],
        },
        /// `14` net successes, `24 h` intervals (`2.0×` parts cost): ground-up custom firearm or drone.
        FullCustomPrototype => {
            code: "FULL_PROTOTYPE",
            label: "Full Custom Prototype (14 Successes)",
            aliases: ["FULL_CUSTOM_PROTOTYPE", "PROTOTYPE"],
        },
        /// `22` net successes, `72 h` intervals (`3.5×` parts cost): frontier ballistic/neural/stealth architecture.
        NextGenBreakthrough => {
            code: "NEXT_GEN_BREAKTHROUGH",
            label: "Next-Gen R&D Breakthrough (22 Successes)",
            aliases: ["BREAKTHROUGH", "RND"],
        },
    }
}

/// Clock cadence & cost specification for a [`ProjectClockComplexity`] tier.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectClockComplexitySpec {
    pub id: ProjectClockComplexity,
    pub name: &'static str,
    pub target_successes: i32,
    pub interval_hours: i32,
    pub parts_cost_multiplier: f64,
    pub required_skill_n_min: i32,
}

pub const PROJECT_COMPLEXITY_CATALOG: [ProjectClockComplexitySpec; 4] = [
    ProjectClockComplexitySpec {
        id: ProjectClockComplexity::FieldModification,
        name: "Field Modification / Conversion",
        target_successes: 4,
        interval_hours: 2,
        parts_cost_multiplier: 1.0,
        required_skill_n_min: 1,
    },
    ProjectClockComplexitySpec {
        id: ProjectClockComplexity::CustomSubassembly,
        name: "Custom Subassembly / Upper",
        target_successes: 8,
        interval_hours: 8,
        parts_cost_multiplier: 1.35,
        required_skill_n_min: 2,
    },
    ProjectClockComplexitySpec {
        id: ProjectClockComplexity::FullCustomPrototype,
        name: "Full Custom Prototype",
        target_successes: 14,
        interval_hours: 24,
        parts_cost_multiplier: 2.0,
        required_skill_n_min: 3,
    },
    ProjectClockComplexitySpec {
        id: ProjectClockComplexity::NextGenBreakthrough,
        name: "Next-Gen R&D Breakthrough",
        target_successes: 22,
        interval_hours: 72,
        parts_cost_multiplier: 3.5,
        required_skill_n_min: 4,
    },
];

impl_static_catalog!(ProjectClockComplexity => ProjectClockComplexitySpec : PROJECT_COMPLEXITY_CATALOG, id = id, fn = canonical_project_complexity_catalog);

define_coded_enum! {
    /// Hardware prototype quirk acquired from workshop clamping, rushed tolerances, or Floor Breaches
    /// (`docs/ttrpg/07-engineering-and-tech/engineering_and_weapon_design.md` §1.3).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum PrototypeQuirkId [count = 5] {
        /// Chamber requires tuned handloads or match cases; non-match ammo suffers `-1` `Rel`.
        FinickyAmmoTolerance => {
            code: "FINICKY_AMMO",
            label: "Finicky Chamber / Ammo Tolerance (-1 Rel on Bulk Ammo)",
            aliases: ["FINICKY_AMMO_TOLERANCE"],
        },
        /// Rapid fire (>10 rds within 60s) walks POI: `-1` `Acc` until cooled.
        ThermalDriftBarrel => {
            code: "THERMAL_DRIFT",
            label: "Thermal Drift / Harmonics Shift (-1 Acc After Rapid Fire)",
            aliases: ["THERMAL_DRIFT_BARREL"],
        },
        /// Hand-fitted bespoke fasteners; field spare sourcing suffers `+4` $\Delta_{\text{ext}}$.
        ProprietaryPartsOnly => {
            code: "PROPRIETARY_PARTS",
            label: "Proprietary Hand-Fitted Parts (+4 Delta_ext Field Repair)",
            aliases: ["PROPRIETARY_PARTS_ONLY"],
        },
        /// Extra barrel/chassis reinforcement adds `+0.6 kg` mass and `+1` Snap Shot `TC`.
        OverweightForwardBalance => {
            code: "OVERWEIGHT_FORWARD",
            label: "Overweight Forward Balance (+0.6 kg, +1 Snap TC)",
            aliases: ["OVERWEIGHT_FORWARD_BALANCE"],
        },
        /// Lightened sear / unbaffled port adds `+2` `HEA` signature and accidental-discharge risk on Floor Breach.
        HairTriggerOrLoudAction => {
            code: "HAIR_TRIGGER_LOUD",
            label: "Hair-Trigger / Harsh Report (+2 HEA Acoustic Signature)",
            aliases: ["HAIR_TRIGGER_OR_LOUD_ACTION"],
        },
    }
}

define_coded_enum! {
    /// Completed fabrication outcome tier governing Masterwork bonuses vs. Prototype Quirks.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "snake_case")]
    pub enum BuildOutcomeQuality [count = 3] {
        /// Zero Floor Breaches and at least one `Extraordinary` interval on `CommercialCncMachineShop+` (`+1 Q_mfg`).
        MasterworkExtraordinary => {
            code: "masterwork_extraordinary",
            label: "Masterwork Extraordinary (+1)",
            aliases: ["masterwork"],
        },
        /// Clean completion with zero lingering Floor Breaches.
        #[default]
        CleanStandard => {
            code: "clean_standard",
            label: "Clean Standard",
            aliases: ["clean"],
        },
        /// Completed via `PartialSuccess`, `GrazingTie`, or rushed past a Floor Breach (`+Quirk`).
        RushedOrBreached => {
            code: "rushed_or_breached",
            label: "Rushed / Floor Breach (+Quirk)",
            aliases: ["rushed"],
        },
    }
}

/// Applies common [`WorkshopFacilityTier`] + [`BuildOutcomeQuality`] rushed-build quirks and
/// Commercial-CNC+ masterwork eligibility, returning `true` when the masterwork bonus applies.
#[must_use]
pub fn apply_workshop_build_outcome(
    workshop: WorkshopFacilityTier,
    outcome: BuildOutcomeQuality,
    rushed_quirk: PrototypeQuirkId,
    improvised_rushed_proprietary: bool,
    quirks: &mut Vec<PrototypeQuirkId>,
) -> bool {
    if outcome == BuildOutcomeQuality::RushedOrBreached {
        quirks.push(rushed_quirk);
        if improvised_rushed_proprietary && workshop == WorkshopFacilityTier::FieldBenchImprovised {
            quirks.push(PrototypeQuirkId::ProprietaryPartsOnly);
        }
    }
    outcome == BuildOutcomeQuality::MasterworkExtraordinary
        && workshop >= WorkshopFacilityTier::CommercialCncMachineShop
}

/// Shared fabrication parameters (`workshop`, `complexity`, `build_outcome`) embedded across custom gear blueprints.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkshopBuildParams {
    pub workshop: WorkshopFacilityTier,
    pub complexity: ProjectClockComplexity,
    pub build_outcome: BuildOutcomeQuality,
}

// ============================================================================
// §2 Custom Firearm & Ammunition Designer (Wraps `ballistics.rs`)
// ============================================================================

define_coded_enum! {
    /// Custom Bullet & Propellant Load Construction (`docs/ttrpg/07-engineering-and-tech/engineering_and_weapon_design.md` §2.1).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum BulletConstructionKind [count = 6] {
        /// Standard copper-jacketed FMJ ball (`1.0×` expansion, `0` Pen mod, `0.0` $Q_{\text{ammo}}$).
        #[default]
        FmjBall => {
            code: "FMJ_BALL",
            label: "FMJ Full Metal Jacket",
            aliases: ["FMJ"],
        },
        /// Controlled-expansion Jacketed Hollow Point (`1.45×` expansion, `-1` SD Pen, `+0.25` $Q_{\text{ammo}}$).
        HollowPointJhp => {
            code: "HOLLOW_POINT_JHP",
            label: "Jacketed Hollow Point (JHP)",
            aliases: ["JHP"],
        },
        /// Boat-tail Open-Tip Match precision handload (`1.20×` expansion, `+1.0` $Q_{\text{ammo}}$, `1.02×` energy).
        MatchOtm => {
            code: "MATCH_OTM",
            label: "Match Open-Tip BTHP (OTM)",
            aliases: ["OTM", "MATCH"],
        },
        /// Hardened tungsten/steel-core Armor Piercing (`0.85×` expansion, `+2` SD Pen, `+0.5` $Q_{\text{ammo}}$).
        ArmorPiercingAp => {
            code: "ARMOR_PIERCING_AP",
            label: "Hardened Core Armor-Piercing (AP)",
            aliases: ["AP"],
        },
        /// Heavy-for-caliber subsonic charge (`1.10×` expansion, `-1` SD Pen, supersonic->subsonic energy scaling).
        SubsonicHeavy => {
            code: "SUBSONIC_HEAVY",
            label: "Subsonic Heavy Suppressor Load",
            aliases: ["SUBSONIC"],
        },
        /// Hot overpressure `+P` load (`1.15×` expansion, `+1` SD Pen, `1.15×` energy, `-1` chamber wear `Rel`).
        OverpressurePlusP => {
            code: "OVERPRESSURE_PLUS_P",
            label: "Overpressure +P Hot Handload",
            aliases: ["PLUS_P", "OVERPRESSURE"],
        },
    }
}

/// Canonical baseline cartridge physics for all 24 [`AmmoCaliberId`] calibers from `ballistics.rs`.
#[must_use]
pub const fn base_caliber_profile(caliber: AmmoCaliberId) -> AmmunitionProfile {
    *caliber.spec()
}

/// Constructs a custom [`AmmunitionProfile`] by applying [`BulletConstructionKind`] and
/// handload consistency $Q_{\text{ammo}} \in [-1.5, +1.0]$ on top of a baseline caliber.
#[must_use]
pub fn build_custom_ammunition_profile(
    caliber: AmmoCaliberId,
    bullet: BulletConstructionKind,
    handload_quality_q: f64,
) -> AmmunitionProfile {
    let mut profile = base_caliber_profile(caliber);
    let already_subsonic = matches!(
        caliber,
        AmmoCaliberId::Blackout300Subsonic
            | AmmoCaliberId::Subsonic9x39Whisper
            | AmmoCaliberId::Rimfire22Lr
            | AmmoCaliberId::Acp45
    );
    let (exp_mult, pen_delta, e_mult, powder_mult, q_shift, disable_spitzer) = match bullet {
        BulletConstructionKind::FmjBall => (1.0, 0, 1.0, 1.0, 0.0, false),
        BulletConstructionKind::HollowPointJhp => (1.45, -1, 1.0, 1.0, 0.25, true),
        BulletConstructionKind::MatchOtm => (1.20, 0, 1.02, 1.0, 1.0, false),
        BulletConstructionKind::ArmorPiercingAp => (0.85, 2, 1.05, 1.0, 0.5, false),
        BulletConstructionKind::SubsonicHeavy => (
            1.10,
            -1,
            if already_subsonic { 1.0 } else { 0.58 },
            if already_subsonic { 1.0 } else { 0.65 },
            0.25,
            true,
        ),
        BulletConstructionKind::OverpressurePlusP => (1.15, 1, 1.15, 1.12, 0.0, false),
    };
    profile.expansion_factor = (profile.expansion_factor * exp_mult).clamp(0.75, 2.0);
    profile.sectional_density_pen_bonus += pen_delta;
    profile.reference_muzzle_energy_j *= e_mult;
    profile.powder_charge_grains *= powder_mult;
    profile.ammo_quality_q = (handload_quality_q + q_shift).clamp(-1.5, 1.0);
    if disable_spitzer {
        profile.is_spitzer_early_yaw = false;
    }
    profile
}

/// Complete engineering blueprint for a custom-designed firearm
/// (`docs/ttrpg/07-engineering-and-tech/engineering_and_weapon_design.md` §2).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CustomFirearmBlueprint {
    pub name: &'static str,
    pub caliber: AmmoCaliberId,
    pub bullet: BulletConstructionKind,
    pub handload_quality_q: f64,
    pub action_type: FirearmActionType,
    pub feed_type: WeaponFeedType,
    pub capacity_rounds: i32,
    pub barrel_length_cm: f64,
    pub overall_length_cm: f64,
    pub unloaded_weight_kg: f64,
    pub barrel_mounting: BarrelMountingType,
    pub muzzle_device: MuzzleDeviceType,
    pub center_of_gravity: CenterOfGravityProfile,
    pub requested_tolerance_tau: f64,
    pub requested_barrel_quality_q: f64,
    pub requested_mfg_quality_q: i32,
    #[serde(flatten)]
    pub fab: WorkshopBuildParams,
}

impl Deref for CustomFirearmBlueprint {
    type Target = WorkshopBuildParams;
    fn deref(&self) -> &Self::Target {
        &self.fab
    }
}

impl DerefMut for CustomFirearmBlueprint {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.fab
    }
}

/// Evaluated custom firearm build including [`GranularFirearmSpec`], [`GranularBallisticsEvaluation`],
/// workshop clamping/masterwork outcomes, quirks, project clock length, and estimated cost.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CustomFirearmDesignResult {
    pub spec: GranularFirearmSpec,
    pub ballistics: GranularBallisticsEvaluation,
    pub clamped_by_workshop: bool,
    pub masterwork_bonus_applied: bool,
    pub quirks: Vec<PrototypeQuirkId>,
    pub required_gunsmith_n_min: i32,
    pub project_clock_target_successes: i32,
    pub estimated_cost_usd: i32,
    pub access_class: BlackMarketRestrictionClass,
}

/// Evaluates a [`CustomFirearmBlueprint`] at target evaluation distance `eval_range_m`, enforcing
/// [`WorkshopFacilityTier`] limits and calling [`evaluate_granular_firearm_ballistics`].
pub fn build_custom_firearm_design(
    bp: &CustomFirearmBlueprint,
    eval_range_m: f64,
) -> CustomFirearmDesignResult {
    let wf = bp.workshop.spec();
    let comp = bp.complexity.spec();
    let ammo = build_custom_ammunition_profile(bp.caliber, bp.bullet, bp.handload_quality_q);

    let tau_clamped = bp.requested_tolerance_tau.clamp(-1.5, wf.max_tolerance_tau);
    let barrel_q_clamped = bp
        .requested_barrel_quality_q
        .clamp(-2.0, wf.max_barrel_quality_q);
    let mut mfg_q = bp.requested_mfg_quality_q.clamp(-2, wf.max_mfg_quality_q);

    let clamped_by_workshop = bp.requested_tolerance_tau > wf.max_tolerance_tau + 1e-6
        || bp.requested_barrel_quality_q > wf.max_barrel_quality_q + 1e-6
        || bp.requested_mfg_quality_q > wf.max_mfg_quality_q;

    let mut quirks = Vec::new();
    if clamped_by_workshop && bp.requested_tolerance_tau > wf.max_tolerance_tau + 1e-6 {
        quirks.push(PrototypeQuirkId::FinickyAmmoTolerance);
    }
    if apply_workshop_build_outcome(
        bp.workshop,
        bp.build_outcome,
        PrototypeQuirkId::ThermalDriftBarrel,
        true,
        &mut quirks,
    ) {
        mfg_q = (mfg_q + 1).min(2);
    }
    if bp.build_outcome != BuildOutcomeQuality::RushedOrBreached && tau_clamped >= 1.25 {
        quirks.push(PrototypeQuirkId::FinickyAmmoTolerance);
    }

    if bp.bullet == BulletConstructionKind::OverpressurePlusP {
        mfg_q = (mfg_q - 1).max(-2);
    }

    let masterwork_bonus_applied = bp.build_outcome == BuildOutcomeQuality::MasterworkExtraordinary
        && bp.workshop >= WorkshopFacilityTier::CommercialCncMachineShop;

    let cap = bp.capacity_rounds.max(1);
    let extra_mass = if quirks.contains(&PrototypeQuirkId::OverweightForwardBalance) {
        0.6
    } else {
        0.0
    };
    let round_mass_kg = (ammo.bullet_mass_grains * 2.1 + ammo.powder_charge_grains) / 15432.0;
    let mag_overhead_kg = match bp.feed_type {
        WeaponFeedType::BeltFed => 0.45,
        WeaponFeedType::DrumOrHelical => 0.35,
        WeaponFeedType::DetachableBoxMagazine => 0.14,
        _ => 0.0,
    };
    let unloaded_weight_kg = (bp.unloaded_weight_kg.max(0.4) + extra_mass).max(0.4);
    let loaded_weight_kg = unloaded_weight_kg + mag_overhead_kg + round_mass_kg * f64::from(cap);

    let (clear_jam_minor_ticks, clear_jam_major_ticks, strip_time_ticks) = match bp.action_type {
        FirearmActionType::BoltAction | FirearmActionType::RevolverCylinderGap => (6, 18, 48),
        FirearmActionType::PumpAction | FirearmActionType::SingleAction => (5, 16, 28),
        FirearmActionType::OpenBoltOrAutoSwitch => (8, 28, 52),
        FirearmActionType::ElectrothermalPlasmaBolt => (8, 24, 72),
        FirearmActionType::CaselessElectricRotaryBreech => (7, 18, 24),
        _ => (6, 20, 36),
    };

    let base_platform_cost = match bp.caliber {
        AmmoCaliberId::Rimfire22Lr | AmmoCaliberId::Acp380 => 420.0,
        AmmoCaliberId::Parabellum9x19
        | AmmoCaliberId::Sw40
        | AmmoCaliberId::Acp45
        | AmmoCaliberId::Auto10mm
        | AmmoCaliberId::Magnum357 => 680.0,
        AmmoCaliberId::Gauge12 | AmmoCaliberId::Soviet762x39 => 920.0,
        AmmoCaliberId::Hk46x30
        | AmmoCaliberId::Fn57x28
        | AmmoCaliberId::Nato556x45
        | AmmoCaliberId::Blackout300Subsonic
        | AmmoCaliberId::Blackout300Supersonic => 1450.0,
        AmmoCaliberId::Caseless65x22Micro
        | AmmoCaliberId::Flechette48x34Sabot
        | AmmoCaliberId::Subsonic9x39Whisper => 2100.0,
        AmmoCaliberId::Nato762x51
        | AmmoCaliberId::Creedmoor65
        | AmmoCaliberId::Shotgun185CaselessSmart => 2400.0,
        AmmoCaliberId::PolymerTelescoped68x43 => 3200.0,
        AmmoCaliberId::Lapua338 => 4800.0,
        AmmoCaliberId::Etc86x70HyperVel => 7500.0,
        AmmoCaliberId::Bmg50 => 9200.0,
    };
    let muzzle_cost = match bp.muzzle_device {
        MuzzleDeviceType::BareCrown => 0.0,
        MuzzleDeviceType::FlashHider => 90.0,
        MuzzleDeviceType::MuzzleBrakeCompensator => 180.0,
        MuzzleDeviceType::SoundSuppressor => 850.0,
    };
    let precision_mult = 1.0 + 0.25 * (tau_clamped.max(0.0) + barrel_q_clamped.max(0.0));
    let estimated_cost_usd = ((base_platform_cost * comp.parts_cost_multiplier * precision_mult)
        + muzzle_cost)
        .round() as i32;

    let access_class = if matches!(
        bp.action_type,
        FirearmActionType::OpenBoltOrAutoSwitch | FirearmActionType::ElectrothermalPlasmaBolt
    ) || bp.feed_type == WeaponFeedType::BeltFed
        || bp.muzzle_device == MuzzleDeviceType::SoundSuppressor
        || bp.bullet == BulletConstructionKind::ArmorPiercingAp
        || matches!(
            bp.caliber,
            AmmoCaliberId::Lapua338 | AmmoCaliberId::Bmg50 | AmmoCaliberId::Etc86x70HyperVel
        ) {
        BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto
    } else if matches!(
        bp.caliber,
        AmmoCaliberId::Hk46x30
            | AmmoCaliberId::Fn57x28
            | AmmoCaliberId::Blackout300Subsonic
            | AmmoCaliberId::Blackout300Supersonic
            | AmmoCaliberId::Nato556x45
            | AmmoCaliberId::Soviet762x39
            | AmmoCaliberId::Creedmoor65
            | AmmoCaliberId::Nato762x51
            | AmmoCaliberId::Caseless65x22Micro
            | AmmoCaliberId::PolymerTelescoped68x43
            | AmmoCaliberId::Flechette48x34Sabot
            | AmmoCaliberId::Subsonic9x39Whisper
            | AmmoCaliberId::Shotgun185CaselessSmart
    ) || cap > 15
    {
        BlackMarketRestrictionClass::Class2LawEnforcementParamilitary
    } else {
        BlackMarketRestrictionClass::Class1LicensedCivilian
    };

    let is_2035_design = matches!(
        bp.caliber,
        AmmoCaliberId::Caseless65x22Micro
            | AmmoCaliberId::PolymerTelescoped68x43
            | AmmoCaliberId::Flechette48x34Sabot
            | AmmoCaliberId::Subsonic9x39Whisper
            | AmmoCaliberId::Shotgun185CaselessSmart
            | AmmoCaliberId::Etc86x70HyperVel
    ) || matches!(
        bp.action_type,
        FirearmActionType::CaselessElectricRotaryBreech
            | FirearmActionType::BalancedCounterRecoilPiston
            | FirearmActionType::ElectrothermalPlasmaBolt
    );

    let spec = GranularFirearmSpec {
        name: bp.name,
        era: if is_2035_design {
            satya_engine_combat::ballistics::FirearmEra::NearFuture2035
        } else {
            satya_engine_combat::ballistics::FirearmEra::Modern2025
        },
        ammo,
        feed_type: bp.feed_type,
        capacity_rounds: cap,
        action_type: bp.action_type,
        unloaded_weight_kg,
        loaded_weight_kg,
        overall_length_cm: bp.overall_length_cm.max(bp.barrel_length_cm + 6.0),
        barrel_length_cm: bp.barrel_length_cm.max(4.0),
        barrel_quality_q: barrel_q_clamped,
        barrel_mounting: bp.barrel_mounting,
        muzzle_device: bp.muzzle_device,
        center_of_gravity: bp.center_of_gravity,
        tolerance_tau: tau_clamped,
        manufacturing_quality_q: mfg_q,
        clear_jam_minor_ticks,
        clear_jam_major_ticks,
        strip_time_ticks,
        cost_usd: estimated_cost_usd,
    };

    let ballistics = evaluate_granular_firearm_ballistics(&spec, eval_range_m);

    CustomFirearmDesignResult {
        spec,
        ballistics,
        clamped_by_workshop,
        masterwork_bonus_applied,
        quirks,
        required_gunsmith_n_min: comp.required_skill_n_min,
        project_clock_target_successes: comp.target_successes,
        estimated_cost_usd,
        access_class,
    }
}

// ============================================================================
// §3 Custom Melee Weapon & Body Armor Designer
// ============================================================================

define_coded_enum! {
    /// Custom Melee Weapon or Shield Chassis Form Factor.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum MeleeChassisClass [count = 6] {
        Knife => { code: "KNIFE", label: "Combat Knife / Dagger", aliases: ["DAGGER"] },
        BatonOrClub => { code: "BATON", label: "Baton / Tonfa / Heavy Club", aliases: ["CLUB"] },
        SwordOrMachete => { code: "SWORD", label: "Tactical Machete / Sword", aliases: ["MACHETE"] },
        AxeOrBreacher => { code: "AXE_BREACHER", label: "Tomahawk / Breaching Axe", aliases: ["AXE"] },
        Polearm => { code: "POLEARM", label: "Reinforced Staff / Spear", aliases: ["STAFF", "SPEAR"] },
        BallisticOrRiotShield => { code: "SHIELD", label: "Ballistic / Riot Shield", aliases: ["RIOT_SHIELD"] },
    }
}

define_coded_enum! {
    /// Metallurgy & Composite Grade for Custom Melee Weapons & Shields.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum MeleeMaterialGrade [count = 5] {
        MildScrapSteel => { code: "MILD_SCRAP", label: "Mild Scrap Steel", aliases: ["SCRAP"] },
        #[default]
        SpringCarbonSteel => { code: "SPRING_CARBON", label: "1095 / 5160 Spring Carbon Steel", aliases: ["CARBON_STEEL"] },
        ToolSteelS7 => { code: "TOOL_STEEL_S7", label: "S7 / CPM-3V Shock Tool Steel", aliases: ["TOOL_STEEL"] },
        TitaniumCarbideEdge => { code: "TITANIUM_CARBIDE", label: "Titanium-Carbide Non-Magnetic Edge", aliases: ["TITANIUM"] },
        CarbonPolyComposite => { code: "CARBON_COMPOSITE", label: "Carbon-Aramid Structural Composite", aliases: ["COMPOSITE"] },
    }
}

define_coded_enum! {
    /// Ergonomic Balance & Mass Distribution Tuning for Custom Melee Weapons.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum MeleeErgonomicTuning [count = 3] {
        #[default]
        Balanced => { code: "BALANCED", label: "Neutral Guard Balance", aliases: [] },
        SpeedLightened => { code: "SPEED_LIGHTENED", label: "Skeletonized Fast Recovery (-1 TC)", aliases: ["LIGHTENED"] },
        HeavyImpact => { code: "HEAVY_IMPACT", label: "Forward-Weighted Impact (+1 Trauma, +1 TC)", aliases: ["HEAVY"] },
    }
}

/// Output specification for a custom-forged melee weapon or shield.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomMeleeDesignResult {
    pub min_reach: i32,
    pub max_reach: i32,
    pub base_tc: i32,
    pub guard_bonus: i32,
    pub pow_multiplier: f64,
    pub flat_trauma_or_bleed_bonus: i32,
    pub block_sweep_force_bonus: i32,
    pub has_keep_out_property: bool,
    pub weight_kg: f64,
    pub durability_rel_mod: i32,
    pub cost_usd: i32,
    pub clock_target_successes: i32,
    pub quirks: Vec<PrototypeQuirkId>,
}

/// Evaluates a custom melee weapon or shield design (`engineering_and_weapon_design.md` §3.1).
#[must_use]
pub fn evaluate_custom_melee_design(
    chassis: MeleeChassisClass,
    material: MeleeMaterialGrade,
    tuning: MeleeErgonomicTuning,
    workshop: WorkshopFacilityTier,
    outcome: BuildOutcomeQuality,
) -> CustomMeleeDesignResult {
    let (
        min_reach,
        max_reach,
        base_tc,
        base_guard,
        base_pow,
        base_trauma,
        base_blk,
        keep_out,
        base_kg,
        base_cost,
        base_succ,
    ): (i32, i32, i32, i32, f64, i32, i32, bool, f64, f64, i32) = match chassis {
        MeleeChassisClass::Knife => (0, 1, 5, 0, 0.9, 2, 0, false, 0.35, 180.0, 4),
        MeleeChassisClass::BatonOrClub => (1, 1, 6, 1, 1.0, 1, 1, false, 0.65, 220.0, 4),
        MeleeChassisClass::SwordOrMachete => (1, 2, 7, 1, 1.25, 3, 1, false, 1.05, 450.0, 8),
        MeleeChassisClass::AxeOrBreacher => (1, 2, 8, 0, 1.35, 4, 1, false, 1.35, 380.0, 8),
        MeleeChassisClass::Polearm => (2, 3, 9, 2, 1.2, 2, 2, true, 1.60, 320.0, 8),
        MeleeChassisClass::BallisticOrRiotShield => {
            (0, 1, 10, 4, 0.85, 0, 5, false, 4.20, 1200.0, 8)
        }
    };

    let (mat_trauma, mat_weight_mult, mat_durability, mat_cost_mult): (i32, f64, i32, f64) =
        match material {
            MeleeMaterialGrade::MildScrapSteel => (-1, 1.15, -2, 0.5),
            MeleeMaterialGrade::SpringCarbonSteel => (0, 1.00, 0, 1.0),
            MeleeMaterialGrade::ToolSteelS7 => (1, 1.00, 2, 2.2),
            MeleeMaterialGrade::TitaniumCarbideEdge => (0, 0.72, 1, 4.0),
            MeleeMaterialGrade::CarbonPolyComposite => (-1, 0.62, 1, 2.8),
        };

    let (tc_shift, trauma_shift, guard_shift, weight_mult): (i32, i32, i32, f64) = match tuning {
        MeleeErgonomicTuning::Balanced => (0, 0, 0, 1.0),
        MeleeErgonomicTuning::SpeedLightened => (-1, -1, 1, 0.88),
        MeleeErgonomicTuning::HeavyImpact => (1, 1, -1, 1.18),
    };

    let mut durability_rel_mod = mat_durability + workshop.spec().max_mfg_quality_q;
    let mut quirks = Vec::new();
    if apply_workshop_build_outcome(
        workshop,
        outcome,
        PrototypeQuirkId::OverweightForwardBalance,
        false,
        &mut quirks,
    ) || outcome == BuildOutcomeQuality::MasterworkExtraordinary
    {
        durability_rel_mod += 1;
    } else if outcome == BuildOutcomeQuality::RushedOrBreached {
        durability_rel_mod -= 1;
    }
    if workshop == WorkshopFacilityTier::FieldBenchImprovised
        && matches!(
            material,
            MeleeMaterialGrade::TitaniumCarbideEdge | MeleeMaterialGrade::ToolSteelS7
        )
    {
        quirks.push(PrototypeQuirkId::ProprietaryPartsOnly);
    }

    CustomMeleeDesignResult {
        min_reach,
        max_reach,
        base_tc: (base_tc + tc_shift).clamp(4, 14),
        guard_bonus: (base_guard + guard_shift).max(0),
        pow_multiplier: base_pow,
        flat_trauma_or_bleed_bonus: (base_trauma + mat_trauma + trauma_shift).max(0),
        block_sweep_force_bonus: base_blk,
        has_keep_out_property: keep_out,
        weight_kg: ((base_kg * mat_weight_mult * weight_mult) * 100.0).round() / 100.0,
        durability_rel_mod,
        cost_usd: (base_cost * mat_cost_mult).round() as i32,
        clock_target_successes: base_succ,
        quirks,
    }
}

define_coded_enum! {
    /// Body Armor Laminate / Plate Architecture (`engineering_and_weapon_design.md` §3.2).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum ArmorMaterialArchitecture [count = 5] {
        SynthLeather => { code: "SYNTH_LEATHER", label: "Heavy Moto Synth-Leather", aliases: [] },
        ParaAramidSoftWeave => { code: "PARA_ARAMID", label: "Kevlar / Twaron Soft Aramid Weave", aliases: ["ARAMID"] },
        UhmwpePlate => { code: "UHMWPE_PLATE", label: "Dyneema UHMWPE Hard Rifle Plate", aliases: ["UHMWPE"] },
        BoronCarbideCeramic => { code: "BORON_CARBIDE", label: "Boron-Carbide / SiC NIJ IV Strike Face", aliases: ["CERAMIC"] },
        StfNanotubeCarapace => { code: "STF_NANOTUBE", label: "2035 Shear-Thickening Nanotube Carapace", aliases: ["NANOTUBE"] },
    }
}

define_coded_enum! {
    /// Body Armor Coverage & Rig Form Factor.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum ArmorCoverageTier [count = 3] {
        ConcealableTorso => { code: "CONCEALABLE", label: "Concealable Under-Shirt Vest", aliases: ["VEST"] },
        TacticalCarrier => { code: "TACTICAL_CARRIER", label: "Modular Tactical Plate Carrier", aliases: ["CARRIER"] },
        FullBodyHeavy => { code: "FULL_BODY_HEAVY", label: "Articulated Full-Limb Heavy Suit", aliases: ["FULL_BODY"] },
    }
}

/// Output specification for a custom-tailored body armor system.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomArmorDesignResult {
    pub pr_edged: i32,
    pub pr_icepick_flechette: i32,
    pub pr_ballistic: i32,
    pub blunt_trauma_dampening_btd: i32,
    pub weight_kg: f64,
    pub dex_encumbrance_penalty: i32,
    pub cost_usd: i32,
    pub clock_target_successes: i32,
    pub access_class: BlackMarketRestrictionClass,
    pub quirks: Vec<PrototypeQuirkId>,
}

/// Evaluates a custom body armor assembly (`engineering_and_weapon_design.md` §3.2).
#[must_use]
pub fn evaluate_custom_armor_design(
    material: ArmorMaterialArchitecture,
    coverage: ArmorCoverageTier,
    workshop: WorkshopFacilityTier,
    outcome: BuildOutcomeQuality,
) -> CustomArmorDesignResult {
    let (base_edg, base_ice, base_bal, base_btd, base_kg, base_cost, access): (
        i32,
        i32,
        i32,
        i32,
        f64,
        f64,
        BlackMarketRestrictionClass,
    ) = match material {
        ArmorMaterialArchitecture::SynthLeather => (
            2,
            1,
            0,
            1,
            1.8,
            240.0,
            BlackMarketRestrictionClass::Class1LicensedCivilian,
        ),
        ArmorMaterialArchitecture::ParaAramidSoftWeave => (
            4,
            2,
            3,
            3,
            2.2,
            780.0,
            BlackMarketRestrictionClass::Class1LicensedCivilian,
        ),
        ArmorMaterialArchitecture::UhmwpePlate => (
            6,
            5,
            6,
            5,
            4.5,
            1850.0,
            BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
        ),
        ArmorMaterialArchitecture::BoronCarbideCeramic => (
            7,
            7,
            8,
            6,
            6.8,
            3200.0,
            BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto,
        ),
        ArmorMaterialArchitecture::StfNanotubeCarapace => (
            8,
            8,
            8,
            8,
            5.4,
            18000.0,
            BlackMarketRestrictionClass::Class4StrategicStateSecret,
        ),
    };

    let (cov_kg_mult, cov_cost_mult, dex_pen, succ): (f64, f64, i32, i32) = match coverage {
        ArmorCoverageTier::ConcealableTorso => (0.85, 1.0, 0, 4),
        ArmorCoverageTier::TacticalCarrier => (1.25, 1.4, -1, 8),
        ArmorCoverageTier::FullBodyHeavy => (2.35, 2.8, -3, 14),
    };

    let mut quirks = Vec::new();
    let _ = apply_workshop_build_outcome(
        workshop,
        outcome,
        PrototypeQuirkId::OverweightForwardBalance,
        false,
        &mut quirks,
    );
    let masterwork_btd = if outcome == BuildOutcomeQuality::MasterworkExtraordinary {
        1
    } else {
        0
    };
    let workshop_bal_penalty = if matches!(
        material,
        ArmorMaterialArchitecture::BoronCarbideCeramic
            | ArmorMaterialArchitecture::StfNanotubeCarapace
    ) && workshop < WorkshopFacilityTier::CommercialCncMachineShop
    {
        quirks.push(PrototypeQuirkId::ProprietaryPartsOnly);
        -1
    } else {
        0
    };

    CustomArmorDesignResult {
        pr_edged: base_edg,
        pr_icepick_flechette: base_ice,
        pr_ballistic: (base_bal + workshop_bal_penalty).max(0),
        blunt_trauma_dampening_btd: base_btd + masterwork_btd,
        weight_kg: ((base_kg * cov_kg_mult) * 100.0).round() / 100.0,
        dex_encumbrance_penalty: dex_pen,
        cost_usd: (base_cost * cov_cost_mult).round() as i32,
        clock_target_successes: succ,
        access_class: access.max_of(if coverage == ArmorCoverageTier::FullBodyHeavy {
            BlackMarketRestrictionClass::Class2LawEnforcementParamilitary
        } else {
            BlackMarketRestrictionClass::Class1LicensedCivilian
        }),
        quirks,
    }
}

// ============================================================================
// §4 Weapon Platform Sizes, Accessory Mount Rails & Man-Portable Anti-Tank
// ============================================================================

define_coded_enum! {
    /// Man-portable weapon chassis size class from pocket sidearms through anti-materiel
    /// rifles and shoulder-fired anti-tank launchers.
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum WeaponPlatformSize [count = 11] {
        PocketSidearm => { code: "POCKET_SIDEARM", label: "Pocket / Backup Sidearm", aliases: ["POCKET_PISTOL"] },
        #[default]
        ServiceSidearm => { code: "SERVICE_SIDEARM", label: "Service / Tactical Sidearm", aliases: ["SIDEARM", "PISTOL"] },
        PdwSmg => { code: "PDW_SMG", label: "PDW / Submachine Gun", aliases: ["PDW", "SMG"] },
        Carbine => { code: "CARBINE", label: "Tactical Carbine", aliases: ["ASSAULT_CARBINE"] },
        BullpupCarbine => { code: "BULLPUP_CARBINE", label: "Bullpup Carbine / Rifle", aliases: ["BULLPUP"] },
        ShotgunBreacher => { code: "SHOTGUN_BREACHER", label: "Combat / Breacher Shotgun", aliases: ["SHOTGUN"] },
        BattleRifleDmr => { code: "BATTLE_RIFLE_DMR", label: "Battle Rifle / DMR", aliases: ["DMR", "BATTLE_RIFLE"] },
        PrecisionSniper => { code: "PRECISION_SNIPER", label: "Precision Long-Range Sniper", aliases: ["SNIPER"] },
        SquadAutomaticLmg => { code: "SQUAD_AUTOMATIC_LMG", label: "Squad Automatic / LMG", aliases: ["LMG", "SAW"] },
        AntiMaterielRifle => { code: "ANTI_MATERIEL_RIFLE", label: "Anti-Materiel Rifle (.338 / .50 BMG)", aliases: ["AMR", "ANTI_MATERIEL"] },
        AntiTankLauncher => { code: "ANTI_TANK_LAUNCHER", label: "Man-Portable Anti-Tank / Recoilless", aliases: ["AT_LAUNCHER", "ANTI_TANK"] },
    }
}

/// Default physical geometry, baseline mechanics, and accessory rail allowances for a [`WeaponPlatformSize`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct WeaponPlatformDefaults {
    pub size: WeaponPlatformSize,
    pub default_caliber: AmmoCaliberId,
    pub default_action: FirearmActionType,
    pub default_feed: WeaponFeedType,
    pub default_capacity: i32,
    pub barrel_length_cm: f64,
    pub overall_length_cm: f64,
    pub unloaded_weight_kg: f64,
    pub barrel_mounting: BarrelMountingType,
    pub center_of_gravity: CenterOfGravityProfile,
    pub default_carry_slot: CarrySlotKind,
    pub default_rail_system: WeaponRailSystemKind,
    pub allows_optic: bool,
    pub allows_long_rail_thermal: bool,
    pub allows_side_rail: bool,
    pub allows_underbarrel: bool,
    pub allows_underbarrel_ordnance: bool,
    pub allows_stock: bool,
}

macro_rules! platform_defaults {
    (
        $size:ident, $cal:ident, $act:ident, $feed:ident, $cap:expr,
        $bbl_cm:expr, $oal_cm:expr, $kg:expr, $mnt:ident, $cog:ident, $slot:ident, $rail:ident,
        ($opt:expr, $thm:expr, $side:expr, $ub:expr, $ub_ord:expr, $stk:expr)
    ) => {
        WeaponPlatformDefaults {
            size: WeaponPlatformSize::$size,
            default_caliber: AmmoCaliberId::$cal,
            default_action: FirearmActionType::$act,
            default_feed: WeaponFeedType::$feed,
            default_capacity: $cap,
            barrel_length_cm: $bbl_cm,
            overall_length_cm: $oal_cm,
            unloaded_weight_kg: $kg,
            barrel_mounting: BarrelMountingType::$mnt,
            center_of_gravity: CenterOfGravityProfile::$cog,
            default_carry_slot: CarrySlotKind::$slot,
            default_rail_system: WeaponRailSystemKind::$rail,
            allows_optic: $opt,
            allows_long_rail_thermal: $thm,
            allows_side_rail: $side,
            allows_underbarrel: $ub,
            allows_underbarrel_ordnance: $ub_ord,
            allows_stock: $stk,
        }
    };
}

/// Canonical 11-entry baseline platform parameters and rail mount constraints.
pub const WEAPON_PLATFORM_DEFAULTS: [WeaponPlatformDefaults; 11] = [
    platform_defaults!(
        PocketSidearm,
        Acp380,
        DelayedBlowback,
        DetachableBoxMagazine,
        7,
        8.5,
        15.8,
        0.56,
        StandardPistolMount,
        ChamberNeutral,
        HolsterIwbAppendix,
        PistolOpticCutAndUnderRail,
        (true, false, true, false, false, false)
    ),
    platform_defaults!(
        ServiceSidearm,
        Parabellum9x19,
        StrikerFired,
        DetachableBoxMagazine,
        17,
        11.5,
        19.5,
        0.78,
        StandardPistolMount,
        ChamberNeutral,
        HolsterOwbHipBelt,
        PistolOpticCutAndUnderRail,
        (true, false, true, false, false, false)
    ),
    platform_defaults!(
        PdwSmg,
        Hk46x30,
        DelayedBlowback,
        DetachableBoxMagazine,
        30,
        18.0,
        44.0,
        2.05,
        FreeFloating,
        ChamberNeutral,
        SinglePointBungeeSling,
        MLokHandguardTopPicatinny,
        (true, false, true, true, false, true)
    ),
    platform_defaults!(
        Carbine,
        Nato556x45,
        ShortStrokeGasPiston,
        DetachableBoxMagazine,
        30,
        36.8,
        79.0,
        2.95,
        FreeFloating,
        ModerateForward,
        TwoPointTacticalSling,
        MLokHandguardTopPicatinny,
        (true, true, true, true, true, true)
    ),
    platform_defaults!(
        BullpupCarbine,
        PolymerTelescoped68x43,
        ShortStrokeGasPiston,
        DetachableBoxMagazine,
        25,
        46.0,
        69.0,
        3.30,
        FreeFloating,
        RearBullpup,
        TwoPointTacticalSling,
        MLokHandguardTopPicatinny,
        (true, true, true, true, false, false)
    ),
    platform_defaults!(
        ShotgunBreacher,
        Gauge12,
        PumpAction,
        TubularMagazine,
        7,
        47.0,
        94.0,
        3.15,
        ClampedNonFreeFloated,
        ModerateForward,
        BackScabbardOrSling,
        MLokHandguardTopPicatinny,
        (true, false, true, true, false, true)
    ),
    platform_defaults!(
        BattleRifleDmr,
        Nato762x51,
        ShortStrokeGasPiston,
        DetachableBoxMagazine,
        20,
        46.0,
        95.0,
        4.10,
        FreeFloating,
        ModerateForward,
        TwoPointTacticalSling,
        MLokHandguardTopPicatinny,
        (true, true, true, true, true, true)
    ),
    platform_defaults!(
        PrecisionSniper,
        Creedmoor65,
        BoltAction,
        DetachableBoxMagazine,
        10,
        61.0,
        112.0,
        5.20,
        FreeFloating,
        ChamberNeutral,
        BackScabbardOrSling,
        PrecisionChassisMLokArca,
        (true, true, true, true, false, true)
    ),
    platform_defaults!(
        SquadAutomaticLmg,
        Nato556x45,
        OpenBoltOrAutoSwitch,
        BeltFed,
        150,
        46.5,
        102.0,
        6.80,
        ClampedNonFreeFloated,
        ExtremeFrontHeavyOverhung,
        TwoPointTacticalSling,
        QuadRailPicatinny1913,
        (true, true, true, true, false, true)
    ),
    platform_defaults!(
        AntiMaterielRifle,
        Bmg50,
        BoltAction,
        DetachableBoxMagazine,
        5,
        73.5,
        138.0,
        12.60,
        FreeFloating,
        ExtremeFrontHeavyOverhung,
        BackScabbardOrSling,
        PrecisionChassisMLokArca,
        (true, true, true, true, false, true)
    ),
    platform_defaults!(
        AntiTankLauncher,
        Bmg50,
        BoltAction,
        SingleOrInternalFixed,
        1,
        95.0,
        108.0,
        7.50,
        ClampedNonFreeFloated,
        ChamberNeutral,
        BackScabbardOrSling,
        NoneSlickFrame,
        (true, false, false, false, false, false)
    ),
];

impl_static_catalog!(WeaponPlatformSize => WeaponPlatformDefaults : WEAPON_PLATFORM_DEFAULTS, id = size);

impl WeaponPlatformSize {
    /// Returns canonical baseline parameters and rail mount constraints for this platform size.
    #[must_use]
    pub const fn defaults(self) -> WeaponPlatformDefaults {
        *self.spec()
    }
}

define_coded_enum! {
    /// Physical rail or receiver mount point for weapon accessories.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum WeaponMountSlot [count = 5] {
        TopOptic => { code: "TOP_OPTIC", label: "Top Optic Rail (MIL-STD-1913 / RMR)" },
        InlineThermal => { code: "INLINE_THERMAL", label: "Forward Inline Clip-On Thermal Rail" },
        SideRail => { code: "SIDE_RAIL", label: "Side / Under-Frame Light & Laser Rail" },
        Underbarrel => { code: "UNDERBARREL", label: "Underbarrel M-LOK / Picatinny Mount" },
        Stock => { code: "STOCK", label: "Rear Stock / Chassis Interface" },
    }
}

define_coded_enum! {
    /// Firearm handguard / receiver accessory rail interface architecture
    /// (`docs/ttrpg/07-engineering-and-tech/engineering_and_weapon_design.md` §2.2).
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum WeaponRailSystemKind [count = 5] {
        NoneSlickFrame => { code: "NONE_SLICK", label: "Slick / Legacy Receiver (No Handguard Rails)", aliases: ["SLICK"] },
        PistolOpticCutAndUnderRail => { code: "PISTOL_RMR_UNDER_RAIL", label: "Pistol Slide Optic Cut (RMR) + Under-Frame Picatinny Rail", aliases: ["PISTOL_RAIL"] },
        #[default]
        MLokHandguardTopPicatinny => { code: "MLOK_TOP_PICATINNY", label: "M-LOK Handguard (3/6/9) + Top MIL-STD-1913 Picatinny", aliases: ["MLOK"] },
        QuadRailPicatinny1913 => { code: "QUAD_RAIL_PICATINNY", label: "Full 4-Sided MIL-STD-1913 Picatinny Quad-Rail", aliases: ["QUAD_RAIL", "PICATINNY"] },
        PrecisionChassisMLokArca => { code: "PRECISION_MLOK_ARCA", label: "Extended M-LOK + ARCA-Swiss Forend & Top Picatinny Chassis", aliases: ["ARCA_MLOK"] },
    }
}

/// Slot capacities, mass, and cost for a [`WeaponRailSystemKind`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct WeaponRailSystemSpec {
    pub id: WeaponRailSystemKind,
    /// Max mount slots indexed by [`WeaponMountSlot`]: `[TopOptic, InlineThermal, SideRail, Underbarrel, Stock]`.
    pub slot_limits: [u8; 5],
    pub allows_long_rail: bool,
    pub rail_mass_kg: f64,
    pub rail_cost_usd: i32,
    pub notes: &'static str,
}

/// Canonical 5-entry Firearm Rail System Catalog.
pub const WEAPON_RAIL_SYSTEM_CATALOG: [WeaponRailSystemSpec; 5] = [
    WeaponRailSystemSpec {
        id: WeaponRailSystemKind::NoneSlickFrame,
        slot_limits: [0, 0, 0, 0, 0],
        allows_long_rail: false,
        rail_mass_kg: 0.0,
        rail_cost_usd: 0,
        notes: "Plain irons-only receiver or tube without Picatinny/M-LOK interfaces.",
    },
    WeaponRailSystemSpec {
        id: WeaponRailSystemKind::PistolOpticCutAndUnderRail,
        slot_limits: [1, 0, 1, 0, 0],
        allows_long_rail: false,
        rail_mass_kg: 0.0,
        rail_cost_usd: 0,
        notes: "Standard RMR/Acro slide optic cut plus single dust-cover Picatinny slot for pistol light/laser.",
    },
    WeaponRailSystemSpec {
        id: WeaponRailSystemKind::MLokHandguardTopPicatinny,
        slot_limits: [1, 1, 2, 1, 1],
        allows_long_rail: true,
        rail_mass_kg: 0.0,
        rail_cost_usd: 0,
        notes: "Lightweight 3/6/9 o'clock M-LOK forend paired with continuous top MIL-STD-1913 rail.",
    },
    WeaponRailSystemSpec {
        id: WeaponRailSystemKind::QuadRailPicatinny1913,
        slot_limits: [1, 1, 3, 2, 1],
        allows_long_rail: true,
        rail_mass_kg: 0.18,
        rail_cost_usd: 180,
        notes: "Rigid 4-sided 1913 Picatinny quad-rail supporting triple side/laser mounts + dual underbarrel.",
    },
    WeaponRailSystemSpec {
        id: WeaponRailSystemKind::PrecisionChassisMLokArca,
        slot_limits: [1, 1, 3, 2, 1],
        allows_long_rail: true,
        rail_mass_kg: 0.26,
        rail_cost_usd: 450,
        notes: "Free-float precision chassis with full top Picatinny, triple M-LOK, and ARCA tripod/bipod rail.",
    },
];

impl_static_catalog!(WeaponRailSystemKind => WeaponRailSystemSpec : WEAPON_RAIL_SYSTEM_CATALOG, id = id, fn = canonical_weapon_rail_system_catalog);

impl WeaponRailSystemKind {
    /// Intersects rail slot capacities with physical chassis constraints of `platform`.
    #[must_use]
    pub const fn effective_slot_limits(self, platform: WeaponPlatformSize) -> [u8; 5] {
        let d = platform.defaults();
        let raw = self.spec().slot_limits;
        [
            if d.allows_optic {
                if raw[0] == 0 { 1 } else { raw[0] }
            } else {
                0
            },
            if d.allows_long_rail_thermal {
                raw[1]
            } else {
                0
            },
            if d.allows_side_rail { raw[2] } else { 0 },
            if d.allows_underbarrel { raw[3] } else { 0 },
            if d.allows_stock { raw[4] } else { 0 },
        ]
    }
}

define_coded_enum! {
    /// Canonical 17-entry firearm accessory mount catalog reusing [`TacticalOpticOrGearId`] specs
    /// where applicable with zero duplicate values.
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum WeaponAccessoryId [count = 17] {
        IronSights => { code: "IRON_SIGHTS", label: "Backup / Co-Witness Iron Sights", aliases: ["IRONS"] },
        MicroRedDotReflex => { code: "MICRO_RDS", label: "Micro Red-Dot Reflex Sight (RMR / Acro)", aliases: ["RED_DOT"] },
        HoloMagnifier3x => { code: "HOLO_3X_MAG", label: "Holographic + Flip-to-Side 3x Magnifier", aliases: ["HOLO_3X"] },
        Lpvo1To8VariableOptic => { code: "LPVO_1_8X", label: "1-8x24 Low-Power Variable Optic (LPVO)", aliases: ["LPVO"] },
        PrecisionLongRangeScope5To25 => { code: "SCOPE_5_25X", label: "5-25x56 FFP Precision Scope", aliases: ["LONG_RANGE_SCOPE"] },
        SmartBallisticComputerScope2035 => { code: "BALLISTIC_AI_SCOPE", label: "2035 Smart LRF Ballistic Computer Scope", aliases: ["SMART_SCOPE"] },
        SmartCounterUasOpticSmash2035 => { code: "SMART_CUAS_OPTIC", label: "SMASH-Class Smart Counter-UAS Fire-Control Optic", aliases: ["SMASH_OPTIC", "CUAS_OPTIC"] },
        ClipOnThermalFlirWeaponSight => { code: "CLIPON_THERMAL_FLIR", label: "Inline Clip-On Cooled Thermal / FLIR Sight", aliases: ["THERMAL_CLIPON"] },
        WeaponLightWhiteIr => { code: "WEAPON_LIGHT", label: "Dual White / IR Tactical Weapon Light", aliases: ["FLASHLIGHT"] },
        IrLaserDesignatorPeq => { code: "IR_LASER_PEQ", label: "IR Aiming Laser & Illuminator (PEQ/NGAL)", aliases: ["PEQ"] },
        VisibleLaserPointer => { code: "VISIBLE_LASER", label: "Compact Visible / IR Aiming Laser Pointer", aliases: ["LASER_POINTER", "PISTOL_LASER"] },
        PistolLightLaserCombo => { code: "PISTOL_LIGHT_LASER", label: "Compact Under-Rail Weapon Light + Laser Combo", aliases: ["LIGHT_LASER_COMBO"] },
        OffsetBackupSights => { code: "OFFSET_IRONS", label: "45-Deg Cantilever Offset Backup Sights", aliases: [] },
        VerticalOrAngledForegrip => { code: "FOREGRIP", label: "Vertical / Angled Stabilizer Foregrip", aliases: ["VFG", "AFG"] },
        BipodOrShootingTripod => { code: "BIPOD_TRIPOD", label: "Carbon Lock-Leg Bipod / Tripod", aliases: ["BIPOD"] },
        Underbarrel40mmLauncher => { code: "UBGL_40MM", label: "Underbarrel 40mm Airburst / HEDP / Sponge Launcher", aliases: ["M203", "M320"] },
        FoldingCollapsibleStock => { code: "FOLDING_STOCK", label: "Folding / Telescoping Chassis Stock", aliases: ["FOLD_STOCK"] },
    }
}

/// Mechanical, optical, dimensional, and cost specification for a [`WeaponAccessoryId`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct WeaponAccessorySpec {
    pub id: WeaponAccessoryId,
    pub slot: WeaponMountSlot,
    pub linked_tactical_gear: Option<TacticalOpticOrGearId>,
    pub mass_kg: f64,
    pub oal_delta_cm: f64,
    pub folded_oal_reduction_cm: f64,
    pub aim_delta_tool_mod: i32,
    pub cqb_snap_delta_mod: i32,
    pub recoil_reduction: i32,
    pub emp_vulnerable: bool,
    pub grants_flir: bool,
    pub requires_long_rail: bool,
    pub requires_underbarrel_ordnance: bool,
    pub cost_usd: u32,
    pub access_class: BlackMarketRestrictionClass,
    pub notes: &'static str,
}

const fn optic_acc(
    id: WeaponAccessoryId,
    slot: WeaponMountSlot,
    gear_id: TacticalOpticOrGearId,
    requires_long_rail: bool,
) -> WeaponAccessorySpec {
    let g = gear_id.spec();
    WeaponAccessorySpec {
        id,
        slot,
        linked_tactical_gear: Some(gear_id),
        mass_kg: g.mass_kg,
        oal_delta_cm: 0.0,
        folded_oal_reduction_cm: 0.0,
        aim_delta_tool_mod: g.aim_delta_tool_mod,
        cqb_snap_delta_mod: g.cqb_snap_delta_mod,
        recoil_reduction: g.recoil_reduction,
        emp_vulnerable: g.emp_vulnerable,
        grants_flir: g.grants_flir,
        requires_long_rail,
        requires_underbarrel_ordnance: false,
        cost_usd: g.cost_usd,
        access_class: g.access_class,
        notes: g.notes,
    }
}

/// Canonical 17-entry Weapon Accessory Catalog.
pub const WEAPON_ACCESSORY_CATALOG: [WeaponAccessorySpec; 17] = [
    WeaponAccessorySpec {
        id: WeaponAccessoryId::IronSights,
        slot: WeaponMountSlot::TopOptic,
        linked_tactical_gear: None,
        mass_kg: 0.08,
        oal_delta_cm: 0.0,
        folded_oal_reduction_cm: 0.0,
        aim_delta_tool_mod: 0,
        cqb_snap_delta_mod: -1,
        recoil_reduction: 0,
        emp_vulnerable: false,
        grants_flir: false,
        requires_long_rail: false,
        requires_underbarrel_ordnance: false,
        cost_usd: 120,
        access_class: BlackMarketRestrictionClass::Class1LicensedCivilian,
        notes: "EMP-proof tritium post & aperture sights; -1 Delta_tool CQB snap.",
    },
    optic_acc(
        WeaponAccessoryId::MicroRedDotReflex,
        WeaponMountSlot::TopOptic,
        TacticalOpticOrGearId::MicroRedDotReflex,
        false,
    ),
    WeaponAccessorySpec {
        id: WeaponAccessoryId::HoloMagnifier3x,
        slot: WeaponMountSlot::TopOptic,
        linked_tactical_gear: None,
        mass_kg: 0.56,
        oal_delta_cm: 0.0,
        folded_oal_reduction_cm: 0.0,
        aim_delta_tool_mod: -2,
        cqb_snap_delta_mod: -2,
        recoil_reduction: 0,
        emp_vulnerable: true,
        grants_flir: false,
        requires_long_rail: true,
        requires_underbarrel_ordnance: false,
        cost_usd: 1_250,
        access_class: BlackMarketRestrictionClass::Class1LicensedCivilian,
        notes: "1x holographic CQB reticle with flip-to-side 3x magnifier for 200m+ shots.",
    },
    optic_acc(
        WeaponAccessoryId::Lpvo1To8VariableOptic,
        WeaponMountSlot::TopOptic,
        TacticalOpticOrGearId::Lpvo1To8VariableOptic,
        true,
    ),
    optic_acc(
        WeaponAccessoryId::PrecisionLongRangeScope5To25,
        WeaponMountSlot::TopOptic,
        TacticalOpticOrGearId::PrecisionLongRangeScope5To25,
        true,
    ),
    optic_acc(
        WeaponAccessoryId::SmartBallisticComputerScope2035,
        WeaponMountSlot::TopOptic,
        TacticalOpticOrGearId::SmartBallisticComputerScope2035,
        true,
    ),
    WeaponAccessorySpec {
        id: WeaponAccessoryId::SmartCounterUasOpticSmash2035,
        slot: WeaponMountSlot::TopOptic,
        linked_tactical_gear: None,
        mass_kg: 1.05,
        oal_delta_cm: 0.0,
        folded_oal_reduction_cm: 0.0,
        aim_delta_tool_mod: -3,
        cqb_snap_delta_mod: -1,
        recoil_reduction: 0,
        emp_vulnerable: true,
        grants_flir: false,
        requires_long_rail: true,
        requires_underbarrel_ordnance: false,
        cost_usd: 6_800,
        access_class: BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
        notes: "Optical fire-control sight gating trigger release on moving Class 1-2 drones (-4 Delta_tool vs aerial drones).",
    },
    optic_acc(
        WeaponAccessoryId::ClipOnThermalFlirWeaponSight,
        WeaponMountSlot::InlineThermal,
        TacticalOpticOrGearId::ClipOnThermalFlirWeaponSight,
        true,
    ),
    WeaponAccessorySpec {
        id: WeaponAccessoryId::WeaponLightWhiteIr,
        slot: WeaponMountSlot::SideRail,
        linked_tactical_gear: None,
        mass_kg: 0.14,
        oal_delta_cm: 0.0,
        folded_oal_reduction_cm: 0.0,
        aim_delta_tool_mod: 0,
        cqb_snap_delta_mod: -1,
        recoil_reduction: 0,
        emp_vulnerable: true,
        grants_flir: false,
        requires_long_rail: false,
        requires_underbarrel_ordnance: false,
        cost_usd: 320,
        access_class: BlackMarketRestrictionClass::Class1LicensedCivilian,
        notes: "1,000-lumen white + IR flood; negates indoor darkness penalty within 35m.",
    },
    optic_acc(
        WeaponAccessoryId::IrLaserDesignatorPeq,
        WeaponMountSlot::SideRail,
        TacticalOpticOrGearId::IrLaserDesignatorPeq,
        false,
    ),
    WeaponAccessorySpec {
        id: WeaponAccessoryId::VisibleLaserPointer,
        slot: WeaponMountSlot::SideRail,
        linked_tactical_gear: None,
        mass_kg: 0.06,
        oal_delta_cm: 0.0,
        folded_oal_reduction_cm: 0.0,
        aim_delta_tool_mod: 0,
        cqb_snap_delta_mod: -2,
        recoil_reduction: 0,
        emp_vulnerable: true,
        grants_flir: false,
        requires_long_rail: false,
        requires_underbarrel_ordnance: false,
        cost_usd: 240,
        access_class: BlackMarketRestrictionClass::Class1LicensedCivilian,
        notes: "Compact visible/IR aiming laser module (-2 CQB Snap TC within 25m; fits pistol under-rails and M-LOK).",
    },
    WeaponAccessorySpec {
        id: WeaponAccessoryId::PistolLightLaserCombo,
        slot: WeaponMountSlot::SideRail,
        linked_tactical_gear: None,
        mass_kg: 0.11,
        oal_delta_cm: 0.0,
        folded_oal_reduction_cm: 0.0,
        aim_delta_tool_mod: 0,
        cqb_snap_delta_mod: -2,
        recoil_reduction: 0,
        emp_vulnerable: true,
        grants_flir: false,
        requires_long_rail: false,
        requires_underbarrel_ordnance: false,
        cost_usd: 420,
        access_class: BlackMarketRestrictionClass::Class1LicensedCivilian,
        notes: "Single-slot under-frame 800-lumen weapon light + aiming laser combo for sidearms and compact PDWs.",
    },
    WeaponAccessorySpec {
        id: WeaponAccessoryId::OffsetBackupSights,
        slot: WeaponMountSlot::SideRail,
        linked_tactical_gear: None,
        mass_kg: 0.09,
        oal_delta_cm: 0.0,
        folded_oal_reduction_cm: 0.0,
        aim_delta_tool_mod: 0,
        cqb_snap_delta_mod: -1,
        recoil_reduction: 0,
        emp_vulnerable: false,
        grants_flir: false,
        requires_long_rail: true,
        requires_underbarrel_ordnance: false,
        cost_usd: 190,
        access_class: BlackMarketRestrictionClass::Class1LicensedCivilian,
        notes: "Cantilever backup irons bypass magnified scope eyebox penalties inside 25m.",
    },
    WeaponAccessorySpec {
        id: WeaponAccessoryId::VerticalOrAngledForegrip,
        slot: WeaponMountSlot::Underbarrel,
        linked_tactical_gear: None,
        mass_kg: 0.12,
        oal_delta_cm: 0.0,
        folded_oal_reduction_cm: 0.0,
        aim_delta_tool_mod: 0,
        cqb_snap_delta_mod: -1,
        recoil_reduction: 1,
        emp_vulnerable: false,
        grants_flir: false,
        requires_long_rail: true,
        requires_underbarrel_ordnance: false,
        cost_usd: 95,
        access_class: BlackMarketRestrictionClass::Class1LicensedCivilian,
        notes: "Improves off-hand weapon indexing (-1 Recoil, -1 Snap TC).",
    },
    optic_acc(
        WeaponAccessoryId::BipodOrShootingTripod,
        WeaponMountSlot::Underbarrel,
        TacticalOpticOrGearId::BipodOrShootingTripod,
        true,
    ),
    WeaponAccessorySpec {
        id: WeaponAccessoryId::Underbarrel40mmLauncher,
        slot: WeaponMountSlot::Underbarrel,
        linked_tactical_gear: None,
        mass_kg: 1.50,
        oal_delta_cm: 0.0,
        folded_oal_reduction_cm: 0.0,
        aim_delta_tool_mod: 0,
        cqb_snap_delta_mod: 2,
        recoil_reduction: 1,
        emp_vulnerable: false,
        grants_flir: false,
        requires_long_rail: true,
        requires_underbarrel_ordnance: true,
        cost_usd: 2_400,
        access_class: BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto,
        notes: "Single-shot 40mm programmable C-UAS airburst / HEDP / Smoke / Sponge module; adds front mass (+2 Snap penalty).",
    },
    WeaponAccessorySpec {
        id: WeaponAccessoryId::FoldingCollapsibleStock,
        slot: WeaponMountSlot::Stock,
        linked_tactical_gear: None,
        mass_kg: 0.25,
        oal_delta_cm: 0.0,
        folded_oal_reduction_cm: 21.0,
        aim_delta_tool_mod: 0,
        cqb_snap_delta_mod: -1,
        recoil_reduction: 1,
        emp_vulnerable: false,
        grants_flir: false,
        requires_long_rail: false,
        requires_underbarrel_ordnance: false,
        cost_usd: 340,
        access_class: BlackMarketRestrictionClass::Class1LicensedCivilian,
        notes: "Folds -21 cm for pack/vehicle stowage; bracing reduces recoil -1.",
    },
];

impl_static_catalog!(WeaponAccessoryId => WeaponAccessorySpec : WEAPON_ACCESSORY_CATALOG, id = id, fn = canonical_weapon_accessory_catalog);

/// Shared optic sensor capabilities aggregated across mounted rail optics and accessories.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpticAccessoryProfile {
    pub grants_thermal_flir: bool,
    pub has_emp_vulnerable_optics: bool,
    pub has_smart_cuas_optic: bool,
}

/// Shared firearm rail geometry, mass/OAL, optics capability, and slot warning evaluation
/// flattened across [`CustomFirearmWithAccessoriesResult`] and [`ModifiedFirearmEvaluation`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RailAccessoryEvalSummary {
    pub platform_size: WeaponPlatformSize,
    pub rail_system: WeaponRailSystemKind,
    pub rail_slots_used: [u8; 5],
    pub rail_slots_max: [u8; 5],
    pub accessory_mass_kg: f64,
    pub total_loaded_mass_kg: f64,
    pub extended_oal_cm: f64,
    pub folded_oal_cm: f64,
    pub combined_aim_delta_tool: i32,
    pub combined_cqb_snap_delta_tool: i32,
    pub effective_recoil_r: i32,
    #[serde(flatten)]
    pub optics: OpticAccessoryProfile,
    pub mount_warnings: Vec<String>,
}

impl Deref for RailAccessoryEvalSummary {
    type Target = OpticAccessoryProfile;

    fn deref(&self) -> &Self::Target {
        &self.optics
    }
}

impl DerefMut for RailAccessoryEvalSummary {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.optics
    }
}

/// Complete firearm + mounted accessory evaluation returned by [`evaluate_weapon_with_rail_accessories`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CustomFirearmWithAccessoriesResult {
    pub base: CustomFirearmDesignResult,
    pub mounted_accessories: Vec<WeaponAccessoryId>,
    #[serde(flatten)]
    pub rail_eval: RailAccessoryEvalSummary,
    pub total_cost_usd: i32,
    pub access_class: BlackMarketRestrictionClass,
}

impl Deref for CustomFirearmWithAccessoriesResult {
    type Target = RailAccessoryEvalSummary;

    fn deref(&self) -> &Self::Target {
        &self.rail_eval
    }
}

impl DerefMut for CustomFirearmWithAccessoriesResult {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.rail_eval
    }
}

/// Evaluates a [`CustomFirearmBlueprint`] fitted with `accessories` on `platform_size` using its
/// default [`WeaponRailSystemKind`].
pub fn evaluate_weapon_with_accessories(
    bp: &CustomFirearmBlueprint,
    platform_size: WeaponPlatformSize,
    accessories: &[WeaponAccessoryId],
    eval_range_m: f64,
) -> CustomFirearmWithAccessoriesResult {
    evaluate_weapon_with_rail_accessories(
        bp,
        platform_size,
        platform_size.defaults().default_rail_system,
        accessories,
        eval_range_m,
    )
}

struct RailAccessoryAggregate {
    rail_slots_used: [u8; 5],
    rail_slots_max: [u8; 5],
    accessory_mass_kg: f64,
    oal_delta_cm: f64,
    folded_reduction_cm: f64,
    combined_aim_delta_tool: i32,
    combined_cqb_snap_delta_tool: i32,
    recoil_reduction: i32,
    optics: OpticAccessoryProfile,
    acc_cost: i32,
    access_class: BlackMarketRestrictionClass,
    mount_warnings: Vec<String>,
}

impl RailAccessoryAggregate {
    fn into_eval_summary(
        self,
        platform_size: WeaponPlatformSize,
        rail_system: WeaponRailSystemKind,
        base_loaded_mass_kg: f64,
        base_oal_cm: f64,
        base_recoil_r: i32,
    ) -> (
        RailAccessoryEvalSummary,
        i32,
        BlackMarketRestrictionClass,
    ) {
        let extended_oal_cm = (base_oal_cm + self.oal_delta_cm).max(12.0);
        let folded_oal_cm = (extended_oal_cm - self.folded_reduction_cm).max(12.0);
        let effective_recoil_r = (base_recoil_r - self.recoil_reduction).max(1);
        let total_loaded_mass_kg =
            ((base_loaded_mass_kg + self.accessory_mass_kg) * 100.0).round() / 100.0;
        let summary = RailAccessoryEvalSummary {
            platform_size,
            rail_system,
            rail_slots_used: self.rail_slots_used,
            rail_slots_max: self.rail_slots_max,
            accessory_mass_kg: self.accessory_mass_kg,
            total_loaded_mass_kg,
            extended_oal_cm,
            folded_oal_cm,
            combined_aim_delta_tool: self.combined_aim_delta_tool,
            combined_cqb_snap_delta_tool: self.combined_cqb_snap_delta_tool,
            effective_recoil_r,
            optics: self.optics,
            mount_warnings: self.mount_warnings,
        };
        (summary, self.acc_cost, self.access_class)
    }
}

fn aggregate_rail_accessories(
    platform_size: WeaponPlatformSize,
    rail_system: WeaponRailSystemKind,
    accessories: &[WeaponAccessoryId],
    base_access: BlackMarketRestrictionClass,
) -> RailAccessoryAggregate {
    let defaults = platform_size.defaults();
    let rail_spec = rail_system.spec();
    let rail_slots_max = rail_system.effective_slot_limits(platform_size);

    let mut accessory_mass_kg = rail_spec.rail_mass_kg;
    let mut oal_delta_cm = 0.0;
    let mut folded_reduction_cm = 0.0;
    let mut best_top_aim = 0i32;
    let mut best_cqb_snap = 0i32;
    let mut extra_aim_bonus = 0i32;
    let mut cqb_penalties = 0i32;
    let mut recoil_reduction = 0i32;
    let mut grants_thermal_flir = false;
    let mut has_emp_vulnerable_optics = false;
    let mut has_smart_cuas_optic = false;
    let mut front_mounted_mass_kg = rail_spec.rail_mass_kg;
    let mut acc_cost = rail_spec.rail_cost_usd;
    let mut access_class = base_access;
    let mut mount_warnings = Vec::new();
    let mut slot_counts = [0u8; 5];

    for &acc_id in accessories {
        let s = acc_id.spec();
        let slot_idx = s.slot as usize;
        slot_counts[slot_idx] = slot_counts[slot_idx].saturating_add(1);
        let max_slots = rail_slots_max[slot_idx];
        if max_slots == 0 {
            mount_warnings.push(format!(
                "{} exceeds {} / {} rail limits.",
                s.id.label(),
                platform_size.label(),
                rail_system.label()
            ));
        } else if slot_counts[slot_idx] > max_slots {
            mount_warnings.push(format!(
                "{} exceeds {} capacity ({}/{} slots used on {}).",
                s.id.label(),
                s.slot.label(),
                slot_counts[slot_idx],
                max_slots,
                rail_system.label()
            ));
        }
        let long_rail_violation = match s.slot {
            WeaponMountSlot::TopOptic | WeaponMountSlot::InlineThermal => {
                s.requires_long_rail
                    && !(rail_spec.allows_long_rail && defaults.allows_long_rail_thermal)
            }
            WeaponMountSlot::SideRail | WeaponMountSlot::Underbarrel => {
                s.requires_long_rail && !rail_spec.allows_long_rail
            }
            WeaponMountSlot::Stock => false,
        };
        if long_rail_violation
            || (s.requires_underbarrel_ordnance && !defaults.allows_underbarrel_ordnance)
        {
            mount_warnings.push(format!(
                "{} requires longer chassis/rail support than {} ({}).",
                s.id.label(),
                platform_size.label(),
                rail_system.label()
            ));
        }

        accessory_mass_kg += s.mass_kg;
        if matches!(
            s.slot,
            WeaponMountSlot::InlineThermal
                | WeaponMountSlot::SideRail
                | WeaponMountSlot::Underbarrel
        ) {
            front_mounted_mass_kg += s.mass_kg;
        }
        oal_delta_cm += s.oal_delta_cm;
        folded_reduction_cm += s.folded_oal_reduction_cm;
        if s.slot == WeaponMountSlot::TopOptic {
            best_top_aim = best_top_aim.min(s.aim_delta_tool_mod);
        } else {
            extra_aim_bonus += s.aim_delta_tool_mod;
        }
        if s.cqb_snap_delta_mod < 0 {
            best_cqb_snap = best_cqb_snap.min(s.cqb_snap_delta_mod);
        } else {
            cqb_penalties += s.cqb_snap_delta_mod;
        }
        recoil_reduction += s.recoil_reduction;
        grants_thermal_flir |= s.grants_flir;
        has_emp_vulnerable_optics |= s.emp_vulnerable;
        has_smart_cuas_optic |= acc_id == WeaponAccessoryId::SmartCounterUasOpticSmash2035;
        acc_cost += s.cost_usd as i32;
        access_class = access_class.max_of(s.access_class);
    }

    if front_mounted_mass_kg > 1.2 {
        mount_warnings.push(format!(
            "Front rail accessories ({front_mounted_mass_kg:.2} kg) shift CoG forward (+1 Snap TC)."
        ));
        cqb_penalties += 1;
    }

    RailAccessoryAggregate {
        rail_slots_used: slot_counts,
        rail_slots_max,
        accessory_mass_kg: (accessory_mass_kg * 100.0).round() / 100.0,
        oal_delta_cm,
        folded_reduction_cm,
        combined_aim_delta_tool: (best_top_aim + extra_aim_bonus.max(-2)).clamp(-6, 4),
        combined_cqb_snap_delta_tool: (best_cqb_snap + cqb_penalties).clamp(-4, 6),
        recoil_reduction,
        optics: OpticAccessoryProfile {
            grants_thermal_flir,
            has_emp_vulnerable_optics,
            has_smart_cuas_optic,
        },
        acc_cost,
        access_class,
        mount_warnings,
    }
}

/// Evaluates a [`CustomFirearmBlueprint`] fitted with `accessories` on `platform_size` and
/// `rail_system`, validating Picatinny/M-LOK slot limits, CoG forward shift, folded OAL, and `[Access]`.
pub fn evaluate_weapon_with_rail_accessories(
    bp: &CustomFirearmBlueprint,
    platform_size: WeaponPlatformSize,
    rail_system: WeaponRailSystemKind,
    accessories: &[WeaponAccessoryId],
    eval_range_m: f64,
) -> CustomFirearmWithAccessoriesResult {
    let base = build_custom_firearm_design(bp, eval_range_m);
    let agg = aggregate_rail_accessories(platform_size, rail_system, accessories, base.access_class);
    let (rail_eval, acc_cost, access_class) = agg.into_eval_summary(
        platform_size,
        rail_system,
        base.spec.loaded_weight_kg,
        base.spec.overall_length_cm,
        base.ballistics.base_recoil_r,
    );

    CustomFirearmWithAccessoriesResult {
        total_cost_usd: base.estimated_cost_usd + acc_cost,
        base,
        mounted_accessories: accessories.to_vec(),
        rail_eval,
        access_class,
    }
}

/// Maps a [`FirearmCategory`] onto its physical [`WeaponPlatformSize`] chassis defaults.
#[must_use]
pub const fn platform_size_for_firearm_category(cat: FirearmCategory) -> WeaponPlatformSize {
    match cat {
        FirearmCategory::PocketBackupPistol => WeaponPlatformSize::PocketSidearm,
        FirearmCategory::ServiceTacticalPistol | FirearmCategory::Revolver => {
            WeaponPlatformSize::ServiceSidearm
        }
        FirearmCategory::PdwSmg => WeaponPlatformSize::PdwSmg,
        FirearmCategory::AssaultCarbineRifle => WeaponPlatformSize::Carbine,
        FirearmCategory::BullpupCarbine => WeaponPlatformSize::BullpupCarbine,
        FirearmCategory::ShotgunBreacher => WeaponPlatformSize::ShotgunBreacher,
        FirearmCategory::BattleRifleDmr => WeaponPlatformSize::BattleRifleDmr,
        FirearmCategory::PrecisionSniper => WeaponPlatformSize::PrecisionSniper,
        FirearmCategory::SquadAutomaticLmg => WeaponPlatformSize::SquadAutomaticLmg,
        FirearmCategory::AntiMaterielHeavy => WeaponPlatformSize::AntiMaterielRifle,
    }
}

/// Returns `(mass_kg, oal_delta_cm, cost_usd)` for a [`MuzzleDeviceType`].
#[must_use]
pub const fn muzzle_device_mass_oal_cost(dev: MuzzleDeviceType) -> (f64, f64, i32) {
    match dev {
        MuzzleDeviceType::BareCrown => (0.0, 0.0, 0),
        MuzzleDeviceType::FlashHider => (0.06, 3.5, 65),
        MuzzleDeviceType::MuzzleBrakeCompensator => (0.09, 4.0, 140),
        MuzzleDeviceType::SoundSuppressor => (0.38, 15.0, 950),
    }
}

/// Infers the baseline [`BulletConstructionKind`] from a preset firearm's [`AmmunitionProfile`].
#[must_use]
pub fn default_bullet_kind_for_ammo_profile(ammo: &AmmunitionProfile) -> BulletConstructionKind {
    let low = ammo.name.to_ascii_lowercase();
    if low.contains("subsonic") || low.contains("whisper") {
        BulletConstructionKind::SubsonicHeavy
    } else if low.contains("+p") {
        BulletConstructionKind::OverpressurePlusP
    } else if low.contains("match")
        || low.contains("otm")
        || low.contains("eld")
        || low.contains("mk262")
        || low.contains("smk")
    {
        BulletConstructionKind::MatchOtm
    } else if low.contains("jhp")
        || low.contains("hollow")
        || low.contains("v-max")
        || low.contains("gold dot")
        || low.contains("hst")
    {
        BulletConstructionKind::HollowPointJhp
    } else if low.contains("ap")
        || low.contains("ss190")
        || low.contains("m855a1")
        || low.contains("sabot")
        || low.contains("flechette")
        || low.contains("m995")
    {
        BulletConstructionKind::ArmorPiercingAp
    } else {
        BulletConstructionKind::FmjBall
    }
}

/// Prefix used to persist [`FirearmModConfig`] inside `CarriedEquipmentRecord.notes` without schema changes.
pub const FIREARM_MODS_NOTE_PREFIX: &str = "satya_firearm_mods:";

/// Per-firearm modification selections applied on top of a canonical firearm preset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct FirearmModConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub muzzle_device: Option<MuzzleDeviceType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ammo_load: Option<BulletConstructionKind>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accessories: Vec<WeaponAccessoryId>,
}

impl FirearmModConfig {
    /// Returns `true` when no muzzle, ammo load, or accessory overrides are active.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.muzzle_device.is_none() && self.ammo_load.is_none() && self.accessories.is_empty()
    }

    /// Encodes non-empty modifications into a `CarriedEquipmentRecord.notes` string.
    #[must_use]
    pub fn encode_carry_notes(&self) -> Option<String> {
        if self.is_empty() {
            return None;
        }
        serde_json::to_string(self)
            .ok()
            .map(|json| format!("{FIREARM_MODS_NOTE_PREFIX}{json}"))
    }

    /// Decodes modifications from `CarriedEquipmentRecord.notes`, ignoring plain text notes.
    #[must_use]
    pub fn decode_carry_notes(notes: Option<&str>) -> Option<Self> {
        let raw = notes?.trim().strip_prefix(FIREARM_MODS_NOTE_PREFIX)?;
        let parsed: Self = serde_json::from_str(raw).ok()?;
        (!parsed.is_empty()).then_some(parsed)
    }

    /// Formats a concise `" · "`-separated summary of active modifications.
    #[must_use]
    pub fn format_summary(&self) -> String {
        let mut parts = Vec::new();
        if let Some(muzzle) = self.muzzle_device {
            parts.push(muzzle.label().to_string());
        }
        if let Some(bullet) = self.ammo_load {
            parts.push(format!("Load: {}", bullet.label()));
        }
        for &acc in &self.accessories {
            parts.push(acc.label().to_string());
        }
        parts.join(" · ")
    }
}

/// Returns all [`WeaponAccessorySpec`] entries physically mountable on `(platform, rail)`.
#[must_use]
pub fn compatible_accessories_for_platform(
    platform: WeaponPlatformSize,
    rail: WeaponRailSystemKind,
) -> Vec<&'static WeaponAccessorySpec> {
    let defaults = platform.defaults();
    let rail_spec = rail.spec();
    let limits = rail.effective_slot_limits(platform);
    WEAPON_ACCESSORY_CATALOG
        .iter()
        .filter(|s| {
            if limits[s.slot as usize] == 0 {
                return false;
            }
            if s.requires_underbarrel_ordnance && !defaults.allows_underbarrel_ordnance {
                return false;
            }
            match s.slot {
                WeaponMountSlot::TopOptic | WeaponMountSlot::InlineThermal => {
                    !s.requires_long_rail
                        || (rail_spec.allows_long_rail && defaults.allows_long_rail_thermal)
                }
                WeaponMountSlot::SideRail | WeaponMountSlot::Underbarrel => {
                    !s.requires_long_rail || rail_spec.allows_long_rail
                }
                WeaponMountSlot::Stock => true,
            }
        })
        .collect()
}

/// Complete live ballistic + rail evaluation of a canonical firearm preset with [`FirearmModConfig`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ModifiedFirearmEvaluation {
    pub effective_spec: GranularFirearmSpec,
    pub ballistics: GranularBallisticsEvaluation,
    #[serde(flatten)]
    pub rail_eval: RailAccessoryEvalSummary,
    pub added_cost_usd: i32,
}

impl Deref for ModifiedFirearmEvaluation {
    type Target = RailAccessoryEvalSummary;

    fn deref(&self) -> &Self::Target {
        &self.rail_eval
    }
}

impl DerefMut for ModifiedFirearmEvaluation {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.rail_eval
    }
}

/// Applies [`FirearmModConfig`] onto a canonical [`GranularFirearmSpec`] preset and evaluates
/// updated ballistics, mass, OAL, recoil, optics bonuses, and rail warnings at `distance_m`.
#[must_use]
pub fn evaluate_modified_firearm_preset(
    base: &GranularFirearmSpec,
    mods: &FirearmModConfig,
    distance_m: f64,
) -> ModifiedFirearmEvaluation {
    let mut effective_spec = base.clone();
    if let Some(muzzle) = mods.muzzle_device {
        let (base_m_kg, base_m_oal, base_m_cost) = muzzle_device_mass_oal_cost(base.muzzle_device);
        let (new_m_kg, new_m_oal, new_m_cost) = muzzle_device_mass_oal_cost(muzzle);
        effective_spec.muzzle_device = muzzle;
        effective_spec.unloaded_weight_kg =
            (effective_spec.unloaded_weight_kg + (new_m_kg - base_m_kg)).max(0.1);
        effective_spec.loaded_weight_kg =
            (effective_spec.loaded_weight_kg + (new_m_kg - base_m_kg)).max(0.1);
        effective_spec.overall_length_cm =
            (effective_spec.overall_length_cm + (new_m_oal - base_m_oal)).max(10.0);
        effective_spec.cost_usd = (effective_spec.cost_usd + (new_m_cost - base_m_cost)).max(50);
    }

    let mut is_plus_p = false;
    if let Some(bullet) = mods.ammo_load {
        effective_spec.ammo = build_custom_ammunition_profile(base.ammo.caliber_id, bullet, 0.0);
        is_plus_p = bullet == BulletConstructionKind::OverpressurePlusP;
    }

    let mut ballistics = evaluate_granular_firearm_ballistics(&effective_spec, distance_m);
    if is_plus_p {
        ballistics.reliability_rel = (ballistics.reliability_rel - 1).clamp(-4, 4);
    }

    let platform_size = platform_size_for_firearm_category(base.category());
    let rail_system = platform_size.defaults().default_rail_system;
    let agg = aggregate_rail_accessories(
        platform_size,
        rail_system,
        &mods.accessories,
        BlackMarketRestrictionClass::Class1LicensedCivilian,
    );

    let (rail_eval, acc_cost, _) = agg.into_eval_summary(
        platform_size,
        rail_system,
        effective_spec.loaded_weight_kg,
        effective_spec.overall_length_cm,
        ballistics.base_recoil_r,
    );
    let added_cost_usd = (effective_spec.cost_usd - base.cost_usd) + acc_cost;

    effective_spec.loaded_weight_kg = rail_eval.total_loaded_mass_kg;
    effective_spec.overall_length_cm = rail_eval.extended_oal_cm;

    ModifiedFirearmEvaluation {
        effective_spec,
        ballistics,
        rail_eval,
        added_cost_usd,
    }
}

define_coded_enum! {
    /// Man-portable anti-tank / anti-armor launcher architecture.
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum AntiTankLauncherClass [count = 4] {
        #[default]
        DisposableRecoilless66To84mm => { code: "DISPOSABLE_LAT", label: "Disposable Recoilless 66-84mm (M72 / AT4)" },
        ReloadableRecoilless84mm => { code: "RELOADABLE_84MM", label: "Reloadable 84mm Recoilless Rifle (Carl Gustaf)" },
        ShoulderFiredRocketRpg => { code: "SHOULDER_RPG", label: "Shoulder-Fired Rocket Launcher (RPG-7 / 29)" },
        SoftLaunchTopAttackAtgm => { code: "TOP_ATTACK_ATGM", label: "Soft-Launch Guided ATGM (Javelin / NLAW)" },
    }
}

define_coded_enum! {
    /// Anti-armor / anti-structure warhead payload for man-portable AT launchers.
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum AntiTankWarheadKind [count = 5] {
        #[default]
        SingleHeat => { code: "SINGLE_HEAT", label: "Single Shaped-Charge HEAT (~400mm RHA)" },
        TandemHeatEraDefeat => { code: "TANDEM_HEAT", label: "Tandem HEAT ERA-Defeat (~750mm RHA)" },
        HedpAntiStructure => { code: "HEDP_BREACH", label: "HEDP Dual-Purpose Anti-Structure" },
        ThermobaricConfined => { code: "THERMOBARIC", label: "Thermobaric Fuel-Air Confined Space" },
        SmokeIllum => { code: "SMOKE_ILLUM", label: "IR-Screening Smoke / Illumination" },
    }
}

define_coded_enum! {
    /// Fire-control & guidance optic for man-portable anti-tank weapons.
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum AntiTankGuidanceKind [count = 4] {
        #[default]
        IronOrOpticalStadiametric => { code: "OPTICAL_STADIAMETRIC", label: "Iron / Optical Stadiametric Sight (+0)" },
        LaserRangefinderBallistic => { code: "LRF_BALLISTIC", label: "Laser-Rangefinder Ballistic Computer (-2 Aim)" },
        CommandLineOfSight => { code: "SACLOS_WIRE_LASER", label: "SACLOS Wire / Beam-Riding Guidance (-3 Aim)" },
        ImagingIrFireAndForget => { code: "IIR_FIRE_AND_FORGET", label: "Cooled Imaging-IR Fire-and-Forget (-4 Aim, Top-Attack)" },
    }
}

/// Blueprint for a man-portable anti-tank / recoilless weapon configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AntiTankWeaponBlueprint {
    pub name: String,
    pub launcher: AntiTankLauncherClass,
    pub warhead: AntiTankWarheadKind,
    pub guidance: AntiTankGuidanceKind,
    #[serde(flatten)]
    pub fab: WorkshopBuildParams,
}

impl Deref for AntiTankWeaponBlueprint {
    type Target = WorkshopBuildParams;
    fn deref(&self) -> &Self::Target {
        &self.fab
    }
}

impl DerefMut for AntiTankWeaponBlueprint {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.fab
    }
}

/// Complete engineering & tactical evaluation of a man-portable anti-tank weapon.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AntiTankWeaponEval {
    pub armor_pen_pr: i32,
    pub rha_pen_mm: i32,
    pub blast_trauma: i32,
    pub frag_radius_m: f64,
    pub effective_range_m: f64,
    pub min_arming_m: f64,
    pub backblast_danger_m: f64,
    pub confined_space_safe: bool,
    pub total_mass_kg: f64,
    pub oal_cm: f64,
    pub reload_ticks: i32,
    pub aim_delta_tool_mod: i32,
    pub estimated_cost_usd: i32,
    pub access_class: BlackMarketRestrictionClass,
    pub clock_target_successes: i32,
    pub quirks: Vec<PrototypeQuirkId>,
}

/// Evaluates a man-portable anti-tank / recoilless weapon blueprint.
#[must_use]
pub fn evaluate_anti_tank_weapon_design(bp: &AntiTankWeaponBlueprint) -> AntiTankWeaponEval {
    let (
        base_mass_kg,
        oal_cm,
        base_range_m,
        min_arming_m,
        backblast_m,
        soft_launch,
        reload_ticks,
        base_cost,
        base_access,
    ): (
        f64,
        f64,
        f64,
        f64,
        f64,
        bool,
        i32,
        i32,
        BlackMarketRestrictionClass,
    ) = match bp.launcher {
        AntiTankLauncherClass::DisposableRecoilless66To84mm => (
            6.7,
            102.0,
            300.0,
            10.0,
            20.0,
            false,
            0,
            2_200,
            BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto,
        ),
        AntiTankLauncherClass::ReloadableRecoilless84mm => (
            10.2,
            106.0,
            500.0,
            15.0,
            30.0,
            false,
            24,
            18_500,
            BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto,
        ),
        AntiTankLauncherClass::ShoulderFiredRocketRpg => (
            7.0,
            95.0,
            350.0,
            10.0,
            20.0,
            false,
            20,
            3_400,
            BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto,
        ),
        AntiTankLauncherClass::SoftLaunchTopAttackAtgm => (
            22.3,
            120.0,
            2_500.0,
            65.0,
            4.0,
            true,
            32,
            95_000,
            BlackMarketRestrictionClass::Class4StrategicStateSecret,
        ),
    };

    let (mut pr_pen, mut rha_mm, blast_trauma, frag_radius_m, warhead_kg, warhead_cost) =
        match bp.warhead {
            AntiTankWarheadKind::SingleHeat => (18, 420, 12, 5.0, 1.8, 900),
            AntiTankWarheadKind::TandemHeatEraDefeat => (24, 780, 14, 6.0, 2.6, 2_800),
            AntiTankWarheadKind::HedpAntiStructure => (12, 180, 16, 10.0, 2.2, 1_100),
            AntiTankWarheadKind::ThermobaricConfined => (6, 40, 22, 14.0, 2.4, 1_600),
            AntiTankWarheadKind::SmokeIllum => (1, 0, 0, 18.0, 1.9, 600),
        };

    let (guid_aim, guid_range_mult, guid_kg, guid_cost, guid_access) = match bp.guidance {
        AntiTankGuidanceKind::IronOrOpticalStadiametric => (
            0,
            1.0,
            0.2,
            0,
            BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto,
        ),
        AntiTankGuidanceKind::LaserRangefinderBallistic => (
            -2,
            1.4,
            1.1,
            4_200,
            BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto,
        ),
        AntiTankGuidanceKind::CommandLineOfSight => (
            -3,
            1.6,
            1.8,
            12_000,
            BlackMarketRestrictionClass::Class4StrategicStateSecret,
        ),
        AntiTankGuidanceKind::ImagingIrFireAndForget => (
            -4,
            1.8,
            2.4,
            38_000,
            BlackMarketRestrictionClass::Class4StrategicStateSecret,
        ),
    };

    if bp.guidance == AntiTankGuidanceKind::ImagingIrFireAndForget
        && matches!(
            bp.warhead,
            AntiTankWarheadKind::SingleHeat | AntiTankWarheadKind::TandemHeatEraDefeat
        )
    {
        // Top-attack trajectory strikes thin turret roof armor
        pr_pen += 4;
        rha_mm += 120;
    }

    let mut quirks = Vec::new();
    let mut aim_delta_tool_mod = guid_aim;
    if bp.workshop < WorkshopFacilityTier::CommercialCncMachineShop
        && matches!(
            bp.guidance,
            AntiTankGuidanceKind::CommandLineOfSight | AntiTankGuidanceKind::ImagingIrFireAndForget
        )
    {
        quirks.push(PrototypeQuirkId::ProprietaryPartsOnly);
        aim_delta_tool_mod += 2;
    }
    if apply_workshop_build_outcome(
        bp.workshop,
        bp.build_outcome,
        PrototypeQuirkId::HairTriggerOrLoudAction,
        false,
        &mut quirks,
    ) {
        aim_delta_tool_mod -= 1;
    }

    let comp = bp.complexity.spec();
    let total_mass_kg = ((base_mass_kg + warhead_kg + guid_kg) * 100.0).round() / 100.0;
    let estimated_cost_usd = (((base_cost + warhead_cost + guid_cost) as f64)
        * comp.parts_cost_multiplier)
        .round() as i32;

    AntiTankWeaponEval {
        armor_pen_pr: pr_pen,
        rha_pen_mm: rha_mm,
        blast_trauma,
        frag_radius_m,
        effective_range_m: (base_range_m * guid_range_mult).round(),
        min_arming_m,
        backblast_danger_m: backblast_m,
        confined_space_safe: soft_launch,
        total_mass_kg,
        oal_cm,
        reload_ticks,
        aim_delta_tool_mod,
        estimated_cost_usd,
        access_class: base_access.max_of(guid_access),
        clock_target_successes: comp.target_successes,
        quirks,
    }
}
