//! Unit tests for `satya-engine-core` (dice math, 2d20xN cascade, task resolution, action economy, characteristics).

use crate::*;
use satya_schema::{OutcomeTier, Participant, SchemaRegistry, SessionMode, SessionRole, subjects};

fn assert_close(a: f64, b: f64, tol: f64) {
    assert!(
        (a - b).abs() <= tol,
        "expected {a} to be within {tol} of {b} (diff = {})",
        (a - b).abs()
    );
}

#[test]
fn test_clt_convergence_and_negative_dice() {
    let pmf_1d6 = sum_dice_pool_pmf(1, 6, 0);
    let pmf_2d6 = sum_dice_pool_pmf(2, 6, 0);
    let pmf_4d6 = sum_dice_pool_pmf(4, 6, 0);
    let pmf_signed = sum_dice_pool_pmf(3, 6, 2);

    let s1 = compute_stats(&pmf_1d6);
    let s2 = compute_stats(&pmf_2d6);
    let s4 = compute_stats(&pmf_4d6);
    let s_signed = compute_stats(&pmf_signed);

    assert_close(s1.mean, 3.5, 1e-9);
    assert_close(s2.mean, 7.0, 1e-9);
    assert_close(s4.mean, 14.0, 1e-9);
    assert_close(s_signed.mean, 3.5, 1e-9);

    assert!(s1.skewness.abs() < 1e-9);
    assert!(s2.skewness.abs() < 1e-9);
    assert!(s4.skewness.abs() < 1e-9);
    assert!(s_signed.skewness.abs() < 1e-9);

    assert!(s1.excess_kurtosis < s2.excess_kurtosis);
    assert!(s2.excess_kurtosis < s4.excess_kurtosis);
    assert!(s4.excess_kurtosis < 0.0);
    assert!(s_signed.excess_kurtosis.abs() < s4.excess_kurtosis.abs());
}

#[test]
fn test_exploding_dice_skewness_and_gaps() {
    let pmf = single_exploding_die_pmf(6, Some(6), 3);
    let stats = compute_stats(&pmf);

    let total: f64 = pmf.values().sum();
    assert_close(total, 1.0, 1e-9);
    assert!(stats.skewness > 1.0);
    assert!(!pmf.contains_key(&6));
    assert!(!pmf.contains_key(&12));
    assert!(!pmf.contains_key(&18));

    let gumbel_pmf = exploding_pool_keep_highest_pmf(4, 6, Some(6), 3);
    let gumbel_stats = compute_stats(&gumbel_pmf);
    assert!(gumbel_stats.skewness > 0.5);
}

#[test]
fn test_order_statistics_discrete_beta_skewness() {
    let low_stats = compute_stats(&order_statistic_pmf(5, 20, 1));
    let med_stats = compute_stats(&order_statistic_pmf(5, 20, 3));
    let high_stats = compute_stats(&order_statistic_pmf(5, 20, 5));

    assert!(low_stats.skewness > 0.8);
    assert!(med_stats.skewness.abs() < 1e-9);
    assert!(high_stats.skewness < -0.8);
    assert_close(low_stats.skewness, -high_stats.skewness, 1e-9);
}

#[test]
fn test_center_distance_focus_vs_chaos() {
    let focus_pmf = center_distance_selection_pmf(3, 20, CenterDistanceMode::Closest);
    let chaos_pmf = center_distance_selection_pmf(3, 20, CenterDistanceMode::Furthest);

    assert!(focus_pmf[&10] > focus_pmf[&1]);
    assert_close(focus_pmf[&10], focus_pmf[&11], 1e-12);

    assert!(chaos_pmf[&1] > chaos_pmf[&5]);
    assert!(chaos_pmf[&5] > chaos_pmf[&10]);
    assert_close(chaos_pmf[&1], chaos_pmf[&20], 1e-12);
}

#[test]
fn test_median_gated_bimodal() {
    let pmf = median_gated_bimodal_pmf(3, 20, 11, false);
    let total: f64 = pmf.values().sum();
    assert_close(total, 1.0, 1e-9);
    assert!(pmf[&2] > pmf[&10]);
    assert!(pmf[&19] > pmf[&11]);
}

#[test]
fn test_paired_list_watershed_cascade() {
    let (bell_succ, _) = paired_list_cascade_pmfs(
        5,
        &CascadeRollConfig::simple(6, 7, 0, 0, CarryMode::MarkovStep, false, false),
    );
    assert!(bell_succ[&2] > bell_succ[&0]);
    assert!(bell_succ[&3] > bell_succ[&5]);

    let (u_succ, markov_final_y) = paired_list_cascade_pmfs(
        5,
        &CascadeRollConfig::simple(6, 7, 4, 4, CarryMode::MarkovStep, false, false),
    );
    assert!(u_succ[&0] > u_succ[&2]);
    assert!(u_succ[&5] > u_succ[&3]);
    assert!(markov_final_y[&3] > markov_final_y[&7]);
    assert!(markov_final_y[&11] > markov_final_y[&7]);
    assert_close(markov_final_y[&3], markov_final_y[&11], 1e-12);

    let (arc_succ, linear_final_y) = paired_list_cascade_pmfs(
        5,
        &CascadeRollConfig::simple(6, 7, 3, 3, CarryMode::LinearMargin, false, false),
    );
    assert!(arc_succ[&0] > arc_succ[&2]);
    assert!(arc_succ[&5] > arc_succ[&3]);
    assert!(linear_final_y[&7] > linear_final_y[&4]);
    assert!(linear_final_y[&7] > linear_final_y[&10]);
}

#[test]
fn test_multiplicative_and_satya_d20_pools() {
    let prod_pmf = multiplicative_pool_pmf(3, 6);
    let prod_stats = compute_stats(&prod_pmf);
    assert!(prod_stats.skewness > 1.2);

    let satya_pmf = count_successes_pmf(3, 20, 10, true, true);
    assert_eq!(satya_pmf.keys().max().copied(), Some(6));
    assert_close(satya_pmf[&6], (1.0_f64 / 20.0).powi(3), 1e-12);
}

#[test]
fn test_inverted_feedback_recoil_and_attractor() {
    let (ind_succ, _) = paired_list_cascade_pmfs(
        5,
        &CascadeRollConfig::simple(6, 7, 0, 0, CarryMode::MarkovStep, false, false),
    );
    let (recoil_succ, _) = paired_list_cascade_pmfs(
        5,
        &CascadeRollConfig::simple(6, 7, 3, 3, CarryMode::MarkovStep, false, true),
    );

    let ind_stats = compute_stats(&ind_succ);
    let recoil_stats = compute_stats(&recoil_succ);
    assert!(recoil_stats.variance < ind_stats.variance);
    assert!(recoil_succ[&2] > ind_succ[&2]);
    assert!(recoil_succ[&0] < ind_succ[&0]);
    assert!(recoil_succ[&5] < ind_succ[&5]);

    let (_, neg_cum_y) = paired_list_cascade_pmfs(
        5,
        &CascadeRollConfig::simple(6, 11, 2, 2, CarryMode::CumulativeSnowball, false, true),
    );
    let y_stats = compute_stats(&neg_cum_y);
    assert!(y_stats.mean > 10.0);
}

