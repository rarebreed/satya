//! # Ranged Combat, Fire Modes, Recoil Bracing, Suppression, Armor & Malfunctions (`05-combat/ranged_combat_and_armor.md)
//!
//! Canonical Rust implementation of docs/ttrpg/05-combat/ranged_combat_and_armor.md:
//! - **§2.1 Ranged Fire Modes**: SingleSnapShotPointShoot, DeliberateSightedAimedShot, ControlledDoubleTapShortBurst, FullAutoBurstSuppressiveFire, BoundingShootingOnTheMove
//! - **§2.2–§2.3 Recoil Bracing ( \ge R$), Muzzle Climb Dispersion & Suppressive Fire Morale Shock ($\Delta_{\text{morale}} = \lfloor F / 2 \rfloor$)**
//! - **§4.2 Effective Penetration & Impact Scaling**
//! - **§6.1–§6.2 Weapon Reliability (Rel in -4..=+4), Minor/Major Malfunctions & Preventative Maintenance**
//! - **§8.1–§8.2 Armor Profiles Catalog (8 tiers) & Penetration (PR) vs. Behind-Armor Blunt Trauma (BABT)**

use serde::{Deserialize, Serialize};

use satya_engine_core::dice_probabilities::{CascadeOutcomeKind, CascadeRollOutcome};
use satya_engine_core::impl_static_catalog;
use satya_engine_core::primitives::StaticCatalog;
// ============================================================================
// Ranged Combat: Fire Modes, Recoil Bracing & Suppression
// ============================================================================

satya_engine_core::define_coded_enum! {
    /// Canonical Ranged Fire Mode identifiers (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §2.1).
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum RangedFireModeId [count = 5] {
        SingleSnapShotPointShoot => { code: "single_snap_shot_point_shoot", label: "Single Snap Shot / Point Shoot" },
        DeliberateSightedAimedShot => { code: "deliberate_sighted_aimed_shot", label: "Deliberate Sighted / Aimed Shot" },
        ControlledDoubleTapShortBurst => { code: "controlled_double_tap_short_burst", label: "Controlled Double-Tap / Short Burst" },
        FullAutoBurstSuppressiveFire => { code: "full_auto_burst_suppressive_fire", label: "Full-Auto Burst / Suppressive Fire" },
        BoundingShootingOnTheMove => { code: "bounding_shooting_on_the_move", label: "Bounding / Shooting on the Move" },
    }
}

/// Canonical profile for a Ranged Fire Mode (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §2.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RangedFireModeProfile {
    pub id: RangedFireModeId,
    pub name: &'static str,
    pub min_base_tc: i32,
    pub max_base_tc: i32,
    pub min_recoil_r: i32,
    pub max_recoil_r: i32,
    /// Minimum Fire-Mode Recoil Adder ($\Delta R_{\text{mode}}$, `ranged_combat_and_armor.md` §2.1 Table).
    pub min_mode_recoil_adder: i32,
    /// Maximum Fire-Mode Recoil Adder ($\Delta R_{\text{mode}}$, `ranged_combat_and_armor.md` §2.1 Table).
    pub max_mode_recoil_adder: i32,
    pub min_rounds_expended: i32,
    pub max_rounds_expended: i32,
    /// Extra unbraced recoil penalty added when shooting on the move (`+3` for `BoundingShootingOnTheMove`).
    pub movement_recoil_adder: i32,
}

macro_rules! fm {
    ($id:ident, $name:literal, $min_tc:expr, $max_tc:expr, $min_r:expr, $max_r:expr, $min_mr:expr, $max_mr:expr, $min_rds:expr, $max_rds:expr, $move_r:expr) => {
        RangedFireModeProfile {
            id: RangedFireModeId::$id,
            name: $name,
            min_base_tc: $min_tc,
            max_base_tc: $max_tc,
            min_recoil_r: $min_r,
            max_recoil_r: $max_r,
            min_mode_recoil_adder: $min_mr,
            max_mode_recoil_adder: $max_mr,
            min_rounds_expended: $min_rds,
            max_rounds_expended: $max_rds,
            movement_recoil_adder: $move_r,
        }
    };
}

