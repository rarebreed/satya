//! Unit tests for `satya-engine-combat` (Triad pools, melee, ranged ballistics, ordnance).

use crate::*;
use satya_engine_core::*;

#[test]
fn test_elena_tactical_pool_envelope() {
    // Verify Elena's exact Envelope & Fill numbers from melee_combat.md
    let elena_params = TacticalPoolParams {
        chars: CharacterCharacteristics {
            spd: 13,
            for_stat: 10,
            dex: 12,
            kin: 13,
            sig: 12,
            ins: 12,
            itu: 13,
            ana: 12,
            cre: 10,
            foc: 12,
            dis: 13,
            fit: 12,
            mas_kg: 65.0,
            ..Default::default()
        },
        skill_c: 13,
        skill_n: 4,
        is_ranged: false,
        ..Default::default()
    };
    let elena_env = compute_tactical_pool(&elena_params);
    assert_eq!(elena_env.d_cog, 12);
    assert_eq!(elena_env.ooda_init, 12);
    assert_eq!(elena_env.combat_readiness_c, 12);
    assert_eq!(elena_env.p_base, 24);
    assert_eq!(elena_env.p_eff, 24);
    assert_eq!(elena_env.neutral_baseline_b, 8);
    assert_eq!(elena_env.caps.tempo, 13);
    assert_eq!(elena_env.caps.control, 13);
    assert_eq!(elena_env.caps.force, 10);

    let probe_eval = evaluate_tactical_triad(&elena_env, 8, Triad::new(11, 11, 2));
    assert!(probe_eval.valid);
    assert_eq!(probe_eval.effective_tc, 5);
    assert!(probe_eval.archetype_label.starts_with("TC"));
}

#[test]
fn test_viktor_vs_elena_melee_walkthrough() {
    let elena_params = TacticalPoolParams {
        chars: CharacterCharacteristics {
            spd: 13,
            for_stat: 10,
            dex: 12,
            kin: 13,
            sig: 12,
            ins: 12,
            itu: 13,
            ana: 12,
            cre: 10,
            foc: 12,
            dis: 13,
            fit: 12,
            mas_kg: 65.0,
            ..Default::default()
        },
        skill_c: 13,
        skill_n: 4,
        is_ranged: false,
        ..Default::default()
    };
    let mut viktor_params = TacticalPoolParams {
        chars: CharacterCharacteristics {
            spd: 8,
            for_stat: 15,
            dex: 9,
            kin: 9,
            sig: 10,
            ins: 10,
            itu: 9,
            ana: 9,
            cre: 8,
            foc: 9,
            dis: 9,
            fit: 13,
            mas_kg: 102.0,
            ..Default::default()
        },
        skill_c: 11,
        skill_n: 2,
        is_ranged: false,
        ..Default::default()
    };

    let elena_env = compute_tactical_pool(&elena_params);
    let viktor_env = compute_tactical_pool(&viktor_params);
    assert_eq!((elena_env.p_base, elena_env.neutral_baseline_b), (24, 8));
    assert_eq!((viktor_env.p_base, viktor_env.neutral_baseline_b), (16, 5));
    assert_eq!(viktor_env.caps, Triad::new(8, 9, 15));
    assert!((viktor_env.power_pow - 12.0).abs() < 1e-6);

    let elena_ex1 = evaluate_tactical_triad(&elena_env, 8, Triad::new(11, 11, 2));
    assert!(elena_ex1.valid && elena_ex1.effective_tc == 5);

    viktor_params.wound_cap_penalties.tempo = 2;
    viktor_params.morale_state = MoraleState::Rage;
    let viktor_rage_env = compute_tactical_pool(&viktor_params);
    assert_eq!(
        (
            viktor_rage_env.p_eff,
            viktor_rage_env.tempo_cap,
            viktor_rage_env.min_force_required,
            viktor_rage_env.max_control_allowed
        ),
        (18, 6, 9, 4)
    );

    let viktor_haymaker = evaluate_tactical_triad(&viktor_rage_env, 10, Triad::new(3, 3, 12));
    assert!(viktor_haymaker.valid && viktor_haymaker.effective_tc == 12);

    let elena_ex2 = evaluate_tactical_triad(&elena_env, 8, Triad::new(6, 10, 8));
    assert!(elena_ex2.valid);
    let (interrupted, counter_land_tick) =
        check_melee_interrupt_before_impact(15, 6, elena_ex2.effective_tc - 2, true);
    assert!(interrupted && counter_land_tick < 15);

    viktor_params.morale_state = MoraleState::Steady;
    viktor_params.wound_shock_index = 2;
    viktor_params.fatigue_level = 1;
    let viktor_after = compute_tactical_pool(&viktor_params);
    assert_eq!(viktor_after.p_eff, 10);
}

#[test]
fn test_clinch_and_hip_throw_vs_knife_blitz() {
    let res = resolve_contested_melee_exchange(
        Triad::new(4, 12, 8),
        Triad::new(10, 2, 8),
        &MeleeExchangeContext {
            defender_guard_bonus: -1,
            defender_mmf: 12.0,
            attacker_reach: 1,
            defender_reach: 1,
            in_clinch: true,
            defender_has_keep_out_weapon: false,
            attacker_net_successes: 2,
            is_throw_or_sweep: true,
            redirect_opponent_blitz_in_clinch: true,
        },
    );
    assert!(res.kuzushi_throw_succeeded);
    assert!(res.leveraged_throw_force >= res.defender_effective_root);
    assert_eq!(res.prone_recovery_ticks, 6);
}

#[test]
fn test_sniper_overwatch_and_grenade_dive_walkthrough() {
    let elena_env = compute_tactical_pool(&TacticalPoolParams {
        chars: CharacterCharacteristics {
            spd: 13,
            for_stat: 10,
            dex: 12,
            kin: 13,
            sig: 12,
            ins: 12,
            itu: 13,
            ana: 12,
            cre: 10,
            foc: 12,
            dis: 13,
            fit: 12,
            mas_kg: 65.0,
            ..Default::default()
        },
        skill_c: 13,
        skill_n: 4,
        is_ranged: false,
        ..Default::default()
    });
    let bound1 = evaluate_tactical_triad(&elena_env, 8, Triad::new(12, 12, 0));
    assert!(
        bound1.valid
            && bound1.archetype_label.starts_with("TC")
            && bound1.exertion_marks_gained == 1
    );

    let bound2 = evaluate_tactical_triad(&elena_env, 8, Triad::new(12, 2, 10));
    assert!(
        bound2.valid
            && bound2.archetype_label.starts_with("TF")
            && bound2.exertion_marks_gained == 2
    );
}

#[test]
fn test_armor_penetration_vs_babt_and_weapon_malfunctions() {
    assert_eq!(canonical_armor_catalog().len(), 7);
    let uhmwpe = ArmorProfileId::LightweightUhmwpePatrolCarrierNij3.spec();
    assert_eq!(
        (
            uhmwpe.pr_edged,
            uhmwpe.pr_icepick_flechette,
            uhmwpe.pr_ballistic,
            uhmwpe.blunt_trauma_dampening_btd,
            uhmwpe.cost_usd
        ),
        (5, 5, 6, 4, 1600)
    );

    let kevlar = ArmorProfileId::ConcealableSoftKevlarVestNij3a.spec();
    assert!((kevlar.weight_kg - 2.2).abs() < 1e-6);
    let stopped = resolve_armor_impact(kevlar, WeaponDamageType::Ballistic, 6, 2, 1, false);
    assert!(
        !stopped.penetrated
            && !stopped.causes_bleed
            && stopped.babt_trauma == 4
            && stopped.total_effective_trauma == 4
    );

    let overmatched = resolve_armor_impact(kevlar, WeaponDamageType::Ballistic, 9, 4, 2, false);
    assert!(
        overmatched.penetrated
            && overmatched.causes_bleed
            && overmatched.penetrating_trauma == 6
            && overmatched.armor_pr_degradation == 1
    );

    let plate_carrier = ArmorProfileId::TacticalPlateCarrierLevel4.spec();
    let ceramic_stop =
        resolve_armor_impact(plate_carrier, WeaponDamageType::Ballistic, 8, 6, 2, false);
    assert!(
        !ceramic_stop.penetrated
            && ceramic_stop.babt_trauma == 4
            && ceramic_stop.armor_pr_degradation == 1
    );

    let icepick =
        resolve_armor_impact(kevlar, WeaponDamageType::IcepickOrFlechette, 5, 1, 2, false);
    assert_eq!((icepick.active_armor_pr, icepick.effective_pen), (1, 2));
    assert!(icepick.penetrated);
}

