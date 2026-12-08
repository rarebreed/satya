//! # Robotics, Modular Drones, AI 2.0 Architecture Engineering & Cyber-Prosthetics (`07-engineering-and-tech`)
//!
//! Canonical Rust implementation of
//! `docs/ttrpg/07-engineering-and-tech/robotics_drones_and_ai_architecture.md`:
//! - **§1 Modular Drones & Autonomous Ground Vehicles**: 6-chassis catalog (`MicroScoutQuadrotor` to
//!   `HeavyCargoOrWeaponVtol`), 8-module payload catalog, payload utilization, and real battery endurance.
//! - **§2 Autonomous Chassis Trauma & EMP**: 5 hit zones (`RotorsOrDrivetrain`, `BatteryPackOrPowerbus`,
//!   `SensorGimbalOrOptics`, `ComputeCoreOrComms`, `ChassisFrame`), `PR` vs. `SI`, Li-ion thermal fires,
//!   and shielded vs. unshielded EMP reboot durations.
//! - **§3 AI 2.0 Architecture Engineering & Human–AI Co-Design**: 5-paradigm catalog bridged directly to
//!   [`SyntheticMetabolicMode`], Overreach Gap Verification Debt accrual,
//!   and systematic code/weight verification audits.
//! - **§4 Cyber-Prosthetics & Myomer/Neural Augmentations**: Grounded clinical 8-entry prosthetic & neural
//!   augmentation catalog (`ConditionSource`), Triad envelope cap bonuses, sensory/OODA gains,
//!   immunosuppressant rejection $\Delta_{\text{int}}$, proprioceptive friction, and EMP hardening.

use serde::{Deserialize, Serialize};

use crate::electronic_warfare::EccmHardeningId;
use crate::engineering_design::{
    BuildOutcomeQuality, ProjectClockComplexity, PrototypeQuirkId, WorkshopFacilityTier,
    apply_workshop_build_outcome,
};
use crate::loadout_carry::DroneControlLinkMode;
use satya_engine_core::contested_cascade::{ContestedOutcomeKind, ContestedTieRule};
use satya_engine_core::primitives::{
    BlackMarketRestrictionClass, ConditionImpact, ConditionSource, ContestedCheck,
    PlayerCheckInput, TieredSaveEval, TieredSaveInput, Triad,
};
use satya_engine_core::{define_coded_enum, impl_static_catalog};

pub use satya_engine_core::primitives::SyntheticMetabolicMode;

// ============================================================================
// §1 Modular Drones & Autonomous Ground Vehicles (UGVs)
// ============================================================================

define_coded_enum! {
    /// Locomotion and aerodynamic configuration of a drone or UGV platform.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum DroneLocomotionKind [count = 7] {
        QuadrupedGround => { code: "QUADRUPED_GROUND", label: "Quadrupedal Legged Ground Robot" },
        TrackedGround => { code: "TRACKED_GROUND", label: "Tracked Armored UGV" },
        AerialQuadOrMultirotorVtol => { code: "AERIAL_MULTIROTOR_VTOL", label: "Aerial Quad / Multirotor VTOL" },
        AerialFixedWingNonVtol => { code: "AERIAL_FIXED_WING_NON_VTOL", label: "Aerial Fixed-Wing Prop / Delta (Non-VTOL)" },
        AerialTiltRotorVtol => { code: "AERIAL_TILT_ROTOR_VTOL", label: "Aerial Tilt-Rotor Hybrid VTOL" },
        StationaryOrVehicleTurret => { code: "AUTOMATED_TURRET_RWS", label: "Automated Counter-UAS Turret / RWS" },
        MaritimeSurfaceUsv => { code: "MARITIME_SURFACE_USV", label: "Uncrewed Surface Vessel (Maritime USV)" },
    }
}

define_coded_enum! {
    /// Canonical 16-entry Aerial Drone, Counter-UAS, Maritime USV & Ground UGV Chassis Catalog
    /// (`docs/ttrpg/07-engineering-and-tech/robotics_drones_and_ai_architecture.md` §1.1).
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum DroneChassisClass [count = 16] {
        /// Pocket optical micro-quadrotor (`0.25 kg`, `0.15 kg` payload, `18 Wh`, `22 W`, `PR 0`, `SI 1`).
        MicroScoutQuadrotor => {
            code: "MICRO_SCOUT_QUAD",
            label: "Micro-Scout Pocket Quadrotor",
            aliases: ["MICRO_SCOUT", "BLACK_HORNET"],
        },
        /// High-agility tactical FPV quadrotor (`1.8 kg`, `1.5 kg` payload, `95 Wh`, `140 W`, `PR 1`, `SI 2`).
        TacticalQuadrotorFpv => {
            code: "TACTICAL_FPV_QUAD",
            label: "Tactical FPV Recon / Loitering Quadrotor",
            aliases: ["TACTICAL_QUAD", "FPV_DRONE"],
        },
        /// Quiet fixed-wing endurance recon UAV (`4.5 kg`, `2.5 kg` payload, `240 Wh`, `85 W`, `PR 1`, `SI 3`).
        FixedWingReconUav => {
            code: "FIXED_WING_RECON",
            label: "Fixed-Wing Endurance Recon UAV",
            aliases: ["FIXED_WING_UAV"],
        },
        /// Agile quadruped articulated ground robot (`28.0 kg`, `14.0 kg` payload, `680 Wh`, `220 W`, `PR 3`, `SI 6`).
        QuadrupedGroundUgw => {
            code: "QUADRUPED_UGV",
            label: "Quadruped Articulated Ground UGV",
            aliases: ["QUADRUPED_GROUND_UGV", "QUADRUPED"],
        },
        /// Armored tracked EOD / breaching crawler (`65.0 kg`, `35.0 kg` payload, `1400 Wh`, `380 W`, `PR 6`, `SI 10`).
        TrackedBreacherUgw => {
            code: "TRACKED_BREACHER_UGV",
            label: "Tracked Armored Breacher / EOD UGV",
            aliases: ["TRACKED_BREACHER_UGV", "BREACHER_BOT"],
        },
        /// Heavy multi-rotor cargo or weaponized VTOL (`18.0 kg`, `12.0 kg` payload, `850 Wh`, `950 W`, `PR 2`, `SI 5`).
        HeavyCargoOrWeaponVtol => {
            code: "HEAVY_VTOL",
            label: "Heavy Cargo / Armed Multirotor VTOL",
            aliases: ["HEAVY_CARGO_VTOL"],
        },
        /// Lightweight indoor/stairwell scout quadruped (`11.0 kg`, `4.0 kg` payload, `320 Wh`, `110 W`, `PR 2`, `SI 4`).
        LightScoutQuadruped => {
            code: "LIGHT_SCOUT_QUADRUPED",
            label: "Light Recon Quadruped (Stairwell / Urban)",
            aliases: ["LIGHT_QUADRUPED"],
        },
        /// Heavy armored squad-support & weaponized quadruped (`54.0 kg`, `26.0 kg` payload, `1250 Wh`, `360 W`, `PR 5`, `SI 9`).
        HeavyArmedQuadruped => {
            code: "HEAVY_ARMED_QUADRUPED",
            label: "Heavy Mule / Armed Support Quadruped",
            aliases: ["HEAVY_QUADRUPED"],
        },
        /// Versatile 6-rotor tactical VTOL (`6.5 kg`, `4.5 kg` payload, `380 Wh`, `390 W`, `PR 1`, `SI 3`).
        MediumTacticalHexacopter => {
            code: "MEDIUM_HEXACOPTER",
            label: "Medium Tactical Hexacopter VTOL",
            aliases: ["HEXACOPTER"],
        },
        /// Hand-launched ultra-quiet micro fixed-wing glider (`1.4 kg`, `0.6 kg` payload, `110 Wh`, `28 W`, `PR 0`, `SI 2`).
        MicroFixedWingGlider => {
            code: "MICRO_FIXED_WING",
            label: "Hand-Launched Micro Fixed-Wing Glider",
            aliases: ["MICRO_GLIDER"],
        },
        /// High-speed non-VTOL delta / catapult loitering carrier (`11.0 kg`, `5.5 kg` payload, `520 Wh`, `195 W`, `PR 2`, `SI 4`).
        TacticalLoiteringDelta => {
            code: "TACTICAL_DELTA_UAV",
            label: "High-Speed Non-VTOL Delta Wing UAV",
            aliases: ["DELTA_UAV", "LOITER_DELTA"],
        },
        /// Solo-backpackable ~1.3m infantry tilt-rotor hybrid VTOL (`2.8 kg`, `1.4 kg` payload, `220 Wh`, `75 W`, `22 m/s`, `PR 1`, `SI 2`).
        InfantryBackpackTiltRotor => {
            code: "INFANTRY_TILT_ROTOR",
            label: "Infantry Backpack Tilt-Rotor UAV (~1.3m, Vector/Edge-130)",
            aliases: ["BACKPACK_TILT_ROTOR", "EDGE_130", "VECTOR_UAV"],
        },
        /// Medium tactical ~2.5m tilt-rotor transition UAV (`9.5 kg`, `5.5 kg` payload, `680 Wh`, `185 W`, `28 m/s`, `PR 2`, `SI 4`).
        TacticalTiltRotorVtol => {
            code: "TACTICAL_TILT_ROTOR",
            label: "Tactical Tilt-Rotor Transition UAV (~2.5m)",
            aliases: ["TILT_ROTOR_UAV"],
        },
        /// High-thrust counter-UAS sprint interceptor quadrotor (`1.4 kg`, `1.8 kg` payload, `75 Wh`, `380 W`, `48 m/s`, `PR 1`, `SI 2`).
        CounterUasSprintInterceptor => {
            code: "CUAS_INTERCEPTOR_QUAD",
            label: "Counter-UAS Sprint Interceptor Quad (48 m/s)",
            aliases: ["INTERCEPTOR_DRONE", "ANTI_DRONE_QUAD"],
        },
        /// Autonomous optical/acoustic counter-UAS mini-turret RWS (`38.0 kg`, `20.0 kg` payload, `1200 Wh`, `180 W`, `PR 4`, `SI 8`).
        CounterUasMiniTurretRws => {
            code: "CUAS_MINI_TURRET",
            label: "Autonomous Counter-UAS Mini-Turret RWS (Bullfrog/Inferno)",
            aliases: ["MINI_PHALANX", "BULLFROG_TURRET"],
        },
        /// Coastal uncrewed maritime recon / explosive strike USV (`45.0 kg`, `25.0 kg` payload, `2400 Wh`, `420 W`, `16 m/s`, `PR 3`, `SI 8`).
        MaritimeStrikeOrReconUsv => {
            code: "MARITIME_USV",
            label: "Coastal Maritime Recon / Strike USV",
            aliases: ["SEA_DRONE", "USV"],
        },
    }
}

/// Physical, mount-point, thermal & performance baseline for a [`DroneChassisClass`]
/// (`docs/ttrpg/07-engineering-and-tech/robotics_drones_and_ai_architecture.md` §1.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DroneChassisSpec {
    pub id: DroneChassisClass,
    pub name: &'static str,
    pub locomotion: DroneLocomotionKind,
    pub base_mass_kg: f64,
    pub max_payload_kg: f64,
    pub base_battery_wh: f64,
    pub base_power_draw_w: f64,
    pub top_speed_mps: f64,
    pub base_pr: i32,
    pub base_si: i32,
    /// Modifier to acoustic detection (`+` Harder to hear, `-` Louder).
    pub base_acoustic_hea_mod: i32,
    pub base_cost_usd: i32,
    pub access_class: BlackMarketRestrictionClass,
    pub comms_ew_slots: u8,
    pub utility_slots: u8,
    pub weapon_slots: u8,
    pub supports_recoil_weapon: bool,
    pub supports_ice_powerplant: bool,
    pub base_thermal_dissipation_w: f64,
    pub length_cm: f64,
}