/// Canonical 5-entry Ranged Fire Mode catalog (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §2.1).
pub const RANGED_FIRE_MODES: [RangedFireModeProfile; 5] = [
    fm!(
        SingleSnapShotPointShoot,
        "Single Snap Shot (Point-Shoot)",
        7,
        7,
        3,
        4,
        0,
        0,
        1,
        1,
        0
    ),
    fm!(
        DeliberateSightedAimedShot,
        "Deliberate Sighted / Aimed Shot",
        11,
        12,
        4,
        6,
        1,
        1,
        1,
        1,
        0
    ),
    fm!(
        ControlledDoubleTapShortBurst,
        "Controlled Double-Tap / Short Burst",
        9,
        9,
        6,
        7,
        2,
        3,
        2,
        3,
        0
    ),
    fm!(
        FullAutoBurstSuppressiveFire,
        "Full-Auto Burst / Suppressive Fire",
        8,
        10,
        8,
        12,
        4,
        6,
        5,
        15,
        0
    ),
    fm!(
        BoundingShootingOnTheMove,
        "Bounding / Shooting on the Move",
        10,
        10,
        6,
        10,
        3,
        3,
        1,
        3,
        3
    ),
];

impl_static_catalog!(RangedFireModeId => RangedFireModeProfile : RANGED_FIRE_MODES);

#[must_use]
pub const fn canonical_ranged_fire_modes() -> &'static [RangedFireModeProfile] {
    RangedFireModeId::CATALOG
}

/// Evaluation of a ranged weapon triad allocation against Recoil (`R`) and Suppressive Fire rules
/// (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §2.2–§2.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RangedExchangeEvaluation {
    pub effective_recoil_r: i32,
    pub recoil_fully_braced: bool,
    /// Unbraced recoil shortfall $\max(0, R_{\text{eff}} - F)$, applied directly as a muzzle-climb dispersion penalty to $\Delta_{\text{ext}}$.
    pub unbraced_dispersion_delta_ext: i32,
    /// Suppression Morale Shock $\Delta_{\text{morale}} = \lfloor F / 2 \rfloor$ inflicted on targets in the beaten zone (when `is_suppressive_or_full_auto == true`).
    pub suppression_morale_delta: i32,
    /// Minimum `Control` a pinned target must allocate to return fire calmly without suffering the suppression penalty (`6`).
    pub calm_return_fire_control_threshold: i32,
}

/// Evaluates Recoil Bracing ($F \ge R$) and Suppressive Fire Morale Shock ($\Delta_{\text{morale}} = \lfloor F / 2 \rfloor$)
/// from `docs/ttrpg/05-combat/ranged_combat_and_armor.md` §2.2–§2.3.
pub fn evaluate_ranged_recoil_and_suppression(
    allocated_force: i32,
    weapon_recoil_r: i32,
    is_bounding_on_move: bool,
    is_suppressive_or_full_auto: bool,
) -> RangedExchangeEvaluation {
    let effective_recoil_r = weapon_recoil_r.max(0) + if is_bounding_on_move { 3 } else { 0 };
    let unbraced_dispersion_delta_ext = (effective_recoil_r - allocated_force.max(0)).max(0);
    let recoil_fully_braced = unbraced_dispersion_delta_ext == 0;
    let suppression_morale_delta = if is_suppressive_or_full_auto {
        allocated_force.max(0).div_euclid(2)
    } else {
        0
    };

    RangedExchangeEvaluation {
        effective_recoil_r,
        recoil_fully_braced,
        unbraced_dispersion_delta_ext,
        suppression_morale_delta,
        calm_return_fire_control_threshold: 6,
    }
}

/// Evaluates Ranged Recoil Bracing and Suppressive Fire using the canonical 5-gait movement model
/// from `docs/ttrpg/06-health-and-survival/movement_encumbrance_and_vehicles.md` §1.2
/// (`+0` Crawl/Creep, `+2` Combat Glide, `+4` Bounding Run).
pub fn evaluate_ranged_recoil_with_gait(
    allocated_force: i32,
    weapon_recoil_r: i32,
    movement_gait: crate::environment_vehicles::CombatMovementGait,
    is_suppressive_or_full_auto: bool,
) -> RangedExchangeEvaluation {
    evaluate_ranged_recoil_and_suppression(
        allocated_force,
        weapon_recoil_r.max(0) + movement_gait.ranged_recoil_adder(),
        false,
        is_suppressive_or_full_auto,
    )
}

