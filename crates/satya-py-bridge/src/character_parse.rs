//! Flexible [`CharacterSheetRecord`] normalization shared across `satya-py-core` and `satya-py-campaign`.

use satya_schema::{CharacterAssetKind, CharacterSheetRecord, CharacterVerificationStatus};
use serde_json::{Map, Value, json};

const LIFEPATH_EXTRACT_KEYS: &[&str] = &[
    "youth_hobby",
    "personal_hobbies",
    "formative_events",
    "career_terms",
    "adolescent_life_event_roll_2d20",
    "adolescent_life_event_choice",
    "faction_archetype",
    "faction_id",
];

fn non_empty_str(map: &Map<String, Value>, key: &str) -> Option<String> {
    map.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn json_number_as_i64(val: &Value) -> Option<i64> {
    val.as_i64()
        .or_else(|| val.as_f64().filter(|f| f.is_finite()).map(|f| f as i64))
}

fn json_number_as_f64(val: &Value) -> Option<f64> {
    val.as_f64().filter(|f| f.is_finite())
}

/// Normalizes a partial or full Python/JSON character payload into a canonical [`CharacterSheetRecord`].
pub fn parse_flexible_character_record(
    val: Value,
    index: usize,
) -> Result<CharacterSheetRecord, String> {
    let raw = match val {
        Value::Null => Map::new(),
        Value::String(ref s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                Map::new()
            } else {
                let parsed: Value = serde_json::from_str(trimmed)
                    .map_err(|e| format!("Invalid CharacterSheetRecord JSON string: {e}"))?;
                match parsed {
                    Value::Null => Map::new(),
                    Value::Object(map) => map,
                    other => {
                        return Err(format!(
                            "CharacterSheetRecord JSON must be an object, got {other}"
                        ));
                    }
                }
            }
        }
        Value::Object(map) => map,
        other => {
            return Err(format!(
                "CharacterSheetRecord input must be a mapping/object, got {other}"
            ));
        }
    };

    let mut base = serde_json::to_value(CharacterSheetRecord::default())
        .map_err(|e| format!("Failed to serialize default CharacterSheetRecord: {e}"))?;
    let base_obj = base
        .as_object_mut()
        .ok_or_else(|| "Internal CharacterSheetRecord object error".to_string())?;

    let cid = non_empty_str(&raw, "character_id").unwrap_or_else(|| format!("pc-{index}"));
    let owner_uid = non_empty_str(&raw, "owner_user_id").unwrap_or_else(|| cid.clone());
    let cname = non_empty_str(&raw, "character_name").unwrap_or_else(|| cid.clone());
    base_obj.insert("character_id".to_string(), Value::String(cid));
    base_obj.insert("owner_user_id".to_string(), Value::String(owner_uid));
    base_obj.insert("character_name".to_string(), Value::String(cname));

    for key in ["callsign_or_role", "origin_label", "morale_state"] {
        if let Some(v) = non_empty_str(&raw, key) {
            base_obj.insert(key.to_string(), Value::String(v));
        }
    }
    if let Some(sha) = raw.get("content_sha256").and_then(Value::as_str) {
        base_obj.insert("content_sha256".to_string(), Value::String(sha.to_string()));
    }

    for key in [
        "mental_trauma",
        "social_wound",
        "notes",
        "server_signature_hex",
    ] {
        if let Some(v) = raw.get(key) {
            if v.is_null() {
                base_obj.insert(key.to_string(), Value::Null);
            } else if let Some(s) = v.as_str() {
                base_obj.insert(key.to_string(), Value::String(s.to_string()));
            }
        }
    }

    for key in [
        "faction_id",
        "faction_archetype",
        "miniature_preset",
        "miniature_color_hex",
    ] {
        let normalized = non_empty_str(&raw, key)
            .map(Value::String)
            .unwrap_or(Value::Null);
        base_obj.insert(key.to_string(), normalized);
    }

    let lifepath_val = if let Some(s) = non_empty_str(&raw, "lifepath_config_json") {
        Value::String(s)
    } else if let Some(obj) = raw.get("lifepath_config").and_then(Value::as_object) {
        let serialized = serde_json::to_string(obj)
            .map_err(|e| format!("Failed to serialize lifepath_config: {e}"))?;
        Value::String(serialized)
    } else {
        let mut extracted = Map::new();
        for &k in LIFEPATH_EXTRACT_KEYS {
            if let Some(v) = raw.get(k)
                && !v.is_null()
            {
                extracted.insert(k.to_string(), v.clone());
            }
        }
        if extracted.is_empty() {
            Value::Null
        } else {
            let serialized = serde_json::to_string(&extracted)
                .map_err(|e| format!("Failed to serialize extracted lifepath config: {e}"))?;
            Value::String(serialized)
        }
    };
    base_obj.insert("lifepath_config_json".to_string(), lifepath_val);

    if let Some(raw_chars) = raw.get("characteristics").and_then(Value::as_object)
        && let Some(base_chars) = base_obj
            .get_mut("characteristics")
            .and_then(Value::as_object_mut)
    {
        for (k, v) in raw_chars {
            let lk = k.trim().to_ascii_lowercase();
            let mapped = match lk.as_str() {
                "for" | "str" | "for_stat" => "for_stat",
                "height_m" => "hgt_m",
                "mass_kg" => "mas_kg",
                "social_savvy" => "sav",
                "bearing" | "poise" => "bea",
                "warmth" => "wrm",
                "openness" => "opn",
                "selfishness" => "slf",
                "belonging" | "belongingness" => "blg",
                "aggression" | "aggressiveness" => "agg",
                "conformity" => "cnf",
                "extraversion" => "ext",
                "trust" | "trusting" => "trs",
                "compassion" => "cps",
                other => other,
            };
            if mapped == "hgt_m" || mapped == "mas_kg" {
                if let Some(f) = json_number_as_f64(v) {
                    base_chars.insert(mapped.to_string(), json!(f));
                }
            } else if base_chars.contains_key(mapped)
                && let Some(i) = json_number_as_i64(v)
            {
                base_chars.insert(mapped.to_string(), json!(i as i32));
            }
        }
    }

    if let Some(raw_apts) = raw.get("aptitudes").and_then(Value::as_object)
        && let Some(base_apts) = base_obj.get_mut("aptitudes").and_then(Value::as_object_mut)
    {
        for (k, v) in raw_apts {
            let lk = k.trim().to_ascii_lowercase();
            if base_apts.contains_key(&lk)
                && let Some(i) = json_number_as_i64(v)
            {
                base_apts.insert(lk, json!(i as i32));
            }
        }
    }

    if let Some(raw_skills) = raw.get("skills").and_then(Value::as_object) {
        let mut skill_map = Map::new();
        for (k, v) in raw_skills {
            if let Some(i) = json_number_as_i64(v) {
                skill_map.insert(k.clone(), json!(i as i32));
            }
        }
        base_obj.insert("skills".to_string(), Value::Object(skill_map));
    }

    for key in [
        "version",
        "age_years",
        "campaign_sqm",
        "institutional_status",
        "street_cred",
        "debt_tier",
        "operational_heat",
        "exertion_marks",
        "social_composure_lost",
        "psyche_drift_marks",
        "updated_at_us",
    ] {
        if let Some(v) = raw.get(key)
            && let Some(i) = json_number_as_i64(v)
        {
            base_obj.insert(key.to_string(), json!(i));
        }
    }

    if let Some(v) = raw.get("fatigue_level").or_else(|| raw.get("fatigue_tier"))
        && let Some(i) = json_number_as_i64(v)
    {
        base_obj.insert("fatigue_level".to_string(), json!(i as i32));
    }
    if let Some(v) = raw
        .get("wound_shock_index")
        .or_else(|| raw.get("wound_shock_tier"))
        && let Some(i) = json_number_as_i64(v)
    {
        base_obj.insert("wound_shock_index".to_string(), json!(i as i32));
    }
    if let Some(f) = raw.get("blood_units_lost").and_then(json_number_as_f64) {
        base_obj.insert("blood_units_lost".to_string(), json!(f));
    }

    for key in ["sp_budget_valid", "dag_prereqs_valid"] {
        if let Some(b) = raw.get(key).and_then(Value::as_bool) {
            base_obj.insert(key.to_string(), Value::Bool(b));
        }
    }

    if let Some(vs) = non_empty_str(&raw, "verification_status") {
        let norm = CharacterVerificationStatus::from_code_str(&vs)
            .unwrap_or(CharacterVerificationStatus::TamperedOrOverBudget)
            .as_str();
        base_obj.insert(
            "verification_status".to_string(),
            Value::String(norm.to_string()),
        );
    }

    if let Some(arr) = raw.get("granted_access_tags").and_then(Value::as_array)
        && !arr.is_empty()
    {
        base_obj.insert("granted_access_tags".to_string(), Value::Array(arr.clone()));
    }

    for key in [
        "stage_history",
        "equipped_ranged_ids",
        "equipped_melee_codes",
        "equipped_armor_codes",
        "field_gear_ids",
        "load_bearing_ids",
        "carried_equipment",
        "hit_zones",
        "active_status_conditions",
        "audit_violations",
    ] {
        if let Some(arr) = raw.get(key).and_then(Value::as_array) {
            base_obj.insert(key.to_string(), Value::Array(arr.clone()));
        }
    }

    if let Some(arr) = raw.get("assets").and_then(Value::as_array) {
        let normalized_assets: Vec<Value> = arr
            .iter()
            .cloned()
            .map(|mut item| {
                if let Some(obj) = item.as_object_mut()
                    && let Some(kind_str) = obj
                        .get("asset_kind")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                {
                    let canon = CharacterAssetKind::from_code_str(&kind_str)
                        .unwrap_or_default()
                        .as_str();
                    obj.insert("asset_kind".to_string(), Value::String(canon.to_string()));
                }
                item
            })
            .collect();
        base_obj.insert("assets".to_string(), Value::Array(normalized_assets));
    }

    serde_json::from_value::<CharacterSheetRecord>(base)
        .map_err(|e| format!("Invalid CharacterSheetRecord: {e}"))
}

/// Normalizes a sequence of partial or full character objects into [`Vec<CharacterSheetRecord>`].
pub fn parse_flexible_character_list(val: Value) -> Result<Vec<CharacterSheetRecord>, String> {
    match val {
        Value::Null => Ok(Vec::new()),
        Value::Array(items) => items
            .into_iter()
            .enumerate()
            .map(|(idx, item)| parse_flexible_character_record(item, idx))
            .collect(),
        other => Err(format!(
            "Character sheet sequence must be a list/array, got {other}"
        )),
    }
}
