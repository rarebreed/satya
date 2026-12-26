//! # Melee Attack Modes (`Cutting`, `Impaling`, `IcepickOrFlechette`, `Blunt`) & Anatomical Wound Resolution
//!
//! Canonical Rust implementation of `docs/ttrpg/05-combat/melee_combat.md` §4.2 and
//! `docs/ttrpg/06-health-and-survival/health_and_trauma.md` §3.1:
//! - **Cutting / Slashing (`Cutting`)**: Escalated hemorrhage (`+1` Grade + weapon bleed bonus)
//!   and extremity tendon/muscle shear (`-2` additional limb aspect ceiling penalty).
//! - **Impaling / Stabbing (`Impaling`, `IcepickOrFlechette`)**: Deep wound channels on Core/Vital
//!   zones (`+2` effective trauma, internal organ perforation, high visceral/arterial bleed).
//! - **Crushing / Blunt (`Blunt`)**: Zero penetration (`0` external bleed except scalp/brow splits),
//!   full kinetic transfer into Armor `BABT`, `+1` systemic Wound Shock on Tier 2+ hits, fracture/dislocation
//!   risk, and localized `Stunned`, `Nausea`, `Disarm`, or `Prone` triggers.

use serde::{Deserialize, Serialize};

use crate::ranged_combat::{
    ArmorImpactOutcome, ArmorProfileId, WeaponDamageType, resolve_armor_impact,
};
use satya_engine_survival::health_survival::{HemorrhageGrade, HitLocationId};
use satya_engine_survival::status_and_triage::{
    StructuralWoundTier, classify_structural_wound_tier,
};

/// Per-attack-mode mechanical specification for a melee weapon's `Swing` or `Thrust`
/// (`docs/ttrpg/05-combat/melee_combat.md` §4–§4.2).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MeleeAttackModeSpec {
    pub damage_type: WeaponDamageType,
    /// Optional `POW` multiplier override for this mode (e.g. `0.65` for baton *punyo* jab).
    pub pow_multiplier_override: Option<f64>,
    pub base_pen: i32,
    pub trauma_bonus: i32,
    pub bleed_grade_bonus: i32,
    /// True for heavy forward-weighted choppers (axes, kukri, machete) whose stopped cuts still
    /// deliver full kinetic `BABT` through armor.
    pub heavy_chopper_babt: bool,
}

impl Default for MeleeAttackModeSpec {
    fn default() -> Self {
        Self {
            damage_type: WeaponDamageType::Blunt,
            pow_multiplier_override: None,
            base_pen: 0,
            trauma_bonus: 0,
            bleed_grade_bonus: 0,
            heavy_chopper_babt: false,
        }
    }
}

/// Input parameters for resolving a landed melee blow against armor and anatomy
/// (`docs/ttrpg/05-combat/melee_combat.md` §4.2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MeleeWoundInput {
    /// Scaled kinetic `strike_impact` from [`crate::combat_techniques::TechniqueTriadResolution`].
    pub strike_impact: f64,
    pub mode: MeleeAttackModeSpec,
    /// Additional penetration modifier from the active technique (e.g. `+1` for `Thrust`).
    pub technique_pen_mod: i32,
    /// Net cascade successes ($\Delta M \ge 1$).
    pub net_successes: i32,
    pub hit_location: HitLocationId,
    /// Optional worn armor covering the struck hit location (`None` = unarmored).
    pub armor: Option<ArmorProfileId>,
    /// True if targeting a helmet visor weak spot.
    pub hits_visor_weak_spot: bool,
    /// Target's Wound Shock Resistance (`WSR = HLT + floor(DIS / 2)`).
    pub target_wsr: i32,
}

impl Default for MeleeWoundInput {
    fn default() -> Self {
        Self {
            strike_impact: 4.0,
            mode: MeleeAttackModeSpec::default(),
            technique_pen_mod: 0,
            net_successes: 1,
            hit_location: HitLocationId::ChestRibcageLungs,
            armor: None,
            hits_visor_weak_spot: false,
            target_wsr: 10,
        }
    }
}

/// Complete Zero-HP anatomical trauma outcome of a landed melee strike
/// (`docs/ttrpg/05-combat/melee_combat.md` §4.2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeleeWoundResolution {
    pub damage_type: WeaponDamageType,
    pub hit_location: HitLocationId,
    pub armor_outcome: ArmorImpactOutcome,
    pub effective_trauma: i32,
    pub wound_tier: Option<StructuralWoundTier>,
    pub hemorrhage_grade: HemorrhageGrade,
    pub wound_shock_added: i32,
    pub extra_limb_ceiling_penalty: i32,
    pub fracture_or_dislocation: bool,
    pub internal_organ_perforation: bool,
    pub triggered_conditions: Vec<String>,
    pub clinical_summary: String,
}

