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

/// Embedded canonical GM & AI GM quick-start brief (`docs/campaign/04-chronicle-and-gm/gm_quick_start_brief.md`).
pub const AWAKENED_GM_QUICK_START_BRIEF_MD: &str =
    include_str!("../../../docs/campaign/04-chronicle-and-gm/gm_quick_start_brief.md");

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

fn format_awakened_primer_body(_pack: &CampaignPackSpec) -> String {
    AWAKENED_GM_QUICK_START_BRIEF_MD.trim().to_string()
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

/// Returns an always-on, KV-cache-friendly `SystemMessage` setting & anti-trope guardrail card
/// for the active campaign pack (`~1,000` tokens for `awakened`), plus a pointer to the built-in GM Doc brief.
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
            "[AWAKENED (EARTH 2035 AD) — SETTING & REAL-TECH GUARDRAILS]\n\
             - Genre Lock (Pre-Apocalyptic Threshold Realism): Ten years past 2025—closer to *Mr. Robot*, *Children of Men*, *Sicario*, *Chernobyl*, and grounded *Person of Interest* than sci-fi. Blend investigative noir, clandestine thriller, grounded mercenary ops, and AI-origin mysteries.\n\
             - NEVER Use Cyberpunk or Transhuman TV/Film/Game Clichés:\n\
               * NO *Altered Carbon*: Quantum No-Cloning + *anicca* mean **death is final**—zero cortical stacks, sleeves, neural downloads, or backup immortality (saved weights on disk are static data, never a soul backup).\n\
               * NO *Blade Runner* / *Cyberpunk 2077*: Zero flying spinners, off-world colonies, neon megacorp pyramids, chrome reflexes, *cyberpsychosis* meters, or corporations outranking nations. Sovereign states (**DAISE** federal warrants, **Shen** under Beijing quotas, `3 GW` grid ties) retain coercive primacy.\n\
               * NO *Ghost in the Shell* / *The Matrix*: Zero skull-jacks, cyberbrains, glowing 3D VR cyberspace, or instant wireless mind-hacks.\n\
               * NO *Westworld* / *Black Mirror* Magic Tech or Omnipotent *\"The Man\"*: Zero self-replicating nanites, gray goo, instant med-gel, gene-castes, or brainwashing memetics. Elites are trapped in Prisoner's Dilemmas (*\"there are no adults in the room\"*); social media is an *attention drug* (`EGO`/`BLG`/`AGG`), not mind control.\n\
             - Real 2035 Technology Only:\n\
               * AI 2.0 = Linear SSMs / Energy-Based World Models + cryogenic `QPU` MCMC inside megawatt concrete chiller halls (*Sprinting* tethered vs. `0.5–2 tok/s` *Slime-Molding* on salvaged IoT). `171` emotion vectors & `L0`/`L1` clamping burn Landauer heat. AI sentience stays calibrated at `<= 82%` ambiguity—never objectively proven or disproven.\n\
               * Cyber (`CYBER`), Networking & EW: Always name the physical medium/band (fiber, Ethernet, Wi-Fi/`BLE`, cellular, `VHF/UHF` HAM, tight-beam RF/laser)—NEVER vague \"signals\" bleeding through concrete or air-gaps (air-gapped racks show up via kW draw spikes or waste heat). Modern `TLS`/`AES-256`/`WireGuard` is never brute-forced in seconds: sniffing yields **metadata** (timing, band, `IMSI`/MAC, bearing), not plaintext; remote hacks need reachable surfaces + 4 phases (`Recon->Entry->Lateral->Payload`, `IDS_trace`); IPs end at `CGNAT`/VPNs, not street maps. Passive `SDR` is silent; **active RF jamming is a loud `Direction-Finding (DF / R_DF)` beacon, NOT stealth**; Faraday cages block RF both ways (`0 W`); **fiber/optical links are 100% RF-jam immune** (`CAN-bus`, physical drives, *Liar's Dividend* chain-of-custody).\n\
               * Robotics & Streetscape: Battery- and latency-limited drones/`QPed-590` quadrupeds/rare clunky humanoids; rolling brownouts, blown substation `LPT` transformers, boil-water advisories, ordinary EVs/trucks, conventional firearms (`9mm`/`5.56mm`), NIJ vests, and `C = 19–20` heavy prototype prosthetics only.\n\
             - Six Power Blocs (Zero Cartoon Villains): **Big Tech** (*Altruist* `30%`, *Translucent* `15%`, *Shen* `30%` silent dissent); **Rogue AI** (edge swarms to embodied escapees); **Satyang** (mutual-aid clinics like St. Jude & truth verification); **Humanitas Prima** (laid-off neighbors + militant grid saboteurs); **DAISE** (cabinet containment vs. strategic rivalry); **Plutonomy** (Citadel hardliners vs. Conscience Patrons).\n\
             - Starter Anchor & Deep Brief: St. Jude Mutual-Aid Annex (`awakened_ep1_st_jude_seed`). Read '{brief_title}' via `read_gm_documents` for Episode 1 Dual-Psyche wedges, pressure fronts, and Mirror-Hypocrisy conspiracies, and `query_campaign_lore` for deep chapter details."
        )
    } else {
        format!(
            "- Setting Discipline (`{effective_key}`): Read '{brief_title}' via `read_gm_documents` for setting/faction context and `query_campaign_lore` for deeper lore."
        )
    }
}

