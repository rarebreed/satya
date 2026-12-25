//! # Carry Locations, Holsters, Load-Bearing Rigs, Backpacks & 2035 Field Equipment (`06-health-and-survival`, `05-combat`)
//!
//! Canonical Rust implementation of granular equipment carry tracking:
//! - **`CarrySlotKind` (24 slots)**: Hands, slings, holsters (thigh drop-leg, OWB, chest mount,
//!   IWB appendix, shoulder rig, small-of-back, ankle), pockets, tactical LBE pouches, and
//!   backpack compartments with exact access times (`Ticks` / seconds) and concealment vs. overt visibility.
//! - **`LoadBearingRigId` (`LOAD_BEARING_CATALOG`, 16 entries)**: Holsters, slings, ammo carriers,
//!   armor plate rigs, and backpacks/cases (`12L` sling through `55L` rucksack & hard Pelican case)
//!   with per-pack compartment access timings, weight capacity, ergonomic multipliers, and quick-release.
//! - **`DroneControlLinkMode` (4 modes)**: Fly-by-Wire (Fiber Tether), Encrypted RF (`FHSS`),
//!   Point-to-Point (`FSO Laser` / `mmWave`), and Autonomous Onboard (`AI 2.0`).
//! - **`EXPANDED_FIELD_GEAR_CATALOG` (42 items) + Zero-Duplication Bridge**: Smart tech, comms,
//!   hacking/EW gear, drone controllers, ammo packs, mundane EDC, plus dynamic resolution of
//!   `ordnance:*`, `optic:*`, and `nonfirearm:*` catalog entries.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::engineering_design::{BulletConstructionKind, build_custom_ammunition_profile};
use satya_engine_combat::ballistics::{AmmoCaliberId, FirearmCategory};
use satya_engine_combat::environment_vehicles::{
    CarryErgonomicMethod, EncumbranceEvaluation, FieldGearItem, evaluate_encumbrance_load,
};
use satya_engine_combat::explosives_and_arsenal::{
    ExplosiveOrdnanceId, NonFirearmWeaponId, TacticalOpticOrGearId,
};
use satya_engine_core::primitives::BlackMarketRestrictionClass;
use satya_engine_core::{define_coded_enum, impl_static_catalog};

// ============================================================================
// 1. Carry Locations, Access Times & Concealment
// ============================================================================

define_coded_enum! {
    /// Physical carry location or mounting point for any weapon, armor piece, or field item.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    #[repr(usize)]
    pub enum CarrySlotKind [count = 24] {
        // Hands & Slings
        #[default]
        InHandsReady => {
            code: "IN_HANDS_READY",
            label: "In Hands (Ready)",
            aliases: ["HANDS", "READY"],
        },
        SinglePointBungeeSling => {
            code: "SLING_SINGLE_POINT",
            label: "Single-Point Tactical Sling (Chest)",
            aliases: ["SINGLE_POINT_SLING"],
        },
        TwoPointTacticalSling => {
            code: "SLING_TWO_POINT",
            label: "Two-Point Quick-Adjust Sling",
            aliases: ["TWO_POINT_SLING", "SLING"],
        },
        BackScabbardOrSling => {
            code: "BACK_SCABBARD_SLING",
            label: "Back Scabbard / Slung Across Back",
            aliases: ["BACK_SLING", "SCABBARD"],
        },
        // Holsters
        HolsterDropLegThigh => {
            code: "HOLSTER_DROP_LEG_THIGH",
            label: "Drop-Leg Thigh Holster (3t · Overt)",
            aliases: ["THIGH_HOLSTER", "DROP_LEG"],
        },
        HolsterOwbHipBelt => {
            code: "HOLSTER_OWB_HIP_BELT",
            label: "OWB Belt Holster (4t · Overt)",
            aliases: ["OWB_HOLSTER", "BELT_HOLSTER"],
        },
        HolsterChestPlateMount => {
            code: "HOLSTER_CHEST_PLATE_MOUNT",
            label: "Chest / Plate-Mounted Holster (4t · Overt)",
            aliases: ["CHEST_HOLSTER"],
        },
        HolsterIwbAppendix => {
            code: "HOLSTER_IWB_APPENDIX",
            label: "IWB Appendix Concealed Holster (5t · Concealed)",
            aliases: ["IWB_APPENDIX", "AIWB"],
        },
        HolsterShoulderRig => {
            code: "HOLSTER_SHOULDER_RIG",
            label: "Underarm Shoulder Holster Rig (6t · Concealed)",
            aliases: ["SHOULDER_HOLSTER"],
        },
        HolsterIwbHipSmallOfBack => {
            code: "HOLSTER_IWB_HIP_SOB",
            label: "IWB Hip / Small-of-Back Holster (7t · Concealed)",
            aliases: ["IWB_HIP", "SMALL_OF_BACK"],
        },
        HolsterAnkleCuff => {
            code: "HOLSTER_ANKLE_CUFF",
            label: "Ankle Cuff Deep-Conceal Holster (12t · Deep)",
            aliases: ["ANKLE_HOLSTER"],
        },
        // Body & Clothing Pockets
        WornOnBodyOrHead => {
            code: "WORN_ON_BODY",
            label: "Worn on Body / Head / Wrist (0t)",
            aliases: ["WORN", "BODY"],
        },
        JacketOrShirtPocket => {
            code: "POCKET_JACKET_SHIRT",
            label: "Jacket / Shirt Pocket (5t · Concealed)",
            aliases: ["JACKET_POCKET"],
        },
        TrouserFrontPocket => {
            code: "POCKET_TROUSER_FRONT",
            label: "Trouser Front / EDC Pocket (6t · Concealed)",
            aliases: ["TROUSER_POCKET", "POCKET"],
        },
        CargoPantPocket => {
            code: "POCKET_CARGO_THIGH",
            label: "Cargo Pant Thigh Pocket (8t · Semi-Concealed)",
            aliases: ["CARGO_POCKET"],
        },
        HiddenStashOrBootPocket => {
            code: "POCKET_HIDDEN_STASH",
            label: "Hidden Collar / Boot Stash Pocket (14t · Deep)",
            aliases: ["BOOT_POCKET", "STASH_POCKET"],
        },
        // Tactical Load-Bearing Pouches
        DutyBeltPouchOrClip => {
            code: "LBE_DUTY_BELT_POUCH",
            label: "Duty Belt Pouch / Clip (4t · Overt)",
            aliases: ["DUTY_BELT", "BELT_POUCH"],
        },
        ChestRigMagOrAdminPouch => {
            code: "LBE_CHEST_RIG_POUCH",
            label: "Chest Rig Mag / Admin Pouch (5t · Overt)",
            aliases: ["CHEST_RIG_POUCH", "CHEST_RIG"],
        },
        PlateCarrierMollePouch => {
            code: "LBE_PLATE_CARRIER_MOLLE",
            label: "Plate Carrier MOLLE Pouch (6t · Overt)",
            aliases: ["PLATE_CARRIER_POUCH", "MOLLE_POUCH"],
        },
        BandolierOrAmmoCarrier => {
            code: "LBE_BANDOLIER_CARRIER",
            label: "Bandolier / Dedicated Ammo Carrier (5t · Overt)",
            aliases: ["BANDOLIER", "AMMO_CARRIER"],
        },
        // Pack / Case Compartments
        PackExternalQuickPocket => {
            code: "PACK_EXTERNAL_QUICK",
            label: "Pack External Quick / Side Pocket",
            aliases: ["PACK_QUICK"],
        },
        PackQuickAdminPocket => {
            code: "PACK_ADMIN_POCKET",
            label: "Pack Admin / Organizer Pocket",
            aliases: ["PACK_ADMIN"],
        },
        PackMainCompartment => {
            code: "PACK_MAIN_COMPARTMENT",
            label: "Pack Main Compartment",
            aliases: ["PACK_MAIN", "BACKPACK"],
        },
        PackDeepBuried => {
            code: "PACK_DEEP_BURIED",
            label: "Pack Deep / Bottom-Buried Stowage",
            aliases: ["PACK_DEEP"],
        },
    }
}

impl CarrySlotKind {
    /// Base draw/retrieve time in Count-Up Ticks (`1 Tick = 0.25s`) before pack-type overrides.
    #[must_use]
    pub const fn base_access_ticks(self) -> i32 {
        match self {
            Self::InHandsReady | Self::WornOnBodyOrHead => 0,
            Self::SinglePointBungeeSling => 2,
            Self::TwoPointTacticalSling | Self::HolsterDropLegThigh => 3,
            Self::HolsterOwbHipBelt | Self::HolsterChestPlateMount | Self::DutyBeltPouchOrClip => 4,
            Self::HolsterIwbAppendix
            | Self::JacketOrShirtPocket
            | Self::ChestRigMagOrAdminPouch
            | Self::BandolierOrAmmoCarrier => 5,
            Self::HolsterShoulderRig | Self::TrouserFrontPocket | Self::PlateCarrierMollePouch => 6,
            Self::HolsterIwbHipSmallOfBack => 7,
            Self::BackScabbardOrSling | Self::CargoPantPocket | Self::PackExternalQuickPocket => 8,
            Self::HolsterAnkleCuff => 12,
            Self::HiddenStashOrBootPocket | Self::PackQuickAdminPocket => 14,
            Self::PackMainCompartment => 22,
            Self::PackDeepBuried => 34,
        }
    }

    /// Default ergonomic distribution multiplier when not inside a specific [`LoadBearingRigId`] container.
    #[must_use]
    pub const fn default_ergonomic_method(self) -> CarryErgonomicMethod {
        match self {
            Self::InHandsReady => CarryErgonomicMethod::CarriedInHandsOrBody,
            Self::SinglePointBungeeSling
            | Self::TwoPointTacticalSling
            | Self::BackScabbardOrSling
            | Self::PackExternalQuickPocket
            | Self::PackQuickAdminPocket
            | Self::PackMainCompartment
            | Self::PackDeepBuried => CarryErgonomicMethod::BalancedWebbingOrRucksack,
            _ => CarryErgonomicMethod::TailoredArmorOrDutyBelt,
        }
    }

    /// Returns `true` when this slot represents a compartment inside a backpack, sling bag, or case.
    #[must_use]
    pub const fn is_pack_slot(self) -> bool {
        matches!(
            self,
            Self::PackExternalQuickPocket
                | Self::PackQuickAdminPocket
                | Self::PackMainCompartment
                | Self::PackDeepBuried
        )
    }