#[must_use]
const fn is_extremity_zone(loc: HitLocationId) -> bool {
    matches!(
        loc,
        HitLocationId::FootAnkle
            | HitLocationId::CalfShin
            | HitLocationId::KneeJoint
            | HitLocationId::ThighFemur
            | HitLocationId::ShoulderClavicleScapula
            | HitLocationId::UpperArmElbowForearm
            | HitLocationId::WristHandFingers
    )
}

#[must_use]
const fn is_arterial_zone(loc: HitLocationId) -> bool {
    matches!(
        loc,
        HitLocationId::ThighFemur
            | HitLocationId::UpperArmElbowForearm
            | HitLocationId::NeckThroatCarotidCervical
            | HitLocationId::VitalThoracicHeartSpineAorta
    )
}

#[must_use]
const fn is_core_vital_zone(loc: HitLocationId) -> bool {
    matches!(
        loc,
        HitLocationId::AbdomenGutLiverSpleen
            | HitLocationId::ChestRibcageLungs
            | HitLocationId::VitalThoracicHeartSpineAorta
            | HitLocationId::NeckThroatCarotidCervical
            | HitLocationId::HeadCraniumFaceJawEyes
    )
}

/// Resolves a melee strike's damage type (`Cutting`, `Impaling`, `IcepickOrFlechette`, or `Blunt`)
/// through worn Armor (`PR` vs. `BABT`) and into Satya's anatomical Zero-HP trauma tracks.
#[must_use]
pub fn resolve_melee_wound(input: &MeleeWoundInput) -> MeleeWoundResolution {
    let raw_impact = (input.strike_impact.round() as i32 + input.mode.trauma_bonus).max(0);
    let base_pen = (input.mode.base_pen + input.technique_pen_mod).max(0);
    let bonus_margin = input.net_successes.max(0).div_euclid(2);

    let mut armor_outcome = match input.armor {
        Some(armor_id) => {
            let armor = armor_id.spec();
            let mut outcome = resolve_armor_impact(
                armor,
                input.mode.damage_type,
                raw_impact,
                base_pen,
                input.net_successes,
                input.hits_visor_weak_spot,
            );
            if !outcome.penetrated
                && input.mode.damage_type == WeaponDamageType::Cutting
                && input.mode.heavy_chopper_babt
            {
                let babt = (raw_impact + bonus_margin - armor.blunt_trauma_dampening_btd).max(0);
                outcome.babt_trauma = babt;
                outcome.total_effective_trauma = babt;
            }
            outcome
        }
        None => {
            let effective_raw = raw_impact + bonus_margin;
            let penetrated = input.mode.damage_type != WeaponDamageType::Blunt;
            ArmorImpactOutcome {
                effective_pen: base_pen + bonus_margin,
                active_armor_pr: 0,
                penetrated,
                babt_trauma: if penetrated { 0 } else { effective_raw },
                penetrating_trauma: if penetrated { effective_raw } else { 0 },
                total_effective_trauma: effective_raw,
                causes_bleed: penetrated,
                armor_pr_degradation: 0,
            }
        }
    };

    let mut effective_trauma = armor_outcome.total_effective_trauma;
    let mut extra_limb_ceiling_penalty = 0;
    let mut fracture_or_dislocation = false;
    let mut internal_organ_perforation = false;
    let mut triggered_conditions = Vec::new();

    if armor_outcome.penetrated
        && effective_trauma > 0
        && matches!(
            input.mode.damage_type,
            WeaponDamageType::Impaling | WeaponDamageType::IcepickOrFlechette
        )
        && is_core_vital_zone(input.hit_location)
    {
        effective_trauma += 2;
        armor_outcome.penetrating_trauma += 2;
        armor_outcome.total_effective_trauma = effective_trauma;
        internal_organ_perforation = true;
        triggered_conditions.push("Internal Organ / Cavity Perforation (+2 Core Trauma)".to_string());
    }

    let wound_tier = classify_structural_wound_tier(effective_trauma);
    let mut wound_shock_added = wound_tier.map_or(0, |t| t.wound_shock_added(input.target_wsr));
    let mut hemorrhage_grade = HemorrhageGrade::Grade0None;

    if let Some(tier) = wound_tier {
        let tier_num = i32::from(tier.tier_number());
        let is_blunt_impact =
            input.mode.damage_type == WeaponDamageType::Blunt || !armor_outcome.penetrated;

        if is_blunt_impact {
            hemorrhage_grade = if input.hit_location == HitLocationId::HeadCraniumFaceJawEyes
                && tier_num >= 2
            {
                HemorrhageGrade::Grade1Capillary
            } else {
                HemorrhageGrade::Grade0None
            };
            if tier_num >= 2 {
                wound_shock_added += 1;
                fracture_or_dislocation = true;
                triggered_conditions.push("Blunt Fracture / Dislocation Risk (+1 Shock)".to_string());
            }
            match input.hit_location {
                HitLocationId::HeadCraniumFaceJawEyes => {
                    if tier_num >= 2 {
                        triggered_conditions.push("Stunned / Concussed".to_string());
                    } else {
                        triggered_conditions.push("Dazed".to_string());
                    }
                }
                HitLocationId::AbdomenGutLiverSpleen => {
                    triggered_conditions.push("Nausea / Winded".to_string());
                }
                HitLocationId::WristHandFingers if tier_num >= 2 => {
                    triggered_conditions.push("Forced Disarm Check (Wrist Trauma)".to_string());
                }
                HitLocationId::KneeJoint if tier_num >= 2 => {
                    triggered_conditions.push("Forced Prone Check (Knee Collapse)".to_string());
                }
                _ => {}
            }
        } else {
            match input.mode.damage_type {
                WeaponDamageType::Cutting => {
                    let mut bleed = tier_num + 1 + input.mode.bleed_grade_bonus;
                    if is_arterial_zone(input.hit_location) && tier_num >= 2 {
                        bleed = bleed.max(4);
                    }
                    hemorrhage_grade = HemorrhageGrade::from_grade_number(bleed.clamp(1, 4));
                    if is_extremity_zone(input.hit_location) {
                        extra_limb_ceiling_penalty = 2;
                        triggered_conditions.push(
                            "Tendon / Muscle Laceration (-2 Extra Limb Cap)".to_string(),
                        );
                    }
                }
                WeaponDamageType::Impaling | WeaponDamageType::IcepickOrFlechette => {
                    let mut bleed = if input.mode.damage_type == WeaponDamageType::IcepickOrFlechette
                        && !is_core_vital_zone(input.hit_location)
                        && !is_arterial_zone(input.hit_location)
                        && tier_num <= 2
                    {
                        1
                    } else {
                        tier_num
                    };
                    if is_core_vital_zone(input.hit_location) && tier_num >= 2 {
                        bleed = bleed.max(3);
                    }
                    if is_arterial_zone(input.hit_location) && tier_num >= 3 {
                        bleed = 4;
                    }
                    hemorrhage_grade = HemorrhageGrade::from_grade_number(bleed.clamp(1, 4));
                }
                WeaponDamageType::Ballistic | WeaponDamageType::Blunt => {
                    hemorrhage_grade = HemorrhageGrade::from_grade_number(tier_num.clamp(1, 4));
                }
            }
        }
    }

    let tier_label = wound_tier.map_or("None (Absorbed)", |t| match t {
        StructuralWoundTier::Tier1Superficial => "Tier 1 (Superficial)",
        StructuralWoundTier::Tier2Moderate => "Tier 2 (Moderate)",
        StructuralWoundTier::Tier3SevereFracture => "Tier 3 (Severe / Fracture)",
        StructuralWoundTier::Tier4CriticalMaiming => "Tier 4 (Critical / Maiming)",
        StructuralWoundTier::Tier5CatastrophicLethal => "Tier 5 (Catastrophic)",
    });
    let clinical_summary = format!(
        "{} on {} -> {} (Trauma {}, {}, Shock +{})",
        input.mode.damage_type.label(),
        input.hit_location.label(),
        tier_label,
        effective_trauma,
        hemorrhage_grade.short_badge(),
        wound_shock_added
    );

    MeleeWoundResolution {
        damage_type: input.mode.damage_type,
        hit_location: input.hit_location,
        armor_outcome,
        effective_trauma,
        wound_tier,
        hemorrhage_grade,
        wound_shock_added,
        extra_limb_ceiling_penalty,
        fracture_or_dislocation,
        internal_organ_perforation,
        triggered_conditions,
        clinical_summary,
    }
}