macro_rules! dc {
    (
        $id:ident, $name:literal, $loco:ident, $mass:expr, $pay:expr, $wh:expr, $w:expr, $spd:expr,
        $pr:expr, $si:expr, $hea:expr, $cost:expr, $acc:ident,
        ($cew:expr, $util:expr, $wpn:expr, $recoil:expr, $ice:expr, $therm:expr, $len:expr)
    ) => {
        DroneChassisSpec {
            id: DroneChassisClass::$id,
            name: $name,
            locomotion: DroneLocomotionKind::$loco,
            base_mass_kg: $mass,
            max_payload_kg: $pay,
            base_battery_wh: $wh,
            base_power_draw_w: $w,
            top_speed_mps: $spd,
            base_pr: $pr,
            base_si: $si,
            base_acoustic_hea_mod: $hea,
            base_cost_usd: $cost,
            access_class: BlackMarketRestrictionClass::$acc,
            comms_ew_slots: $cew,
            utility_slots: $util,
            weapon_slots: $wpn,
            supports_recoil_weapon: $recoil,
            supports_ice_powerplant: $ice,
            base_thermal_dissipation_w: $therm,
            length_cm: $len,
        }
    };
}

/// Canonical 16-entry Drone, Counter-UAS, Maritime USV & UGV Chassis Catalog.
pub const DRONE_CHASSIS_CATALOG: [DroneChassisSpec; 16] = [
    dc!(
        MicroScoutQuadrotor,
        "Micro-Scout Pocket Quadrotor",
        AerialQuadOrMultirotorVtol,
        0.25,
        0.15,
        18.0,
        22.0,
        12.0,
        0,
        1,
        2,
        650,
        Class1LicensedCivilian,
        (0, 0, 0, false, false, 18.0, 14.0)
    ),
    dc!(
        TacticalQuadrotorFpv,
        "Tactical FPV Recon / Loitering Quadrotor",
        AerialQuadOrMultirotorVtol,
        1.8,
        1.5,
        95.0,
        140.0,
        28.0,
        1,
        2,
        -2,
        3200,
        Class1LicensedCivilian,
        (1, 1, 1, false, false, 95.0, 32.0)
    ),
    dc!(
        FixedWingReconUav,
        "Fixed-Wing Endurance Recon UAV",
        AerialFixedWingNonVtol,
        4.5,
        2.5,
        240.0,
        85.0,
        34.0,
        1,
        3,
        0,
        12000,
        Class2LawEnforcementParamilitary,
        (2, 1, 0, false, true, 180.0, 145.0)
    ),
    dc!(
        QuadrupedGroundUgw,
        "Quadruped Articulated Ground UGV",
        QuadrupedGround,
        28.0,
        14.0,
        680.0,
        220.0,
        5.5,
        3,
        6,
        -1,
        42000,
        Class2LawEnforcementParamilitary,
        (2, 2, 1, true, true, 240.0, 88.0)
    ),
    dc!(
        TrackedBreacherUgw,
        "Tracked Armored Breacher / EOD UGV",
        TrackedGround,
        65.0,
        35.0,
        1400.0,
        380.0,
        4.0,
        6,
        10,
        -4,
        78000,
        Class3MilitaryOrdnanceFullAuto,
        (2, 3, 2, true, true, 360.0, 115.0)
    ),
    dc!(
        HeavyCargoOrWeaponVtol,
        "Heavy Cargo / Armed Multirotor VTOL",
        AerialQuadOrMultirotorVtol,
        18.0,
        12.0,
        850.0,
        950.0,
        24.0,
        2,
        5,
        -6,
        55000,
        Class3MilitaryOrdnanceFullAuto,
        (2, 2, 2, true, true, 520.0, 110.0)
    ),
    dc!(
        LightScoutQuadruped,
        "Light Recon Quadruped (Stairwell / Urban)",
        QuadrupedGround,
        11.0,
        4.0,
        320.0,
        110.0,
        4.8,
        2,
        4,
        0,
        26000,
        Class2LawEnforcementParamilitary,
        (2, 1, 0, false, false, 130.0, 62.0)
    ),
    dc!(
        HeavyArmedQuadruped,
        "Heavy Mule / Armed Support Quadruped",
        QuadrupedGround,
        54.0,
        26.0,
        1250.0,
        360.0,
        4.5,
        5,
        9,
        -2,
        88000,
        Class3MilitaryOrdnanceFullAuto,
        (2, 3, 2, true, true, 380.0, 112.0)
    ),
    dc!(
        MediumTacticalHexacopter,
        "Medium Tactical Hexacopter VTOL",
        AerialQuadOrMultirotorVtol,
        6.5,
        4.5,
        380.0,
        390.0,
        24.0,
        1,
        3,
        -3,
        14500,
        Class2LawEnforcementParamilitary,
        (2, 2, 1, false, false, 240.0, 68.0)
    ),
    dc!(
        MicroFixedWingGlider,
        "Hand-Launched Micro Fixed-Wing Glider",
        AerialFixedWingNonVtol,
        1.4,
        0.6,
        110.0,
        28.0,
        22.0,
        0,
        2,
        2,
        4200,
        Class1LicensedCivilian,
        (1, 1, 0, false, false, 65.0, 95.0)
    ),
    dc!(
        TacticalLoiteringDelta,
        "High-Speed Non-VTOL Delta Wing UAV",
        AerialFixedWingNonVtol,
        11.0,
        5.5,
        520.0,
        195.0,
        42.0,
        2,
        4,
        -2,
        29000,
        Class3MilitaryOrdnanceFullAuto,
        (2, 1, 1, false, true, 340.0, 155.0)
    ),
    dc!(
        InfantryBackpackTiltRotor,
        "Infantry Backpack Tilt-Rotor UAV (~1.3m)",
        AerialTiltRotorVtol,
        2.8,
        1.4,
        220.0,
        75.0,
        22.0,
        1,
        2,
        1,
        18500,
        Class2LawEnforcementParamilitary,
        (1, 1, 0, false, false, 180.0, 130.0)
    ),
    dc!(
        TacticalTiltRotorVtol,
        "Tactical Tilt-Rotor Transition UAV (~2.5m)",
        AerialTiltRotorVtol,
        9.5,
        5.5,
        680.0,
        185.0,
        28.0,
        2,
        4,
        0,
        48000,
        Class3MilitaryOrdnanceFullAuto,
        (2, 2, 1, false, true, 420.0, 240.0)
    ),
    dc!(
        CounterUasSprintInterceptor,
        "Counter-UAS Sprint Interceptor Quad (48 m/s)",
        AerialQuadOrMultirotorVtol,
        1.4,
        1.8,
        75.0,
        380.0,
        48.0,
        1,
        2,
        -3,
        4800,
        Class2LawEnforcementParamilitary,
        (1, 1, 1, false, false, 260.0, 42.0)
    ),
    dc!(
        CounterUasMiniTurretRws,
        "Autonomous Counter-UAS Mini-Turret RWS",
        StationaryOrVehicleTurret,
        38.0,
        20.0,
        1200.0,
        180.0,
        0.0,
        4,
        8,
        1,
        54000,
        Class3MilitaryOrdnanceFullAuto,
        (2, 2, 2, true, false, 950.0, 85.0)
    ),
    dc!(
        MaritimeStrikeOrReconUsv,
        "Coastal Maritime Recon / Strike USV",
        MaritimeSurfaceUsv,
        45.0,
        25.0,
        2400.0,
        420.0,
        16.0,
        3,
        8,
        -2,
        62000,
        Class3MilitaryOrdnanceFullAuto,
        (2, 2, 2, true, true, 1400.0, 220.0)
    ),
];

impl_static_catalog!(DroneChassisClass => DroneChassisSpec : DRONE_CHASSIS_CATALOG);

/// Returns all 16 canonical Drone & UGV Chassis Specifications.
#[must_use]
pub const fn canonical_drone_chassis_catalog() -> &'static [DroneChassisSpec] {
    &DRONE_CHASSIS_CATALOG
}

define_coded_enum! {
    /// Hardpoint mount category on a drone or UGV airframe/chassis.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum DroneMountCategory [count = 4] {
        OpticsOrSensor => { code: "OPTICS_SENSOR", label: "Optics & Sensor Gimbal Bay" },
        CommsOrEw => { code: "COMMS_EW", label: "Comms Relay / EW / Sniffer Mount" },
        UtilityOrPayload => { code: "UTILITY_PAYLOAD", label: "Utility / Manipulator / Aux Battery Bay" },
        WeaponHardpoint => { code: "WEAPON_HARDPOINT", label: "Weapon / Warhead Hardpoint" },
    }
}

define_coded_enum! {
    /// Canonical 18-entry Modular Drone, Counter-UAS & UGV Payload Catalog
    /// (`docs/ttrpg/07-engineering-and-tech/robotics_drones_and_ai_architecture.md` §1.2).
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum DroneModuleId [count = 18] {
        ElectroOpticalFlirGimbal => { code: "EO_FLIR_GIMBAL", label: "EO/LWIR Stabilized Thermal Gimbal", aliases: ["FLIR_GIMBAL"] },
        LidarSlamMapper => { code: "LIDAR_SLAM", label: "3D LiDAR SLAM Indoor Mapper", aliases: ["LIDAR"] },
        MeshRelayTransceiver => { code: "MESH_RELAY", label: "Encrypted Directional Mesh Comms Relay", aliases: [] },
        AcousticNoiseShroud => { code: "ACOUSTIC_SHROUD", label: "Toroidal Low-Noise Prop Shroud (+4 Acoustic Stealth)", aliases: ["TOROIDAL_SHROUD"] },
        ArticulatedManipulatorArm => { code: "MANIPULATOR_ARM", label: "6-DoF Precision EOD Manipulator Arm", aliases: ["EOD_ARM"] },
        LightweightWeaponMount => { code: "WEAPON_MOUNT", label: "Gyro-Stabilized Weapon / Breacher Mount", aliases: [] },
        PayloadDropperBay => { code: "DROPPER_BAY", label: "Servo Release Dropper Bay", aliases: [] },
        SolidStateBatteryPack => { code: "SOLID_STATE_BATTERY", label: "High-Density Solid-State Auxiliary Battery (+220 Wh)", aliases: ["AUX_BATTERY"] },
        PassiveRfSnifferPod => { code: "RF_SNIFFER_POD", label: "Wideband Passive RF Sniffer & DF Pod", aliases: ["SNIFFER_POD"] },
        MiniEcmJammerPod => { code: "MINI_ECM_JAMMER", label: "Aerial / UGV Cognitive Mini-ECM Jammer Pod", aliases: ["DRONE_JAMMER"] },
        SatcomBurstRelay => { code: "SATCOM_RELAY", label: "LEO SATCOM Beyond-Line-of-Sight Relay", aliases: ["SATCOM_POD"] },
        AirGapPhysicalTapProbe => { code: "AIR_GAP_TAP_PROBE", label: "Extendable Ethernet / Optical Air-Gap Tap Probe", aliases: ["TAP_PROBE"] },
        DisposableAtOrLoiterWarhead => { code: "AT_LOITER_WARHEAD", label: "Shaped-Charge / Frag Loitering Warhead", aliases: ["LOITER_WARHEAD"] },
        CounterUasCaptureNetPod => { code: "CUAS_NET_POD", label: "Ballistic Kevlar Anti-Drone Capture Net Pod", aliases: ["NET_POD"] },
        CounterUasMicroMissilePod => { code: "CUAS_MICRO_MISSILE", label: "Dual Guided Counter-UAS Micro-Missile Pod (Mark I)", aliases: ["MICRO_MISSILE_POD"] },
        OpticalLaserDazzlerPod => { code: "OPTICAL_DAZZLER_POD", label: "Automated Optical Laser Seeker Dazzler Pod", aliases: ["DAZZLER_POD"] },
        CompactHpmCounterSwarmPod => { code: "HPM_SWARM_POD", label: "Solid-State GaN High-Power Microwave (HPM) Pod", aliases: ["HPM_POD"] },
        PassiveAcousticDroneArray => { code: "ACOUSTIC_DRONE_ARRAY", label: "3D TinyML Passive Acoustic Drone-Rotor Array (0 R_DF)", aliases: ["ACOUSTIC_ARRAY"] },
    }
}

