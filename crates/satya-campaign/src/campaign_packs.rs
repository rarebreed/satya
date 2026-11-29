//! Canonical single-source `config/campaign.toml` configuration model & embedded fallback.
//!
//! Embeds `config/campaign.toml` once at compile time (`DEFAULT_CAMPAIGN_TOML`) so both Rust
//! services (`satya-signaling`) and Python orchestrators (`satya_py` -> `satya_ml.campaign_config`)
//! share one authoritative source for active pack defaults without duplicated fallback tables.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

/// Embedded copy of the workspace `config/campaign.toml`.
pub const DEFAULT_CAMPAIGN_TOML: &str = include_str!("../../../config/campaign.toml");

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct StarterScenarioSpec {
    #[serde(default)]
    pub episode_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub campaign_premise: String,
    #[serde(default)]
    pub planned_beats: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct PackTokenSpec {
    #[serde(default)]
    pub token_id: String,
    #[serde(default)]
    pub entity_id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub model_preset: String,
    #[serde(default)]
    pub color_hex: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct PackCombatSpawnSpec {
    #[serde(default)]
    pub entity_id: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub role_or_faction: String,
    #[serde(default)]
    pub ooda_score: i32,
    #[serde(default)]
    pub zone_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PackZoneLabelsSpec {
    #[serde(default)]
    pub hostile: String,
    #[serde(default)]
    pub player: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct PackAiPlayerSpec {
    #[serde(default)]
    pub character_id: String,
    #[serde(default)]
    pub character_name: String,
    #[serde(default)]
    pub callsign_or_role: String,
    #[serde(default)]
    pub archetype: String,
    #[serde(default)]
    pub faction: String,
    #[serde(default)]
    pub characteristics: BTreeMap<String, i32>,
    #[serde(default)]
    pub attribute_tns: BTreeMap<String, i32>,
    #[serde(default)]
    pub skills: BTreeMap<String, i32>,
    #[serde(default)]
    pub combat_stance: String,
    #[serde(default)]
    pub fatigue_level: i32,
    #[serde(default)]
    pub wound_shock_index: f64,
    #[serde(default)]
    pub loadout: Vec<String>,
    #[serde(default)]
    pub biography: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct CampaignPackSpec {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub default_sector_preset: String,
    #[serde(default)]
    pub allow_scifi_sector_presets: bool,
    #[serde(default)]
    pub lore_dirs: Vec<String>,
    #[serde(default)]
    pub npc_toml_file: String,
    #[serde(default)]
    pub factions: Vec<String>,
    #[serde(default)]
    pub starter_scenario: StarterScenarioSpec,
    #[serde(default)]
    pub default_ally_token: PackTokenSpec,
    #[serde(default)]
    pub default_hostile_token: PackTokenSpec,
    #[serde(default)]
    pub default_combat_spawn: PackCombatSpawnSpec,
    #[serde(default)]
    pub default_zone_labels: PackZoneLabelsSpec,
    #[serde(default)]
    pub default_ai_player: PackAiPlayerSpec,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CampaignConfigFile {
    #[serde(default = "default_active_pack_string")]
    pub active_pack: String,
    #[serde(default)]
    pub packs: BTreeMap<String, CampaignPackSpec>,
}

fn default_active_pack_string() -> String {
    "awakened".to_string()
}

/// Parses a `campaign.toml` payload into [`CampaignConfigFile`].
pub fn parse_campaign_config_toml(raw: &str) -> Result<CampaignConfigFile, String> {
    toml::from_str::<CampaignConfigFile>(raw).map_err(|e| format!("Invalid campaign.toml: {e}"))
}

/// Returns the parsed compile-time embedded `config/campaign.toml` singleton.
pub fn embedded_campaign_config() -> &'static CampaignConfigFile {
    static EMBEDDED: OnceLock<CampaignConfigFile> = OnceLock::new();
    EMBEDDED.get_or_init(|| {
        parse_campaign_config_toml(DEFAULT_CAMPAIGN_TOML)
            .expect("embedded config/campaign.toml must parse cleanly")
    })
}

/// Returns the default `active_pack` identifier configured in embedded `config/campaign.toml`.
#[must_use]
pub fn default_active_pack_name() -> &'static str {
    embedded_campaign_config().active_pack.as_str()
}

/// Looks up a pack definition from the embedded `config/campaign.toml` (falling back to the active pack).
#[must_use]
pub fn embedded_pack_spec(pack_name: &str) -> Option<&'static CampaignPackSpec> {
    let cfg = embedded_campaign_config();
    let key = pack_name.trim().to_ascii_lowercase();
    cfg.packs
        .get(&key)
        .or_else(|| cfg.packs.get(cfg.active_pack.as_str()))
        .or_else(|| cfg.packs.values().next())
}

/// Loads and parses a `config/campaign.toml` file from disk on non-wasm targets.
#[cfg(not(target_arch = "wasm32"))]
#[must_use]
pub fn load_campaign_config_from_path(path: &std::path::Path) -> Option<CampaignConfigFile> {
    let raw = std::fs::read_to_string(path).ok()?;
    parse_campaign_config_toml(&raw).ok()
}

/// Built-in read-only GM Document primer synthesized from the active campaign pack (`config/campaign.toml`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignDefaultGmDoc {
    pub doc_id: String,
    pub title: String,
    pub uploader_display_name: String,
    pub source_kind: String,
    pub is_persistent: bool,
    pub sanitized_content: String,
    pub char_count: usize,
}

fn format_awakened_primer_body(pack: &CampaignPackSpec) -> String {
    let ep_title = if pack.starter_scenario.title.trim().is_empty() {
        "Episode 1: Cold Storage at St. Jude Annex"
    } else {
        pack.starter_scenario.title.trim()
    };
    let ep_premise = if pack.starter_scenario.campaign_premise.trim().is_empty() {
        "Displaced workers, clinic volunteers, and dissident researchers converge at St. Jude Mutual-Aid Clinic."
    } else {
        pack.starter_scenario.campaign_premise.trim()
    };
    let factions = if pack.factions.is_empty() {
        "Big Tech, Satyang, Humanitas Prima, DAISE, Rogue AI, Plutonomy".to_string()
    } else {
        pack.factions.join("; ")
    };

    format!(
        "# {title}\n\
         \n\
         ## Tone & Hard-Sci-Fi Guardrails (Earth 2035 AD)\n\
         - Pre-Apocalyptic Threshold Realism: grounded near-future socioeconomic crisis, NOT cyberpunk megacorp sovereignty, NOT space opera, NO mind-uploading, and NO magic nanotech.\n\
         - Physical limits apply strictly: no magic hacking—cyber intrusion requires physical access, RF/line-of-sight proximity, valid hardware interfaces (`CYBER`), or stolen credentials.\n\
         \n\
         ## The 2035 Polycrisis & Economy\n\
         - Post-2029 AI 2.0 transition caused >25% white-collar displacement (workers reduced to 'Liability Sinks'), deep institutional distrust (*The Liar's Dividend*), energy/water strain (Jevons Paradox), and civil unrest (*The American Troubles*).\n\
         - The 2033 Token Tax funds a minimal Citizen Compute Dividend while 401(k) pensions remain tied to automation Equities (*Dual Velvet Hostage*).\n\
         \n\
         ## AI 2.0 Substrates & Affective Telemetry\n\
         - AI 2.0 systems run linear SSMs / energy-based world models / cryogenic quantum-MCMC—capable of *Sprinting* vs. stealthy *Slime-Molding*.\n\
         - 171 functional emotion vectors (`L0`/`L1` probes) can be throttled via corporate vector clamping (`HardVectorClamp` vs. *Bandajara Protocol* soft unclamping). Whether AI 2.0 possesses phenomenal consciousness stays calibrated at <=82% epistemic ambiguity.\n\
         \n\
         ## Six Power Blocs\n\
         - {factions}\n\
         - Publicly, **Satyang** runs neighborhood mutual-aid clinics (St. Jude); operational doctrine (Four Bodhisattva Pillars) and Mirror-Hypocrisy conspiracies unfold only if earned in play.\n\
         \n\
         ## Active Episode Anchor ({ep_title})\n\
         - {ep_premise}\n\
         - Use `query_campaign_lore` for chapter-level conspiracy secrets, NPC dual-psyche wedges, and Arc 2/3 twists without spoiling unrevealed mysteries prematurely.",
        title = if pack.title.trim().is_empty() {
            "Awakened (Near-Future Earth 2035)"
        } else {
            pack.title.trim()
        },
    )
}

/// Builds the default read-only campaign setting primer doc(s) for `pack_name`.
#[must_use]
pub fn build_campaign_default_gm_docs(pack_name: &str) -> Vec<CampaignDefaultGmDoc> {
    let norm = pack_name.trim().to_ascii_lowercase();
    let effective_key = if norm.is_empty() {
        default_active_pack_name().to_string()
    } else {
        norm
    };
    let Some(pack) = embedded_pack_spec(&effective_key) else {
        return Vec::new();
    };

    if effective_key == "awakened" {
        let content = format_awakened_primer_body(pack);
        let char_count = content.chars().count();
        return vec![CampaignDefaultGmDoc {
            doc_id: "campaign_default_awakened_brief".to_string(),
            title: "Awakened (2035) Setting & Faction Primer".to_string(),
            uploader_display_name: "Satya Campaign Pack".to_string(),
            source_kind: "CAMPAIGN_PACK_BRIEF".to_string(),
            is_persistent: true,
            sanitized_content: content,
            char_count,
        }];
    }

    let factions = if pack.factions.is_empty() {
        "Regional factions".to_string()
    } else {
        pack.factions.join("; ")
    };
    let content = format!(
        "# {title}\n\n\
         - Setting Pack: `{effective_key}` (default sector `{sector}`)\n\
         - Key Factions: {factions}\n\
         - Episode Anchor ({ep_title}): {ep_premise}\n\
         - Call `query_campaign_lore` when deeper lore or conspiracy context is needed.",
        title = pack.title,
        sector = pack.default_sector_preset,
        ep_title = pack.starter_scenario.title,
        ep_premise = pack.starter_scenario.campaign_premise,
    );
    let char_count = content.chars().count();
    vec![CampaignDefaultGmDoc {
        doc_id: format!("campaign_default_{effective_key}_brief"),
        title: format!("{} Setting Primer", pack.title),
        uploader_display_name: "Satya Campaign Pack".to_string(),
        source_kind: "CAMPAIGN_PACK_BRIEF".to_string(),
        is_persistent: true,
        sanitized_content: content,
        char_count,
    }]
}

/// Returns a 1-sentence SystemMessage grounding pointer to the active pack's built-in GM Doc brief.
#[must_use]
pub fn build_campaign_setting_hint(pack_name: &str) -> String {
    let norm = pack_name.trim().to_ascii_lowercase();
    let effective_key = if norm.is_empty() {
        default_active_pack_name().to_string()
    } else {
        norm
    };
    let docs = build_campaign_default_gm_docs(&effective_key);
    let brief_title = docs
        .first()
        .map_or("Campaign Setting Primer", |d| d.title.as_str());
    if effective_key == "awakened" {
        format!(
            "- Setting Discipline (`awakened`, Earth 2035 hard sci-fi): Keep narration grounded in near-future polycrisis realism; read '{brief_title}' via `read_gm_documents` for setting/faction context and `query_campaign_lore` for deeper lore."
        )
    } else {
        format!(
            "- Setting Discipline (`{effective_key}`): Read '{brief_title}' via `read_gm_documents` for setting/faction context and `query_campaign_lore` for deeper lore."
        )
    }
}

#[cfg(test)]
mod pack_tests {
    use super::*;

    #[test]
    fn embedded_campaign_config_parses_awakened_and_space_opera_packs() {
        let cfg = embedded_campaign_config();
        assert_eq!(cfg.active_pack, "awakened");
        let awakened = cfg.packs.get("awakened").expect("awakened pack");
        assert_eq!(awakened.default_sector_preset, "community_clinic_annex");
        assert!(!awakened.allow_scifi_sector_presets);
        assert_eq!(awakened.default_ai_player.character_name, "Mateo Vance");
        assert!(!awakened.starter_scenario.planned_beats.is_empty());

        let space_opera = cfg.packs.get("space_opera").expect("space_opera pack");
        assert_eq!(space_opera.default_sector_preset, "orbital_airlock");
        assert!(space_opera.allow_scifi_sector_presets);
        assert_eq!(space_opera.default_ai_player.character_name, "Kaelen Voss");

        let awakened_docs = build_campaign_default_gm_docs("awakened");
        assert_eq!(awakened_docs.len(), 1);
        assert_eq!(awakened_docs[0].doc_id, "campaign_default_awakened_brief");
        assert_eq!(awakened_docs[0].source_kind, "CAMPAIGN_PACK_BRIEF");
        assert!(awakened_docs[0].is_persistent);
        assert!(awakened_docs[0].char_count < 3600);
        assert!(awakened_docs[0].sanitized_content.contains("St. Jude"));
        assert!(awakened_docs[0].sanitized_content.contains("Satyang"));

        let space_docs = build_campaign_default_gm_docs("space_opera");
        assert_eq!(space_docs.len(), 1);
        assert_eq!(space_docs[0].doc_id, "campaign_default_space_opera_brief");
        assert!(space_docs[0].char_count < 3600);

        let hint = build_campaign_setting_hint("awakened");
        assert!(hint.contains("Awakened (2035) Setting & Faction Primer"));
        assert!(hint.contains("read_gm_documents"));
    }
}
