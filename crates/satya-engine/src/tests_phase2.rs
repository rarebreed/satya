use std::collections::BTreeMap;

use satya_schema::CharacterSheetRecord;

use crate::character_audit::{
    aptitudes_to_record, characteristics_to_record, verify_character_sheet_legality,
};
use crate::characteristics::{
    CharacterAptitudes, CharacterCharacteristics, CharacteristicCategory, CharacteristicCode,
    psyche_pole_descriptor,
};
use crate::combat::MoraleState;
use crate::economy_gear::DebtTier;
use crate::lifepath_catalog::{
    CareerEchelonTier, CareerFundingMode, CareerSpecialty, CareerTermTrack,
    EntryQualificationContext, HighSchoolTrack, MilitaryServiceGrade, Stage4Path,
    TermDurationPolicy,
};
use crate::lifepath_economy::{
    CareerTermConfig, LifepathBuildConfig, compute_lifepath_baseline_from_config,
    compute_skill_allocation_sp_ledger, preview_next_skill_step_sp_with_hobbies,
};
use crate::lifepath_hobbies_events::{
    FormativeLifeEventId, LifeEventChoiceBranch, PersonalHobbyId, resolve_formative_life_event,
};
use crate::psyche_social::{
    CombatMotivationKind, EmotionalTriggerKind, PsycheProfile, PsycheTraitId,
    evaluate_combat_motivation_modifier, evaluate_emotional_trigger,
};
use crate::skills_trees::lookup_skill_node;
use crate::social_combat::{
    SocialArenaKind, SocialArgumentVector, compute_argument_psyche_modifier,
    evaluate_social_standing_modifier,
};
use crate::walkthroughs::build_linnea_cho_lifepath;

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