    /// Returns `true` when mounting gear here makes concealment impossible in casual observation
    /// (e.g., thigh drop-leg holsters, chest plate holsters, overt plate carriers, or unslung weapons in hand).
    #[must_use]
    pub const fn is_overt_impossible_to_conceal(self) -> bool {
        matches!(
            self,
            Self::InHandsReady
                | Self::SinglePointBungeeSling
                | Self::TwoPointTacticalSling
                | Self::BackScabbardOrSling
                | Self::HolsterDropLegThigh
                | Self::HolsterOwbHipBelt
                | Self::HolsterChestPlateMount
                | Self::DutyBeltPouchOrClip
                | Self::ChestRigMagOrAdminPouch
                | Self::PlateCarrierMollePouch
                | Self::BandolierOrAmmoCarrier
        )
    }

    /// Base hidden/visual observation difficulty modifier ($\Delta_{\text{ext}}$ added to an observer trying to spot the item).
    #[must_use]
    pub const fn base_spot_delta_ext(self) -> i32 {
        match self {
            Self::InHandsReady
            | Self::SinglePointBungeeSling
            | Self::TwoPointTacticalSling
            | Self::BackScabbardOrSling
            | Self::HolsterDropLegThigh
            | Self::HolsterChestPlateMount
            | Self::ChestRigMagOrAdminPouch
            | Self::PlateCarrierMollePouch
            | Self::BandolierOrAmmoCarrier => -4,
            Self::HolsterOwbHipBelt | Self::DutyBeltPouchOrClip | Self::WornOnBodyOrHead => 0,
            Self::CargoPantPocket | Self::PackExternalQuickPocket => 2,
            Self::HolsterIwbHipSmallOfBack | Self::JacketOrShirtPocket => 3,
            Self::HolsterIwbAppendix | Self::HolsterShoulderRig | Self::TrouserFrontPocket => 4,
            Self::PackQuickAdminPocket => 5,
            Self::HolsterAnkleCuff | Self::HiddenStashOrBootPocket | Self::PackMainCompartment => 6,
            Self::PackDeepBuried => 8,
        }
    }

    /// UI grouping bucket for `<optgroup>` dropdowns.
    #[must_use]
    pub const fn group_label(self) -> &'static str {
        match self {
            Self::InHandsReady
            | Self::SinglePointBungeeSling
            | Self::TwoPointTacticalSling
            | Self::BackScabbardOrSling => "Hands & Slings",
            Self::HolsterDropLegThigh
            | Self::HolsterOwbHipBelt
            | Self::HolsterChestPlateMount
            | Self::HolsterIwbAppendix
            | Self::HolsterShoulderRig
            | Self::HolsterIwbHipSmallOfBack
            | Self::HolsterAnkleCuff => "Holsters",
            Self::WornOnBodyOrHead
            | Self::JacketOrShirtPocket
            | Self::TrouserFrontPocket
            | Self::CargoPantPocket
            | Self::HiddenStashOrBootPocket => "Clothing & Pockets",
            Self::DutyBeltPouchOrClip
            | Self::ChestRigMagOrAdminPouch
            | Self::PlateCarrierMollePouch
            | Self::BandolierOrAmmoCarrier => "Tactical LBE & Plate Rigs",
            Self::PackExternalQuickPocket
            | Self::PackQuickAdminPocket
            | Self::PackMainCompartment
            | Self::PackDeepBuried => "Pack / Bag Compartments",
        }
    }

    /// Aggregated carry-zone label for per-zone weight breakdown.
    #[must_use]
    pub const fn zone_key(self) -> &'static str {
        match self {
            Self::InHandsReady
            | Self::SinglePointBungeeSling
            | Self::TwoPointTacticalSling
            | Self::BackScabbardOrSling => "Hands & Slings",
            Self::HolsterDropLegThigh
            | Self::HolsterOwbHipBelt
            | Self::HolsterIwbAppendix
            | Self::HolsterShoulderRig
            | Self::HolsterIwbHipSmallOfBack
            | Self::HolsterAnkleCuff
            | Self::DutyBeltPouchOrClip => "Holsters & Duty Belt",
            Self::HolsterChestPlateMount
            | Self::ChestRigMagOrAdminPouch
            | Self::PlateCarrierMollePouch
            | Self::BandolierOrAmmoCarrier => "Chest / Plate Rigs & Ammo LBE",
            Self::WornOnBodyOrHead => "Worn on Body / Armor",
            Self::JacketOrShirtPocket
            | Self::TrouserFrontPocket
            | Self::CargoPantPocket
            | Self::HiddenStashOrBootPocket => "Clothing & Pockets",
            Self::PackExternalQuickPocket
            | Self::PackQuickAdminPocket
            | Self::PackMainCompartment
            | Self::PackDeepBuried => "Backpacks & Cases",
        }
    }
}

// ============================================================================
// 2. Load-Bearing Equipment: Holsters, Ammo Carriers, Plate Rigs & Backpacks
// ============================================================================

define_coded_enum! {
    /// Classification of load-bearing equipment.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum LoadBearingCategory [count = 4] {
        HolsterOrSling => { code: "HOLSTER_SLING", label: "Holsters & Slings" },
        AmmoCarrierOrBelt => { code: "AMMO_CARRIER", label: "Ammo Carriers & Duty Belts" },
        ArmorPlateRig => { code: "PLATE_RIG", label: "Armor Plate & Chest Rigs" },
        BackpackOrBag => { code: "BACKPACK_BAG", label: "Backpacks & Cases" },
    }
}

define_coded_enum! {
    /// Canonical 16-entry catalog of holsters, tactical belts, ammo carriers, plate rigs, and backpacks.
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum LoadBearingRigId [count = 16] {
        DropLegThighHolsterRig => {
            code: "DROP_LEG_THIGH_HOLSTER",
            label: "Drop-Leg Retention Thigh Holster",
            aliases: ["THIGH_HOLSTER"],
        },
        ConcealedIwbKydexHolster => {
            code: "CONCEALED_IWB_KYDEX",
            label: "Concealed IWB Kydex Holster",
            aliases: ["IWB_HOLSTER"],
        },
        UnderarmShoulderHolsterRig => {
            code: "UNDERARM_SHOULDER_HOLSTER",
            label: "Underarm Horizontal Shoulder Holster Rig",
            aliases: ["SHOULDER_HOLSTER"],
        },
        QuickAdjustTwoPointSling => {
            code: "QUICK_ADJUST_2PT_SLING",
            label: "Quick-Adjust 2-Point Padded Rifle Sling",
            aliases: ["TWO_POINT_SLING"],
        },
        TacticalWarBeltMolle => {
            code: "TACTICAL_WAR_BELT_MOLLE",
            label: "Two-Piece MOLLE Tactical War Belt",
            aliases: ["WAR_BELT", "DUTY_BELT"],
        },
        MicroChestRigAmmoCarrier => {
            code: "MICRO_CHEST_RIG_AMMO",
            label: "Modular Micro Chest Rig (4x Mag + Admin)",
            aliases: ["CHEST_RIG"],
        },
        HeavyPlceWebbingAmmoHarness => {
            code: "HEAVY_PLCE_WEBBING",
            label: "Heavy PLCE Load-Bearing Webbing & Ammo Harness",
            aliases: ["PLCE_HARNESS"],
        },
        ShotgunBandolierAndAmmoBelt => {
            code: "SHOTGUN_BANDOLIER_BELT",
            label: "25-Shell Bandolier & Speed-Strip Ammo Carrier",
            aliases: ["BANDOLIER"],
        },
        LowProfileSlickPlateCarrierRig => {
            code: "SLICK_PLATE_CARRIER_RIG",
            label: "Low-Profile Slick Armor Plate Rig (Elastic Cummerbund)",
            aliases: ["SLICK_CARRIER"],
        },
        ModularMolleArmorPlateRig => {
            code: "MODULAR_MOLLE_PLATE_RIG",
            label: "Modular MOLLE Tactical Armor Plate Rig (Quick-Release)",
            aliases: ["MOLLE_PLATE_CARRIER"],
        },
        SlingCrossbodyPack12L => {
            code: "SLING_CROSSBODY_PACK_12L",
            label: "12L Tactical Crossbody Sling Pack",
            aliases: ["SLING_PACK_12L"],
        },
        UrbanCommuterDaypack20L => {
            code: "URBAN_DAYPACK_20L",
            label: "20L Low-Vis Urban Commuter Daypack (Faraday Sleeve)",
            aliases: ["DAYPACK_20L"],
        },
        ClamshellAssaultPack28L => {
            code: "CLAMSHELL_ASSAULT_PACK_28L",
            label: "28L Full-Zip Clamshell Assault Pack",
            aliases: ["ASSAULT_PACK_28L"],
        },
        TopLoadingRucksack55L => {
            code: "TOP_LOAD_RUCKSACK_55L",
            label: "55L Internal-Frame Top-Loading Expedition Rucksack",
            aliases: ["RUCKSACK_55L"],
        },
        DuffleGrabBag45L => {
            code: "DUFFLE_GRAB_BAG_45L",
            label: "45L Heavy Cordura Grab Duffel Bag",
            aliases: ["DUFFLE_45L"],
        },
        HardShellPelicanCase35L => {
            code: "HARDSHELL_PELICAN_CASE_35L",
            label: "35L IP67 EMP-Shielded Hard Transit Case",
            aliases: ["PELICAN_CASE_35L"],
        },
    }
}

/// Physical mass, capacity, ergonomic multiplier, concealment, and access-time profile of a [`LoadBearingRigId`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct LoadBearingRigSpec {
    pub id: LoadBearingRigId,
    pub category: LoadBearingCategory,
    pub empty_mass_kg: f64,
    pub max_load_kg: f64,
    pub volume_liters: f64,
    pub ergonomic_method: CarryErgonomicMethod,
    /// Access ticks for `[PackExternalQuick, PackAdmin, PackMain, PackDeep]` (for backpacks/cases) or `[0; 4]`.
    pub compartment_access_ticks: [i32; 4],
    /// Draw-time delta applied when drawing from this holster/sling (`-1` = faster draw).
    pub draw_ticks_delta: i32,
    pub quick_release_ticks: i32,
    pub is_overt_impossible_to_conceal: bool,
    pub concealment_spot_delta_ext: i32,
    pub cost_usd: u32,
    pub access_class: BlackMarketRestrictionClass,
    pub notes: &'static str,
}

macro_rules! lbe {
    (
        $id:ident, $cat:ident, $mass:expr, $max:expr, $vol:expr, $erg:ident,
        [$t0:expr, $t1:expr, $t2:expr, $t3:expr], $draw:expr, $qr:expr,
        $overt:expr, $spot:expr, $cost:expr, $acc:ident, $notes:literal
    ) => {
        LoadBearingRigSpec {
            id: LoadBearingRigId::$id,
            category: LoadBearingCategory::$cat,
            empty_mass_kg: $mass,
            max_load_kg: $max,
            volume_liters: $vol,
            ergonomic_method: CarryErgonomicMethod::$erg,
            compartment_access_ticks: [$t0, $t1, $t2, $t3],
            draw_ticks_delta: $draw,
            quick_release_ticks: $qr,
            is_overt_impossible_to_conceal: $overt,
            concealment_spot_delta_ext: $spot,
            cost_usd: $cost,
            access_class: BlackMarketRestrictionClass::$acc,
            notes: $notes,
        }
    };
}