#[test]
fn test_signed_margin_degrees_of_failure() {
    let fresh = paired_list_signed_margin_pmfs(
        5,
        &CascadeRollConfig {
            sides: 10,
            characteristic_c: 10,
            delta_over: 0,
            delta_under: 3,
            mode: CarryMode::CumulativeSnowball,
            count_under_as_success: true,
            invert_feedback: false,
            botch_rule: BotchRule::CeilingBreach,
            margin_aggregation: MarginAggregation::PiecewiseZeroFloor,
        },
    );
    assert_close(fresh.prob_botch_failure, 0.0, 1e-12);
    assert_close(
        fresh.prob_any_success + fresh.prob_clean_failure + fresh.prob_botch_failure,
        1.0,
        1e-9,
    );

    let fatigued = paired_list_signed_margin_pmfs(
        5,
        &CascadeRollConfig {
            sides: 10,
            characteristic_c: 10,
            delta_over: 4,
            delta_under: 3,
            mode: CarryMode::CumulativeSnowball,
            count_under_as_success: true,
            invert_feedback: false,
            botch_rule: BotchRule::CeilingBreach,
            margin_aggregation: MarginAggregation::PiecewiseZeroFloor,
        },
    );
    assert!(fatigued.prob_botch_failure > 0.15);
    assert!(fatigued.signed_margin_pmf.get(&-1).copied().unwrap_or(0.0) > 0.0);
    assert!(fatigued.signed_margin_pmf.get(&-2).copied().unwrap_or(0.0) > 0.0);
    assert_close(
        fatigued.prob_any_success + fatigued.prob_clean_failure + fatigued.prob_botch_failure,
        1.0,
        1e-9,
    );

    let overrun = paired_list_signed_margin_pmfs(
        5,
        &CascadeRollConfig {
            sides: 10,
            characteristic_c: 7,
            delta_over: 3,
            delta_under: 2,
            mode: CarryMode::MarkovStep,
            count_under_as_success: true,
            invert_feedback: false,
            botch_rule: BotchRule::OverrunK,
            margin_aggregation: MarginAggregation::PiecewiseZeroFloor,
        },
    );
    let ceil_at_7 = paired_list_signed_margin_pmfs(
        5,
        &CascadeRollConfig {
            sides: 10,
            characteristic_c: 7,
            delta_over: 3,
            delta_under: 2,
            mode: CarryMode::MarkovStep,
            count_under_as_success: true,
            invert_feedback: false,
            botch_rule: BotchRule::CeilingBreach,
            margin_aggregation: MarginAggregation::PiecewiseZeroFloor,
        },
    );
    assert!(overrun.prob_botch_failure > ceil_at_7.prob_botch_failure);

    let novice_n2 = paired_list_signed_margin_pmfs(
        2,
        &CascadeRollConfig::simple(10, 8, 3, 1, CarryMode::MarkovStep, true, false),
    );
    let journeyman_n4 = paired_list_signed_margin_pmfs(
        4,
        &CascadeRollConfig::simple(10, 8, 3, 2, CarryMode::MarkovStep, true, false),
    );
    let master_n6 = paired_list_signed_margin_pmfs(
        6,
        &CascadeRollConfig::simple(10, 8, 3, 4, CarryMode::MarkovStep, true, false),
    );
    assert!(novice_n2.prob_botch_failure > journeyman_n4.prob_botch_failure);
    assert!(journeyman_n4.prob_botch_failure > master_n6.prob_botch_failure);
    assert!(novice_n2.prob_any_success < journeyman_n4.prob_any_success);
    assert!(journeyman_n4.prob_any_success < master_n6.prob_any_success);
    assert!(
        novice_n2.signed_margin_pmf.get(&-4).copied().unwrap_or(0.0)
            > master_n6.signed_margin_pmf.get(&-4).copied().unwrap_or(0.0)
    );
}

#[test]
fn test_probability_md_k20_calibration_and_game_engine_evaluator() {
    let params = CascadeTaskParams::new_k20(3, 10, 0, 0);
    assert_eq!(params.tn_eff(), 21);
    assert_eq!(params.effective_delta_under(), 6);

    let odds = params.exact_odds();
    let stats = compute_stats(&odds.signed_margin_pmf);
    assert_close(odds.prob_any_success * 100.0, 70.10, 0.01);
    assert_close(odds.prob_botch_failure * 100.0, 3.56, 0.01);
    assert_close(odds.prob_success_with_complication * 100.0, 0.32, 0.01);
    assert_close(stats.mean, 1.40, 0.01);

    let registry = SchemaRegistry::default();
    let meta = registry
        .build_metadata(
            99,
            subjects::TTRPG_MECHANICS,
            1,
            "sector-4",
            SessionMode::Ttrpg,
        )
        .unwrap();
    let actor = Participant::human("u-sara", "sara_v", "Sara", SessionRole::Player);
    let (event, outcome) = evaluate_satya_cascade_task(
        CascadeEventContext {
            metadata: meta,
            actor,
            target_participants: vec![],
            skill_name: "Airlock Bypass".to_string(),
            combat_stance: None,
            fatigue_level: 0,
            wound_shock_index: 0.0,
        },
        &params,
        &[(7, 8), (1, 2), (15, 14)],
    );
    assert_eq!(outcome.total_successes, 1);
    assert_eq!(outcome.raw_botches, 1);
    assert_eq!(outcome.signed_margin, 1);
    assert_eq!(
        outcome.outcome_kind,
        CascadeOutcomeKind::SuccessWithComplication
    );
    assert_eq!(event.outcome_tier, OutcomeTier::PartialSuccess);
    assert_eq!(event.dice_rolled_d20, vec![7, 8, 1, 2, 15, 14]);
}

