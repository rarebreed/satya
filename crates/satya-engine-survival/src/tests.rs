//! Unit tests for `satya-engine-survival` (trauma, status, movement, vehicles, hazards).

use crate::*;
use satya_engine_core::*;

#[test]
fn test_hit_locations_and_called_shots() {
    let table = canonical_hit_location_table();
    assert_eq!(table.len(), 13);
    assert_eq!(resolve_hit_location_d20(1).id, HitLocationId::FootAnkle);
    assert_eq!(resolve_hit_location_d20(4).id, HitLocationId::KneeJoint);
    assert_eq!(
        resolve_hit_location_d20(14).id,
        HitLocationId::VitalThoracicHeartSpineAorta
    );
    assert_eq!(
        resolve_hit_location_d20(20).id,
        HitLocationId::HeadCraniumFaceJawEyes
    );
    assert_eq!(
        compute_called_shot_delta_ext(CalledShotZoneTier::BroadZone, 12, 9),
        0
    );
    assert_eq!(
        compute_called_shot_delta_ext(CalledShotZoneTier::BroadZone, 11, 9),
        2
    );
    assert_eq!(
        compute_called_shot_delta_ext(CalledShotZoneTier::SpecificSubZoneOrJoint, 14, 8),
        4
    );
    assert_eq!(
        compute_called_shot_delta_ext(CalledShotZoneTier::VitalPinpointOrArmorGap, 14, 8),
        8
    );
}

#[test]
fn test_fatigue_levels_and_asphyxiation() {
    let f0 = evaluate_fatigue_level(0);
    assert_eq!((f0.delta_int, f0.delta_under), (0, 6));
    assert!(f0.can_sprint);

    let f3 = evaluate_fatigue_level(3);
    assert_eq!(
        (
            f3.delta_int,
            f3.delta_under,
            f3.tactical_pool_drain,
            f3.spd_and_for_cap_penalty
        ),
        (6, 12, -6, 2)
    );
    assert!(f3.can_sprint);

    let f4 = evaluate_fatigue_level(4);
    assert!(!f4.can_sprint && !f4.is_unconscious);
    assert!(evaluate_fatigue_level(5).is_unconscious);

    let calm = evaluate_breath_holding_and_asphyxiation(10, 0, true, false, 400, false);
    assert_eq!(
        (
            calm.breath_holding_capacity_ticks,
            calm.fatigue_levels_gained
        ),
        (400, 0)
    );
    assert!(!calm.is_unconscious);

    let vig = evaluate_breath_holding_and_asphyxiation(10, 0, true, true, 260, false);
    assert_eq!(
        (vig.breath_holding_capacity_ticks, vig.fatigue_levels_gained),
        (160, 5)
    );
    assert!(vig.is_unconscious);

    let choke = evaluate_breath_holding_and_asphyxiation(10, 0, true, true, 28, true);
    assert!(choke.is_unconscious);
}

