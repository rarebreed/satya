//! # Electronic Warfare, 2035 Surveillance, ECM & ECCM (`07-engineering-and-tech`)
//!
//! Canonical Rust implementation of
//! `docs/ttrpg/07-engineering-and-tech/electronic_warfare_and_surveillance.md`:
//! - **§1 2035 Surveillance Stack & Network Intrusion**: 7-node surveillance catalog
//!   (`SurveillanceNodeKind`, `SURVEILLANCE_NODE_CATALOG`), 4-phase network intrusion
//!   (`NetworkIntrusionPhase`), hard air-gap physical tap enforcement, and `IDS` trace / `Heat` fallout.
//! - **§2 Electronic Countermeasures (`ECM`) & Active Emission Paradox**: 6-method ECM catalog
//!   (`BroadbandRfBarrageJammer` through `FaradayMeshEnclosureTarp`).
//! - **§3 Electronic Counter-Countermeasures (`ECCM`) & Contested EW**: 5-tier hardening catalog
//!   (`UnshieldedCommercialLink` through `AiAdaptiveCognitiveRadio2035`), distance attenuation,
//!   optical/fiber RF immunity, active direction-finding (`DF`) triangulation exposure, and severing
//!   drone/AI 2.0 uplinks into [`SyntheticMetabolicMode::SeveredFaradayReflex`].
//! - **§4 Custom EW Hardware Designer**: Reuses [`WorkshopFacilityTier`], [`ProjectClockComplexity`],
//!   [`BuildOutcomeQuality`], and [`PrototypeQuirkId`] from [`crate::engineering_design`].

use serde::{Deserialize, Serialize};

use crate::engineering_design::{
    BuildOutcomeQuality, ProjectClockComplexity, PrototypeQuirkId, WorkshopFacilityTier,
    apply_workshop_build_outcome,
};
use satya_engine_core::contested_cascade::{ContestedOutcomeKind, ContestedTieRule};
use satya_engine_core::primitives::{
    BlackMarketRestrictionClass, ContestedCheck, PlayerCheckInput, SyntheticMetabolicMode,
    TieredSaveEval, TieredSaveInput,
};
use satya_engine_core::{define_coded_enum, impl_static_catalog};

// ============================================================================
// §1 2035 Surveillance Nodes & Network Intrusion
// ============================================================================

pub use satya_schema::SurveillanceNodeKind;

/// Security & sensor characteristics for a [`SurveillanceNodeKind`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurveillanceNodeSpec {
    pub id: SurveillanceNodeKind,
    pub name: &'static str,
    pub base_sensor_ext: i32,
    pub detects_rf: bool,
    pub detects_thermal: bool,
    pub air_gapped: bool,
    pub trip_heat: i32,
}

macro_rules! surv_node {
    ($id:ident, $name:literal, $ext:expr, $rf:expr, $th:expr, $air:expr, $heat:expr) => {
        SurveillanceNodeSpec {
            id: SurveillanceNodeKind::$id,
            name: $name,
            base_sensor_ext: $ext,
            detects_rf: $rf,
            detects_thermal: $th,
            air_gapped: $air,
            trip_heat: $heat,
        }
    };
}

/// Canonical 7-entry 2035 Surveillance Node Catalog.
pub const SURVEILLANCE_NODE_CATALOG: [SurveillanceNodeSpec; 7] = [
    surv_node!(
        AlprTrafficCamera,
        "ALPR Traffic & Intersection PTZ Camera",
        0,
        false,
        false,
        false,
        1
    ),
    surv_node!(
        BiometricFacialGaitCheckpoint,
        "Biometric Facial & Gait Security Gantry",
        4,
        false,
        false,
        false,
        2
    ),
    surv_node!(
        ImsiCellSiteSimulator,
        "IMSI/BLE Cellular Catcher Node",
        2,
        true,
        false,
        false,
        2
    ),
    surv_node!(
        PassiveAcousticGunshotArray,
        "Passive Acoustic Triangulation Array",
        2,
        false,
        false,
        false,
        2
    ),
    surv_node!(
        ThermalMotionPerimeterTurret,
        "Perimeter LWIR Thermal & Motion Sentry",
        4,
        false,
        true,
        false,
        2
    ),
    surv_node!(
        RfSpectrumDirectionFinder,
        "RF Spectrum Direction-Finding Sensor Array",
        4,
        true,
        false,
        false,
        3
    ),
    surv_node!(
        AirGappedScadaEnclave,
        "Air-Gapped Industrial SCADA / Vault Enclave",
        8,
        false,
        false,
        true,
        3
    ),
];

/// Returns the static catalog specification for a [`SurveillanceNodeKind`].
#[must_use]
pub const fn surveillance_node_spec(kind: SurveillanceNodeKind) -> &'static SurveillanceNodeSpec {
    &SURVEILLANCE_NODE_CATALOG[kind as usize]
}

/// Returns all 7 canonical 2035 Surveillance Node Specifications.
#[must_use]
pub const fn canonical_surveillance_node_catalog() -> &'static [SurveillanceNodeSpec] {
    &SURVEILLANCE_NODE_CATALOG
}

define_coded_enum! {
    /// Four-phase technical intrusion progression against networked or tapped hardware
    /// (`docs/ttrpg/07-engineering-and-tech/electronic_warfare_and_surveillance.md` §1.2).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum NetworkIntrusionPhase [count = 4] {
        ReconAndFootprint => { code: "RECON", label: "Phase 1: RF / Packet Reconnaissance (+0)", aliases: [] },
        CredentialOrExploitEntry => { code: "ENTRY", label: "Phase 2: Exploit / Credential Entry (+2)", aliases: [] },
        LateralMovementAndEscalation => { code: "LATERAL", label: "Phase 3: Lateral Privilege Escalation (+4)", aliases: [] },
        PayloadOrFeedInjection => { code: "PAYLOAD", label: "Phase 4: Feed Loop / Firmware Injection (+4)", aliases: [] },
    }
}

impl NetworkIntrusionPhase {
    /// Incremental hidden external difficulty modifier added by this intrusion phase.
    #[must_use]
    pub const fn phase_ext(self) -> i32 {
        match self {
            Self::ReconAndFootprint => 0,
            Self::CredentialOrExploitEntry => 2,
            Self::LateralMovementAndEscalation | Self::PayloadOrFeedInjection => 4,
        }
    }
}

/// Outcome payload of probing, exploiting, or injecting feeds into a [`SurveillanceNodeKind`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkIntrusionEffect {
    pub node: SurveillanceNodeKind,
    pub phase: NetworkIntrusionPhase,
    pub access_blocked_by_air_gap: bool,
    pub access_gained: bool,
    pub silent_persistence: bool,
    pub ids_trace_added: i32,
    pub heat_added: i32,
    pub next_phase_setup_bonus: i32,
}