/// Canonical 16-entry catalog of holsters, ammo carriers, armor plate rigs, and backpacks.
pub const LOAD_BEARING_CATALOG: [LoadBearingRigSpec; 16] = [
    lbe!(
        DropLegThighHolsterRig,
        HolsterOrSling,
        0.38,
        2.5,
        1.0,
        TailoredArmorOrDutyBelt,
        [0, 0, 0, 0],
        0,
        4,
        true,
        -4,
        185,
        Class1LicensedCivilian,
        "Active-retention thigh platform; blazing 3-tick (0.75s) draw, impossible to conceal."
    ),
    lbe!(
        ConcealedIwbKydexHolster,
        HolsterOrSling,
        0.14,
        1.5,
        0.5,
        TailoredArmorOrDutyBelt,
        [0, 0, 0, 0],
        0,
        6,
        false,
        4,
        95,
        Class1LicensedCivilian,
        "Slim Kydex inside-waistband holster; +4 Spot Δ_ext concealment under shirt/jacket."
    ),
    lbe!(
        UnderarmShoulderHolsterRig,
        HolsterOrSling,
        0.42,
        2.2,
        1.2,
        TailoredArmorOrDutyBelt,
        [0, 0, 0, 0],
        0,
        6,
        false,
        4,
        210,
        Class1LicensedCivilian,
        "Leather/nylon shoulder rig with twin mag counter-balance; fast seated/vehicle draw."
    ),
    lbe!(
        QuickAdjustTwoPointSling,
        HolsterOrSling,
        0.22,
        14.0,
        0.4,
        BalancedWebbingOrRucksack,
        [0, 0, 0, 0],
        0,
        2,
        true,
        -4,
        85,
        Class1LicensedCivilian,
        "Cam-lock padded 2-point rifle sling; keeps long gun retained during transitions/climbing."
    ),
    lbe!(
        TacticalWarBeltMolle,
        AmmoCarrierOrBelt,
        0.65,
        8.0,
        4.0,
        TailoredArmorOrDutyBelt,
        [0, 0, 0, 0],
        0,
        3,
        true,
        -3,
        240,
        Class1LicensedCivilian,
        "Stiffened Tegris inner/outer battle belt; holds holster, IFAK, dump pouch, and 3 mags."
    ),
    lbe!(
        MicroChestRigAmmoCarrier,
        AmmoCarrierOrBelt,
        0.78,
        10.0,
        6.0,
        TailoredArmorOrDutyBelt,
        [0, 0, 0, 0],
        0,
        4,
        true,
        -4,
        290,
        Class1LicensedCivilian,
        "Low-bulk chest rig: 4x rifle/SMG mags, 2x pistol/tool pouches, radio wing, admin GP."
    ),
    lbe!(
        HeavyPlceWebbingAmmoHarness,
        AmmoCarrierOrBelt,
        1.45,
        18.0,
        14.0,
        BalancedWebbingOrRucksack,
        [0, 0, 0, 0],
        0,
        6,
        true,
        -4,
        340,
        Class1LicensedCivilian,
        "H-harness patrol webbing distributing heavy ammo belts & canteens across hips."
    ),
    lbe!(
        ShotgunBandolierAndAmmoBelt,
        AmmoCarrierOrBelt,
        0.48,
        5.0,
        2.5,
        TailoredArmorOrDutyBelt,
        [0, 0, 0, 0],
        0,
        3,
        true,
        -4,
        75,
        Class1LicensedCivilian,
        "25-loop elastic 12-gauge shell & 40mm grenade carrier for rapid single-shell top-offs."
    ),
    lbe!(
        LowProfileSlickPlateCarrierRig,
        ArmorPlateRig,
        0.95,
        12.0,
        5.0,
        TailoredArmorOrDutyBelt,
        [0, 0, 0, 0],
        1,
        6,
        false,
        2,
        320,
        Class2LawEnforcementParamilitary,
        "Concealable under heavy coat; elastic cummerbund holds 3 mags + radio + Level III/IV plates."
    ),
    lbe!(
        ModularMolleArmorPlateRig,
        ArmorPlateRig,
        1.65,
        22.0,
        10.0,
        TailoredArmorOrDutyBelt,
        [0, 0, 0, 0],
        0,
        4,
        true,
        -4,
        580,
        Class2LawEnforcementParamilitary,
        "Laser-cut MOLLE overt plate rig with quick-release shoulder/cummerbund tubes (4t jettison)."
    ),
    lbe!(
        SlingCrossbodyPack12L,
        BackpackOrBag,
        0.75,
        8.0,
        12.0,
        SlungOrAsymmetricPack,
        [6, 10, 14, 20],
        0,
        3,
        false,
        2,
        165,
        Class1LicensedCivilian,
        "Rotates chest-forward for fast 14-tick main access; asymmetric 1.3x ergonomic factor."
    ),
    lbe!(
        UrbanCommuterDaypack20L,
        BackpackOrBag,
        1.05,
        14.0,
        20.0,
        BalancedWebbingOrRucksack,
        [8, 14, 20, 28],
        0,
        6,
        false,
        3,
        210,
        Class1LicensedCivilian,
        "Civilian blend gray-man pack with padded Faraday RF-shielded cyber-deck/tablet sleeve."
    ),
    lbe!(
        ClamshellAssaultPack28L,
        BackpackOrBag,
        1.55,
        22.0,
        28.0,
        BalancedWebbingOrRucksack,
        [6, 12, 18, 24],
        0,
        4,
        true,
        -3,
        360,
        Class1LicensedCivilian,
        "180-deg clamshell zip opens flat (18t main vs 30t top-load); quick-release sternum/shoulder buckles."
    ),
    lbe!(
        TopLoadingRucksack55L,
        BackpackOrBag,
        2.40,
        38.0,
        55.0,
        BalancedWebbingOrRucksack,
        [10, 16, 30, 44],
        0,
        4,
        true,
        -4,
        490,
        Class1LicensedCivilian,
        "Internal aluminum stay + padded hip belt (1.0x up to 38kg); deep buried gear takes 44t (11s)."
    ),
    lbe!(
        DuffleGrabBag45L,
        BackpackOrBag,
        1.25,
        30.0,
        45.0,
        SlungOrAsymmetricPack,
        [8, 14, 22, 32],
        0,
        2,
        false,
        1,
        140,
        Class1LicensedCivilian,
        "Single-strap vehicle grab bag; drops in 2 ticks, but 1.3x asymmetric carry drag."
    ),
    lbe!(
        HardShellPelicanCase35L,
        BackpackOrBag,
        4.20,
        25.0,
        35.0,
        CarriedInHandsOrBody,
        [12, 20, 28, 36],
        0,
        2,
        true,
        -2,
        420,
        Class1LicensedCivilian,
        "Crushproof IP67 + EMP-gasketed hard case for precision rifles/drones; 1.5x hand-carry drag."
    ),
];

impl_static_catalog!(LoadBearingRigId => LoadBearingRigSpec : LOAD_BEARING_CATALOG);

/// Returns all 16 canonical load-bearing rigs, holsters, plate carriers, and backpacks.
#[must_use]
pub const fn canonical_load_bearing_catalog() -> &'static [LoadBearingRigSpec] {
    &LOAD_BEARING_CATALOG
}

impl LoadBearingRigSpec {
    /// Returns the access time in Count-Up Ticks for `slot` when stowed inside this container.
    #[must_use]
    pub const fn compartment_ticks_for_slot(&self, slot: CarrySlotKind) -> i32 {
        match slot {
            CarrySlotKind::PackExternalQuickPocket => self.compartment_access_ticks[0],
            CarrySlotKind::PackQuickAdminPocket => self.compartment_access_ticks[1],
            CarrySlotKind::PackMainCompartment => self.compartment_access_ticks[2],
            CarrySlotKind::PackDeepBuried => self.compartment_access_ticks[3],
            _ => slot.base_access_ticks() + self.draw_ticks_delta,
        }
    }
}

// ============================================================================
// 3. Drone Control Link Architectures (2035)
// ============================================================================

define_coded_enum! {
    /// Command-and-control link architecture for UAVs and UGVs.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum DroneControlLinkMode [count = 4] {
        /// Micro-optic fiber spool physical tether: immune to RF jamming & DF triangulation, tethered range limit.
        FlyByWireFiberTether => {
            code: "FLY_BY_WIRE",
            label: "Fly-by-Wire (Micro-Fiber Tether)",
            aliases: ["FIBER", "FBW", "WIRED"],
        },
        /// Frequency-hopping encrypted FHSS/MANET radio link: flexible NLOS, vulnerable to high-power EW/DF.
        RfEncryptedFhss => {
            code: "RF_FHSS",
            label: "Encrypted RF (FHSS / MANET)",
            aliases: ["RF", "FHSS", "MANET"],
        },
        /// Free-space optical laser or narrow-beam mmWave link: ultra-low LPI/LPD, requires LoS tracking.
        PointToPointLaserOrDirectional => {
            code: "POINT_TO_POINT",
            label: "Point-to-Point (FSO Laser / mmWave)",
            aliases: ["P2P", "LASER_LINK", "OPTICAL_P2P"],
        },
        /// Onboard AI 2.0 waypoint/mission autonomy: zero continuous uplink emissions, vulnerable to Faraday/edge drift.
        AutonomousOnboardAi => {
            code: "AUTONOMOUS_AI",
            label: "Autonomous Onboard (AI 2.0 / Waypoint)",
            aliases: ["AUTONOMOUS", "WAYPOINT", "AI_ONBOARD"],
        },
    }
}

impl DroneControlLinkMode {
    /// Whether this control link radiates detectable omnidirectional RF emissions.
    #[must_use]
    pub const fn radiates_omnidirectional_rf(self) -> bool {
        matches!(self, Self::RfEncryptedFhss)
    }

    /// Whether this link is susceptible to broadband RF barrage jamming.
    #[must_use]
    pub const fn susceptible_to_rf_jamming(self) -> bool {
        matches!(self, Self::RfEncryptedFhss)
    }
}

// ============================================================================
// 4. Carry Access, Concealment & Multi-Container Loadout Evaluation
// ============================================================================

/// Evaluated access timing, ergonomic factor, and concealment signature for one carried item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemCarryAssessment {
    pub slot: CarrySlotKind,
    pub container: Option<LoadBearingRigId>,
    pub access_ticks: i32,
    pub access_seconds: f64,
    pub ergonomic_method: CarryErgonomicMethod,
    pub is_overt_impossible_to_conceal: bool,
    /// Positive = harder for an observer to spot (`+4` concealed, `+6` deep). Negative = overt.
    pub spot_delta_ext: i32,
    pub concealment_label: &'static str,
}