#[test]
fn test_wounds_fractures_hemorrhage_and_wsr_saves() {
    assert_eq!(classify_structural_wound_tier(0), None);
    assert_eq!(
        classify_structural_wound_tier(1),
        Some(StructuralWoundTier::Tier1Superficial)
    );
    assert_eq!(
        classify_structural_wound_tier(2),
        Some(StructuralWoundTier::Tier1Superficial)
    );
    assert_eq!(
        classify_structural_wound_tier(3),
        Some(StructuralWoundTier::Tier2Moderate)
    );
    assert_eq!(
        classify_structural_wound_tier(5),
        Some(StructuralWoundTier::Tier2Moderate)
    );
    assert_eq!(
        classify_structural_wound_tier(6),
        Some(StructuralWoundTier::Tier3SevereFracture)
    );
    assert_eq!(
        classify_structural_wound_tier(8),
        Some(StructuralWoundTier::Tier3SevereFracture)
    );
    assert_eq!(
        classify_structural_wound_tier(9),
        Some(StructuralWoundTier::Tier4CriticalMaiming)
    );
    assert_eq!(
        classify_structural_wound_tier(11),
        Some(StructuralWoundTier::Tier4CriticalMaiming)
    );
    assert_eq!(
        classify_structural_wound_tier(12),
        Some(StructuralWoundTier::Tier5CatastrophicLethal)
    );

    let (snapped, new_tier) = check_hairline_fracture_aggravation(7, 12, false);
    assert!(snapped && new_tier == StructuralWoundTier::Tier3SevereFracture);

    let bleed =
        evaluate_blood_loss_progression(0.0, &[HemorrhageGrade::Grade4ArterialSeverance], 20);
    assert!((bleed.total_units_lost - 5.0).abs() < 1e-6);
    assert_eq!(
        bleed.hypovolemic_class,
        HypovolemicShockClass::ClassIVLethalComa
    );
    assert!(bleed.immediate_unconsciousness_and_coma);
    assert_eq!(bleed.ticks_until_cardiac_arrest, Some(240));

    let save_win = evaluate_wound_shock_save(12, 12, 2, 2, 0, &[(12, 10), (12, 10)], (8, 7));
    assert!(save_win.stays_conscious && save_win.effective_wound_shock_index == 1);

    let save_fail = evaluate_wound_shock_save(10, 10, 1, 2, 0, &[(10, 9)], (10, 9));
    assert!(
        save_fail.stays_conscious
            && save_fail.stunned_ticks == 8
            && save_fail.drops_prone
            && save_fail.triggers_morale_check
    );

    let save_botch = evaluate_wound_shock_save(10, 10, 1, 2, 0, &[(5, 5)], (10, 9));
    assert!(!save_botch.stays_conscious && save_botch.falls_unconscious);
}

#[test]
fn test_status_conditions_and_acute_mental_trauma() {
    let nausea_dup = evaluate_physiological_status_conditions(&[
        PhysiologicalStatusCondition::NauseaSickened,
        PhysiologicalStatusCondition::NauseaSickened,
    ]);
    assert_eq!(nausea_dup.delta_int_added, 4);

    let paralyzed =
        evaluate_physiological_status_conditions(&[PhysiologicalStatusCondition::Paralyzed]);
    assert!(paralyzed.tempo_locked_zero && paralyzed.control_and_force_locked_zero);
    assert!(!paralyzed.awr_locked_zero);
    assert!(!paralyzed.to_condition_impact().is_unconscious);

    let unconscious = evaluate_physiological_status_conditions(&[
        PhysiologicalStatusCondition::UnconsciousComatose,
    ]);
    assert!(unconscious.awr_locked_zero);
    assert!(unconscious.to_condition_impact().is_unconscious);

    let t3 = evaluate_acute_mental_trauma(
        AcuteMentalTraumaTier::Tier3DissociationShellShock,
        false,
        10,
    );
    assert_eq!((t3.ana_foc_penalty, t3.dissociation_stat_penalty), (0, 6));
}

