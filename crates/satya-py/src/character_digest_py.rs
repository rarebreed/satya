//! Thin PyO3 bindings for `satya_engine::character_digest` and `satya_campaign::campaign_packs`
//! brief/primer helpers (`format_character_compact_index_line`, `build_character_*_digest`,
//! `query_character_skills_digest`, `get_core_rules_cheatsheet`, `get_action_mode_combat_primer`,
//! and `get_campaign_default_gm_docs`).

use pyo3::prelude::*;
use satya_campaign::{
    build_campaign_default_gm_docs, build_campaign_player_setting_guardrails,
    build_campaign_setting_hint, default_active_pack_name,
};
use satya_engine::{
    DEFAULT_COMPACT_INDEX_MAX_CHARS, SATYA_ACTION_MODE_COMBAT_PRIMER,
    build_character_equipment_digest as engine_build_equipment_digest,
    build_character_status_digest as engine_build_status_digest,
    build_character_summary_digest as engine_build_summary_digest,
    format_character_compact_index_line as engine_format_compact_index_line,
    query_character_skills_digest as engine_query_skills_digest, satya_core_rules_cheatsheet,
};
use satya_schema::CharacterSheetRecord;

use super::py_bridge::{
    PyJsonDict, PyJsonInput, PyJsonList, py_to_json_value, to_py_err, to_py_object,
};
use super::schema_py::parse_flexible_character_record;

fn extract_sheet_record(character: &PyJsonInput<'_>) -> PyResult<CharacterSheetRecord> {
    let val = py_to_json_value(character, "character")?;
    parse_flexible_character_record(val, 0).map_err(to_py_err)
}

fn resolve_pack_name(pack_name: Option<&str>) -> &str {
    match pack_name.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => s,
        None => default_active_pack_name(),
    }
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

/// Resolves canonical Satya skills (`141` skills across `10` categories) for an optional character sheet.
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

/// Returns the always-on Satya Core Rules, 10 Skill Categories & Active Campaign Setting Cheat-Sheet.
#[pyfunction]
#[pyo3(signature = (pack_name=None))]
pub fn get_core_rules_cheatsheet(pack_name: Option<&str>) -> String {
    let core = satya_core_rules_cheatsheet();
    let hint = build_campaign_setting_hint(resolve_pack_name(pack_name));
    format!("{core}\n{hint}")
}

/// Returns the conditional Satya Action Mode Combat Primer (OODA, Count-Up Ticks, T/C/F Triad, Trauma).
#[pyfunction]
pub fn get_action_mode_combat_primer() -> &'static str {
    SATYA_ACTION_MODE_COMBAT_PRIMER
}

/// Returns the built-in read-only GM Document primer list for `pack_name`.
#[pyfunction]
#[pyo3(signature = (pack_name=None))]
pub fn get_campaign_default_gm_docs(
    py: Python<'_>,
    pack_name: Option<&str>,
) -> PyResult<PyJsonList> {
    let docs = build_campaign_default_gm_docs(resolve_pack_name(pack_name));
    to_py_object(py, &docs)
}

/// Returns the `PUBLIC` (spoiler-free) setting & realism guardrails for AI Player agents.
#[pyfunction]
#[pyo3(signature = (pack_name=None))]
pub fn get_campaign_player_setting_guardrails(pack_name: Option<&str>) -> String {
    build_campaign_player_setting_guardrails(resolve_pack_name(pack_name))
}

/// Registers character digest, rules cheatsheet, and campaign brief helpers on the `satya_py` module.
pub fn register_character_digest_functions(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(format_character_compact_index_line, m)?)?;
    m.add_function(wrap_pyfunction!(build_character_equipment_digest, m)?)?;
    m.add_function(wrap_pyfunction!(build_character_status_digest, m)?)?;
    m.add_function(wrap_pyfunction!(build_character_summary_digest, m)?)?;
    m.add_function(wrap_pyfunction!(query_character_skills_digest, m)?)?;
    m.add_function(wrap_pyfunction!(get_core_rules_cheatsheet, m)?)?;
    m.add_function(wrap_pyfunction!(get_action_mode_combat_primer, m)?)?;
    m.add_function(wrap_pyfunction!(get_campaign_default_gm_docs, m)?)?;
    m.add_function(wrap_pyfunction!(get_campaign_player_setting_guardrails, m)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::py_bridge::py_to_value;
    use super::*;
    use pyo3::types::PyString;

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

            let cheatsheet = get_core_rules_cheatsheet(Some("awakened"));
            assert!(cheatsheet.contains("ATHLETIC"));
            assert!(cheatsheet.contains("Awakened (2035) Setting & Faction Primer"));
            assert!(get_action_mode_combat_primer().contains("Effective TC"));

            let docs = get_campaign_default_gm_docs(py, Some("awakened")).unwrap();
            let docs_val = py_to_value(docs.bind(py)).unwrap();
            assert_eq!(docs_val[0]["doc_id"], "campaign_default_awakened_brief");

            let player_guard = get_campaign_player_setting_guardrails(Some("awakened"));
            assert!(player_guard.contains("Altered Carbon"));
            assert!(!player_guard.contains("Blue Lotus"));
        });
    }
}
