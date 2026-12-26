//! Cross-crate TTRPG integration tests spanning core, character, survival, combat, and tech.

use crate::*;

#[test]
fn test_mateo_vs_sgt_vance_firefight_suppression_walkthrough() {
    let mateo_ranged = evaluate_ranged_recoil_and_suppression(8, 8, false, true);
    assert!(mateo_ranged.recoil_fully_braced);
    assert_eq!(
        (
            mateo_ranged.unbraced_dispersion_delta_ext,
            mateo_ranged.suppression_morale_delta
        ),
        (0, 4)
    );

    // Vance scores 2 successes vs 1 GM success (net margin +1 -> holds Steady per §9.1 & §3.4)
    let vance_morale = evaluate_combat_morale_roll(&CombatMoraleRollInput {
        dis: 14,
        delta_mot: 0,
        delta_int: 0,
        delta_morale: mateo_ranged.suppression_morale_delta,
        is_veteran_or_sere: true,
        cuf_n: None,
        current_morale: MoraleState::Steady,
        player_pairs: &[(10, 9), (12, 13)],
        gm_pair: (8, 14),
    });
    assert_eq!(vance_morale.new_morale, MoraleState::Steady);

    // CleanSuccess with net_signed_margin >= +2 rallies +1 step toward High (§3.4)
    let vance_rally = evaluate_combat_morale_roll(&CombatMoraleRollInput {
        dis: 14,
        delta_mot: 0,
        delta_int: 0,
        delta_morale: mateo_ranged.suppression_morale_delta,
        is_veteran_or_sere: true,
        cuf_n: None,
        current_morale: MoraleState::Steady,
        player_pairs: &[(10, 9), (8, 8)],
        gm_pair: (8, 7),
    });
    assert_eq!(vance_rally.new_morale, MoraleState::High);

    let vance_ranged = evaluate_ranged_recoil_and_suppression(5, 5, false, false);
    assert!(vance_ranged.recoil_fully_braced);

    let mateo_profile = PsycheProfile {
        slf: 15,
        blg: 7,
        ..Default::default()
    };
    let mateo_mot = evaluate_combat_motivation_modifier(
        &mateo_profile,
        CombatMotivationKind::MercenaryTransactionalUnderFire,
    );
    assert_eq!(mateo_mot.delta_mot, -2);

    let mateo_morale_roll = evaluate_combat_morale_roll(&CombatMoraleRollInput {
        dis: 9,
        delta_mot: mateo_mot.delta_mot,
        delta_int: 0,
        delta_morale: 4,
        is_veteran_or_sere: false,
        cuf_n: None,
        current_morale: MoraleState::Steady,
        player_pairs: &[(4, 4)],
        gm_pair: (10, 10),
    });
    assert_eq!(mateo_morale_roll.new_morale, MoraleState::Broken);

    let mateo_broken_env = compute_tactical_pool(&TacticalPoolParams {
        chars: CharacterCharacteristics {
            spd: 12,
            for_stat: 12,
            dex: 8,
            sig: 8,
            ins: 12,
            itu: 12,
            ana: 12,
            foc: 12,
            ..Default::default()
        },
        skill_c: 12,
        skill_n: 2,
        is_ranged: true,
        wound_shock_index: 2,
        wound_cap_penalties: Triad::new(0, 5, 5),
        morale_state: MoraleState::Broken,
        ..Default::default()
    });
    assert_eq!(
        (
            mateo_broken_env.p_base,
            mateo_broken_env.p_eff,
            mateo_broken_env.max_force_allowed,
            mateo_broken_env.control_cap
        ),
        (18, 10, 0, 3)
    );

    let scramble = evaluate_tactical_triad(&mateo_broken_env, 8, Triad::new(7, 3, 0));
    assert!(scramble.valid);
}

