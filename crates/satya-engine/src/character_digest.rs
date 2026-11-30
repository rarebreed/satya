//! Compact Character Loadout Encoding, Scoped Sheet Digests, Categorized Skill Queries
//! & Concise Rules Primers for AI GM Context Efficiency
//! (`docs/ttrpg/02-core-mechanics/cascading_d20_and_tasks.md`, `03-character/skills_and_trees.md`).
//!
//! Single-source Rust implementation shared by `satya-py` and AI GM prompt/tool pipelines so
//! equipment tags, skill tree defaulting, characteristic `base_tn`, and rules primers never
//! drift or duplicate between Rust and Python.

use std::collections::{BTreeMap, BTreeSet};

use satya_schema::{
    AnatomicalZoneRecord, CharacterCharacteristicsRecord, CharacterSheetRecord, CodedEnum,
};
use serde::Serialize;

use crate::characteristics::CharacteristicCode;
use crate::loadout_carry::{CarrySlotKind, resolve_field_gear_item};
use crate::skills_catalog::{CANONICAL_SKILL_TREES, lookup_skill_node};
use crate::skills_trees::{SkillCategory, resolve_skill_tree_default};
use crate::task_resolution::ToolDependency;

/// Default maximum character length for Option A compact per-PC index lines.
pub const DEFAULT_COMPACT_INDEX_MAX_CHARS: usize = 280;

/// Conditional Action Mode Combat Primer injected ONLY when combat is active or
/// when a mechanics rules question is asked (~210 tokens; 0 tokens out of combat).
pub const SATYA_ACTION_MODE_COMBAT_PRIMER: &str = "\
[SATYA ACTION MODE COMBAT PRIMER — Active Encounter Only]\n\
- OODA & Count-Up Tick Clock: `Tick_start = max(1, 15 - OODA)`; `1 Tick = 0.25s`. Actors act at their `NextTick`; every action advances `NextTick += Effective TC`; the lowest `NextTick` acts next (NOT D&D round-robin turns).\n\
- Tactical Triad (`T / C / F`) Action Pool: Split `P_eff = T + C + F` around Neutral Baseline `B` within `T_max / C_max / F_max`:\n\
  * Tempo (`T`): `Effective TC = max(1, Base TC - floor((T - B) / 2))` (faster/slower ticks).\n\
  * Control (`C`): `Delta_ext = -(C - B)` (tighter accuracy / defense).\n\
  * Force (`F`): `+floor((F - B) / 2)` Shock / Damage (heavier impact / recoil).\n\
- Action Mode HUD & Trauma: Present concrete Combat Technique + `T/C/F` options (`Snap Shot [3 TC]`, `Combat Sighted Shot [6 TC]`, `Cover Peek [3 TC]`, `Thrust / Punch [3 TC]`, `Grab / Takedown [4 TC]`). Track anatomical hit zones, Bleed Grade, Wound Shock Index (`WSI`), and Fatigue.\n\
- Deep Rules Escalation: Call `query_satya_rules` for ballistics/penetration, armor DR/BABT, anatomical trauma tables, grappling, suppression, or cover geometry.";

/// Builds the always-on Satya Core Rules & Skill/Tool Cheat-Sheet (~170 tokens).
#[must_use]
pub fn satya_core_rules_cheatsheet() -> String {
    let cats = SkillCategory::ALL
        .iter()
        .map(|c| c.code())
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "[SATYA CORE RULES & SKILL DISCIPLINE]\n\
- Resolution: `2d20xN` cascade roll-over (`N` pairs for Skill Rank `N`) vs `TN_eff = 31 - C + Delta_ext + Delta_tool` (`+6` momentum carry on success; `-delta_under` carry on failure). Zero metacurrency.\n\
- Broad Categories vs. Canonical Skills (`141` Skills): [{cats}] are **broad query filter categories ONLY — NEVER skill names**! NEVER ask a player to roll `'Fieldcraft'`, `'Cyber'`, `'Technical'`, or `'Social'`, and NEVER invent generic names like `'Perception'` or `'Hacking'`.\n\
  * Choosing a Skill Check: Call `lookup_character_sheet(character, section=\"skills\", category=...)` to inspect the character's relevant `TRAINED` / `DEFAULT` canonical Satya skills in that category (`base_tn`, `secondary_char`, `+4`/`+8`/`NO_DEFAULT` tree default, `tool` dependency), then name that exact skill.\n\
  * OOC Skill-Applicability Questions: When a player asks OOC whether a skill applies to a task, call `lookup_character_sheet(character, section=\"skills\", query=...)` to inspect their rank, tree, and prerequisites, and call `query_satya_rules(\"<skill name>\")` if the skill name alone is not enough to confirm its scope.\n\
- Equipment & Tool Discipline: Check each PC's `[GM Vault & Session Index]` line (`WPN:`, `ARM:`, `TOOLS:`, `PACK:`). Items under `PACK:` (`~`) are stowed and cost ticks to retrieve; missing a `MANDATORY` tool blocks the check; missing a `SITUATIONAL` tool adds `+8/+12 Delta_ext`; kit `tool_mod` (e.g. `-1`, `-2`) applies `Delta_tool`.\n\
- Mortal Trauma (Zero HP): No hit points or magic healing; `13` anatomical hit zones track bone fractures, arterial bleeding, Wound Shock (`WSI`), and Fatigue (`C = 4–18` human baseline; `C = 19–20` only via heavy battery/heat-limited 2031–2035 prototype prosthetics).\n\
- 9-Axis Psyche & Social Combat: Characters carry `9` bipolar traits (`EGO, SLF, OPN, BLG, EXT, CNF, AGG, TRS, CPS`; `1–20`). Persuasion uses `INS`/`ITU` Empathy reads and **Dual-Psyche Wedges** inflicting Cognitive Dissonance—never flat mind-control rolls."
    )
}