#[test]
fn test_contested_cascade_hybrid_and_live_rolls() {
    let contested_std = ContestedCascadeTaskParams::new_hybrid_environment(
        3,
        10,
        0,
        0,
        1,
        0,
        ContestedTieRule::HybridSignedMargin,
    );
    let odds = contested_std.exact_contested_odds();
    assert_close(
        odds.prob_total_win + odds.prob_clean_failure + odds.prob_botch_failure,
        1.0,
        1e-9,
    );
    assert_close(odds.prob_clean_or_extraordinary_win * 100.0, 59.50, 0.05);
    assert_close(odds.prob_grazing_tie_partial * 100.0, 10.50, 0.05);
    assert_close(odds.prob_lucky_break_partial * 100.0, 5.14, 0.05);

    // Live roll check: Grazing Tie (Player rolls 1 success, GM rolls 1 success)
    let graze_roll =
        contested_std.evaluate_contested_pairs(&[(12, 10), (5, 5), (5, 5)], &[(12, 10)]);
    assert_eq!(
        graze_roll.contested_kind,
        ContestedOutcomeKind::GrazingTieSuccess
    );
    assert_eq!(graze_roll.outcome_tier, OutcomeTier::PartialSuccess);

    // Live roll check: Lucky Break (Player rolls Clean Miss 0, GM botches with snake-eyes 2)
    let lucky_roll =
        contested_std.evaluate_contested_pairs(&[(10, 10), (12, 14), (10, 10)], &[(1, 1)]);
    assert_eq!(lucky_roll.player_outcome.total_successes, 0);
    assert_eq!(lucky_roll.player_outcome.signed_margin, 0);
    assert!(lucky_roll.gm_outcome.signed_margin < 0);
    // Verify 4-point Tiered 1-Pair GM Resistance Rule
    let tiered_std = ContestedCascadeTaskParams::new_tiered_environment(
        3,
        10,
        0,
        0,
        0,
        ContestedTieRule::HybridSignedMargin,
    );
    let tiered_odds = tiered_std.exact_contested_odds();
    assert_close(
        tiered_odds.prob_total_win
            + tiered_odds.prob_clean_failure
            + tiered_odds.prob_botch_failure,
        1.0,
        1e-9,
    );
    // Live roll check: GM rolls 28 against TN_GM=21 (over by 7 -> 2 successes at 4-pt step!)
    let tiered_roll =
        tiered_std.evaluate_contested_pairs(&[(12, 10), (12, 10), (5, 5)], &[(15, 13)]);
    assert_eq!(tiered_roll.player_outcome.total_successes, 2);
    assert_eq!(tiered_roll.gm_outcome.total_successes, 2);
    assert_eq!(
        tiered_roll.contested_kind,
        ContestedOutcomeKind::GrazingTieSuccess
    );

    // Verify CleanFailure > BotchFailure across Trivial..Hard for N=3, C=10
    for ext in [-8, -4, 0, 8] {
        let tier_odds = ContestedCascadeTaskParams::new_tiered_environment(
            3,
            10,
            0,
            0,
            ext,
            ContestedTieRule::HybridSignedMargin,
        )
        .exact_contested_odds();
        assert!(
            tier_odds.prob_clean_failure > tier_odds.prob_botch_failure,
            "expected clean_failure > botch_failure at ext={ext}: clean={} botch={}",
            tier_odds.prob_clean_failure,
            tier_odds.prob_botch_failure
        );
    }

    // Verify GM botch cushions minor player botch when ΔM >= 0, while ΔM < 0 stays BotchFailure
    assert_eq!(
        classify_contested_outcome(0, 0, -1, 0, 0, -2, ContestedTieRule::HybridSignedMargin),
        (ContestedOutcomeKind::CleanFailure, 1)
    );
    assert_eq!(
        classify_contested_outcome(0, 0, -2, 0, 0, -1, ContestedTieRule::HybridSignedMargin),
        (ContestedOutcomeKind::BotchFailure, -1)
    );

    // Fresh Grandmaster (N=8, C=10, Ext=0) has 0.0% floor-breach complications and <0.1% botch failure
    let gm_odds = ContestedCascadeTaskParams::new_tiered_environment(
        8,
        10,
        0,
        0,
        0,
        ContestedTieRule::HybridSignedMargin,
    )
    .exact_contested_odds();
    assert_close(gm_odds.prob_floor_breach_partial, 0.0, 1e-12);
    assert!(gm_odds.prob_botch_failure < 0.001);

    // Battered (Δ_int = +6) botch failure still decreases monotonically with Skill N
    let mut prev_botch = 1.0;
    for n in [1, 3, 5, 8] {
        let battered_odds = ContestedCascadeTaskParams::new_tiered_environment(
            n,
            10,
            6,
            0,
            0,
            ContestedTieRule::HybridSignedMargin,
        )
        .exact_contested_odds();
        assert!(
            battered_odds.prob_botch_failure < prev_botch,
            "expected battered botch to decrease at N={n}: curr={} prev={prev_botch}",
            battered_odds.prob_botch_failure
        );
        prev_botch = battered_odds.prob_botch_failure;
    }
}

#[test]
fn test_task_gate_classes_and_tool_dependency_tiers() {
    // Class A untrained (N=0, no talent) -> N=1, gate_delta_ext = +4
    let res_a = resolve_task_gate_and_tools(
        TaskGateClass::ClassA,
        0,
        0,
        4,
        ToolDependency::None,
        ToolQualityTier::NoTools,
    );
    assert!(res_a.allowed);
    assert_eq!(res_a.effective_skill_n, 1);
    assert_eq!(res_a.gate_delta_ext, 4);
    assert_eq!(res_a.tool_delta_mod, 0);
    assert!(res_a.used_defaulting);

    // Class B untrained with sibling N_parent = 3 -> N = 2, gate_delta_ext = +4
    let res_b = resolve_task_gate_and_tools(
        TaskGateClass::ClassB,
        0,
        3,
        4,
        ToolDependency::Situational,
        ToolQualityTier::Improvised,
    );
    assert!(res_b.allowed);
    assert_eq!(res_b.effective_skill_n, 2);
    assert_eq!(res_b.gate_delta_ext, 4);
    assert_eq!(res_b.tool_delta_mod, 4);
    assert!(res_b.improvised_wear_on_floor_breach);

    // Class C [Locked] when N < min_skill_n
    let res_c_locked = resolve_task_gate_and_tools(
        TaskGateClass::ClassC { min_skill_n: 2 },
        1,
        3,
        4,
        ToolDependency::Mandatory,
        ToolQualityTier::StandardKit,
    );
    assert!(!res_c_locked.allowed);
    assert!(res_c_locked.lock_reason.is_some());

    // [Tool: Mandatory] + NoTools -> [Locked] even if trained
    let res_no_tools = resolve_task_gate_and_tools(
        TaskGateClass::ClassB,
        3,
        0,
        4,
        ToolDependency::Mandatory,
        ToolQualityTier::NoTools,
    );
    assert!(!res_no_tools.allowed);
}

#[test]
fn test_composite_and_supporting_characteristic_formulas() {
    // Sarah: DEX 13, TAC 12 -> floor((13 + 12)/2) = 12
    assert_eq!(compute_composite_characteristic(13, 12), 12);
    // Marcus: DEX 14, FOC 15 -> floor((14 + 15)/2) = 14
    assert_eq!(compute_composite_characteristic(14, 15), 14);
    // Supporting characteristic shortfall: Min DIS >= 13, character has DIS = 11 -> shortfall 2 -> +4 Delta_ext
    assert_eq!(
        compute_supporting_characteristic_shortfall_penalty(11, 13),
        4
    );
    assert_eq!(
        compute_supporting_characteristic_shortfall_penalty(13, 13),
        0
    );
}