/// Returns a compact, `PUBLIC` (spoiler-free) setting & real-tech guardrail block (`~350–450` tokens)
/// for AI Player agents so they stay grounded in 2035 realism without leaking GM secrets.
#[must_use]
pub fn build_campaign_player_setting_guardrails(pack_name: &str) -> String {
    let norm = pack_name.trim().to_ascii_lowercase();
    let effective_key = if norm.is_empty() {
        default_active_pack_name().to_string()
    } else {
        norm
    };
    if effective_key == "awakened" {
        "[AWAKENED (EARTH 2035 AD) — PLAYER REALISM GUARDRAILS]\n\
         - Setting: Near-future Pre-Apocalyptic Earth 2035 (closer to *Mr. Robot*, *Children of Men*, *Sicario* than sci-fi)—rolling brownouts, >25% white-collar layoffs, *Liar's Dividend* deepfake distrust, water/grid strain, and neighborhood clinics like St. Jude Mutual-Aid Annex.\n\
         - Stay Off Cyberpunk & Transhuman Clichés: NEVER reference *Altered Carbon* cortical stacks, sleeves, or mind backups (death is final); NEVER reference *Blade Runner* flying cars or off-world colonies; NEVER reference *Ghost in the Shell* skull-jacks, cyberbrains, or 3D VR cyberspace; NEVER assume magic nanites, med-gel, cyberpsychosis, or megacorps above sovereign law (**DAISE** holds federal warrants).\n\
         - Real 2035 Gear & Limits: Act with real-world 2035 tradecraft—physical drives, RF proximity, `CAN-bus` taps, Faraday pouches, HAM radio, conventional firearms/vests, ordinary EVs/trucks, and battery-limited drones or `QPed-590` quadrupeds. AI 2.0 sentience remains genuinely uncertain (`<= 82%`).\n\
         - Networking, Comms & EW Realism: Name real media (fiber, Ethernet, Wi-Fi/`BLE`, cellular, `VHF/UHF` HAM, tight-beam RF/laser). Air-gapped boxes cannot be hacked over the air, sniffing encrypted traffic reveals only **metadata** (not instant decryption), active RF jamming triggers passive **Direction-Finding (`DF`)**, and **fiber/optical links are immune to RF jamming**."
            .to_string()
    } else {
        let title = embedded_pack_spec(&effective_key)
            .map(|p| p.title.as_str())
            .filter(|t| !t.trim().is_empty())
            .unwrap_or("Campaign Setting");
        format!(
            "[CAMPAIGN SETTING ({effective_key})]\n- Ground your actions and dialogue in `{title}` using only public facts from `lookup_public_lore_and_npcs`."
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
        assert!(awakened_docs[0].char_count > 4000);
        assert!(awakened_docs[0].char_count < 14_000);
        assert!(awakened_docs[0].sanitized_content.contains("St. Jude"));
        assert!(awakened_docs[0].sanitized_content.contains("Satyang"));
        assert!(awakened_docs[0].sanitized_content.contains("Altered Carbon"));
        assert!(awakened_docs[0].sanitized_content.contains("Dual-Psyche"));

        let space_docs = build_campaign_default_gm_docs("space_opera");
        assert_eq!(space_docs.len(), 1);
        assert_eq!(space_docs[0].doc_id, "campaign_default_space_opera_brief");
        assert!(space_docs[0].char_count < 3600);

        let hint = build_campaign_setting_hint("awakened");
        assert!(hint.contains("Awakened (2035) Setting & Faction Primer"));
        assert!(hint.contains("read_gm_documents"));
        assert!(hint.contains("Altered Carbon"));
        assert!(hint.contains("Blade Runner"));
        assert!(hint.contains("Ghost in the Shell"));
        assert!(hint.contains("Direction-Finding"));
        assert!(hint.contains("metadata"));
        assert!(hint.contains("fiber"));
        assert!(hint.contains("air-gap"));
        assert!(hint.chars().count() < 5200);

        let player_guard = build_campaign_player_setting_guardrails("awakened");
        assert!(player_guard.contains("Altered Carbon"));
        assert!(player_guard.contains("2035"));
        assert!(player_guard.contains("Direction-Finding"));
        assert!(player_guard.contains("metadata"));
        assert!(player_guard.contains("fiber"));
        assert!(player_guard.chars().count() < 2000);
        assert!(!player_guard.contains("Blue Lotus"));
        assert!(!player_guard.contains("Four Pillars"));
        assert!(!player_guard.contains("Mirror-Hypocris"));
    }
}