#[test]
fn test_movement_gaits_and_encumbrance_tiers_0_to_4() {
    let sp10 = compute_stride_and_sprint_velocity(10, 1.75);
    assert!((sp10.v_sprint_m_per_sec - 7.50).abs() < 1e-6);
    assert!((sp10.v_sprint_m_per_tick - 1.875).abs() < 1e-6);

    let sp18 = compute_stride_and_sprint_velocity(18, 1.75);
    assert!((sp18.v_sprint_m_per_sec - 10.30).abs() < 1e-6);

    let bound = evaluate_combat_movement_gait(CombatMovementGait::BoundingRunHustle, 10, 1.75, 11);
    assert_eq!(
        (
            bound.ranged_recoil_adder,
            bound.effective_ranged_control_cap,
            bound.exertion_marks_per_20_ticks
        ),
        (4, 5, 1)
    );

    let climb_ladder =
        evaluate_climbing_movement(true, LoadEncumbranceTier::Tier2TacticalFightingLoad, 2);
    assert_eq!(climb_ladder, (0.5, 2.0, false, 0));
    let climb_wall =
        evaluate_climbing_movement(false, LoadEncumbranceTier::Tier2TacticalFightingLoad, 2);
    assert_eq!(climb_wall, (0.15, 0.6, true, 6));

    let eva = evaluate_zero_g_maneuver(140.0, 70.0, false);
    assert!((eva.0 - 2.0).abs() < 1e-6 && eva.1);

    assert!((compute_base_comfort_load_kg(70.0, 10) - 12.0).abs() < 1e-6);
    assert!((compute_base_comfort_load_kg(85.0, 14) - 20.4).abs() < 1e-6);

    let enc_t2 = evaluate_encumbrance_load(
        70.0,
        10,
        &[CarriedLoadItem {
            mass_kg: 24.0,
            carry_method: CarryErgonomicMethod::BalancedWebbingOrRucksack,
        }],
        0.0,
    );
    assert_eq!(enc_t2.tier, LoadEncumbranceTier::Tier2TacticalFightingLoad);
    assert_eq!((enc_t2.tempo_cap_penalty, enc_t2.kin_penalty), (3, 2));
    assert!((enc_t2.action_time_factor_delta - 0.10).abs() < 1e-6);

    let enc_exo = evaluate_encumbrance_load(
        70.0,
        10,
        &[CarriedLoadItem {
            mass_kg: 24.0,
            carry_method: CarryErgonomicMethod::BalancedWebbingOrRucksack,
        }],
        20.0,
    );
    assert_eq!(enc_exo.tier, LoadEncumbranceTier::Tier0Unencumbered);
}

#[test]
fn test_environmental_survival_dehydration_starvation_thermal_sleep_vacuum() {
    let dehyd = evaluate_dehydration(
        HydrationEnvironment::HotAridDesertOrJungleTactical,
        4.0,
        0.0,
    );
    assert_eq!(dehyd.stage, DehydrationStage::Stage2Parched);
    assert_eq!((dehyd.delta_int, dehyd.fatigue_level_floor), (4, 2));
    assert_eq!(enforce_fatigue_floor(0, &[dehyd.fatigue_level_floor]), 2);

    let dehyd_sweat = evaluate_dehydration(HydrationEnvironment::TemperateLowActivity, 2.25, 2.0);
    assert_eq!(dehyd_sweat.stage, DehydrationStage::Stage2Parched);

    let starv = evaluate_starvation_and_caloric_deficit(6 * 24, 18_000, 10, 10, 10);
    assert_eq!(
        (starv.catabolic_intervals, starv.for_fit_hlt_erosion),
        (2, 2)
    );
    assert!((starv.mass_lost_kg - 3.0).abs() < 1e-6);

    let cramps =
        evaluate_thermal_stress(HypothermiaStage::None, HyperthermiaStage::Stage1HeatCramps);
    assert_eq!(cramps.tempo_and_force_cap_penalty, 2);
    assert_eq!(
        cramps.to_condition_impact().triad_cap_penalty,
        Triad::new(2, 0, 2)
    );

    assert_eq!(
        evaluate_frostbite_exposure(-15.0, true, false),
        Some(StructuralWoundTier::Tier1Superficial)
    );
    assert_eq!(
        evaluate_frostbite_exposure(-30.0, true, false),
        Some(StructuralWoundTier::Tier3SevereFracture)
    );

    let sleep = evaluate_sleep_deprivation(72);
    assert_eq!((sleep.delta_int, sleep.mental_sensory_ooda_penalty), (8, 6));
    assert!(sleep.requires_microsleep_dis_check);

    let alt_2600 = evaluate_altitude_and_vacuum_hypoxia(2600, false, false, 0, 10);
    assert_eq!(alt_2600.fit_penalty, 2);

    let vac = evaluate_altitude_and_vacuum_hypoxia(0, false, true, 68, 10);
    assert_eq!(
        (
            vac.vacuum_useful_consciousness_ticks,
            vac.vacuum_hlt_erosion
        ),
        (48, 2)
    );
    assert!(vac.vacuum_unconscious);
}