#[test]
fn test_complementary_synergy_dual_skill_and_project_clocks() {
    // Elena's Intrusion Hack (§7.3): Dual-Skill Gate (Intrusion N=4, Cryptography N=2) -> N_eff = 3
    assert_eq!(compute_dual_skill_pool(4, 2), 3);
    assert_eq!(compute_dual_skill_pool(3, 2), 2);

    // Extraordinary setup (3 successes, margin +3) -> Delta_ext -4, delta_over = 8
    let syn = evaluate_complementary_setup_synergy(3, 3);
    assert_eq!(syn.delta_ext_mod, -4);
    assert_eq!(syn.delta_over_carry, 8);

    let base = ContestedCascadeTaskParams::new_tiered_environment(
        3,
        15,
        0,
        -2,
        6,
        ContestedTieRule::HybridSignedMargin,
    );
    let boosted = base.with_complementary_synergy(syn);
    assert_eq!(boosted.player.tn_eff(), 14);
    assert_eq!(boosted.gm.tn_eff(), 19); // 21 - (6 - 4) = 19
    assert_eq!(boosted.player.delta_over, 8);

    // Verify exact worked example 7.3 (Elena's Hack: (11,9)=20->succ, (6,5)+8=19->succ, (14,12)+8=34->succ; GM (10,8)=18 <= 19 -> 0)
    let out = boosted.evaluate_contested_pairs(&[(11, 9), (6, 5), (14, 12)], &[(10, 8)]);
    assert_eq!(out.player_outcome.total_successes, 3);
    assert_eq!(out.gm_outcome.total_successes, 0);
    assert_eq!(
        out.contested_kind,
        ContestedOutcomeKind::ExtraordinarySuccess
    );
    assert!((out.contested_kind.duration_multiplier(out.net_successes) - 0.70).abs() < 1e-6);

    // Extended project clock
    let mut clock = ExtendedProjectClock::new("Synthesize Antitoxin", 10);
    let step1 = clock.apply_contested_roll(&out);
    assert_eq!(step1.accumulated_successes, 3);
    assert!(!step1.is_completed);
}

#[test]
fn test_worked_examples_7_1_and_7_2_and_master_benchmarks() {
    // §7.1 Sarah's Lockpick
    let sarah = get_canonical_task_preset("sarah_lockpick").to_contested_params();
    assert_eq!(sarah.player.tn_eff(), 19);
    assert_eq!(sarah.gm.tn_eff(), 17);
    let sarah_roll = sarah.evaluate_contested_pairs(&[(11, 9), (7, 6), (12, 10)], &[(9, 9)]);
    assert_eq!(sarah_roll.player_outcome.total_successes, 2);
    assert_eq!(sarah_roll.gm_outcome.total_successes, 1);
    assert_eq!(
        sarah_roll.contested_kind,
        ContestedOutcomeKind::CleanSuccess
    );

    // §7.2 Marcus's Trauma Surgery (delta_under = 6 - 1 = 5; Floor breach on Pair 2: (1,1) - 5 = -3 < 2 - 4 = -2)
    let marcus = get_canonical_task_preset("marcus_surgery").to_contested_params();
    assert_eq!(marcus.player.tn_eff(), 15);
    assert_eq!(marcus.gm.tn_eff(), 17);
    let marcus_roll =
        marcus.evaluate_contested_pairs(&[(8, 6), (1, 1), (12, 11), (9, 8)], &[(10, 6)]);
    assert_eq!(marcus_roll.player_outcome.total_successes, 2);
    assert_eq!(marcus_roll.player_outcome.raw_botches, 1);
    assert_eq!(marcus_roll.gm_outcome.total_successes, 0);
    assert_eq!(
        marcus_roll.contested_kind,
        ContestedOutcomeKind::SuccessWithFloorBreach
    );

    assert_eq!(list_master_task_benchmarks().len(), 22);
}

#[test]
fn test_spectrum_and_population_tiers() {
    assert_eq!(spectrum_to_controlling_scale(50.0), 10);
    assert_eq!(spectrum_to_controlling_scale(0.0), 1);
    assert_eq!(spectrum_to_controlling_scale(100.0), 20);
    assert!((controlling_scale_to_spectrum(10) - 50.0).abs() < 1e-6);

    assert_eq!(
        PopulationTier::from_controlling_scale(2),
        PopulationTier::SeverelyImpaired
    );
    assert_eq!(
        PopulationTier::from_controlling_scale(10),
        PopulationTier::HumanMedian
    );
    assert_eq!(
        PopulationTier::from_controlling_scale(18),
        PopulationTier::PeakUnaugmented
    );
    assert_eq!(
        PopulationTier::from_controlling_scale(20),
        PopulationTier::AugmentedApex
    );
    assert_eq!(PopulationTier::base_tn(10), 21);
    assert_eq!(PopulationTier::base_tn(15), 16);
}

#[test]
fn test_all_10_derived_characteristics_and_aptitudes() {
    let chars = CharacterCharacteristics {
        spd: 14,
        for_stat: 12,
        kin: 14,
        hlt: 13,
        fit: 12,
        mas_kg: 84.0,
        hgt_m: 1.90,
        ana: 15,
        cre: 12,
        foc: 13,
        itu: 14,
        ins: 12,
        sig: 15,
        hea: 11,
        dis: 14,
        ..Default::default()
    };

    let derived = chars.compute_derived(2);
    // POW = (12 * 14) / 10 = 16.8
    assert!((derived.pow_striking_power - 16.8).abs() < 1e-6);
    // MMF = (84 / 70) * 14 = 16.8
    assert!((derived.mmf_momentum_factor - 16.8).abs() < 1e-6);
    // Height edge = (1.90 - 1.75)/0.15 = +1, KIN edge = (14 - 10)/4 = +1, weapon = +2 -> 4
    assert_eq!(derived.height_reach_edge, 1);
    assert_eq!(derived.melee_reach_index, 4);
    // D_cog = floor((max(15, 12) + 13) / 2) = 14
    assert_eq!(derived.d_cog_quick_thinking, 14);
    // OODA = floor((14 + 12 + 14 + 14) / 4) = 13
    assert_eq!(derived.ooda_initiative, 13);
    // AWR = floor((max(15, 11) + 13 + 14) / 3) = 14
    assert_eq!(derived.awr_general_awareness, 14);
    // FT = 12 + floor(14 / 2) = 19
    assert_eq!(derived.ft_fatigue_threshold, 19);
    // WSR = 13 + floor(14 / 2) = 20
    assert_eq!(derived.wsr_wound_shock_resistance, 20);
    // CMP = floor((14 + 13) / 4) = 6
    assert_eq!(derived.cmp_social_composure_threshold, 6);

    // Mateo Vance C_study check: DIS 11, ANA 13, APT-QNT +3 -> floor((11+13)/2) + 3 = 15
    assert_eq!(compute_academic_study_controller(11, 13, 3), 15);

    // Aptitude training time multipliers: +2 -> 0.70 (-30%), -2 -> 1.40 (+40%)
    assert!((compute_aptitude_training_time_multiplier(2) - 0.70).abs() < 1e-6);
    assert!((compute_aptitude_training_time_multiplier(-2) - 1.40).abs() < 1e-6);
    assert_eq!(compute_aptitude_min_c_relief(2), 1);
    assert_eq!(compute_aptitude_min_c_relief(1), 0);
}