/// Input parameters for [`evaluate_network_or_sensor_intrusion`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetworkIntrusionInput<'a> {
    pub node: SurveillanceNodeKind,
    pub phase: NetworkIntrusionPhase,
    pub is_physically_tapped: bool,
    pub operator_control_c: i32,
    pub internal_mod: i32,
    pub tool_mod: i32,
    pub operator_pairs: &'a [(i32, i32)],
    pub gm_pair: (i32, i32),
    pub tie_rule: ContestedTieRule,
}

/// Evaluates a cyber or sensor intrusion step against a [`SurveillanceNodeKind`], strictly enforcing
/// physical-tap requirements on air-gapped enclaves (`electronic_warfare_and_surveillance.md` §1).
#[must_use]
pub fn evaluate_network_or_sensor_intrusion(
    input: NetworkIntrusionInput<'_>,
) -> ContestedCheck<NetworkIntrusionEffect> {
    let NetworkIntrusionInput {
        node,
        phase,
        is_physically_tapped,
        operator_control_c,
        internal_mod,
        tool_mod,
        operator_pairs,
        gm_pair,
        tie_rule,
    } = input;
    let spec = surveillance_node_spec(node);
    let operator = PlayerCheckInput {
        skill_n: operator_pairs.len().max(1),
        control_c: operator_control_c,
        internal_mod,
        known_tool_mod: tool_mod,
        pairs: operator_pairs,
    };
    if spec.air_gapped && !is_physically_tapped {
        let save = TieredSaveEval::run(TieredSaveInput {
            player: operator,
            hidden_external_difficulty: 16,
            tie_rule,
            gm_pair,
        });
        return ContestedCheck::new(
            save,
            NetworkIntrusionEffect {
                node,
                phase,
                access_blocked_by_air_gap: true,
                access_gained: false,
                silent_persistence: false,
                ids_trace_added: 0,
                heat_added: 0,
                next_phase_setup_bonus: 0,
            },
        );
    }

    let hidden_ext = spec.base_sensor_ext + phase.phase_ext();
    let save = TieredSaveEval::run(TieredSaveInput {
        player: operator,
        hidden_external_difficulty: hidden_ext,
        tie_rule,
        gm_pair,
    });

    let effect = save.classify_4way(
        |_| NetworkIntrusionEffect {
            node,
            phase,
            access_blocked_by_air_gap: false,
            access_gained: true,
            silent_persistence: true,
            ids_trace_added: 0,
            heat_added: 0,
            next_phase_setup_bonus: -2,
        },
        |roll| {
            let clean = roll.contested_kind == ContestedOutcomeKind::CleanSuccess;
            NetworkIntrusionEffect {
                node,
                phase,
                access_blocked_by_air_gap: false,
                access_gained: true,
                silent_persistence: clean,
                ids_trace_added: i32::from(!clean),
                heat_added: 0,
                next_phase_setup_bonus: 0,
            }
        },
        |_| NetworkIntrusionEffect {
            node,
            phase,
            access_blocked_by_air_gap: false,
            access_gained: false,
            silent_persistence: false,
            ids_trace_added: 1,
            heat_added: 0,
            next_phase_setup_bonus: 0,
        },
        |_| NetworkIntrusionEffect {
            node,
            phase,
            access_blocked_by_air_gap: false,
            access_gained: false,
            silent_persistence: false,
            ids_trace_added: 3,
            heat_added: spec.trip_heat,
            next_phase_setup_bonus: 0,
        },
    );

    ContestedCheck::new(save, effect)
}

// ============================================================================
// §2 Electronic Countermeasures (ECM) & Active Emission Paradox
// ============================================================================

define_coded_enum! {
    /// Canonical 9-entry Electronic Countermeasure (`ECM`) Method & Rig Catalog
    /// (`docs/ttrpg/07-engineering-and-tech/electronic_warfare_and_surveillance.md` §2.1).
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum EcmMethodId [count = 9] {
        BroadbandRfBarrageJammer => { code: "BROADBAND_BARRAGE", label: "Broadband RF Barrage Jammer (80 m)", aliases: ["BARRAGE_JAMMER"] },
        DirectionalTightBeamJammer => { code: "DIRECTIONAL_JAMMER", label: "Directional Tight-Beam Phased Jammer (150 m)", aliases: ["TIGHT_BEAM_JAMMER"] },
        GnssSpooferDeceptionRig => { code: "GNSS_SPOOFER", label: "GPS/Galileo Navigation Spoofer Rig (120 m)", aliases: [] },
        AdversarialVisionPatch2035 => { code: "ADVERSARIAL_PATCH", label: "2035 Adversarial CV Camouflage Pattern (Passive)", aliases: ["ADVERSARIAL_CAMO"] },
        CameraFeedLoopInjector => { code: "FEED_LOOP_INJECTOR", label: "Video/Telemetry Frame Loop Injector", aliases: [] },
        FaradayMeshEnclosureTarp => { code: "FARADAY_ENCLOSURE", label: "Copper-Nickel Faraday Mesh Tarp / Tent (3 m)", aliases: ["FARADAY_TARP"] },
        HighPowerMicrowaveHpmBurst => { code: "HPM_BURST", label: "High-Power Microwave (HPM) Counter-Swarm Burst (60 m)", aliases: ["HPM", "LEONIDAS"] },
        OpticalLaserSeekerDazzler => { code: "OPTICAL_DAZZLER", label: "Optical Laser Camera / AI Seeker Dazzler (250 m)", aliases: ["LASER_DAZZLER"] },
        MultispectralThermalSmoke => { code: "THERMAL_SMOKE", label: "Multispectral Visual + LWIR Obscurant Smoke (30 m)", aliases: ["LWIR_SMOKE"] },
    }
}

/// Power, range, RF emission signature, and uplink-severing spec for an [`EcmMethodId`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EcmMethodSpec {
    pub id: EcmMethodId,
    pub name: &'static str,
    pub ecm_power: i32,
    pub effective_radius_m: f64,
    pub power_draw_w: f64,
    pub rf_beacon_signature_delta: i32,
    pub is_active_rf_emitter: bool,
    pub severs_drone_and_ai_uplink: bool,
    pub cost_usd: i32,
    pub access_class: BlackMarketRestrictionClass,
}

macro_rules! ecm {
    ($id:ident, $name:literal, $pwr:expr, $rad:expr, $w:expr, $rf_sig:expr, $active:expr, $sever:expr, $cost:expr, $acc:ident) => {
        EcmMethodSpec {
            id: EcmMethodId::$id,
            name: $name,
            ecm_power: $pwr,
            effective_radius_m: $rad,
            power_draw_w: $w,
            rf_beacon_signature_delta: $rf_sig,
            is_active_rf_emitter: $active,
            severs_drone_and_ai_uplink: $sever,
            cost_usd: $cost,
            access_class: BlackMarketRestrictionClass::$acc,
        }
    };
}