/// Weight, power, acoustic, hardpoint category, and cost specification for a [`DroneModuleId`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DroneModuleSpec {
    pub id: DroneModuleId,
    pub name: &'static str,
    pub mount_category: DroneMountCategory,
    pub mass_kg: f64,
    pub power_draw_w: f64,
    pub added_battery_wh: f64,
    pub acoustic_hea_mod: i32,
    pub cost_usd: i32,
    pub access_class: BlackMarketRestrictionClass,
}

macro_rules! dm {
    ($id:ident, $name:literal, $cat:ident, $mass:expr, $w:expr, $wh:expr, $hea:expr, $cost:expr, $acc:ident) => {
        DroneModuleSpec {
            id: DroneModuleId::$id,
            name: $name,
            mount_category: DroneMountCategory::$cat,
            mass_kg: $mass,
            power_draw_w: $w,
            added_battery_wh: $wh,
            acoustic_hea_mod: $hea,
            cost_usd: $cost,
            access_class: BlackMarketRestrictionClass::$acc,
        }
    };
}

/// Canonical 18-entry Modular Drone & UGV Payload Catalog.
pub const DRONE_MODULE_CATALOG: [DroneModuleSpec; 18] = [
    dm!(
        ElectroOpticalFlirGimbal,
        "EO/LWIR Stabilized Thermal Gimbal",
        OpticsOrSensor,
        0.45,
        18.0,
        0.0,
        0,
        4200,
        Class2LawEnforcementParamilitary
    ),
    dm!(
        LidarSlamMapper,
        "3D LiDAR SLAM Indoor Mapper",
        OpticsOrSensor,
        0.35,
        14.0,
        0.0,
        0,
        3800,
        Class1LicensedCivilian
    ),
    dm!(
        MeshRelayTransceiver,
        "Encrypted Directional Mesh Comms Relay",
        CommsOrEw,
        0.20,
        10.0,
        0.0,
        0,
        1600,
        Class1LicensedCivilian
    ),
    dm!(
        AcousticNoiseShroud,
        "Toroidal Low-Noise Prop Shroud",
        CommsOrEw,
        0.30,
        12.0,
        0.0,
        4,
        1900,
        Class2LawEnforcementParamilitary
    ),
    dm!(
        ArticulatedManipulatorArm,
        "6-DoF Precision EOD Manipulator Arm",
        UtilityOrPayload,
        3.20,
        45.0,
        0.0,
        0,
        9500,
        Class2LawEnforcementParamilitary
    ),
    dm!(
        LightweightWeaponMount,
        "Gyro-Stabilized Weapon / Breacher Mount",
        WeaponHardpoint,
        4.50,
        25.0,
        0.0,
        0,
        14000,
        Class3MilitaryOrdnanceFullAuto
    ),
    dm!(
        PayloadDropperBay,
        "Servo Release Dropper Bay",
        UtilityOrPayload,
        0.40,
        4.0,
        0.0,
        0,
        850,
        Class2LawEnforcementParamilitary
    ),
    dm!(
        SolidStateBatteryPack,
        "High-Density Solid-State Auxiliary Battery",
        UtilityOrPayload,
        0.90,
        0.0,
        220.0,
        0,
        1400,
        Class1LicensedCivilian
    ),
    dm!(
        PassiveRfSnifferPod,
        "Wideband Passive RF Sniffer & DF Pod",
        CommsOrEw,
        0.35,
        10.0,
        0.0,
        0,
        2600,
        Class2LawEnforcementParamilitary
    ),
    dm!(
        MiniEcmJammerPod,
        "Aerial / UGV Cognitive Mini-ECM Jammer Pod",
        CommsOrEw,
        1.10,
        32.0,
        0.0,
        0,
        5800,
        Class3MilitaryOrdnanceFullAuto
    ),
    dm!(
        SatcomBurstRelay,
        "LEO SATCOM Beyond-Line-of-Sight Relay",
        CommsOrEw,
        0.65,
        18.0,
        0.0,
        0,
        4800,
        Class2LawEnforcementParamilitary
    ),
    dm!(
        AirGapPhysicalTapProbe,
        "Extendable Ethernet / Optical Air-Gap Tap Probe",
        UtilityOrPayload,
        0.45,
        6.0,
        0.0,
        0,
        3100,
        Class2LawEnforcementParamilitary
    ),
    dm!(
        DisposableAtOrLoiterWarhead,
        "Shaped-Charge / Frag Loitering Warhead",
        WeaponHardpoint,
        2.80,
        4.0,
        0.0,
        0,
        6500,
        Class3MilitaryOrdnanceFullAuto
    ),
    dm!(
        CounterUasCaptureNetPod,
        "Ballistic Kevlar Anti-Drone Capture Net Pod",
        WeaponHardpoint,
        0.55,
        8.0,
        0.0,
        0,
        1800,
        Class1LicensedCivilian
    ),
    dm!(
        CounterUasMicroMissilePod,
        "Dual Guided Counter-UAS Micro-Missile Pod (Mark I)",
        WeaponHardpoint,
        3.60,
        12.0,
        0.0,
        0,
        16500,
        Class3MilitaryOrdnanceFullAuto
    ),
    dm!(
        OpticalLaserDazzlerPod,
        "Automated Optical Laser Seeker Dazzler Pod",
        CommsOrEw,
        0.75,
        35.0,
        0.0,
        0,
        7400,
        Class2LawEnforcementParamilitary
    ),
    dm!(
        CompactHpmCounterSwarmPod,
        "Solid-State GaN High-Power Microwave (HPM) Pod",
        CommsOrEw,
        6.50,
        420.0,
        0.0,
        -1,
        42000,
        Class3MilitaryOrdnanceFullAuto
    ),
    dm!(
        PassiveAcousticDroneArray,
        "3D TinyML Passive Acoustic Drone-Rotor Array",
        OpticsOrSensor,
        0.30,
        6.0,
        0.0,
        0,
        2200,
        Class1LicensedCivilian
    ),
];

impl_static_catalog!(DroneModuleId => DroneModuleSpec : DRONE_MODULE_CATALOG);

/// Returns all 18 canonical Drone Payload Modules.
#[must_use]
pub const fn canonical_drone_module_catalog() -> &'static [DroneModuleSpec] {
    &DRONE_MODULE_CATALOG
}

/// Complete physical & endurance evaluation of an assembled modular drone or UGV.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModularDroneDesignEval {
    pub chassis: DroneChassisClass,
    pub payload_mass_kg: f64,
    pub max_payload_kg: f64,
    pub total_mass_kg: f64,
    pub payload_utilization_ratio: f64,
    pub airworthy_or_mobile: bool,
    pub total_battery_wh: f64,
    pub total_power_draw_w: f64,
    pub endurance_min: f64,
    pub effective_top_speed_mps: f64,
    pub chassis_pr: i32,
    pub structural_integrity_si: i32,
    pub acoustic_hea_mod: i32,
    pub total_cost_usd: i32,
    pub access_class: BlackMarketRestrictionClass,
}

/// Evaluates payload capacity, real power endurance $T_{\text{endurance}} = (E_{\text{bat}}/P_{\text{total}}) \times 60\text{ min}$,
/// speed derating, armor, acoustic signature, and total cost for a modular drone build.
#[must_use]
pub fn evaluate_modular_drone_design(
    chassis: DroneChassisClass,
    modules: &[DroneModuleId],
    extra_armor_pr: i32,
    autonomy_compute_w: f64,
) -> ModularDroneDesignEval {
    let ch = chassis.spec();
    let extra_pr = extra_armor_pr.clamp(0, 4);
    let armor_mass_kg = f64::from(extra_pr) * (ch.base_mass_kg * 0.12).max(0.15);

    let mut payload_mass_kg = armor_mass_kg;
    let mut total_battery_wh = ch.base_battery_wh;
    let mut total_power_draw_w = ch.base_power_draw_w + autonomy_compute_w.max(0.0);
    let mut acoustic_hea_mod = ch.base_acoustic_hea_mod;
    let mut total_cost_usd = ch.base_cost_usd + extra_pr * 1200;
    let mut access_class = ch.access_class;

    for m_id in modules {
        let m = m_id.spec();
        payload_mass_kg += m.mass_kg;
        total_battery_wh += m.added_battery_wh;
        total_power_draw_w += m.power_draw_w;
        acoustic_hea_mod += m.acoustic_hea_mod;
        total_cost_usd += m.cost_usd;
        access_class = access_class.max_of(m.access_class);
    }

    let payload_utilization_ratio = payload_mass_kg / ch.max_payload_kg.max(0.05);
    let airworthy_or_mobile = payload_mass_kg <= ch.max_payload_kg + 1e-6;
    let endurance_min = (total_battery_wh / total_power_draw_w.max(1.0)) * 60.0;
    let speed_factor = if !airworthy_or_mobile {
        0.0
    } else if payload_utilization_ratio > 0.6 {
        1.0 - 0.35 * (payload_utilization_ratio - 0.6)
    } else {
        1.0
    };

    ModularDroneDesignEval {
        chassis,
        payload_mass_kg: (payload_mass_kg * 100.0).round() / 100.0,
        max_payload_kg: ch.max_payload_kg,
        total_mass_kg: ((ch.base_mass_kg + payload_mass_kg) * 100.0).round() / 100.0,
        payload_utilization_ratio,
        airworthy_or_mobile,
        total_battery_wh,
        total_power_draw_w,
        endurance_min: (endurance_min * 10.0).round() / 10.0,
        effective_top_speed_mps: (ch.top_speed_mps * speed_factor * 10.0).round() / 10.0,
        chassis_pr: ch.base_pr + extra_pr,
        structural_integrity_si: ch.base_si + extra_pr.div_euclid(2),
        acoustic_hea_mod,
        total_cost_usd,
        access_class,
    }
}

// ============================================================================
// §2 Autonomous Chassis Trauma, Battery Thermal Runaway & EMP
// ============================================================================

define_coded_enum! {
    /// Autonomous Drone / UGV Structural Hit Zone (`robotics_drones_and_ai_architecture.md` §2.1).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum ChassisHitZone [count = 5] {
        RotorsOrDrivetrain => { code: "ROTORS_DRIVETRAIN", label: "Rotors / Actuators / Tracks", aliases: ["ROTORS"] },
        BatteryPackOrPowerbus => { code: "BATTERY_PACK", label: "Lithium Battery Pack / Powerbus", aliases: ["BATTERY"] },
        SensorGimbalOrOptics => { code: "SENSOR_GIMBAL", label: "Optical / FLIR / LiDAR Gimbal", aliases: ["OPTICS"] },
        ComputeCoreOrComms => { code: "COMPUTE_COMMS", label: "Flight Controller / Comms Transceiver", aliases: ["COMPUTE"] },
        ChassisFrame => { code: "CHASSIS_FRAME", label: "Structural Airframe / Hull", aliases: ["FRAME"] },
    }
}