/// Returns the integer score (`1..=20`) for any canonical [`CharacteristicCode`] on [`CharacterCharacteristicsRecord`].
#[must_use]
pub fn characteristic_value(
    chars: &CharacterCharacteristicsRecord,
    code: CharacteristicCode,
) -> i32 {
    match code {
        CharacteristicCode::SPD => chars.spd,
        CharacteristicCode::FOR => chars.for_stat,
        CharacteristicCode::DEX => chars.dex,
        CharacteristicCode::KIN => chars.kin,
        CharacteristicCode::HLT => chars.hlt,
        CharacteristicCode::FIT => chars.fit,
        CharacteristicCode::MAS => chars.mas_kg.round() as i32,
        CharacteristicCode::HGT => (chars.hgt_m * 100.0).round() as i32,
        CharacteristicCode::MEM => chars.mem,
        CharacteristicCode::ANA => chars.ana,
        CharacteristicCode::INS => chars.ins,
        CharacteristicCode::CRE => chars.cre,
        CharacteristicCode::DIS => chars.dis,
        CharacteristicCode::FOC => chars.foc,
        CharacteristicCode::COM => chars.com,
        CharacteristicCode::PRE => chars.pre,
        CharacteristicCode::ELO => chars.elo,
        CharacteristicCode::SAV => chars.sav,
        CharacteristicCode::BEA => chars.bea,
        CharacteristicCode::WRM => chars.wrm,
        CharacteristicCode::SIG => chars.sig,
        CharacteristicCode::HEA => chars.hea,
        CharacteristicCode::TAC => chars.tac,
        CharacteristicCode::OLF => chars.olf,
        CharacteristicCode::TAS => chars.tas,
        CharacteristicCode::ITU => chars.itu,
        CharacteristicCode::EGO => chars.ego,
        CharacteristicCode::SLF => chars.slf,
        CharacteristicCode::OPN => chars.opn,
        CharacteristicCode::BLG => chars.blg,
        CharacteristicCode::EXT => chars.ext,
        CharacteristicCode::CNF => chars.cnf,
        CharacteristicCode::AGG => chars.agg,
        CharacteristicCode::TRS => chars.trs,
        CharacteristicCode::CPS => chars.cps,
    }
}

/// Parses a comma/semicolon/pipe-separated `SkillCategory` filter (tolerating common AI aliases).
pub fn parse_skill_category_filter(raw: &str) -> Result<Vec<SkillCategory>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let mut parsed = Vec::new();
    for part in trimmed.split([',', ';', '|']) {
        let token = part.trim();
        if token.is_empty() {
            continue;
        }
        let upper = token.to_ascii_uppercase().replace(['-', ' '], "_");
        let cat = SkillCategory::from_code_str(&upper).or(match upper.as_str() {
            "TECH" | "TECHNOLOGY" | "ENG" | "ENGINEERING" | "REPAIR" | "CRAFT" => {
                Some(SkillCategory::Technical)
            }
            "MED" | "MEDICINE" | "SURGERY" | "FIRST_AID" | "BIO" | "BIOLOGY" => {
                Some(SkillCategory::Medical)
            }
            "CYB" | "HACKING" | "EW" | "SIGINT" | "COMMS" | "DIGITAL" | "COMPUTING" => {
                Some(SkillCategory::Cyber)
            }
            "SCI" | "CHEMISTRY" | "PHYSICS" | "MATH" => Some(SkillCategory::Science),
            "ATH" | "ATHLETICS" | "PARKOUR" => Some(SkillCategory::Athletic),
            "CMB" | "GUNS" | "MARKSMANSHIP" | "MELEE" | "TACTICAL" | "WEAPONS" => {
                Some(SkillCategory::Combat)
            }
            "SOC" | "PERSUASION" | "LANGUAGE" | "SOCIAL_INFLUENCE" => Some(SkillCategory::Social),
            "FLD" | "STEALTH" | "SURVIVAL" | "PERCEPTION" | "TRADECRAFT" => {
                Some(SkillCategory::Fieldcraft)
            }
            "ART" | "ARTS" | "MUSIC" | "CULINARY" => Some(SkillCategory::Artistic),
            "KNO" | "HUMANITIES" | "ACADEMIC" => Some(SkillCategory::Knowledge),
            _ => None,
        });
        match cat {
            Some(c) if !parsed.contains(&c) => parsed.push(c),
            Some(_) => {}
            None => {
                let valid = SkillCategory::ALL
                    .iter()
                    .map(|c| c.code())
                    .collect::<Vec<_>>()
                    .join(", ");
                return Err(format!(
                    "Unknown SkillCategory '{token}'. Valid categories: {valid}."
                ));
            }
        }
    }
    Ok(parsed)
}