#[test]
fn test_cut_impale_crush_melee_wounds_and_legacy_skill_aliases() {
    // 1. Cutting on unarmored forearm escalates hemorrhage & adds -2 tendon limb cap penalty
    let cut_mode = MeleeWeaponId::SabreArmingSword
        .spec()
        .swing_mode
        .expect("sabre swing");
    let cut_res = resolve_melee_wound(&MeleeWoundInput {
        strike_impact: 3.0,
        mode: cut_mode,
        technique_pen_mod: 0,
        net_successes: 2,
        hit_location: HitLocationId::UpperArmElbowForearm,
        armor: None,
        hits_visor_weak_spot: false,
        target_wsr: 10,
    });
    assert_eq!(cut_res.damage_type, WeaponDamageType::Cutting);
    assert_eq!(cut_res.extra_limb_ceiling_penalty, 2);
    assert_eq!(cut_res.hemorrhage_grade, HemorrhageGrade::Grade4ArterialSeverance);

    // 2. Impaling / Icepick defeats soft Kevlar & perforates core organs (+2 Core Trauma)
    let rapier_mode = MeleeWeaponId::RapierFoilEpee
        .spec()
        .thrust_mode
        .expect("rapier thrust");
    let impale_res = resolve_melee_wound(&MeleeWoundInput {
        strike_impact: 3.0,
        mode: rapier_mode,
        technique_pen_mod: 1,
        net_successes: 2,
        hit_location: HitLocationId::AbdomenGutLiverSpleen,
        armor: Some(ArmorProfileId::ConcealableSoftKevlarVestNij3a),
        hits_visor_weak_spot: false,
        target_wsr: 10,
    });
    assert!(impale_res.armor_outcome.penetrated);
    assert!(impale_res.internal_organ_perforation);
    assert!(impale_res.hemorrhage_grade >= HemorrhageGrade::Grade3MajorVenousVisceral);

    // 3. Crushing / Blunt vs Soft Kevlar transfers full BABT, 0 external bleed, +1 Shock, Fracture & Nausea
    let mace_mode = MeleeWeaponId::MaceWarHammer
        .spec()
        .swing_mode
        .expect("mace swing");
    let crush_res = resolve_melee_wound(&MeleeWoundInput {
        strike_impact: 4.0,
        mode: mace_mode,
        technique_pen_mod: 0,
        net_successes: 2,
        hit_location: HitLocationId::AbdomenGutLiverSpleen,
        armor: Some(ArmorProfileId::ConcealableSoftKevlarVestNij3a),
        hits_visor_weak_spot: false,
        target_wsr: 10,
    });
    assert!(!crush_res.armor_outcome.penetrated);
    assert_eq!(crush_res.hemorrhage_grade, HemorrhageGrade::Grade0None);
    assert!(crush_res.fracture_or_dislocation);
    assert_eq!(crush_res.wound_shock_added, 3);
    assert!(crush_res
        .triggered_conditions
        .iter()
        .any(|c| c.contains("Nausea")));

    // 4. Legacy Tree 5 skill ID aliasing resolves to canonical 6-Pillar skills
    assert_eq!(
        canonicalize_skill_id("short_blades_knife_fighting"),
        "armed_melee_weaponry"
    );
    assert_eq!(
        canonicalize_skill_id("swords_fencing_long_blades"),
        "armed_melee_weaponry"
    );
    assert_eq!(
        canonicalize_skill_id("blunt_impact_weapons_polearms"),
        "armed_melee_weaponry"
    );
    assert_eq!(
        canonicalize_skill_id("armed_weaponry"),
        "armed_melee_weaponry"
    );
    assert_eq!(
        canonicalize_skill_id("martial_arts_striking"),
        "hand_striking"
    );
    assert_eq!(
        canonicalize_skill_id("grappling_wrestling_submissions"),
        "clinch_and_throws"
    );
    assert_eq!(
        canonicalize_skill_id("systematized_martial_arts"),
        "trapping_and_counters"
    );
    assert_eq!(
        lookup_skill_node("swords_fencing_long_blades").map(|s| s.id),
        Some("armed_melee_weaponry")
    );
}