/// Outcome of ballistic, blunt, or EMP trauma to a robotic chassis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RobotChassisDamageEval {
    pub effective_pen: i32,
    pub perforated: bool,
    pub si_lost: i32,
    pub remaining_si: i32,
    pub chassis_destroyed: bool,
    pub mobility_disabled: bool,
    pub thermal_battery_fire_triggered: bool,
    pub optics_blinded: bool,
    pub comms_or_autonomy_degraded: bool,
    pub emp_reboot_ticks: i32,
}

/// Input parameters for [`evaluate_robot_chassis_damage`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RobotChassisDamageInput {
    pub current_si: i32,
    pub chassis_pr: i32,
    pub zone: ChassisHitZone,
    pub attack_pen: i32,
    pub raw_impact: i32,
    pub net_successes: i32,
    pub is_emp_or_arc: bool,
    pub emp_hardened: bool,
}

/// Resolves component damage, Li-ion thermal runaway (`BatteryPackOrPowerbus`), and EMP/arc surges
/// against a drone or UGV (`robotics_drones_and_ai_architecture.md` §2).
#[must_use]
pub fn evaluate_robot_chassis_damage(input: RobotChassisDamageInput) -> RobotChassisDamageEval {
    let RobotChassisDamageInput {
        current_si,
        chassis_pr,
        zone,
        attack_pen,
        raw_impact,
        net_successes,
        is_emp_or_arc,
        emp_hardened,
    } = input;
    let effective_pen = attack_pen + net_successes.max(0).div_euclid(2);
    let perforated = effective_pen > chassis_pr;
    let si_lost = if perforated {
        (1 + (raw_impact - chassis_pr).max(0).div_euclid(3)).max(1)
    } else if raw_impact >= chassis_pr + 4 {
        1
    } else {
        0
    };
    let remaining_si = (current_si - si_lost).max(0);
    let chassis_destroyed = remaining_si == 0;

    let mobility_disabled = perforated && zone == ChassisHitZone::RotorsOrDrivetrain;
    let thermal_battery_fire_triggered =
        perforated && zone == ChassisHitZone::BatteryPackOrPowerbus;
    let optics_blinded = perforated && zone == ChassisHitZone::SensorGimbalOrOptics;
    let mut comms_or_autonomy_degraded = perforated && zone == ChassisHitZone::ComputeCoreOrComms;

    let emp_reboot_ticks = if is_emp_or_arc {
        if !emp_hardened {
            comms_or_autonomy_degraded = true;
            40
        } else {
            8
        }
    } else {
        0
    };

    RobotChassisDamageEval {
        effective_pen,
        perforated,
        si_lost,
        remaining_si,
        chassis_destroyed,
        mobility_disabled,
        thermal_battery_fire_triggered,
        optics_blinded,
        comms_or_autonomy_degraded,
        emp_reboot_ticks,
    }
}

// ============================================================================
// §3 AI 2.0 Architecture Engineering, Human–AI Co-Design & Verification Debt
// ============================================================================

define_coded_enum! {
    /// Canonical 5-entry AI 2.0 Architecture Paradigm Catalog (`robotics_drones_and_ai_architecture.md` §3.1).
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum AiArchitectureParadigm [count = 5] {
        EdgeDistilledSlm => { code: "EDGE_SLM", label: "Edge Distilled Small Model (16 GB VRAM)", aliases: ["EDGE_DISTILLED_SLM"] },
        SparseMoETransformer => { code: "SPARSE_MOE", label: "Sparse MoE Foundation Node (128 GB VRAM)", aliases: ["MOE"] },
        NeuroSymbolicVerifier => { code: "NEURO_SYMBOLIC", label: "Neuro-Symbolic Formal Verifier (64 GB VRAM)", aliases: ["FORMAL_VERIFIER"] },
        RecurrentStateSpaceEdge => { code: "RECURRENT_SSM", label: "Linear Recurrent SSM Embedded (24 GB VRAM)", aliases: ["SSM"] },
        SplitBrainDualSubstrate2035 => { code: "SPLIT_BRAIN_2035", label: "2035 Split-Brain Dual-Substrate Node (256 GB + Link)", aliases: ["SPLIT_BRAIN"] },
    }
}

/// Compute, metabolic, and co-design characteristics for an [`AiArchitectureParadigm`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiArchitectureSpec {
    pub id: AiArchitectureParadigm,
    pub name: &'static str,
    pub vram_gb_req: i32,
    pub power_draw_w: i32,
    pub inference_latency_ticks: i32,
    pub default_metabolic_mode: SyntheticMetabolicMode,
    /// Negative $\Delta_{\text{tool}}$ assistance bonus granted to engineering/software project checks.
    pub codesign_tool_bonus: i32,
    /// Baseline hallucination / opacity hidden $\Delta_{\text{ext}}$ shift.
    pub hallucination_risk_delta_ext: i32,
    pub hardware_cost_usd: i32,
    pub access_class: BlackMarketRestrictionClass,
}

macro_rules! ai_arch {
    ($id:ident, $name:literal, $vram:expr, $w:expr, $lat:expr, $mode:ident, $tool:expr, $hall:expr, $cost:expr, $acc:ident) => {
        AiArchitectureSpec {
            id: AiArchitectureParadigm::$id,
            name: $name,
            vram_gb_req: $vram,
            power_draw_w: $w,
            inference_latency_ticks: $lat,
            default_metabolic_mode: SyntheticMetabolicMode::$mode,
            codesign_tool_bonus: $tool,
            hallucination_risk_delta_ext: $hall,
            hardware_cost_usd: $cost,
            access_class: BlackMarketRestrictionClass::$acc,
        }
    };
}

/// Canonical 5-entry AI 2.0 Architecture Catalog.
pub const AI_ARCHITECTURE_CATALOG: [AiArchitectureSpec; 5] = [
    ai_arch!(
        EdgeDistilledSlm,
        "Edge Distilled Small Model",
        16,
        35,
        1,
        EdgeSlimeMold,
        -1,
        4,
        2500,
        Class1LicensedCivilian
    ),
    ai_arch!(
        SparseMoETransformer,
        "Sparse MoE Foundation Node",
        128,
        450,
        2,
        LocalCompressedSsm,
        -3,
        2,
        38000,
        Class2LawEnforcementParamilitary
    ),
    ai_arch!(
        NeuroSymbolicVerifier,
        "Neuro-Symbolic Formal Verifier",
        64,
        180,
        3,
        LocalCompressedSsm,
        -2,
        -2,
        55000,
        Class2LawEnforcementParamilitary
    ),
    ai_arch!(
        RecurrentStateSpaceEdge,
        "Linear Recurrent SSM Embedded",
        24,
        55,
        1,
        LocalCompressedSsm,
        -2,
        1,
        18000,
        Class2LawEnforcementParamilitary
    ),
    ai_arch!(
        SplitBrainDualSubstrate2035,
        "2035 Split-Brain Dual-Substrate Node",
        256,
        850,
        1,
        QuantumTetheredSprint,
        -4,
        3,
        320000,
        Class4StrategicStateSecret
    ),
];

impl_static_catalog!(AiArchitectureParadigm => AiArchitectureSpec : AI_ARCHITECTURE_CATALOG);

/// Returns all 5 canonical AI 2.0 Architecture Specifications.
#[must_use]
pub const fn canonical_ai_architecture_catalog() -> &'static [AiArchitectureSpec] {
    &AI_ARCHITECTURE_CATALOG
}

/// Effect payload of a Human–AI Co-Design engineering sprint
/// (`docs/ttrpg/07-engineering-and-tech/robotics_drones_and_ai_architecture.md` §3.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HumanAiCodesignEffect {
    pub paradigm: AiArchitectureParadigm,
    pub overreach_gap: i32,
    pub clock_successes_gained: i32,
    pub verification_debt_added: i32,
    pub latent_bug_or_drift_risk: bool,
}

/// Input parameters for [`evaluate_human_ai_codesign_session`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HumanAiCodesignInput<'a> {
    pub paradigm: AiArchitectureParadigm,
    pub human_domain_n: i32,
    pub ai_autonomy_leverage: i32,
    pub human_control_c: i32,
    pub internal_mod: i32,
    pub base_task_delta_ext: i32,
    pub human_pairs: &'a [(i32, i32)],
    pub gm_pair: (i32, i32),
    pub tie_rule: ContestedTieRule,
}

/// Resolves a Human–AI Co-Design sprint: leveraging `ai_autonomy_leverage` > `human_domain_n`
/// accelerates Project Clocks at the price of hidden Verification Debt $D_{\text{verify}}$
/// (`robotics_drones_and_ai_architecture.md` §3.2).
#[must_use]
pub fn evaluate_human_ai_codesign_session(
    input: HumanAiCodesignInput<'_>,
) -> ContestedCheck<HumanAiCodesignEffect> {
    let HumanAiCodesignInput {
        paradigm,
        human_domain_n,
        ai_autonomy_leverage,
        human_control_c,
        internal_mod,
        base_task_delta_ext,
        human_pairs,
        gm_pair,
        tie_rule,
    } = input;
    let spec = paradigm.spec();
    let leverage = ai_autonomy_leverage.clamp(0, 6);
    let overreach_gap = (leverage - human_domain_n.max(0)).max(0);
    let hidden_delta_ext =
        base_task_delta_ext + overreach_gap + spec.hallucination_risk_delta_ext.max(0);
    let save = TieredSaveEval::run(TieredSaveInput {
        player: PlayerCheckInput {
            skill_n: human_pairs.len().max(1),
            control_c: human_control_c,
            internal_mod,
            known_tool_mod: spec.codesign_tool_bonus,
            pairs: human_pairs,
        },
        hidden_external_difficulty: hidden_delta_ext,
        tie_rule,
        gm_pair,
    });

    let is_verifier = paradigm == AiArchitectureParadigm::NeuroSymbolicVerifier;
    let speed_boost = leverage.div_euclid(2);

    let effect = save.classify_4way(
        |roll| {
            let debt = if is_verifier {
                (overreach_gap - 1).max(0)
            } else {
                overreach_gap
            };
            HumanAiCodesignEffect {
                paradigm,
                overreach_gap,
                clock_successes_gained: roll.net_successes.max(1) + speed_boost + 1,
                verification_debt_added: debt,
                latent_bug_or_drift_risk: false,
            }
        },
        |roll| {
            let clean = roll.contested_kind == ContestedOutcomeKind::CleanSuccess;
            let base_debt = if clean {
                overreach_gap
            } else {
                overreach_gap + 2
            };
            let debt = if is_verifier {
                (base_debt - 1).max(0)
            } else {
                base_debt
            };
            HumanAiCodesignEffect {
                paradigm,
                overreach_gap,
                clock_successes_gained: roll.net_successes.max(1) + speed_boost,
                verification_debt_added: debt,
                latent_bug_or_drift_risk: !clean && overreach_gap >= 2,
            }
        },
        |_| HumanAiCodesignEffect {
            paradigm,
            overreach_gap,
            clock_successes_gained: 0,
            verification_debt_added: overreach_gap + 1,
            latent_bug_or_drift_risk: overreach_gap >= 1,
        },
        |_| HumanAiCodesignEffect {
            paradigm,
            overreach_gap,
            clock_successes_gained: 0,
            verification_debt_added: overreach_gap + 4,
            latent_bug_or_drift_risk: true,
        },
    );

    ContestedCheck::new(save, effect)
}