/// Canonical 9-entry ECM Countermeasure Catalog.
pub const ECM_METHOD_CATALOG: [EcmMethodSpec; 9] = [
    ecm!(
        BroadbandRfBarrageJammer,
        "Broadband RF Barrage Jammer",
        4,
        80.0,
        45.0,
        8,
        true,
        true,
        2800,
        Class3MilitaryOrdnanceFullAuto
    ),
    ecm!(
        DirectionalTightBeamJammer,
        "Directional Tight-Beam Phased Jammer",
        5,
        150.0,
        30.0,
        3,
        true,
        true,
        6500,
        Class3MilitaryOrdnanceFullAuto
    ),
    ecm!(
        GnssSpooferDeceptionRig,
        "GPS/Galileo Navigation Spoofer Rig",
        4,
        120.0,
        22.0,
        4,
        true,
        false,
        5200,
        Class3MilitaryOrdnanceFullAuto
    ),
    ecm!(
        AdversarialVisionPatch2035,
        "2035 Adversarial CV Camouflage Pattern",
        4,
        0.0,
        2.0,
        0,
        false,
        false,
        1400,
        Class2LawEnforcementParamilitary
    ),
    ecm!(
        CameraFeedLoopInjector,
        "Video/Telemetry Frame Loop Injector",
        5,
        0.0,
        8.0,
        0,
        false,
        false,
        3600,
        Class2LawEnforcementParamilitary
    ),
    ecm!(
        FaradayMeshEnclosureTarp,
        "Copper-Nickel Faraday Mesh Tarp",
        6,
        3.0,
        0.0,
        0,
        false,
        true,
        950,
        Class1LicensedCivilian
    ),
    ecm!(
        HighPowerMicrowaveHpmBurst,
        "High-Power Microwave (HPM) Counter-Swarm Burst",
        6,
        60.0,
        450.0,
        6,
        true,
        true,
        38000,
        Class3MilitaryOrdnanceFullAuto
    ),
    ecm!(
        OpticalLaserSeekerDazzler,
        "Optical Laser Camera / AI Seeker Dazzler",
        5,
        250.0,
        25.0,
        0,
        false,
        false,
        4800,
        Class2LawEnforcementParamilitary
    ),
    ecm!(
        MultispectralThermalSmoke,
        "Multispectral Visual + LWIR Obscurant Smoke",
        5,
        30.0,
        0.0,
        0,
        false,
        false,
        350,
        Class2LawEnforcementParamilitary
    ),
];

impl_static_catalog!(EcmMethodId => EcmMethodSpec : ECM_METHOD_CATALOG);

/// Returns all 9 canonical ECM Method Specifications.
#[must_use]
pub const fn canonical_ecm_method_catalog() -> &'static [EcmMethodSpec] {
    &ECM_METHOD_CATALOG
}

// ============================================================================
// §3 ECCM Hardening, DF Triangulation & Contested EW Resolution
// ============================================================================

define_coded_enum! {
    /// Canonical 6-entry Electronic Counter-Countermeasure (`ECCM`) Link Hardening Catalog
    /// (`docs/ttrpg/07-engineering-and-tech/electronic_warfare_and_surveillance.md` §3.1).
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum EccmHardeningId [count = 6] {
        UnshieldedCommercialLink => { code: "UNSHIELDED_COMMERCIAL", label: "Unshielded Commercial Wi-Fi / LTE Link", aliases: ["UNSHIELDED"] },
        FhssFrequencyHoppingSpread => { code: "FHSS_SPREAD", label: "FHSS Fast Frequency-Hopping Spread Spectrum", aliases: ["FHSS"] },
        DirectionalPhasedArrayNulling => { code: "PHASED_ARRAY_NULLING", label: "Directional Phased-Array Sidelobe Nulling", aliases: ["NULLING"] },
        OpticalLaserOrFiberTether => { code: "OPTICAL_FIBER_TETHER", label: "Line-of-Sight Optical Laser / Fiber-Optic Tether", aliases: ["FIBER_TETHER", "OPTICAL_LINK"] },
        AiAdaptiveCognitiveRadio2035 => { code: "AI_COGNITIVE_RADIO", label: "2035 AI-Adaptive Cognitive Spectrum Radio", aliases: ["COGNITIVE_RADIO"] },
        FaradayHpmHardenedChassis => { code: "FARADAY_HPM_SHIELDED", label: "Faraday-Caged & Surge-Arrested HPM-Hardened Avionics", aliases: ["HPM_HARDENED", "FARADAY_CAGE"] },
    }
}

/// ECCM defense rating, RF immunity, automatic direction-finding bonus, and cost.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EccmHardeningSpec {
    pub id: EccmHardeningId,
    pub name: &'static str,
    pub eccm_rating: i32,
    pub immune_to_rf_jamming: bool,
    pub auto_triangulation_bonus: i32,
    pub cost_usd: i32,
    pub access_class: BlackMarketRestrictionClass,
}

macro_rules! eccm {
    ($id:ident, $name:literal, $rat:expr, $imm:expr, $df:expr, $cost:expr, $acc:ident) => {
        EccmHardeningSpec {
            id: EccmHardeningId::$id,
            name: $name,
            eccm_rating: $rat,
            immune_to_rf_jamming: $imm,
            auto_triangulation_bonus: $df,
            cost_usd: $cost,
            access_class: BlackMarketRestrictionClass::$acc,
        }
    };
}

/// Canonical 6-entry ECCM Link Hardening Catalog.
pub const ECCM_HARDENING_CATALOG: [EccmHardeningSpec; 6] = [
    eccm!(
        UnshieldedCommercialLink,
        "Unshielded Commercial Wi-Fi / LTE Link",
        0,
        false,
        0,
        0,
        Class1LicensedCivilian
    ),
    eccm!(
        FhssFrequencyHoppingSpread,
        "FHSS Fast Frequency-Hopping Spread Spectrum",
        3,
        false,
        1,
        2400,
        Class2LawEnforcementParamilitary
    ),
    eccm!(
        DirectionalPhasedArrayNulling,
        "Directional Phased-Array Sidelobe Nulling",
        4,
        false,
        2,
        8500,
        Class3MilitaryOrdnanceFullAuto
    ),
    eccm!(
        OpticalLaserOrFiberTether,
        "Line-of-Sight Optical Laser / Fiber-Optic Tether",
        6,
        true,
        0,
        4200,
        Class2LawEnforcementParamilitary
    ),
    eccm!(
        AiAdaptiveCognitiveRadio2035,
        "2035 AI-Adaptive Cognitive Spectrum Radio",
        5,
        false,
        3,
        18000,
        Class3MilitaryOrdnanceFullAuto
    ),
    eccm!(
        FaradayHpmHardenedChassis,
        "Faraday-Caged & Surge-Arrested HPM-Hardened Avionics",
        6,
        true,
        0,
        9500,
        Class3MilitaryOrdnanceFullAuto
    ),
];

impl_static_catalog!(EccmHardeningId => EccmHardeningSpec : ECCM_HARDENING_CATALOG);