// ============================================================================
// Armor Catalog & Penetration (PR) vs. Behind-Armor Blunt Trauma (BABT)
// ============================================================================

satya_engine_core::define_coded_enum! {
    /// Canonical Armor Profile identifiers (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §8.1).
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum ArmorProfileId [count = 7] {
        HeavyLeatherSynthWeaveJacket => {
            code: "HEAVY_LEATHER_SYNTH_WEAVE_JACKET",
            label: "Heavy Leather / Synth-Weave Jacket",
            aliases: ["SYNTH_WEAVE_JACKET", "LEATHER_JACKET"]
        },
        ConcealableSoftKevlarVestNij3a => {
            code: "CONCEALABLE_SOFT_KEVLAR_VEST_NIJ_3A",
            label: "Concealable Soft Kevlar Vest (NIJ IIIA)",
            aliases: ["SOFT_KEVLAR_VEST", "NIJ_3A", "KEVLAR_3A"]
        },
        LightweightUhmwpePatrolCarrierNij3 => {
            code: "LIGHTWEIGHT_UHMWPE_PATROL_CARRIER_NIJ_3",
            label: "Lightweight UHMWPE Patrol Carrier (NIJ III / RF1)",
            aliases: ["UHMWPE_PATROL_CARRIER", "NIJ_3", "RF1"]
        },
        TacticalPlateCarrierLevel4 => {
            code: "TACTICAL_PLATE_CARRIER_LEVEL_4",
            label: "Tactical Plate Carrier (Level IV Ceramic)",
            aliases: ["PLATE_CARRIER", "LEVEL_4", "NIJ_4"]
        },
        BallisticCombatHelmetVisor => {
            code: "BALLISTIC_COMBAT_HELMET_VISOR",
            label: "Ballistic Combat Helmet + Visor",
            aliases: ["COMBAT_HELMET", "BALLISTIC_HELMET"]
        },
        FullRiotBreacherSuit => {
            code: "FULL_RIOT_BREACHER_SUIT",
            label: "Full Riot / Breacher Suit",
            aliases: ["RIOT_SUIT", "BREACHER_SUIT"]
        },
        ValkyrieReconExoCarapace2035 => {
            code: "VALKYRIE_RECON_EXO_CARAPACE_2035",
            label: "2035 \"Valkyrie\" Recon Exo-Carapace",
            aliases: ["VALKYRIE_EXO", "EXO_CARAPACE"]
        },
    }
}

/// Canonical Armor Profile from `docs/ttrpg/05-combat/ranged_combat_and_armor.md` §8.1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArmorProfile {
    pub id: ArmorProfileId,
    pub name: &'static str,
    pub pr_edged: i32,
    pub pr_icepick_flechette: i32,
    pub pr_ballistic: i32,
    pub pr_visor_weak_spot: i32,
    pub blunt_trauma_dampening_btd: i32,
    pub weight_kg: f64,
    pub encumbered_zones: &'static str,
    pub cost_usd: i32,
    pub exo_load_offset_kg: f64,
    /// Environmental Heat Retention penalty (`+6` for Full Riot/Breacher Suit, else `0`).
    pub heat_retention_delta: i32,
}

satya_engine_core::impl_catalog_logistics!(ArmorProfile, mass: weight_kg, cost: cost_usd);

macro_rules! ar {
    ($id:ident, $name:literal, $edged:expr, $ice:expr, $bal:expr, $vis:expr, $btd:expr, $wt:expr, $zones:literal, $cost:expr, $exo:expr, $heat:expr) => {
        ArmorProfile {
            id: ArmorProfileId::$id,
            name: $name,
            pr_edged: $edged,
            pr_icepick_flechette: $ice,
            pr_ballistic: $bal,
            pr_visor_weak_spot: $vis,
            blunt_trauma_dampening_btd: $btd,
            weight_kg: $wt,
            encumbered_zones: $zones,
            cost_usd: $cost,
            exo_load_offset_kg: $exo,
            heat_retention_delta: $heat,
        }
    };
}