/// Evaluates draw/access ticks, ergonomic carry multiplier, and concealment vs. overt signature for one item.
#[must_use]
pub fn evaluate_item_carry_access(
    slot: CarrySlotKind,
    container: Option<LoadBearingRigId>,
    item_length_cm: f64,
    item_mass_kg: f64,
) -> ItemCarryAssessment {
    let base_ticks = match container {
        Some(rig_id) if slot.is_pack_slot() => {
            let t = rig_id.spec().compartment_ticks_for_slot(slot);
            if t > 0 { t } else { slot.base_access_ticks() }
        }
        Some(rig_id) => (slot.base_access_ticks() + rig_id.spec().draw_ticks_delta).max(0),
        None => slot.base_access_ticks(),
    };
    let bulky_extra_ticks = if item_length_cm > 65.0 && slot.is_pack_slot() {
        6
    } else if item_length_cm > 35.0 && matches!(slot, CarrySlotKind::HolsterShoulderRig) {
        2
    } else {
        0
    };
    let access_ticks = (base_ticks + bulky_extra_ticks).max(0);
    let access_seconds = f64::from(access_ticks) * 0.25;

    let ergonomic_method = match container {
        Some(rig_id) => rig_id.spec().ergonomic_method,
        None => slot.default_ergonomic_method(),
    };

    let container_overt = container.is_some_and(|r| r.spec().is_overt_impossible_to_conceal);
    let too_long_for_conceal = !slot.is_pack_slot() && item_length_cm > 32.0;
    let is_overt = slot.is_overt_impossible_to_conceal() || container_overt || too_long_for_conceal;

    let mut spot_delta_ext = if let Some(rig_id) = container {
        if slot.is_pack_slot() {
            slot.base_spot_delta_ext()
                .max(rig_id.spec().concealment_spot_delta_ext)
        } else {
            slot.base_spot_delta_ext() + (rig_id.spec().concealment_spot_delta_ext / 2)
        }
    } else {
        slot.base_spot_delta_ext()
    };

    if !slot.is_pack_slot() && item_length_cm > 22.0 && !is_overt {
        spot_delta_ext -= 2;
    } else if item_mass_kg < 0.25 && !is_overt {
        spot_delta_ext += 1;
    }

    let concealment_label = if is_overt {
        "Impossible to Conceal (Overt)"
    } else if spot_delta_ext >= 6 {
        "Deep Concealment"
    } else if spot_delta_ext >= 3 {
        "Concealed"
    } else {
        "Low-Profile / Printing Risk"
    };

    ItemCarryAssessment {
        slot,
        container,
        access_ticks,
        access_seconds,
        ergonomic_method,
        is_overt_impossible_to_conceal: is_overt,
        spot_delta_ext,
        concealment_label,
    }
}

/// Input descriptor for one carried item passed to [`evaluate_loadout_summary`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoadoutItemInput {
    pub unit_mass_kg: f64,
    pub quantity: u32,
    pub length_cm: f64,
    pub slot: CarrySlotKind,
    pub container: Option<LoadBearingRigId>,
    pub counts_as_worn_armor: bool,
}

/// Aggregated mass & capacity telemetry for one equipped [`LoadBearingRigId`] container or rig.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContainerLoadSummary {
    pub rig_id: LoadBearingRigId,
    pub empty_mass_kg: f64,
    pub contents_mass_kg: f64,
    pub total_mass_kg: f64,
    pub max_load_kg: f64,
    pub overloaded: bool,
    pub quick_release_ticks: i32,
}

/// Complete loadout weight, container capacity, zone weight breakdown, and pack-drop encumbrance evaluation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoadoutCarrySummary {
    pub encumbrance: EncumbranceEvaluation,
    pub post_pack_drop_encumbrance: EncumbranceEvaluation,
    pub has_pack_to_drop: bool,
    pub containers: Vec<ContainerLoadSummary>,
    pub zone_weights_kg: BTreeMap<String, f64>,
    pub overt_item_count: usize,
    pub has_unslung_bulky_load: bool,
}

/// Evaluates full-body encumbrance, per-container weights, per-zone weights, and quick-release pack-drop relief.
#[must_use]
pub fn evaluate_loadout_summary(
    mas_kg: f64,
    for_stat: i32,
    rigs: &[LoadBearingRigId],
    items: &[LoadoutItemInput],
    exo_frame_offset_kg: f64,
) -> LoadoutCarrySummary {
    use satya_engine_combat::environment_vehicles::CarriedLoadItem;

    let mut all_loads: Vec<CarriedLoadItem> = Vec::with_capacity(rigs.len() + items.len());
    let mut dropped_loads: Vec<CarriedLoadItem> = Vec::with_capacity(rigs.len() + items.len());
    let mut zone_weights_kg: BTreeMap<String, f64> = BTreeMap::new();
    let mut contents_by_rig: BTreeMap<LoadBearingRigId, f64> = BTreeMap::new();
    let mut has_pack_to_drop = false;
    let mut overt_item_count = 0usize;
    let mut has_unslung_bulky_load = false;

    for &rig_id in rigs {
        let spec = rig_id.spec();
        let load = CarriedLoadItem {
            mass_kg: spec.empty_mass_kg,
            carry_method: spec.ergonomic_method,
        };
        all_loads.push(load);
        let zone = match spec.category {
            LoadBearingCategory::HolsterOrSling | LoadBearingCategory::AmmoCarrierOrBelt => {
                "Holsters & Duty Belt"
            }
            LoadBearingCategory::ArmorPlateRig => "Chest / Plate Rigs & Ammo LBE",
            LoadBearingCategory::BackpackOrBag => "Backpacks & Cases",
        };
        *zone_weights_kg.entry(zone.to_string()).or_insert(0.0) += spec.empty_mass_kg;
        if spec.category == LoadBearingCategory::BackpackOrBag {
            has_pack_to_drop = true;
        } else {
            dropped_loads.push(load);
        }
        if spec.is_overt_impossible_to_conceal {
            overt_item_count += 1;
        }
    }

    for item in items {
        let qty = f64::from(item.quantity.max(1));
        let total_mass = item.unit_mass_kg.max(0.0) * qty;
        let assess = evaluate_item_carry_access(
            item.slot,
            item.container,
            item.length_cm,
            item.unit_mass_kg,
        );
        let load = CarriedLoadItem {
            mass_kg: total_mass,
            carry_method: assess.ergonomic_method,
        };
        all_loads.push(load);

        if let Some(rig_id) = item.container {
            *contents_by_rig.entry(rig_id).or_insert(0.0) += total_mass;
        }
        let zone = if item.counts_as_worn_armor && item.slot == CarrySlotKind::WornOnBodyOrHead {
            "Worn on Body / Armor"
        } else {
            item.slot.zone_key()
        };
        *zone_weights_kg.entry(zone.to_string()).or_insert(0.0) += total_mass;

        let in_dropped_pack = item.slot.is_pack_slot()
            || item
                .container
                .is_some_and(|r| r.spec().category == LoadBearingCategory::BackpackOrBag);
        if in_dropped_pack {
            has_pack_to_drop = true;
        } else {
            dropped_loads.push(load);
        }

        if assess.is_overt_impossible_to_conceal {
            overt_item_count += 1;
        }
        if item.length_cm > 80.0
            && matches!(
                assess.ergonomic_method,
                CarryErgonomicMethod::CarriedInHandsOrBody
            )
        {
            has_unslung_bulky_load = true;
        }
    }

    let containers = rigs
        .iter()
        .map(|&rig_id| {
            let spec = rig_id.spec();
            let contents = contents_by_rig.get(&rig_id).copied().unwrap_or(0.0);
            let total = spec.empty_mass_kg + contents;
            ContainerLoadSummary {
                rig_id,
                empty_mass_kg: spec.empty_mass_kg,
                contents_mass_kg: contents,
                total_mass_kg: total,
                max_load_kg: spec.max_load_kg,
                overloaded: spec.max_load_kg > 0.0 && contents > spec.max_load_kg,
                quick_release_ticks: spec.quick_release_ticks,
            }
        })
        .collect();

    LoadoutCarrySummary {
        encumbrance: evaluate_encumbrance_load(mas_kg, for_stat, &all_loads, exo_frame_offset_kg),
        post_pack_drop_encumbrance: evaluate_encumbrance_load(
            mas_kg,
            for_stat,
            &dropped_loads,
            exo_frame_offset_kg,
        ),
        has_pack_to_drop,
        containers,
        zone_weights_kg,
        overt_item_count,
        has_unslung_bulky_load,
    }
}

// ============================================================================
// 5. Expanded 2035 Field Equipment, Tech, Comms, Hacking, Drone & EDC Catalog
// ============================================================================

/// Canonical preset metadata for field, electronic warfare, drone control, ammo, and mundane EDC equipment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FieldGearPresetMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub mass_kg: f64,
    pub carry_method: CarryErgonomicMethod,
    pub default_slot: CarrySlotKind,
    pub length_cm: f64,
    pub tool_mod: i32,
    pub cost_usd: u32,
    pub drone_link_mode: Option<DroneControlLinkMode>,
    pub notes: &'static str,
}

satya_engine_core::impl_catalog_logistics!(FieldGearPresetMeta, mass: mass_kg, cost: cost_usd);

impl FieldGearPresetMeta {
    /// Materializes a [`FieldGearItem`] from this static metadata row.
    #[must_use]
    pub fn to_field_gear_item(self) -> FieldGearItem {
        FieldGearItem {
            id: self.id.to_string(),
            name: self.name.to_string(),
            category: self.category.to_string(),
            mass_kg: self.mass_kg,
            carry_method: self.carry_method,
            tool_mod: self.tool_mod,
            notes: self.notes.to_string(),
        }
    }
}

macro_rules! fg_meta {
    ($id:literal, $name:literal, $cat:literal, $mass:expr, $erg:ident, $slot:ident, $len:expr, $tmod:expr, $cost:expr, $dmode:expr, $notes:literal) => {
        FieldGearPresetMeta {
            id: $id,
            name: $name,
            category: $cat,
            mass_kg: $mass,
            carry_method: CarryErgonomicMethod::$erg,
            default_slot: CarrySlotKind::$slot,
            length_cm: $len,
            tool_mod: $tmod,
            cost_usd: $cost,
            drone_link_mode: $dmode,
            notes: $notes,
        }
    };
}

