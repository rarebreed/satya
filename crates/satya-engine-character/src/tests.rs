use std::collections::BTreeMap;

use crate::*;
use satya_engine_core::*;
use satya_schema::CharacterSheetRecord;

#[test]
fn test_expanded_35_characteristics_and_9_psyche_traits() {
    assert_eq!(CharacteristicCode::ALL.len(), 35);
    assert_eq!(CharacteristicCode::SOCIAL_ALL.len(), 6);
    assert_eq!(CharacteristicCode::PSYCHE_ALL.len(), 9);
    assert_eq!(PsycheTraitId::ALL.len(), 9);
    assert_eq!(
        CharacteristicCode::SAV.category(),
        CharacteristicCategory::Social
    );
    assert_eq!(
        CharacteristicCode::BEA.category(),
        CharacteristicCategory::Social
    );
    assert_eq!(
        CharacteristicCode::WRM.category(),
        CharacteristicCategory::Social
    );
    assert_eq!(
        CharacteristicCode::from_code_str("POISE"),
        Some(CharacteristicCode::BEA)
    );
    assert_eq!(
        CharacteristicCode::TRS.category(),
        CharacteristicCategory::Psyche
    );
    assert_eq!(
        CharacteristicCode::CPS.category(),
        CharacteristicCategory::Psyche
    );

    let defaults = CharacterCharacteristics::default();
    assert_eq!(defaults.sav, 10);
    assert_eq!(defaults.bea, 10);
    assert_eq!(defaults.wrm, 10);
    assert_eq!(defaults.trs, 10);
    assert_eq!(defaults.cps, 10);
    assert_eq!(
        defaults.compute_derived(0).cmp_social_composure_threshold,
        5
    );
    let high_bea = CharacterCharacteristics {
        dis: 14,
        foc: 14,
        bea: 16,
        ..Default::default()
    };
    assert_eq!(
        high_bea.compute_derived(0).cmp_social_composure_threshold,
        7
    );
    assert!(psyche_pole_descriptor(CharacteristicCode::TRS, 17).contains("Trust"));
    assert!(psyche_pole_descriptor(CharacteristicCode::CPS, 4).contains("Ruthless"));
    assert!(psyche_pole_descriptor(CharacteristicCode::CPS, 10).contains("Humane"));
}

#[test]
fn test_trust_and_compassion_morale_triggers_and_social_wedges() {
    let guardian = PsycheProfile {
        cps: 16,
        trs: 16,
        ..PsycheProfile::default()
    };
    let callous = PsycheProfile {
        cps: 4,
        trs: 4,
        ..PsycheProfile::default()
    };

    let guard_mod = evaluate_combat_motivation_modifier(
        &guardian,
        CombatMotivationKind::ShieldingInnocentsSanctityOfLife,
    );
    let callous_mod = evaluate_combat_motivation_modifier(
        &callous,
        CombatMotivationKind::ShieldingInnocentsSanctityOfLife,
    );
    assert_eq!(guard_mod.delta_mot, 2);
    assert_eq!(callous_mod.delta_mot, -1);

    let betrayed_trusting = evaluate_emotional_trigger(
        &guardian,
        11,
        MoraleState::Steady,
        0,
        EmotionalTriggerKind::BetrayedByTrustedAlly,
        &[(10, 10)],
    );
    let betrayed_cynical = evaluate_emotional_trigger(
        &callous,
        11,
        MoraleState::Steady,
        0,
        EmotionalTriggerKind::BetrayedByTrustedAlly,
        &[(10, 10)],
    );
    assert!(betrayed_trusting.susceptible);
    assert_eq!(betrayed_trusting.delta_ext, 4);
    assert!(!betrayed_cynical.susceptible);
    assert_eq!(betrayed_cynical.delta_ext, 0);

    let innocent_guardian = evaluate_emotional_trigger(
        &guardian,
        11,
        MoraleState::Steady,
        0,
        EmotionalTriggerKind::SeeingInnocentSuffering,
        &[(10, 10)],
    );
    let innocent_callous = evaluate_emotional_trigger(
        &callous,
        11,
        MoraleState::Steady,
        0,
        EmotionalTriggerKind::SeeingInnocentSuffering,
        &[(10, 10)],
    );
    assert!(innocent_guardian.susceptible);
    assert!(!innocent_callous.susceptible);

    let populist = PsycheProfile {
        blg: 16,
        cps: 13,
        opn: 5,
        trs: 4,
        ..PsycheProfile::default()
    };
    let wedge_eval = compute_argument_psyche_modifier(
        &populist,
        &[
            SocialArgumentVector::MoralSanctityWitnessedSufferingMercy {
                utilitarian_greater_good_triage: false,
            },
            SocialArgumentVector::TransparencyVulnerabilityGoodFaith {
                verifies_with_audit_or_proof: false,
            },
        ],
    );
    assert!(wedge_eval.resonance_delta_ext < 0);
    assert!(wedge_eval.clash_delta_ext > 0);
    assert!(wedge_eval.triggers_dual_psyche_wedge);
}

#[test]
fn test_17_career_tracks_40_specialties_and_12_hobbies_club_discount() {
    assert_eq!(CareerTermTrack::ALL.len(), 17);
    assert_eq!(CareerSpecialty::ALL.len(), 40);
    assert_eq!(MilitaryServiceGrade::ALL.len(), 3);
    let mut covered_specialties = std::collections::BTreeSet::new();
    for track in CareerTermTrack::ALL {
        let grades = track.available_service_grades();
        if grades.is_empty() {
            let specs = track.available_specialties();
            if specs.is_empty() {
                let rec = track.recommended_skills();
                assert!(!rec.is_empty());
                for sk in rec {
                    assert!(
                        lookup_skill_node(sk).is_some(),
                        "Career track {:?} referenced unknown skill '{sk}'",
                        track
                    );
                }
            } else {
                for &spec in specs {
                    covered_specialties.insert(spec);
                    let rec = track.recommended_skills_for(Some(spec));
                    assert!(!rec.is_empty());
                    for sk in rec {
                        assert!(
                            lookup_skill_node(sk).is_some(),
                            "Career track {:?} / {:?} referenced unknown skill '{sk}'",
                            track,
                            spec
                        );
                    }
                }
            }
        } else {
            for &grade in grades {
                for &spec in track.available_specialties_for_grade(Some(grade)) {
                    covered_specialties.insert(spec);
                    let rec = track.recommended_skills_for_grade(Some(grade), Some(spec));
                    assert!(!rec.is_empty());
                    for sk in rec {
                        assert!(
                            lookup_skill_node(sk).is_some(),
                            "Career track {:?} / {:?} / {:?} referenced unknown skill '{sk}'",
                            track,
                            grade,
                            spec
                        );
                    }
                }
            }
        }
    }
    assert_eq!(covered_specialties.len(), CareerSpecialty::ALL.len());

    assert_eq!(PersonalHobbyId::ALL.len(), 12);
    for hobby in PersonalHobbyId::ALL {
        let spec = hobby.spec();
        assert!(!spec.signature_skill_ids.is_empty());
        for &sk in spec.signature_skill_ids {
            assert!(
                lookup_skill_node(sk).is_some(),
                "Hobby {:?} referenced unknown skill '{sk}'",
                hobby
            );
        }
    }

    let cfg = LifepathBuildConfig::default();
    let chars = CharacterCharacteristics::default();
    let aptitudes = CharacterAptitudes::default();
    let baseline = compute_lifepath_baseline_from_config(&cfg, &chars, &aptitudes);
    let ledger = compute_skill_allocation_sp_ledger(
        &baseline,
        &cfg,
        &chars,
        &aptitudes,
        &baseline.baseline_skills,
    );
    let club = [PersonalHobbyId::DebateTheaterImprov];
    let (plain_n2, _) = preview_next_skill_step_sp_with_hobbies(
        "writing_composition",
        2,
        &cfg,
        &[],
        &ledger,
        &chars,
        &aptitudes,
    );
    let (club_n2, _) = preview_next_skill_step_sp_with_hobbies(
        "writing_composition",
        2,
        &cfg,
        &club,
        &ledger,
        &chars,
        &aptitudes,
    );
    assert!(
        club_n2.training_mode_multiplier < plain_n2.training_mode_multiplier,
        "Expected 0.85x hobby discount at N=2"
    );
    assert!(club_n2.final_sp_cost <= plain_n2.final_sp_cost);
    assert!(club_n2.final_sp_cost >= 3);

    let (plain_n4, _) = preview_next_skill_step_sp_with_hobbies(
        "writing_composition",
        4,
        &cfg,
        &[],
        &ledger,
        &chars,
        &aptitudes,
    );
    let (club_n4, _) = preview_next_skill_step_sp_with_hobbies(
        "writing_composition",
        4,
        &cfg,
        &club,
        &ledger,
        &chars,
        &aptitudes,
    );
    assert_eq!(club_n4.final_sp_cost, plain_n4.final_sp_cost);
}