fn map_gear_domain(category: &str, item_id: &str) -> &'static str {
    let cat_low = category.trim().to_ascii_lowercase();
    let id_low = item_id.trim().to_ascii_lowercase();
    if cat_low.contains("med")
        || id_low.contains("trauma")
        || id_low.contains("ifak")
        || id_low.contains("med")
    {
        "MED"
    } else if cat_low.contains("drone") || id_low.starts_with("drone_") {
        "DRN"
    } else if cat_low.contains("comms")
        || id_low.contains("comms")
        || id_low.contains("radio")
        || id_low.contains("jammer")
    {
        "COM"
    } else if cat_low.contains("optic")
        || id_low.starts_with("optic:")
        || id_low.contains("nvg")
        || id_low.contains("thermal")
    {
        "OPT"
    } else if cat_low.contains("tech")
        || id_low.contains("cyber")
        || id_low.contains("analyzer")
        || id_low.contains("lockpick")
    {
        "TECH"
    } else if cat_low.contains("ordnance") || id_low.starts_with("ordnance:") {
        "ORD"
    } else if cat_low.contains("survival") || id_low.contains("eva") || id_low.contains("hydration")
    {
        "SURV"
    } else if cat_low.contains("ammo") || id_low.starts_with("ammo_") {
        "AMMO"
    } else if cat_low.contains("edc") || id_low.starts_with("edc_") {
        "EDC"
    } else {
        "MISC"
    }
}

fn shorten_item_slug(raw_id: &str, custom_name: Option<&str>) -> String {
    if let Some(name) = custom_name.map(str::trim).filter(|s| !s.is_empty()) {
        return name
            .to_ascii_lowercase()
            .replace([' ', '/'], "_")
            .chars()
            .take(24)
            .collect();
    }
    let trimmed = raw_id.trim();
    match trimmed {
        "trauma_kit_pro" => return "trauma_kit".to_string(),
        "ifak_cat_tourniquet" => return "ifak".to_string(),
        "comms_tac_mesh" => return "tac_mesh".to_string(),
        "cyber_deck_analyzer" => return "cyber_deck".to_string(),
        "nvg_thermal_binocs" => return "nvg_thermal".to_string(),
        "eva_mag_thruster_pack" => return "eva_thruster".to_string(),
        "edc_multitool_pliers" => return "multitool".to_string(),
        _ => {}
    }
    let mut s = trimmed.to_ascii_lowercase();
    for prefix in [
        "edc_",
        "drone_ctrl_",
        "ordnance:",
        "optic:",
        "nonfirearm:",
        "concealable_",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.to_string();
            break;
        }
    }
    for suffix in ["_9mm", "_556", "_762", "_analyzer", "_binocs"] {
        if let Some(rest) = s.strip_suffix(suffix)
            && !rest.is_empty()
        {
            s = rest.to_string();
            break;
        }
    }
    s.chars().take(22).collect()
}

fn is_stowed_slot(carry_slot: &str, container_id: Option<&str>) -> bool {
    if container_id.is_some_and(|c| !c.trim().is_empty()) {
        return true;
    }
    let trimmed = carry_slot.trim();
    if trimmed.is_empty() {
        return false;
    }
    if let Some(kind) = CarrySlotKind::from_code_str(trimmed) {
        return kind.is_pack_slot();
    }
    let low = trimmed.to_ascii_lowercase();
    [
        "pack",
        "backpack",
        "rucksack",
        "stowed",
        "bag",
        "container",
        "trunk",
        "vehicle",
    ]
    .iter()
    .any(|kw| low.contains(kw))
}

#[derive(Debug, Clone)]
struct NormalizedCarryEntry {
    id: String,
    short: String,
    name: String,
    kind: String,
    domain: String,
    tool_mod: i32,
    qty: i32,
    carry_slot: String,
    stowed: bool,
    is_custom: bool,
    notes: Option<String>,
}

