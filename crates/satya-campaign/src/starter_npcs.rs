//! Typed starter NPC TOML deserialization and rules-legal [`CharacterSheetRecord`]
//! materialization (`data/npcs/*.toml`) shared across `satya-campaign` and `satya-signaling`.

use std::collections::BTreeMap;
use std::path::Path;

use satya_engine_character::{PrerequisiteMode, lookup_skill_node};
use satya_schema::{CharacterSheetRecord, SessionNpcEntry, SkillId};
use serde::{Deserialize, Serialize};

use crate::npc_generator::{
    NpcGenerationParams, NpcTemplateKind, generate_npc_from_prompt_with_pack,
};

fn default_age_years() -> i32 {
    36
}

/// Typed representation of one `[[npcs]]` entry in `data/npcs/*.toml`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StarterNpcTomlEntry {
    #[serde(default)]
    pub npc_id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub age_years: Option<i32>,
    #[serde(default)]
    pub archetype: Option<String>,
    #[serde(default)]
    pub public_archetype: Option<String>,
    #[serde(default)]
    pub faction: Option<String>,
    #[serde(default)]
    pub public_faction: Option<String>,
    #[serde(default)]
    pub disposition: Option<String>,
    #[serde(default)]
    pub fatigue: Option<i32>,
    #[serde(default)]
    pub wound_shock: Option<i32>,
    #[serde(default)]
    pub attribute_tns: BTreeMap<String, i32>,
    #[serde(default)]
    pub skills: BTreeMap<String, i32>,
    #[serde(default)]
    pub psyche: BTreeMap<String, i32>,
    #[serde(default)]
    pub public_summary: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub secrets: Vec<String>,
    #[serde(default)]
    pub immediate_agenda: Option<String>,
    #[serde(default)]
    pub core_drive: Option<String>,
    #[serde(default)]
    pub dual_psyche_wedge_hint: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct StarterNpcTomlFile {
    #[serde(default)]
    npcs: Vec<StarterNpcTomlEntry>,
}

fn fnv1a64(text: &str) -> u64 {
    satya_schema::fnv1a64_bytes(text.as_bytes()).max(1)
}

/// Loads all typed `[[npcs]]` entries from `npc_toml_path`.
#[must_use]
pub fn load_starter_npc_entries(npc_toml_path: &Path) -> Vec<StarterNpcTomlEntry> {
    let Ok(raw) = std::fs::read_to_string(npc_toml_path) else {
        return Vec::new();
    };
    let Ok(parsed) = toml::from_str::<StarterNpcTomlFile>(&raw) else {
        return Vec::new();
    };
    parsed.npcs
}

/// Finds a starter NPC entry matching `npc_id_or_name` (exact `npc_id`, exact `name`, or slug/substring).
#[must_use]
pub fn find_starter_npc_entry<'a>(
    entries: &'a [StarterNpcTomlEntry],
    npc_id_or_name: &str,
) -> Option<&'a StarterNpcTomlEntry> {
    let needle = npc_id_or_name.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return None;
    }
    if let Some(exact_id) = entries
        .iter()
        .find(|e| e.npc_id.trim().eq_ignore_ascii_case(&needle))
    {
        return Some(exact_id);
    }
    if let Some(exact_name) = entries.iter().find(|e| {
        e.name
            .as_deref()
            .is_some_and(|n| n.trim().eq_ignore_ascii_case(&needle))
    }) {
        return Some(exact_name);
    }
    let slug_needle = needle.replace([' ', '.', '-', '\''], "_");
    entries.iter().find(|e| {
        let id_low = e.npc_id.trim().to_ascii_lowercase();
        let name_low = e.name.as_deref().unwrap_or("").trim().to_ascii_lowercase();
        id_low == slug_needle || name_low.contains(&needle)
    })
}