/// Canonical 7-entry Armor Catalog (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §8.1).
pub const ARMOR_CATALOG: [ArmorProfile; 7] = [
    ar!(
        HeavyLeatherSynthWeaveJacket,
        "Heavy Leather / Synth-Weave Jacket",
        2,
        2,
        1,
        1,
        1,
        2.5,
        "Torso, Arms",
        350,
        0.0,
        0
    ),
    ar!(
        ConcealableSoftKevlarVestNij3a,
        "Concealable Soft Kevlar Vest (NIJ IIIA)",
        2,
        1,
        4,
        4,
        2,
        2.2,
        "Torso (Concealed)",
        800,
        0.0,
        0
    ),
    ar!(
        LightweightUhmwpePatrolCarrierNij3,
        "Lightweight UHMWPE Patrol Carrier (NIJ III / RF1)",
        5,
        5,
        6,
        6,
        4,
        4.8,
        "Torso (Vital Organs)",
        1600,
        0.0,
        0
    ),
    ar!(
        TacticalPlateCarrierLevel4,
        "Tactical Plate Carrier (Level IV Ceramic)",
        6,
        6,
        8,
        8,
        5,
        8.5,
        "Torso (Vital Organs)",
        2400,
        0.0,
        0
    ),
    ar!(
        BallisticCombatHelmetVisor,
        "Ballistic Combat Helmet + Visor",
        5,
        5,
        4,
        3,
        4,
        1.6,
        "Head, Neck, Face",
        950,
        0.0,
        0
    ),
    ar!(
        FullRiotBreacherSuit,
        "Full Riot / Breacher Suit",
        6,
        5,
        5,
        5,
        6,
        16.0,
        "Full Body",
        4500,
        0.0,
        6
    ),
    ar!(
        ValkyrieReconExoCarapace2035,
        "2035 \"Valkyrie\" Recon Exo-Carapace",
        8,
        8,
        9,
        9,
        8,
        18.5,
        "Full Body (Powered)",
        45000,
        20.0,
        0
    ),
];

impl_static_catalog!(ArmorProfileId => ArmorProfile : ARMOR_CATALOG);

#[must_use]
pub const fn canonical_armor_catalog() -> &'static [ArmorProfile] {
    ArmorProfileId::CATALOG
}

satya_engine_core::define_coded_enum! {
    /// Incoming weapon damage type for Armor `PR` vs. `BABT` and anatomical wound resolution
    /// (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §8.2, `docs/ttrpg/05-combat/melee_combat.md` §4.2).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum WeaponDamageType [count = 5] {
        /// Cutting / Slashing edge (`PR_Edged`; laceration & escalated bleed on penetration).
        Cutting => {
            code: "cutting",
            label: "Cutting / Slashing",
            aliases: ["edged", "slash", "slashing", "cut"]
        },
        /// Broad-blade Impaling / Stabbing thrust (`PR_Edged`; deep core cavity trauma on penetration).
        Impaling => {
            code: "impaling",
            label: "Impaling / Stabbing",
            aliases: ["stab", "stabbing", "pierce", "piercing", "thrust"]
        },
        /// Narrow-point Icepick thrust, Rapier/Foil point, or Flechette needle (`pr_icepick_flechette`).
        IcepickOrFlechette => {
            code: "icepick_or_flechette",
            label: "Narrow Impaling / Icepick / Flechette",
            aliases: ["icepick", "flechette", "narrow_pierce"]
        },
        /// Ballistic firearm projectile or high-velocity fragment (`PR_Ballistic`).
        Ballistic => { code: "ballistic", label: "Ballistic / Fragment", aliases: ["bullet"] },
        /// Pure Crushing / Blunt impact (`BABT = max(0, Effective Raw Impact - BTD)`).
        Blunt => {
            code: "blunt",
            label: "Crushing / Blunt Impact",
            aliases: ["crush", "crushing", "impact"]
        },
    }
}