#[test]
fn test_vehicle_catalog_firing_platforms_component_damage_and_bulk_load() {
    assert_eq!(canonical_vehicle_catalog().len(), 10);
    assert_eq!(
        VehicleId::from_code_str("ARMORED_SUV"),
        Some(VehicleId::ArmoredSecopsSuv)
    );
    let suv = VehicleId::ArmoredSecopsSuv.spec();
    let sedan = VehicleId::MidsizeCivilianSedan.spec();
    let ev = VehicleId::CompactUrbanEv.spec();
    assert_eq!(suv.cabin_pr, 8);
    assert_eq!(sedan.cabin_pr, 3);
    assert_eq!(suv.to_envelope_profile().caps, Triad::new(13, 11, 15));

    // Bulk load shifts Tier 0 -> Tier 1 for Stealth/Parkour when carrying awkward >80cm item
    let bulk = evaluate_encumbrance_with_bulk(
        70.0,
        10,
        &[CarriedLoadItem {
            mass_kg: 10.0,
            carry_method: CarryErgonomicMethod::BalancedWebbingOrRucksack,
        }],
        0.0,
        true,
    );
    assert_eq!(
        bulk.encumbrance.tier,
        LoadEncumbranceTier::Tier0Unencumbered
    );
    assert_eq!(
        bulk.agility_and_stealth_effective_tier,
        LoadEncumbranceTier::Tier1LightPatrolLoad
    );
    assert_eq!(bulk.pack_quick_release_ticks, 4);

    // Firing from moving vehicles
    let weave_free =
        evaluate_vehicle_firing_platform(VehicleFiringPlatformCondition::EvasiveWeave, false, 12);
    assert_eq!(
        (
            weave_free.shooter_delta_ext,
            weave_free.recoil_adder,
            weave_free.effective_ranged_control_cap
        ),
        (4, 4, 6)
    );
    let weave_pintle =
        evaluate_vehicle_firing_platform(VehicleFiringPlatformCondition::EvasiveWeave, true, 12);
    assert_eq!(
        (
            weave_pintle.shooter_delta_ext,
            weave_pintle.recoil_adder,
            weave_pintle.effective_ranged_control_cap
        ),
        (2, 2, 12)
    );

    // Vehicle component trauma
    let tire_hit = evaluate_vehicle_component_damage(
        sedan,
        VehicleComponentZone::TiresWheels,
        false,
        false,
        3,
        6,
    );
    assert!(tire_hit.penetrated && tire_hit.requires_driver_control_check);
    assert_eq!(tire_hit.vehicle_control_cap_penalty, 4);

    let suv_stopped = evaluate_vehicle_component_damage(
        suv,
        VehicleComponentZone::WindshieldCabin,
        false,
        false,
        6,
        8,
    );
    assert!(!suv_stopped.penetrated);
    assert_eq!(suv_stopped.residual_occupant_impact, 0);

    let ev_battery_hit = evaluate_vehicle_component_damage(
        ev,
        VehicleComponentZone::FuelOrEvBatteryPack,
        false,
        false,
        6,
        8,
    );
    assert!(ev_battery_hit.penetrated);
    assert!(ev_battery_hit.triggers_ev_thermal_runaway);
    assert!(ev_battery_hit.propulsion_disabled);
    assert_eq!(ev_battery_hit.thermal_runaway_onset_ticks, 8);
}