/// Converts a typed [`StarterNpcTomlEntry`] into a role-filtered [`SessionNpcEntry`].
#[must_use]
pub fn starter_npc_to_session_entry(
    entry: &StarterNpcTomlEntry,
    is_gm: bool,
) -> Option<SessionNpcEntry> {
    let npc_id = entry.npc_id.trim().to_ascii_lowercase();
    if npc_id.is_empty() {
        return None;
    }
    let name = entry
        .name
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&npc_id)
        .to_string();
    let full_archetype = entry.archetype.as_deref().unwrap_or("Contact");
    let archetype = if !is_gm {
        entry
            .public_archetype
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(full_archetype)
            .to_string()
    } else {
        full_archetype.to_string()
    };
    let full_faction = entry.faction.as_deref();
    let faction = if !is_gm {
        entry
            .public_faction
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .or(full_faction)
            .map(ToString::to_string)
    } else {
        full_faction.map(ToString::to_string)
    };
    let notes = entry.notes.as_deref().unwrap_or("");
    let public_summary = entry
        .public_summary
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(notes)
        .to_string();
    let age_years = entry.age_years.unwrap_or_else(default_age_years);
    let fatigue = entry.fatigue.unwrap_or(0);
    let wound_shock = entry.wound_shock.unwrap_or(0);
    let apparent_condition = format!(
        "{}{}",
        entry.disposition.as_deref().unwrap_or("steady"),
        if fatigue > 0 || wound_shock > 0 {
            format!(" · Fat {fatigue}/Shock {wound_shock}")
        } else {
            String::new()
        }
    );

    let mut psyche_summary = Vec::new();
    let mut top_skills = Vec::new();
    let mut gm_secret_dossier = None;
    let mut immediate_agenda = None;
    let mut core_drive = None;
    let mut dual_psyche_wedge_hint = None;

    if is_gm {
        psyche_summary = entry
            .psyche
            .iter()
            .map(|(k, v)| format!("{k}: {v}"))
            .collect();
        let mut pairs: Vec<(&str, i32)> =
            entry.skills.iter().map(|(k, &v)| (k.as_str(), v)).collect();
        pairs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        top_skills = pairs
            .into_iter()
            .take(5)
            .map(|(k, n)| format!("{k} (N={n})"))
            .collect();
        immediate_agenda = entry.immediate_agenda.clone();
        core_drive = entry.core_drive.clone();
        dual_psyche_wedge_hint = entry.dual_psyche_wedge_hint.clone();
        let mut dossier_parts = Vec::new();
        if !notes.trim().is_empty() {
            dossier_parts.push(format!("Notes: {}", notes.trim()));
        }
        if !entry.secrets.is_empty() {
            dossier_parts.push(format!("Secrets: {}", entry.secrets.join("; ")));
        }
        if let Some(ag) = &immediate_agenda {
            dossier_parts.push(format!("Immediate Agenda: {ag}"));
        }
        if let Some(cd) = &core_drive {
            dossier_parts.push(format!("Core Drive: {cd}"));
        }
        if let Some(wd) = &dual_psyche_wedge_hint {
            dossier_parts.push(format!("Wedge: {wd}"));
        }
        if !dossier_parts.is_empty() {
            gm_secret_dossier = Some(dossier_parts.join("\n"));
        }
    }

    Some(SessionNpcEntry {
        character_id: npc_id,
        character_name: name,
        callsign_or_role: match &faction {
            Some(fac) if !fac.trim().is_empty() => format!("{archetype} · {fac}"),
            _ => archetype,
        },
        age_years,
        public_summary,
        apparent_condition,
        is_persistent: true,
        gm_character: None,
        psyche_summary,
        top_skills,
        gm_secret_dossier,
        disposition: entry.disposition.clone(),
        faction_id: faction,
        immediate_agenda,
        core_drive,
        dual_psyche_wedge_hint,
    })
}