/// Returns all 6 canonical ECCM Link Hardening Specifications.
#[must_use]
pub const fn canonical_eccm_hardening_catalog() -> &'static [EccmHardeningSpec] {
    &ECCM_HARDENING_CATALOG
}

/// Outcome of an Electronic Warfare contest pairing [`EcmMethodId`] vs. [`EccmHardeningId`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EwContestEffect {
    pub ecm: EcmMethodId,
    pub eccm: EccmHardeningId,
    pub blocked_by_optical_or_fiber_immunity: bool,
    pub net_ew_advantage: i32,
    pub jam_or_spoof_succeeded: bool,
    pub target_uplink_severed: bool,
    pub forced_metabolic_mode: Option<SyntheticMetabolicMode>,
    pub triangulation_signature_r_df: i32,
    pub triangulation_lock_triggered: bool,
}

/// Input parameters for [`evaluate_ecm_vs_eccm_contest`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EwContestInput<'a> {
    pub ecm: EcmMethodId,
    pub eccm: EccmHardeningId,
    pub distance_m: f64,
    pub active_duration_min: f64,
    pub operator_control_c: i32,
    pub internal_mod: i32,
    pub operator_pairs: &'a [(i32, i32)],
    pub gm_pair: (i32, i32),
    pub tie_rule: ContestedTieRule,
}

/// Evaluates an [`EcmMethodId`] engagement against a target protected by [`EccmHardeningId`]
/// (`electronic_warfare_and_surveillance.md` §3.2).
#[must_use]
pub fn evaluate_ecm_vs_eccm_contest(input: EwContestInput<'_>) -> ContestedCheck<EwContestEffect> {
    let EwContestInput {
        ecm,
        eccm,
        distance_m,
        active_duration_min,
        operator_control_c,
        internal_mod,
        operator_pairs,
        gm_pair,
        tie_rule,
    } = input;
    let ecm_spec = ecm.spec();
    let eccm_spec = eccm.spec();

    let range_penalty =
        if ecm_spec.effective_radius_m > 0.0 && distance_m > ecm_spec.effective_radius_m {
            (((distance_m / ecm_spec.effective_radius_m).ceil() as i32) - 1).clamp(0, 3) * 4
        } else {
            0
        };
    let net_ew_advantage = ecm_spec.ecm_power - eccm_spec.eccm_rating;
    let triangulation_signature_r_df = if ecm_spec.is_active_rf_emitter {
        ecm_spec.rf_beacon_signature_delta
            + (active_duration_min.max(0.0) / 2.0).floor() as i32
            + eccm_spec.auto_triangulation_bonus
    } else {
        0
    };
    let operator = PlayerCheckInput {
        skill_n: operator_pairs.len().max(1),
        control_c: operator_control_c,
        internal_mod,
        known_tool_mod: 0,
        pairs: operator_pairs,
    };

    let blocked_by_rf_immunity = eccm_spec.immune_to_rf_jamming
        && ecm_spec.is_active_rf_emitter
        && ecm != EcmMethodId::HighPowerMicrowaveHpmBurst;

    if blocked_by_rf_immunity {
        let save = TieredSaveEval::run(TieredSaveInput {
            player: operator,
            hidden_external_difficulty: 16,
            tie_rule,
            gm_pair,
        });
        return ContestedCheck::new(
            save,
            EwContestEffect {
                ecm,
                eccm,
                blocked_by_optical_or_fiber_immunity: true,
                net_ew_advantage,
                jam_or_spoof_succeeded: false,
                target_uplink_severed: false,
                forced_metabolic_mode: None,
                triangulation_signature_r_df,
                triangulation_lock_triggered: triangulation_signature_r_df >= 8,
            },
        );
    }

    let hidden_ext = (eccm_spec.eccm_rating - ecm_spec.ecm_power) * 2 + range_penalty;
    let save = TieredSaveEval::run(TieredSaveInput {
        player: operator,
        hidden_external_difficulty: hidden_ext,
        tie_rule,
        gm_pair,
    });

    let sever_mode = if ecm_spec.severs_drone_and_ai_uplink {
        Some(SyntheticMetabolicMode::SeveredFaradayReflex)
    } else {
        None
    };

    let effect = save.classify_4way(
        |_| EwContestEffect {
            ecm,
            eccm,
            blocked_by_optical_or_fiber_immunity: false,
            net_ew_advantage,
            jam_or_spoof_succeeded: true,
            target_uplink_severed: ecm_spec.severs_drone_and_ai_uplink,
            forced_metabolic_mode: sever_mode,
            triangulation_signature_r_df,
            triangulation_lock_triggered: ecm_spec.is_active_rf_emitter
                && triangulation_signature_r_df >= 10,
        },
        |roll| {
            let clean = roll.contested_kind == ContestedOutcomeKind::CleanSuccess;
            EwContestEffect {
                ecm,
                eccm,
                blocked_by_optical_or_fiber_immunity: false,
                net_ew_advantage,
                jam_or_spoof_succeeded: true,
                target_uplink_severed: ecm_spec.severs_drone_and_ai_uplink,
                forced_metabolic_mode: sever_mode,
                triangulation_signature_r_df,
                triangulation_lock_triggered: ecm_spec.is_active_rf_emitter
                    && (triangulation_signature_r_df >= 10
                        || (!clean && triangulation_signature_r_df >= 6)),
            }
        },
        |_| EwContestEffect {
            ecm,
            eccm,
            blocked_by_optical_or_fiber_immunity: false,
            net_ew_advantage,
            jam_or_spoof_succeeded: false,
            target_uplink_severed: false,
            forced_metabolic_mode: None,
            triangulation_signature_r_df,
            triangulation_lock_triggered: ecm_spec.is_active_rf_emitter
                && triangulation_signature_r_df >= 6,
        },
        |_| EwContestEffect {
            ecm,
            eccm,
            blocked_by_optical_or_fiber_immunity: false,
            net_ew_advantage,
            jam_or_spoof_succeeded: false,
            target_uplink_severed: false,
            forced_metabolic_mode: None,
            triangulation_signature_r_df,
            triangulation_lock_triggered: ecm_spec.is_active_rf_emitter,
        },
    );

    ContestedCheck::new(save, effect)
}

// ============================================================================
// §4 Custom EW Hardware Designer (Reuses `engineering_design.rs`)
// ============================================================================