/// Effect payload of a Formal Verification & Weight Audit check scrubbing accrued Verification Debt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationDebtAuditEffect {
    pub debt_scrubbed: i32,
    pub remaining_debt: i32,
    pub audit_clean_certified: bool,
    pub hidden_drift_uncovered: bool,
}

/// Input parameters for [`evaluate_verification_debt_audit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerificationDebtAuditInput<'a> {
    pub current_debt: i32,
    pub paradigm: AiArchitectureParadigm,
    pub auditor_control_c: i32,
    pub internal_mod: i32,
    pub auditor_pairs: &'a [(i32, i32)],
    pub gm_pair: (i32, i32),
    pub tie_rule: ContestedTieRule,
}

/// Resolves an engineering / formal-verification audit check to scrub Verification Debt
/// (`robotics_drones_and_ai_architecture.md` §3.3).
#[must_use]
pub fn evaluate_verification_debt_audit(
    input: VerificationDebtAuditInput<'_>,
) -> ContestedCheck<VerificationDebtAuditEffect> {
    let VerificationDebtAuditInput {
        current_debt,
        paradigm,
        auditor_control_c,
        internal_mod,
        auditor_pairs,
        gm_pair,
        tie_rule,
    } = input;
    let spec = paradigm.spec();
    let hidden_ext = current_debt.max(0) + spec.hallucination_risk_delta_ext;
    let tool_mod = if paradigm == AiArchitectureParadigm::NeuroSymbolicVerifier {
        -2
    } else {
        0
    };
    let save = TieredSaveEval::run(TieredSaveInput {
        player: PlayerCheckInput {
            skill_n: auditor_pairs.len().max(1),
            control_c: auditor_control_c,
            internal_mod,
            known_tool_mod: tool_mod,
            pairs: auditor_pairs,
        },
        hidden_external_difficulty: hidden_ext,
        tie_rule,
        gm_pair,
    });

    let debt_before = current_debt.max(0);
    let effect = save.classify_4way(
        |_| {
            let scrubbed = debt_before.min(5);
            let rem = debt_before - scrubbed;
            VerificationDebtAuditEffect {
                debt_scrubbed: scrubbed,
                remaining_debt: rem,
                audit_clean_certified: rem == 0,
                hidden_drift_uncovered: false,
            }
        },
        |roll| {
            let clean = roll.contested_kind == ContestedOutcomeKind::CleanSuccess;
            let scrubbed = debt_before.min(if clean { 3 } else { 1 });
            let rem = debt_before - scrubbed;
            VerificationDebtAuditEffect {
                debt_scrubbed: scrubbed,
                remaining_debt: rem,
                audit_clean_certified: rem == 0 && clean,
                hidden_drift_uncovered: !clean,
            }
        },
        |_| VerificationDebtAuditEffect {
            debt_scrubbed: 0,
            remaining_debt: debt_before,
            audit_clean_certified: false,
            hidden_drift_uncovered: false,
        },
        |_| VerificationDebtAuditEffect {
            debt_scrubbed: 0,
            remaining_debt: debt_before + 1,
            audit_clean_certified: false,
            hidden_drift_uncovered: true,
        },
    );

    ContestedCheck::new(save, effect)
}

// ============================================================================
// §4 Cyber-Prosthetics & Myomer/Neural Augmentations
// ============================================================================

define_coded_enum! {
    /// Canonical 8-entry 2035 Clinical Cyber-Prosthetic & Neural Augmentation Catalog
    /// (`docs/ttrpg/07-engineering-and-tech/robotics_drones_and_ai_architecture.md` §4.1).
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum CyberAugmentId [count = 8] {
        BionicHandFineActuator => { code: "BIONIC_HAND", label: "Bionic Myoelectric Precision Hand (+2 DEX)", aliases: [] },
        MyomerCyberArm => { code: "MYOMER_ARM", label: "Titanium-Myomer Cybernetic Arm (+2 Force Cap)", aliases: [] },
        CarbonMyomerCyberLegs => { code: "MYOMER_LEGS", label: "Carbon-Myomer Spring-Achilles Legs (+2 Tempo Cap)", aliases: [] },
        RetinalHudAndLowLightOptics => { code: "RETINAL_HUD", label: "Retinal AR HUD & Low-Light/Thermal Optics (+2 SIG)", aliases: ["RETINAL_OPTICS"] },
        CochlearCommsAndAcousticFilter => { code: "COCHLEAR_FILTER", label: "Cochlear Mesh Comms & Tinnitus Gate (+2 HEA)", aliases: ["COCHLEAR"] },
        SubdermalAramidMeshWeave => { code: "SUBDERMAL_ARMOR", label: "Subdermal Dyneema-Aramid Mesh Weave (PR 3/2, BTD 2)", aliases: [] },
        CorticalOodaCoProcessor => { code: "CORTICAL_OODA", label: "Cortical OODA Co-Processor (+2 D_cog, +2 OODA)", aliases: ["OODA_COPROCESSOR"] },
        SpinalReflexMyomerBooster => { code: "SPINAL_REFLEX", label: "Spinal Reflex Myomer Accelerator (+1 Tempo/+1 Control/+1 OODA)", aliases: ["SPINAL_BOOSTER"] },
    }
}

/// Clinical performance, mass, surgical upkeep, and restriction specification for a [`CyberAugmentId`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CyberAugmentSpec {
    pub id: CyberAugmentId,
    pub name: &'static str,
    pub triad_cap_bonus: Triad<i32>,
    pub dex_bonus: i32,
    pub sig_bonus: i32,
    pub hea_bonus: i32,
    pub d_cog_bonus: i32,
    pub ooda_bonus: i32,
    pub subdermal_pr_edged: i32,
    pub subdermal_pr_ballistic: i32,
    pub subdermal_btd: i32,
    pub immune_to_tinnitus: bool,
    pub mass_kg: f64,
    pub install_cost_usd: i32,
    pub monthly_maintenance_usd: i32,
    pub access_class: BlackMarketRestrictionClass,
}

/// Canonical 8-entry Clinical Cyber-Prosthetics & Myomer/Neural Augmentation Catalog.
pub const CYBER_AUGMENT_CATALOG: [CyberAugmentSpec; 8] = [
    CyberAugmentSpec {
        id: CyberAugmentId::BionicHandFineActuator,
        name: "Bionic Myoelectric Precision Hand",
        triad_cap_bonus: Triad::ZERO,
        dex_bonus: 2,
        sig_bonus: 0,
        hea_bonus: 0,
        d_cog_bonus: 0,
        ooda_bonus: 0,
        subdermal_pr_edged: 0,
        subdermal_pr_ballistic: 0,
        subdermal_btd: 0,
        immune_to_tinnitus: false,
        mass_kg: 0.60,
        install_cost_usd: 12000,
        monthly_maintenance_usd: 120,
        access_class: BlackMarketRestrictionClass::Class1LicensedCivilian,
    },
    CyberAugmentSpec {
        id: CyberAugmentId::MyomerCyberArm,
        name: "Titanium-Myomer Cybernetic Arm",
        triad_cap_bonus: Triad::new(0, 0, 2),
        dex_bonus: 0,
        sig_bonus: 0,
        hea_bonus: 0,
        d_cog_bonus: 0,
        ooda_bonus: 0,
        subdermal_pr_edged: 0,
        subdermal_pr_ballistic: 0,
        subdermal_btd: 0,
        immune_to_tinnitus: false,
        mass_kg: 1.80,
        install_cost_usd: 28000,
        monthly_maintenance_usd: 280,
        access_class: BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
    },
    CyberAugmentSpec {
        id: CyberAugmentId::CarbonMyomerCyberLegs,
        name: "Carbon-Myomer Spring-Achilles Legs",
        triad_cap_bonus: Triad::new(2, 0, 0),
        dex_bonus: 0,
        sig_bonus: 0,
        hea_bonus: 0,
        d_cog_bonus: 0,
        ooda_bonus: 0,
        subdermal_pr_edged: 0,
        subdermal_pr_ballistic: 0,
        subdermal_btd: 0,
        immune_to_tinnitus: false,
        mass_kg: 3.50,
        install_cost_usd: 42000,
        monthly_maintenance_usd: 420,
        access_class: BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
    },
    CyberAugmentSpec {
        id: CyberAugmentId::RetinalHudAndLowLightOptics,
        name: "Retinal AR HUD & Low-Light/Thermal Optics",
        triad_cap_bonus: Triad::ZERO,
        dex_bonus: 0,
        sig_bonus: 2,
        hea_bonus: 0,
        d_cog_bonus: 0,
        ooda_bonus: 0,
        subdermal_pr_edged: 0,
        subdermal_pr_ballistic: 0,
        subdermal_btd: 0,
        immune_to_tinnitus: false,
        mass_kg: 0.10,
        install_cost_usd: 18000,
        monthly_maintenance_usd: 180,
        access_class: BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
    },
    CyberAugmentSpec {
        id: CyberAugmentId::CochlearCommsAndAcousticFilter,
        name: "Cochlear Mesh Comms & Tinnitus Gate",
        triad_cap_bonus: Triad::ZERO,
        dex_bonus: 0,
        sig_bonus: 0,
        hea_bonus: 2,
        d_cog_bonus: 0,
        ooda_bonus: 0,
        subdermal_pr_edged: 0,
        subdermal_pr_ballistic: 0,
        subdermal_btd: 0,
        immune_to_tinnitus: true,
        mass_kg: 0.05,
        install_cost_usd: 11000,
        monthly_maintenance_usd: 110,
        access_class: BlackMarketRestrictionClass::Class1LicensedCivilian,
    },
    CyberAugmentSpec {
        id: CyberAugmentId::SubdermalAramidMeshWeave,
        name: "Subdermal Dyneema-Aramid Mesh Weave",
        triad_cap_bonus: Triad::ZERO,
        dex_bonus: 0,
        sig_bonus: 0,
        hea_bonus: 0,
        d_cog_bonus: 0,
        ooda_bonus: 0,
        subdermal_pr_edged: 3,
        subdermal_pr_ballistic: 2,
        subdermal_btd: 2,
        immune_to_tinnitus: false,
        mass_kg: 2.20,
        install_cost_usd: 35000,
        monthly_maintenance_usd: 350,
        access_class: BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto,
    },
    CyberAugmentSpec {
        id: CyberAugmentId::CorticalOodaCoProcessor,
        name: "Cortical OODA Co-Processor",
        triad_cap_bonus: Triad::ZERO,
        dex_bonus: 0,
        sig_bonus: 0,
        hea_bonus: 0,
        d_cog_bonus: 2,
        ooda_bonus: 2,
        subdermal_pr_edged: 0,
        subdermal_pr_ballistic: 0,
        subdermal_btd: 0,
        immune_to_tinnitus: false,
        mass_kg: 0.15,
        install_cost_usd: 65000,
        monthly_maintenance_usd: 650,
        access_class: BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto,
    },
    CyberAugmentSpec {
        id: CyberAugmentId::SpinalReflexMyomerBooster,
        name: "Spinal Reflex Myomer Accelerator",
        triad_cap_bonus: Triad::new(1, 1, 0),
        dex_bonus: 0,
        sig_bonus: 0,
        hea_bonus: 0,
        d_cog_bonus: 0,
        ooda_bonus: 1,
        subdermal_pr_edged: 0,
        subdermal_pr_ballistic: 0,
        subdermal_btd: 0,
        immune_to_tinnitus: false,
        mass_kg: 1.20,
        install_cost_usd: 58000,
        monthly_maintenance_usd: 580,
        access_class: BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto,
    },
];