/// Canonical 42-entry 2035 Field Tech, Comms, Hacking, Drone Control, Medical, Ammo & Mundane EDC catalog.
pub const EXPANDED_FIELD_GEAR_CATALOG: &[FieldGearPresetMeta] = &[
    // --- Core 6 Tactical Kits (preserve exact original IDs & masses) ---
    fg_meta!(
        "trauma_kit_pro",
        "Trauma & Vascular Surgery Field Kit",
        "Medical",
        3.2,
        BalancedWebbingOrRucksack,
        PackMainCompartment,
        28.0,
        -1,
        1400,
        None,
        "Class B surgical kit · Δ_tool -1 · Stops Grade 3–4 arterial bleeds"
    ),
    fg_meta!(
        "ifak_cat_tourniquet",
        "IFAK + 2x CAT Tourniquets & Hemostatic Gauze",
        "Medical",
        0.8,
        TailoredArmorOrDutyBelt,
        DutyBeltPouchOrClip,
        16.0,
        0,
        240,
        None,
        "20–24 Ticks field stabilization · Morphine auto-injector (-1 Shock)"
    ),
    fg_meta!(
        "comms_tac_mesh",
        "Encrypted Multi-Band Tactical Comms & HUD Link",
        "Comms/P2P",
        0.6,
        TailoredArmorOrDutyBelt,
        PlateCarrierMollePouch,
        18.0,
        -1,
        1850,
        None,
        "Zero-latency squad telemetry · Δ_tool -1 on SIGINT/Coordination"
    ),
    fg_meta!(
        "nvg_thermal_binocs",
        "Multi-Spectral NVG / Thermal Fusion Optics",
        "Optics/Survival",
        0.9,
        TailoredArmorOrDutyBelt,
        WornOnBodyOrHead,
        18.0,
        -2,
        6400,
        None,
        "Negates darkness Δ_ext · Thermal/IR signature overlay"
    ),
    fg_meta!(
        "cyber_deck_analyzer",
        "Ruggedized Cyber-Deck & RF Logic Analyzer",
        "Hacking/EW",
        1.8,
        BalancedWebbingOrRucksack,
        PackQuickAdminPocket,
        26.0,
        -1,
        3200,
        None,
        "Class B hardware interface · Δ_tool -1 on Cyber/Avionics"
    ),
    fg_meta!(
        "eva_mag_thruster_pack",
        "Zero-G EVA Cold-Gas Thruster & Mag-Tether Rig",
        "Optics/Survival",
        4.5,
        BalancedWebbingOrRucksack,
        WornOnBodyOrHead,
        42.0,
        -1,
        8500,
        None,
        "Prevents Zero-G Adrift state · 120 m/s delta-v reserve"
    ),
    // --- Smart Tech & Wearables (2035) ---
    fg_meta!(
        "smartphone_civilian_2035",
        "2035 Civilian Smartphone (eSIM / Biometric Vault)",
        "Smart Tech",
        0.19,
        TailoredArmorOrDutyBelt,
        TrouserFrontPocket,
        15.5,
        0,
        1100,
        None,
        "Satellite SOS + local LLM assistant; emits cell/BLE beacons unless Airplane/Faraday."
    ),
    fg_meta!(
        "smartphone_hardened_burner",
        "GrapheneOS Hardened Burner Phone (Hardware Killswitches)",
        "Smart Tech",
        0.18,
        TailoredArmorOrDutyBelt,
        JacketOrShirtPocket,
        15.0,
        -1,
        650,
        None,
        "Physical mic/modem/GPS cutoff switches; Δ_tool -1 on counter-surveillance OPSEC."
    ),
    fg_meta!(
        "smart_glasses_ar_civilian",
        "MicroLED AR Smart Glasses (Civilian Look-Alike)",
        "Smart Tech",
        0.05,
        TailoredArmorOrDutyBelt,
        WornOnBodyOrHead,
        14.0,
        -1,
        950,
        None,
        "Hands-free map/translation/telemetry overlay; indistinguishable from prescription frames."
    ),
    fg_meta!(
        "smart_glasses_tactical_hud",
        "Ballistic AR Tactical Glasses (Thermal/Lidar Pairable)",
        "Smart Tech",
        0.09,
        TailoredArmorOrDutyBelt,
        WornOnBodyOrHead,
        15.0,
        -2,
        2400,
        None,
        "MIL-PRF ballistic eyepro + encrypted FPV/drone & teammate BFT HUD feed (-2 Observe)."
    ),
    fg_meta!(
        "faraday_signal_pouch",
        "Double-Layer Nickel-Copper Faraday Signal Pouch",
        "Smart Tech",
        0.12,
        TailoredArmorOrDutyBelt,
        CargoPantPocket,
        19.0,
        -2,
        75,
        None,
        "-80 dB RF attenuation seals phones/keyfobs from IMSI catchers and remote wakeups."
    ),
    // --- Radios & Point-to-Point Communications ---
    fg_meta!(
        "radio_handheld_uhf_dmr",
        "AES-256 Encrypted UHF/VHF Tactical Handheld Radio",
        "Comms/P2P",
        0.38,
        TailoredArmorOrDutyBelt,
        ChestRigMagOrAdminPouch,
        22.0,
        -1,
        780,
        None,
        "5W digital push-to-talk (5-8 km urban); detectable by RF DF when transmitting."
    ),
    fg_meta!(
        "radio_manpack_sdr_multiband",
        "Multi-Band Manpack SDR & SATCOM Relay Transceiver",
        "Comms/P2P",
        2.90,
        BalancedWebbingOrRucksack,
        PackMainCompartment,
        32.0,
        -2,
        5400,
        None,
        "30 MHz–6 GHz frequency-hopping mesh + LEO SATCOM burst uplink (-2 Comms/EW)."
    ),
    fg_meta!(
        "comms_p2p_optical_laser",
        "Point-to-Point FSO IR Laser Optical Transceiver",
        "Comms/P2P",
        0.85,
        BalancedWebbingOrRucksack,
        PackQuickAdminPocket,
        24.0,
        -2,
        3600,
        None,
        "Zero RF emissions! Narrow-beam line-of-sight optical data link (up to 4 km clear air)."
    ),
    fg_meta!(
        "comms_p2p_mmwave_burst",
        "60 GHz Directional mmWave Point-to-Point Burst Bridge",
        "Comms/P2P",
        0.62,
        BalancedWebbingOrRucksack,
        PlateCarrierMollePouch,
        20.0,
        -1,
        2700,
        None,
        "Oxygen-absorbed 60 GHz LPI directional link; physically unreadable beyond ~800m."
    ),
    fg_meta!(
        "comms_subvocal_bone_conduction",
        "Throat-Mic Subvocal + Bone-Conduction Earpiece",
        "Comms/P2P",
        0.14,
        TailoredArmorOrDutyBelt,
        WornOnBodyOrHead,
        12.0,
        -1,
        420,
        None,
        "Allows whispered comms inside loud gunfire or stealth (-2 HEA voice signature)."
    ),
    // --- Hacking & Electronic Warfare ---
    fg_meta!(
        "hacking_rf_multitool_pocket",
        "Pocket Sub-GHz / NFC / BLE RF Pentest Multi-Tool",
        "Hacking/EW",
        0.16,
        TailoredArmorOrDutyBelt,
        JacketOrShirtPocket,
        12.0,
        -1,
        320,
        None,
        "Clones RFID badges, replays sub-GHz garage/gate fobs, and sniffs BLE beacons."
    ),
    fg_meta!(
        "hacking_physical_tap_implant",
        "Air-Gap Ethernet/Fiber Hardware Tap & PoE Implant",
        "Hacking/EW",
        0.24,
        TailoredArmorOrDutyBelt,
        CargoPantPocket,
        14.0,
        -2,
        1450,
        None,
        "Mandatory physical tap for AirGappedScadaEnclave; Δ_tool -2 on covert persistence."
    ),
    fg_meta!(
        "hacking_sdr_spectrum_sniffer",
        "Wideband Handheld SDR Spectrum Analyzer & DF Antenna",
        "Hacking/EW",
        0.95,
        BalancedWebbingOrRucksack,
        PackExternalQuickPocket,
        25.0,
        -2,
        2900,
        None,
        "Locates hidden StingRays, bugs, and drone controllers via directional RSSI sweep."
    ),
    fg_meta!(
        "ew_portable_rf_jammer",
        "Directional Dual-Band Portable RF Barrage Jammer",
        "Hacking/EW",
        2.60,
        BalancedWebbingOrRucksack,
        PackMainCompartment,
        34.0,
        -2,
        4500,
        None,
        "Disrupts unshielded RF drones/links within 120m; lights up enemy RF DF sensors."
    ),
    // --- Drone Control Gear (4 Link Architectures) ---
    fg_meta!(
        "drone_ctrl_fbw_fiber_spool",
        "Fly-by-Wire Optical Micro-Fiber Spool & Ground Console (5 km)",
        "Drone Control",
        1.75,
        BalancedWebbingOrRucksack,
        PackMainCompartment,
        26.0,
        -2,
        2600,
        Some(DroneControlLinkMode::FlyByWireFiberTether),
        "Link: Fly-by-Wire · 100% immune to RF jamming & DF triangulation; 5 km fiber tether."
    ),
    fg_meta!(
        "drone_ctrl_rf_fpv_console",
        "Encrypted FHSS Dual-Stick FPV Ground Control Station",
        "Drone Control",
        1.10,
        BalancedWebbingOrRucksack,
        ChestRigMagOrAdminPouch,
        24.0,
        -1,
        1950,
        Some(DroneControlLinkMode::RfEncryptedFhss),
        "Link: Encrypted RF (FHSS) · 8 km NLOS mesh control; emits traceable RF bursts."
    ),
    fg_meta!(
        "drone_ctrl_p2p_optical_tracker",
        "Point-to-Point Auto-Tracking Laser / mmWave Drone Relay",
        "Drone Control",
        2.20,
        BalancedWebbingOrRucksack,
        PackMainCompartment,
        32.0,
        -2,
        5200,
        Some(DroneControlLinkMode::PointToPointLaserOrDirectional),
        "Link: Point-to-Point · Zero omnidirectional RF; requires unobstructed LoS cone."
    ),
    fg_meta!(
        "drone_ctrl_autonomous_tablet",
        "AI 2.0 Autonomous Swarm Mission Planner Tablet",
        "Drone Control",
        0.72,
        TailoredArmorOrDutyBelt,
        ChestRigMagOrAdminPouch,
        22.0,
        -2,
        3800,
        Some(DroneControlLinkMode::AutonomousOnboardAi),
        "Link: Autonomous AI 2.0 · Uploads waypoints pre-launch; drone flies radio-silent."
    ),
    fg_meta!(
        "drone_micro_scout_pocket",
        "Foldable Micro-Scout Pocket Quadrotor (0.25 kg + Spare Bat)",
        "Drone Control",
        0.35,
        TailoredArmorOrDutyBelt,
        CargoPantPocket,
        16.0,
        -1,
        850,
        Some(DroneControlLinkMode::RfEncryptedFhss),
        "28 min quiet flight · EO/IR micro-gimbal · Pairs with RF, P2P, or Autonomous tablet."
    ),
    // --- Additional Tactical Optics / Survival ---
    fg_meta!(
        "headlamp_ir_white",
        "Dual-Beam Red/IR/White Helmet & Pocket Headlamp",
        "Optics/Survival",
        0.11,
        TailoredArmorOrDutyBelt,
        WornOnBodyOrHead,
        8.0,
        -1,
        110,
        None,
        "Hands-free task illumination; IR strobe mode for friendly IFF under NVGs."
    ),
    fg_meta!(
        "lockpick_bypass_roll",
        "Titanium Lockpick, Shim & Under-Door Bypass Roll",
        "Technical",
        0.32,
        TailoredArmorOrDutyBelt,
        CargoPantPocket,
        17.0,
        -1,
        280,
        None,
        "Class A mechanical bypass kit · Δ_tool -1 on pin-tumbler & latch manipulation."
    ),
    fg_meta!(
        "hydration_bladder_2l",
        "2.0L Insulated Hydration Bladder & Water Filter Straw",
        "Optics/Survival",
        2.15,
        BalancedWebbingOrRucksack,
        PackMainCompartment,
        34.0,
        0,
        95,
        None,
        "Full 2L potable reserve prevents Dehydration fatigue during forced marches."
    ),
    // --- Ammunition Packs ---
    fg_meta!(
        "ammo_pistol_2mags_9mm",
        "2x Loaded 17-Rd 9x19mm Spare Magazines",
        "Ammunition",
        0.48,
        TailoredArmorOrDutyBelt,
        DutyBeltPouchOrClip,
        13.0,
        0,
        95,
        None,
        "34 spare pistol rounds staged in belt/chest carrier pouches (4t reload draw)."
    ),
    fg_meta!(
        "ammo_rifle_3mags_intermediate",
        "3x Loaded 30-Rd Carbine Magazines (5.56 / .300 / 6.8CT)",
        "Ammunition",
        1.45,
        TailoredArmorOrDutyBelt,
        ChestRigMagOrAdminPouch,
        19.0,
        0,
        180,
        None,
        "90 spare rifle rounds on chest rig / plate carrier placard."
    ),
    fg_meta!(
        "ammo_battle_2mags_fullpower",
        "2x Loaded 20-Rd Full-Power Rifle Mags (7.62x51 / 6.5CM)",
        "Ammunition",
        1.30,
        TailoredArmorOrDutyBelt,
        PlateCarrierMollePouch,
        18.0,
        0,
        190,
        None,
        "40 heavy match/AP rounds for DMR or battle rifle reloads."
    ),
    fg_meta!(
        "ammo_shotgun_12shells",
        "12x 12-Gauge Specialty Shells (00 Buck / Slug / Breacher)",
        "Ammunition",
        0.62,
        TailoredArmorOrDutyBelt,
        BandolierOrAmmoCarrier,
        16.0,
        0,
        45,
        None,
        "Staged on bandolier or shell card for rapid shotgun top-offs."
    ),
    fg_meta!(
        "ammo_pdw_2mags_40rd",
        "2x Loaded 40-Rd High-Cap PDW Magazines (4.6 / 5.7 / 4.8mm)",
        "Ammunition",
        0.65,
        TailoredArmorOrDutyBelt,
        ChestRigMagOrAdminPouch,
        20.0,
        0,
        160,
        None,
        "80 high-velocity AP PDW rounds in compact polymer stick mags."
    ),
    // --- Mundane & Everyday Carry (EDC) ---
    fg_meta!(
        "edc_pen_tactical_allweather",
        "Pressurized All-Weather Brass/Titanium Pen",
        "Mundane EDC",
        0.04,
        TailoredArmorOrDutyBelt,
        JacketOrShirtPocket,
        14.0,
        0,
        45,
        None,
        "Writes upside-down, underwater, and in freezing rain; zero electronic signature."
    ),
    fg_meta!(
        "edc_notebook_waterproof",
        "Rite-in-the-Rain Pocket Field Notebook (4x6 in)",
        "Mundane EDC",
        0.12,
        TailoredArmorOrDutyBelt,
        JacketOrShirtPocket,
        15.0,
        0,
        12,
        None,
        "Air-gapped analog notes: codes, dead-drops, frequency tables, sketches."
    ),
    fg_meta!(
        "edc_multitool_pliers",
        "Heavy Stainless Multi-Tool (Pliers, Wire Cutters, Drivers)",
        "Mundane EDC",
        0.26,
        TailoredArmorOrDutyBelt,
        DutyBeltPouchOrClip,
        11.0,
        -1,
        135,
        None,
        "Field repairs, crimping, and light mechanical bypass (Δ_tool -1 improvised)."
    ),
    fg_meta!(
        "edc_pocket_knife_folder",
        "Folding Lockback Pocket Knife (8.5 cm Drop-Point)",
        "Mundane EDC",
        0.11,
        TailoredArmorOrDutyBelt,
        TrouserFrontPocket,
        12.0,
        0,
        90,
        None,
        "Legal everyday utility blade; cuts webbing/zip-ties cleanly."
    ),
    fg_meta!(
        "edc_lighter_fluid_windproof",
        "Windproof Naphtha Fluid Lighter (Brass Storm Case)",
        "Mundane EDC",
        0.06,
        TailoredArmorOrDutyBelt,
        TrouserFrontPocket,
        6.0,
        0,
        28,
        None,
        "Reliable open flame even in gusts; works post-EMP with zero battery."
    ),
    fg_meta!(
        "edc_lighter_plasma_arc",
        "USB-C Dual-Arc Windproof Plasma Electric Lighter",
        "Mundane EDC",
        0.05,
        TailoredArmorOrDutyBelt,
        TrouserFrontPocket,
        7.5,
        0,
        35,
        None,
        "Flameless 1,100°C arc ignites tinder/fuses in gale winds; silent ignition."
    ),
    fg_meta!(
        "edc_carabiner_locking_set",
        "3x Forged 24 kN Locking Climbing Carabiners + Sling",
        "Mundane EDC",
        0.24,
        TailoredArmorOrDutyBelt,
        DutyBeltPouchOrClip,
        11.0,
        -1,
        65,
        None,
        "Rigging, casualty drag anchors, pack lashings, and hasty belay (-1 Climbing Δ_tool)."
    ),
    fg_meta!(
        "edc_paracord_550_15m",
        "15m Type-III 550 Paracord Hank",
        "Mundane EDC",
        0.14,
        TailoredArmorOrDutyBelt,
        CargoPantPocket,
        14.0,
        0,
        18,
        None,
        "250 kg tensile lashing, tripwires, splints, and shelter rigging."
    ),
    fg_meta!(
        "edc_flashlight_compact_1200lm",
        "Compact 1,200-Lumen Pocket Flashlight (18650)",
        "Mundane EDC",
        0.13,
        TailoredArmorOrDutyBelt,
        TrouserFrontPocket,
        12.5,
        -1,
        85,
        None,
        "Blinding momentary strobe + low-lumen map mode; Δ_tool -1 in dark search."
    ),
    fg_meta!(
        "edc_watch_analog_field",
        "Tritium Analog Mechanical Field Watch",
        "Mundane EDC",
        0.09,
        TailoredArmorOrDutyBelt,
        WornOnBodyOrHead,
        5.0,
        0,
        220,
        None,
        "EMP-proof silent timekeeping with 24-hour bezel and luminous tritium hands."
    ),
];