fn collect_normalized_equipment(sheet: &CharacterSheetRecord) -> Vec<NormalizedCarryEntry> {
    let mut entries: Vec<NormalizedCarryEntry> = Vec::new();
    let mut seen_ids: BTreeSet<(String, String)> = BTreeSet::new();

    for ce in &sheet.carried_equipment {
        let resolved = resolve_field_gear_item(&ce.item_id);
        let category = resolved
            .as_ref()
            .map(|r| r.category.as_str())
            .unwrap_or(&ce.item_kind);
        let kind_upper = ce.item_kind.trim().to_ascii_uppercase();
        let is_custom = kind_upper == "CUSTOM"
            || ce
                .custom_name
                .as_deref()
                .is_some_and(|n| !n.trim().is_empty());
        let name = ce
            .custom_name
            .as_deref()
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(str::to_string)
            .or_else(|| resolved.as_ref().map(|r| r.name.clone()))
            .unwrap_or_else(|| ce.item_id.clone());
        let domain = if is_custom {
            "CUST".to_string()
        } else {
            map_gear_domain(category, &ce.item_id).to_string()
        };
        let tool_mod = resolved.as_ref().map_or(0, |r| r.tool_mod);
        let notes = ce
            .notes
            .as_deref()
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(str::to_string)
            .or_else(|| resolved.map(|r| r.notes));
        let stowed = is_stowed_slot(&ce.carry_slot, ce.container_id.as_deref());
        seen_ids.insert((kind_upper.clone(), ce.item_id.to_ascii_lowercase()));
        entries.push(NormalizedCarryEntry {
            id: ce.item_id.clone(),
            short: shorten_item_slug(&ce.item_id, ce.custom_name.as_deref()),
            name,
            kind: kind_upper,
            domain,
            tool_mod,
            qty: ce.quantity.max(1),
            carry_slot: ce.carry_slot.clone(),
            stowed,
            is_custom,
            notes,
        });
    }

    let push_plain = |entries: &mut Vec<NormalizedCarryEntry>,
                      seen_ids: &mut BTreeSet<(String, String)>,
                      ids: &[String],
                      kind: &str,
                      default_slot: &str| {
        for raw_id in ids {
            let trimmed = raw_id.trim();
            if trimmed.is_empty() {
                continue;
            }
            let key = (kind.to_string(), trimmed.to_ascii_lowercase());
            if !seen_ids.insert(key) {
                continue;
            }
            let resolved = resolve_field_gear_item(trimmed);
            let category = resolved
                .as_ref()
                .map(|r| r.category.as_str())
                .unwrap_or(kind);
            let domain = map_gear_domain(category, trimmed).to_string();
            let tool_mod = resolved.as_ref().map_or(0, |r| r.tool_mod);
            let name = resolved
                .as_ref()
                .map_or_else(|| trimmed.to_string(), |r| r.name.clone());
            let notes = resolved.map(|r| r.notes);
            entries.push(NormalizedCarryEntry {
                id: trimmed.to_string(),
                short: shorten_item_slug(trimmed, None),
                name,
                kind: kind.to_string(),
                domain,
                tool_mod,
                qty: 1,
                carry_slot: default_slot.to_string(),
                stowed: false,
                is_custom: false,
                notes,
            });
        }
    };

    push_plain(
        &mut entries,
        &mut seen_ids,
        &sheet.equipped_ranged_ids,
        "RANGED",
        "SLING_OR_HOLSTER",
    );
    push_plain(
        &mut entries,
        &mut seen_ids,
        &sheet.equipped_melee_codes,
        "MELEE",
        "BELT_SCABBARD",
    );
    push_plain(
        &mut entries,
        &mut seen_ids,
        &sheet.equipped_armor_codes,
        "ARMOR",
        "WORN_ON_BODY",
    );
    push_plain(
        &mut entries,
        &mut seen_ids,
        &sheet.load_bearing_ids,
        "LBE",
        "WORN_ON_BODY",
    );
    push_plain(
        &mut entries,
        &mut seen_ids,
        &sheet.field_gear_ids,
        "FIELD_GEAR",
        "READY_GEAR",
    );

    entries
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let limit = if max_chars == 0 {
        DEFAULT_COMPACT_INDEX_MAX_CHARS
    } else {
        max_chars
    };
    if text.chars().count() <= limit {
        return text.to_string();
    }
    let mut out: String = text.chars().take(limit.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Formats Option A compact equipment/loadout line for `[GM Vault & Session Index]` (~30-45 tokens/PC).
///
/// Format: `{name} ({role}) | WPN:... | ARM:... | TOOLS: MED(...), COM(...) | PACK:~...`
#[must_use]
pub fn format_character_compact_index_line(
    sheet: &CharacterSheetRecord,
    max_chars: usize,
) -> String {
    let entries = collect_normalized_equipment(sheet);
    let mut weapons = Vec::new();
    let mut armor = Vec::new();
    let mut tools_by_domain: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut pack_items = Vec::new();

    for e in &entries {
        let qty_tag = if e.qty > 1 {
            format!("×{}", e.qty)
        } else {
            String::new()
        };
        let mod_tag = if e.tool_mod != 0 {
            format!(" {}", e.tool_mod)
        } else {
            String::new()
        };

        if e.stowed {
            pack_items.push(format!("~{}{}{}", e.short, mod_tag, qty_tag));
            continue;
        }

        match e.kind.as_str() {
            "RANGED" | "MELEE" | "WEAPON" => {
                weapons.push(format!("{}{}", e.short, qty_tag));
            }
            "ARMOR" => {
                armor.push(format!("{}{}", e.short, qty_tag));
            }
            "LBE" | "LOAD_BEARING" => {
                // Only mention pack if nothing else, or keep TOOLS focused on skill tools.
                tools_by_domain
                    .entry("RIG".to_string())
                    .or_default()
                    .push(format!("{}{}", e.short, qty_tag));
            }
            _ => {
                tools_by_domain
                    .entry(e.domain.clone())
                    .or_default()
                    .push(format!("{}{}{}", e.short, mod_tag, qty_tag));
            }
        }
    }

    let mut sections = vec![format!(
        "{} ({})",
        sheet.character_name, sheet.callsign_or_role
    )];
    if !weapons.is_empty() {
        sections.push(format!("WPN:{}", weapons.join(",")));
    }
    if !armor.is_empty() {
        sections.push(format!("ARM:{}", armor.join(",")));
    }
    if !tools_by_domain.is_empty() {
        let grouped = tools_by_domain
            .into_iter()
            .map(|(dom, items)| format!("{dom}({})", items.join(",")))
            .collect::<Vec<_>>()
            .join(", ");
        sections.push(format!("TOOLS: {grouped}"));
    }
    if !pack_items.is_empty() {
        sections.push(format!("PACK:{}", pack_items.join(",")));
    }
    if sections.len() == 1 {
        sections.push("GEAR:none".to_string());
    }

    truncate_chars(&sections.join(" | "), max_chars)
}

/// Structured tool/item entry inside [`CharacterEquipmentDigest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EquipmentDigestItem {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub domain: String,
    pub tool_mod: i32,
    pub qty: i32,
    pub carry_slot: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

impl From<&NormalizedCarryEntry> for EquipmentDigestItem {
    fn from(e: &NormalizedCarryEntry) -> Self {
        Self {
            id: e.id.clone(),
            name: e.name.clone(),
            kind: e.kind.clone(),
            domain: e.domain.clone(),
            tool_mod: e.tool_mod,
            qty: e.qty,
            carry_slot: e.carry_slot.clone(),
            notes: e.notes.clone(),
        }
    }
}

/// Weapon lists inside [`CharacterEquipmentDigest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EquipmentWeaponsDigest {
    pub ranged: Vec<String>,
    pub melee: Vec<String>,
}

/// Token-efficient `section="equipment"` response for `lookup_character_sheet`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CharacterEquipmentDigest {
    pub character_id: String,
    pub character_name: String,
    pub compact_loadout: String,
    pub weapons: EquipmentWeaponsDigest,
    pub armor: Vec<String>,
    pub load_bearing: Vec<String>,
    pub ready_tools: Vec<EquipmentDigestItem>,
    pub stowed_pack: Vec<EquipmentDigestItem>,
    pub custom_items: Vec<EquipmentDigestItem>,
}

