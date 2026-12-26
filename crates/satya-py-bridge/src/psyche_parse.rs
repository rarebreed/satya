//! 9-Axis Psyche profile parser shared across `satya-py-core` and `satya-py-campaign`.

use pyo3::prelude::*;
use satya_engine_character::psyche_social::PsycheProfile;
use serde_json::{Map, Value};

use crate::to_py_err;

fn read_i32(map: &Map<String, Value>, keys: &[&str], default: i32) -> Option<i32> {
    for k in keys {
        if let Some(n) = map.get(*k).and_then(Value::as_i64) {
            return Some((n as i32).clamp(1, 20));
        }
    }
    let _ = default;
    None
}

fn set_psyche_code(profile: &mut PsycheProfile, code: &str, score: i32) {
    let clamped = score.clamp(1, 20);
    match code {
        "OPN" | "OPENNESS" => profile.opn = clamped,
        "SLF" | "SELFISHNESS" => profile.slf = clamped,
        "BLG" | "BELONGING" | "BELONGINGNESS" => profile.blg = clamped,
        "AGG" | "AGGRESSION" | "AGGRESSIVENESS" => profile.agg = clamped,
        "EGO" => profile.ego = clamped,
        "CNF" | "CONFORMITY" => profile.cnf = clamped,
        "EXT" | "EXTRAVERSION" => profile.ext = clamped,
        "TRS" | "TRUST" | "TRUSTING" => profile.trs = clamped,
        "CPS" | "COMPASSION" => profile.cps = clamped,
        _ => {}
    }
}

fn apply_psyche_summary_tokens(profile: &mut PsycheProfile, summary: &[Value]) {
    const CODES: &[&str] = &["OPN", "SLF", "BLG", "AGG", "EGO", "CNF", "EXT", "TRS", "CPS"];
    for entry in summary {
        let Some(text) = entry.as_str() else {
            continue;
        };
        let upper = text.to_ascii_uppercase();
        for &code in CODES {
            let mut search_from = 0;
            while let Some(pos) = upper[search_from..].find(code) {
                let start = search_from + pos;
                let before_ok = start == 0
                    || !upper.as_bytes()[start - 1].is_ascii_alphanumeric();
                let after = start + code.len();
                search_from = after;
                if !before_ok || after >= upper.len() {
                    continue;
                }
                let rest = upper[after..].trim_start();
                let rest = rest
                    .strip_prefix(':')
                    .or_else(|| rest.strip_prefix('='))
                    .unwrap_or(rest)
                    .trim_start();
                let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                if !digits.is_empty()
                    && let Ok(val) = digits.parse::<i32>()
                {
                    set_psyche_code(profile, code, val);
                }
            }
        }
    }
}

/// Normalizes a psyche mapping (`characteristics` / `psyche` / `psyche_traits` / `psyche_summary` / flat dict)
/// into a canonical [`PsycheProfile`].
pub fn parse_psyche_profile_value(val: &Value) -> PyResult<PsycheProfile> {
    let root = val
        .as_object()
        .ok_or_else(|| to_py_err("Psyche payload must be a mapping/object"))?;

    let mut profile = PsycheProfile::default();
    if let Some(arr) = root.get("psyche_summary").and_then(Value::as_array) {
        apply_psyche_summary_tokens(&mut profile, arr);
    }

    let map = root
        .get("characteristics")
        .or_else(|| root.get("psyche"))
        .or_else(|| root.get("psyche_traits"))
        .and_then(Value::as_object)
        .unwrap_or(root);

    if let Some(v) = read_i32(map, &["opn", "OPN", "openness"], 10) {
        profile.opn = v;
    }
    if let Some(v) = read_i32(map, &["slf", "SLF", "selfishness"], 10) {
        profile.slf = v;
    }
    if let Some(v) = read_i32(map, &["blg", "BLG", "belonging", "belongingness"], 10) {
        profile.blg = v;
    }
    if let Some(v) = read_i32(map, &["agg", "AGG", "aggression", "aggressiveness"], 10) {
        profile.agg = v;
    }
    if let Some(v) = read_i32(map, &["ego", "EGO"], 10) {
        profile.ego = v;
    }
    if let Some(v) = read_i32(map, &["cnf", "CNF", "conformity"], 10) {
        profile.cnf = v;
    }
    if let Some(v) = read_i32(map, &["ext", "EXT", "extraversion"], 10) {
        profile.ext = v;
    }
    if let Some(v) = read_i32(map, &["trs", "TRS", "trust", "trusting"], 10) {
        profile.trs = v;
    }
    if let Some(v) = read_i32(map, &["cps", "CPS", "compassion"], 10) {
        profile.cps = v;
    }
    Ok(profile)
}