#[test]
fn test_12_formative_life_events_and_branches() {
    assert_eq!(FormativeLifeEventId::ALL.len(), 12);
    for roll in 2..=40 {
        let ev = FormativeLifeEventId::from_roll_2d20(roll);
        let res = resolve_formative_life_event(roll, LifeEventChoiceBranch::DefaultPath, true);
        assert_eq!(res.event_id, ev);
        for &sk in res.recommended_skill_ids {
            assert!(
                lookup_skill_node(sk).is_some(),
                "Life event {:?} referenced unknown skill '{sk}'",
                ev
            );
        }
    }

    let silent = resolve_formative_life_event(35, LifeEventChoiceBranch::BranchA, true);
    let whistle = resolve_formative_life_event(35, LifeEventChoiceBranch::BranchB, true);
    assert_eq!(
        silent.event_id,
        FormativeLifeEventId::WhistleblowerCrossroads
    );
    assert_eq!(silent.sqm_delta, 1);
    assert_eq!(whistle.heat_delta, 1);
}

#[test]
fn test_linnea_cho_lifepath_passes_legality_audit() {
    let linnea = build_linnea_cho_lifepath();
    assert_eq!(linnea.characteristics.cps, 17);
    assert_eq!(linnea.characteristics.trs, 12);
    let rec = CharacterSheetRecord {
        character_id: "linnea_cho".to_string(),
        character_name: linnea.name.clone(),
        age_years: linnea.age_years as i32,
        origin_label: linnea.origin.label.to_string(),
        campaign_sqm: i32::from(linnea.campaign_sqm),
        operational_heat: i32::from(linnea.operational_heat),
        granted_access_tags: linnea
            .granted_access_tags
            .iter()
            .map(|t| t.as_str().to_string())
            .collect(),
        stage_history: linnea.stage_history.clone(),
        characteristics: characteristics_to_record(&linnea.characteristics),
        aptitudes: aptitudes_to_record(&linnea.aptitudes),
        skills: linnea
            .skills
            .iter()
            .map(|(k, &v)| (k.clone(), v as i32))
            .collect(),
        faction_id: Some("SATYANG".to_string()),
        faction_archetype: Some("SATYANG_MANJUSRI".to_string()),
        ..CharacterSheetRecord::default()
    };
    let audit = verify_character_sheet_legality(&rec);
    assert!(
        audit.is_legal,
        "Linnea Cho failed legality audit: {:?}",
        audit.violations
    );
    assert_eq!(linnea.socioeconomic.institutional_status, 4);
    assert_eq!(linnea.socioeconomic.street_cred, 3);
    assert_eq!(linnea.socioeconomic.debt_tier, DebtTier::Manageable);
}

#[test]
fn test_social_standing_psyche_leverage_and_arena_inversion() {
    let high_cnf = PsycheProfile {
        cnf: 15,
        ego: 11,
        ..PsycheProfile::default()
    };
    let low_cnf = PsycheProfile {
        cnf: 4,
        ..PsycheProfile::default()
    };
    let low_trs = PsycheProfile {
        trs: 4,
        ..PsycheProfile::default()
    };

    let inst_eval = evaluate_social_standing_modifier(
        9,
        0,
        3,
        2,
        &high_cnf,
        SocialArenaKind::InstitutionalFormal,
    );
    assert!(inst_eval.psyche_amplified);
    assert_eq!(inst_eval.delta_ext, -6);

    let mav_eval = evaluate_social_standing_modifier(
        9,
        0,
        3,
        2,
        &low_cnf,
        SocialArenaKind::InstitutionalFormal,
    );
    assert!(mav_eval.inverted_backlash);
    assert!(mav_eval.delta_ext > 0);

    let street_suit =
        evaluate_social_standing_modifier(8, 0, 2, 3, &low_cnf, SocialArenaKind::StreetUnderworld);
    assert!(street_suit.inverted_backlash);
    assert!(street_suit.delta_ext >= 4);

    let grassroots_suit = evaluate_social_standing_modifier(
        9,
        0,
        3,
        3,
        &low_trs,
        SocialArenaKind::GrassrootsCommunity,
    );
    assert!(grassroots_suit.inverted_backlash);
    assert!(grassroots_suit.delta_ext >= 5);
}