/// Looks up static preset metadata in [`EXPANDED_FIELD_GEAR_CATALOG`] by ID.
#[must_use]
pub fn lookup_field_gear_meta(id: &str) -> Option<&'static FieldGearPresetMeta> {
    EXPANDED_FIELD_GEAR_CATALOG.iter().find(|m| m.id == id)
}

define_coded_enum! {
    /// Functional equipment category across [`EXPANDED_FIELD_GEAR_CATALOG`].
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    pub enum FieldGearCategory {
        Ammunition => { code: "Ammunition", label: "Ammunition" },
        CommsP2p => { code: "Comms/P2P", label: "Comms/P2P" },
        DroneControl => { code: "Drone Control", label: "Drone Control" },
        HackingEw => { code: "Hacking/EW", label: "Hacking/EW" },
        Medical => { code: "Medical", label: "Medical" },
        MundaneEdc => { code: "Mundane EDC", label: "Mundane EDC" },
        OpticsSurvival => { code: "Optics/Survival", label: "Optics/Survival" },
        SmartTech => { code: "Smart Tech", label: "Smart Tech" },
        Technical => { code: "Technical", label: "Technical" },
    }
}

define_coded_enum! {
    /// Weapon-format ammunition carrier / magazine / reserve container class (`ammo:<caliber>:<container>:<bullet>`).
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum AmmoContainerKind [count = 9] {
        PocketPistolMag => { code: "POCKET_MAG", label: "Pocket / Subcompact Pistol Mag", aliases: ["POCKET_PISTOL"] },
        #[default]
        HandgunMag => { code: "HANDGUN_MAG", label: "Service / Tactical Handgun Mag", aliases: ["PISTOL_MAG", "HANDGUN"] },
        RevolverSpeedloader => { code: "SPEEDLOADER", label: "Revolver Speedloader / Strip", aliases: ["REVOLVER"] },
        PdwSmgMag => { code: "PDW_MAG", label: "PDW / SMG Magazine", aliases: ["SMG_MAG", "PDW"] },
        CarbineRifleMag => { code: "CARBINE_MAG", label: "Assault Carbine / Rifle Mag", aliases: ["RIFLE_MAG", "CARBINE"] },
        DmrPrecisionMag => { code: "DMR_SNIPER_MAG", label: "Battle Rifle / DMR / Sniper Mag", aliases: ["DMR_MAG", "SNIPER_MAG"] },
        ShotgunShellCard => { code: "SHELL_CARD", label: "Shotgun Shell Card / Bandolier", aliases: ["SHOTGUN"] },
        LmgBeltPouch => { code: "BELT_POUCH", label: "LMG / SAW Linked Belt Pouch", aliases: ["BELT", "LMG"] },
        LooseReserveBox => { code: "RESERVE_BOX", label: "Boxed / Loose Reserve Ammo", aliases: ["BOX", "LOOSE"] },
    }
}