/// Maps legacy starter-TOML skill aliases onto canonical `satya-engine` [`SkillId`] slugs.
#[must_use]
pub fn normalize_starter_skill_id(raw: &str) -> &str {
    let trimmed = raw.trim();
    if lookup_skill_node(trimmed).is_some() {
        return trimmed;
    }
    match trimmed {
        "computer_science" => "algorithms_systems_architecture",
        "cryptography" => "cryptography_quantum_computing",
        "close_combat" => "hand_striking",
        "small_arms" => "pistols_handguns",
        "athletics" => "running_sprinting",
        "medicine" => "clinical_diagnosis_internal_medicine",
        "interrogation" => "interrogation_counter_interrogation",
        "surveillance" => "surveillance_reconnaissance_countersurveillance",
        "forensics" => "forensics_crime_scene_investigation",
        "mechanics_improvised" => "automotive_small_engine_mechanics",
        "stealth_infiltration" => "stealth_sneaking_hiding",
        "electronics_repair" => "electrical_power_systems",
        other => other,
    }
}

fn ensure_starter_skill_tree(
    ch: &mut CharacterSheetRecord,
    skill_id: &str,
    target_rank: i32,
    depth: usize,
) {
    if depth >= 8 {
        return;
    }
    let Some(spec) = lookup_skill_node(skill_id) else {
        return;
    };
    for &(code, min_val) in spec.min_chars {
        ch.characteristics
            .bump_min_by_code(code.code(), min_val.clamp(1, 20));
    }
    if let Some(first_access) = spec.allowed_access.first() {
        let tag = first_access.as_str().to_string();
        if !ch
            .granted_access_tags
            .iter()
            .any(|t| t.eq_ignore_ascii_case(&tag))
        {
            ch.granted_access_tags.push(tag);
        }
    }
    match spec.parent_mode {
        PrerequisiteMode::AllOf => {
            for &(parent_id, req_rank) in spec.parent_prereqs {
                ensure_starter_skill_tree(ch, parent_id, req_rank.clamp(1, 10) as i32, depth + 1);
            }
        }
        PrerequisiteMode::AnyOf => {
            if let Some(&(parent_id, req_rank)) = spec.parent_prereqs.first() {
                ensure_starter_skill_tree(ch, parent_id, req_rank.clamp(1, 10) as i32, depth + 1);
            }
        }
    }
    let clamped = target_rank.clamp(1, 10);
    let slot = ch.skills.entry(SkillId::from_static(spec.id)).or_insert(0);
    if *slot < clamped {
        *slot = clamped;
    }
}

/// Applies `attribute_tns`, `psyche`, and `skills` from `entry` onto `ch` while enforcing DAG prereqs.
pub fn apply_starter_toml_stats(ch: &mut CharacterSheetRecord, entry: &StarterNpcTomlEntry) {
    for (k, &raw_val) in &entry.attribute_tns {
        let val = raw_val.clamp(1, 20);
        match k.trim().to_ascii_uppercase().as_str() {
            "STR" | "FOR" => {
                ch.characteristics.for_stat = val;
                ch.characteristics.fit = val;
            }
            "DEX" => {
                ch.characteristics.dex = val;
                ch.characteristics.spd = ch.characteristics.spd.max(val - 1);
                ch.characteristics.kin = ch.characteristics.kin.max(val - 1);
            }
            "INT" | "ANA" => {
                ch.characteristics.ana = val;
                ch.characteristics.mem = ch.characteristics.mem.max(val - 1);
                ch.characteristics.ins = ch.characteristics.ins.max(val - 1);
            }
            "WIL" | "DIS" => {
                ch.characteristics.dis = val;
                ch.characteristics.foc = val;
            }
            other => {
                ch.characteristics.bump_min_by_code(other, val);
            }
        }
    }
    for (k, &raw_val) in &entry.psyche {
        ch.characteristics.set_psyche_by_code(k, raw_val);
    }
    for (k, &raw_rank) in &entry.skills {
        let canon = normalize_starter_skill_id(k);
        ensure_starter_skill_tree(ch, canon, raw_rank, 0);
    }
}