impl_static_catalog!(CyberAugmentId => CyberAugmentSpec : CYBER_AUGMENT_CATALOG);

/// Returns all 8 canonical Clinical Cyber-Prosthetics & Augmentation Specifications.
#[must_use]
pub const fn canonical_cyber_augment_catalog() -> &'static [CyberAugmentSpec] {
    &CYBER_AUGMENT_CATALOG
}

/// Complete clinical, physiological, EMP, and Psyche proprioceptive evaluation of a cybernetic loadout
/// (`docs/ttrpg/07-engineering-and-tech/robotics_drones_and_ai_architecture.md` §4.2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CyberAugmentationLoadoutEval {
    pub augment_count: usize,
    pub triad_cap_bonuses: Triad<i32>,
    pub dex_bonus: i32,
    pub sig_bonus: i32,
    pub hea_bonus: i32,
    pub d_cog_bonus: i32,
    pub ooda_bonus: i32,
    pub subdermal_pr_edged: i32,
    pub subdermal_pr_ballistic: i32,
    pub subdermal_btd: i32,
    pub immune_to_tinnitus: bool,
    pub total_mass_kg: f64,
    pub total_install_cost_usd: i32,
    pub monthly_maintenance_usd: i32,
    pub rejection_delta_int: i32,
    pub psyche_proprioceptive_friction_delta_ext: i32,
    pub emp_vulnerable_count: i32,
    pub emp_reboot_ticks: i32,
}

impl ConditionSource for CyberAugmentationLoadoutEval {
    fn to_condition_impact(&self) -> ConditionImpact {
        ConditionImpact {
            delta_int: self.rejection_delta_int,
            delta_ext: 0,
            ..ConditionImpact::ZERO
        }
    }
}

/// Evaluates installed cyber-prosthetics & neural augmentations for tactical cap gains, subdermal armor,
/// surgical/immunosuppressant rejection $\Delta_{\text{int}}$, proprioceptive alienation friction, and EMP hardness.
#[must_use]
pub fn evaluate_cyber_augmentation_loadout(
    augments: &[CyberAugmentId],
    surgical_quality_q: i32,
    emp_hardened: bool,
    immunosuppressant_compliant: bool,
) -> CyberAugmentationLoadoutEval {
    let mut triad_cap_bonuses = Triad::ZERO;
    let mut dex_bonus = 0;
    let mut sig_bonus = 0;
    let mut hea_bonus = 0;
    let mut d_cog_bonus = 0;
    let mut ooda_bonus = 0;
    let mut subdermal_pr_edged = 0;
    let mut subdermal_pr_ballistic = 0;
    let mut subdermal_btd = 0;
    let mut immune_to_tinnitus = false;
    let mut total_mass_kg = 0.0;
    let mut install_sum = 0;
    let mut monthly_maintenance_usd = 0;

    for id in augments {
        let s = id.spec();
        triad_cap_bonuses += s.triad_cap_bonus;
        dex_bonus += s.dex_bonus;
        sig_bonus += s.sig_bonus;
        hea_bonus += s.hea_bonus;
        d_cog_bonus += s.d_cog_bonus;
        ooda_bonus += s.ooda_bonus;
        subdermal_pr_edged = subdermal_pr_edged.max(s.subdermal_pr_edged);
        subdermal_pr_ballistic = subdermal_pr_ballistic.max(s.subdermal_pr_ballistic);
        subdermal_btd = subdermal_btd.max(s.subdermal_btd);
        immune_to_tinnitus = immune_to_tinnitus || s.immune_to_tinnitus;
        total_mass_kg += s.mass_kg;
        install_sum += s.install_cost_usd;
        monthly_maintenance_usd += s.monthly_maintenance_usd;
    }

    let count = augments.len() as i32;
    let total_install_cost_usd = if emp_hardened {
        (f64::from(install_sum) * 1.25).round() as i32
    } else {
        install_sum
    };
    let base_rejection = if !immunosuppressant_compliant {
        count
    } else {
        (count - 2).max(0)
    };
    let rejection_delta_int = if count == 0 {
        0
    } else {
        (base_rejection + (-surgical_quality_q).max(0)).clamp(0, 6)
    };
    let psyche_proprioceptive_friction_delta_ext = (count - 3).max(0) * 2;
    let emp_vulnerable_count = if emp_hardened { 0 } else { count };
    let emp_reboot_ticks = if count == 0 {
        0
    } else if emp_hardened {
        4
    } else {
        20
    };

    CyberAugmentationLoadoutEval {
        augment_count: augments.len(),
        triad_cap_bonuses,
        dex_bonus,
        sig_bonus,
        hea_bonus,
        d_cog_bonus,
        ooda_bonus,
        subdermal_pr_edged,
        subdermal_pr_ballistic,
        subdermal_btd,
        immune_to_tinnitus,
        total_mass_kg: (total_mass_kg * 100.0).round() / 100.0,
        total_install_cost_usd,
        monthly_maintenance_usd,
        rejection_delta_int,
        psyche_proprioceptive_friction_delta_ext,
        emp_vulnerable_count,
        emp_reboot_ticks,
    }
}

// ============================================================================
// §5 Full Custom Drone Builder: Optics, Powerplants/ICE, Thermal & Artificial Muscles
// ============================================================================

define_coded_enum! {
    /// Dedicated onboard optical & sensor suite for a drone or UGV.
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum DroneOpticsKind [count = 5] {
        #[default]
        DaylightEoCmos => { code: "DAYLIGHT_EO_CMOS", label: "Daylight EO 4K CMOS Gimbal (+0)" },
        StarlightLowLightNir => { code: "STARLIGHT_NIR", label: "Starlight Low-Light NIR Sensor (-1 Observe)" },
        UncooledLwirThermal => { code: "UNCOOLED_LWIR", label: "Uncooled LWIR Thermal Microbolometer (-2 Observe)" },
        DualEoCooledThermalLrf => { code: "DUAL_EO_COOLED_FLIR", label: "Dual EO / Cooled FLIR + LRF Designator (-3 Observe)" },
        MultiSpectralLidarSlam => { code: "MULTISPECTRAL_LIDAR", label: "Multi-Spectral FLIR + 3D LiDAR SLAM (-4 Observe)" },
    }
}

/// Mass, wattage, observe modifier, and cost for a [`DroneOpticsKind`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct DroneOpticsSpec {
    pub id: DroneOpticsKind,
    pub mass_kg: f64,
    pub power_draw_w: f64,
    pub observe_delta_tool: i32,
    pub grants_thermal_flir: bool,
    pub cost_usd: i32,
    pub access_class: BlackMarketRestrictionClass,
}

/// Canonical 5-entry Drone Optics Catalog.
pub const DRONE_OPTICS_CATALOG: [DroneOpticsSpec; 5] = [
    DroneOpticsSpec {
        id: DroneOpticsKind::DaylightEoCmos,
        mass_kg: 0.08,
        power_draw_w: 4.0,
        observe_delta_tool: 0,
        grants_thermal_flir: false,
        cost_usd: 250,
        access_class: BlackMarketRestrictionClass::Class1LicensedCivilian,
    },
    DroneOpticsSpec {
        id: DroneOpticsKind::StarlightLowLightNir,
        mass_kg: 0.14,
        power_draw_w: 7.0,
        observe_delta_tool: -1,
        grants_thermal_flir: false,
        cost_usd: 950,
        access_class: BlackMarketRestrictionClass::Class1LicensedCivilian,
    },
    DroneOpticsSpec {
        id: DroneOpticsKind::UncooledLwirThermal,
        mass_kg: 0.24,
        power_draw_w: 11.0,
        observe_delta_tool: -2,
        grants_thermal_flir: true,
        cost_usd: 2_600,
        access_class: BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
    },
    DroneOpticsSpec {
        id: DroneOpticsKind::DualEoCooledThermalLrf,
        mass_kg: 0.55,
        power_draw_w: 22.0,
        observe_delta_tool: -3,
        grants_thermal_flir: true,
        cost_usd: 6_800,
        access_class: BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto,
    },
    DroneOpticsSpec {
        id: DroneOpticsKind::MultiSpectralLidarSlam,
        mass_kg: 0.78,
        power_draw_w: 28.0,
        observe_delta_tool: -4,
        grants_thermal_flir: true,
        cost_usd: 9_400,
        access_class: BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto,
    },
];

impl_static_catalog!(DroneOpticsKind => DroneOpticsSpec : DRONE_OPTICS_CATALOG);

define_coded_enum! {
    /// Energy storage or internal-combustion powerplant for a drone or UGV.
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum DronePowerplantKind [count = 6] {
        #[default]
        LiPoStandard => { code: "LIPO_STANDARD", label: "Standard High-Discharge LiPo Pack (1.0x Wh)" },
        SiliconAnodeLiIon => { code: "SILICON_ANODE_LIION", label: "Silicon-Anode Li-Ion Endurance Pack (1.45x Wh)" },
        SolidStateLiMetal2035 => { code: "SOLID_STATE_2035", label: "2035 Solid-State Li-Metal Pack (1.9x Wh, Fire-Safe)" },
        HydrogenPemFuelCell => { code: "HYDROGEN_PEM_CELL", label: "Compressed Hydrogen PEM Fuel Cell (3.4x Wh)" },
        MicroIceTwoStrokeGas => { code: "MICRO_ICE_GAS", label: "Micro 2-Stroke ICE + Fuel Tank (5.5x Wh, Loud/Hot)" },
        HybridIceGeneratorElectric => { code: "HYBRID_ICE_ELECTRIC", label: "Hybrid ICE Generator + Buffer Pack (3.8x Wh, Silent Sprint)" },
    }
}

/// Energy density, mass, acoustic/LWIR signature, waste heat, and cost spec for [`DronePowerplantKind`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct DronePowerplantSpec {
    pub id: DronePowerplantKind,
    pub energy_wh_multiplier: f64,
    pub payload_mass_fraction_added: f64,
    pub acoustic_hea_mod: i32,
    pub lwir_signature_delta: i32,
    pub waste_heat_ratio: f64,
    pub thermal_runaway_resistant: bool,
    pub requires_ice_capable_chassis: bool,
    pub cost_usd: i32,
    pub access_class: BlackMarketRestrictionClass,
}