define_coded_enum! {
    /// Custom Electronic Warfare / Surveillance Hardware Role
    /// (`docs/ttrpg/07-engineering-and-tech/electronic_warfare_and_surveillance.md` §4.1).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum EwHardwareRole [count = 8] {
        PortableJammerPod => { code: "JAMMER_POD", label: "Backpack / Vehicle ECM Jammer Pod", aliases: [] },
        DirectionalSpooferRifle => { code: "SPOOFER_RIFLE", label: "Directional Cantenna / Yagi Spoofer", aliases: [] },
        PassiveDfSniffer => { code: "PASSIVE_DF_SNIFFER", label: "Passive Multi-Band RF Direction Finder", aliases: ["DF_SNIFFER"] },
        EccmShieldedTransceiver => { code: "ECCM_TRANSCEIVER", label: "Hardened FHSS / Nulling ECCM Transceiver", aliases: [] },
        AdversarialStealthRig => { code: "ADVERSARIAL_RIG", label: "Active CV / IR-Modulated Adversarial Rig", aliases: [] },
        PersonalAcousticDroneDetector => { code: "ACOUSTIC_DRONE_DETECTOR", label: "Personal TinyML Acoustic Drone Detector (0 R_DF)", aliases: ["ACOUSTIC_DETECTOR"] },
        OpticalLaserDazzlerEmitter => { code: "OPTICAL_DAZZLER_RIG", label: "Handheld / Turret Optical Laser Seeker Dazzler (0 R_DF)", aliases: ["DAZZLER_RIG"] },
        HighPowerMicrowaveArray => { code: "HPM_COUNTER_SWARM", label: "High-Power Microwave (HPM) Counter-Swarm Emitter", aliases: ["HPM_EMITTER", "LEONIDAS_ARRAY"] },
    }
}

/// Engineering blueprint for custom ECM/ECCM/DF hardware.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomEwHardwareBlueprint {
    pub role: EwHardwareRole,
    pub requested_ew_power: i32,
    pub rf_stealth_baffled: bool,
    pub battery_wh: f64,
    pub workshop: WorkshopFacilityTier,
    pub complexity: ProjectClockComplexity,
    pub build_outcome: BuildOutcomeQuality,
}

/// Output specification for a fabricated custom EW hardware system.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomEwHardwareDesignResult {
    pub role: EwHardwareRole,
    pub effective_ew_power: i32,
    pub rf_beacon_signature_delta: i32,
    pub power_draw_w: f64,
    pub battery_endurance_min: f64,
    pub mass_kg: f64,
    pub estimated_cost_usd: i32,
    pub clock_target_successes: i32,
    pub access_class: BlackMarketRestrictionClass,
    pub clamped_by_workshop: bool,
    pub masterwork_bonus_applied: bool,
    pub quirks: Vec<PrototypeQuirkId>,
}

satya_engine_core::impl_catalog_logistics!(
    CustomEwHardwareDesignResult,
    mass: mass_kg,
    cost: estimated_cost_usd,
    access: access_class
);

/// Evaluates custom ECM/ECCM hardware against [`WorkshopFacilityTier`] RF-precision ceilings,
/// Masterwork bonus, spurious emission bleed, battery endurance, and `[Access]`.
#[must_use]
pub fn evaluate_custom_ew_hardware_design(
    bp: &CustomEwHardwareBlueprint,
) -> CustomEwHardwareDesignResult {
    let max_workshop_ew = match bp.workshop {
        WorkshopFacilityTier::FieldBenchImprovised => 2,
        WorkshopFacilityTier::HomeGarageShop => 3,
        WorkshopFacilityTier::CommercialCncMachineShop => 5,
        WorkshopFacilityTier::AerospaceCleanroomLab => 6,
    };
    let req_pwr = bp.requested_ew_power.clamp(1, 6);
    let clamped_by_workshop = req_pwr > max_workshop_ew;
    let mut effective_ew_power = req_pwr.min(max_workshop_ew);

    let (base_power_w, base_kg, base_cost, active_rf, base_rf_sig, base_access): (
        f64,
        f64,
        f64,
        bool,
        i32,
        BlackMarketRestrictionClass,
    ) = match bp.role {
        EwHardwareRole::PortableJammerPod => (
            35.0,
            2.4,
            2200.0,
            true,
            6,
            BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto,
        ),
        EwHardwareRole::DirectionalSpooferRifle => (
            28.0,
            3.1,
            4400.0,
            true,
            3,
            BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto,
        ),
        EwHardwareRole::PassiveDfSniffer => (
            12.0,
            1.1,
            1800.0,
            false,
            0,
            BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
        ),
        EwHardwareRole::EccmShieldedTransceiver => (
            18.0,
            0.9,
            2600.0,
            false,
            1,
            BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
        ),
        EwHardwareRole::AdversarialStealthRig => (
            6.0,
            0.6,
            1200.0,
            false,
            0,
            BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
        ),
        EwHardwareRole::PersonalAcousticDroneDetector => (
            3.0,
            0.25,
            1100.0,
            false,
            0,
            BlackMarketRestrictionClass::Class1LicensedCivilian,
        ),
        EwHardwareRole::OpticalLaserDazzlerEmitter => (
            28.0,
            1.6,
            4600.0,
            false,
            0,
            BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
        ),
        EwHardwareRole::HighPowerMicrowaveArray => (
            420.0,
            14.0,
            36000.0,
            true,
            6,
            BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto,
        ),
    };

    let mut quirks = Vec::new();
    let masterwork_bonus_applied = apply_workshop_build_outcome(
        bp.workshop,
        bp.build_outcome,
        PrototypeQuirkId::HairTriggerOrLoudAction,
        true,
        &mut quirks,
    );
    if masterwork_bonus_applied {
        effective_ew_power = (effective_ew_power + 1).min(6);
    }
    let rf_bleed = if bp.build_outcome == BuildOutcomeQuality::RushedOrBreached {
        2
    } else {
        0
    };
    if clamped_by_workshop {
        quirks.push(PrototypeQuirkId::ProprietaryPartsOnly);
    }

    let power_draw_w: f64 = base_power_w
        + f64::from(effective_ew_power) * 4.0
        + if bp.rf_stealth_baffled { 3.0 } else { 0.0 };
    let battery_endurance_min = if power_draw_w > 0.0 {
        ((bp.battery_wh.max(1.0) / power_draw_w) * 60.0 * 10.0).round() / 10.0
    } else {
        0.0
    };
    let rf_beacon_signature_delta = if active_rf || rf_bleed > 0 {
        ((base_rf_sig - if bp.rf_stealth_baffled { 2 } else { 0 }) + rf_bleed).max(0)
    } else {
        base_rf_sig
    };
    let comp = bp.complexity.spec();
    let mass_kg: f64 = ((base_kg
        + 0.15 * f64::from(effective_ew_power)
        + if bp.rf_stealth_baffled { 0.40 } else { 0.0 })
        * 100.0)
        .round()
        / 100.0;
    let cost_scale: f64 = base_cost
        * comp.parts_cost_multiplier
        * (1.0 + 0.15 * f64::from(effective_ew_power))
        * if bp.rf_stealth_baffled { 1.25 } else { 1.0 };

    CustomEwHardwareDesignResult {
        role: bp.role,
        effective_ew_power,
        rf_beacon_signature_delta,
        power_draw_w,
        battery_endurance_min,
        mass_kg,
        estimated_cost_usd: cost_scale.round() as i32,
        clock_target_successes: comp.target_successes,
        access_class: base_access.max_of(if effective_ew_power >= 5 {
            BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto
        } else {
            BlackMarketRestrictionClass::Class1LicensedCivilian
        }),
        clamped_by_workshop,
        masterwork_bonus_applied,
        quirks,
    }
}