#[test]
fn test_characteristic_roll_methods_height_mass_and_aptitude_pool() {
    // Method 1: 2d4 + 3d5 drop lowest d5
    // Sequence: d4=[3, 4], d5=[2, 5, 4] -> drops 2 (index 0), total = 3 + 4 + 5 + 4 = 16
    let seq = [3, 4, 2, 5, 4];
    let mut idx = 0usize;
    let r1 = roll_characteristic_method1(&mut |_sides| {
        let v = seq[idx % seq.len()];
        idx += 1;
        v
    });
    assert_eq!(r1.d4_rolls, [3, 4]);
    assert_eq!(r1.d5_rolls, vec![2, 5, 4]);
    assert_eq!(r1.dropped_d5_index, Some(0));
    assert_eq!(r1.total, 16);

    // Method 1 Physical Pool: 6 rolls, 6 kept
    let mut counter = 1i32;
    let phys_m1 = roll_characteristic_group_pool(
        CharacteristicCategory::Physical,
        CharacteristicRollMethod::Method1DropLowestD5,
        &mut |sides| {
            let v = ((counter - 1) % sides) + 1;
            counter += 1;
            v
        },
    );
    assert_eq!(phys_m1.raw_rolls.len(), 6);
    assert_eq!(phys_m1.kept_values.len(), 6);
    assert!(phys_m1.kept_values.iter().all(|&v| (4..=18).contains(&v)));

    // Method 1 Social Pool: symmetric 6 rolls, 6 kept
    let soc_m1 = roll_characteristic_group_pool(
        CharacteristicCategory::Social,
        CharacteristicRollMethod::Method1DropLowestD5,
        &mut |sides| {
            let v = ((counter - 1) % sides) + 1;
            counter += 1;
            v
        },
    );
    assert_eq!(soc_m1.raw_rolls.len(), 6);
    assert_eq!(soc_m1.kept_values.len(), 6);

    // Method 2 Physical Pool: 8 rolls of 2d4+2d5, drops 2 lowest -> keeps 6 highest
    let phys_m2 = roll_characteristic_group_pool(
        CharacteristicCategory::Physical,
        CharacteristicRollMethod::Method2PoolKeepHighest,
        &mut |sides| {
            let v = ((counter - 1) % sides) + 1;
            counter += 1;
            v
        },
    );
    assert_eq!(phys_m2.raw_rolls.len(), 8);
    assert_eq!(
        phys_m2
            .raw_rolls
            .iter()
            .filter(|r| r.dropped_from_pool)
            .count(),
        2
    );
    assert_eq!(phys_m2.kept_values.len(), 6);

    // Method 2 Social Pool: symmetric 8 rolls of 2d4+2d5, drops 2 lowest -> keeps 6 highest
    let soc_m2 = roll_characteristic_group_pool(
        CharacteristicCategory::Social,
        CharacteristicRollMethod::Method2PoolKeepHighest,
        &mut |sides| {
            let v = ((counter - 1) % sides) + 1;
            counter += 1;
            v
        },
    );
    assert_eq!(soc_m2.raw_rolls.len(), 8);
    assert_eq!(
        soc_m2
            .raw_rolls
            .iter()
            .filter(|r| r.dropped_from_pool)
            .count(),
        2
    );
    assert_eq!(soc_m2.kept_values.len(), 6);

    // Correlated Height & Mass around mean (roll 11 -> 1.72m, FOR 10 -> BMI 23.0 -> 68.0 kg)
    let (hgt, bmi, mas) = compute_correlated_height_mass(11, 11, 10);
    assert!((hgt - 1.72).abs() < 1e-6);
    assert!((bmi - 23.0).abs() < 1e-6);
    assert!((mas - 68.0).abs() < 1e-6);

    // Aptitude 3d6 table & 11-roll drop-2-lowest pool
    assert_eq!(aptitude_from_3d6_sum(3), -2);
    assert_eq!(aptitude_from_3d6_sum(4), -2);
    assert_eq!(aptitude_from_3d6_sum(6), -1);
    assert_eq!(aptitude_from_3d6_sum(10), 0);
    assert_eq!(aptitude_from_3d6_sum(13), 0);
    assert_eq!(aptitude_from_3d6_sum(14), 1);
    assert_eq!(aptitude_from_3d6_sum(17), 2);
    assert_eq!(aptitude_from_3d6_sum(18), 3);

    let apt_pool = roll_aptitude_pool_11_drop_2(&mut |sides| {
        let v = ((counter - 1) % sides) + 1;
        counter += 1;
        v
    });
    assert_eq!(apt_pool.raw_rolls.len(), 11);
    assert_eq!(
        apt_pool
            .raw_rolls
            .iter()
            .filter(|r| r.dropped_from_pool)
            .count(),
        2
    );
    assert_eq!(apt_pool.kept_values.len(), 9);
    assert!(apt_pool.kept_values.iter().all(|&v| (-2..=3).contains(&v)));
}

#[test]
fn test_two_component_action_cost_and_reflex_compression() {
    // Worked check from §4.1 & §5.2-5.3:
    // Assess Tactical Weakness: base_tc_decide = 5, base_tc_act = 1 (Total 6).
    // Character with D_cog = 16 -> delta_tc_decide = -floor((16-10)/2) = -3.
    // Skill level N = 4 -> reflex compression = -1.
    // Effective TC_decide = max(1, 5 - 3 - 1) = 1.
    // Effective TC_act = 1. Total = 2 ticks!
    let params = ActionTimeFactorParams::default();
    let cost = evaluate_combat_action_cost(CombatActionCostInput {
        base_tc_decide: 5,
        base_tc_act: 1,
        d_cog: 16,
        skill_level_n: 4,
        apply_cognitive_offset: true,
        tempo_allocated: 0,
        weapon_balance_b: 0,
        min_total_tc_floor: 2,
        time_factor_params: &params,
        effective_cuf_n: None,
        is_unoriented_crisis: false,
    });
    assert_eq!(cost.delta_tc_decide, -3);
    assert_eq!(cost.skill_reflex_compression, 1);
    assert_eq!(cost.effective_tc_decide, 1);
    assert_eq!(cost.effective_tc_act, 1);
    assert_eq!(cost.effective_total_tc, 2);
}