/// Builds the structured `equipment` digest for `sheet`.
#[must_use]
pub fn build_character_equipment_digest(sheet: &CharacterSheetRecord) -> CharacterEquipmentDigest {
    let entries = collect_normalized_equipment(sheet);
    let mut ready_tools = Vec::new();
    let mut stowed_pack = Vec::new();
    let mut custom_items = Vec::new();

    for e in &entries {
        if e.is_custom {
            custom_items.push(EquipmentDigestItem::from(e));
        }
        if e.stowed {
            stowed_pack.push(EquipmentDigestItem::from(e));
        } else if !matches!(
            e.kind.as_str(),
            "RANGED" | "MELEE" | "WEAPON" | "ARMOR" | "LBE" | "LOAD_BEARING"
        ) {
            ready_tools.push(EquipmentDigestItem::from(e));
        }
    }

    CharacterEquipmentDigest {
        character_id: sheet.character_id.clone(),
        character_name: sheet.character_name.clone(),
        compact_loadout: format_character_compact_index_line(
            sheet,
            DEFAULT_COMPACT_INDEX_MAX_CHARS,
        ),
        weapons: EquipmentWeaponsDigest {
            ranged: sheet.equipped_ranged_ids.clone(),
            melee: sheet.equipped_melee_codes.clone(),
        },
        armor: sheet.equipped_armor_codes.clone(),
        load_bearing: sheet.load_bearing_ids.clone(),
        ready_tools,
        stowed_pack,
        custom_items,
    }
}

/// Token-efficient `section="status"` response for `lookup_character_sheet`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CharacterStatusDigest {
    pub character_id: String,
    pub character_name: String,
    pub injured_hit_zones: Vec<AnatomicalZoneRecord>,
    pub fatigue_level: i32,
    pub exertion_marks: i32,
    pub wound_shock_index: i32,
    pub blood_units_lost: f64,
    pub active_status_conditions: Vec<String>,
    pub morale_state: String,
    pub mental_trauma: Option<String>,
    pub social_composure_lost: i32,
    pub social_wound: Option<String>,
    pub psyche_drift_marks: i32,
}

/// Builds the anatomical trauma, fatigue, blood loss, and psyche status digest for `sheet`.
#[must_use]
pub fn build_character_status_digest(sheet: &CharacterSheetRecord) -> CharacterStatusDigest {
    let injured_hit_zones = sheet
        .hit_zones
        .iter()
        .filter(|hz| {
            hz.wound_tier > 0
                || hz.bleed_grade > 0
                || !hz.bone_status.eq_ignore_ascii_case("INTACT")
        })
        .cloned()
        .collect();
    CharacterStatusDigest {
        character_id: sheet.character_id.clone(),
        character_name: sheet.character_name.clone(),
        injured_hit_zones,
        fatigue_level: sheet.fatigue_level,
        exertion_marks: sheet.exertion_marks,
        wound_shock_index: sheet.wound_shock_index,
        blood_units_lost: sheet.blood_units_lost,
        active_status_conditions: sheet.active_status_conditions.clone(),
        morale_state: sheet.morale_state.clone(),
        mental_trauma: sheet.mental_trauma.clone(),
        social_composure_lost: sheet.social_composure_lost,
        social_wound: sheet.social_wound.clone(),
        psyche_drift_marks: sheet.psyche_drift_marks,
    }
}

/// Ranked skill entry inside [`CharacterSummaryDigest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TopSkillEntry {
    pub skill_id: String,
    pub name: String,
    pub rank: i32,
}

/// Token-efficient `section="summary"` response for `lookup_character_sheet`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CharacterSummaryDigest {
    pub character_id: String,
    pub character_name: String,
    pub callsign_or_role: String,
    pub owner_user_id: String,
    pub compact_loadout: String,
    pub top_skills: Vec<TopSkillEntry>,
    pub status: CharacterStatusDigest,
}

/// Builds a compact PC summary with Option A loadout, top 8 trained skills, and trauma/fatigue status.
#[must_use]
pub fn build_character_summary_digest(sheet: &CharacterSheetRecord) -> CharacterSummaryDigest {
    let mut ranked: Vec<TopSkillEntry> = sheet
        .skills
        .iter()
        .filter(|(_, rank)| **rank > 0)
        .map(|(sid, rank)| TopSkillEntry {
            skill_id: sid.clone(),
            name: lookup_skill_node(sid).map_or_else(|| sid.clone(), |s| s.name.to_string()),
            rank: *rank,
        })
        .collect();
    ranked.sort_by(|a, b| {
        b.rank
            .cmp(&a.rank)
            .then_with(|| a.skill_id.cmp(&b.skill_id))
    });
    ranked.truncate(8);

    CharacterSummaryDigest {
        character_id: sheet.character_id.clone(),
        character_name: sheet.character_name.clone(),
        callsign_or_role: sheet.callsign_or_role.clone(),
        owner_user_id: sheet.owner_user_id.clone(),
        compact_loadout: format_character_compact_index_line(
            sheet,
            DEFAULT_COMPACT_INDEX_MAX_CHARS,
        ),
        top_skills: ranked,
        status: build_character_status_digest(sheet),
    }
}