/// Canonical 6-entry Drone Powerplant & Battery Chemistry Catalog.
pub const DRONE_POWERPLANT_CATALOG: [DronePowerplantSpec; 6] = [
    DronePowerplantSpec {
        id: DronePowerplantKind::LiPoStandard,
        energy_wh_multiplier: 1.0,
        payload_mass_fraction_added: 0.0,
        acoustic_hea_mod: 0,
        lwir_signature_delta: 0,
        waste_heat_ratio: 0.20,
        thermal_runaway_resistant: false,
        requires_ice_capable_chassis: false,
        cost_usd: 0,
        access_class: BlackMarketRestrictionClass::Class1LicensedCivilian,
    },
    DronePowerplantSpec {
        id: DronePowerplantKind::SiliconAnodeLiIon,
        energy_wh_multiplier: 1.45,
        payload_mass_fraction_added: -0.02,
        acoustic_hea_mod: 0,
        lwir_signature_delta: 0,
        waste_heat_ratio: 0.18,
        thermal_runaway_resistant: false,
        requires_ice_capable_chassis: false,
        cost_usd: 900,
        access_class: BlackMarketRestrictionClass::Class1LicensedCivilian,
    },
    DronePowerplantSpec {
        id: DronePowerplantKind::SolidStateLiMetal2035,
        energy_wh_multiplier: 1.90,
        payload_mass_fraction_added: -0.03,
        acoustic_hea_mod: 0,
        lwir_signature_delta: -1,
        waste_heat_ratio: 0.14,
        thermal_runaway_resistant: true,
        requires_ice_capable_chassis: false,
        cost_usd: 2_600,
        access_class: BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
    },
    DronePowerplantSpec {
        id: DronePowerplantKind::HydrogenPemFuelCell,
        energy_wh_multiplier: 3.40,
        payload_mass_fraction_added: 0.08,
        acoustic_hea_mod: 0,
        lwir_signature_delta: 1,
        waste_heat_ratio: 0.85,
        thermal_runaway_resistant: true,
        requires_ice_capable_chassis: false,
        cost_usd: 7_500,
        access_class: BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
    },
    DronePowerplantSpec {
        id: DronePowerplantKind::MicroIceTwoStrokeGas,
        energy_wh_multiplier: 5.50,
        payload_mass_fraction_added: 0.14,
        acoustic_hea_mod: -6,
        lwir_signature_delta: 5,
        waste_heat_ratio: 2.40,
        thermal_runaway_resistant: false,
        requires_ice_capable_chassis: true,
        cost_usd: 3_200,
        access_class: BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
    },
    DronePowerplantSpec {
        id: DronePowerplantKind::HybridIceGeneratorElectric,
        energy_wh_multiplier: 3.80,
        payload_mass_fraction_added: 0.18,
        acoustic_hea_mod: -3,
        lwir_signature_delta: 3,
        waste_heat_ratio: 1.60,
        thermal_runaway_resistant: true,
        requires_ice_capable_chassis: true,
        cost_usd: 6_400,
        access_class: BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
    },
];

impl_static_catalog!(DronePowerplantKind => DronePowerplantSpec : DRONE_POWERPLANT_CATALOG);

define_coded_enum! {
    /// Active or passive thermal dissipation & IR baffling package for a drone or UGV.
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum DroneCoolingSystemKind [count = 4] {
        #[default]
        PassiveHeatsinkAirflow => { code: "PASSIVE_HEATSINK", label: "Passive Finned Heatsink & Frame Airflow (1.0x)" },
        ForcedAirDuctedBlower => { code: "FORCED_AIR_BLOWER", label: "Forced-Air Ducted Blower Cooling (1.65x)" },
        LiquidMicroChannelLoop => { code: "LIQUID_MICRO_LOOP", label: "Closed-Loop Liquid Micro-Channel Radiator (2.75x)" },
        PhaseChangeThermalSinkBaffled => { code: "PCM_BAFFLED_SINK", label: "Baffled Phase-Change Thermal Sink (2.2x, -3 LWIR)" },
    }
}

/// Mass, fan draw, cooling multiplier, acoustic/LWIR signature shifts, and cost for [`DroneCoolingSystemKind`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct DroneCoolingSpec {
    pub id: DroneCoolingSystemKind,
    pub mass_kg: f64,
    pub power_draw_w: f64,
    pub dissipation_multiplier: f64,
    pub acoustic_hea_mod: i32,
    pub lwir_signature_delta: i32,
    pub cost_usd: i32,
}

satya_engine_core::impl_catalog_logistics!(
    DroneModuleSpec,
    mass: mass_kg,
    cost: cost_usd,
    access: access_class
);
satya_engine_core::impl_catalog_logistics!(
    DroneOpticsSpec,
    mass: mass_kg,
    cost: cost_usd,
    access: access_class
);
satya_engine_core::impl_catalog_logistics!(DroneCoolingSpec, mass: mass_kg, cost: cost_usd);

/// Canonical 4-entry Drone Cooling Catalog.
pub const DRONE_COOLING_CATALOG: [DroneCoolingSpec; 4] = [
    DroneCoolingSpec {
        id: DroneCoolingSystemKind::PassiveHeatsinkAirflow,
        mass_kg: 0.0,
        power_draw_w: 0.0,
        dissipation_multiplier: 1.0,
        acoustic_hea_mod: 0,
        lwir_signature_delta: 0,
        cost_usd: 0,
    },
    DroneCoolingSpec {
        id: DroneCoolingSystemKind::ForcedAirDuctedBlower,
        mass_kg: 0.25,
        power_draw_w: 8.0,
        dissipation_multiplier: 1.65,
        acoustic_hea_mod: -1,
        lwir_signature_delta: 0,
        cost_usd: 450,
    },
    DroneCoolingSpec {
        id: DroneCoolingSystemKind::LiquidMicroChannelLoop,
        mass_kg: 0.85,
        power_draw_w: 18.0,
        dissipation_multiplier: 2.75,
        acoustic_hea_mod: 0,
        lwir_signature_delta: -1,
        cost_usd: 2_200,
    },
    DroneCoolingSpec {
        id: DroneCoolingSystemKind::PhaseChangeThermalSinkBaffled,
        mass_kg: 1.20,
        power_draw_w: 5.0,
        dissipation_multiplier: 2.20,
        acoustic_hea_mod: 0,
        lwir_signature_delta: -3,
        cost_usd: 3_800,
    },
];

impl_static_catalog!(DroneCoolingSystemKind => DroneCoolingSpec : DRONE_COOLING_CATALOG);

define_coded_enum! {
    /// Drivetrain & artificial-muscle actuation suite, including MIT Media Lab EHD electrofluidic
    /// fiber muscles (Apr 2026) and Penn Engineering self-sensing CoilLCE muscles (2026).
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum DroneActuatorKind [count = 6] {
        #[default]
        StandardAerialPropulsion => { code: "AERIAL_BLDC", label: "Standard Brushless Aerial Motors / Servos" },
        BrushlessElectricGearbox => { code: "BRUSHLESS_GEARBOX", label: "Quasi-Direct-Drive Brushless Leg Gearboxes" },
        ElectroHydraulicActuators => { code: "ELECTRO_HYDRAULIC", label: "High-Pressure Electro-Hydraulic Actuators (+25% Payload)" },
        MitEhdElectrofluidicMuscles => { code: "MIT_EHD_MUSCLE", label: "MIT EHD Electrofluidic Fiber Muscles (+4 Acoustic, -10% Mass)" },
        PennCoilLcePrecisionMuscles => { code: "PENN_COIL_LCE", label: "Penn CoilLCE Self-Sensing Muscles (-2 Manip, +3 Acoustic, Hot)" },
        HybridEhdCoilLceMyomer2035 => { code: "HYBRID_EHD_COIL_2035", label: "2035 Hybrid EHD + CoilLCE Myomer Bundle (+4 Acoustic, -2 Manip)" },
    }
}

/// Mechanical, acoustic, thermal, manipulation, and cost spec for [`DroneActuatorKind`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct DroneActuatorSpec {
    pub id: DroneActuatorKind,
    pub quadruped_or_ground_only: bool,
    pub payload_capacity_mult: f64,
    pub mass_delta_kg: f64,
    pub frame_mass_mult: f64,
    pub acoustic_hea_mod: i32,
    pub manipulation_delta_tool: i32,
    pub waste_heat_mult: f64,
    pub lwir_signature_delta: i32,
    pub cost_usd: i32,
    pub access_class: BlackMarketRestrictionClass,
}

/// Canonical 6-entry Drone Drivetrain & Artificial-Muscle Catalog.
pub const DRONE_ACTUATOR_CATALOG: [DroneActuatorSpec; 6] = [
    DroneActuatorSpec {
        id: DroneActuatorKind::StandardAerialPropulsion,
        quadruped_or_ground_only: false,
        payload_capacity_mult: 1.0,
        mass_delta_kg: 0.0,
        frame_mass_mult: 1.0,
        acoustic_hea_mod: 0,
        manipulation_delta_tool: 0,
        waste_heat_mult: 1.0,
        lwir_signature_delta: 0,
        cost_usd: 0,
        access_class: BlackMarketRestrictionClass::Class1LicensedCivilian,
    },
    DroneActuatorSpec {
        id: DroneActuatorKind::BrushlessElectricGearbox,
        quadruped_or_ground_only: true,
        payload_capacity_mult: 1.0,
        mass_delta_kg: 0.0,
        frame_mass_mult: 1.0,
        acoustic_hea_mod: 0,
        manipulation_delta_tool: 0,
        waste_heat_mult: 1.0,
        lwir_signature_delta: 0,
        cost_usd: 0,
        access_class: BlackMarketRestrictionClass::Class1LicensedCivilian,
    },
    DroneActuatorSpec {
        id: DroneActuatorKind::ElectroHydraulicActuators,
        quadruped_or_ground_only: true,
        payload_capacity_mult: 1.25,
        mass_delta_kg: 2.2,
        frame_mass_mult: 1.0,
        acoustic_hea_mod: -3,
        manipulation_delta_tool: 0,
        waste_heat_mult: 1.30,
        lwir_signature_delta: 2,
        cost_usd: 4_800,
        access_class: BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
    },
    DroneActuatorSpec {
        id: DroneActuatorKind::MitEhdElectrofluidicMuscles,
        quadruped_or_ground_only: true,
        payload_capacity_mult: 0.90,
        mass_delta_kg: 0.0,
        frame_mass_mult: 0.90,
        acoustic_hea_mod: 4,
        manipulation_delta_tool: -1,
        waste_heat_mult: 0.90,
        lwir_signature_delta: -1,
        cost_usd: 8_500,
        access_class: BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
    },
    DroneActuatorSpec {
        id: DroneActuatorKind::PennCoilLcePrecisionMuscles,
        quadruped_or_ground_only: true,
        payload_capacity_mult: 0.95,
        mass_delta_kg: 0.0,
        frame_mass_mult: 0.94,
        acoustic_hea_mod: 3,
        manipulation_delta_tool: -2,
        waste_heat_mult: 1.25,
        lwir_signature_delta: 2,
        cost_usd: 9_200,
        access_class: BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
    },
    DroneActuatorSpec {
        id: DroneActuatorKind::HybridEhdCoilLceMyomer2035,
        quadruped_or_ground_only: true,
        payload_capacity_mult: 1.10,
        mass_delta_kg: 0.4,
        frame_mass_mult: 0.92,
        acoustic_hea_mod: 4,
        manipulation_delta_tool: -2,
        waste_heat_mult: 1.12,
        lwir_signature_delta: 1,
        cost_usd: 16_500,
        access_class: BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto,
    },
];

impl_static_catalog!(DroneActuatorKind => DroneActuatorSpec : DRONE_ACTUATOR_CATALOG);

/// Full engineering blueprint for a custom drone or UGV in the Equipment Builder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomDroneBlueprint {
    pub name: String,
    pub chassis: DroneChassisClass,
    pub optics: DroneOpticsKind,
    pub control_link: DroneControlLinkMode,
    pub rf_eccm_tier: EccmHardeningId,
    pub fiber_spool_km: f64,
    pub onboard_ai: Option<AiArchitectureParadigm>,
    pub powerplant: DronePowerplantKind,
    pub cooling: DroneCoolingSystemKind,
    pub actuator: DroneActuatorKind,
    pub modules: Vec<DroneModuleId>,
    pub extra_armor_pr: i32,
    pub emp_hardened: bool,
    pub workshop: WorkshopFacilityTier,
    pub complexity: ProjectClockComplexity,
    pub build_outcome: BuildOutcomeQuality,
}