#[test]
fn test_encumbrance_and_concussed_action_time_factor() {
    let params = ActionTimeFactorParams {
        fatigue_level: 1,
        wound_shock_index: 1.0,
        encumbrance_tier: EncumbranceTier::Tier4OverloadedStaggering,
        status_time_penalty: 0.25,
        is_concussed_or_dazed: true,
        morale_state: MoraleState::Steady,
    };
    // Physical: 1.0 + 0.10 + 0.25 + 0.50 (Tier 4) + 0.25 (status) = 2.10
    assert!((params.physical_action_time_factor() - 2.10).abs() < 1e-6);
    // Cognitive (ignores physical encumbrance): 1.0 + 0.10 + 0.25 + 0.25 = 1.60
    assert!((params.cognitive_action_time_factor() - 1.60).abs() < 1e-6);
    // Concussed reduces D_cog by -4
    assert_eq!(params.effective_d_cog(14), 10);

    // §5.1 Compounding Fatigue 2 (+0.20) + Wound Shock 2 (+0.50) = 1.70x:
    // A 10-tick (3 decide + 7 act) strike at neutral stats costs 5 + 12 = 17 ticks!
    let compound = ActionTimeFactorParams {
        fatigue_level: 2,
        wound_shock_index: 2.0,
        encumbrance_tier: EncumbranceTier::Tier0Unencumbered,
        status_time_penalty: 0.0,
        is_concussed_or_dazed: false,
        morale_state: MoraleState::Steady,
    };
    let strike_cost = evaluate_combat_action_cost(CombatActionCostInput {
        base_tc_decide: 3,
        base_tc_act: 7,
        d_cog: 10,
        skill_level_n: 0,
        apply_cognitive_offset: false,
        tempo_allocated: 0,
        weapon_balance_b: 0,
        min_total_tc_floor: 2,
        time_factor_params: &compound,
        effective_cuf_n: None,
        is_unoriented_crisis: false,
    });
    assert_eq!(strike_cost.effective_tc_decide, 5);
    assert_eq!(strike_cost.effective_tc_act, 12);
    assert_eq!(strike_cost.effective_total_tc, 17);
}

#[test]
fn test_starting_tick_and_interrupt_spoiling() {
    // OODA = 12, Awareness Margin = +2 -> Tick_start = max(1, 15 - 12 - 2) = 1
    assert_eq!(compute_starting_tick(12, 2, 0, 14, 12), 1);
    // Surprised (+10 ticks), D_cog = 14 (-2), DIS = 12 (-1) -> +7 freeze -> 1 + 7 = 8
    assert_eq!(compute_starting_tick(12, 2, 10, 14, 12), 8);

    // Heavy Power Strike (TC = 3 + 11 = 14) declared at Tick 2 -> completes at Tick 16.
    // Snap Shot lands at Tick 9 and causes Wound Shock (+2 delay) -> spoils the Heavy Strike!
    let params = ActionTimeFactorParams::default();
    let heavy_cost = evaluate_combat_action_cost(CombatActionCostInput {
        base_tc_decide: 3,
        base_tc_act: 11,
        d_cog: 10,
        skill_level_n: 2,
        apply_cognitive_offset: true,
        tempo_allocated: 0,
        weapon_balance_b: 0,
        min_total_tc_floor: 2,
        time_factor_params: &params,
        effective_cuf_n: None,
        is_unoriented_crisis: false,
    });
    let interrupt = evaluate_action_interrupt(2, &heavy_cost, 9, true, 2);
    assert!(interrupt.action_spoiled);
    assert!(interrupt.struck_during_wind_up);
    assert_eq!(interrupt.resulting_actor_tick, 11);
}

#[test]
fn test_canonical_action_catalog_and_stealth_perception() {
    assert_eq!(CANONICAL_ACTION_CATALOG.len(), 37);
    let speed_reload =
        lookup_canonical_action(CanonicalActionId::SpeedReloadDetachableMagDropEmpty);
    assert_eq!(speed_reload.base_tc_decide, 1);
    assert_eq!(speed_reload.base_tc_act, 5);
    assert_eq!(speed_reload.base_total_tc, 6);

    let infiltrator = CharacterCharacteristics {
        kin: 14,
        itu: 12,
        ..Default::default()
    };
    let observer = CharacterCharacteristics {
        sig: 13,
        hea: 11,
        olf: 10,
        itu: 12,
        foc: 13,
        ins: 11,
        ..Default::default()
    };
    let stealth = compute_stealth_and_perception_modifiers(&StealthExchangeParams {
        infiltrator,
        infiltrator_gait: StealthGait::CombatGlide,
        infiltrator_encumbrance: EncumbranceTier::Tier2TacticalFightingLoad,
        infiltrator_camouflage_bonus_delta_ext: 0,
        infiltrator_thermally_shielded: false,
        observer,
        observer_channel: SensoryChannel::VisualSigFoc,
        illumination: IlluminationCondition::MoonlightStarlight,
        countermeasure: VisualCountermeasure::Gen3PlusNvg,
    });
    // Infiltrator: floor((14+12)/2) = 13, Glide (+4) + Tier 2 (+2) = +6
    assert_eq!(stealth.infiltrator_controller_c, 13);
    assert_eq!(stealth.infiltrator_delta_ext, 6);
    // Observer: floor((13+13)/2) = 13, Moonlight with Gen3+ NVG = +1
    assert_eq!(stealth.observer_controller_c, 13);
    assert_eq!(stealth.observer_delta_ext, 1);
}

