//! Unit tests for `satya-engine-tech` (engineering workshops, loadout/carry, EW, drones/AI).

use crate::*;
use satya_engine_combat::*;
use satya_engine_core::*;

#[test]
fn test_engineering_workshop_custom_firearm_melee_armor_and_quirks() {
    use satya_engine_combat::ballistics::{
        AmmoCaliberId, BarrelMountingType, CenterOfGravityProfile, FirearmActionType,
        MuzzleDeviceType, WeaponFeedType,
    };

    assert_eq!(canonical_workshop_facility_catalog().len(), 4);
    assert_eq!(canonical_project_complexity_catalog().len(), 4);
    assert_eq!(PrototypeQuirkId::ALL.len(), 5);
    assert_eq!(BulletConstructionKind::ALL.len(), 6);

    // Masterwork CNC custom .300 BLK suppressed subsonic carbine (matches Ch. 22 Worked Example)
    let cnc_bp = CustomFirearmBlueprint {
        name: "Covert Whisper-300 (.300 BLK Sub)",
        caliber: AmmoCaliberId::Blackout300Subsonic,
        bullet: BulletConstructionKind::MatchOtm,
        handload_quality_q: 0.0,
        action_type: FirearmActionType::DirectImpingement,
        feed_type: WeaponFeedType::DetachableBoxMagazine,
        capacity_rounds: 20,
        barrel_length_cm: 22.9,
        overall_length_cm: 66.0,
        unloaded_weight_kg: 2.2,
        barrel_mounting: BarrelMountingType::FreeFloating,
        muzzle_device: MuzzleDeviceType::SoundSuppressor,
        center_of_gravity: CenterOfGravityProfile::ChamberNeutral,
        requested_tolerance_tau: 0.5,
        requested_barrel_quality_q: 1.0,
        requested_mfg_quality_q: 1,
        fab: WorkshopBuildParams {
            workshop: WorkshopFacilityTier::CommercialCncMachineShop,
            complexity: ProjectClockComplexity::CustomSubassembly,
            build_outcome: BuildOutcomeQuality::MasterworkExtraordinary,
        },
    };
    let cnc_res = build_custom_firearm_design(&cnc_bp, 50.0);
    assert!(!cnc_res.clamped_by_workshop);
    assert!(cnc_res.masterwork_bonus_applied);
    assert_eq!(cnc_res.spec.manufacturing_quality_q, 2);
    assert!(cnc_res.quirks.is_empty());
    assert_eq!(cnc_res.ballistics.accuracy_acc, 4);
    assert_eq!(cnc_res.ballistics.reliability_rel, 1);
    assert_eq!(cnc_res.ballistics.raw_ballistic_impact, 5);
    assert_eq!(cnc_res.ballistics.base_armor_pen, 4);
    assert_eq!(cnc_res.estimated_cost_usd, 3542);
    assert_eq!(
        cnc_res.access_class,
        BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto
    );

    // Same blueprint rushed on an improvised field bench clamps specs and adds quirks
    let mut field_bp = cnc_bp.clone();
    field_bp.workshop = WorkshopFacilityTier::FieldBenchImprovised;
    field_bp.build_outcome = BuildOutcomeQuality::RushedOrBreached;
    let field_res = build_custom_firearm_design(&field_bp, 50.0);
    assert!(field_res.clamped_by_workshop);
    assert!(!field_res.masterwork_bonus_applied);
    assert_eq!(field_res.spec.tolerance_tau, -0.5);
    assert_eq!(field_res.spec.barrel_quality_q, -1.0);
    assert_eq!(field_res.spec.manufacturing_quality_q, -1);
    assert_eq!(field_res.ballistics.accuracy_acc, 1);
    assert_eq!(field_res.ballistics.reliability_rel, 0);
    assert!(
        field_res
            .quirks
            .contains(&PrototypeQuirkId::FinickyAmmoTolerance)
    );
    assert!(
        field_res
            .quirks
            .contains(&PrototypeQuirkId::ThermalDriftBarrel)
    );
    assert!(
        field_res
            .quirks
            .contains(&PrototypeQuirkId::ProprietaryPartsOnly)
    );

    // Overpressure +P & AP handloads verify bullet construction physics
    let ap_9mm = build_custom_ammunition_profile(
        AmmoCaliberId::Parabellum9x19,
        BulletConstructionKind::ArmorPiercingAp,
        0.5,
    );
    assert_eq!(ap_9mm.sectional_density_pen_bonus, 2);
    assert_eq!(ap_9mm.ammo_quality_q, 1.0);

    // Custom Melee Weapon & Shield + Body Armor
    let ti_sword = evaluate_custom_melee_design(
        MeleeChassisClass::SwordOrMachete,
        MeleeMaterialGrade::TitaniumCarbideEdge,
        MeleeErgonomicTuning::SpeedLightened,
        WorkshopFacilityTier::CommercialCncMachineShop,
        BuildOutcomeQuality::MasterworkExtraordinary,
    );
    assert_eq!(ti_sword.base_tc, 6);
    assert_eq!(ti_sword.guard_bonus, 2);
    assert_eq!(ti_sword.durability_rel_mod, 3);
    assert!(ti_sword.weight_kg < 0.70);

    let ceramic_vest = evaluate_custom_armor_design(
        ArmorMaterialArchitecture::BoronCarbideCeramic,
        ArmorCoverageTier::TacticalCarrier,
        WorkshopFacilityTier::CommercialCncMachineShop,
        BuildOutcomeQuality::MasterworkExtraordinary,
    );
    assert_eq!(ceramic_vest.pr_ballistic, 8);
    assert_eq!(ceramic_vest.blunt_trauma_dampening_btd, 7);
    assert_eq!(ceramic_vest.dex_encumbrance_penalty, -1);

    let kitchen_ceramic = evaluate_custom_armor_design(
        ArmorMaterialArchitecture::BoronCarbideCeramic,
        ArmorCoverageTier::TacticalCarrier,
        WorkshopFacilityTier::HomeGarageShop,
        BuildOutcomeQuality::CleanStandard,
    );
    assert_eq!(kitchen_ceramic.pr_ballistic, 7);
    assert!(
        kitchen_ceramic
            .quirks
            .contains(&PrototypeQuirkId::ProprietaryPartsOnly)
    );
}