#[test]
fn test_acute_environmental_hazards_falling_fire_shock_weather_diving_sepsis() {
    // Falling & breakfall mitigation + water surface tension above 15m
    let fall_7m = evaluate_fall_impact(7.0, LandingSurfaceClass::HardwoodAsphaltConcrete, 0, false);
    assert_eq!(fall_7m.raw_fall_trauma, 7);
    assert_eq!(
        fall_7m.wound_tier,
        Some(StructuralWoundTier::Tier3SevereFracture)
    );
    let fall_7m_parkour =
        evaluate_fall_impact(7.0, LandingSurfaceClass::HardwoodAsphaltConcrete, 2, false);
    assert_eq!(fall_7m_parkour.raw_fall_trauma, 3);
    assert_eq!(
        fall_7m_parkour.wound_tier,
        Some(StructuralWoundTier::Tier2Moderate)
    );
    assert!(fall_7m_parkour.redirected_off_vitals);
    let fall_12m =
        evaluate_fall_impact(12.0, LandingSurfaceClass::HardwoodAsphaltConcrete, 0, false);
    assert_eq!(
        fall_12m.wound_tier,
        Some(StructuralWoundTier::Tier5CatastrophicLethal)
    );
    let water_bellyflop =
        evaluate_fall_impact(20.0, LandingSurfaceClass::PackedDirtTurfWater, 0, false);
    let water_clean_dive =
        evaluate_fall_impact(20.0, LandingSurfaceClass::PackedDirtTurfWater, 0, true);
    assert!((water_bellyflop.surface_multiplier - 1.0).abs() < 1e-6);
    assert!((water_clean_dive.surface_multiplier - 0.75).abs() < 1e-6);

    // Fire burns & smoke inhalation
    let burn_2nd = evaluate_burn_trauma(4, 2);
    assert_eq!(burn_2nd.degree, BurnDegree::SecondDegreePartialThickness);
    assert_eq!(
        (burn_2nd.dehydration_stages_added, burn_2nd.sepsis_delta_ext),
        (1, 4)
    );
    let burn_3rd = evaluate_burn_trauma(
        FireExposureSource::IndustrialOrEvThermalRunaway.base_raw_trauma(),
        1,
    );
    assert_eq!(burn_3rd.degree, BurnDegree::ThirdDegreeFullThickness);
    assert!(burn_3rd.locks_limb_zero);

    let smoke_raw = evaluate_smoke_inhalation(
        SmokeDensityTier::HeavyStructuralSmoke,
        RespiratoryProtectionTier::None,
        true,
    );
    assert!(!smoke_raw.is_immune && smoke_raw.inflicts_dazzled && smoke_raw.fatigue_added == 1);
    let smoke_mask = evaluate_smoke_inhalation(
        SmokeDensityTier::HeavyStructuralSmoke,
        RespiratoryProtectionTier::ParticulateOrCbrnRespirator,
        true,
    );
    assert!(smoke_mask.is_immune && smoke_mask.delta_int == 0);

    // Electrical shock (TieredSaveEval)
    let taser_fail = evaluate_electrical_shock(ElectricalShockInput {
        tier: ElectricalHazardTier::TaserCewPulsed,
        wet_or_submerged: false,
        insulated_ppe: false,
        hlt: 10,
        dis: 10,
        player_pairs: &[(3, 4)],
        gm_pair: (16, 15),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert!(taser_fail.locks_triad_for_pulse);
    assert_eq!(taser_fail.stun_clock_freeze_ticks, 8);
    let wet_mains = evaluate_electrical_shock(ElectricalShockInput {
        tier: ElectricalHazardTier::HouseholdMains120To240V,
        wet_or_submerged: true,
        insulated_ppe: false,
        hlt: 10,
        dis: 10,
        player_pairs: &[(12, 12)],
        gm_pair: (10, 9),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert_eq!(
        (
            wet_mains.effective_raw_trauma,
            wet_mains.effective_save_delta_ext
        ),
        (5, 6)
    );
    assert!(wet_mains.tetanic_grip_lock);

    // Wind & black ice traction
    let gale_ice = evaluate_weather_and_footing(
        WindIntensityTier::Gale36To65Kmh,
        SurfaceTractionTier::BlackIce,
        400.0,
        false,
    );
    assert_eq!(
        (gale_ice.ballistic_delta_ext, gale_ice.micro_uav_delta_ext),
        (6, 4)
    );
    assert_eq!(gale_ice.hea_stealth_masking_bonus, -2);
    assert!(gale_ice.caps_gait_at_combat_glide);
    let ice_crampons = evaluate_weather_and_footing(
        WindIntensityTier::CalmUnder15Kmh,
        SurfaceTractionTier::BlackIce,
        50.0,
        true,
    );
    assert!(!ice_crampons.caps_gait_at_combat_glide && ice_crampons.sprint_dodge_delta_ext == 0);

    // Diving pressure, Nitrogen Narcosis, and Decompression Sickness
    let dive_air_50 = evaluate_diving_pressure_and_deco(DivingPressureInput {
        depth_m: 50.0,
        gas: BreathingGasMix::CompressedAir,
        ascent_rate_m_per_min: 15.0,
        missed_deco_stops: 1,
        hlt: 10,
        player_pairs: &[(4, 4)],
        gm_pair: (16, 16),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert!((dive_air_50.ambient_pressure_atm - 6.0).abs() < 1e-6);
    assert_eq!(dive_air_50.nitrogen_narcosis_stat_penalty, 6);
    assert!(dive_air_50.deco_check_required);
    assert_ne!(dive_air_50.deco_sickness, DecompressionSicknessTier::None);
    let dive_trimix_50 = evaluate_diving_pressure_and_deco(DivingPressureInput {
        depth_m: 50.0,
        gas: BreathingGasMix::TrimixHeliox,
        ascent_rate_m_per_min: 6.0,
        missed_deco_stops: 0,
        hlt: 10,
        player_pairs: &[(12, 12)],
        gm_pair: (8, 8),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert_eq!(dive_trimix_50.nitrogen_narcosis_stat_penalty, 0);
    assert!(!dive_trimix_50.deco_check_required);

    // Sepsis & Field Pharmacology + ConditionSource aggregation
    let sepsis_up = evaluate_wound_sepsis(
        SepsisStage::Stage0Clean,
        WoundContaminationLevel::DirtyFieldOrSecondDegreeBurn,
        false,
        10,
        &[(9, 10)],
        (15, 14),
        ContestedTieRule::HybridSignedMargin,
    );
    assert_eq!(sepsis_up.stage, SepsisStage::Stage1LocalizedInfection);
    let sepsis_botch = evaluate_wound_sepsis(
        SepsisStage::Stage0Clean,
        WoundContaminationLevel::DirtyFieldOrSecondDegreeBurn,
        false,
        10,
        &[(6, 7)],
        (15, 14),
        ContestedTieRule::HybridSignedMargin,
    );
    assert_eq!(sepsis_botch.stage, SepsisStage::Stage2SystemicSepsis);
    let sepsis_abx = evaluate_wound_sepsis(
        SepsisStage::Stage1LocalizedInfection,
        WoundContaminationLevel::DirtyFieldOrSecondDegreeBurn,
        true,
        12,
        &[(14, 15)],
        (8, 9),
        ContestedTieRule::HybridSignedMargin,
    );
    assert_eq!(sepsis_abx.stage, SepsisStage::Stage0Clean);

    assert_eq!(canonical_field_pharmacology_catalog().len(), 6);
    assert_eq!(
        FieldDrugId::from_code_str("PROPRANOLOL"),
        Some(FieldDrugId::MarksmanshipBetaBlocker)
    );
    let combined = aggregate_condition_impacts([
        &fall_7m as &dyn ConditionSource,
        &burn_2nd as &dyn ConditionSource,
        &smoke_raw as &dyn ConditionSource,
    ]);
    assert_eq!(combined.delta_int, 4);
    assert_eq!(combined.wound_shock_added, 3);
    assert_eq!(combined.fatigue_added, 1);
}