// ============================================================================
// §5 Full-Stack Comms, Range Bands, Sniffers, AI Cognitive EW & Crypto (2035)
// ============================================================================

define_coded_enum! {
    /// Physical electromagnetic or optical transmission medium for communications & EW rigs.
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum EmfMediumBand [count = 7] {
        HfNvisSkywave => { code: "HF_NVIS", label: "HF / NVIS Skywave (3-30 MHz Regional)" },
        #[default]
        VhfUhfTactical => { code: "VHF_UHF", label: "VHF/UHF Tactical (30-512 MHz Wall-Penetrating)" },
        ShfMeshManet => { code: "SHF_MANET", label: "SHF Wideband MANET Mesh (1.2-6 GHz)" },
        MmWave60GhzLpi => { code: "MMWAVE_60GHZ", label: "60 GHz Directional mmWave (O2-Absorbed LPI)" },
        OpticalFsoLaser => { code: "OPTICAL_FSO", label: "Free-Space Optical (FSO) IR Laser (0 RF)" },
        FiberOpticTether => { code: "FIBER_TETHER", label: "Armored Optical Fiber Tether (0 RF)" },
        LeoSatcomBurst => { code: "LEO_SATCOM", label: "LEO SATCOM L/Ka-Band Burst Uplink" },
    }
}

define_coded_enum! {
    /// Physical wall/obstruction attenuation behavior of an EMF propagation medium.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum WallPenetrationProfile {
        HighIonospheric => { code: "HIGH_IONOSPHERIC", label: "High (Ionospheric Skywave / Foliage)" },
        StrongUrbanConcrete => { code: "STRONG_URBAN_CONCRETE", label: "Strong (Concrete / Urban Interiors)" },
        ModerateReinforcedConcrete => { code: "MODERATE_REINFORCED_CONCRETE", label: "Moderate (Attenuates in Reinforced Concrete)" },
        LowSkyView => { code: "LOW_SKY_VIEW", label: "Low (Requires Sky View)" },
        NoneBlockedO2Absorbed => { code: "NONE_O2_BLOCKED", label: "None (Blocked by Walls, O2-Absorbed >800m)" },
        NoneOpticalLosOnly => { code: "NONE_OPTICAL_LOS", label: "None (Requires Clear LoS; Fog Attenuates)" },
        PhysicalCableImmune => { code: "PHYSICAL_CABLE", label: "Physical Cable (Immune to Walls & RF)" },
    }
}

/// Physical propagation, jam immunity, DF exposure, bandwidth, and cost metadata for [`EmfMediumBand`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct EmfMediumSpec {
    pub id: EmfMediumBand,
    pub band_label: &'static str,
    pub wall_penetration: WallPenetrationProfile,
    pub requires_los: bool,
    pub rf_jam_immune: bool,
    pub base_bandwidth_label: &'static str,
    pub base_df_delta: i32,
    pub base_cost_usd: i32,
    pub access_class: BlackMarketRestrictionClass,
}

/// Canonical 7-entry EMF Propagation Medium Catalog.
pub const EMF_MEDIUM_CATALOG: [EmfMediumSpec; 7] = [
    EmfMediumSpec {
        id: EmfMediumBand::HfNvisSkywave,
        band_label: "3-30 MHz",
        wall_penetration: WallPenetrationProfile::HighIonospheric,
        requires_los: false,
        rf_jam_immune: false,
        base_bandwidth_label: "2.4-19.2 kbps Voice/Text",
        base_df_delta: 4,
        base_cost_usd: 1_900,
        access_class: BlackMarketRestrictionClass::Class1LicensedCivilian,
    },
    EmfMediumSpec {
        id: EmfMediumBand::VhfUhfTactical,
        band_label: "30-512 MHz",
        wall_penetration: WallPenetrationProfile::StrongUrbanConcrete,
        requires_los: false,
        rf_jam_immune: false,
        base_bandwidth_label: "64-512 kbps Voice/Telemetry",
        base_df_delta: 3,
        base_cost_usd: 650,
        access_class: BlackMarketRestrictionClass::Class1LicensedCivilian,
    },
    EmfMediumSpec {
        id: EmfMediumBand::ShfMeshManet,
        band_label: "1.2-6 GHz",
        wall_penetration: WallPenetrationProfile::ModerateReinforcedConcrete,
        requires_los: false,
        rf_jam_immune: false,
        base_bandwidth_label: "20-120 Mbps HD Video/Swarm",
        base_df_delta: 2,
        base_cost_usd: 1_400,
        access_class: BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
    },
    EmfMediumSpec {
        id: EmfMediumBand::MmWave60GhzLpi,
        band_label: "57-66 GHz",
        wall_penetration: WallPenetrationProfile::NoneBlockedO2Absorbed,
        requires_los: true,
        rf_jam_immune: false,
        base_bandwidth_label: "2-10 Gbps Directional Burst",
        base_df_delta: 1,
        base_cost_usd: 2_600,
        access_class: BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
    },
    EmfMediumSpec {
        id: EmfMediumBand::OpticalFsoLaser,
        band_label: "1550 nm IR",
        wall_penetration: WallPenetrationProfile::NoneOpticalLosOnly,
        requires_los: true,
        rf_jam_immune: true,
        base_bandwidth_label: "10-40 Gbps Narrow Laser",
        base_df_delta: 0,
        base_cost_usd: 3_400,
        access_class: BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
    },
    EmfMediumSpec {
        id: EmfMediumBand::FiberOpticTether,
        band_label: "SMF-28 Fiber",
        wall_penetration: WallPenetrationProfile::PhysicalCableImmune,
        requires_los: false,
        rf_jam_immune: true,
        base_bandwidth_label: "100+ Gbps Zero-Leakage",
        base_df_delta: 0,
        base_cost_usd: 1_100,
        access_class: BlackMarketRestrictionClass::Class1LicensedCivilian,
    },
    EmfMediumSpec {
        id: EmfMediumBand::LeoSatcomBurst,
        band_label: "1.6/28 GHz",
        wall_penetration: WallPenetrationProfile::LowSkyView,
        requires_los: true,
        rf_jam_immune: false,
        base_bandwidth_label: "5-50 Mbps Global Burst",
        base_df_delta: 3,
        base_cost_usd: 4_200,
        access_class: BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
    },
];

impl_static_catalog!(EmfMediumBand => EmfMediumSpec : EMF_MEDIUM_CATALOG);