#[test]
fn test_combat_techniques_catalog_and_tcf_orthogonality() {
    assert_eq!(canonical_combat_technique_catalog().len(), 31);
    assert_eq!(
        combat_techniques_for_category(CombatMoveCategory::Control).len(),
        7
    );
    assert_eq!(
        combat_techniques_for_category(CombatMoveCategory::Strike).len(),
        7
    );
    assert_eq!(
        combat_techniques_for_category(CombatMoveCategory::Intercept).len(),
        3
    );
    assert_eq!(
        combat_techniques_for_category(CombatMoveCategory::Maneuver).len(),
        5
    );
    assert_eq!(
        combat_techniques_for_category(CombatMoveCategory::RangedShot).len(),
        5
    );
    assert_eq!(
        combat_techniques_for_category(CombatMoveCategory::RangedManeuver).len(),
        4
    );

    // Armed Melee allows Disarm, Push, Trap (Control), Thrust, Swing (Strike), Block, Parry, Counter (Intercept), and all 5 Maneuvers
    for allowed_armed in [
        CombatTechniqueId::Disarm,
        CombatTechniqueId::Push,
        CombatTechniqueId::Trap,
        CombatTechniqueId::Thrust,
        CombatTechniqueId::Swing,
        CombatTechniqueId::Block,
        CombatTechniqueId::Parry,
        CombatTechniqueId::Counter,
        CombatTechniqueId::Feint,
        CombatTechniqueId::Dodge,
        CombatTechniqueId::Escape,
        CombatTechniqueId::Probe,
        CombatTechniqueId::Root,
    ] {
        assert!(
            is_technique_allowed_in_domain(allowed_armed, CombatDomain::ArmedMelee),
            "{allowed_armed:?} should be allowed in ArmedMelee"
        );
    }
    // Grab, Takedown, Throw, Lock, and unarmed strikes are disallowed in ArmedMelee
    for unarmed_only in [
        CombatTechniqueId::Grab,
        CombatTechniqueId::Takedown,
        CombatTechniqueId::Throw,
        CombatTechniqueId::Lock,
        CombatTechniqueId::Punch,
        CombatTechniqueId::Elbow,
        CombatTechniqueId::Knee,
        CombatTechniqueId::Kick,
        CombatTechniqueId::HeadButt,
    ] {
        assert!(
            !is_technique_allowed_in_domain(unarmed_only, CombatDomain::ArmedMelee),
            "{unarmed_only:?} should NOT be allowed in ArmedMelee"
        );
        assert!(is_technique_allowed_in_domain(
            unarmed_only,
            CombatDomain::UnarmedMartialArts
        ));
    }

    // Orthogonality: Same Technique (`Punch`), different TCF Triad Allocations -> Jab Probe vs. Knockout Haymaker
    let env = compute_tactical_pool(&TacticalPoolParams {
        chars: CharacterCharacteristics {
            spd: 13,
            kin: 13,
            for_stat: 13,
            ..Default::default()
        },
        skill_c: 13,
        skill_n: 4,
        ..Default::default()
    });

    let jab_punch = evaluate_technique_with_triad(&TechniqueTriadEvalParams {
        technique: CombatTechniqueId::Punch,
        domain: CombatDomain::UnarmedMartialArts,
        envelope: env.clone(),
        alloc: Triad::new(11, 10, 2),
        skill_level_n: 4,
        ..Default::default()
    });
    let haymaker_punch = evaluate_technique_with_triad(&TechniqueTriadEvalParams {
        technique: CombatTechniqueId::Punch,
        domain: CombatDomain::UnarmedMartialArts,
        envelope: env.clone(),
        alloc: Triad::new(3, 3, 13),
        skill_level_n: 4,
        ..Default::default()
    });
    assert!(jab_punch.valid && haymaker_punch.valid);
    assert!(jab_punch.effective_tc < haymaker_punch.effective_tc);
    assert!(jab_punch.effective_guard > haymaker_punch.effective_guard);
    assert!(haymaker_punch.strike_impact > jab_punch.strike_impact * 4.0);

    // Unarmed Strike Progression: HeadButt (TC 5), Elbow (TC 6, +1 Guard), Punch (TC 7), Knee (TC 7, 1.25x POW), Kick (TC 9, 1.35x POW, -1 Guard, -2 Root)
    let balanced = Triad::new(7, 7, 7);
    let elbow = evaluate_technique_with_triad(&TechniqueTriadEvalParams {
        technique: CombatTechniqueId::Elbow,
        domain: CombatDomain::UnarmedMartialArts,
        envelope: env.clone(),
        alloc: balanced,
        skill_level_n: 4,
        ..Default::default()
    });
    let kick = evaluate_technique_with_triad(&TechniqueTriadEvalParams {
        technique: CombatTechniqueId::Kick,
        domain: CombatDomain::UnarmedMartialArts,
        envelope: env.clone(),
        alloc: balanced,
        skill_level_n: 4,
        ..Default::default()
    });
    assert!(elbow.effective_tc < kick.effective_tc);
    assert!(elbow.effective_guard > kick.effective_guard);
    assert!(elbow.effective_root > kick.effective_root);
    assert!(kick.strike_impact > elbow.strike_impact);

    // Armed Melee: Thrust vs. Swing with Tactical Blade (Base TC 9, Guard +1, POW 1.15x)
    let thrust = evaluate_technique_with_triad(&TechniqueTriadEvalParams {
        technique: CombatTechniqueId::Thrust,
        domain: CombatDomain::ArmedMelee,
        envelope: env.clone(),
        alloc: balanced,
        skill_level_n: 4,
        armed_weapon_base_tc: 9,
        armed_weapon_pow_mult: 1.15,
        weapon_guard_bonus: 1,
        ..Default::default()
    });
    let swing = evaluate_technique_with_triad(&TechniqueTriadEvalParams {
        technique: CombatTechniqueId::Swing,
        domain: CombatDomain::ArmedMelee,
        envelope: env.clone(),
        alloc: balanced,
        skill_level_n: 4,
        armed_weapon_base_tc: 9,
        armed_weapon_pow_mult: 1.15,
        weapon_guard_bonus: 1,
        ..Default::default()
    });
    assert!(thrust.valid && swing.valid);
    assert!(thrust.effective_tc < swing.effective_tc);
    assert_eq!(thrust.effective_guard, swing.effective_guard + 2);
    assert_eq!(thrust.effective_pen_mod, 1);
    assert!(swing.strike_impact > thrust.strike_impact);

    // Intercept: Block vs. Parry against a missed low-Control Haymaker
    let parry_def = evaluate_technique_with_triad(&TechniqueTriadEvalParams {
        technique: CombatTechniqueId::Parry,
        domain: CombatDomain::UnarmedMartialArts,
        envelope: env.clone(),
        alloc: Triad::new(8, 10, 4),
        skill_level_n: 4,
        ..Default::default()
    });
    let ex_parry = resolve_technique_exchange(
        &haymaker_punch,
        &parry_def,
        &TechniqueExchangeContext {
            attacker_net_successes: 0,
            ..Default::default()
        },
    );
    assert!(ex_parry.defender_seizes_initiative);
    assert_eq!(haymaker_punch.post_action_guard, 0);
    assert_eq!(
        ex_parry.attacker_recovery_tick_penalty,
        (parry_def.effective_guard - haymaker_punch.post_action_guard) * 2
    );

    // Ranged: SnapShot vs. DeliberateAimedShot vs. Braced Shot
    let snap = evaluate_technique_with_triad(&TechniqueTriadEvalParams {
        technique: CombatTechniqueId::SnapShot,
        domain: CombatDomain::Ranged,
        envelope: env.clone(),
        alloc: Triad::new(10, 8, 4),
        skill_level_n: 4,
        weapon_recoil_r: 5,
        weapon_acc: 3,
        weapon_is_braced: false,
        ..Default::default()
    });
    let aimed_braced = evaluate_technique_with_triad(&TechniqueTriadEvalParams {
        technique: CombatTechniqueId::DeliberateAimedShot,
        domain: CombatDomain::Ranged,
        envelope: env,
        alloc: Triad::new(5, 12, 4),
        skill_level_n: 4,
        weapon_recoil_r: 5,
        weapon_acc: 3,
        weapon_is_braced: true,
        ..Default::default()
    });
    assert!(snap.effective_tc < aimed_braced.effective_tc);
    // SnapShot ignores positive Acc (+3 -> 0) and suffers +1 unbraced recoil (R=5 vs F=4) + +2 SnapShot mod = +3 delta_ext
    assert_eq!(snap.ranged_effective_acc_bonus, 0);
    assert_eq!(snap.ranged_unbraced_dispersion_delta_ext, 1);
    assert_eq!(snap.technique_delta_ext, 3);
    // DeliberateAimedShot while braced slashes R_eff from 5+1=6 down to 3 (so F=4 fully braces it!), applies full Acc=+3, -2 Aim mod, and -1 Brace mod = -6 delta_ext!
    assert_eq!(aimed_braced.ranged_effective_recoil_r, 3);
    assert_eq!(aimed_braced.ranged_unbraced_dispersion_delta_ext, 0);
    assert_eq!(aimed_braced.ranged_effective_acc_bonus, 3);
    assert_eq!(aimed_braced.technique_delta_ext, -6);
}