#[test]
fn test_bidirectional_lifepath_mobility_debt_and_echelons() {
    let chars = CharacterCharacteristics {
        ana: 13,
        mem: 12,
        dis: 12,
        foc: 12,
        ins: 12,
        elo: 13,
        bea: 12,
        sav: 12,
        for_stat: 11,
        fit: 11,
        hlt: 11,
        ..Default::default()
    };
    let apts = CharacterAptitudes {
        apt_qnt: 1,
        ..Default::default()
    };

    // 1. Upward GI-Bill Mobility: Working Poor -> Military -> STEM University -> Corporate Exec
    let gi_bill_cfg = LifepathBuildConfig {
        origin_roll_2d20: 10, // Working Poor (wealth=3, status=3)
        stage4_path_override: Some(Stage4Path::Path4AHighSchool),
        stage4a_hs_track: HighSchoolTrack::StandardCollegePrep,
        stage4a_hs_override: Some(1),
        career_terms: vec![
            CareerTermConfig {
                track: CareerTermTrack::MilitaryArmy,
                specialty: Some(CareerSpecialty::MilCombatArms),
                override_successes: Some(1),
                ..Default::default()
            },
            CareerTermConfig {
                track: CareerTermTrack::UniversityUndergraduate,
                specialty: Some(CareerSpecialty::StemEngineeringHardScience),
                override_successes: Some(2),
                ..Default::default()
            },
            CareerTermConfig {
                track: CareerTermTrack::CorporateManagementFinancePolicy,
                override_successes: Some(2),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let upward = compute_lifepath_baseline_from_config(&gi_bill_cfg, &chars, &apts);
    assert_eq!(
        upward.term_entry_evals[0].resolved_echelon,
        CareerEchelonTier::EntryRank
    );
    assert_eq!(
        upward.term_entry_evals[1].funding_mode,
        CareerFundingMode::GiBillServiceFunded
    );
    assert_eq!(upward.socioeconomic.debt_tier, DebtTier::None);
    assert!(upward.socioeconomic.wealth_tier >= 7);
    assert!(upward.socioeconomic.institutional_status >= 6);
    assert_eq!(
        upward.term_entry_evals[2].resolved_echelon,
        CareerEchelonTier::SeniorLeadership
    );

    // 1b. Corporate EntryRank vs MidSpecialist echelon check
    let entry_corp = compute_lifepath_baseline_from_config(
        &LifepathBuildConfig {
            origin_roll_2d20: 18,
            stage4_path_override: Some(Stage4Path::Path4AHighSchool),
            career_terms: vec![CareerTermConfig {
                track: CareerTermTrack::CorporateManagementFinancePolicy,
                override_successes: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        },
        &chars,
        &apts,
    );
    assert_eq!(
        entry_corp.term_entry_evals[0].resolved_echelon,
        CareerEchelonTier::EntryRank
    );

    // 2. Debt-Funded Medical Entry: Working Poor -> Med School without GI Bill or Honors
    let low_study_chars = CharacterCharacteristics {
        dis: 10,
        mem: 10,
        ana: 10,
        ..Default::default()
    };
    let med_debt_cfg = LifepathBuildConfig {
        origin_roll_2d20: 10,
        stage4_path_override: Some(Stage4Path::Path4AHighSchool),
        stage4a_hs_override: Some(0),
        career_terms: vec![CareerTermConfig {
            track: CareerTermTrack::MedicalAndLawProfessional,
            specialty: Some(CareerSpecialty::MedicalSchoolMd),
            override_successes: Some(1),
            ..Default::default()
        }],
        ..Default::default()
    };
    let indebted = compute_lifepath_baseline_from_config(
        &med_debt_cfg,
        &low_study_chars,
        &CharacterAptitudes::default(),
    );
    assert_eq!(
        indebted.term_entry_evals[0].funding_mode,
        CareerFundingMode::DebtFunded
    );
    assert_eq!(indebted.socioeconomic.debt_tier, DebtTier::Manageable);
    assert!(indebted.term_entry_evals[0].entry_tn_mod >= 2);

    // 3. Downward Mobility & 2035 Shock: Wealthy Elite -> Corporate + AI Layoff + Grassroots NGO
    let downward_cfg = LifepathBuildConfig {
        origin_roll_2d20: 40, // Wealthy Elite (wealth=9, status=9)
        stage4_path_override: Some(Stage4Path::Path4AHighSchool),
        career_terms: vec![
            CareerTermConfig {
                track: CareerTermTrack::CorporateManagementFinancePolicy,
                override_successes: Some(1),
                life_event_roll_2d20: Some(15), // AI Layoff Shock (-1 W, -1 S, +1 Debt)
                ..Default::default()
            },
            CareerTermConfig {
                track: CareerTermTrack::GrassrootsActivismHumanitarianNgo,
                override_successes: Some(1),
                life_event_roll_2d20: Some(35), // Whistleblower Crossroads (-1 W, -2 S, +1 Cred, +1 Heat)
                life_event_choice: LifeEventChoiceBranch::BranchB,
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let downward = compute_lifepath_baseline_from_config(&downward_cfg, &chars, &apts);
    assert!(downward.socioeconomic.wealth_tier < 9);
    assert!(downward.socioeconomic.institutional_status < 9);
    assert!(downward.socioeconomic.street_cred >= 2);
    assert!(downward.operational_heat >= 1);
    assert!(downward.term_entry_evals[1].entry_tn_mod >= 2);
    assert!(downward.socioeconomic.earned_contacts.len() >= 3);

    // 4. Syndicate White-Collar Launderer Echelon vs. Street Soldier
    let launderer_cfg = LifepathBuildConfig {
        origin_roll_2d20: 36, // Affluent Prep (wealth=8, not frozen)
        stage4_path_override: Some(Stage4Path::Path4AHighSchool),
        career_terms: vec![CareerTermConfig {
            track: CareerTermTrack::OrganizedCrimeCartelSyndicate,
            override_successes: Some(1),
            ..Default::default()
        }],
        ..Default::default()
    };
    let launderer = compute_lifepath_baseline_from_config(&launderer_cfg, &chars, &apts);
    assert_eq!(
        launderer.term_entry_evals[0].resolved_echelon,
        CareerEchelonTier::SeniorLeadership
    );
}

#[test]
fn test_variable_term_durations_linear_sp_and_special_operations_gate() {
    let chars = CharacterCharacteristics {
        for_stat: 12,
        fit: 13,
        hlt: 12,
        dis: 13,
        foc: 12,
        ana: 14,
        mem: 13,
        dex: 12,
        sig: 11,
        ..Default::default()
    };
    let apts = CharacterAptitudes {
        apt_qnt: 2,
        apt_kin: 1,
        ..Default::default()
    };

    // 4-yr B.S. + 2-yr M.S. + 2-yr Ph.D. = 8 adult yrs -> Age 26, identical base SP/cap to two 4-yr terms
    let grad_cfg = LifepathBuildConfig {
        origin_roll_2d20: 28,
        stage4_path_override: Some(Stage4Path::Path4AHighSchool),
        stage4a_hs_track: HighSchoolTrack::ApHonorsStemMagnet,
        career_terms: vec![
            CareerTermConfig {
                track: CareerTermTrack::UniversityUndergraduate,
                specialty: Some(CareerSpecialty::StemEngineeringHardScience),
                duration_years: Some(2), // Must clamp to Fixed(4)
                override_successes: Some(1),
                ..Default::default()
            },
            CareerTermConfig {
                track: CareerTermTrack::GraduateSchool,
                specialty: Some(CareerSpecialty::MastersStemApplied),
                duration_years: Some(4), // Must clamp to Fixed(2)
                override_successes: Some(1),
                ..Default::default()
            },
            CareerTermConfig {
                track: CareerTermTrack::GraduateSchool,
                specialty: Some(CareerSpecialty::DoctoralPhdStem),
                override_successes: Some(1),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let grad_res = compute_lifepath_baseline_from_config(&grad_cfg, &chars, &apts);
    assert_eq!(grad_res.age_years, 26);
    assert_eq!(grad_res.term_entry_evals[0].duration_years, 4);
    assert_eq!(grad_res.term_entry_evals[1].duration_years, 2);
    assert_eq!(grad_res.term_entry_evals[2].duration_years, 2);
    assert_eq!(grad_res.max_post_school_gain_per_skill, 4);
    assert_eq!(grad_res.elective_skill_budget, 50 + 60 + 30 + 30);

    // Mandatory 4-yr locks on Navy Nuclear Power, Aviation, Law School, and SOF
    assert_eq!(
        CareerTermTrack::MilitaryNavy
            .term_duration_policy_for(Some(CareerSpecialty::MilNavyNuclearPower)),
        TermDurationPolicy::Fixed(4)
    );
    assert_eq!(
        CareerTermTrack::MilitaryAirForce
            .term_duration_policy_for(Some(CareerSpecialty::MilAviation)),
        TermDurationPolicy::Fixed(4)
    );
    assert_eq!(
        CareerTermTrack::MedicalAndLawProfessional
            .term_duration_policy_for(Some(CareerSpecialty::LawSchoolJdClerkship)),
        TermDurationPolicy::Fixed(4)
    );
    assert_eq!(
        CareerTermTrack::MilitaryArmy
            .term_duration_policy_for(Some(CareerSpecialty::MilCombatArms)),
        TermDurationPolicy::Flexible2Or4 { default_years: 4 }
    );

    // Special Operations Gate: fails without prior military successes, succeeds after 2 successes
    let (ok_no_prior, _) = CareerTermTrack::MilitaryNavy.check_entry_qualification_for(
        Some(CareerSpecialty::MilSpecialOperations),
        &EntryQualificationContext::baseline(&chars, &grad_res.baseline_skills, false),
    );
    assert!(!ok_no_prior);

    let (ok_low_succ, _) = CareerTermTrack::MilitaryNavy.check_entry_qualification_for(
        Some(CareerSpecialty::MilSpecialOperations),
        &EntryQualificationContext {
            prior_military_terms: 1,
            prior_military_successes: 1,
            ..EntryQualificationContext::baseline(&chars, &grad_res.baseline_skills, false)
        },
    );
    assert!(!ok_low_succ);

    let (ok_qualified, _) = CareerTermTrack::MilitaryNavy.check_entry_qualification_for(
        Some(CareerSpecialty::MilSpecialOperations),
        &EntryQualificationContext {
            prior_military_terms: 1,
            prior_military_successes: 2,
            ..EntryQualificationContext::baseline(&chars, &grad_res.baseline_skills, false)
        },
    );
    assert!(ok_qualified);

    let mut weak_chars = chars;
    weak_chars.fit = 10;
    let (ok_weak, _) = CareerTermTrack::MilitaryNavy.check_entry_qualification_for(
        Some(CareerSpecialty::MilSpecialOperations),
        &EntryQualificationContext {
            prior_military_terms: 1,
            prior_military_successes: 2,
            ..EntryQualificationContext::baseline(&weak_chars, &grad_res.baseline_skills, false)
        },
    );
    assert!(!ok_weak);

    // Legacy serialized CareerTermConfig deserialization preserves track + implied specialty + default Enlisted grade
    let legacy_term: CareerTermConfig =
        serde_json::from_str(r#"{"track":"INTELLIGENCE_CLANDESTINE"}"#).unwrap();
    assert_eq!(
        legacy_term.track,
        CareerTermTrack::SecurityEnforcementIntelligence
    );
    assert_eq!(
        legacy_term.resolved_specialty(),
        Some(CareerSpecialty::IntelClandestineOps)
    );
}

#[test]
fn test_military_grades_corpsman_aviation_mechanics_and_federal_degree_gates() {
    // 1. Marine Corps has NO organic medical MOS in Enlisted, Warrant, or Commissioned Officer
    for grade in [
        MilitaryServiceGrade::EnlistedNco,
        MilitaryServiceGrade::WarrantOfficer,
        MilitaryServiceGrade::CommissionedOfficer,
    ] {
        assert!(
            !CareerTermTrack::MilitaryMarines
                .available_specialties_for_grade(Some(grade))
                .contains(&CareerSpecialty::MilMedicalCorps),
            "Marines {:?} must not include MilMedicalCorps",
            grade
        );
    }

    // 2. Navy Enlisted HM Corpsman gets combat/tactical carbine + paramedic/nursing + swimming (not M.D. surgery)
    let hm_skills = CareerTermTrack::MilitaryNavy.recommended_skills_for_grade(
        Some(MilitaryServiceGrade::EnlistedNco),
        Some(CareerSpecialty::MilMedicalCorps),
    );
    assert!(hm_skills.contains(&"paramedic_combat_trauma_care"));
    assert!(hm_skills.contains(&"nursing_patient_care"));
    assert!(hm_skills.contains(&"swimming_diving"));
    assert!(hm_skills.contains(&"long_guns_rifles_carbines_shotguns"));
    assert!(!hm_skills.contains(&"trauma_orthopedic_general_surgery"));

    // Army Medical Officer requires 4-yr degree + M.D. and focuses on internal medicine & trauma surgery
    let doc_officer_skills = CareerTermTrack::MilitaryArmy.recommended_skills_for_grade(
        Some(MilitaryServiceGrade::CommissionedOfficer),
        Some(CareerSpecialty::MilMedicalCorps),
    );
    assert!(doc_officer_skills.contains(&"clinical_diagnosis_internal_medicine"));
    assert!(doc_officer_skills.contains(&"trauma_orthopedic_general_surgery"));

    // 3. Aviation separation: Enlisted 15T maintainer gets mechanics/avionics (NO pilot), while Army 153A Warrant gets Helicopter Pilot
    let enl_av_skills = CareerTermTrack::MilitaryArmy.recommended_skills_for_grade(
        Some(MilitaryServiceGrade::EnlistedNco),
        Some(CareerSpecialty::MilAviation),
    );
    assert!(enl_av_skills.contains(&"micro_electronics_avionics_cyberware_tech"));
    assert!(enl_av_skills.contains(&"electrical_power_systems"));
    assert!(!enl_av_skills.contains(&"piloting_fixed_wing_rotary"));
    assert!(!enl_av_skills.contains(&"piloting_rotary_wing_helicopter"));

    let wo_av_skills = CareerTermTrack::MilitaryArmy.recommended_skills_for_grade(
        Some(MilitaryServiceGrade::WarrantOfficer),
        Some(CareerSpecialty::MilAviation),
    );
    assert!(wo_av_skills.contains(&"piloting_rotary_wing_helicopter"));

    // 4. Mechanics / Ordnance MOS includes automotive, metalworking, electrical, and armorer
    let mech_skills = CareerTermTrack::MilitaryArmy.recommended_skills_for_grade(
        Some(MilitaryServiceGrade::EnlistedNco),
        Some(CareerSpecialty::MilMechanicsOrdnance),
    );
    assert!(mech_skills.contains(&"automotive_small_engine_mechanics"));
    assert!(mech_skills.contains(&"armourer_gunsmithing"));
    assert!(mech_skills.contains(&"electrical_power_systems"));

    // 5. Qualification gates: Army 153A Street-to-Seat vs Commissioned Officer degree + M.D./J.D. + FBI/CIA 4-yr degree gates
    let mut chars = CharacterCharacteristics {
        for_stat: 11,
        fit: 12,
        hlt: 12,
        dis: 12,
        foc: 12,
        dex: 12,
        sig: 11,
        ana: 12,
        ins: 12,
        elo: 11,
        pre: 11,
        ..Default::default()
    };
    chars.mem = 12;
    let mut skills = BTreeMap::new();
    skills.insert(satya_schema::SkillId::from_static("trigonometry"), 1);

    // 153A Warrant Pilot allowed without prior military terms
    let (wo_ok, _) = CareerTermTrack::MilitaryArmy.check_entry_qualification_for_grade(
        Some(MilitaryServiceGrade::WarrantOfficer),
        Some(CareerSpecialty::MilAviation),
        &EntryQualificationContext::baseline(&chars, &skills, false),
    );
    assert!(wo_ok);

    // Infantry Warrant blocked without prior military service
    let (inf_wo_ok, _) = CareerTermTrack::MilitaryArmy.check_entry_qualification_for_grade(
        Some(MilitaryServiceGrade::WarrantOfficer),
        Some(CareerSpecialty::MilCombatArms),
        &EntryQualificationContext::baseline(&chars, &skills, false),
    );
    assert!(!inf_wo_ok);

    // Commissioned Officer requires 4-yr Bachelor's degree; Officer JAG requires J.D.
    let (off_no_deg, _) = CareerTermTrack::MilitaryArmy.check_entry_qualification_for_grade(
        Some(MilitaryServiceGrade::CommissionedOfficer),
        Some(CareerSpecialty::MilCombatArms),
        &EntryQualificationContext::baseline(&chars, &skills, false),
    );
    assert!(!off_no_deg);

    let (jag_no_jd, _) = CareerTermTrack::MilitaryNavy.check_entry_qualification_for_grade(
        Some(MilitaryServiceGrade::CommissionedOfficer),
        Some(CareerSpecialty::MilJagLegal),
        &EntryQualificationContext {
            has_undergrad_degree: true,
            ..EntryQualificationContext::baseline(&chars, &skills, false)
        },
    );
    assert!(!jag_no_jd);

    let (jag_with_jd, _) = CareerTermTrack::MilitaryNavy.check_entry_qualification_for_grade(
        Some(MilitaryServiceGrade::CommissionedOfficer),
        Some(CareerSpecialty::MilJagLegal),
        &EntryQualificationContext {
            has_undergrad_degree: true,
            has_jd_degree: true,
            ..EntryQualificationContext::baseline(&chars, &skills, false)
        },
    );
    assert!(jag_with_jd);

    // FBI (LeSwatFederalTactical), CIA Analyst, and CIA Case Officer require 4-yr degree; Patrol Detective does not
    for fed_spec in [
        CareerSpecialty::LeSwatFederalTactical,
        CareerSpecialty::IntelAnalystSigint,
        CareerSpecialty::IntelClandestineOps,
    ] {
        let (no_deg, _) = CareerTermTrack::SecurityEnforcementIntelligence
            .check_entry_qualification_for_grade(
                None,
                Some(fed_spec),
                &EntryQualificationContext::baseline(&chars, &skills, false),
            );
        assert!(!no_deg, "{:?} must require 4-yr degree", fed_spec);

        let (with_deg, _) = CareerTermTrack::SecurityEnforcementIntelligence
            .check_entry_qualification_for_grade(
                None,
                Some(fed_spec),
                &EntryQualificationContext {
                    has_undergrad_degree: true,
                    ..EntryQualificationContext::baseline(&chars, &skills, false)
                },
            );
        assert!(with_deg, "{:?} should pass with 4-yr degree", fed_spec);
    }

    let (patrol_no_deg, _) = CareerTermTrack::SecurityEnforcementIntelligence
        .check_entry_qualification_for_grade(
            None,
            Some(CareerSpecialty::LePatrolDetective),
            &EntryQualificationContext::baseline(&chars, &skills, false),
        );
    assert!(patrol_no_deg);
}

// --- Character / Skills / Psyche / Contacts / CUF Domain Tests ---

#[test]
fn test_universal_childhood_talents_and_8_trees() {
    let talents = initialize_universal_talents();
    assert_eq!(talents.get("native_language_speech"), Some(&2));
    assert_eq!(talents.get("counting_basic_numeracy"), Some(&1));
    assert_eq!(talents.get("manual_dexterity_tinkering"), Some(&1));
    assert_eq!(talents.get("hygiene_basic_self_care"), Some(&1));
    assert_eq!(talents.get("charm_rapport"), Some(&1));
    assert_eq!(talents.get("brawling_unarmed_striking"), Some(&1));
    assert_eq!(talents.get("alertness_situational_awareness"), Some(&1));
    assert_eq!(talents.len(), 21);
    assert_eq!(CANONICAL_SKILL_TREES.len(), 145);
    assert!(lookup_skill_node("cuf").is_some());
}

#[test]
fn test_foundation_ceiling_and_prereq_validation() {
    let mut skills = initialize_universal_talents();
    skills.insert(satya_schema::SkillId::from_static("pistols_handguns"), 2);

    let chars = CharacterCharacteristics {
        for_stat: 11,
        dex: 13,
        ..Default::default()
    };
    let aptitudes = CharacterAptitudes::default();
    let access = vec![SkillAccessTier::Illicit];

    // Advancing Fully Automatic Weapons to N = 4 fits Foundation Ceiling (parent Pistols N = 2 -> max 2 + 2 = 4)
    let ok_res = validate_skill_advancement(
        "fully_automatic_burst_weapons",
        4,
        &skills,
        &chars,
        &aptitudes,
        &access,
        false,
    );
    assert!(ok_res.is_valid);

    // Attempting N = 5 violates Foundation Ceiling (5 > 2 + 2)
    let ceil_res = validate_skill_advancement(
        "fully_automatic_burst_weapons",
        5,
        &skills,
        &chars,
        &aptitudes,
        &access,
        false,
    );
    assert!(!ceil_res.is_valid);
    assert!(
        ceil_res
            .failures
            .iter()
            .any(|f| f.code == "FOUNDATION_CEILING_EXCEEDED")
    );
}

#[test]
fn test_tree_defaulting_and_no_default_block() {
    let mut skills = initialize_universal_talents();
    skills.insert(satya_schema::SkillId::from_static("pistols_handguns"), 2);

    // Defaulting from Pistols (N=2) to Fully Automatic Weapons (N=0, defaultable=true) -> +4 Delta_ext
    let def = resolve_skill_tree_default("fully_automatic_burst_weapons", &skills);
    assert!(def.can_attempt);
    assert_eq!(def.effective_n, 2);
    assert_eq!(def.default_penalty_delta_ext, 4);

    // Sibling default: Pistols (N=2) shares TAL parent manual_dexterity_tinkering (N=1) with Long Guns -> prefers N=2 sibling!
    let sib_def = resolve_skill_tree_default("long_guns_rifles_carbines_shotguns", &skills);
    assert!(sib_def.can_attempt);
    assert_eq!(sib_def.source_skill_id.as_deref(), Some("pistols_handguns"));
    assert_eq!(sib_def.effective_n, 2);
    assert_eq!(sib_def.default_penalty_delta_ext, 4);

    // Trauma Surgery is [No Default] -> cannot be attempted at N=0
    let surg = resolve_skill_tree_default("trauma_orthopedic_general_surgery", &skills);
    assert!(!surg.can_attempt);
}

#[test]
fn test_skill_point_cost_formula_swimming_vs_helicopter() {
    let avg_chars = CharacterCharacteristics::default();
    let avg_apts = CharacterAptitudes::default();

    // 1. Swimming & Diving (Difficulty 1, PHY) at human average (C=10, APT=0, FOC=10, INS=10)
    let swim_n1_exp = compute_skill_step_sp_cost(
        "swimming_diving",
        1,
        SkillTrainingMode::Experience,
        &avg_chars,
        &avg_apts,
    );
    assert_eq!(swim_n1_exp.difficulty_rating, 1);
    assert_eq!(swim_n1_exp.final_sp_cost, 6);

    let swim_n1_formal = compute_skill_step_sp_cost(
        "swimming_diving",
        1,
        SkillTrainingMode::FormalTraining,
        &avg_chars,
        &avg_apts,
    );
    assert_eq!(swim_n1_formal.final_sp_cost, 5);

    // 2. Piloting (Rotary-Wing / Helicopter & VTOL) (Difficulty 5, PHY/KNO) at human average
    let heli_n1_formal = compute_skill_step_sp_cost(
        "piloting_rotary_wing_helicopter",
        1,
        SkillTrainingMode::FormalTraining,
        &avg_chars,
        &avg_apts,
    );
    let heli_n2_formal = compute_skill_step_sp_cost(
        "piloting_rotary_wing_helicopter",
        2,
        SkillTrainingMode::FormalTraining,
        &avg_chars,
        &avg_apts,
    );
    let heli_n3_formal = compute_skill_step_sp_cost(
        "piloting_rotary_wing_helicopter",
        3,
        SkillTrainingMode::FormalTraining,
        &avg_chars,
        &avg_apts,
    );
    assert_eq!(heli_n1_formal.difficulty_rating, 5);
    assert_eq!(heli_n1_formal.final_sp_cost, 13);
    assert_eq!(heli_n2_formal.final_sp_cost, 21);
    assert_eq!(heli_n3_formal.final_sp_cost, 34);

    // Unassisted experience for Helicopter Piloting is markedly more expensive (19 / 31 / 50 SP)
    let heli_n1_exp = compute_skill_step_sp_cost(
        "piloting_rotary_wing_helicopter",
        1,
        SkillTrainingMode::Experience,
        &avg_chars,
        &avg_apts,
    );
    assert_eq!(heli_n1_exp.final_sp_cost, 19);

    // 3. Gifted aviation student (KIN=15, DEX=14, FOC=14, INS=13, APT_KIN=+2)
    let gifted_chars = CharacterCharacteristics {
        kin: 15,
        dex: 14,
        foc: 14,
        ins: 13,
        ..Default::default()
    };
    let gifted_apts = CharacterAptitudes {
        apt_kin: 2,
        ..Default::default()
    };

    let heli_gifted_n1 = compute_skill_step_sp_cost(
        "piloting_rotary_wing_helicopter",
        1,
        SkillTrainingMode::FormalTraining,
        &gifted_chars,
        &gifted_apts,
    );
    assert!(heli_gifted_n1.final_sp_cost < heli_n1_formal.final_sp_cost);
    assert_eq!(heli_gifted_n1.final_sp_cost, 6);
}

#[test]
fn test_psyche_friction_check_and_drift_threshold() {
    let params = PsycheFrictionCheckParams {
        trait_id: PsycheTraitId::Belonging,
        trait_score: 16,
        violated_pole: PsycheViolationPole::HighPole,
        dis: 12,
        has_sere_training: false,
        delta_int: 0,
        delta_ext: 0,
    };
    assert_eq!(psyche_deviation(16), 6);
    assert!(triggers_psyche_friction_check(
        16,
        PsycheViolationPole::HighPole
    ));

    let contest = build_psyche_friction_contest(&params);
    assert_eq!((contest.player.tn_eff(), contest.gm.tn_eff()), (19, 15));

    let clean = evaluate_psyche_friction_roll(&params, &[(12, 10)], (7, 7));
    assert!(clean.triggered);
    assert_eq!(
        clean.resolution_kind,
        PsycheFrictionResolutionKind::CleanOverride
    );
    assert_eq!(
        (clean.delta_int_penalty_gained, clean.drift_marks_gained),
        (0, 1)
    );

    let strained = evaluate_psyche_friction_roll(&params, &[(12, 10)], (9, 8));
    assert_eq!(
        strained.resolution_kind,
        PsycheFrictionResolutionKind::StrainedOverride
    );
    assert_eq!(
        (
            strained.delta_int_penalty_gained,
            strained.drift_marks_gained
        ),
        (2, 1)
    );

    let balk = evaluate_psyche_friction_roll(&params, &[(9, 8)], (9, 8));
    assert_eq!(
        balk.resolution_kind,
        PsycheFrictionResolutionKind::BalkOrFreeze
    );
    assert_eq!((balk.hesitation_ticks, balk.drift_marks_gained), (6, 0));

    assert_eq!(psyche_drift_threshold(12), 3);
    let d1 = apply_psyche_drift_mark(16, 2, 1, 12, None);
    assert!(d1.shifted && d1.new_score == 15 && d1.remaining_drift_marks == 0);
}

#[test]
fn test_conviction_surge_mechanics() {
    let profile = PsycheProfile {
        blg: 16,
        slf: 5,
        ..Default::default()
    };
    let surge = evaluate_conviction_surge(
        &profile,
        4,
        false,
        Some(ConvictionPrincipleArchetype::AltruisticOrTribalSacrifice),
    );
    assert!(surge.eligible && surge.ignores_fatigue_and_shock_time_penalty);
    assert_eq!(
        (
            surge.adjusted_delta_int,
            surge.surge_delta_under,
            surge.tactical_pool_bonus
        ),
        (-2, 4, 2)
    );
}

#[test]
fn test_marcus_vs_nadia_cognitive_dissonance_walkthrough() {
    let nadia = PsycheProfile {
        opn: 16,
        blg: 16,
        ..Default::default()
    };
    let state = SocialComposureState::new(11, 11);
    assert_eq!(state.max_cmp, 5);

    let read = evaluate_empathy_read(&nadia, 2);
    assert_eq!(read.revealed_traits.len(), 2);
    assert!(read.detects_psyche_wedge_tension);

    let vectors = [
        SocialArgumentVector::EmpiricalEvidenceLogicNovelIdeas,
        SocialArgumentVector::GroupConsensusLoyaltySharedIdentity {
            asks_to_betray_group: true,
        },
    ];
    let exchange = evaluate_social_exchange_wounds(&nadia, &state, &vectors, 2, None);
    assert_eq!(
        (
            exchange.argument_eval.resonance_delta_ext,
            exchange.argument_eval.clash_delta_ext,
            exchange.argument_eval.net_delta_ext
        ),
        (-6, 6, 0)
    );
    assert!(exchange.argument_eval.triggers_dual_psyche_wedge);
    assert!(exchange.wounds_inflicted.contains(&SocialWoundKind::Doubt));
    assert!(
        exchange
            .wounds_inflicted
            .contains(&SocialWoundKind::CognitiveDissonance)
    );
    assert_eq!(
        (
            exchange.updated_state.doubt_fractures,
            exchange.updated_state.dissonance_index,
            exchange.next_turn_dissonance_bleed_delta_int
        ),
        (1, 2, 4)
    );

    let denial = resolve_cognitive_dissonance(
        &exchange.updated_state,
        11,
        DissonanceResolutionPath::DogmaticDenial {
            dis_check_successes: 0,
        },
    );
    assert_eq!(denial.dogmatic_denial_tn, Some(24));

    let conversion = resolve_cognitive_dissonance(
        &exchange.updated_state,
        11,
        DissonanceResolutionPath::ConversionDefection {
            violated_trait: PsycheTraitId::Belonging,
        },
    );
    assert_eq!(conversion.updated_state.dissonance_index, 0);
    assert_eq!(
        conversion.psyche_drift_mark_awarded,
        Some(PsycheTraitId::Belonging)
    );
}

#[test]
fn test_contacts_favors_cover_identities_and_safehouse_compromise() {
    let contact = ContactProfile {
        reach_access_tier: 3,
        reliability_trust: 4,
        exposure_burn_risk: 1,
    };
    let clean_favor = evaluate_contact_favor_request(ContactFavorRequestInput {
        contact,
        favor: FavorSeverityTier::Major,
        required_reach_tier: 3,
        jurisdiction_heat: 5,
        check: PlayerCheckInput {
            skill_n: 3,
            control_c: 14,
            internal_mod: 0,
            known_tool_mod: 0,
            pairs: &[(11, 10), (9, 8), (5, 5)],
        },
        gm_pair: (7, 6),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert_eq!(
        clean_favor.outcome_kind,
        ContactFavorOutcomeKind::GrantedCleanly
    );
    assert!(clean_favor.favor_granted && !clean_favor.contact_burned);
    assert_eq!(clean_favor.total_hidden_delta_ext, 8);
    assert_eq!(clean_favor.exposure_increase, 1);

    let debt_favor = evaluate_contact_favor_request(ContactFavorRequestInput {
        contact,
        favor: FavorSeverityTier::Major,
        required_reach_tier: 3,
        jurisdiction_heat: 5,
        check: PlayerCheckInput {
            skill_n: 3,
            control_c: 14,
            internal_mod: 0,
            known_tool_mod: 0,
            pairs: &[(11, 10), (5, 5), (5, 5)],
        },
        gm_pair: (8, 7),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert_eq!(
        debt_favor.outcome_kind,
        ContactFavorOutcomeKind::GrantedWithReciprocalDebt
    );
    assert!(debt_favor.reciprocal_favor_owed);
    assert!((debt_favor.cost_multiplier - 1.5).abs() < 1e-6);

    let burned_favor = evaluate_contact_favor_request(ContactFavorRequestInput {
        contact,
        favor: FavorSeverityTier::Major,
        required_reach_tier: 4,
        jurisdiction_heat: 6,
        check: PlayerCheckInput {
            skill_n: 2,
            control_c: 10,
            internal_mod: 0,
            known_tool_mod: 0,
            pairs: &[(4, 4), (4, 4)],
        },
        gm_pair: (13, 13),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert_eq!(
        burned_favor.outcome_kind,
        ContactFavorOutcomeKind::BurnedOrCompromised
    );
    assert!(burned_favor.contact_burned);
    assert_eq!(burned_favor.caller_heat_added, 2);

    // Layered Cover Identities & Scrutiny
    assert_eq!(canonical_cover_identity_catalog().len(), 4);
    assert_eq!(
        CoverIdentityTier::from_code_str("COVER_TIER_3_BIOMETRIC"),
        Some(CoverIdentityTier::Tier3DeepBiometricCreditLegend)
    );

    let tier2_bio_audit = evaluate_cover_identity_scrutiny(CoverIdentityScrutinyInput {
        tier: CoverIdentityTier::Tier2DatabaseSeededAlias,
        scrutiny: CoverScrutinyLevel::BiometricAuditOrFederalCrossCheck,
        cover_heat: 4,
        check: PlayerCheckInput {
            skill_n: 3,
            control_c: 13,
            internal_mod: 0,
            known_tool_mod: 0,
            pairs: &[(5, 5), (5, 4), (4, 4)],
        },
        gm_pair: (12, 12),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert_eq!(tier2_bio_audit.total_hidden_delta_ext, 10);
    assert!(!tier2_bio_audit.passed);
    assert!(tier2_bio_audit.cover_burned);

    let tier3_bio_clean = evaluate_cover_identity_scrutiny(CoverIdentityScrutinyInput {
        tier: CoverIdentityTier::Tier3DeepBiometricCreditLegend,
        scrutiny: CoverScrutinyLevel::BiometricAuditOrFederalCrossCheck,
        cover_heat: 2,
        check: PlayerCheckInput {
            skill_n: 3,
            control_c: 14,
            internal_mod: 0,
            known_tool_mod: 0,
            pairs: &[(12, 11), (10, 9), (9, 8)],
        },
        gm_pair: (8, 8),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert_eq!(tier3_bio_clean.total_hidden_delta_ext, 2);
    assert!(tier3_bio_clean.passed && !tier3_bio_clean.cover_flagged);

    let clean_burn =
        evaluate_cover_identity_burn(CoverIdentityTier::Tier3DeepBiometricCreditLegend, 7, false);
    assert_eq!((clean_burn.heat_shed, clean_burn.new_personal_heat), (4, 3));
    let dirty_burn =
        evaluate_cover_identity_burn(CoverIdentityTier::Tier3DeepBiometricCreditLegend, 7, true);
    assert_eq!((dirty_burn.heat_shed, dirty_burn.new_personal_heat), (2, 5));

    // Safehouses & Returning-Hot Compromise Checks
    assert_eq!(canonical_safehouse_catalog().len(), 4);
    let faraday_safe = evaluate_safehouse_compromise_check(SafehouseCompromiseInput {
        tier: SafehouseTier::HardenedFaradayWorkshop,
        returning_heat: 5,
        actively_tailed: false,
        rf_hygiene_breached: true,
        check: PlayerCheckInput {
            skill_n: 3,
            control_c: 13,
            internal_mod: 0,
            known_tool_mod: 0,
            pairs: &[(12, 11), (10, 9), (8, 8)],
        },
        gm_pair: (8, 8),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert!(faraday_safe.faraday_blocked_rf_leak);
    assert_eq!(faraday_safe.total_hidden_delta_ext, 0);
    assert_eq!(
        faraday_safe.status,
        SafehouseCompromiseStatus::SecureUndetected
    );

    let motel_raid = evaluate_safehouse_compromise_check(SafehouseCompromiseInput {
        tier: SafehouseTier::OffGridSquatMotel,
        returning_heat: 6,
        actively_tailed: true,
        rf_hygiene_breached: true,
        check: PlayerCheckInput {
            skill_n: 2,
            control_c: 10,
            internal_mod: 0,
            known_tool_mod: 0,
            pairs: &[(4, 4), (4, 3)],
        },
        gm_pair: (12, 12),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert_eq!(motel_raid.total_hidden_delta_ext, 14);
    assert_eq!(
        motel_raid.status,
        SafehouseCompromiseStatus::CompromisedRaidImminent
    );
    assert!(motel_raid.must_abandon);
    assert_eq!(motel_raid.warning_lead_min, 2);
}

#[test]
fn test_cuf_training_cap_live_exposure_and_domain_transfer() {
    // Training advances 0 -> 1, then blocks at CUF_TRAINING_CAP = 1
    let r0 = apply_cuf_advancement(
        0,
        0,
        StressDomainKind::LethalViolence,
        CufAdvancementSource::SafeOrSimulatedTraining,
    );
    assert!(r0.advanced);
    assert!(!r0.blocked_by_training_cap);
    assert_eq!(r0.new_cuf_n, 1);
    assert_eq!(
        r0.newly_conditioned_domain,
        Some(StressDomainKind::LethalViolence)
    );

    let r1_blocked = apply_cuf_advancement(
        1,
        0,
        StressDomainKind::LethalViolence,
        CufAdvancementSource::SafeOrSimulatedTraining,
    );
    assert!(!r1_blocked.advanced);
    assert!(r1_blocked.blocked_by_training_cap);
    assert_eq!(r1_blocked.new_cuf_n, 1);

    // Live crisis exposure advances 1 -> 2 at threshold max(2, 1 + 1) = 2 marks, up to 6
    let partial = apply_cuf_advancement(
        1,
        0,
        StressDomainKind::MedicalTrauma,
        CufAdvancementSource::LiveCrisisExposure { marks_gained: 1 },
    );
    assert!(!partial.advanced);
    assert_eq!((partial.new_cuf_n, partial.remaining_exposure_marks), (1, 1));

    let promoted = apply_cuf_advancement(
        1,
        1,
        StressDomainKind::MedicalTrauma,
        CufAdvancementSource::LiveCrisisExposure { marks_gained: 1 },
    );
    assert!(promoted.advanced);
    assert_eq!(
        (promoted.new_cuf_n, promoted.remaining_exposure_marks, promoted.exposure_threshold),
        (2, 0, 3)
    );

    // Cap at CUF_MAX_RANK = 6
    let capped = apply_cuf_advancement(
        6,
        5,
        StressDomainKind::LethalViolence,
        CufAdvancementSource::LiveCrisisExposure { marks_gained: 4 },
    );
    assert!(!capped.advanced);
    assert_eq!(capped.new_cuf_n, 6);

    // Broad domain suitability: full in conditioned domain, max(1, N - 1) in unfamiliar domain
    let trained_domains = [StressDomainKind::MedicalTrauma];
    assert_eq!(effective_cuf_rank(0, &trained_domains, StressDomainKind::LethalViolence), 0);
    assert_eq!(effective_cuf_rank(4, &trained_domains, StressDomainKind::MedicalTrauma), 4);
    assert_eq!(effective_cuf_rank(4, &trained_domains, StressDomainKind::LethalViolence), 3);
    assert_eq!(effective_cuf_rank(1, &trained_domains, StressDomainKind::LethalViolence), 1);
}

#[test]
fn test_cuf_morale_and_ooda_skill_gating() {
    // CUF 0 rolls 1 pair with +2 unblooded startle Delta_int; CUF 1 rolls 1 pair with 0 startle;
    // CUF 3 rolls 3 pairs with 0 startle.
    assert_eq!(cuf_morale_check_params(0), (1, 2));
    assert_eq!(cuf_morale_check_params(1), (1, 0));
    assert_eq!(cuf_morale_check_params(3), (3, 0));

    let green = evaluate_combat_morale_roll(&CombatMoraleRollInput {
        dis: 12,
        delta_mot: 0,
        delta_int: 0,
        delta_morale: 4,
        is_veteran_or_sere: false,
        cuf_n: Some(0),
        current_morale: MoraleState::Steady,
        player_pairs: &[(5, 5)],
        gm_pair: (10, 10),
    });
    // CUF 0 vs CUF 1 with identical miss: CUF 0 has +2 startle Delta_int (carry_out=-8 vs -6)
    let drilled = evaluate_combat_morale_roll(&CombatMoraleRollInput {
        dis: 12,
        delta_mot: 0,
        delta_int: 0,
        delta_morale: 4,
        is_veteran_or_sere: false,
        cuf_n: Some(1),
        current_morale: MoraleState::Steady,
        player_pairs: &[(5, 5)],
        gm_pair: (10, 10),
    });
    assert_eq!(green.contested_roll.player_outcome.steps[0].carry_out, -8);
    assert_eq!(drilled.contested_roll.player_outcome.steps[0].carry_out, -6);

    let vet = evaluate_combat_morale_roll(&CombatMoraleRollInput {
        dis: 12,
        delta_mot: 0,
        delta_int: 0,
        delta_morale: 4,
        is_veteran_or_sere: false,
        cuf_n: Some(3),
        current_morale: MoraleState::Steady,
        player_pairs: &[(10, 10), (11, 11), (12, 12)],
        gm_pair: (10, 10),
    });
    assert_eq!(vet.contested_roll.player_outcome.steps.len(), 3);

    // Brave raw recruit (DIS 14, CUF 0) vs trained recruit (CUF 1) vs veteran (CUF 3, Tactics N=3)
    let default_ctx = StartingTickContext {
        ooda: 12,
        awareness_margin: 2,
        base_surprise_penalty_ticks: 10,
        d_cog: 14,
        dis: 12,
        ..Default::default()
    };
    assert_eq!(
        compute_starting_tick_with_context(&default_ctx).starting_tick,
        compute_starting_tick(12, 2, 10, 14, 12)
    );

    let brave_recruit = compute_starting_tick_with_context(&StartingTickContext {
        ooda: 11,
        awareness_margin: 0,
        base_surprise_penalty_ticks: 8,
        d_cog: 10,
        dis: 14,
        domain_skill_n: 0,
        effective_cuf_n: Some(0),
        morale_state: MoraleState::Steady,
        is_live_crisis_shock: true,
    });
    let trained_recruit = compute_starting_tick_with_context(&StartingTickContext {
        ooda: 11,
        awareness_margin: 0,
        base_surprise_penalty_ticks: 8,
        d_cog: 10,
        dis: 14,
        domain_skill_n: 2,
        effective_cuf_n: Some(1),
        morale_state: MoraleState::Steady,
        is_live_crisis_shock: true,
    });
    let veteran = compute_starting_tick_with_context(&StartingTickContext {
        ooda: 11,
        awareness_margin: 0,
        base_surprise_penalty_ticks: 8,
        d_cog: 10,
        dis: 14,
        domain_skill_n: 4,
        effective_cuf_n: Some(3),
        morale_state: MoraleState::Steady,
        is_live_crisis_shock: true,
    });
    assert_eq!(brave_recruit.unblooded_startle_ticks, 4);
    assert_eq!(trained_recruit.unblooded_startle_ticks, 2);
    assert_eq!(veteran.unblooded_startle_ticks, 0);
    assert!(veteran.starting_tick < trained_recruit.starting_tick);
    assert!(trained_recruit.starting_tick < brave_recruit.starting_tick);

    // Tournament martial artist (Hand Striking N=5, CUF 1): full compression in ring, gated in sudden ambush
    let ring_params = ActionTimeFactorParams::default();
    let in_ring = evaluate_combat_action_cost(CombatActionCostInput {
        base_tc_decide: 3,
        base_tc_act: 4,
        d_cog: 10,
        skill_level_n: 5,
        apply_cognitive_offset: true,
        tempo_allocated: 0,
        weapon_balance_b: 0,
        min_total_tc_floor: 2,
        time_factor_params: &ring_params,
        effective_cuf_n: Some(1),
        is_unoriented_crisis: false,
    });
    let street_ambush = evaluate_combat_action_cost(CombatActionCostInput {
        base_tc_decide: 3,
        base_tc_act: 4,
        d_cog: 10,
        skill_level_n: 5,
        apply_cognitive_offset: true,
        tempo_allocated: 0,
        weapon_balance_b: 0,
        min_total_tc_floor: 2,
        time_factor_params: &ring_params,
        effective_cuf_n: Some(0),
        is_unoriented_crisis: true,
    });
    assert_eq!(in_ring.skill_reflex_compression, 1);
    assert_eq!(street_ambush.skill_reflex_compression, 0);
    assert_eq!(in_ring.effective_tc_decide + 1, street_ambush.effective_tc_decide);
}