/// Result of resolving an attack's Penetration (`Effective Pen`) and Impact against an [`ArmorProfile`]
/// (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §4.2 & §8.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArmorImpactOutcome {
    /// Effective Penetration $\text{Effective Pen} = \text{Base Pen} + \lfloor \max(0, \text{Net Successes}) / 2 \rfloor$.
    pub effective_pen: i32,
    pub active_armor_pr: i32,
    pub penetrated: bool,
    pub babt_trauma: i32,
    pub penetrating_trauma: i32,
    pub total_effective_trauma: i32,
    pub causes_bleed: bool,
    pub armor_pr_degradation: i32,
}

/// Resolves **Armor Penetration (`PR`) vs. Behind-Armor Blunt Trauma (`BABT`)**
/// (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §4.2, line 257 & §8.2, lines 453–465).
pub fn resolve_armor_impact(
    armor: &ArmorProfile,
    damage_type: WeaponDamageType,
    raw_impact: i32,
    base_pen: i32,
    net_successes: i32,
    hits_visor_weak_spot: bool,
) -> ArmorImpactOutcome {
    let bonus_margin = net_successes.max(0).div_euclid(2);
    let effective_pen = base_pen + bonus_margin;
    let effective_raw_impact = raw_impact + bonus_margin;
    let active_armor_pr = match damage_type {
        WeaponDamageType::Cutting | WeaponDamageType::Impaling => armor.pr_edged,
        WeaponDamageType::IcepickOrFlechette => armor.pr_icepick_flechette,
        WeaponDamageType::Ballistic => {
            if hits_visor_weak_spot {
                armor.pr_visor_weak_spot
            } else {
                armor.pr_ballistic
            }
        }
        WeaponDamageType::Blunt => armor.pr_edged.max(armor.pr_ballistic),
    };

    if damage_type == WeaponDamageType::Blunt || effective_pen <= active_armor_pr {
        let backface_impulse = match damage_type {
            WeaponDamageType::Blunt | WeaponDamageType::Ballistic => effective_raw_impact,
            WeaponDamageType::Cutting => effective_raw_impact.div_euclid(2),
            WeaponDamageType::Impaling | WeaponDamageType::IcepickOrFlechette => {
                effective_raw_impact.div_euclid(3)
            }
        };
        let babt_trauma = (backface_impulse - armor.blunt_trauma_dampening_btd).max(0);
        let armor_pr_degradation = if damage_type != WeaponDamageType::Blunt
            && armor.id == ArmorProfileId::TacticalPlateCarrierLevel4
            && raw_impact >= 6
        {
            1
        } else {
            0
        };
        ArmorImpactOutcome {
            effective_pen,
            active_armor_pr,
            penetrated: false,
            babt_trauma,
            penetrating_trauma: 0,
            total_effective_trauma: babt_trauma,
            causes_bleed: false,
            armor_pr_degradation,
        }
    } else {
        let penetrating_trauma = (effective_raw_impact - active_armor_pr).max(0);
        let overmatch = effective_pen - active_armor_pr;
        let armor_pr_degradation = if overmatch >= 4 { 2 } else { 1 };
        ArmorImpactOutcome {
            effective_pen,
            active_armor_pr,
            penetrated: true,
            babt_trauma: 0,
            penetrating_trauma,
            total_effective_trauma: penetrating_trauma,
            causes_bleed: true,
            armor_pr_degradation,
        }
    }
}

// ============================================================================
// Weapon & Equipment Reliability (`Rel`) & Malfunctions (§6.1 – §6.2)
// ============================================================================