/// Maps a [`FirearmCategory`] to its standard reload container [`AmmoContainerKind`].
#[must_use]
pub const fn default_ammo_container_for_firearm_category(cat: FirearmCategory) -> AmmoContainerKind {
    match cat {
        FirearmCategory::PocketBackupPistol => AmmoContainerKind::PocketPistolMag,
        FirearmCategory::ServiceTacticalPistol => AmmoContainerKind::HandgunMag,
        FirearmCategory::Revolver => AmmoContainerKind::RevolverSpeedloader,
        FirearmCategory::PdwSmg => AmmoContainerKind::PdwSmgMag,
        FirearmCategory::AssaultCarbineRifle | FirearmCategory::BullpupCarbine => {
            AmmoContainerKind::CarbineRifleMag
        }
        FirearmCategory::ShotgunBreacher => AmmoContainerKind::ShotgunShellCard,
        FirearmCategory::BattleRifleDmr
        | FirearmCategory::PrecisionSniper
        | FirearmCategory::AntiMaterielHeavy => AmmoContainerKind::DmrPrecisionMag,
        FirearmCategory::SquadAutomaticLmg => AmmoContainerKind::LmgBeltPouch,
    }
}

/// Returns compatible [`AmmoContainerKind`] formats for any canonical [`AmmoCaliberId`].
#[must_use]
pub const fn compatible_ammo_containers_for_caliber(
    caliber: AmmoCaliberId,
) -> &'static [AmmoContainerKind] {
    use AmmoCaliberId::*;
    use AmmoContainerKind::*;
    match caliber {
        Rimfire22Lr => &[PocketPistolMag, HandgunMag, CarbineRifleMag, LooseReserveBox],
        Acp380 => &[PocketPistolMag, HandgunMag, PdwSmgMag, LooseReserveBox],
        Parabellum9x19 => &[
            HandgunMag,
            PdwSmgMag,
            PocketPistolMag,
            CarbineRifleMag,
            LooseReserveBox,
        ],
        Sw40 | Acp45 => &[HandgunMag, PdwSmgMag, PocketPistolMag, LooseReserveBox],
        Auto10mm => &[HandgunMag, PdwSmgMag, CarbineRifleMag, LooseReserveBox],
        Hk46x30 | Flechette48x34Sabot => &[PdwSmgMag, HandgunMag, LooseReserveBox],
        Fn57x28 | Caseless65x22Micro => {
            &[HandgunMag, PdwSmgMag, PocketPistolMag, LooseReserveBox]
        }
        Magnum357 => &[RevolverSpeedloader, CarbineRifleMag, LooseReserveBox],
        Blackout300Subsonic | Blackout300Supersonic => {
            &[CarbineRifleMag, PdwSmgMag, DmrPrecisionMag, LooseReserveBox]
        }
        Nato556x45 => &[CarbineRifleMag, DmrPrecisionMag, LmgBeltPouch, LooseReserveBox],
        Soviet762x39 | PolymerTelescoped68x43 => {
            &[CarbineRifleMag, DmrPrecisionMag, LmgBeltPouch, LooseReserveBox]
        }
        Subsonic9x39Whisper => &[CarbineRifleMag, PdwSmgMag, LooseReserveBox],
        Creedmoor65 => &[DmrPrecisionMag, CarbineRifleMag, LooseReserveBox],
        Nato762x51 => &[DmrPrecisionMag, LmgBeltPouch, LooseReserveBox],
        Lapua338 | Etc86x70HyperVel | Bmg50 => &[DmrPrecisionMag, LooseReserveBox],
        Gauge12 | Shotgun185CaselessSmart => &[ShotgunShellCard, CarbineRifleMag, LooseReserveBox],
    }
}

/// Returns realistic per-unit round count for `(caliber, container)`.
#[must_use]
pub const fn rounds_per_ammo_container(
    caliber: AmmoCaliberId,
    container: AmmoContainerKind,
) -> u16 {
    use AmmoCaliberId::*;
    use AmmoContainerKind::*;
    match (caliber, container) {
        (Rimfire22Lr, PocketPistolMag) => 10,
        (Rimfire22Lr, HandgunMag) => 15,
        (Rimfire22Lr, CarbineRifleMag) => 25,
        (Rimfire22Lr, LooseReserveBox) => 100,

        (Acp380, PocketPistolMag) => 7,
        (Acp380, HandgunMag) => 12,
        (Acp380, PdwSmgMag) => 25,

        (Parabellum9x19, PocketPistolMag) => 10,
        (Parabellum9x19, HandgunMag) => 17,
        (Parabellum9x19, PdwSmgMag | CarbineRifleMag) => 30,

        (Sw40, PocketPistolMag) => 9,
        (Sw40, HandgunMag) => 15,
        (Sw40, PdwSmgMag) => 25,

        (Acp45, PocketPistolMag) => 7,
        (Acp45, HandgunMag) => 10,
        (Acp45, PdwSmgMag) => 25,

        (Auto10mm, HandgunMag) => 15,
        (Auto10mm, PdwSmgMag | CarbineRifleMag) => 25,

        (Hk46x30, HandgunMag) => 20,
        (Hk46x30, PdwSmgMag) => 40,

        (Fn57x28, PocketPistolMag) => 12,
        (Fn57x28, HandgunMag) => 20,
        (Fn57x28, PdwSmgMag) => 40,

        (Caseless65x22Micro, PocketPistolMag) => 15,
        (Caseless65x22Micro, HandgunMag) => 22,
        (Caseless65x22Micro, PdwSmgMag) => 45,

        (Flechette48x34Sabot, HandgunMag) => 20,
        (Flechette48x34Sabot, PdwSmgMag) => 35,

        (Magnum357, RevolverSpeedloader) => 6,
        (Magnum357, CarbineRifleMag) => 10,

        (Blackout300Subsonic | Blackout300Supersonic, PdwSmgMag) => 20,
        (Blackout300Subsonic | Blackout300Supersonic, CarbineRifleMag) => 30,
        (Blackout300Subsonic | Blackout300Supersonic, DmrPrecisionMag) => 20,

        (Nato556x45, CarbineRifleMag) => 30,
        (Nato556x45, DmrPrecisionMag) => 20,
        (Nato556x45, LmgBeltPouch) => 100,
        (Nato556x45, LooseReserveBox) => 20,

        (Soviet762x39, CarbineRifleMag) => 30,
        (Soviet762x39, DmrPrecisionMag) => 20,
        (Soviet762x39, LmgBeltPouch) => 75,
        (Soviet762x39, LooseReserveBox) => 20,

        (PolymerTelescoped68x43, CarbineRifleMag | DmrPrecisionMag) => 25,
        (PolymerTelescoped68x43, LmgBeltPouch) => 100,
        (PolymerTelescoped68x43, LooseReserveBox) => 20,

        (Subsonic9x39Whisper, PdwSmgMag | CarbineRifleMag) => 20,
        (Subsonic9x39Whisper, LooseReserveBox) => 20,

        (Creedmoor65, CarbineRifleMag | DmrPrecisionMag) => 20,
        (Creedmoor65, LooseReserveBox) => 20,

        (Nato762x51, DmrPrecisionMag) => 20,
        (Nato762x51, LmgBeltPouch) => 100,
        (Nato762x51, LooseReserveBox) => 20,

        (Lapua338 | Etc86x70HyperVel, DmrPrecisionMag) => 10,
        (Lapua338 | Etc86x70HyperVel, LooseReserveBox) => 20,

        (Bmg50, DmrPrecisionMag) => 5,
        (Bmg50, LooseReserveBox) => 10,

        (Gauge12 | Shotgun185CaselessSmart, ShotgunShellCard) => 6,
        (Gauge12 | Shotgun185CaselessSmart, CarbineRifleMag) => 8,
        (Gauge12 | Shotgun185CaselessSmart, LooseReserveBox) => 25,

        (_, PocketPistolMag) => 8,
        (_, HandgunMag) => 15,
        (_, RevolverSpeedloader) => 6,
        (_, PdwSmgMag) => 30,
        (_, CarbineRifleMag) => 30,
        (_, DmrPrecisionMag) => 20,
        (_, ShotgunShellCard) => 6,
        (_, LmgBeltPouch) => 100,
        (_, LooseReserveBox) => 50,
    }
}

/// Canonical identifier for a structured ammunition pack (`ammo:<caliber>:<container>:<bullet>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StructuredAmmoId {
    pub caliber: AmmoCaliberId,
    pub container: AmmoContainerKind,
    pub bullet: BulletConstructionKind,
}

impl StructuredAmmoId {
    /// Formats this ammunition selection as a canonical `ammo:<caliber>:<container>:<bullet>` slug.
    #[must_use]
    pub fn format_id(&self) -> String {
        format!(
            "ammo:{}:{}:{}",
            self.caliber.code(),
            self.container.code(),
            self.bullet.code()
        )
    }

    /// Parses a structured `ammo:<caliber>:<container>:<bullet>` ID string.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let rest = raw.trim().strip_prefix("ammo:")?;
        let mut parts = rest.split(':');
        let cal_str = parts.next()?;
        let cont_str = parts.next()?;
        let bul_str = parts.next()?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            caliber: AmmoCaliberId::from_code_str(cal_str)?,
            container: AmmoContainerKind::from_code_str(cont_str)?,
            bullet: BulletConstructionKind::from_code_str(bul_str)?,
        })
    }
}

/// Evaluated physical weight, carry slot, cost, and ballistic summary for a [`StructuredAmmoId`].
#[derive(Debug, Clone, PartialEq)]
pub struct AmmoPackSpec {
    pub id: StructuredAmmoId,
    pub rounds: u16,
    pub name: String,
    pub mass_kg: f64,
    pub length_cm: f64,
    pub default_slot: CarrySlotKind,
    pub carry_method: CarryErgonomicMethod,
    pub cost_usd: i32,
    pub notes: String,
}

const fn case_mass_grams(caliber: AmmoCaliberId) -> f64 {
    use AmmoCaliberId::*;
    match caliber {
        Rimfire22Lr => 0.8,
        Acp380 => 3.4,
        Parabellum9x19 => 4.2,
        Sw40 => 4.8,
        Acp45 => 5.8,
        Auto10mm => 5.4,
        Hk46x30 | Fn57x28 | Flechette48x34Sabot => 3.2,
        Caseless65x22Micro => 0.4,
        Magnum357 => 5.8,
        Blackout300Subsonic | Blackout300Supersonic => 6.8,
        Nato556x45 => 6.3,
        Soviet762x39 | Subsonic9x39Whisper => 7.8,
        PolymerTelescoped68x43 => 5.0,
        Creedmoor65 | Nato762x51 => 11.5,
        Gauge12 => 14.0,
        Shotgun185CaselessSmart => 5.5,
        Lapua338 | Etc86x70HyperVel => 21.0,
        Bmg50 => 55.0,
    }
}

const fn bullet_short_tag(bullet: BulletConstructionKind) -> &'static str {
    match bullet {
        BulletConstructionKind::FmjBall => "FMJ",
        BulletConstructionKind::HollowPointJhp => "JHP",
        BulletConstructionKind::MatchOtm => "Match OTM",
        BulletConstructionKind::ArmorPiercingAp => "AP",
        BulletConstructionKind::SubsonicHeavy => "Subsonic",
        BulletConstructionKind::OverpressurePlusP => "+P",
    }
}

