//! # `satya-py-core`
//!
//! PyO3 extension module (`satya_py._core`) exposing [`satya_engine`], [`satya_config`],
//! and [`satya_schema`] to Python without pulling in Rules Book, Tactical Maps, or Campaign crates.

pub mod character_digest_py;
pub mod combat_py;
pub mod dice_py;
pub mod psyche_social_py;
pub mod schema_py;
pub mod tech_and_gear_py;

use pyo3::prelude::*;

/// PyO3 native extension module (`satya_py._core`).
#[pymodule(name = "_core")]
pub fn _core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    dice_py::register_dice_functions(m)?;
    combat_py::register_combat_functions(m)?;
    psyche_social_py::register_psyche_social_functions(m)?;
    tech_and_gear_py::register_tech_and_gear_functions(m)?;
    schema_py::register_schema_functions(m)?;
    character_digest_py::register_character_digest_functions(m)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::combat_py::{
        compute_tactical_pool, evaluate_combat_technique_triad, evaluate_tactical_triad_from_dict,
        evaluate_two_component_action_cost,
    };
    use super::dice_py::{
        PyCascadeTaskParams, PyContestedCascadeTaskParams, PyExtendedProjectClock,
        compute_dual_skill_pool, evaluate_complementary_setup_synergy, evaluate_psyche_friction_check,
        resolve_task_gate_and_tools,
    };
    use super::schema_py::PySchemaRegistry;
    use pyo3::prelude::*;
    use satya_engine::{BotchRule, CarryMode, MoraleState};
    use satya_py_bridge::{PyEnum, py_to_value};

    #[test]
    fn test_satya_py_core_wrappers_cascade_tactical_pool_and_schema() {
        let params = PyCascadeTaskParams::new(
            4,
            11,
            2,
            2,
            Some(PyEnum(CarryMode::MarkovStep)),
            Some(PyEnum(BotchRule::ClosestMiss)),
        )
        .unwrap();
        assert_eq!(params.tn_eff(), 22);
        assert_eq!(params.effective_delta_under(), 8);

        let odds = params.exact_odds();
        assert!(odds.prob_any_success > 0.5);

        let roll = params.evaluate_pairs(vec![(14, 11), (8, 7), (16, 15), (17, 12)]);
        assert_eq!(roll.total_successes, 3);
        assert_eq!(roll.outcome_tier, "EXTRAORDINARY_SUCCESS");

        let sarah_contested = PyContestedCascadeTaskParams::from_preset("sarah_lockpick");
        assert_eq!(sarah_contested.tn_player(), 19);
        assert_eq!(sarah_contested.tn_gm(), 17);
        let c_odds = sarah_contested.exact_contested_odds();
        assert!(c_odds.prob_total_win > 0.45);
        let c_roll =
            sarah_contested.evaluate_contested_pairs(vec![(11, 9), (7, 6), (12, 10)], vec![(9, 9)]);
        assert_eq!(c_roll.contested_kind, "CLEAN_SUCCESS");

        let gate_res =
            resolve_task_gate_and_tools("class_b", 0, 3, 4, "situational", "improvised", 1);
        assert!(gate_res.allowed);
        assert_eq!(gate_res.effective_skill_n, 2);
        assert_eq!(gate_res.tool_delta_mod, 4);

        assert_eq!(compute_dual_skill_pool(4, 2), 3);
        let syn = evaluate_complementary_setup_synergy(3, 3);
        assert_eq!(syn.delta_ext_mod, -4);
        assert_eq!(syn.delta_over_carry, 8);

        let mut clock = PyExtendedProjectClock::new("Antitoxin Synthesis".to_string(), 10);
        let step = clock.apply_interval(4, 4, true, false);
        assert_eq!(step.accumulated_successes, 4);

        let env = compute_tactical_pool(
            12,
            12,
            13,
            13,
            11,
            12,
            12,
            12,
            12,
            75.0,
            14,
            4,
            false,
            0,
            0,
            0,
            0,
            0,
            Some(PyEnum(MoraleState::Steady)),
            12,
            12,
            12,
            1.75,
        )
        .unwrap();
        assert!(env.p_eff > 0);
        let triad = env.evaluate_triad(8, 8, 8, 6);
        assert!(triad.valid);

        let reg = PySchemaRegistry::new().unwrap();
        assert!(!reg.list_schemas().is_empty());
        let pii_json = reg.extract_pii_manifest().unwrap();
        assert!(pii_json.contains("satya"));
    }

    #[test]
    fn test_wave1_py_psyche_encumbrance_and_triad_parity() {
        Python::initialize();
        Python::attach(|py| {
            for tid in [
                satya_engine::PsycheTraitId::Trust,
                satya_engine::PsycheTraitId::Compassion,
            ] {
                let res = evaluate_psyche_friction_check(
                    py,
                    PyEnum(tid),
                    6,
                    false,
                    12,
                    false,
                    0,
                    0,
                    vec![(14, 10), (11, 9)],
                    (10, 8),
                )
                .unwrap();
                let parsed = py_to_value(res.bind(py)).unwrap();
                assert_eq!(parsed["triggered"], serde_json::json!(true));
                assert_eq!(parsed["delta_psyche"], serde_json::json!(4));
            }

            let env = compute_tactical_pool(
                12,
                12,
                13,
                13,
                11,
                12,
                12,
                12,
                12,
                75.0,
                14,
                4,
                false,
                0,
                0,
                0,
                0,
                0,
                Some(PyEnum(MoraleState::Steady)),
                12,
                12,
                12,
                1.75,
            )
            .unwrap();
            let env_dict = env.to_dict(py).unwrap();
            let triad_class = env.evaluate_triad(8, 8, 8, 6);
            let triad_dict =
                evaluate_tactical_triad_from_dict(py, env_dict.bind(py).clone(), 8, 8, 8, 6)
                    .unwrap();
            let triad_val = py_to_value(triad_dict.bind(py)).unwrap();
            assert_eq!(triad_val["valid"], serde_json::json!(triad_class.valid));

            let light = evaluate_two_component_action_cost(
                py, 2, 4, 12, 2, true, 0, 0, 2, 0, 0.0, 0, 0.0, false, None, None, false,
            )
            .unwrap();
            let heavy = evaluate_two_component_action_cost(
                py, 2, 4, 12, 2, true, 0, 0, 2, 0, 0.0, 4, 0.0, false, None, None, false,
            )
            .unwrap();
            let light_tf: f64 = light
                .bind(py)
                .get_item("physical_time_factor")
                .unwrap()
                .extract()
                .unwrap();
            let heavy_tf: f64 = heavy
                .bind(py)
                .get_item("physical_time_factor")
                .unwrap()
                .extract()
                .unwrap();
            assert!(heavy_tf > light_tf);

            let res_steady = evaluate_combat_technique_triad(
                py,
                PyEnum(satya_engine::CombatTechniqueId::SnapShot),
                2,
                2,
                1,
                Some(PyEnum(satya_engine::CombatDomain::Ranged)),
                2,
                4,
                1.0,
                0,
                0,
                0,
                0,
                false,
                0,
                0.0,
                0,
                14,
                13,
                12,
                13,
                12,
                12,
                12,
                75.0,
                Some(PyEnum(MoraleState::Steady)),
                1.75,
                None,
                None,
                None,
            )
            .unwrap();
            assert!(
                res_steady
                    .bind(py)
                    .get_item("valid")
                    .unwrap()
                    .extract::<bool>()
                    .unwrap()
            );
        });
    }
}