#[test]
fn test_six_pillar_skills_sp_pricing_and_direct_pillar_access() {
    // 1. All 6 Pillar skills are Tier 1, Diff 2 under Balance & Footwork >= 1 (no Brawling prereq)
    for pillar in StylePillarId::ALL {
        let spec = lookup_skill_node(pillar.skill_id()).expect("pillar skill in catalog");
        assert_eq!(spec.tier, 1);
        assert_eq!(spec.difficulty, 2);
        assert_eq!(spec.parent_prereqs, &[("balance_footwork", 1)]);
        assert_eq!(StylePillarId::from_skill_id(spec.id), Some(pillar));
    }

    // 2. Starter Formal SP totals scale strictly with pillars trained:
    //    Boxing (2 pillars) < Kali (3 upright) < Silat Harimau (4 with Ground) < MMA/CQC (5)
    let chars = CharacterCharacteristics::default();
    let apts = CharacterAptitudes::default();
    let sum_formal = |ranks: &[(&str, usize)]| -> usize {
        let mut total = 0;
        for &(sid, target_n) in ranks {
            for n in 1..=target_n {
                total += compute_skill_step_sp_cost(
                    sid,
                    n,
                    SkillTrainingMode::FormalTraining,
                    &chars,
                    &apts,
                )
                .final_sp_cost;
            }
        }
        total
    };

    let boxing_sp = sum_formal(&[("hand_striking", 2), ("trapping_and_counters", 1)]);
    let kali_sp = sum_formal(&[
        ("armed_melee_weaponry", 2),
        ("trapping_and_counters", 1),
        ("hand_striking", 1),
    ]);
    let silat_harimau_sp = sum_formal(&[
        ("hand_striking", 2),
        ("armed_melee_weaponry", 2),
        ("ground_fighting", 1),
        ("trapping_and_counters", 1),
    ]);
    let mma_cqc_sp = sum_formal(&[
        ("hand_striking", 2),
        ("clinch_and_throws", 2),
        ("kicking_full_limb", 1),
        ("ground_fighting", 1),
        ("armed_melee_weaponry", 1),
    ]);
    assert!(boxing_sp < kali_sp);
    assert!(kali_sp < silat_harimau_sp);
    assert!(silat_harimau_sp < mma_cqc_sp);

    // 3. Direct per-pillar technique & ground-training evaluation
    let kali_pillars = [
        (StylePillarId::ArmedWeaponry, 2),
        (StylePillarId::TrappingAndCounters, 1),
        (StylePillarId::HandStriking, 1),
    ];
    let kali_fams = [
        WeaponErgonomicFamily::Unarmed,
        WeaponErgonomicFamily::SticksAndBatons,
        WeaponErgonomicFamily::ShortBlades,
        WeaponErgonomicFamily::OneHandedSwords,
    ];
    let kali_focus = [
        (
            WeaponErgonomicFamily::ShortBlades,
            WeaponBalanceProfile::HybridCutThrust,
        ),
        (
            WeaponErgonomicFamily::OneHandedSwords,
            WeaponBalanceProfile::HybridCutThrust,
        ),
    ];

    for tech in [
        CombatTechniqueId::Swing,
        CombatTechniqueId::Thrust,
        CombatTechniqueId::Disarm,
        CombatTechniqueId::Punch,
        CombatTechniqueId::Parry,
    ] {
        let res = evaluate_pillar_skills_access(
            &kali_pillars,
            &kali_fams,
            &kali_focus,
            true,
            &[],
            tech,
            None,
            None,
        );
        assert_eq!(res.status, TechniqueAccessStatus::Unlocked, "{tech:?}");
        assert!(!res.ground_trained);
    }

    for locked_tech in [CombatTechniqueId::Lock, CombatTechniqueId::Throw] {
        let res = evaluate_pillar_skills_access(
            &kali_pillars,
            &kali_fams,
            &kali_focus,
            true,
            &[],
            locked_tech,
            None,
            None,
        );
        assert_eq!(
            res.status,
            TechniqueAccessStatus::LockedRequiresTraining,
            "{locked_tech:?}"
        );
        assert!(!res.allowed);
    }

    // Adding GroundFighting N=1 unlocks Lock, sets ground_trained, and waives prone Tempo cap
    // in GroundNeutral / GroundAdvantage (not GroundDominant)
    let cross_trained = [
        (StylePillarId::ArmedWeaponry, 2),
        (StylePillarId::TrappingAndCounters, 1),
        (StylePillarId::HandStriking, 1),
        (StylePillarId::GroundFighting, 1),
    ];
    let lock_res = evaluate_pillar_skills_access(
        &cross_trained,
        &kali_fams,
        &kali_focus,
        true,
        &[],
        CombatTechniqueId::Lock,
        None,
        None,
    );
    assert_eq!(lock_res.status, TechniqueAccessStatus::Unlocked);
    assert!(lock_res.ground_trained);
    assert_eq!(
        lock_res.governing_skill_id.as_deref(),
        Some("ground_fighting")
    );
    assert!(pillar_skills_waive_prone_tempo_penalty(
        1,
        MeasureBand::GroundNeutral
    ));
    assert!(pillar_skills_waive_prone_tempo_penalty(
        1,
        MeasureBand::GroundAdvantage
    ));
    assert!(!pillar_skills_waive_prone_tempo_penalty(
        1,
        MeasureBand::GroundDominant
    ));
}