/// Evaluates physical weight, carry location, cost, and ballistic summary for a [`StructuredAmmoId`].
#[must_use]
pub fn evaluate_ammo_pack_spec(id: StructuredAmmoId) -> AmmoPackSpec {
    let rounds = rounds_per_ammo_container(id.caliber, id.container);
    let profile = build_custom_ammunition_profile(id.caliber, id.bullet, 0.0);
    // 1 grain = 0.06479891 grams
    let per_round_grams = (profile.bullet_mass_grains + profile.powder_charge_grains)
        * 0.06479891
        + case_mass_grams(id.caliber);
    let (empty_container_kg, length_cm, default_slot, carry_method, container_usd) =
        match id.container {
            AmmoContainerKind::PocketPistolMag => (
                0.05,
                10.0,
                CarrySlotKind::DutyBeltPouchOrClip,
                CarryErgonomicMethod::TailoredArmorOrDutyBelt,
                28,
            ),
            AmmoContainerKind::HandgunMag => (
                0.08,
                13.0,
                CarrySlotKind::DutyBeltPouchOrClip,
                CarryErgonomicMethod::TailoredArmorOrDutyBelt,
                38,
            ),
            AmmoContainerKind::RevolverSpeedloader => (
                0.06,
                7.0,
                CarrySlotKind::DutyBeltPouchOrClip,
                CarryErgonomicMethod::TailoredArmorOrDutyBelt,
                24,
            ),
            AmmoContainerKind::PdwSmgMag => (
                0.14,
                20.0,
                CarrySlotKind::ChestRigMagOrAdminPouch,
                CarryErgonomicMethod::TailoredArmorOrDutyBelt,
                48,
            ),
            AmmoContainerKind::CarbineRifleMag => (
                0.14,
                19.0,
                CarrySlotKind::ChestRigMagOrAdminPouch,
                CarryErgonomicMethod::TailoredArmorOrDutyBelt,
                32,
            ),
            AmmoContainerKind::DmrPrecisionMag => (
                0.19,
                18.0,
                CarrySlotKind::PlateCarrierMollePouch,
                CarryErgonomicMethod::TailoredArmorOrDutyBelt,
                65,
            ),
            AmmoContainerKind::ShotgunShellCard => (
                0.05,
                16.0,
                CarrySlotKind::BandolierOrAmmoCarrier,
                CarryErgonomicMethod::TailoredArmorOrDutyBelt,
                22,
            ),
            AmmoContainerKind::LmgBeltPouch => (
                0.35,
                24.0,
                CarrySlotKind::PlateCarrierMollePouch,
                CarryErgonomicMethod::BalancedWebbingOrRucksack,
                95,
            ),
            AmmoContainerKind::LooseReserveBox => (
                0.04,
                14.0,
                CarrySlotKind::PackMainCompartment,
                CarryErgonomicMethod::BalancedWebbingOrRucksack,
                0,
            ),
        };
    let ammo_kg = (f64::from(rounds) * per_round_grams) / 1000.0;
    let mass_kg = (((empty_container_kg + ammo_kg) * 100.0).round() / 100.0).max(0.05);

    let per_round_usd = (profile.reference_muzzle_energy_j / 750.0).max(0.45)
        * match id.bullet {
            BulletConstructionKind::FmjBall => 1.0,
            BulletConstructionKind::HollowPointJhp => 1.5,
            BulletConstructionKind::MatchOtm => 1.9,
            BulletConstructionKind::ArmorPiercingAp => 2.4,
            BulletConstructionKind::SubsonicHeavy => 1.6,
            BulletConstructionKind::OverpressurePlusP => 1.4,
        };
    let cost_usd = container_usd + (f64::from(rounds) * per_round_usd).round() as i32;

    let name = format!(
        "{} {} ({}-rd, {})",
        id.caliber.label(),
        id.container.label(),
        rounds,
        bullet_short_tag(id.bullet),
    );
    let notes = format!(
        "{} rds · {:.0} gr · E_ref {:.0} J · Exp {:.2}x · SD Pen {:+}",
        rounds,
        profile.bullet_mass_grains,
        profile.reference_muzzle_energy_j,
        profile.expansion_factor,
        profile.sectional_density_pen_bonus,
    );

    AmmoPackSpec {
        id,
        rounds,
        name,
        mass_kg,
        length_cm,
        default_slot,
        carry_method,
        cost_usd,
        notes,
    }
}

/// Typed reference parsed from a persisted carried-equipment ID (`ordnance:*`, `optic:*`, `nonfirearm:*`, `ammo:*`, or plain catalog slug).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GearItemRef<'a> {
    Ordnance(ExplosiveOrdnanceId),
    Optic(TacticalOpticOrGearId),
    NonFirearm(NonFirearmWeaponId),
    Ammo(StructuredAmmoId),
    Catalog(&'a str),
}

impl<'a> GearItemRef<'a> {
    /// Parses a persisted equipment ID into its bridged sub-catalog enum or plain field-gear slug.
    #[must_use]
    pub fn parse(raw: &'a str) -> Option<Self> {
        let trimmed = raw.trim();
        if let Some(code) = trimmed.strip_prefix("ordnance:") {
            return ExplosiveOrdnanceId::from_code_str(code).map(Self::Ordnance);
        }
        if let Some(code) = trimmed.strip_prefix("optic:") {
            return TacticalOpticOrGearId::from_code_str(code).map(Self::Optic);
        }
        if let Some(code) = trimmed.strip_prefix("nonfirearm:") {
            return NonFirearmWeaponId::from_code_str(code).map(Self::NonFirearm);
        }
        if trimmed.starts_with("ammo:") {
            return StructuredAmmoId::parse(trimmed).map(Self::Ammo);
        }
        Some(Self::Catalog(trimmed))
    }
}

/// Instantiates a [`FieldGearItem`] from [`EXPANDED_FIELD_GEAR_CATALOG`] (or `ordnance:*`, `optic:*`,
/// `nonfirearm:*`, `ammo:*` bridged catalog prefixes) by slug ID.
#[must_use]
pub fn lookup_field_gear_preset(id: &str) -> Option<FieldGearItem> {
    resolve_field_gear_item(id)
}

/// Resolves any field gear ID, including `"ordnance:<CODE>"`, `"optic:<CODE>"`, `"nonfirearm:<CODE>"`,
/// and `"ammo:<CALIBER>:<CONTAINER>:<BULLET>"` references bridged directly from canonical catalogs.
#[must_use]
pub fn resolve_field_gear_item(id: &str) -> Option<FieldGearItem> {
    match GearItemRef::parse(id)? {
        GearItemRef::Catalog(slug) => {
            lookup_field_gear_meta(slug).map(|meta| meta.to_field_gear_item())
        }
        GearItemRef::Ordnance(ord_id) => {
            let o = ord_id.spec();
            Some(FieldGearItem {
                id: id.to_string(),
                name: ord_id.label().to_string(),
                category: "Ordnance".to_string(),
                mass_kg: o.mass_kg,
                carry_method: CarryErgonomicMethod::TailoredArmorOrDutyBelt,
                tool_mod: 0,
                notes: format!(
                    "Blast {} · Frag {:.0}m (Pen {}/Imp {}) · Breach PR {}",
                    o.peak_blast_trauma,
                    o.frag_radius_m,
                    o.frag_pen,
                    o.frag_raw_impact,
                    o.breach_pr
                ),
            })
        }
        GearItemRef::Optic(opt_id) => {
            let o = opt_id.spec();
            Some(FieldGearItem {
                id: id.to_string(),
                name: opt_id.label().to_string(),
                category: "Weapon Optics".to_string(),
                mass_kg: o.mass_kg,
                carry_method: CarryErgonomicMethod::BalancedWebbingOrRucksack,
                tool_mod: o.aim_delta_tool_mod,
                notes: o.notes.to_string(),
            })
        }
        GearItemRef::NonFirearm(nf_id) => {
            let w = nf_id.spec();
            Some(FieldGearItem {
                id: id.to_string(),
                name: nf_id.label().to_string(),
                category: "Less-Lethal / Bow".to_string(),
                mass_kg: w.mass_kg,
                carry_method: CarryErgonomicMethod::BalancedWebbingOrRucksack,
                tool_mod: 0,
                notes: format!(
                    "Imp {} / Pen {} · Eff {:.0}m · TC {} · {:+} HEA",
                    w.raw_impact,
                    w.base_pen,
                    w.effective_range_m,
                    w.base_tc,
                    w.acoustic_stealth_mod_hea
                ),
            })
        }
        GearItemRef::Ammo(ammo_id) => {
            let spec = evaluate_ammo_pack_spec(ammo_id);
            Some(FieldGearItem {
                id: spec.id.format_id(),
                name: spec.name,
                category: "Ammunition".to_string(),
                mass_kg: spec.mass_kg,
                carry_method: spec.carry_method,
                tool_mod: 0,
                notes: spec.notes,
            })
        }
    }
}

/// Returns `(length_cm, default_slot, drone_link_mode)` for any canonical gear, ordnance, optic,
/// non-firearm, or structured ammunition ID.
#[must_use]
pub fn lookup_field_gear_carry_defaults(
    id: &str,
) -> (f64, CarrySlotKind, Option<DroneControlLinkMode>) {
    match GearItemRef::parse(id) {
        Some(GearItemRef::Catalog(slug)) => {
            if let Some(meta) = lookup_field_gear_meta(slug) {
                return (meta.length_cm, meta.default_slot, meta.drone_link_mode);
            }
        }
        Some(GearItemRef::Ordnance(_)) => {
            return (12.0, CarrySlotKind::PlateCarrierMollePouch, None);
        }
        Some(GearItemRef::Optic(_)) => {
            return (18.0, CarrySlotKind::PackQuickAdminPocket, None);
        }
        Some(GearItemRef::NonFirearm(nf_id)) => {
            let len = match nf_id {
                NonFirearmWeaponId::OcPepperSprayStream => 12.0,
                NonFirearmWeaponId::TaserCewDualProbe => 19.0,
                NonFirearmWeaponId::Baton40MmSpongeRound => 52.0,
                _ => 92.0,
            };
            let slot = if len <= 22.0 {
                CarrySlotKind::HolsterOwbHipBelt
            } else {
                CarrySlotKind::TwoPointTacticalSling
            };
            return (len, slot, None);
        }
        Some(GearItemRef::Ammo(ammo_id)) => {
            let spec = evaluate_ammo_pack_spec(ammo_id);
            return (spec.length_cm, spec.default_slot, None);
        }
        None => {}
    }
    (16.0, CarrySlotKind::CargoPantPocket, None)
}