/// Compact canonical skill row returned by [`query_character_skills_digest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResolvedSkillDigestRow {
    pub skill_id: String,
    pub name: String,
    pub tree: &'static str,
    pub skill_type: &'static str,
    pub status: String,
    pub effective_n: usize,
    pub categories: Vec<&'static str>,
    pub char: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secondary_char: Option<String>,
    pub base_tn: i32,
    pub tool: &'static str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parents: Vec<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_delta_ext: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_source: Option<String>,
}

/// Category-filtered canonical Satya skill lookup result for `lookup_character_sheet(section="skills", category=...)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CharacterSkillsDigest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub character_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub character_name: Option<String>,
    pub category_filter: Vec<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    pub skill_count: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub character_relevant_skills: Vec<String>,
    pub skills: Vec<ResolvedSkillDigestRow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub available_categories: Option<BTreeMap<&'static str, usize>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valid_categories: Option<Vec<&'static str>>,
}

fn category_counts() -> BTreeMap<&'static str, usize> {
    let mut counts = BTreeMap::new();
    for cat in SkillCategory::ALL {
        let count = CANONICAL_SKILL_TREES
            .iter()
            .filter(|node| node.categories.contains(&cat))
            .count();
        counts.insert(cat.code(), count);
    }
    counts
}

fn tool_dependency_upper(dep: ToolDependency) -> &'static str {
    match dep {
        ToolDependency::None => "NONE",
        ToolDependency::Situational => "SITUATIONAL",
        ToolDependency::Mandatory => "MANDATORY",
    }
}