define_coded_enum! {
    /// Operational communications or EW engagement range band driving TX wattage and mass.
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum CommsRangeBand [count = 5] {
        Personal100m => { code: "PERSONAL_100M", label: "Personal / CQB (<100 m, Low TX)" },
        #[default]
        SquadTactical2km => { code: "SQUAD_2KM", label: "Squad Tactical (2 km Urban / 5 W)" },
        UrbanSector10km => { code: "URBAN_10KM", label: "Urban Sector Manpack (10 km / 20 W)" },
        Regional50km => { code: "REGIONAL_50KM", label: "Regional Relay / Base (50 km / 50 W)" },
        GlobalSatcom => { code: "GLOBAL_SATCOM", label: "Global / Over-the-Horizon Burst" },
    }
}

impl CommsRangeBand {
    #[must_use]
    pub const fn specs(self) -> (f64, f64, f64, i32) {
        // (nominal_range_m, tx_power_w, extra_mass_kg, df_delta)
        match self {
            Self::Personal100m => (100.0, 0.5, 0.0, 0),
            Self::SquadTactical2km => (2_000.0, 5.0, 0.25, 1),
            Self::UrbanSector10km => (10_000.0, 20.0, 1.10, 2),
            Self::Regional50km => (50_000.0, 50.0, 2.80, 4),
            Self::GlobalSatcom => (2_000_000.0, 18.0, 1.40, 2),
        }
    }
}

define_coded_enum! {
    /// Physical antenna / aperture form factor shaping gain, directionality, and DF bleed.
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum AntennaFormFactor [count = 5] {
        InternalChip => { code: "INTERNAL_CHIP", label: "Internal Concealed Chip / Patch (-2 Gain)" },
        #[default]
        TacticalWhip => { code: "TACTICAL_WHIP", label: "Foldable Blade / Omni Tactical Whip" },
        DirectionalYagi => { code: "DIRECTIONAL_YAGI", label: "Handheld Directional Yagi / Cantenna (+2 Gain, -2 DF)" },
        PhasedArrayPanel => { code: "PHASED_ARRAY", label: "AESA Phased-Array Sidelobe-Nulling Panel (+3 Gain, -3 DF)" },
        OpticalTrackingGimbal => { code: "OPTICAL_GIMBAL", label: "Auto-Tracking FSO Laser / Fiber Coupling Head (0 DF)" },
    }
}

define_coded_enum! {
    /// Onboard AI 2.0 cognitive spectrum & adaptive EW co-processor tier.
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum AiSpectrumCoprocessorTier [count = 3] {
        #[default]
        None => { code: "NONE", label: "Conventional DSP Firmware (No AI 2.0)" },
        EdgeSpectrumClassifier => { code: "EDGE_CLASSIFIER", label: "Edge AI Spectrum Classifier (-1 SIGINT, -25% Jammer W)" },
        FullAi2CognitiveEwCore => { code: "AI2_COGNITIVE_EW", label: "AI 2.0 Cognitive Waterfall & Reactive Jam Core (-2 SIGINT, -40% W, -3 DF)" },
    }
}

define_coded_enum! {
    /// 2035 Cryptographic Layer (Option B: RSA/ECC broken by QPU Shor's; secret Class IV AI 2.0+QPU algebraic risk on AES-256).
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum CryptoSuiteTier [count = 5] {
        Cleartext => { code: "CLEARTEXT", label: "Unencrypted Cleartext (Immediate Sniff)" },
        LegacyRsaEccBrokenByQpu => { code: "LEGACY_RSA_ECC", label: "Legacy RSA / ECC (Broken by 2030s QPU Shor)" },
        #[default]
        PqcMlKemAes256 => { code: "PQC_MLKEM_AES256", label: "PQC ML-KEM + AES-256 (Public Standard; Secret Class IV Vulnerability)" },
        PqcHybridChaCha20Arx => { code: "PQC_CHACHA20_ARX", label: "PQC Hybrid + ChaCha20-ARX (Hardened Against S-Box Shortcut)" },
        PhysicalOneTimePad => { code: "ONE_TIME_PAD", label: "Physical Pre-Shared One-Time Pad (Unbreakable)" },
    }
}

/// Complete Comms, Sniffer, ECW/ECCM, AI Spectrum & Crypto builder blueprint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommsEwSystemBlueprint {
    pub name: String,
    pub primary_role: EwHardwareRole,
    pub emf_medium: EmfMediumBand,
    pub range_band: CommsRangeBand,
    pub antenna: AntennaFormFactor,
    pub requested_ew_power: i32,
    pub include_passive_sniffer: bool,
    pub include_df_array: bool,
    pub include_active_jammer: bool,
    pub eccm_hardening: EccmHardeningId,
    pub ai_coprocessor: AiSpectrumCoprocessorTier,
    pub crypto_suite: CryptoSuiteTier,
    pub tempest_shielded: bool,
    pub rf_stealth_baffled: bool,
    pub battery_wh: f64,
    pub workshop: WorkshopFacilityTier,
    pub complexity: ProjectClockComplexity,
    pub build_outcome: BuildOutcomeQuality,
}

/// Complete engineering evaluation for a [`CommsEwSystemBlueprint`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommsEwSystemEval {
    pub base_ew: CustomEwHardwareDesignResult,
    pub effective_range_m: f64,
    pub bandwidth_summary: &'static str,
    pub idle_rx_power_w: f64,
    pub active_tx_power_w: f64,
    pub battery_endurance_rx_min: f64,
    pub battery_endurance_tx_min: f64,
    pub sigint_delta_tool: i32,
    pub eccm_rating: i32,
    pub ecm_power: i32,
    pub rf_df_exposure: i32,
    pub rf_jam_immune: bool,
    pub total_mass_kg: f64,
    pub estimated_cost_usd: i32,
    pub access_class: BlackMarketRestrictionClass,
    pub crypto_posture_note: &'static str,
    pub warnings: Vec<String>,
}