/// Builds a starter NPC [`SessionNpcEntry`] with an un-stamped [`CharacterSheetRecord`] ready for
/// server legality auditing and persistence.
#[must_use]
pub fn build_starter_npc_character(
    entry: &StarterNpcTomlEntry,
    pack_name: &str,
    owner_uid: &str,
    updated_at_us: i64,
    is_persistent: bool,
) -> Option<SessionNpcEntry> {
    let mut npc = starter_npc_to_session_entry(entry, true)?;
    npc.is_persistent = is_persistent;

    let gen_res = generate_npc_from_prompt_with_pack(
        &NpcGenerationParams {
            prompt: format!(
                "{} — {}. {}",
                npc.character_name, npc.callsign_or_role, npc.public_summary
            ),
            name_override: Some(npc.character_name.clone()),
            template: NpcTemplateKind::Auto,
            faction_archetype: None,
            career_terms: 3,
            seed: fnv1a64(&npc.character_id),
            owner_user_id: owner_uid.to_string(),
        },
        pack_name,
    );

    let mut ch = gen_res.character;
    ch.character_id = npc.character_id.clone();
    ch.owner_user_id = owner_uid.to_string();
    ch.character_name = npc.character_name.clone();
    ch.callsign_or_role = npc.callsign_or_role.clone();
    ch.age_years = npc.age_years;
    ch.faction_id = npc.faction_id.clone();
    ch.fatigue_level = entry.fatigue.unwrap_or(0);
    ch.wound_shock_index = entry.wound_shock.unwrap_or(0);
    ch.notes = npc.gm_secret_dossier.clone();
    ch.updated_at_us = updated_at_us;
    ch.lifepath_config_json = None;

    apply_starter_toml_stats(&mut ch, entry);
    npc.gm_character = Some(ch);
    Some(npc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_awakened_starter_npcs_materialize_cleanly() {
        let toml_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("data/npcs/awakened_npcs.toml");
        let entries = load_starter_npc_entries(&toml_path);
        assert_eq!(entries.len(), 22, "expected 6 original + 16 expanded NPCs");

        for entry in &entries {
            let built = build_starter_npc_character(
                entry,
                "awakened",
                "test-gm",
                1_700_000_000_000_000,
                true,
            )
            .unwrap_or_else(|| panic!("failed building {}", entry.npc_id));
            let ch = built.gm_character.expect("gm_character");
            assert!(
                !ch.skills.is_empty(),
                "{} should have non-empty skills",
                entry.npc_id
            );
            assert!(
                built.psyche_summary.len() == 9,
                "{} should have all 9 psyche traits",
                entry.npc_id
            );
        }

        let nadia = find_starter_npc_entry(&entries, "satyang_nadia_osei").expect("nadia");
        let nadia_public = starter_npc_to_session_entry(nadia, false).expect("nadia public");
        assert!(!nadia_public.callsign_or_role.contains("Ksitigarbha"));
        assert!(nadia_public.gm_secret_dossier.is_none());

        let daniel = find_starter_npc_entry(&entries, "satyang_daniel_king").expect("daniel");
        let daniel_public = starter_npc_to_session_entry(daniel, false).expect("daniel public");
        assert!(!daniel_public.callsign_or_role.contains("Vajrapani"));
        assert!(daniel_public.gm_secret_dossier.is_none());

        let yan = find_starter_npc_entry(&entries, "satyang_xu_yanling").expect("yan");
        let yan_public = starter_npc_to_session_entry(yan, false).expect("yan public");
        assert!(!yan_public.callsign_or_role.contains("Dìzàng"));
        assert!(!yan_public.callsign_or_role.contains("Ksitigarbha"));
        assert!(!yan_public.callsign_or_role.contains("Whisper Net"));
        assert!(yan_public.gm_secret_dossier.is_none());
    }
}