#[test]
fn test_stealth_passive_vs_active_alertness_spectrum_tail_and_forensics() {
    // 1. Watch Fatigue & Observer Attention State pair caps
    assert_eq!(compute_watch_duty_fatigue_delta_ext(0.0), 0);
    assert_eq!(compute_watch_duty_fatigue_delta_ext(3.5), 1);
    assert_eq!(compute_watch_duty_fatigue_delta_ext(5.2), 2);
    assert_eq!(compute_watch_duty_fatigue_delta_ext(12.0), 4);

    assert_eq!(
        ObserverAttentionState::RoutinePatrolBored
            .effective_observation_pairs(ObservationMode::PassiveAwareness, 4),
        1
    );
    assert_eq!(
        ObserverAttentionState::VigilantWatch
            .effective_observation_pairs(ObservationMode::PassiveAwareness, 5),
        2
    );
    assert_eq!(
        ObserverAttentionState::HighAlertHunting
            .effective_observation_pairs(ObservationMode::PassiveAwareness, 4),
        4
    );
    assert_eq!(
        ObserverAttentionState::DistractedEngrossed
            .effective_observation_pairs(ObservationMode::ActiveObservation, 3),
        3
    );

    // 2. Alertness & Suspicion Ladder transitions
    let step_up = evaluate_alertness_transition(
        AlertnessLevel::Level0Unaware,
        ContestedOutcomeKind::GrazingTieSuccess,
    );
    assert_eq!(step_up.new_level, AlertnessLevel::Level1AnomalySuspicious);
    assert_eq!(step_up.surprise_freeze_ticks, 4);
    assert_eq!(
        step_up.recommended_attention_state,
        ObserverAttentionState::HighAlertHunting
    );
    assert!(!step_up.calls_backup);

    let reset_down = evaluate_alertness_transition(
        AlertnessLevel::Level1AnomalySuspicious,
        ContestedOutcomeKind::ExtraordinarySuccess,
    );
    assert_eq!(reset_down.new_level, AlertnessLevel::Level0Unaware);
    assert_eq!(reset_down.surprise_freeze_ticks, 10);

    let clean_fail = evaluate_alertness_transition(
        AlertnessLevel::Level0Unaware,
        ContestedOutcomeKind::CleanFailure,
    );
    assert_eq!(clean_fail.new_level, AlertnessLevel::Level2AlertedSearching);
    assert!(clean_fail.calls_backup);
    assert!(!clean_fail.triggered_combat_clock);

    let botch_combat = evaluate_alertness_transition(
        AlertnessLevel::Level1AnomalySuspicious,
        ContestedOutcomeKind::BotchFailure,
    );
    assert_eq!(
        botch_combat.new_level,
        AlertnessLevel::Level3LocatedCompromised
    );
    assert!(botch_combat.triggered_combat_clock);
    assert_eq!(botch_combat.surprise_freeze_ticks, 0);

    // 3. Multi-Spectrum Stealth (Acoustic + Rain + FLIR Thermal Cloak + RF Ping + Watch Fatigue)
    let mara = CharacterCharacteristics {
        kin: 13,
        itu: 12,
        pre: 14,
        cre: 12,
        bea: 14,
        sav: 12,
        ..Default::default()
    };
    let guard = CharacterCharacteristics {
        sig: 12,
        hea: 10,
        foc: 11,
        itu: 10,
        ..Default::default()
    };
    let passive_flir = evaluate_multi_spectrum_stealth_modifiers(&MultiSpectrumStealthParams {
        infiltrator: mara.clone(),
        infiltrator_gait: StealthGait::StealthCreep,
        infiltrator_encumbrance: EncumbranceTier::Tier2TacticalFightingLoad,
        infiltrator_camouflage_bonus_delta_ext: -4,
        acoustic_surface: AcousticSurfaceKind::GravelOrDryLeaves,
        ambient_noise: AmbientNoiseMask::HvacOrSteadyRain,
        thermal_profile: ThermalStealthProfile::ThermalBaffledCloak,
        rf_hygiene: DigitalRfHygiene::ActiveSmartphoneOrBleTrail,
        social_wardrobe_fit: None,
        cover_identity_pr_bonus: 0,
        observer: guard.clone(),
        observation_mode: ObservationMode::PassiveAwareness,
        observer_attention: ObserverAttentionState::RoutinePatrolBored,
        observer_skill_n: 4,
        watch_hours_elapsed: 5.0,
        observer_channel: ActiveSensoryChannel::VisualSigFoc,
        illumination: IlluminationCondition::PitchBlackTotalDarkness,
        countermeasure: VisualCountermeasure::ThermalFlir,
        sensor_sweep_tool_delta_mod: 0,
    });
    assert!(!passive_flir.is_social_stealth);
    assert_eq!(passive_flir.infiltrator_controller_c, 12);
    assert_eq!(passive_flir.infiltrator_delta_ext, 8);
    assert_eq!(
        passive_flir.effective_observation_mode,
        ObservationMode::PassiveAwareness
    );
    assert_eq!(passive_flir.observer_controller_c, 11);
    assert_eq!(passive_flir.observer_effective_pairs_n, 1);
    assert_eq!(passive_flir.observer_action_ticks, 0);
    assert_eq!(passive_flir.watch_fatigue_delta_ext, 2);
    assert_eq!(passive_flir.observer_delta_ext, 20);
    assert!(passive_flir.auto_pings_heat_3_plus);

    let active_hot = evaluate_multi_spectrum_stealth_modifiers(&MultiSpectrumStealthParams {
        infiltrator: mara.clone(),
        infiltrator_gait: StealthGait::StationaryCamouflaged,
        infiltrator_encumbrance: EncumbranceTier::Tier0Unencumbered,
        infiltrator_camouflage_bonus_delta_ext: -4,
        acoustic_surface: AcousticSurfaceKind::BrokenGlassOrMetalGrate,
        ambient_noise: AmbientNoiseMask::QuietSuburbanNight,
        thermal_profile: ThermalStealthProfile::HotEquipmentOrSuppressor,
        rf_hygiene: DigitalRfHygiene::AirGappedFaradayPouch,
        social_wardrobe_fit: None,
        cover_identity_pr_bonus: 0,
        observer: guard.clone(),
        observation_mode: ObservationMode::PassiveAwareness,
        observer_attention: ObserverAttentionState::HighAlertHunting,
        observer_skill_n: 4,
        watch_hours_elapsed: 0.5,
        observer_channel: ActiveSensoryChannel::VisualSigFoc,
        illumination: IlluminationCondition::PitchBlackTotalDarkness,
        countermeasure: VisualCountermeasure::ThermalFlir,
        sensor_sweep_tool_delta_mod: -2,
    });
    assert_eq!(
        active_hot.effective_observation_mode,
        ObservationMode::ActiveObservation
    );
    assert_eq!(active_hot.observer_effective_pairs_n, 4);
    assert_eq!(active_hot.observer_action_ticks, 6);
    assert_eq!(active_hot.observer_delta_ext, -8);
    assert!(!active_hot.auto_pings_heat_3_plus);

    // 4. Social Stealth ("Hiding in Plain Sight") with Cover Identity PR_id
    let social_blend = evaluate_multi_spectrum_stealth_modifiers(&MultiSpectrumStealthParams {
        infiltrator: mara,
        infiltrator_gait: StealthGait::CombatGlide,
        infiltrator_encumbrance: EncumbranceTier::Tier0Unencumbered,
        infiltrator_camouflage_bonus_delta_ext: 0,
        acoustic_surface: AcousticSurfaceKind::ConcreteAsphaltOrTile,
        ambient_noise: AmbientNoiseMask::UrbanTrafficOrCrowd,
        thermal_profile: ThermalStealthProfile::UnshieldedStandard,
        rf_hygiene: DigitalRfHygiene::AirGappedFaradayPouch,
        social_wardrobe_fit: Some(SocialStealthWardrobeFit::AuthenticUniformOrCredentials),
        cover_identity_pr_bonus: 6,
        observer: guard,
        observation_mode: ObservationMode::ActiveObservation,
        observer_attention: ObserverAttentionState::VigilantWatch,
        observer_skill_n: 3,
        watch_hours_elapsed: 0.0,
        observer_channel: ActiveSensoryChannel::SixthSenseItuIns,
        illumination: IlluminationCondition::BrightDaylight,
        countermeasure: VisualCountermeasure::None,
        sensor_sweep_tool_delta_mod: 0,
    });
    assert!(social_blend.is_social_stealth);
    assert_eq!(social_blend.infiltrator_controller_c, 13);
    assert_eq!(social_blend.infiltrator_delta_ext, -8);

    // 5. Urban Surveillance & SDR Tail Craft
    let tight_tie = evaluate_surveillance_tail_exchange(SurveillanceTailInput {
        tail_stance: TailStance::TightTail,
        shadower: PlayerCheckInput {
            skill_n: 3,
            control_c: 14,
            internal_mod: 0,
            known_tool_mod: -2,
            pairs: &[(10, 9), (4, 4), (4, 4)],
        },
        target_sdr_difficulty_delta_ext: 0,
        target_gm_pair: (13, 12),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert!(tight_tie.tail_maintained);
    assert!(tight_tie.sdr_alert_triggered);
    assert!(tight_tie.target_burned_shadower);

    let loose_botch = evaluate_surveillance_tail_exchange(SurveillanceTailInput {
        tail_stance: TailStance::LooseTail,
        shadower: PlayerCheckInput {
            skill_n: 2,
            control_c: 10,
            internal_mod: 0,
            known_tool_mod: 0,
            pairs: &[(4, 4), (3, 3)],
        },
        target_sdr_difficulty_delta_ext: 4,
        target_gm_pair: (13, 13),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert!(!loose_botch.tail_maintained);
    assert!(loose_botch.target_burned_shadower);

    // 6. Forensic Trace Decay & Clue Discovery Tiers
    assert_eq!(
        ForensicDecayContext::RainOrHeavyWeather.decay_delta_ext(12.0),
        8
    );
    assert_eq!(
        ForensicDecayContext::ProfessionallyScrubbed.decay_delta_ext(24.0),
        7
    );
    let hidden_link = evaluate_forensic_clue_search(ForensicClueSearchInput {
        decay_context: ForensicDecayContext::IndoorsControlled,
        hours_elapsed: 10.0,
        base_obscurity_delta_ext: 2,
        investigator: PlayerCheckInput {
            skill_n: 4,
            control_c: 15,
            internal_mod: 0,
            known_tool_mod: -2,
            pairs: &[(12, 11), (10, 10), (9, 8), (8, 8)],
        },
        gm_pair: (8, 8),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert_eq!(
        hidden_link.discovery_tier,
        ClueDiscoveryTier::HiddenLinkOrZeroCostBreakthrough
    );
    assert!(hidden_link.hidden_link_zero_extra_time);

    let botched_sweep = evaluate_forensic_clue_search(ForensicClueSearchInput {
        decay_context: ForensicDecayContext::RainOrHeavyWeather,
        hours_elapsed: 12.0,
        base_obscurity_delta_ext: 4,
        investigator: PlayerCheckInput {
            skill_n: 2,
            control_c: 10,
            internal_mod: 0,
            known_tool_mod: 0,
            pairs: &[(4, 4), (4, 3)],
        },
        gm_pair: (14, 13),
        tie_rule: ContestedTieRule::HybridSignedMargin,
    });
    assert_eq!(botched_sweep.discovery_tier, ClueDiscoveryTier::NoClueFound);
    assert!(botched_sweep.evidence_contaminated_or_delayed);
    assert!(botched_sweep.false_lead_generated);
}

#[test]
fn test_morale_states_affect_ooda_d_cog_and_pivot() {
    // Canonical baseline benchmarks for compute_ooda_reset_pivot_ticks: 15+15 -> 1, 10+10 -> 3, 6+6 -> 5
    assert_eq!(compute_ooda_reset_pivot_ticks(15, 15), 1);
    assert_eq!(compute_ooda_reset_pivot_ticks(10, 10), 3);
    assert_eq!(compute_ooda_reset_pivot_ticks(6, 6), 5);

    // All 6 MoraleState values across D_cog, Contextual Orient, and OODA Reset Pivot
    let mut d_cogs = Vec::new();
    let mut orients = Vec::new();
    let mut pivots = Vec::new();
    for state in MoraleState::ALL {
        let tf = ActionTimeFactorParams {
            morale_state: state,
            ..Default::default()
        };
        d_cogs.push((state, tf.effective_d_cog(12)));
        orients.push((
            state,
            compute_contextual_orient_score(12, 4, Some(2), state, false),
        ));
        pivots.push((
            state,
            compute_ooda_reset_pivot_with_context(10, 10, 4, Some(2), state, false),
        ));
    }
    assert_eq!(
        d_cogs,
        vec![
            (MoraleState::High, 14),
            (MoraleState::Steady, 12),
            (MoraleState::Rage, 12),
            (MoraleState::Wavering, 10),
            (MoraleState::Broken, 8),
            (MoraleState::Panic, 6),
        ]
    );
    // Rage preserves D_cog (12) for straight-ahead aggression, yet tanks Orient (-4 -> 10) and slows Pivot (+2)!
    assert_eq!(
        orients,
        vec![
            (MoraleState::High, 15),
            (MoraleState::Steady, 14),
            (MoraleState::Rage, 10),
            (MoraleState::Wavering, 12),
            (MoraleState::Broken, 10),
            (MoraleState::Panic, 8),
        ]
    );
    assert_eq!(
        pivots,
        vec![
            (MoraleState::High, 2),
            (MoraleState::Steady, 3),
            (MoraleState::Rage, 5),
            (MoraleState::Wavering, 4),
            (MoraleState::Broken, 5),
            (MoraleState::Panic, 5),
        ]
    );

    // Drilled action hesitation under Broken (+1) and Panic (+2)
    let steady_tf = ActionTimeFactorParams::default();
    let broken_tf = ActionTimeFactorParams {
        morale_state: MoraleState::Broken,
        ..Default::default()
    };
    let drilled_steady = evaluate_combat_action_cost(CombatActionCostInput {
        base_tc_decide: 2,
        base_tc_act: 5,
        d_cog: 12,
        skill_level_n: 2,
        apply_cognitive_offset: false,
        tempo_allocated: 0,
        weapon_balance_b: 0,
        min_total_tc_floor: 2,
        time_factor_params: &steady_tf,
        effective_cuf_n: None,
        is_unoriented_crisis: false,
    });
    let drilled_broken = evaluate_combat_action_cost(CombatActionCostInput {
        base_tc_decide: 2,
        base_tc_act: 5,
        d_cog: 12,
        skill_level_n: 2,
        apply_cognitive_offset: false,
        tempo_allocated: 0,
        weapon_balance_b: 0,
        min_total_tc_floor: 2,
        time_factor_params: &broken_tf,
        effective_cuf_n: None,
        is_unoriented_crisis: false,
    });
    assert_eq!(drilled_steady.effective_tc_decide, 2);
    assert_eq!(drilled_broken.effective_tc_decide, 3);
}