#[test]
fn test_multi_opponent_pool_split_flanking_elevation_objects_and_22_melee_catalog() {
    use satya_schema::MaterialClass;

    assert_eq!(canonical_melee_weapon_catalog().len(), 33);
    assert_eq!(MeleeWeaponId::ALL.len(), 33);
    assert_eq!(
        MeleeWeaponId::PolycarbonateRiotShield.shield_ballistic_protection(),
        Some((5, 1, 4))
    );
    assert_eq!(
        MeleeWeaponId::BallisticBreacherShieldNij3.shield_ballistic_protection(),
        Some((6, 6, 6))
    );
    assert_eq!(
        MeleeWeaponId::CombatKnifeKarambitShiv.shield_ballistic_protection(),
        None
    );

    let env = compute_tactical_pool(&TacticalPoolParams {
        chars: CharacterCharacteristics {
            spd: 12,
            for_stat: 12,
            kin: 13,
            dex: 12,
            sig: 12,
            ins: 12,
            itu: 12,
            ana: 11,
            foc: 12,
            ..Default::default()
        },
        skill_c: 12,
        skill_n: 4,
        is_ranged: false,
        ..Default::default()
    });
    assert_eq!(env.p_eff, 23);

    // 3 foes in chokepoint (-2 tax -> 21 split pool), splitting strike + parry guard
    let choke_split = evaluate_multi_opponent_pool_split(
        &env,
        &MultiOpponentThreatContext {
            simultaneous_opponents: 3,
            in_chokepoint_or_wall_at_back: true,
            flanked_rear_or_blindside: false,
            elevation_diff_m: 2.0,
        },
        &[Triad::new(6, 5, 4), Triad::new(2, 4, 0)],
    );
    assert_eq!(choke_split.attention_tax_pool_penalty, 2);
    assert_eq!(choke_split.available_split_pool, 21);
    assert!(choke_split.allocation_valid);
    assert_eq!(choke_split.elevation_delta_ext_mod, -2);
    assert_eq!(choke_split.elevation_melee_reach_bonus, 1);

    // Flanked blindside reduces Control Cap by -4 (13 -> 9) and penalizes defense by +4
    let flanked_invalid = evaluate_multi_opponent_pool_split(
        &env,
        &MultiOpponentThreatContext {
            simultaneous_opponents: 2,
            in_chokepoint_or_wall_at_back: false,
            flanked_rear_or_blindside: true,
            elevation_diff_m: 0.0,
        },
        &[Triad::new(4, 11, 2)],
    );
    assert_eq!(flanked_invalid.flank_control_cap_penalty, 4);
    assert_eq!(flanked_invalid.flank_defender_delta_ext, 4);
    assert!(!flanked_invalid.allocation_valid);

    // Targeting Inanimate Objects / Locks / Barriers
    let padlock_hit = evaluate_object_targeting(
        ObjectTargetClass::SmallPrecisionTarget,
        MaterialClass::SheetSteel,
        6,
        7,
        2,
        None,
    );
    assert_eq!(padlock_hit.size_delta_ext, 4);
    assert!(padlock_hit.structural_damage >= 2);
    assert!(padlock_hit.destroyed_or_breached);

    let pistol_vs_vault = evaluate_object_targeting(
        ObjectTargetClass::HeavyFortifiedBarrier,
        MaterialClass::ArmorSteel,
        2,
        7,
        2,
        None,
    );
    assert!(pistol_vs_vault.deflected_or_bounced);
    assert_eq!(pistol_vs_vault.structural_damage, 0);
}