#[test]
fn test_modular_drones_chassis_trauma_ai_codesign_debt_and_cyber_prosthetics() {
    assert_eq!(canonical_drone_chassis_catalog().len(), 16);
    assert_eq!(canonical_drone_module_catalog().len(), 18);
    assert_eq!(canonical_ai_architecture_catalog().len(), 5);
    assert_eq!(canonical_cyber_augment_catalog().len(), 8);

    // Shrouded FPV Recon Quadrotor (matches Ch. 23 Worked Example)
    let recon_fpv = evaluate_modular_drone_design(
        DroneChassisClass::TacticalQuadrotorFpv,
        &[
            DroneModuleId::ElectroOpticalFlirGimbal,
            DroneModuleId::AcousticNoiseShroud,
            DroneModuleId::MeshRelayTransceiver,
        ],
        0,
        20.0,
    );
    assert!(recon_fpv.airworthy_or_mobile);
    assert!((recon_fpv.payload_mass_kg - 0.95).abs() < 1e-6);
    assert!((recon_fpv.total_mass_kg - 2.75).abs() < 1e-6);
    assert!((recon_fpv.endurance_min - 28.5).abs() < 0.1);
    assert_eq!(recon_fpv.acoustic_hea_mod, 2);
    assert_eq!(recon_fpv.total_cost_usd, 10900);
    assert_eq!(
        recon_fpv.access_class,
        BlackMarketRestrictionClass::Class2LawEnforcementParamilitary
    );

    // Overloaded micro-scout cannot take off
    let overloaded = evaluate_modular_drone_design(
        DroneChassisClass::MicroScoutQuadrotor,
        &[DroneModuleId::ElectroOpticalFlirGimbal],
        0,
        0.0,
    );
    assert!(!overloaded.airworthy_or_mobile);
    assert_eq!(overloaded.effective_top_speed_mps, 0.0);

    // Battery pack perforation triggers thermal runaway; hardened EMP reboots in 8 Ticks
    let battery_hit = evaluate_robot_chassis_damage(RobotChassisDamageInput {
        current_si: 4,
        chassis_pr: 2,
        zone: ChassisHitZone::BatteryPackOrPowerbus,
        attack_pen: 4,
        raw_impact: 6,
        net_successes: 2,
        is_emp_or_arc: true,
        emp_hardened: true,
    });
    assert!(battery_hit.perforated);
    assert!(battery_hit.thermal_battery_fire_triggered);
    assert_eq!(battery_hit.emp_reboot_ticks, 8);
    assert!(!battery_hit.comms_or_autonomy_degraded);

    let unshielded_emp = evaluate_robot_chassis_damage(RobotChassisDamageInput {
        current_si: 4,
        chassis_pr: 2,
        zone: ChassisHitZone::ChassisFrame,
        attack_pen: 1,
        raw_impact: 2,
        net_successes: 0,
        is_emp_or_arc: true,
        emp_hardened: false,
    });
    assert!(!unshielded_emp.perforated);
    assert_eq!(unshielded_emp.emp_reboot_ticks, 40);
    assert!(unshielded_emp.comms_or_autonomy_degraded);

    // AI 2.0 Architecture bridges to SyntheticMetabolicMode
    assert_eq!(
        AiArchitectureParadigm::SplitBrainDualSubstrate2035
            .spec()
            .default_metabolic_mode,
        SyntheticMetabolicMode::QuantumTetheredSprint
    );

    // Human-AI Co-Design sprint (L_AI=4 vs N_human=2 -> overreach_gap=2) + Neuro-Symbolic Audit
    let sprint = evaluate_human_ai_codesign_session(HumanAiCodesignInput {
        paradigm: AiArchitectureParadigm::SparseMoETransformer,
        human_domain_n: 2,
        ai_autonomy_leverage: 4,
        human_control_c: 14,
        internal_mod: 0,
        base_task_delta_ext: 0,
        human_pairs: &[(12, 11), (11, 10)],
        gm_pair: (8, 8),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert_eq!(sprint.overreach_gap, 2);
    assert!(sprint.clock_successes_gained >= 3);
    assert_eq!(sprint.verification_debt_added, 2);

    let audit = evaluate_verification_debt_audit(VerificationDebtAuditInput {
        current_debt: sprint.verification_debt_added,
        paradigm: AiArchitectureParadigm::NeuroSymbolicVerifier,
        auditor_control_c: 15,
        internal_mod: 0,
        auditor_pairs: &[(14, 13), (12, 11), (11, 10)],
        gm_pair: (7, 7),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert_eq!(audit.debt_scrubbed, 2);
    assert_eq!(audit.remaining_debt, 0);
    assert!(audit.audit_clean_certified);

    // Clinical Cyber-Prosthetics Loadout (3 compliant hardened systems vs 4 uncompliant)
    let clinical_3 = evaluate_cyber_augmentation_loadout(
        &[
            CyberAugmentId::MyomerCyberArm,
            CyberAugmentId::CorticalOodaCoProcessor,
            CyberAugmentId::CochlearCommsAndAcousticFilter,
        ],
        1,
        true,
        true,
    );
    assert_eq!(clinical_3.triad_cap_bonuses, Triad::new(0, 0, 2));
    assert_eq!(clinical_3.d_cog_bonus, 2);
    assert_eq!(clinical_3.ooda_bonus, 2);
    assert_eq!(clinical_3.hea_bonus, 2);
    assert!(clinical_3.immune_to_tinnitus);
    assert_eq!(clinical_3.total_install_cost_usd, 130_000);
    assert_eq!(clinical_3.monthly_maintenance_usd, 1040);
    assert_eq!(clinical_3.rejection_delta_int, 1);
    assert_eq!(clinical_3.psyche_proprioceptive_friction_delta_ext, 0);
    assert_eq!(clinical_3.emp_reboot_ticks, 4);
    assert_eq!(clinical_3.to_condition_impact().delta_int, 1);

    let uncompliant_4 = evaluate_cyber_augmentation_loadout(
        &[
            CyberAugmentId::MyomerCyberArm,
            CyberAugmentId::CarbonMyomerCyberLegs,
            CyberAugmentId::CorticalOodaCoProcessor,
            CyberAugmentId::SubdermalAramidMeshWeave,
        ],
        -1,
        false,
        false,
    );
    assert_eq!(uncompliant_4.rejection_delta_int, 5);
    assert_eq!(uncompliant_4.psyche_proprioceptive_friction_delta_ext, 2);
    assert_eq!(uncompliant_4.emp_vulnerable_count, 4);
    assert_eq!(uncompliant_4.emp_reboot_ticks, 20);
}

#[test]
fn test_electronic_warfare_surveillance_ecm_eccm_triangulation_and_ew_designer() {
    assert_eq!(canonical_surveillance_node_catalog().len(), 7);
    assert_eq!(NetworkIntrusionPhase::ALL.len(), 4);
    assert_eq!(canonical_ecm_method_catalog().len(), 9);
    assert_eq!(canonical_eccm_hardening_catalog().len(), 6);
    assert_eq!(EwHardwareRole::ALL.len(), 8);

    // Hard Air-Gap enforcement: remote exploit blocked, physical tap succeeds
    let airgap_blocked = evaluate_network_or_sensor_intrusion(NetworkIntrusionInput {
        node: SurveillanceNodeKind::AirGappedScadaEnclave,
        phase: NetworkIntrusionPhase::CredentialOrExploitEntry,
        is_physically_tapped: false,
        operator_control_c: 14,
        internal_mod: 0,
        tool_mod: -2,
        operator_pairs: &[(15, 14), (13, 12), (12, 12)],
        gm_pair: (6, 6),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert!(airgap_blocked.access_blocked_by_air_gap);
    assert!(!airgap_blocked.access_gained);

    let tapped_ok = evaluate_network_or_sensor_intrusion(NetworkIntrusionInput {
        node: SurveillanceNodeKind::AirGappedScadaEnclave,
        phase: NetworkIntrusionPhase::LateralMovementAndEscalation,
        is_physically_tapped: true,
        operator_control_c: 16,
        internal_mod: 0,
        tool_mod: -4,
        operator_pairs: &[(16, 15), (15, 14), (14, 14), (13, 12)],
        gm_pair: (6, 6),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert!(!tapped_ok.access_blocked_by_air_gap);
    assert!(tapped_ok.access_gained);
    assert!(tapped_ok.silent_persistence);
    assert_eq!(tapped_ok.ids_trace_added, 0);

    // Ch. 24 Worked Example 1: DirectionalTightBeamJammer vs FHSS at 90m for 3.0 min
    let fhss_jam = evaluate_ecm_vs_eccm_contest(EwContestInput {
        ecm: EcmMethodId::DirectionalTightBeamJammer,
        eccm: EccmHardeningId::FhssFrequencyHoppingSpread,
        distance_m: 90.0,
        active_duration_min: 3.0,
        operator_control_c: 14,
        internal_mod: 0,
        operator_pairs: &[(14, 13), (12, 12), (11, 10)],
        gm_pair: (7, 7),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert!(!fhss_jam.blocked_by_optical_or_fiber_immunity);
    assert_eq!(fhss_jam.net_ew_advantage, 2);
    assert!(fhss_jam.jam_or_spoof_succeeded);
    assert!(fhss_jam.target_uplink_severed);
    assert_eq!(
        fhss_jam.forced_metabolic_mode,
        Some(SyntheticMetabolicMode::SeveredFaradayReflex)
    );
    assert_eq!(fhss_jam.triangulation_signature_r_df, 5);
    assert!(!fhss_jam.triangulation_lock_triggered);

    // Ch. 24 Worked Example 2a: Broadband barrage vs AI Adaptive Radio locks DF emitter
    let broadband_locked = evaluate_ecm_vs_eccm_contest(EwContestInput {
        ecm: EcmMethodId::BroadbandRfBarrageJammer,
        eccm: EccmHardeningId::AiAdaptiveCognitiveRadio2035,
        distance_m: 110.0,
        active_duration_min: 4.0,
        operator_control_c: 13,
        internal_mod: 0,
        operator_pairs: &[(11, 10), (10, 9)],
        gm_pair: (10, 10),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert_eq!(broadband_locked.triangulation_signature_r_df, 13);
    assert!(broadband_locked.triangulation_lock_triggered);

    // Ch. 24 Worked Example 2b: Optical / Fiber tether is immune to active RF jamming
    let fiber_immune = evaluate_ecm_vs_eccm_contest(EwContestInput {
        ecm: EcmMethodId::BroadbandRfBarrageJammer,
        eccm: EccmHardeningId::OpticalLaserOrFiberTether,
        distance_m: 40.0,
        active_duration_min: 2.0,
        operator_control_c: 16,
        internal_mod: 0,
        operator_pairs: &[(18, 17), (16, 15)],
        gm_pair: (5, 5),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert!(fiber_immune.blocked_by_optical_or_fiber_immunity);
    assert!(!fiber_immune.jam_or_spoof_succeeded);
    assert!(!fiber_immune.target_uplink_severed);
    assert_eq!(fiber_immune.forced_metabolic_mode, None);

    // HPM bypasses fiber-optic RF link immunity; Optical dazzler attacks vision with 0 R_DF
    let hpm_vs_fiber = evaluate_ecm_vs_eccm_contest(EwContestInput {
        ecm: EcmMethodId::HighPowerMicrowaveHpmBurst,
        eccm: EccmHardeningId::OpticalLaserOrFiberTether,
        distance_m: 40.0,
        active_duration_min: 1.0,
        operator_control_c: 15,
        internal_mod: 0,
        operator_pairs: &[(16, 15), (15, 14)],
        gm_pair: (5, 5),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert!(!hpm_vs_fiber.blocked_by_optical_or_fiber_immunity);
    assert!(hpm_vs_fiber.jam_or_spoof_succeeded);
    assert!(hpm_vs_fiber.target_uplink_severed);

    let dazzler_vs_fiber = evaluate_ecm_vs_eccm_contest(EwContestInput {
        ecm: EcmMethodId::OpticalLaserSeekerDazzler,
        eccm: EccmHardeningId::FaradayHpmHardenedChassis,
        distance_m: 120.0,
        active_duration_min: 1.0,
        operator_control_c: 15,
        internal_mod: 0,
        operator_pairs: &[(16, 15), (15, 14)],
        gm_pair: (5, 5),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert!(!dazzler_vs_fiber.blocked_by_optical_or_fiber_immunity);
    assert_eq!(dazzler_vs_fiber.triangulation_signature_r_df, 0);

    // Ch. 24 Worked Example 3: Custom Baffled PortableJammerPod (CNC Masterwork vs FieldBench Rushed)
    let cnc_pod = evaluate_custom_ew_hardware_design(&CustomEwHardwareBlueprint {
        role: EwHardwareRole::PortableJammerPod,
        requested_ew_power: 4,
        rf_stealth_baffled: true,
        battery_wh: 120.0,
        fab: WorkshopBuildParams {
            workshop: WorkshopFacilityTier::CommercialCncMachineShop,
            complexity: ProjectClockComplexity::CustomSubassembly,
            build_outcome: BuildOutcomeQuality::MasterworkExtraordinary,
        },
    });
    assert!(!cnc_pod.clamped_by_workshop);
    assert!(cnc_pod.masterwork_bonus_applied);
    assert_eq!(cnc_pod.effective_ew_power, 5);
    assert_eq!(cnc_pod.rf_beacon_signature_delta, 4);
    assert!((cnc_pod.power_draw_w - 58.0).abs() < 1e-6);
    assert!((cnc_pod.battery_endurance_min - 124.1).abs() < 0.1);
    assert!((cnc_pod.mass_kg - 3.55).abs() < 1e-6);
    assert_eq!(cnc_pod.estimated_cost_usd, 6497);
    assert_eq!(
        cnc_pod.access_class,
        BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto
    );

    let field_pod = evaluate_custom_ew_hardware_design(&CustomEwHardwareBlueprint {
        role: EwHardwareRole::PortableJammerPod,
        requested_ew_power: 5,
        rf_stealth_baffled: false,
        battery_wh: 90.0,
        fab: WorkshopBuildParams {
            workshop: WorkshopFacilityTier::FieldBenchImprovised,
            complexity: ProjectClockComplexity::FieldModification,
            build_outcome: BuildOutcomeQuality::RushedOrBreached,
        },
    });
    assert!(field_pod.clamped_by_workshop);
    assert_eq!(field_pod.effective_ew_power, 2);
    assert_eq!(field_pod.rf_beacon_signature_delta, 8);
    assert!(
        field_pod
            .quirks
            .contains(&PrototypeQuirkId::HairTriggerOrLoudAction)
    );
    assert!(
        field_pod
            .quirks
            .contains(&PrototypeQuirkId::ProprietaryPartsOnly)
    );
}

#[test]
fn test_loadout_carry_holsters_packs_2035_firearms_and_expanded_gear() {
    // 1. 2035 Firearms & Categories across all 57 presets (including 30 sidearms)
    assert_eq!(CANONICAL_FIREARM_PRESETS.len(), 57);
    let sidearm_count = CANONICAL_FIREARM_PRESETS
        .iter()
        .filter(|(_, spec)| {
            matches!(
                spec.category(),
                FirearmCategory::PocketBackupPistol
                    | FirearmCategory::ServiceTacticalPistol
                    | FirearmCategory::Revolver
            )
        })
        .count();
    assert_eq!(sidearm_count, 30);

    let g19 = lookup_firearm_preset("glock19_gen5_9mm").expect("Glock 19 exists");
    assert_eq!(g19.category(), FirearmCategory::ServiceTacticalPistol);
    assert!(!firearm_preset_is_2035("glock19_gen5_9mm"));

    let g22 = lookup_firearm_preset("glock22_gen5_40sw").expect("Glock 22 .40 S&W exists");
    assert_eq!(g22.ammo.caliber_id, AmmoCaliberId::Sw40);
    assert_eq!(g22.category(), FirearmCategory::ServiceTacticalPistol);

    let talon_40 =
        lookup_firearm_preset("talon_c40_compact_carry").expect("Talon C40 backup exists");
    assert_eq!(talon_40.category(), FirearmCategory::PocketBackupPistol);
    assert!(firearm_preset_is_2035("talon_c40_compact_carry"));

    let valkyrie_10 =
        lookup_firearm_preset("valkyrie_k10_rail_pistol").expect("Valkyrie K10 exists");
    assert_eq!(valkyrie_10.ammo.caliber_id, AmmoCaliberId::Auto10mm);
    assert!(firearm_preset_is_2035("valkyrie_k10_rail_pistol"));

    let fiveseven = lookup_firearm_preset("fn_fiveseven_mk3_57").expect("Five-seveN Mk3 exists");
    assert_eq!(fiveseven.ammo.caliber_id, AmmoCaliberId::Fn57x28);

    let stiletto = lookup_firearm_preset("stiletto_f48_dart_pistol").expect("Stiletto F48 exists");
    assert_eq!(stiletto.category(), FirearmCategory::ServiceTacticalPistol);
    assert!(firearm_preset_is_2035("stiletto_f48_dart_pistol"));
    let ngsw = lookup_firearm_preset("voss_m32_ngsw_68ct").expect("6.8mm CT carbine exists");
    assert_eq!(ngsw.category(), FirearmCategory::AssaultCarbineRifle);
    assert!(firearm_preset_is_2035("voss_m32_ngsw_68ct"));
    let ngsw_eval = evaluate_granular_firearm_ballistics(ngsw, 150.0);
    assert!(ngsw_eval.base_armor_pen >= 6);
    assert!(ngsw_eval.base_recoil_r <= 5);

    let nemesis =
        lookup_firearm_preset("nemesis_etc_86_precision").expect("8.6mm ETC precision exists");
    assert_eq!(nemesis.category(), FirearmCategory::PrecisionSniper);
    let nemesis_eval = evaluate_granular_firearm_ballistics(nemesis, 400.0);
    assert!(nemesis_eval.base_armor_pen >= 10);

    let kestrel_pocket =
        lookup_firearm_preset("kestrel_c65_caseless_micro").expect("6.5mm caseless micro exists");
    assert_eq!(
        kestrel_pocket.category(),
        FirearmCategory::PocketBackupPistol
    );
    let spectre_pdw =
        lookup_firearm_preset("spectre_f48_flechette_pdw").expect("4.8mm flechette pdw exists");
    assert_eq!(spectre_pdw.category(), FirearmCategory::PdwSmg);

    // 2. Holster speed vs concealment tradeoffs
    let thigh = evaluate_item_carry_access(
        CarrySlotKind::HolsterDropLegThigh,
        Some(LoadBearingRigId::DropLegThighHolsterRig),
        19.0,
        0.98,
    );
    assert_eq!(thigh.access_ticks, 3);
    assert!(thigh.is_overt_impossible_to_conceal);

    let iwb = evaluate_item_carry_access(
        CarrySlotKind::HolsterIwbAppendix,
        Some(LoadBearingRigId::ConcealedIwbKydexHolster),
        19.0,
        0.98,
    );
    assert_eq!(iwb.access_ticks, 5);
    assert!(!iwb.is_overt_impossible_to_conceal);
    assert!(iwb.spot_delta_ext >= 4);

    let ankle = evaluate_item_carry_access(CarrySlotKind::HolsterAnkleCuff, None, 15.5, 0.68);
    assert_eq!(ankle.access_ticks, 12);
    assert!(!ankle.is_overt_impossible_to_conceal);
    assert!(ankle.spot_delta_ext >= 6);

    // 3. Backpack compartment timing differences across pack types
    let sling_main = evaluate_item_carry_access(
        CarrySlotKind::PackMainCompartment,
        Some(LoadBearingRigId::SlingCrossbodyPack12L),
        20.0,
        1.0,
    );
    let clamshell_main = evaluate_item_carry_access(
        CarrySlotKind::PackMainCompartment,
        Some(LoadBearingRigId::ClamshellAssaultPack28L),
        20.0,
        1.0,
    );
    let ruck_main = evaluate_item_carry_access(
        CarrySlotKind::PackMainCompartment,
        Some(LoadBearingRigId::TopLoadingRucksack55L),
        20.0,
        1.0,
    );
    let ruck_deep = evaluate_item_carry_access(
        CarrySlotKind::PackDeepBuried,
        Some(LoadBearingRigId::TopLoadingRucksack55L),
        20.0,
        1.0,
    );
    assert!(sling_main.access_ticks < clamshell_main.access_ticks);
    assert!(clamshell_main.access_ticks < ruck_main.access_ticks);
    assert!(ruck_main.access_ticks < ruck_deep.access_ticks);
    assert_eq!(ruck_deep.access_ticks, 44);

    // 4. Multi-container summary, overload check, and quick-release pack-drop relief
    let rigs = [
        LoadBearingRigId::DropLegThighHolsterRig,
        LoadBearingRigId::TopLoadingRucksack55L,
    ];
    let items = [
        LoadoutItemInput {
            unit_mass_kg: 0.98,
            quantity: 1,
            length_cm: 18.8,
            slot: CarrySlotKind::HolsterDropLegThigh,
            container: Some(LoadBearingRigId::DropLegThighHolsterRig),
            counts_as_worn_armor: false,
        },
        LoadoutItemInput {
            unit_mass_kg: 18.0,
            quantity: 1,
            length_cm: 40.0,
            slot: CarrySlotKind::PackMainCompartment,
            container: Some(LoadBearingRigId::TopLoadingRucksack55L),
            counts_as_worn_armor: false,
        },
    ];
    let summary = evaluate_loadout_summary(70.0, 10, &rigs, &items, 0.0);
    assert!(summary.has_pack_to_drop);
    assert!(summary.encumbrance.tier.tier_number() >= 2);
    assert_eq!(summary.post_pack_drop_encumbrance.tier.tier_number(), 0);
    assert_eq!(summary.containers.len(), 2);
    assert!((summary.containers[1].contents_mass_kg - 18.0).abs() < 1e-6);

    // 5. All 4 drone control link modes, smart tech, mundane EDC & bridged catalogs
    assert_eq!(
        lookup_field_gear_carry_defaults("drone_ctrl_fbw_fiber_spool").2,
        Some(DroneControlLinkMode::FlyByWireFiberTether)
    );
    assert_eq!(
        lookup_field_gear_carry_defaults("drone_ctrl_rf_fpv_console").2,
        Some(DroneControlLinkMode::RfEncryptedFhss)
    );
    assert_eq!(
        lookup_field_gear_carry_defaults("drone_ctrl_p2p_optical_tracker").2,
        Some(DroneControlLinkMode::PointToPointLaserOrDirectional)
    );
    assert_eq!(
        lookup_field_gear_carry_defaults("drone_ctrl_autonomous_tablet").2,
        Some(DroneControlLinkMode::AutonomousOnboardAi)
    );
    assert!(lookup_field_gear_preset("edc_pen_tactical_allweather").is_some());
    assert!(lookup_field_gear_preset("edc_notebook_waterproof").is_some());
    assert!(lookup_field_gear_preset("edc_lighter_plasma_arc").is_some());
    assert!(lookup_field_gear_preset("edc_carabiner_locking_set").is_some());
    assert!(lookup_field_gear_preset("ordnance:M84_FLASHBANG").is_some());
    assert!(lookup_field_gear_preset("optic:OPTIC_MICRO_RDS").is_some());
    assert!(lookup_field_gear_preset("nonfirearm:TASER_CEW").is_some());
}

#[test]
fn test_equipment_builder_weapons_drones_ew_and_portable_computing() {
    // 1. Weapons: platform size defaults, accessory mounts & warnings, and anti-tank launchers
    let sidearm_defaults = WeaponPlatformSize::ServiceSidearm.defaults();
    assert!(!sidearm_defaults.allows_underbarrel_ordnance);
    let sidearm_invalid = evaluate_weapon_with_accessories(
        &CustomFirearmBlueprint {
            name: "Sidearm Test",
            caliber: sidearm_defaults.default_caliber,
            bullet: BulletConstructionKind::HollowPointJhp,
            handload_quality_q: 0.0,
            action_type: sidearm_defaults.default_action,
            feed_type: sidearm_defaults.default_feed,
            capacity_rounds: sidearm_defaults.default_capacity,
            barrel_length_cm: sidearm_defaults.barrel_length_cm,
            overall_length_cm: sidearm_defaults.overall_length_cm,
            unloaded_weight_kg: sidearm_defaults.unloaded_weight_kg,
            barrel_mounting: sidearm_defaults.barrel_mounting,
            muzzle_device: MuzzleDeviceType::BareCrown,
            center_of_gravity: sidearm_defaults.center_of_gravity,
            requested_tolerance_tau: 0.0,
            requested_barrel_quality_q: 0.5,
            requested_mfg_quality_q: 0,
            fab: WorkshopBuildParams {
                workshop: WorkshopFacilityTier::CommercialCncMachineShop,
                complexity: ProjectClockComplexity::CustomSubassembly,
                build_outcome: BuildOutcomeQuality::CleanStandard,
            },
        },
        WeaponPlatformSize::ServiceSidearm,
        &[
            WeaponAccessoryId::MicroRedDotReflex,
            WeaponAccessoryId::Underbarrel40mmLauncher,
        ],
        25.0,
    );
    assert!(!sidearm_invalid.mount_warnings.is_empty());
    assert_eq!(sidearm_invalid.combined_aim_delta_tool, -2);

    // Pistol + RMR Red Dot + Under-Rail Laser fits cleanly (1 Top + 1 Side); 2nd side-rail accessory warns
    let sidearm_bp = CustomFirearmBlueprint {
        name: "Sidearm + Laser",
        caliber: sidearm_defaults.default_caliber,
        bullet: BulletConstructionKind::HollowPointJhp,
        handload_quality_q: 0.0,
        action_type: sidearm_defaults.default_action,
        feed_type: sidearm_defaults.default_feed,
        capacity_rounds: sidearm_defaults.default_capacity,
        barrel_length_cm: sidearm_defaults.barrel_length_cm,
        overall_length_cm: sidearm_defaults.overall_length_cm,
        unloaded_weight_kg: sidearm_defaults.unloaded_weight_kg,
        barrel_mounting: sidearm_defaults.barrel_mounting,
        muzzle_device: MuzzleDeviceType::BareCrown,
        center_of_gravity: sidearm_defaults.center_of_gravity,
        requested_tolerance_tau: 0.0,
        requested_barrel_quality_q: 0.5,
        requested_mfg_quality_q: 0,
        fab: WorkshopBuildParams {
            workshop: WorkshopFacilityTier::CommercialCncMachineShop,
            complexity: ProjectClockComplexity::CustomSubassembly,
            build_outcome: BuildOutcomeQuality::CleanStandard,
        },
    };
    let sidearm_laser_ok = evaluate_weapon_with_rail_accessories(
        &sidearm_bp,
        WeaponPlatformSize::ServiceSidearm,
        WeaponRailSystemKind::PistolOpticCutAndUnderRail,
        &[
            WeaponAccessoryId::MicroRedDotReflex,
            WeaponAccessoryId::VisibleLaserPointer,
        ],
        25.0,
    );
    assert!(sidearm_laser_ok.mount_warnings.is_empty());
    assert_eq!(sidearm_laser_ok.rail_slots_used, [1, 0, 1, 0, 0]);

    let sidearm_overpacked = evaluate_weapon_with_rail_accessories(
        &sidearm_bp,
        WeaponPlatformSize::ServiceSidearm,
        WeaponRailSystemKind::PistolOpticCutAndUnderRail,
        &[
            WeaponAccessoryId::MicroRedDotReflex,
            WeaponAccessoryId::VisibleLaserPointer,
            WeaponAccessoryId::WeaponLightWhiteIr,
        ],
        25.0,
    );
    assert!(!sidearm_overpacked.mount_warnings.is_empty());

    let carbine_defaults = WeaponPlatformSize::Carbine.defaults();
    let carbine_bp = CustomFirearmBlueprint {
        name: "Carbine Kitted",
        caliber: carbine_defaults.default_caliber,
        bullet: BulletConstructionKind::ArmorPiercingAp,
        handload_quality_q: 0.5,
        action_type: carbine_defaults.default_action,
        feed_type: carbine_defaults.default_feed,
        capacity_rounds: carbine_defaults.default_capacity,
        barrel_length_cm: carbine_defaults.barrel_length_cm,
        overall_length_cm: carbine_defaults.overall_length_cm,
        unloaded_weight_kg: carbine_defaults.unloaded_weight_kg,
        barrel_mounting: carbine_defaults.barrel_mounting,
        muzzle_device: MuzzleDeviceType::SoundSuppressor,
        center_of_gravity: carbine_defaults.center_of_gravity,
        requested_tolerance_tau: 0.5,
        requested_barrel_quality_q: 1.0,
        requested_mfg_quality_q: 1,
        fab: WorkshopBuildParams {
            workshop: WorkshopFacilityTier::CommercialCncMachineShop,
            complexity: ProjectClockComplexity::CustomSubassembly,
            build_outcome: BuildOutcomeQuality::CleanStandard,
        },
    };
    let carbine_kitted = evaluate_weapon_with_accessories(
        &carbine_bp,
        WeaponPlatformSize::Carbine,
        &[
            WeaponAccessoryId::Lpvo1To8VariableOptic,
            WeaponAccessoryId::ClipOnThermalFlirWeaponSight,
            WeaponAccessoryId::FoldingCollapsibleStock,
        ],
        150.0,
    );
    assert!(carbine_kitted.mount_warnings.is_empty());
    assert!(carbine_kitted.grants_thermal_flir);
    assert!(carbine_kitted.folded_oal_cm < carbine_kitted.extended_oal_cm);

    // M-LOK Carbine + SMASH Smart C-UAS Optic + Laser + Light + Foregrip + Folding Stock fits with 0 warnings
    let cuas_carbine = evaluate_weapon_with_rail_accessories(
        &carbine_bp,
        WeaponPlatformSize::Carbine,
        WeaponRailSystemKind::MLokHandguardTopPicatinny,
        &[
            WeaponAccessoryId::SmartCounterUasOpticSmash2035,
            WeaponAccessoryId::VisibleLaserPointer,
            WeaponAccessoryId::WeaponLightWhiteIr,
            WeaponAccessoryId::VerticalOrAngledForegrip,
            WeaponAccessoryId::FoldingCollapsibleStock,
        ],
        150.0,
    );
    assert!(cuas_carbine.mount_warnings.is_empty());
    assert!(cuas_carbine.has_smart_cuas_optic);
    assert_eq!(cuas_carbine.rail_slots_used, [1, 0, 2, 1, 1]);

    // New Tilt-Rotor, C-UAS Interceptor, Mini-Turret RWS & Maritime USV builds
    let backpack_tilt = evaluate_modular_drone_design(
        DroneChassisClass::InfantryBackpackTiltRotor,
        &[
            DroneModuleId::MeshRelayTransceiver,
            DroneModuleId::PassiveAcousticDroneArray,
        ],
        0,
        15.0,
    );
    assert!(backpack_tilt.airworthy_or_mobile);
    assert_eq!(
        backpack_tilt.chassis.spec().locomotion,
        DroneLocomotionKind::AerialTiltRotorVtol
    );

    let sprint_interceptor = evaluate_modular_drone_design(
        DroneChassisClass::CounterUasSprintInterceptor,
        &[DroneModuleId::CounterUasCaptureNetPod],
        0,
        20.0,
    );
    assert!(sprint_interceptor.airworthy_or_mobile);
    assert!(sprint_interceptor.effective_top_speed_mps > 45.0);

    let mini_turret = evaluate_modular_drone_design(
        DroneChassisClass::CounterUasMiniTurretRws,
        &[
            DroneModuleId::LightweightWeaponMount,
            DroneModuleId::OpticalLaserDazzlerPod,
            DroneModuleId::PassiveAcousticDroneArray,
        ],
        1,
        40.0,
    );
    assert!(mini_turret.airworthy_or_mobile);

    let usv = evaluate_modular_drone_design(
        DroneChassisClass::MaritimeStrikeOrReconUsv,
        &[
            DroneModuleId::SatcomBurstRelay,
            DroneModuleId::CounterUasMicroMissilePod,
        ],
        1,
        30.0,
    );
    assert!(usv.airworthy_or_mobile);
    assert_eq!(
        usv.chassis.spec().locomotion,
        DroneLocomotionKind::MaritimeSurfaceUsv
    );

    let atgm = evaluate_anti_tank_weapon_design(&AntiTankWeaponBlueprint {
        name: "Top-Attack Guided ATGM".to_string(),
        launcher: AntiTankLauncherClass::SoftLaunchTopAttackAtgm,
        warhead: AntiTankWarheadKind::TandemHeatEraDefeat,
        guidance: AntiTankGuidanceKind::ImagingIrFireAndForget,
        fab: WorkshopBuildParams {
            workshop: WorkshopFacilityTier::AerospaceCleanroomLab,
            complexity: ProjectClockComplexity::FullCustomPrototype,
            build_outcome: BuildOutcomeQuality::CleanStandard,
        },
    });
    assert!(atgm.confined_space_safe);
    assert_eq!(atgm.armor_pen_pr, 28);
    assert_eq!(
        atgm.access_class,
        BlackMarketRestrictionClass::Class4StrategicStateSecret
    );

    // 2. Drones: MIT EHD acoustic stealth vs Penn CoilLCE precision & thermal load, plus ICE fixed-wing
    let mit_scout_dog = evaluate_custom_drone_design(&CustomDroneBlueprint {
        name: "MIT EHD Quiet Scout Dog".to_string(),
        chassis: DroneChassisClass::LightScoutQuadruped,
        optics: DroneOpticsKind::UncooledLwirThermal,
        control_link: DroneControlLinkMode::AutonomousOnboardAi,
        rf_eccm_tier: EccmHardeningId::UnshieldedCommercialLink,
        fiber_spool_km: 0.0,
        onboard_ai: Some(AiArchitectureParadigm::EdgeDistilledSlm),
        powerplant: DronePowerplantKind::SolidStateLiMetal2035,
        cooling: DroneCoolingSystemKind::PassiveHeatsinkAirflow,
        actuator: DroneActuatorKind::MitEhdElectrofluidicMuscles,
        modules: vec![
            DroneModuleId::PassiveRfSnifferPod,
            DroneModuleId::AirGapPhysicalTapProbe,
        ],
        extra_armor_pr: 0,
        emp_hardened: true,
        fab: WorkshopBuildParams {
            workshop: WorkshopFacilityTier::CommercialCncMachineShop,
            complexity: ProjectClockComplexity::CustomSubassembly,
            build_outcome: BuildOutcomeQuality::CleanStandard,
        },
    });
    assert!(mit_scout_dog.airworthy_or_mobile);
    assert_eq!(mit_scout_dog.acoustic_hea_mod, 4);
    assert_eq!(mit_scout_dog.rf_beacon_r_df, 0);
    assert!(mit_scout_dog.immune_to_rf_jamming);
    assert!(!mit_scout_dog.thermal_throttling);

    let penn_eod_hot = evaluate_custom_drone_design(&CustomDroneBlueprint {
        name: "Penn CoilLCE EOD Dog".to_string(),
        chassis: DroneChassisClass::LightScoutQuadruped,
        optics: DroneOpticsKind::DualEoCooledThermalLrf,
        control_link: DroneControlLinkMode::FlyByWireFiberTether,
        rf_eccm_tier: EccmHardeningId::OpticalLaserOrFiberTether,
        fiber_spool_km: 2.0,
        onboard_ai: None,
        powerplant: DronePowerplantKind::LiPoStandard,
        cooling: DroneCoolingSystemKind::LiquidMicroChannelLoop,
        actuator: DroneActuatorKind::PennCoilLcePrecisionMuscles,
        modules: vec![],
        extra_armor_pr: 0,
        emp_hardened: true,
        fab: WorkshopBuildParams {
            workshop: WorkshopFacilityTier::CommercialCncMachineShop,
            complexity: ProjectClockComplexity::CustomSubassembly,
            build_outcome: BuildOutcomeQuality::CleanStandard,
        },
    });
    assert_eq!(penn_eod_hot.manipulation_delta_tool, -2);
    assert!(!penn_eod_hot.thermal_throttling);

    let ice_fixed = evaluate_custom_drone_design(&CustomDroneBlueprint {
        name: "Long-Endurance ICE Fixed-Wing".to_string(),
        chassis: DroneChassisClass::FixedWingReconUav,
        optics: DroneOpticsKind::DualEoCooledThermalLrf,
        control_link: DroneControlLinkMode::RfEncryptedFhss,
        rf_eccm_tier: EccmHardeningId::AiAdaptiveCognitiveRadio2035,
        fiber_spool_km: 0.0,
        onboard_ai: None,
        powerplant: DronePowerplantKind::MicroIceTwoStrokeGas,
        cooling: DroneCoolingSystemKind::ForcedAirDuctedBlower,
        actuator: DroneActuatorKind::StandardAerialPropulsion,
        modules: vec![DroneModuleId::SatcomBurstRelay],
        extra_armor_pr: 0,
        emp_hardened: false,
        fab: WorkshopBuildParams {
            workshop: WorkshopFacilityTier::CommercialCncMachineShop,
            complexity: ProjectClockComplexity::CustomSubassembly,
            build_outcome: BuildOutcomeQuality::CleanStandard,
        },
    });
    assert!(ice_fixed.endurance_min > 400.0);
    assert!(ice_fixed.lwir_thermal_signature_mod >= 5);
    assert!(ice_fixed.rf_beacon_r_df >= 5);

    // 3. Comms & EW: AI Cognitive Spectrum EW + Option B AES-256 secret note
    let ai_ew_rig = evaluate_comms_ew_system_design(&CommsEwSystemBlueprint {
        name: "AI Cognitive Manpack EW".to_string(),
        primary_role: EwHardwareRole::PortableJammerPod,
        emf_medium: EmfMediumBand::ShfMeshManet,
        range_band: CommsRangeBand::UrbanSector10km,
        antenna: AntennaFormFactor::DirectionalYagi,
        requested_ew_power: 5,
        include_passive_sniffer: true,
        include_df_array: true,
        include_active_jammer: true,
        eccm_hardening: EccmHardeningId::AiAdaptiveCognitiveRadio2035,
        ai_coprocessor: AiSpectrumCoprocessorTier::FullAi2CognitiveEwCore,
        crypto_suite: CryptoSuiteTier::PqcMlKemAes256,
        tempest_shielded: true,
        rf_stealth_baffled: true,
        battery_wh: 220.0,
        fab: WorkshopBuildParams {
            workshop: WorkshopFacilityTier::CommercialCncMachineShop,
            complexity: ProjectClockComplexity::FullCustomPrototype,
            build_outcome: BuildOutcomeQuality::CleanStandard,
        },
    });
    assert_eq!(ai_ew_rig.sigint_delta_tool, -4);
    assert!(ai_ew_rig.crypto_posture_note.contains("secret Class IV"));
    assert!(ai_ew_rig.battery_endurance_rx_min > ai_ew_rig.battery_endurance_tx_min);

    // 4. Portable Computing & Air-Gap Hacking
    let deck = evaluate_portable_compute_design(&PortableComputeBlueprint {
        name: "Air-Gap Cyber-Deck".to_string(),
        form_factor: PortableComputeFormFactor::FieldCyberDeckLaptop,
        accelerator: ComputeAcceleratorTier::DualNpuFpgaSuite,
        storage: StorageCapacityTier::Storage64Tb,
        aux_battery_wh: 120.0,
        interfaces: vec![
            PhysicalHackingInterfaceId::ScadaSerialRs485Modbus,
            PhysicalHackingInterfaceId::InlineEthernetPoeTapImplant,
            PhysicalHackingInterfaceId::TempestEmPowerSideChannelProbe,
        ],
        hardware_killswitches: true,
        crypto_zeroize_deadman: true,
        emp_faraday_chassis: true,
        fab: WorkshopBuildParams {
            workshop: WorkshopFacilityTier::CommercialCncMachineShop,
            complexity: ProjectClockComplexity::CustomSubassembly,
            build_outcome: BuildOutcomeQuality::CleanStandard,
        },
    });
    assert!(deck.air_gap_scada_ready);
    assert_eq!(deck.effective_storage_tb, 64);
    assert_eq!(deck.intrusion_delta_tool, -4);
    assert_eq!(deck.opsec_delta_tool, -2);
    assert!(!deck.compatible_local_ai_models.is_empty());

    let phone_over_ports = evaluate_portable_compute_design(&PortableComputeBlueprint {
        name: "Overloaded Phone".to_string(),
        form_factor: PortableComputeFormFactor::HardenedSmartphone,
        accelerator: ComputeAcceleratorTier::StandardSoc,
        storage: StorageCapacityTier::Storage64Tb,
        aux_battery_wh: 0.0,
        interfaces: vec![
            PhysicalHackingInterfaceId::ScadaSerialRs485Modbus,
            PhysicalHackingInterfaceId::VehicleDroneCanBusJ1939,
        ],
        hardware_killswitches: true,
        crypto_zeroize_deadman: false,
        emp_faraday_chassis: false,
        fab: WorkshopBuildParams {
            workshop: WorkshopFacilityTier::HomeGarageShop,
            complexity: ProjectClockComplexity::FieldModification,
            build_outcome: BuildOutcomeQuality::CleanStandard,
        },
    });
    assert_eq!(phone_over_ports.effective_storage_tb, 8);
    assert_eq!(phone_over_ports.warnings.len(), 2);
}

#[test]
fn test_structured_ammunition_by_caliber_and_weapon_type_and_firearm_mods() {
    // 1. 5.7x28mm FN supports Handgun Mag (20 rd) vs PDW Mag (40 rd) vs Pocket Mag (12 rd) vs Reserve Box (50 rd)
    let compat_57 = compatible_ammo_containers_for_caliber(AmmoCaliberId::Fn57x28);
    assert!(compat_57.contains(&AmmoContainerKind::HandgunMag));
    assert!(compat_57.contains(&AmmoContainerKind::PdwSmgMag));
    assert!(compat_57.contains(&AmmoContainerKind::PocketPistolMag));
    assert!(compat_57.contains(&AmmoContainerKind::LooseReserveBox));

    let fn57_handgun_id = StructuredAmmoId {
        caliber: AmmoCaliberId::Fn57x28,
        container: AmmoContainerKind::HandgunMag,
        bullet: BulletConstructionKind::ArmorPiercingAp,
    };
    let fn57_handgun_str = fn57_handgun_id.format_id();
    assert_eq!(fn57_handgun_str, "ammo:fn57x28:HANDGUN_MAG:ARMOR_PIERCING_AP");
    assert_eq!(StructuredAmmoId::parse(&fn57_handgun_str), Some(fn57_handgun_id));
    let fn57_handgun_item = lookup_field_gear_preset(&fn57_handgun_str).expect("5.7 handgun ammo resolves");
    assert_eq!(fn57_handgun_item.category, "Ammunition");
    assert!(fn57_handgun_item.name.contains("20-rd"));
    assert_eq!(
        lookup_field_gear_carry_defaults(&fn57_handgun_str).1,
        CarrySlotKind::DutyBeltPouchOrClip
    );

    let fn57_pdw_id = StructuredAmmoId {
        caliber: AmmoCaliberId::Fn57x28,
        container: AmmoContainerKind::PdwSmgMag,
        bullet: BulletConstructionKind::ArmorPiercingAp,
    };
    let fn57_pdw_item = lookup_field_gear_preset(&fn57_pdw_id.format_id()).expect("5.7 PDW ammo resolves");
    assert!(fn57_pdw_item.name.contains("40-rd"));
    assert!(fn57_pdw_item.mass_kg > fn57_handgun_item.mass_kg);
    assert_eq!(
        lookup_field_gear_carry_defaults(&fn57_pdw_id.format_id()).1,
        CarrySlotKind::ChestRigMagOrAdminPouch
    );

    // 2. 9x19mm spans Handgun, PDW/SMG, Carbine, Pocket, and Reserve Box; 12ga & .357 resolve cleanly
    let compat_9 = compatible_ammo_containers_for_caliber(AmmoCaliberId::Parabellum9x19);
    assert!(compat_9.contains(&AmmoContainerKind::HandgunMag));
    assert!(compat_9.contains(&AmmoContainerKind::PdwSmgMag));
    assert!(compat_9.contains(&AmmoContainerKind::CarbineRifleMag));
    let sg_card = StructuredAmmoId {
        caliber: AmmoCaliberId::Gauge12,
        container: AmmoContainerKind::ShotgunShellCard,
        bullet: BulletConstructionKind::FmjBall,
    };
    assert_eq!(
        lookup_field_gear_carry_defaults(&sg_card.format_id()).1,
        CarrySlotKind::BandolierOrAmmoCarrier
    );
    let rev_357 = StructuredAmmoId {
        caliber: AmmoCaliberId::Magnum357,
        container: AmmoContainerKind::RevolverSpeedloader,
        bullet: BulletConstructionKind::HollowPointJhp,
    };
    assert!(lookup_field_gear_preset(&rev_357.format_id()).is_some());

    // 3. Firearm modifications on FN Five-seveN Mk3 (suppressor + subsonic + RMR + light/laser combo)
    let base_57 = lookup_firearm_preset("fn_fiveseven_mk3_57").expect("fn_fiveseven_mk3_57 preset");
    let stock_eval = evaluate_modified_firearm_preset(base_57, &FirearmModConfig::default(), 25.0);
    let mods = FirearmModConfig {
        muzzle_device: Some(MuzzleDeviceType::SoundSuppressor),
        ammo_load: Some(BulletConstructionKind::SubsonicHeavy),
        accessories: vec![
            WeaponAccessoryId::MicroRedDotReflex,
            WeaponAccessoryId::PistolLightLaserCombo,
        ],
    };
    let encoded = mods.encode_carry_notes().expect("non-empty mods encode");
    assert_eq!(FirearmModConfig::decode_carry_notes(Some(&encoded)), Some(mods.clone()));

    let mod_eval = evaluate_modified_firearm_preset(base_57, &mods, 25.0);
    assert!(mod_eval.mount_warnings.is_empty());
    assert!(mod_eval.total_loaded_mass_kg > stock_eval.total_loaded_mass_kg);
    assert!(mod_eval.extended_oal_cm > stock_eval.extended_oal_cm);
    assert!(mod_eval.effective_recoil_r <= stock_eval.effective_recoil_r);
    assert!(mod_eval.combined_aim_delta_tool < 0);
    assert!(mod_eval.combined_cqb_snap_delta_tool < 0);
    assert!(mod_eval.ballistics.impact_energy_joules < stock_eval.ballistics.impact_energy_joules);
}