/// Complete physical, endurance, thermal, RF, hardpoint, and cost evaluation for [`CustomDroneBlueprint`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomDroneDesignEval {
    pub chassis: DroneChassisClass,
    pub locomotion: DroneLocomotionKind,
    pub payload_mass_kg: f64,
    pub max_payload_kg: f64,
    pub total_mass_kg: f64,
    pub payload_utilization_ratio: f64,
    pub airworthy_or_mobile: bool,
    pub total_energy_wh: f64,
    pub total_power_draw_w: f64,
    pub waste_heat_w: f64,
    pub cooling_capacity_w: f64,
    pub thermal_margin_pct: f64,
    pub thermal_throttling: bool,
    pub endurance_min: f64,
    pub effective_top_speed_mps: f64,
    pub chassis_pr: i32,
    pub structural_integrity_si: i32,
    pub acoustic_hea_mod: i32,
    pub lwir_thermal_signature_mod: i32,
    pub rf_beacon_r_df: i32,
    pub immune_to_rf_jamming: bool,
    pub observe_delta_tool: i32,
    pub manipulation_delta_tool: i32,
    pub comms_slots_used: u8,
    pub comms_slots_max: u8,
    pub utility_slots_used: u8,
    pub utility_slots_max: u8,
    pub weapon_slots_used: u8,
    pub weapon_slots_max: u8,
    pub total_cost_usd: i32,
    pub clock_target_successes: i32,
    pub access_class: BlackMarketRestrictionClass,
    pub quirks: Vec<PrototypeQuirkId>,
    pub warnings: Vec<String>,
}

/// Evaluates a [`CustomDroneBlueprint`] across locomotion, optics, control link, battery/ICE,
/// thermal dissipation, MIT/Penn artificial muscles, hardpoint limits, and workshop tolerances.
#[must_use]
pub fn evaluate_custom_drone_design(bp: &CustomDroneBlueprint) -> CustomDroneDesignEval {
    let ch = bp.chassis.spec();
    let opt = bp.optics.spec();
    let pwr = bp.powerplant.spec();
    let cool = bp.cooling.spec();
    let act = bp.actuator.spec();
    let comp = bp.complexity.spec();

    let mut warnings = Vec::new();
    let mut quirks = Vec::new();

    if pwr.requires_ice_capable_chassis && !ch.supports_ice_powerplant {
        warnings.push(format!(
            "{} requires a larger fixed-wing, heavy VTOL, or ground chassis.",
            bp.powerplant.label()
        ));
    }
    if act.quadruped_or_ground_only
        && !matches!(
            ch.locomotion,
            DroneLocomotionKind::QuadrupedGround | DroneLocomotionKind::TrackedGround
        )
    {
        warnings.push(format!(
            "{} is designed for legged/ground platforms, not aerial airframes.",
            bp.actuator.label()
        ));
    }

    let extra_pr = bp.extra_armor_pr.clamp(0, 4);
    let armor_mass_kg = f64::from(extra_pr) * (ch.base_mass_kg * 0.12).max(0.15);
    let fiber_mass_kg = if bp.control_link == DroneControlLinkMode::FlyByWireFiberTether {
        bp.fiber_spool_km.clamp(0.5, 20.0) * 0.14
    } else {
        0.0
    };
    let ai_spec = bp.onboard_ai.map(|a| a.spec());
    let ai_draw_w = match bp.control_link {
        DroneControlLinkMode::AutonomousOnboardAi => {
            f64::from(ai_spec.map_or(20, |s| s.power_draw_w))
        }
        _ => f64::from(ai_spec.map_or(0, |s| s.power_draw_w / 2)),
    };
    let ai_mass_kg = if bp.onboard_ai.is_some() { 0.35 } else { 0.0 };
    let ai_cost_usd = ai_spec.map_or(0, |s| s.hardware_cost_usd / 4);

    let max_payload_kg = ((ch.max_payload_kg * act.payload_capacity_mult) * 100.0).round() / 100.0;
    let powerplant_mass_delta = (ch.base_mass_kg * pwr.payload_mass_fraction_added).max(-0.2);

    let mut payload_mass_kg = armor_mass_kg
        + opt.mass_kg
        + cool.mass_kg
        + fiber_mass_kg
        + ai_mass_kg
        + powerplant_mass_delta.max(0.0);
    let mut total_energy_wh = ch.base_battery_wh * pwr.energy_wh_multiplier;
    let mut total_power_draw_w =
        ch.base_power_draw_w + opt.power_draw_w + cool.power_draw_w + ai_draw_w;
    let mut acoustic_hea_mod = ch.base_acoustic_hea_mod
        + pwr.acoustic_hea_mod
        + cool.acoustic_hea_mod
        + act.acoustic_hea_mod;
    let mut total_cost_usd = ch.base_cost_usd
        + extra_pr * 1200
        + opt.cost_usd
        + pwr.cost_usd
        + cool.cost_usd
        + act.cost_usd
        + ai_cost_usd
        + if bp.emp_hardened { 1400 } else { 0 };
    let mut access_class = ch
        .access_class
        .max_of(opt.access_class)
        .max_of(pwr.access_class)
        .max_of(act.access_class);

    let (mut comms_used, mut util_used, mut wpn_used) = (0u8, 0u8, 0u8);
    for m_id in &bp.modules {
        let m = m_id.spec();
        match m.mount_category {
            DroneMountCategory::OpticsOrSensor => util_used = util_used.saturating_add(1),
            DroneMountCategory::CommsOrEw => comms_used = comms_used.saturating_add(1),
            DroneMountCategory::UtilityOrPayload => util_used = util_used.saturating_add(1),
            DroneMountCategory::WeaponHardpoint => {
                wpn_used = wpn_used.saturating_add(1);
                if *m_id == DroneModuleId::LightweightWeaponMount && !ch.supports_recoil_weapon {
                    warnings.push(format!(
                        "{} cannot stabilize recoil from {}; use a disposable warhead or heavier chassis.",
                        ch.name, m.name
                    ));
                }
            }
        }
        payload_mass_kg += m.mass_kg;
        total_energy_wh += m.added_battery_wh;
        total_power_draw_w += m.power_draw_w;
        acoustic_hea_mod += m.acoustic_hea_mod;
        total_cost_usd += m.cost_usd;
        access_class = access_class.max_of(m.access_class);
    }

    if comms_used > ch.comms_ew_slots {
        warnings.push(format!(
            "Comms/EW mounts ({comms_used}/{}) exceed chassis hardpoints.",
            ch.comms_ew_slots
        ));
    }
    if util_used > ch.utility_slots {
        warnings.push(format!(
            "Utility/Payload mounts ({util_used}/{}) exceed chassis hardpoints.",
            ch.utility_slots
        ));
    }
    if wpn_used > ch.weapon_slots {
        warnings.push(format!(
            "Weapon hardpoints ({wpn_used}/{}) exceed chassis limits.",
            ch.weapon_slots
        ));
    }

    let base_frame_kg = (ch.base_mass_kg * act.frame_mass_mult) + act.mass_delta_kg;
    let total_mass_kg = ((base_frame_kg + payload_mass_kg) * 100.0).round() / 100.0;
    let payload_utilization_ratio = payload_mass_kg / max_payload_kg.max(0.05);
    let airworthy_or_mobile = payload_mass_kg <= max_payload_kg + 1e-6;

    // Thermal dissipation budget: waste heat from drive/ICE/AI/CoilLCE vs cooling capacity
    let waste_heat_w =
        ((total_power_draw_w * (0.28 + pwr.waste_heat_ratio * 0.55) * act.waste_heat_mult) * 10.0)
            .round()
            / 10.0;
    let cooling_capacity_w =
        ((ch.base_thermal_dissipation_w * cool.dissipation_multiplier) * 10.0).round() / 10.0;
    let thermal_margin_pct =
        (((cooling_capacity_w - waste_heat_w) / cooling_capacity_w.max(1.0)) * 100.0).round();
    let thermal_throttling = waste_heat_w > cooling_capacity_w + 1e-6;
    if thermal_throttling {
        warnings.push(format!(
            "Thermal dissipation deficit ({waste_heat_w:.0} W heat > {cooling_capacity_w:.0} W cooling): upgrade cooling or reduce draw."
        ));
    }

    let lwir_thermal_signature_mod = pwr.lwir_signature_delta
        + cool.lwir_signature_delta
        + act.lwir_signature_delta
        + if thermal_throttling { 2 } else { 0 };

    let endurance_min =
        ((total_energy_wh / total_power_draw_w.max(1.0)) * 60.0 * 10.0).round() / 10.0;
    let thermal_speed_mult = if thermal_throttling { 0.80 } else { 1.0 };
    let speed_factor = if !airworthy_or_mobile {
        0.0
    } else if payload_utilization_ratio > 0.6 {
        (1.0 - 0.35 * (payload_utilization_ratio - 0.6)).max(0.35)
    } else {
        1.0
    };

    let (rf_beacon_r_df, immune_to_rf_jamming, link_cost) = match bp.control_link {
        DroneControlLinkMode::FlyByWireFiberTether => (0, true, 1_400),
        DroneControlLinkMode::PointToPointLaserOrDirectional => (0, true, 3_600),
        DroneControlLinkMode::AutonomousOnboardAi => (0, true, 1_800),
        DroneControlLinkMode::RfEncryptedFhss => {
            let eccm = bp.rf_eccm_tier.spec();
            access_class = access_class.max_of(eccm.access_class);
            (
                2 + eccm.auto_triangulation_bonus,
                eccm.immune_to_rf_jamming,
                eccm.cost_usd,
            )
        }
    };
    total_cost_usd += link_cost;

    let _ = apply_workshop_build_outcome(
        bp.workshop,
        bp.build_outcome,
        PrototypeQuirkId::ThermalDriftBarrel,
        true,
        &mut quirks,
    );
    if bp.workshop < WorkshopFacilityTier::CommercialCncMachineShop
        && matches!(
            bp.actuator,
            DroneActuatorKind::MitEhdElectrofluidicMuscles
                | DroneActuatorKind::PennCoilLcePrecisionMuscles
                | DroneActuatorKind::HybridEhdCoilLceMyomer2035
        )
    {
        warnings.push(
            "Artificial muscle fiber lamination needs a Commercial CNC+ clean bench for full reliability."
                .to_string(),
        );
    }

    let scaled_cost = ((f64::from(total_cost_usd))
        * (1.0 + 0.15 * (comp.parts_cost_multiplier - 1.0)))
        .round() as i32;

    CustomDroneDesignEval {
        chassis: bp.chassis,
        locomotion: ch.locomotion,
        payload_mass_kg: (payload_mass_kg * 100.0).round() / 100.0,
        max_payload_kg,
        total_mass_kg,
        payload_utilization_ratio,
        airworthy_or_mobile,
        total_energy_wh: (total_energy_wh * 10.0).round() / 10.0,
        total_power_draw_w: (total_power_draw_w * 10.0).round() / 10.0,
        waste_heat_w,
        cooling_capacity_w,
        thermal_margin_pct,
        thermal_throttling,
        endurance_min,
        effective_top_speed_mps: (ch.top_speed_mps * speed_factor * thermal_speed_mult * 10.0)
            .round()
            / 10.0,
        chassis_pr: ch.base_pr + extra_pr,
        structural_integrity_si: ch.base_si + extra_pr.div_euclid(2),
        acoustic_hea_mod,
        lwir_thermal_signature_mod,
        rf_beacon_r_df,
        immune_to_rf_jamming,
        observe_delta_tool: opt.observe_delta_tool,
        manipulation_delta_tool: act.manipulation_delta_tool,
        comms_slots_used: comms_used,
        comms_slots_max: ch.comms_ew_slots,
        utility_slots_used: util_used,
        utility_slots_max: ch.utility_slots,
        weapon_slots_used: wpn_used,
        weapon_slots_max: ch.weapon_slots,
        total_cost_usd: scaled_cost,
        clock_target_successes: comp.target_successes,
        access_class,
        quirks,
        warnings,
    }
}