#[test]
fn test_expanded_firearms_bows_less_lethal_explosives_breaching_and_optics() {
    use satya_schema::MaterialClass;

    assert_eq!(CANONICAL_FIREARM_PRESETS.len(), 57);
    let m107 = lookup_firearm_preset("barrett_m107_50bmg").expect(".50 BMG preset exists");
    let m107_200 = evaluate_granular_firearm_ballistics(m107, 200.0);
    assert!(m107_200.base_armor_pen >= 10);
    assert!(m107_200.raw_ballistic_impact >= 11);

    let sub_300 =
        lookup_firearm_preset("honey_badger_300blk_sub").expect(".300 BLK subsonic exists");
    assert_eq!(sub_300.ammo.caliber_id, AmmoCaliberId::Blackout300Subsonic);
    assert_eq!(sub_300.muzzle_device, MuzzleDeviceType::SoundSuppressor);
    let sub_eval = evaluate_granular_firearm_ballistics(sub_300, 25.0);
    assert!(sub_eval.base_recoil_r <= 3);

    assert_eq!(canonical_shotgun_load_catalog().len(), 5);
    assert!(
        ShotgunLoadId::DragonsBreathIncendiary
            .spec()
            .causes_ignition_check
    );
    assert_eq!(
        ShotgunLoadId::BreacherFrangibleLockBuster.spec().base_pen,
        6
    );

    assert_eq!(canonical_non_firearm_weapon_catalog().len(), 6);
    assert!(
        NonFirearmWeaponId::CompoundBow70Lb
            .spec()
            .acoustic_stealth_mod_hea
            <= -10
    );

    // TASER blocked by NIJ IIIA vest (PR 4 >= 2) vs incapacitating unarmored botch
    let taser_vest = evaluate_less_lethal_exposure(LessLethalExposureInput {
        weapon: NonFirearmWeaponId::TaserCewDualProbe,
        target_armor_pr_ballistic: 4,
        target_sealed_goggles_or_respirator: false,
        attacker_net_successes: 2,
        defender_hlt_or_fit_c: 10,
        defender_save_n: 2,
        internal_mod: 0,
        defender_pairs: &[(4, 4), (4, 4)],
        gm_pair: (12, 12),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert!(taser_vest.mitigated_by_ppe_or_armor);
    assert!(!taser_vest.incapacitated_or_paralyzed);

    let taser_drop = evaluate_less_lethal_exposure(LessLethalExposureInput {
        weapon: NonFirearmWeaponId::TaserCewDualProbe,
        target_armor_pr_ballistic: 0,
        target_sealed_goggles_or_respirator: false,
        attacker_net_successes: 2,
        defender_hlt_or_fit_c: 10,
        defender_save_n: 2,
        internal_mod: 0,
        defender_pairs: &[(4, 4), (4, 4)],
        gm_pair: (12, 12),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert!(!taser_drop.mitigated_by_ppe_or_armor);
    assert!(taser_drop.incapacitated_or_paralyzed);
    assert_eq!(taser_drop.lock_or_stun_ticks, 20);
    assert_eq!(
        taser_drop.effect.to_condition_impact().triad_locked_zero,
        Triad::splat(true)
    );

    let oc_respirator = evaluate_less_lethal_exposure(LessLethalExposureInput {
        weapon: NonFirearmWeaponId::OcPepperSprayStream,
        target_armor_pr_ballistic: 0,
        target_sealed_goggles_or_respirator: true,
        attacker_net_successes: 2,
        defender_hlt_or_fit_c: 10,
        defender_save_n: 2,
        internal_mod: 0,
        defender_pairs: &[(3, 3), (3, 3)],
        gm_pair: (12, 12),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert!(oc_respirator.mitigated_by_ppe_or_armor);

    // Explosives, 1.5x indoor blast reflection, cover blocking & breaching
    assert_eq!(canonical_explosive_ordnance_catalog().len(), 7);
    let open_conc = evaluate_blast_and_fragmentation(
        ExplosiveOrdnanceId::Mk3A2ConcussionGrenade,
        2.0,
        false,
        false,
        0,
    );
    let indoor_conc = evaluate_blast_and_fragmentation(
        ExplosiveOrdnanceId::Mk3A2ConcussionGrenade,
        2.0,
        true,
        false,
        0,
    );
    assert!(indoor_conc.blast_overpressure_trauma > open_conc.blast_overpressure_trauma);
    assert!(indoor_conc.causes_eardrum_tinnitus);

    let frag_cover = evaluate_blast_and_fragmentation(
        ExplosiveOrdnanceId::M67FragmentationGrenade,
        3.0,
        false,
        false,
        6,
    );
    assert_eq!(frag_cover.frag_hit_count, 0);

    let flash_room = evaluate_blast_and_fragmentation(
        ExplosiveOrdnanceId::M84FlashbangStunGrenade,
        3.0,
        true,
        false,
        0,
    );
    assert_eq!(flash_room.blinded_ticks, 32);
    assert_eq!(flash_room.to_condition_impact().clock_freeze_ticks, 8);

    let shaped_ok = evaluate_explosive_breach(
        ExplosiveOrdnanceId::LinearShapedBreachingCharge,
        MaterialClass::ReinforcedConcrete,
        1,
        3.5,
        true,
    );
    assert!(shaped_ok.clean_breach_created);
    assert!(!shaped_ok.friendly_caught_in_backblast);
    assert_eq!(shaped_ok.interior_defender_stun_ticks, 12);

    let c4_close = evaluate_explosive_breach(
        ExplosiveOrdnanceId::C4SemtexBlock500g,
        MaterialClass::ArmorSteel,
        1,
        5.0,
        false,
    );
    assert!(c4_close.clean_breach_created);
    assert!(c4_close.friendly_caught_in_backblast);

    assert_eq!(canonical_tactical_optics_gear_catalog().len(), 8);
    assert_eq!(
        TacticalOpticOrGearId::from_code_str("OPTIC_2035_BALLISTIC_AI"),
        Some(TacticalOpticOrGearId::SmartBallisticComputerScope2035)
    );
}

#[test]
fn test_melee_posture_measure_reach_exposure_and_reflex_openings() {
    // 1. Stature + KIN + Weapon Effective Reach: 1.95 m (KIN 12) unarmed boxer out-reaches 1.60 m (KIN 10) unarmed boxer by +2,
    //    while a shorter fighter's Kick (tier 2) matches the tall boxer's Punch (R_eff = 3), and a Reach-2 Baton out-reaches both Punches.
    let tall_punch = compute_effective_melee_reach(EffectiveReachInput {
        hgt_m: 1.95,
        kin: 12,
        weapon_or_tech_reach_tier: 1,
        elevation_diff_m: 0.0,
    });
    let short_punch = compute_effective_melee_reach(EffectiveReachInput {
        hgt_m: 1.60,
        kin: 10,
        weapon_or_tech_reach_tier: 1,
        elevation_diff_m: 0.0,
    });
    let short_kick = compute_effective_melee_reach(EffectiveReachInput {
        hgt_m: 1.60,
        kin: 10,
        weapon_or_tech_reach_tier: 2,
        elevation_diff_m: 0.0,
    });
    let baton_avg = compute_effective_melee_reach(EffectiveReachInput {
        hgt_m: 1.75,
        kin: 10,
        weapon_or_tech_reach_tier: 2,
        elevation_diff_m: 0.0,
    });
    assert_eq!(tall_punch.effective_reach_index, 3);
    assert_eq!(short_punch.effective_reach_index, 1);
    assert_eq!(short_kick.effective_reach_index, 3);
    assert_eq!(baton_avg.effective_reach_index, 4);

    // Partial Tempo mitigation never erases a Keep-Out spear to 0
    assert_eq!(
        compute_reach_and_clinch_delta_ext(1, 4, false, 18, 8, true),
        3
    );

    // 2. OuterEdge Reach Blitz Stop-Hit vs. shorter Kick matching OuterEdge vs. Measured Engage
    let short_env = compute_tactical_pool(&TacticalPoolParams {
        chars: CharacterCharacteristics {
            spd: 13,
            kin: 10,
            for_stat: 10,
            hgt_m: 1.60,
            ..Default::default()
        },
        skill_c: 12,
        skill_n: 4,
        ..Default::default()
    });
    let tall_env = compute_tactical_pool(&TacticalPoolParams {
        chars: CharacterCharacteristics {
            spd: 12,
            kin: 12,
            for_stat: 12,
            hgt_m: 1.95,
            ..Default::default()
        },
        skill_c: 12,
        skill_n: 4,
        ..Default::default()
    });

    // Short boxer blitzing with Punch from OuterEdge triggers ReachBlitzStopHit & awards Clean Counter-Opening
    let blitz_beat = resolve_melee_engagement_beat(&MeleeEngagementBeatParams {
        measure: MeasureBand::OuterEdge,
        attacker_ground_role: GroundRole::Standing,
        attacker_opening: OpeningTier::None,
        attacker_net_successes: 1,
        defender_cornered: false,
        attacker: MeleeBeatCombatant {
            envelope: short_env.clone(),
            posture: CombatPostureMode::Aggressive,
            technique: CombatTechniqueId::Punch,
            alloc: Triad::new(8, 7, 9),
            skill_level_n: 4,
            hgt_m: 1.60,
            ..Default::default()
        },
        defender: MeleeBeatCombatant {
            envelope: tall_env.clone(),
            posture: CombatPostureMode::Neutral,
            technique: CombatTechniqueId::Parry,
            alloc: Triad::new(7, 10, 7),
            skill_level_n: 4,
            hgt_m: 1.95,
            ..Default::default()
        },
    });
    assert!(blitz_beat.exchange.reach_blitz_triggered);
    assert_eq!(
        blitz_beat.exchange.reflex_counter_trigger,
        Some(ReflexCounterTrigger::ReachBlitzStopHit)
    );
    assert_eq!(blitz_beat.defender_counter_opening, OpeningTier::Clean);

    // Short fighter throwing Kick at OuterEdge matches tall boxer's Punch reach (3 == 3): NO ReachBlitzStopHit!
    let kick_at_edge = resolve_melee_engagement_beat(&MeleeEngagementBeatParams {
        measure: MeasureBand::OuterEdge,
        attacker_ground_role: GroundRole::Standing,
        attacker_opening: OpeningTier::Minor,
        attacker_net_successes: 1,
        defender_cornered: false,
        attacker: MeleeBeatCombatant {
            envelope: short_env.clone(),
            posture: CombatPostureMode::Neutral,
            technique: CombatTechniqueId::Kick,
            alloc: Triad::new(8, 8, 8),
            skill_level_n: 4,
            hgt_m: 1.60,
            ..Default::default()
        },
        defender: MeleeBeatCombatant {
            envelope: tall_env.clone(),
            posture: CombatPostureMode::Neutral,
            technique: CombatTechniqueId::Parry,
            alloc: Triad::new(7, 10, 7),
            skill_level_n: 4,
            hgt_m: 1.95,
            ..Default::default()
        },
    });
    assert!(!kick_at_edge.exchange.reach_blitz_triggered);

    // Measured Engage footwork closes OuterEdge -> Pocket cleanly with Minor/Clean Opening
    let engage = resolve_engagement_contest(EngagementContestParams {
        direction: EngagementDirection::Engage,
        current_measure: MeasureBand::OuterEdge,
        attacker_triad: Triad::new(11, 10, 3),
        defender_triad: Triad::new(8, 9, 7),
        attacker_posture: CombatPostureMode::Neutral,
        defender_posture: CombatPostureMode::Neutral,
        attacker_reach_index: 1,
        defender_reach_index: 3,
        defender_has_keep_out_weapon: false,
        defender_cornered: false,
        attacker_net_successes: 2,
    });
    assert!(engage.shifted);
    assert_eq!(engage.new_measure, MeasureBand::Pocket);
    assert_eq!(engage.opening_earned, OpeningTier::Clean);

    // 3. Naked Aggressive Kick vs. Neutral Defender: heavy Commitment Exposure + NakedAttackCounter on miss or graze
    let naked_kick_graze = resolve_melee_engagement_beat(&MeleeEngagementBeatParams {
        measure: MeasureBand::Pocket,
        attacker_ground_role: GroundRole::Standing,
        attacker_opening: OpeningTier::None,
        attacker_net_successes: 1,
        defender_cornered: false,
        attacker: MeleeBeatCombatant {
            envelope: short_env.clone(),
            posture: CombatPostureMode::Aggressive,
            technique: CombatTechniqueId::Kick,
            alloc: Triad::new(8, 4, 12),
            skill_level_n: 4,
            hgt_m: 1.75,
            ..Default::default()
        },
        defender: MeleeBeatCombatant {
            envelope: tall_env.clone(),
            posture: CombatPostureMode::Neutral,
            technique: CombatTechniqueId::Parry,
            alloc: Triad::new(8, 11, 5),
            skill_level_n: 4,
            hgt_m: 1.75,
            ..Default::default()
        },
    });
    assert!(naked_kick_graze.attacker_resolution.commitment_exposure >= 8);
    assert_eq!(naked_kick_graze.attacker_resolution.post_action_guard, 0);
    assert!(naked_kick_graze.exchange.reflex_counter_triggered);
    assert_eq!(
        naked_kick_graze.exchange.reflex_counter_trigger,
        Some(ReflexCounterTrigger::NakedAttackCounter)
    );
    assert_eq!(naked_kick_graze.defender_counter_opening, OpeningTier::Minor);

    // 4. Probe (Base TC 5, 0 Exertion in Neutral) -> Clean Opening -> Reflex Cash-In (TC_decide=0, -2 TC, -4 delta_ext, halved Exposure)
    let probe_beat = resolve_melee_engagement_beat(&MeleeEngagementBeatParams {
        measure: MeasureBand::Pocket,
        attacker_ground_role: GroundRole::Standing,
        attacker_opening: OpeningTier::None,
        attacker_net_successes: 2,
        defender_cornered: false,
        attacker: MeleeBeatCombatant {
            envelope: short_env.clone(),
            posture: CombatPostureMode::Neutral,
            technique: CombatTechniqueId::Probe,
            alloc: Triad::new(9, 10, 2),
            skill_level_n: 4,
            hgt_m: 1.75,
            ..Default::default()
        },
        defender: MeleeBeatCombatant {
            envelope: tall_env.clone(),
            posture: CombatPostureMode::Defensive,
            technique: CombatTechniqueId::Block,
            alloc: Triad::new(6, 10, 8),
            skill_level_n: 4,
            hgt_m: 1.75,
            ..Default::default()
        },
    });
    assert_eq!(probe_beat.attacker_resolution.action_cost.base_total_tc, 5);
    assert_eq!(probe_beat.attacker_exertion_delta, 0);
    assert_eq!(probe_beat.attacker_next_opening, OpeningTier::Clean);

    let naked_punch = evaluate_technique_with_triad(&TechniqueTriadEvalParams {
        technique: CombatTechniqueId::Punch,
        domain: CombatDomain::UnarmedMartialArts,
        envelope: short_env.clone(),
        alloc: Triad::new(8, 8, 8),
        skill_level_n: 4,
        opening_tier: OpeningTier::None,
        is_against_poised_opponent: true,
        ..Default::default()
    });
    let cash_in_punch = evaluate_technique_with_triad(&TechniqueTriadEvalParams {
        technique: CombatTechniqueId::Punch,
        domain: CombatDomain::UnarmedMartialArts,
        envelope: short_env,
        alloc: Triad::new(8, 8, 8),
        skill_level_n: 4,
        opening_tier: OpeningTier::Clean,
        is_against_poised_opponent: true,
        ..Default::default()
    });
    assert_eq!(cash_in_punch.action_cost.effective_tc_decide, 0);
    assert_eq!(cash_in_punch.effective_tc, naked_punch.effective_tc - 2);
    assert_eq!(cash_in_punch.technique_delta_ext, -4);
    assert!(cash_in_punch.commitment_exposure < naked_punch.commitment_exposure);

    // 5. Defensive Posture exertion recovery & Cornered Disengage block
    let def_beat = resolve_melee_engagement_beat(&MeleeEngagementBeatParams {
        measure: MeasureBand::Pocket,
        attacker_ground_role: GroundRole::Standing,
        attacker_opening: OpeningTier::None,
        attacker_net_successes: 0,
        defender_cornered: true,
        attacker: MeleeBeatCombatant {
            envelope: tall_env.clone(),
            posture: CombatPostureMode::Aggressive,
            technique: CombatTechniqueId::Punch,
            alloc: Triad::new(6, 7, 11),
            skill_level_n: 4,
            ..Default::default()
        },
        defender: MeleeBeatCombatant {
            envelope: tall_env,
            posture: CombatPostureMode::Defensive,
            technique: CombatTechniqueId::Parry,
            alloc: Triad::new(7, 11, 6),
            skill_level_n: 4,
            ..Default::default()
        },
    });
    assert_eq!(def_beat.exchange.defender_exertion_recovered, 1);
    assert_eq!(def_beat.defender_exertion_delta, -1);

    let cornered_disengage = resolve_engagement_contest(EngagementContestParams {
        direction: EngagementDirection::Disengage,
        current_measure: MeasureBand::Pocket,
        attacker_triad: Triad::new(12, 10, 2),
        defender_triad: Triad::new(6, 6, 6),
        attacker_posture: CombatPostureMode::Disengaging,
        defender_posture: CombatPostureMode::Aggressive,
        attacker_reach_index: 2,
        defender_reach_index: 2,
        defender_has_keep_out_weapon: false,
        defender_cornered: true,
        attacker_net_successes: 3,
    });
    assert!(!cornered_disengage.shifted);
    assert_eq!(cornered_disengage.cornered_evasion_penalty, 2);

    // 6. Morale <-> Posture Gating
    assert!(CombatPostureMode::Aggressive.is_allowed_under_morale(MoraleState::Rage));
    assert!(!CombatPostureMode::Neutral.is_allowed_under_morale(MoraleState::Rage));
    assert!(!CombatPostureMode::Aggressive.is_allowed_under_morale(MoraleState::Wavering));
    assert!(CombatPostureMode::Defensive.is_allowed_under_morale(MoraleState::Broken));
    assert!(!CombatPostureMode::Neutral.is_allowed_under_morale(MoraleState::Broken));
    assert!(CombatPostureMode::Disengaging.is_allowed_under_morale(MoraleState::Panic));
    assert!(!CombatPostureMode::Defensive.is_allowed_under_morale(MoraleState::Panic));
}

#[test]
fn test_martial_style_curricula_and_ground_position_ladder() {
    assert_eq!(canonical_martial_styles().len(), 17);

    // 1. Range-constrained technique legality: Kick disallowed in Clinch & Ground; HeadButt/Lock disallowed in Pocket;
    //    Bottom of GroundDominant (Mount/Back Control) blocks offensive strikes/locks until Escape downgrades position.
    let kick_clinch = evaluate_technique_measure_legality(TechniqueMeasureLegalityInput {
        technique: CombatTechniqueId::Kick,
        measure: MeasureBand::Clinch,
        ..Default::default()
    });
    assert!(!kick_clinch.legal);

    let lock_pocket = evaluate_technique_measure_legality(TechniqueMeasureLegalityInput {
        technique: CombatTechniqueId::Lock,
        measure: MeasureBand::Pocket,
        ..Default::default()
    });
    assert!(!lock_pocket.legal);

    let lock_under_mount = evaluate_technique_measure_legality(TechniqueMeasureLegalityInput {
        technique: CombatTechniqueId::Lock,
        measure: MeasureBand::GroundDominant,
        ground_role: GroundRole::Bottom,
        ..Default::default()
    });
    assert!(!lock_under_mount.legal);

    let top_mount = evaluate_technique_measure_legality(TechniqueMeasureLegalityInput {
        technique: CombatTechniqueId::Lock,
        measure: MeasureBand::GroundDominant,
        ground_role: GroundRole::Top,
        ..Default::default()
    });
    assert!(top_mount.legal);
    assert!(top_mount.persistent_clean_opening);
    assert_eq!(top_mount.positional_delta_ext, -4);

    // 2. Martial Style curricula & skill level (N) gates:
    //    - Wrestling N=2 unlocks Throw, improvises Kick (+4 delta_ext), and locks Lock (technical gate)
    let wrest_throw = evaluate_technique_skill_access(
        MartialStyleId::WrestlingFolkstyleGreco,
        2,
        CombatTechniqueId::Throw,
    );
    assert_eq!(wrest_throw.status, TechniqueAccessStatus::Unlocked);

    let wrest_kick = evaluate_technique_skill_access(
        MartialStyleId::WrestlingFolkstyleGreco,
        2,
        CombatTechniqueId::Kick,
    );
    assert_eq!(wrest_kick.status, TechniqueAccessStatus::ImprovisedPenalty);
    assert_eq!(wrest_kick.delta_ext_penalty, 4);

    let wrest_lock = evaluate_technique_skill_access(
        MartialStyleId::WrestlingFolkstyleGreco,
        2,
        CombatTechniqueId::Lock,
    );
    assert_eq!(wrest_lock.status, TechniqueAccessStatus::LockedRequiresTraining);
    assert!(!wrest_lock.allowed);

    //    - N=1 Boxer cannot Parry or Throw; N=2 Boxer unlocks Parry
    let box1_parry = evaluate_technique_skill_access(
        MartialStyleId::Boxing,
        1,
        CombatTechniqueId::Parry,
    );
    assert_eq!(box1_parry.status, TechniqueAccessStatus::LockedRequiresTraining);
    let box2_parry = evaluate_technique_skill_access(
        MartialStyleId::Boxing,
        2,
        CombatTechniqueId::Parry,
    );
    assert_eq!(box2_parry.status, TechniqueAccessStatus::Unlocked);

    //    - Cross-training union: Boxing N=3 + BJJ N=2 unlocks both Boxing Trap and BJJ Lock
    let cross = [(MartialStyleId::Boxing, 2), (MartialStyleId::BrazilianJiuJitsu, 2)];
    assert_eq!(
        evaluate_cross_trained_technique_access(&cross, CombatTechniqueId::Trap).status,
        TechniqueAccessStatus::Unlocked
    );
    assert_eq!(
        evaluate_cross_trained_technique_access(&cross, CombatTechniqueId::Lock).status,
        TechniqueAccessStatus::Unlocked
    );

    // 3. Ground training Prone Tempo Cap waiver: BJJ / Silat Harimau-Buaya / Dumog waive on GroundNeutral/GroundAdvantage;
    //    Karate, Kali/Eskrima, and Upright Silat do not
    assert!(style_waives_prone_tempo_penalty(
        MartialStyleId::BrazilianJiuJitsu,
        MeasureBand::GroundNeutral
    ));
    assert!(style_waives_prone_tempo_penalty(
        MartialStyleId::SilatHarimauBuaya,
        MeasureBand::GroundAdvantage
    ));
    assert!(style_waives_prone_tempo_penalty(
        MartialStyleId::DumogFilipinoGrappling,
        MeasureBand::GroundNeutral
    ));
    assert!(!style_waives_prone_tempo_penalty(
        MartialStyleId::KaliEskrimaFma,
        MeasureBand::GroundNeutral
    ));
    assert!(!style_waives_prone_tempo_penalty(
        MartialStyleId::SilatUpright,
        MeasureBand::GroundNeutral
    ));
    assert!(!style_waives_prone_tempo_penalty(
        MartialStyleId::KarateTaekwondo,
        MeasureBand::GroundNeutral
    ));
    assert!(!style_waives_prone_tempo_penalty(
        MartialStyleId::BrazilianJiuJitsu,
        MeasureBand::GroundDominant
    ));
}

#[test]
fn test_pillar_style_builder_presets_and_day1_unlocks() {
    use std::collections::BTreeMap;

    // 1. Every one of the 16 canonical presets must compile cleanly via build_martial_style
    //    and match its static MARTIAL_STYLE_CURRICULA entry identically.
    for preset in MartialStyleId::ALL {
        let def = preset.to_definition();
        let compiled = build_martial_style(&def);
        assert!(
            compiled.valid,
            "Preset {:?} failed style builder validation: {:?}",
            preset, compiled.violations
        );
        let static_spec = preset.spec();
        assert_eq!(compiled.ground_trained, static_spec.ground_trained);
        assert_eq!(
            compiled.trained_weapon_families.as_slice(),
            static_spec.weapon_families,
            "Weapon families mismatch for {preset:?}"
        );
        assert_eq!(
            compiled.weapon_balance_focus.as_slice(),
            static_spec.weapon_balance_focus,
            "Weapon balance focus mismatch for {preset:?}"
        );
        assert_eq!(
            compiled.broad_family_mastery_at_n3,
            static_spec.broad_family_mastery_at_n3,
            "Broad family mastery flag mismatch for {preset:?}"
        );
        let compiled_map: BTreeMap<CombatTechniqueId, usize> =
            compiled.techniques.iter().copied().collect();
        let static_map: BTreeMap<CombatTechniqueId, usize> =
            static_spec.techniques.iter().copied().collect();
        assert_eq!(
            compiled_map, static_map,
            "Techniques mismatch between builder and static curriculum for {preset:?}"
        );
    }

    // 2. Day-1 (N=1) unlocks reflect authentic art baselines:
    //    - Fencing (Weapons-Only): Thrust + Parry @ N=1
    assert_eq!(
        evaluate_technique_skill_access(
            MartialStyleId::FencingClassicalSport,
            1,
            CombatTechniqueId::Parry
        )
        .status,
        TechniqueAccessStatus::Unlocked
    );
    assert_eq!(
        evaluate_technique_skill_access(
            MartialStyleId::FencingClassicalSport,
            1,
            CombatTechniqueId::Thrust
        )
        .status,
        TechniqueAccessStatus::Unlocked
    );
    //    - Judo: Throw @ N=1
    assert_eq!(
        evaluate_technique_skill_access(MartialStyleId::JudoSambo, 1, CombatTechniqueId::Throw)
            .status,
        TechniqueAccessStatus::Unlocked
    );
    //    - Kali/Eskrima & Upright Silat: Armed Thrust/Swing/Parry @ N=1 without ground fighting
    for style in [MartialStyleId::KaliEskrimaFma, MartialStyleId::SilatUpright] {
        assert!(!style.spec().ground_trained);
        assert_eq!(
            evaluate_technique_skill_access(style, 1, CombatTechniqueId::Swing).status,
            TechniqueAccessStatus::Unlocked
        );
        assert_eq!(
            evaluate_technique_skill_access(style, 1, CombatTechniqueId::Thrust).status,
            TechniqueAccessStatus::Unlocked
        );
    }

    // 3. Custom Style Builder: valid custom upright Silat + pillar_skills + duplicate/armed validation checks
    let custom_upright_silat = MartialStyleDefinition {
        id: "silat_cimande_custom".to_string(),
        name: "Custom Silat Cimande".to_string(),
        governing_skill_id: "hand_striking".to_string(),
        primary_pillars: vec![StylePillarId::HandStriking, StylePillarId::ArmedWeaponry],
        secondary_pillars: vec![StylePillarId::TrappingAndCounters],
        tertiary_pillars: Vec::new(),
        weapon_families: vec![
            WeaponErgonomicFamily::ShortBlades,
            WeaponErgonomicFamily::PolearmsAndStaves,
        ],
        weapon_balance_focus: vec![(
            WeaponErgonomicFamily::PolearmsAndStaves,
            WeaponBalanceProfile::Neutral,
        )],
        broad_family_mastery_at_n3: true,
        signature_n1_promotions: Vec::new(),
        excluded_techniques: Vec::new(),
    };
    let compiled_custom = build_martial_style(&custom_upright_silat);
    assert!(compiled_custom.valid);
    assert!(!compiled_custom.ground_trained);
    assert_eq!(compiled_custom.budget_points, 9);
    assert_eq!(
        compiled_custom
            .pillar_skills
            .iter()
            .map(|slot| slot.skill_id.as_str())
            .collect::<Vec<_>>(),
        vec!["hand_striking", "armed_melee_weaponry", "trapping_and_counters"]
    );

    let duplicate_pillar = MartialStyleDefinition {
        governing_skill_id: "hand_striking".to_string(),
        primary_pillars: vec![StylePillarId::HandStriking],
        secondary_pillars: vec![StylePillarId::HandStriking],
        ..Default::default()
    };
    assert!(!build_martial_style(&duplicate_pillar).valid);

    let missing_armed_pillar = MartialStyleDefinition {
        primary_pillars: vec![StylePillarId::HandStriking],
        weapon_families: vec![WeaponErgonomicFamily::OneHandedSwords],
        ..Default::default()
    };
    assert!(!build_martial_style(&missing_armed_pillar).valid);
}

#[test]
fn test_weapon_ergonomic_families_grips_mode_legality_and_armed_counter() {
    // 1. Ergonomic transfer matrix: Sabre <-> Katana = Cousin; RattanStick <-> 1H Mace = Cousin; Katana <-> Sledge = Foreign
    let kendo_fams = MartialStyleId::KendoKenjutsu.spec().weapon_families;
    let sabre_fam = evaluate_weapon_family_familiarity(kendo_fams, WeaponErgonomicFamily::OneHandedSwords);
    assert_eq!(sabre_fam.status, WeaponFamiliarityStatus::ErgonomicCousin);
    assert_eq!((sabre_fam.delta_ext_penalty, sabre_fam.tc_act_penalty), (2, 1));

    let sledge_fam =
        evaluate_weapon_family_familiarity(kendo_fams, WeaponErgonomicFamily::TwoHandedHeavyHafted);
    assert_eq!(sledge_fam.status, WeaponFamiliarityStatus::Foreign);
    assert_eq!(
        (
            sledge_fam.delta_ext_penalty,
            sledge_fam.tc_decide_penalty,
            sledge_fam.exposure_penalty
        ),
        (4, 2, 1)
    );

    let kali_fams = MartialStyleId::KaliEskrimaFma.spec().weapon_families;
    let mace_fam = evaluate_weapon_family_familiarity(kali_fams, WeaponErgonomicFamily::OneHandedHafted);
    assert_eq!(mace_fam.status, WeaponFamiliarityStatus::ErgonomicCousin);

    // 2. Hand-and-a-half ("Bastard") & Half-Sword / Ricasso Grip modes
    let katana_1h = MeleeWeaponId::KatanaLongsword
        .spec()
        .resolve_for_grip(Some(WeaponGripMode::OneHanded))
        .expect("Katana supports katate-uchi 1H grip");
    assert_eq!(katana_1h.family, WeaponErgonomicFamily::OneHandedSwords);
    assert!((katana_1h.pow_multiplier - 1.05).abs() < 1e-6);
    assert_eq!(katana_1h.base_tc, 10);
    assert_eq!(katana_1h.guard_bonus, 1);

    let bastard_half = MeleeWeaponId::BastardLongswordRicasso
        .spec()
        .resolve_for_grip(Some(WeaponGripMode::HalfSwordRicasso))
        .expect("Bastard longsword supports HalfSwordRicasso");
    assert_eq!((bastard_half.min_reach, bastard_half.max_reach), (1, 2));
    assert_eq!(
        bastard_half.thrust_mode.expect("thrust mode").damage_type,
        WeaponDamageType::IcepickOrFlechette
    );
    assert_eq!(bastard_half.thrust_mode.expect("thrust").base_pen, 4);
    assert_eq!(
        bastard_half.swing_mode.expect("swing mordhau").damage_type,
        WeaponDamageType::Blunt
    );
    assert_eq!(bastard_half.trap_bind_bonus, 3);

    // 3. Weapon Attack-Mode Legality: Karambit cannot Thrust (+2 Trap bonus); Rapier/Stiletto cannot Swing
    let env = compute_tactical_pool(&TacticalPoolParams {
        chars: CharacterCharacteristics {
            spd: 12,
            for_stat: 11,
            kin: 13,
            dex: 13,
            ..Default::default()
        },
        skill_c: 13,
        skill_n: 3,
        ..Default::default()
    });
    let b = env.neutral_baseline_b;

    let karambit_thrust = evaluate_technique_with_triad(&TechniqueTriadEvalParams {
        technique: CombatTechniqueId::Thrust,
        domain: CombatDomain::ArmedMelee,
        envelope: env.clone(),
        alloc: Triad::new(b, b, b),
        skill_level_n: 3,
        martial_style: Some(MartialStyleId::SilatUpright),
        weapon_id: Some(MeleeWeaponId::KarambitCurvedClaw),
        ..Default::default()
    });
    assert!(!karambit_thrust.valid);

    let karambit_swing = evaluate_technique_with_triad(&TechniqueTriadEvalParams {
        technique: CombatTechniqueId::Swing,
        domain: CombatDomain::ArmedMelee,
        envelope: env.clone(),
        alloc: Triad::new(b, b, b),
        skill_level_n: 3,
        martial_style: Some(MartialStyleId::SilatUpright),
        weapon_id: Some(MeleeWeaponId::KarambitCurvedClaw),
        ..Default::default()
    });
    assert!(karambit_swing.valid);
    assert_eq!(karambit_swing.active_damage_type, Some(WeaponDamageType::Cutting));
    assert_eq!(karambit_swing.weapon_trap_bind_bonus, 2);
    assert_eq!(karambit_swing.weapon_disarm_bonus, 1);

    let rapier_swing = evaluate_technique_with_triad(&TechniqueTriadEvalParams {
        technique: CombatTechniqueId::Swing,
        domain: CombatDomain::ArmedMelee,
        envelope: env.clone(),
        alloc: Triad::new(b, b, b),
        skill_level_n: 3,
        martial_style: Some(MartialStyleId::FencingClassicalSport),
        weapon_id: Some(MeleeWeaponId::RapierFoilEpee),
        ..Default::default()
    });
    assert!(!rapier_swing.valid);

    // 4. Armed Counter breaks an incoming Bind (Trap) / Disarm and earns Clean Reversal Opening
    let att_trap = evaluate_technique_with_triad(&TechniqueTriadEvalParams {
        technique: CombatTechniqueId::Trap,
        domain: CombatDomain::ArmedMelee,
        envelope: env.clone(),
        alloc: Triad::new(b - 1, b + 1, b),
        skill_level_n: 3,
        martial_style: Some(MartialStyleId::HemaLongswordRingen),
        weapon_id: Some(MeleeWeaponId::BastardLongswordRicasso),
        ..Default::default()
    });
    let def_counter = evaluate_technique_with_triad(&TechniqueTriadEvalParams {
        technique: CombatTechniqueId::Counter,
        domain: CombatDomain::ArmedMelee,
        envelope: env,
        alloc: Triad::new(b + 1, b + 1, b - 2),
        skill_level_n: 3,
        martial_style: Some(MartialStyleId::FencingClassicalSport),
        weapon_id: Some(MeleeWeaponId::SabreArmingSword),
        ..Default::default()
    });
    let ex = resolve_technique_exchange(
        &att_trap,
        &def_counter,
        &TechniqueExchangeContext {
            attacker_net_successes: 1,
            ..Default::default()
        },
    );
    assert!(ex.defender_counter_reversal_succeeded);
    assert!(!ex.target_trapped_or_grabbed);
    assert_eq!(ex.counter_opening_awarded, OpeningTier::Clean);
}

#[test]
fn test_weapon_balance_profiles_and_4tier_familiarity() {
    use WeaponBalanceProfile as B;
    use WeaponErgonomicFamily as F;

    // 1. Narrow Sport Fencer (FencingSabre: Slasher focus, broad_family_mastery_at_n3 = false)
    //    vs Foil (Thruster) incurs BalanceShift (+1 Δ_ext, 0 TC_act) even at N=3;
    //    FencingClassicalSport (Thruster focus) vs Sabre (Slasher) also incurs BalanceShift.
    let sabre_spec = MartialStyleId::FencingSabre.spec();
    assert!(!sabre_spec.broad_family_mastery_at_n3);
    let sabre_with_sabre = evaluate_weapon_familiarity(
        sabre_spec.weapon_families,
        sabre_spec.weapon_balance_focus,
        sabre_spec.broad_family_mastery_at_n3,
        1,
        F::OneHandedSwords,
        B::Slasher,
    );
    assert_eq!(sabre_with_sabre.status, WeaponFamiliarityStatus::Trained);

    let sabre_with_foil_n3 = evaluate_weapon_familiarity(
        sabre_spec.weapon_families,
        sabre_spec.weapon_balance_focus,
        sabre_spec.broad_family_mastery_at_n3,
        3,
        F::OneHandedSwords,
        B::Thruster,
    );
    assert_eq!(
        sabre_with_foil_n3.status,
        WeaponFamiliarityStatus::BalanceShift
    );
    assert_eq!(
        (
            sabre_with_foil_n3.delta_ext_penalty,
            sabre_with_foil_n3.tc_act_penalty,
            sabre_with_foil_n3.tc_decide_penalty
        ),
        (1, 0, 0)
    );

    // 2. Broad-family art (KaliEskrimaFma: HybridCutThrust focus, broad_family_mastery_at_n3 = true)
    //    At N=1: Kris (Hybrid) is Trained; Kampilan/Bolo (Chopper) incurs BalanceShift (+1 Δ_ext, +1 TC_act).
    //    At N=3: BalanceShift is waived across OneHandedSwords!
    let kali_spec = MartialStyleId::KaliEskrimaFma.spec();
    let kali_n1_kris = evaluate_weapon_familiarity(
        kali_spec.weapon_families,
        kali_spec.weapon_balance_focus,
        kali_spec.broad_family_mastery_at_n3,
        1,
        MeleeWeaponId::KrisKerisWaveBlade.spec().family,
        MeleeWeaponId::KrisKerisWaveBlade.spec().balance_profile,
    );
    assert_eq!(kali_n1_kris.status, WeaponFamiliarityStatus::Trained);

    let kali_n1_kampilan = evaluate_weapon_familiarity(
        kali_spec.weapon_families,
        kali_spec.weapon_balance_focus,
        kali_spec.broad_family_mastery_at_n3,
        1,
        MeleeWeaponId::FalchionDadaoKampilan.spec().family,
        MeleeWeaponId::FalchionDadaoKampilan.spec().balance_profile,
    );
    assert_eq!(kali_n1_kampilan.status, WeaponFamiliarityStatus::BalanceShift);
    assert_eq!(
        (
            kali_n1_kampilan.delta_ext_penalty,
            kali_n1_kampilan.tc_act_penalty
        ),
        (1, 1)
    );

    let kali_n3_kampilan = evaluate_weapon_familiarity(
        kali_spec.weapon_families,
        kali_spec.weapon_balance_focus,
        kali_spec.broad_family_mastery_at_n3,
        3,
        MeleeWeaponId::FalchionDadaoKampilan.spec().family,
        MeleeWeaponId::FalchionDadaoKampilan.spec().balance_profile,
    );
    assert_eq!(kali_n3_kampilan.status, WeaponFamiliarityStatus::Trained);
    assert_eq!(
        (
            kali_n3_kampilan.delta_ext_penalty,
            kali_n3_kampilan.tc_act_penalty
        ),
        (0, 0)
    );

    // 3. SilatUpright PolearmsAndStaves (Neutral staff focus):
    //    N=1 Spear (Thruster) -> BalanceShift (+1, 0); N=1 Naginata (Chopper) -> (+1, +1); N=3 -> Trained!
    let silat_spec = MartialStyleId::SilatUpright.spec();
    let silat_n1_spear = evaluate_weapon_familiarity(
        silat_spec.weapon_families,
        silat_spec.weapon_balance_focus,
        silat_spec.broad_family_mastery_at_n3,
        1,
        MeleeWeaponId::SpearLongThrust.spec().family,
        MeleeWeaponId::SpearLongThrust.spec().balance_profile,
    );
    assert_eq!(silat_n1_spear.status, WeaponFamiliarityStatus::BalanceShift);
    assert_eq!(
        (silat_n1_spear.delta_ext_penalty, silat_n1_spear.tc_act_penalty),
        (1, 0)
    );

    let silat_n1_naginata = evaluate_weapon_familiarity(
        silat_spec.weapon_families,
        silat_spec.weapon_balance_focus,
        silat_spec.broad_family_mastery_at_n3,
        1,
        MeleeWeaponId::NaginataPoleaxeHalberd.spec().family,
        MeleeWeaponId::NaginataPoleaxeHalberd.spec().balance_profile,
    );
    assert_eq!(
        silat_n1_naginata.status,
        WeaponFamiliarityStatus::BalanceShift
    );
    assert_eq!(
        (
            silat_n1_naginata.delta_ext_penalty,
            silat_n1_naginata.tc_act_penalty
        ),
        (1, 1)
    );

    let silat_n3_naginata = evaluate_weapon_familiarity(
        silat_spec.weapon_families,
        silat_spec.weapon_balance_focus,
        silat_spec.broad_family_mastery_at_n3,
        3,
        MeleeWeaponId::NaginataPoleaxeHalberd.spec().family,
        MeleeWeaponId::NaginataPoleaxeHalberd.spec().balance_profile,
    );
    assert_eq!(silat_n3_naginata.status, WeaponFamiliarityStatus::Trained);

    // 4. Grip modes preserve or shift balance profiles cleanly:
    //    - Falchion/Dadao/Kampilan supports 2H brace (TwoHandedSwords, +0.15 POW, +1 Guard, Chopper)
    //    - HalfSwordRicasso shifts balance profile to Thruster
    let kampilan_2h = MeleeWeaponId::FalchionDadaoKampilan
        .spec()
        .resolve_for_grip(Some(WeaponGripMode::TwoHanded))
        .expect("Falchion/Dadao/Kampilan supports 2H grip");
    assert_eq!(kampilan_2h.family, F::TwoHandedSwords);
    assert_eq!(kampilan_2h.balance_profile, B::Chopper);
    assert!((kampilan_2h.pow_multiplier - 1.50).abs() < 1e-6);
    assert_eq!(kampilan_2h.guard_bonus, 2);

    let half_sword = MeleeWeaponId::BastardLongswordRicasso
        .spec()
        .resolve_for_grip(Some(WeaponGripMode::HalfSwordRicasso))
        .expect("Bastard longsword supports HalfSwordRicasso");
    assert_eq!(half_sword.balance_profile, B::Thruster);
}