/// Resolves canonical Satya skills from [`CANONICAL_SKILL_TREES`] (`141` skills) for `sheet`
/// (or catalog-only when `sheet` is `None`), optionally filtered by [`SkillCategory`] and substring `query_filter`.
#[must_use]
pub fn query_character_skills_digest(
    sheet: Option<&CharacterSheetRecord>,
    category_filter: &str,
    query_filter: &str,
) -> CharacterSkillsDigest {
    let char_id = sheet.map(|s| s.character_id.clone());
    let char_name = sheet.map(|s| s.character_name.clone());
    let q_trimmed = query_filter.trim();
    let q_opt = (!q_trimmed.is_empty()).then(|| q_trimmed.to_string());

    let parsed_cats = match parse_skill_category_filter(category_filter) {
        Ok(cats) => cats,
        Err(err) => {
            return CharacterSkillsDigest {
                character_id: char_id,
                character_name: char_name,
                category_filter: Vec::new(),
                query: q_opt,
                skill_count: 0,
                character_relevant_skills: Vec::new(),
                skills: Vec::new(),
                available_categories: None,
                hint: None,
                error: Some(err),
                valid_categories: Some(SkillCategory::ALL.iter().map(|c| c.code()).collect()),
            };
        }
    };
    let cat_codes: Vec<&'static str> = parsed_cats.iter().map(|c| c.code()).collect();

    if parsed_cats.is_empty() && q_opt.is_none() && sheet.is_none() {
        let counts = category_counts();
        return CharacterSkillsDigest {
            character_id: None,
            character_name: None,
            category_filter: Vec::new(),
            query: None,
            skill_count: CANONICAL_SKILL_TREES.len(),
            character_relevant_skills: Vec::new(),
            skills: Vec::new(),
            available_categories: Some(counts),
            hint: Some(
                "Pass `category` (e.g. 'CYBER', 'MEDICAL', 'COMBAT') or `query` to list canonical Satya skills."
                    .to_string(),
            ),
            error: None,
            valid_categories: None,
        };
    }

    let skills_usize: BTreeMap<String, usize> = sheet
        .map(|s| {
            s.skills
                .iter()
                .filter(|(_, v)| **v > 0)
                .map(|(k, v)| (k.clone(), *v as usize))
                .collect()
        })
        .unwrap_or_default();

    let default_chars = CharacterCharacteristicsRecord::default();
    let chars_rec = sheet.map_or(&default_chars, |s| &s.characteristics);
    let q_low = q_trimmed.to_ascii_lowercase();
    let trained_only = parsed_cats.is_empty() && q_opt.is_none() && sheet.is_some();

    let mut rows: Vec<(u8, i32, usize, ResolvedSkillDigestRow)> = Vec::new();
    for node in CANONICAL_SKILL_TREES {
        if !parsed_cats.is_empty() && !node.categories.iter().any(|c| parsed_cats.contains(c)) {
            continue;
        }
        if !q_low.is_empty() {
            let matches_id = node.id.to_ascii_lowercase().contains(&q_low);
            let matches_name = node.name.to_ascii_lowercase().contains(&q_low);
            let matches_cat = node
                .categories
                .iter()
                .any(|c| c.code().to_ascii_lowercase().contains(&q_low));
            if !matches_id && !matches_name && !matches_cat {
                continue;
            }
        }

        let direct_n = skills_usize.get(node.id).copied().unwrap_or(0);
        if trained_only && direct_n == 0 {
            continue;
        }

        let char_score = characteristic_value(chars_rec, node.primary_char);
        let base_tn = 31 - char_score;
        let char_tag = format!("{}({char_score})", node.primary_char.code());
        let secondary_char = node
            .secondary_char
            .map(|sc| format!("{}({})", sc.code(), characteristic_value(chars_rec, sc)));
        let parents: Vec<&'static str> = node.parent_prereqs.iter().map(|(pid, _)| *pid).collect();
        let cats: Vec<&'static str> = node.categories.iter().map(|c| c.code()).collect();
        let tool = tool_dependency_upper(node.tool_dependency);

        let (rank_bucket, penalty_sort, effective_n, status, default_delta_ext, default_source) =
            if sheet.is_none() {
                let st = if node.defaultable {
                    "CANONICAL"
                } else {
                    "NO_DEFAULT"
                };
                (
                    if node.defaultable { 0 } else { 1 },
                    0,
                    0,
                    st.to_string(),
                    None,
                    None,
                )
            } else if direct_n >= 1 {
                (0, 0, direct_n, "TRAINED".to_string(), None, None)
            } else {
                let def = resolve_skill_tree_default(node.id, &skills_usize);
                if def.can_attempt {
                    (
                        1,
                        def.default_penalty_delta_ext,
                        def.effective_n,
                        "DEFAULT".to_string(),
                        Some(def.default_penalty_delta_ext),
                        def.source_skill_id,
                    )
                } else if !node.defaultable {
                    (3, 99, 0, "NO_DEFAULT".to_string(), None, None)
                } else {
                    (2, 99, 0, "UNTRAINED".to_string(), None, None)
                }
            };

        rows.push((
            rank_bucket,
            penalty_sort,
            effective_n,
            ResolvedSkillDigestRow {
                skill_id: node.id.to_string(),
                name: node.name.to_string(),
                tree: node.tree.label(),
                skill_type: node.skill_type.as_str(),
                status,
                effective_n,
                categories: cats,
                char: char_tag,
                secondary_char,
                base_tn,
                tool,
                parents,
                default_delta_ext,
                default_source,
            },
        ));
    }

    rows.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| b.2.cmp(&a.2))
            .then_with(|| a.3.skill_id.cmp(&b.3.skill_id))
    });
    let skills: Vec<ResolvedSkillDigestRow> = rows.into_iter().map(|(_, _, _, row)| row).collect();
    let count = skills.len();
    let character_relevant_skills: Vec<String> =
        if sheet.is_some() && (!parsed_cats.is_empty() || q_opt.is_some()) {
            skills
                .iter()
                .filter(|row| row.status == "TRAINED" || row.status == "DEFAULT")
                .map(|row| {
                    if row.status == "TRAINED" {
                        format!(
                            "{} [TRAINED N={}, {} TN {}, tool={}]",
                            row.name, row.effective_n, row.char, row.base_tn, row.tool
                        )
                    } else {
                        let delta = row.default_delta_ext.unwrap_or(4);
                        let src = row.default_source.as_deref().unwrap_or("tree");
                        format!(
                            "{} [DEFAULT +{} from {}, N={}, {} TN {}, tool={}]",
                            row.name, delta, src, row.effective_n, row.char, row.base_tn, row.tool
                        )
                    }
                })
                .collect()
        } else {
            Vec::new()
        };
    let hint = if trained_only {
        Some(
            "Showing trained skills only. Pass `category` (e.g. 'CYBER', 'MEDICAL', 'TECHNICAL') or `query` to inspect untrained and defaultable canonical Satya skills."
                .to_string(),
        )
    } else {
        Some(
            "Category filters (e.g. FIELDCRAFT, CYBER, TECHNICAL) are NOT skill names. Pick an exact canonical skill `name` from `character_relevant_skills` or `skills` above; if unsure whether a skill applies to the task, call `query_satya_rules` with the skill name for its full Rules Book definition."
                .to_string(),
        )
    };

    CharacterSkillsDigest {
        character_id: char_id,
        character_name: char_name,
        category_filter: cat_codes,
        query: q_opt,
        skill_count: count,
        character_relevant_skills,
        skills,
        available_categories: trained_only.then(category_counts),
        hint,
        error: None,
        valid_categories: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use satya_schema::CarriedEquipmentRecord;

    fn sample_sheet() -> CharacterSheetRecord {
        let mut sheet = CharacterSheetRecord {
            character_id: "pc-trevor".to_string(),
            owner_user_id: "u-trevor".to_string(),
            character_name: "Trevor Atkins".to_string(),
            callsign_or_role: "Satyang — Vajrapani".to_string(),
            equipped_ranged_ids: vec!["sig_p320_9mm".to_string()],
            equipped_melee_codes: vec!["combat_knife".to_string()],
            equipped_armor_codes: vec!["CONCEALABLE_VEST_3A".to_string()],
            field_gear_ids: vec![
                "ifak_cat_tourniquet".to_string(),
                "trauma_kit_pro".to_string(),
                "comms_tac_mesh".to_string(),
            ],
            carried_equipment: vec![
                CarriedEquipmentRecord {
                    item_kind: "FIELD_GEAR".to_string(),
                    item_id: "trauma_kit_pro".to_string(),
                    carry_slot: "PACK_MAIN_COMPARTMENT".to_string(),
                    container_id: Some("ruck_25l".to_string()),
                    quantity: 1,
                    custom_name: None,
                    custom_mass_grams: None,
                    notes: None,
                },
                CarriedEquipmentRecord {
                    item_kind: "CUSTOM".to_string(),
                    item_id: "custom-burner".to_string(),
                    carry_slot: "PACK_EXTERNAL_QUICK".to_string(),
                    container_id: None,
                    quantity: 2,
                    custom_name: Some("Burner Phone".to_string()),
                    custom_mass_grams: Some(180),
                    notes: Some("Prepaid clinic line".to_string()),
                },
            ],
            fatigue_level: 2,
            wound_shock_index: 1,
            ..CharacterSheetRecord::default()
        };
        sheet.characteristics.ana = 14;
        sheet.characteristics.for_stat = 13;
        sheet.skills.insert("digital_ai_literacy".to_string(), 3);
        sheet.skills.insert("pistols".to_string(), 2);
        sheet
    }

    #[test]
    fn compact_index_line_encodes_ready_tools_and_packed_custom_items() {
        let sheet = sample_sheet();
        let line = format_character_compact_index_line(&sheet, DEFAULT_COMPACT_INDEX_MAX_CHARS);
        assert!(line.contains("Trevor Atkins (Satyang — Vajrapani)"));
        assert!(line.contains("WPN:sig_p320,combat_knife"));
        assert!(line.contains("ARM:vest_3a"));
        assert!(line.contains("TOOLS: COM(tac_mesh -1), MED(ifak)"));
        assert!(line.contains("PACK:~trauma_kit -1,~burner_phone×2"));
        assert!(line.chars().count() <= DEFAULT_COMPACT_INDEX_MAX_CHARS);

        let empty = CharacterSheetRecord::default();
        assert!(format_character_compact_index_line(&empty, 0).ends_with("GEAR:none"));
        let capped = format_character_compact_index_line(&sheet, 40);
        assert_eq!(capped.chars().count(), 40);
        assert!(capped.ends_with('…'));
    }

    #[test]
    fn equipment_and_status_digests_strip_uninjured_zones() {
        let mut sheet = sample_sheet();
        sheet.hit_zones = vec![
            AnatomicalZoneRecord {
                location_code: "LEFT_ARM".to_string(),
                wound_tier: 0,
                bone_status: "INTACT".to_string(),
                bleed_grade: 0,
            },
            AnatomicalZoneRecord {
                location_code: "THORAX".to_string(),
                wound_tier: 2,
                bone_status: "FRACTURED".to_string(),
                bleed_grade: 1,
            },
        ];

        let eq = build_character_equipment_digest(&sheet);
        assert_eq!(eq.ready_tools.len(), 2);
        assert_eq!(eq.stowed_pack.len(), 2);
        assert_eq!(eq.custom_items.len(), 1);
        assert_eq!(eq.custom_items[0].qty, 2);

        let st = build_character_status_digest(&sheet);
        assert_eq!(st.injured_hit_zones.len(), 1);
        assert_eq!(st.injured_hit_zones[0].location_code, "THORAX");
        assert_eq!(st.fatigue_level, 2);
    }

    #[test]
    fn categorized_skill_query_resolves_canonical_defaults_and_no_default() {
        let sheet = sample_sheet();
        let cyber = query_character_skills_digest(Some(&sheet), "CYBER", "");
        assert!(cyber.error.is_none());
        assert!(!cyber.character_relevant_skills.is_empty());
        assert!(
            cyber
                .character_relevant_skills
                .iter()
                .any(|s| s.contains("Digital") && s.contains("TRAINED"))
        );
        assert!(
            cyber
                .hint
                .as_deref()
                .is_some_and(|h| h.contains("NOT skill names") && h.contains("query_satya_rules"))
        );
        let ew = cyber
            .skills
            .iter()
            .find(|s| s.skill_id == "electronic_warfare_sigint_comms")
            .expect("EW/SIGINT skill in CYBER");
        assert_eq!(ew.name, "Electronic Warfare, SIGINT & Tactical Comms");
        assert_eq!(ew.tool, "MANDATORY");
        assert!(ew.tree.contains("Tree 1"));
        assert!(!ew.skill_type.is_empty());
        assert!(ew.secondary_char.is_some());
        assert!(!ew.parents.is_empty());

        // Verify FOR characteristic mapping (`31 - 13 = 18`)
        let athletics = query_character_skills_digest(Some(&sheet), "ATHLETIC", "climbing");
        assert_eq!(athletics.skills[0].char, "FOR(13)");
        assert_eq!(athletics.skills[0].base_tn, 18);

        // No-default surgical node cannot be defaulted
        let med = query_character_skills_digest(Some(&sheet), "MEDICAL", "surgery");
        let surg = med
            .skills
            .iter()
            .find(|s| s.skill_id == "trauma_orthopedic_general_surgery")
            .expect("trauma surgery node");
        assert_eq!(surg.status, "NO_DEFAULT");

        // Invalid category returns valid list
        let bad = query_character_skills_digest(Some(&sheet), "TECHNOLOGY_FAKE", "");
        assert!(bad.error.as_deref().is_some_and(|e| e.contains("CYBER")));
        assert_eq!(bad.valid_categories.as_ref().map(Vec::len), Some(10));

        // Sheet-less lookup returns all 141 when queried by empty/category
        let catalog = query_character_skills_digest(None, "", "");
        assert_eq!(catalog.skill_count, 141);
        assert_eq!(
            catalog.available_categories.as_ref().map(BTreeMap::len),
            Some(10)
        );
    }

    #[test]
    fn rules_cheatsheet_and_combat_primer_cover_core_formulae() {
        let core = satya_core_rules_cheatsheet();
        for cat in SkillCategory::ALL {
            assert!(core.contains(cat.code()));
        }
        assert!(core.contains("lookup_character_sheet"));
        assert!(core.contains("NEVER skill names"));
        assert!(core.contains("Fieldcraft"));
        assert!(core.contains("query_satya_rules"));
        assert!(core.contains("Zero HP"));
        assert!(core.contains("9-Axis Psyche"));
        assert!(SATYA_ACTION_MODE_COMBAT_PRIMER.contains("Tick_start"));
        assert!(SATYA_ACTION_MODE_COMBAT_PRIMER.contains("Effective TC"));
        assert!(SATYA_ACTION_MODE_COMBAT_PRIMER.contains("query_satya_rules"));
    }
}