/// Evaluates a full-stack Comms / ECW / ECCW / SIGINT / Crypto system blueprint.
#[must_use]
pub fn evaluate_comms_ew_system_design(bp: &CommsEwSystemBlueprint) -> CommsEwSystemEval {
    let base_ew = evaluate_custom_ew_hardware_design(&CustomEwHardwareBlueprint {
        role: bp.primary_role,
        requested_ew_power: bp.requested_ew_power,
        rf_stealth_baffled: bp.rf_stealth_baffled,
        battery_wh: bp.battery_wh,
        workshop: bp.workshop,
        complexity: bp.complexity,
        build_outcome: bp.build_outcome,
    });
    let emf = bp.emf_medium.spec();
    let eccm = bp.eccm_hardening.spec();
    let (range_m, band_tx_w, band_kg, band_df) = bp.range_band.specs();

    let (ant_kg, ant_df, ant_gain_range_mult, ant_cost) = match bp.antenna {
        AntennaFormFactor::InternalChip => (0.04, 1, 0.55, 120),
        AntennaFormFactor::TacticalWhip => (0.18, 0, 1.0, 240),
        AntennaFormFactor::DirectionalYagi => (0.65, -2, 1.6, 850),
        AntennaFormFactor::PhasedArrayPanel => (1.45, -3, 2.0, 4_800),
        AntennaFormFactor::OpticalTrackingGimbal => (1.10, 0, 1.2, 3_200),
    };

    let (ai_w, ai_kg, ai_sigint_bonus, ai_jam_w_mult, ai_df_shift, ai_cost, ai_access) =
        match bp.ai_coprocessor {
            AiSpectrumCoprocessorTier::None => (
                0.0,
                0.0,
                0,
                1.0,
                0,
                0,
                BlackMarketRestrictionClass::Class1LicensedCivilian,
            ),
            AiSpectrumCoprocessorTier::EdgeSpectrumClassifier => (
                12.0,
                0.25,
                -1,
                0.75,
                -1,
                3_600,
                BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
            ),
            AiSpectrumCoprocessorTier::FullAi2CognitiveEwCore => (
                32.0,
                0.55,
                -2,
                0.60,
                -3,
                14_500,
                BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto,
            ),
        };

    let sniffer_w = if bp.include_passive_sniffer { 8.0 } else { 0.0 };
    let sniffer_kg = if bp.include_passive_sniffer {
        0.30
    } else {
        0.0
    };
    let sniffer_cost = if bp.include_passive_sniffer { 1_600 } else { 0 };
    let df_w = if bp.include_df_array { 6.0 } else { 0.0 };
    let df_kg = if bp.include_df_array { 0.45 } else { 0.0 };
    let df_cost = if bp.include_df_array { 2_200 } else { 0 };

    let jam_active = bp.include_active_jammer
        || matches!(
            bp.primary_role,
            EwHardwareRole::PortableJammerPod
                | EwHardwareRole::DirectionalSpooferRifle
                | EwHardwareRole::HighPowerMicrowaveArray
        );
    let jam_tx_w = if jam_active {
        base_ew.power_draw_w * ai_jam_w_mult
    } else {
        0.0
    };

    let idle_rx_power_w = ((8.0_f64 + sniffer_w + df_w + ai_w) * 10.0).round() / 10.0;
    let active_tx_power_w = ((idle_rx_power_w + band_tx_w + jam_tx_w) * 10.0).round() / 10.0;
    let bat_wh = bp.battery_wh.max(10.0);
    let battery_endurance_rx_min =
        ((bat_wh / idle_rx_power_w.max(1.0)) * 60.0 * 10.0).round() / 10.0;
    let battery_endurance_tx_min =
        ((bat_wh / active_tx_power_w.max(1.0)) * 60.0 * 10.0).round() / 10.0;

    let mut warnings = Vec::new();
    if emf.rf_jam_immune && jam_active {
        warnings.push(
            "Optical / Fiber medium does not radiate omnidirectional RF; Active RF Jammer adds dead weight unless paired with an RF antenna."
                .to_string(),
        );
    }
    if bp.emf_medium == EmfMediumBand::MmWave60GhzLpi && range_m > 1_500.0 {
        warnings.push(
            "60 GHz mmWave suffers oxygen absorption beyond ~800-1200 m regardless of TX power."
                .to_string(),
        );
    }
    if bp.crypto_suite == CryptoSuiteTier::LegacyRsaEccBrokenByQpu {
        warnings.push(
            "Legacy RSA/ECC key exchange is instantaneously broken by 2030s cryogenic QPU Shor's algorithm."
                .to_string(),
        );
    }

    let rf_df_exposure = if emf.rf_jam_immune && !jam_active {
        0
    } else {
        (base_ew.rf_beacon_signature_delta + emf.base_df_delta + band_df + ant_df + ai_df_shift)
            .max(0)
    };
    let sigint_delta_tool = (if bp.include_passive_sniffer { -1 } else { 0 }
        + if bp.include_df_array { -1 } else { 0 }
        + ai_sigint_bonus)
        .clamp(-4, 0);

    let effective_range_m = if bp.emf_medium == EmfMediumBand::MmWave60GhzLpi {
        (range_m * ant_gain_range_mult).min(1_200.0)
    } else if bp.emf_medium == EmfMediumBand::OpticalFsoLaser {
        (range_m * ant_gain_range_mult).min(8_000.0)
    } else {
        (range_m * ant_gain_range_mult).round()
    };

    let (crypto_cost, crypto_posture_note) = match bp.crypto_suite {
        CryptoSuiteTier::Cleartext => (0, "PLAINTEXT: Any passive sniffer captures full payload."),
        CryptoSuiteTier::LegacyRsaEccBrokenByQpu => (
            150,
            "COMPROMISED: Shor's algorithm on QPU breaks handshake in seconds.",
        ),
        CryptoSuiteTier::PqcMlKemAes256 => (
            450,
            "PUBLIC STANDARD: Safe vs. street/QPU Grover, BUT secret Class IV AI 2.0+QPU GF(2^8) shortcut threatens AES-256 on MW clusters.",
        ),
        CryptoSuiteTier::PqcHybridChaCha20Arx => (
            900,
            "HARDENED 2035 GOLD: Lattice KEM + ChaCha20 ARX blocks both Shor's and known algebraic S-box attacks.",
        ),
        CryptoSuiteTier::PhysicalOneTimePad => (
            600,
            "MATHEMATICALLY UNBREAKABLE: Requires pre-shared physical key tape; zero algebraic surface.",
        ),
    };

    let tempest_kg = if bp.tempest_shielded { 0.45 } else { 0.0 };
    let tempest_cost = if bp.tempest_shielded { 1_400 } else { 0 };
    let bat_kg = (bat_wh / 420.0 * 100.0).round() / 100.0;
    let total_mass_kg =
        ((base_ew.mass_kg + band_kg + ant_kg + ai_kg + sniffer_kg + df_kg + tempest_kg + bat_kg)
            * 100.0)
            .round()
            / 100.0;
    let estimated_cost_usd = base_ew.estimated_cost_usd
        + emf.base_cost_usd
        + ant_cost
        + ai_cost
        + sniffer_cost
        + df_cost
        + eccm.cost_usd
        + crypto_cost
        + tempest_cost;

    let access_class = base_ew
        .access_class
        .max_of(emf.access_class)
        .max_of(eccm.access_class)
        .max_of(ai_access);

    CommsEwSystemEval {
        ecm_power: if jam_active || bp.primary_role == EwHardwareRole::OpticalLaserDazzlerEmitter {
            base_ew.effective_ew_power
        } else {
            0
        },
        eccm_rating: eccm.eccm_rating,
        rf_jam_immune: emf.rf_jam_immune || eccm.immune_to_rf_jamming,
        base_ew,
        effective_range_m,
        bandwidth_summary: emf.base_bandwidth_label,
        idle_rx_power_w,
        active_tx_power_w,
        battery_endurance_rx_min,
        battery_endurance_tx_min,
        sigint_delta_tool,
        rf_df_exposure,
        total_mass_kg,
        estimated_cost_usd,
        access_class,
        crypto_posture_note,
        warnings,
    }
}
