//! Thin PyO3 bindings for `satya_engine::character_digest` (`format_character_compact_index_line`,
//! `build_character_*_digest`, `query_character_skills_digest`, `get_core_rules_cheatsheet_base`,
//! and `get_action_mode_combat_primer`).

use pyo3::prelude::*;
use satya_engine::{
    DEFAULT_COMPACT_INDEX_MAX_CHARS, SATYA_ACTION_MODE_COMBAT_PRIMER,
    build_character_equipment_digest as engine_build_equipment_digest,
    build_character_status_digest as engine_build_status_digest,
    build_character_summary_digest as engine_build_summary_digest,
    format_character_compact_index_line as engine_format_compact_index_line,
    query_character_skills_digest as engine_query_skills_digest, satya_core_rules_cheatsheet,
};
use satya_py_bridge::{
    PyJsonDict, PyJsonInput, parse_flexible_character_record, py_to_json_value, to_py_err,
    to_py_object,
};
use satya_schema::CharacterSheetRecord;

fn extract_sheet_record(character: &PyJsonInput<'_>) -> PyResult<CharacterSheetRecord> {
    let val = py_to_json_value(character, "character")?;
    parse_flexible_character_record(val, 0).map_err(to_py_err)
}

/// Formats Option A compact equipment/loadout line for `[GM Vault & Session Index]` (~30-45 tokens/PC).
#[pyfunction]
#[pyo3(signature = (character, max_chars=280))]
pub fn format_character_compact_index_line(
    character: PyJsonInput<'_>,
    max_chars: usize,
) -> PyResult<String> {
    let record = extract_sheet_record(&character)?;
    let cap = if max_chars == 0 {
        DEFAULT_COMPACT_INDEX_MAX_CHARS
    } else {
        max_chars
    };
    Ok(engine_format_compact_index_line(&record, cap))
}

/// Builds the token-efficient `section="equipment"` digest (`weapons`, `armor`, `ready_tools`, `stowed_pack`, `custom_items`).
#[pyfunction]
pub fn build_character_equipment_digest(
    py: Python<'_>,
    character: PyJsonInput<'_>,
) -> PyResult<PyJsonDict> {
    let record = extract_sheet_record(&character)?;
    to_py_object(py, &engine_build_equipment_digest(&record))
}

/// Builds the token-efficient `section="status"` digest (injured zones, fatigue, WSI, bleed, morale).
#[pyfunction]
pub fn build_character_status_digest(
    py: Python<'_>,
    character: PyJsonInput<'_>,
) -> PyResult<PyJsonDict> {
    let record = extract_sheet_record(&character)?;
    to_py_object(py, &engine_build_status_digest(&record))
}

/// Builds a compact PC summary (`compact_loadout`, top 8 skills, and trauma/fatigue `status`).
#[pyfunction]
pub fn build_character_summary_digest(
    py: Python<'_>,
    character: PyJsonInput<'_>,
) -> PyResult<PyJsonDict> {
    let record = extract_sheet_record(&character)?;
    to_py_object(py, &engine_build_summary_digest(&record))
}

/// Resolves canonical Satya skills (`143` skills across `10` categories) for an optional character sheet.
#[pyfunction]
#[pyo3(signature = (character=None, category="", query=""))]
pub fn query_character_skills_digest(
    py: Python<'_>,
    character: Option<PyJsonInput<'_>>,
    category: &str,
    query: &str,
) -> PyResult<PyJsonDict> {
    let record = match character {
        Some(ref obj) if !obj.is_none() => Some(extract_sheet_record(obj)?),
        _ => None,
    };
    let digest = engine_query_skills_digest(record.as_ref(), category, query);
    to_py_object(py, &digest)
}

/// Returns the always-on Satya Core Rules & 10 Skill Categories Cheat-Sheet (without campaign pack primer).
#[pyfunction]
pub fn get_core_rules_cheatsheet_base() -> String {
    satya_core_rules_cheatsheet()
}