/// Canonical Equipment Quality & Reliability (`Rel`) classes
/// (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §6.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeaponReliabilityClass {
    /// **Improvised / Salvaged / Fouled (`Rel = -3`)**: Scrap firearms, corroded ammo, unmaintained cyber-joints.
    ImprovisedOrSalvaged,
    /// **Cheap / Street-Clone / Delicate High-Tech (`Rel = -1`)**: 3D-printed polymers, knockoff electronics.
    CheapStreetClone,
    /// **Standard Commercial / Military Issue (`Rel = 0`)**: Factory-spec service pistols, standard carbines.
    StandardCommercialOrIssue,
    /// **Rugged Military Classic (`Rel = +2`)**: Loose-tolerance battle rifles, revolvers, forged cold steel.
    RuggedMilitaryClassic,
    /// **Custom Match-Grade / Master-Tuned (`Rel = +3`)**: Hand-fitted aerospace-coated weapons maintained daily.
    CustomMatchGradeTuned,
}

impl WeaponReliabilityClass {
    /// Returns the canonical numeric Reliability rating $\text{Rel} \in [-4, +4]$.
    #[must_use]
    pub const fn reliability_rating(self) -> i32 {
        match self {
            Self::ImprovisedOrSalvaged => -3,
            Self::CheapStreetClone => -1,
            Self::StandardCommercialOrIssue => 0,
            Self::RuggedMilitaryClassic => 2,
            Self::CustomMatchGradeTuned => 3,
        }
    }
}

/// Severity of a Weapon or Equipment Malfunction (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §6.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MalfunctionKind {
    /// Weapon cycles normally (`0` clearance ticks).
    None,
    /// **Minor Malfunction (Stovepipe / Misfeed / Sensor Glitch)**:
    /// Current shot resolves, then weapon requires an `8-tick` Immediate Action (`Tap-Rack`) to clear (or drops `-1` Tool Tier).
    MinorMalfunctionStovepipe,
    /// **Major Malfunction (Double-Feed / Failure to Extract / Overheat)**:
    /// Shot fails; requires `20–32 ticks` (a full complex action) and a *Gunsmithing & Armorer* (`DEX/ANA`) check to strip and clear.
    MajorMalfunctionDoubleFeed,
}

/// Outcome of checking a cascade roll for Weapon/Equipment Malfunction
/// (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §6.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeaponMalfunctionOutcome {
    /// Effective Reliability rating (`Rel`) clamped to `-4..=+4`.
    pub effective_reliability: i32,
    pub malfunction_kind: MalfunctionKind,
    pub clearance_ticks: i32,
    pub tool_tier_degradation: i32,
}

/// Evaluates whether a [`CascadeRollOutcome`] triggers a Weapon or Equipment Malfunction
/// (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §6.2 & §9.2 line 530).
pub fn evaluate_weapon_malfunction(
    roll: &CascadeRollOutcome,
    reliability_rel: i32,
    environmental_fouling: i32,
) -> WeaponMalfunctionOutcome {
    let rel = reliability_rel.clamp(-4, 4);
    let fouling = environmental_fouling.max(0);

    let (malfunction_kind, clearance_ticks, tool_tier_degradation) = match roll.outcome_kind {
        CascadeOutcomeKind::SuccessWithComplication if roll.raw_botches > rel => {
            (MalfunctionKind::MinorMalfunctionStovepipe, 8, 1)
        }
        CascadeOutcomeKind::BotchFailure => {
            if roll.effective_botches + fouling > 2 + rel {
                (MalfunctionKind::MajorMalfunctionDoubleFeed, 26, 2)
            } else if roll.effective_botches + fouling > rel {
                (MalfunctionKind::MinorMalfunctionStovepipe, 8, 1)
            } else {
                (MalfunctionKind::None, 0, 0)
            }
        }
        _ => (MalfunctionKind::None, 0, 0),
    };

    WeaponMalfunctionOutcome {
        effective_reliability: rel,
        malfunction_kind,
        clearance_ticks,
        tool_tier_degradation,
    }
}

/// Applies `30 minutes` of Downtime **Preventative Maintenance** with *Gunsmithing & Armorer* (`DEX/ANA`)
/// (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §6.2).
pub fn apply_preventative_maintenance(
    base_reliability: i32,
    _current_fouling: i32,
    armorer_successes: i32,
) -> (i32, i32) {
    let bonus = i32::from(armorer_successes >= 1);
    ((base_reliability + bonus).clamp(-4, 4), 0)
}