/// Returns the conditional Satya Action Mode Combat Primer (OODA, Count-Up Ticks, T/C/F Triad, Trauma).
#[pyfunction]
pub fn get_action_mode_combat_primer() -> &'static str {
    SATYA_ACTION_MODE_COMBAT_PRIMER
}

/// Registers character digest and rules cheatsheet helpers on `satya_py._core`.
pub fn register_character_digest_functions(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(format_character_compact_index_line, m)?)?;
    m.add_function(wrap_pyfunction!(build_character_equipment_digest, m)?)?;
    m.add_function(wrap_pyfunction!(build_character_status_digest, m)?)?;
    m.add_function(wrap_pyfunction!(build_character_summary_digest, m)?)?;
    m.add_function(wrap_pyfunction!(query_character_skills_digest, m)?)?;
    m.add_function(wrap_pyfunction!(get_core_rules_cheatsheet_base, m)?)?;
    m.add_function(wrap_pyfunction!(get_action_mode_combat_primer, m)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pyo3::types::PyString;
    use satya_py_bridge::py_to_value;

    #[test]
    fn test_character_digest_py_roundtrip() {
        Python::initialize();
        Python::attach(|py| {
            let char_json = PyString::new(
                py,
                r#"{"character_id":"pc-1","character_name":"Trevor Atkins","callsign_or_role":"Satyang — Vajrapani","characteristics":{"ana":14,"for":13},"skills":{"digital_ai_literacy":3,"pistols":2},"equipped_ranged_ids":["sig_p320_9mm"],"equipped_armor_codes":["CONCEALABLE_VEST_3A"],"field_gear_ids":["ifak_cat_tourniquet","comms_tac_mesh"],"carried_equipment":[{"item_kind":"CUSTOM","item_id":"c-burner","carry_slot":"PACK_EXTERNAL_QUICK","quantity":2,"custom_name":"Burner Phone"}]}"#,
            )
            .into_any();

            let line = format_character_compact_index_line(char_json.clone(), 280).unwrap();
            assert!(line.contains("Trevor Atkins"));
            assert!(line.contains("TOOLS: COM(tac_mesh -1), MED(ifak)"));
            assert!(line.contains("PACK:~burner_phone×2"));

            let eq = build_character_equipment_digest(py, char_json.clone()).unwrap();
            let eq_val = py_to_value(eq.bind(py)).unwrap();
            assert_eq!(eq_val["weapons"]["ranged"][0], "sig_p320_9mm");
            assert_eq!(eq_val["stowed_pack"].as_array().unwrap().len(), 1);

            let st = build_character_status_digest(py, char_json.clone()).unwrap();
            let st_val = py_to_value(st.bind(py)).unwrap();
            assert_eq!(st_val["character_name"], "Trevor Atkins");

            let sm = build_character_summary_digest(py, char_json.clone()).unwrap();
            let sm_val = py_to_value(sm.bind(py)).unwrap();
            assert_eq!(sm_val["top_skills"][0]["skill_id"], "digital_ai_literacy");

            let sk = query_character_skills_digest(py, Some(char_json), "CYBER", "").unwrap();
            let sk_val = py_to_value(sk.bind(py)).unwrap();
            assert!(
                sk_val["skills"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|s| s["skill_id"] == "electronic_warfare_sigint_comms")
            );

            let catalog_sk = query_character_skills_digest(py, None, "MEDICAL", "surgery").unwrap();
            let cat_val = py_to_value(catalog_sk.bind(py)).unwrap();
            assert!(
                cat_val["skills"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|s| s["skill_id"] == "trauma_orthopedic_general_surgery")
            );

            let cheatsheet = get_core_rules_cheatsheet_base();
            assert!(cheatsheet.contains("ATHLETIC"));
            assert!(get_action_mode_combat_primer().contains("Effective TC"));
        });
    }
}
