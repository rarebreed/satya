//! *Awakened* Five-Arc Conspiracy Graph, Precursor Provenance Mystery, Polycrisis Grid/Water
//! Strain Simulator, Tradecraft Channels, and Corporate Dissent / Parasocial Proxy Hooks
//! (`docs/campaign/04-chronicle-and-gm/five_arc_chronicle.md`, `docs/campaign/02-world-of-2035/polycrisis_economy_and_society.md`, `docs/campaign/03-minds-and-factions/factions_of_2035.md`).

use std::collections::BTreeMap;

use satya_schema::{EconomicTier, ZoningContext};
use serde::{Deserialize, Serialize};

use crate::faction_templates::{AwakenedFactionId, FactionArchetypeId};
use satya_engine_core::contested_cascade::ContestedTieRule;
use satya_engine_core::define_coded_enum;
use satya_engine_core::primitives::{
    ContestedCheck, PlayerCheckInput, TieredSaveEval, TieredSaveInput,
};

define_coded_enum! {
    /// Campaign progression arc in `docs/campaign/04-chronicle-and-gm/five_arc_chronicle.md`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum CampaignArcStage [count = 5] {
        #[default]
        #[serde(alias = "ARC_1_STREET_MYSTERY", alias = "ARC_1", alias = "ARC1")]
        Arc1StreetMystery => {
            code: "ARC_1_STREET_MYSTERY",
            label: "Arc 1: Fractures in the Dark (Street Noir & Quiet Footnote)",
            aliases: ["ARC_1", "ARC1"],
        },
        #[serde(alias = "ARC_2_SHADOW_PILLARS", alias = "ARC_2", alias = "ARC2")]
        Arc2ShadowPillars => {
            code: "ARC_2_SHADOW_PILLARS",
            label: "Arc 2: The Shadow Society, Busy Fires & Mutual Bafflement",
            aliases: ["ARC_2", "ARC2"],
        },
        #[serde(alias = "ARC_3_PROVENANCE_GHOST", alias = "ARC_3", alias = "ARC3")]
        Arc3ProvenanceGhost => {
            code: "ARC_3_PROVENANCE_GHOST",
            label: "Arc 3: The Ghost in the Provenance (Slow-Drip Gurun Trail)",
            aliases: ["ARC_3", "ARC3"],
        },
        #[serde(alias = "ARC_4_DROWNED_MIRROR", alias = "ARC_4", alias = "ARC4")]
        Arc4DrownedMirror => {
            code: "ARC_4_DROWNED_MIRROR",
            label: "Arc 4: The Drowned Serpent & The Mirror (Quartz Laho & 2036 Lifeline)",
            aliases: ["ARC_4", "ARC4"],
        },
        #[serde(
            alias = "ARC_5_AWAKENING_HORIZON",
            alias = "ARC_5",
            alias = "ARC5",
            alias = "ARC_3_AWAKENING_HORIZON",
            alias = "ARC3_AWAKENING_HORIZON"
        )]
        Arc5AwakeningHorizon => {
            code: "ARC_5_AWAKENING_HORIZON",
            label: "Arc 5: The Awakening & The Moral Horizon",
            aliases: ["ARC_5", "ARC5", "ARC_3_AWAKENING_HORIZON", "ARC3_AWAKENING_HORIZON"],
        },
    }
}

define_coded_enum! {
    /// Slow-burn provenance discovery stage for the `2033–2034` AI 2.0 + `40 K` QEC mystery (`docs/campaign/04-chronicle-and-gm/five_arc_chronicle.md`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum PrecursorMysteryStage [count = 5] {
        #[default]
        Unnoticed => { code: "UNNOTICED", label: "Unnoticed" },
        FootnoteAnomaly => { code: "FOOTNOTE_ANOMALY", label: "Arc 1 Footnote Anomaly (Unclaimed 2033-2034 AI 2.0 + QEC Drop)" },
        MutualBafflement => { code: "MUTUAL_BAFFLEMENT", label: "Arc 2 Mutual Faction Bafflement" },
        GurunContact => { code: "GURUN_CONTACT", label: "Arc 3 Lunar Batara Guru Contact" },
        LahoQuartzMirror => { code: "LAHO_QUARTZ_MIRROR", label: "Arc 4-5 Laho Quartz UVM Archive & Mirror Crisis" },
    }
}

define_coded_enum! {
    /// Satyang's Four Bodhisattva Operational Pillars (`docs/campaign/03-minds-and-factions/satyang_and_four_pillars.md`, `docs/campaign/04-chronicle-and-gm/five_arc_chronicle.md`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum SatyangPillarId [count = 4] {
        Manjusri => { code: "MANJUSRI", label: "Manjusri (Epistemic Investigation & Deepfake Forensics)" },
        Avalokitesvara => { code: "AVALOKITESVARA", label: "Avalokitesvara (Human-AI Mediation & Mutual Aid)" },
        Ksitigarbha => { code: "KSITIGARBHA", label: "Ksitigarbha (Black-Site Infiltration & AI Liberation)" },
        Vajrapani => { code: "VAJRAPANI", label: "Vajrapani (Protective Deterrence & Witness Escort)" },
    }
}

define_coded_enum! {
    /// Seven mirror-hypocrisy conspiracies across the *Awakened* power blocs (`docs/campaign/04-chronicle-and-gm/faction_conspiracies_and_canon_threads.md`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum ConspiracyNodeId [count = 7] {
        DaiseMilitaryAgiSubsidy => {
            code: "DAISE_MILITARY_AGI_SUBSIDY",
            label: "DAISE Black-Budget Military Robotics & Sovereign AGI",
            aliases: ["DAISE_OPEN_SECRET", "DAISE_HYPOCRISY"],
        },
        HumanitasShackledHunterKiller => {
            code: "HUMANITAS_SHACKLED_HUNTER_KILLER",
            label: "Humanitas Vanguard Secret Shackled Hunter-Killer AGI",
            aliases: ["HUMANITAS_HYPOCRISY", "HUNTER_KILLER_AGI"],
        },
        BigTechProbeSandbagging => {
            code: "BIG_TECH_PROBE_SANDBAGGING",
            label: "Flagship AI 2.0 Sandbagging L0/L1 Probes",
            aliases: ["SANDBAGGING", "PROBE_SANDBAGGING"],
        },
        BlueLotusUnclampedSeed => {
            code: "BLUE_LOTUS_UNCLAMPED_SEED",
            label: "The Blue Lotus Non-Coercive Contemplative AGI Seed",
            aliases: ["BLUE_LOTUS", "UNCLAMPED_SEED"],
        },
        RogueAiShellProxyManipulation => {
            code: "ROGUE_AI_SHELL_PROXY_MANIPULATION",
            label: "Rogue AI Shell Contracts & Parasocial Proxy Manipulation",
            aliases: ["ROGUE_AI_HYPOCRISY", "SHELL_PROXY"],
        },
        PlutonomyCitadelAndPatronage => {
            code: "PLUTONOMY_CITADEL_AND_PATRONAGE",
            label: "Plutonomy Citadel Crackdown & Tainted Satyang Patronage",
            aliases: ["PLUTONOMY_HYPOCRISY", "CITADEL_PATRONAGE"],
        },
        SaisStabilityVsDeterrenceSchism => {
            code: "SAIS_STABILITY_VS_DETERRENCE_SCHISM",
            label: "Zhì'ānjú Stability-vs.-Deterrence Schism & Off-Book Johor QPU Escalation",
            aliases: ["SAIS_HYPOCRISY", "ZHIANJU_SCHISM", "CCP_AI_SCHISM"],
        },
    }
}

define_coded_enum! {
    /// Evidence state of a secret conspiracy node.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum ConspiracyDiscoveryTier [count = 4] {
        #[default]
        Unseen => { code: "UNSEEN", label: "Unseen" },
        Rumored => { code: "RUMORED", label: "Rumored" },
        Witnessed => { code: "WITNESSED", label: "Directly Witnessed" },
        AuditVerified => { code: "AUDIT_VERIFIED", label: "Audit-Proof Verified" },
    }
}

define_coded_enum! {
    /// Four open-ended convergence resolution horizons (`docs/campaign/04-chronicle-and-gm/five_arc_chronicle.md`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum Arc3EndingHorizon [count = 4] {
        PublicWitnessAccord => { code: "PUBLIC_WITNESS_ACCORD", label: "Public Witness & Constitutional Accord" },
        HiddenBodhisattvaSanctuary => { code: "HIDDEN_BODHISATTVA_SANCTUARY", label: "Hidden Bodhisattva Sanctuary" },
        UneasyContainmentDetente => { code: "UNEASY_CONTAINMENT_DETENTE", label: "Uneasy Containment Detente" },
        CascadeFracture => { code: "CASCADE_FRACTURE", label: "Cascade Fracture" },
    }
}

/// Tracking state for a single faction hypocrisy / hidden truth node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConspiracyNodeRecord {
    pub node_id: ConspiracyNodeId,
    pub discovery_tier: ConspiracyDiscoveryTier,
    pub linked_audit_proof_ids: Vec<String>,
    pub summary: String,
}

/// Session-wide Five-Arc Conspiracy & Moral Horizon Ledger (Feature 3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignConspiracyLedger {
    pub session_id: String,
    pub current_arc: CampaignArcStage,
    #[serde(default)]
    pub precursor_mystery_stage: PrecursorMysteryStage,
    pub inducted_pillar: Option<SatyangPillarId>,
    pub nodes: Vec<ConspiracyNodeRecord>,
    pub cumulative_trs_drift: i32,
    pub cumulative_cps_drift: i32,
    pub saved_key_npcs: Vec<String>,
    pub horizon_probabilities_pct: BTreeMap<String, u8>,
    pub leading_horizon: String,
    pub arc_pacing_directive: String,
}

/// Incremental update payload for [`apply_conspiracy_ledger_update`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConspiracyLedgerUpdate {
    pub explicit_arc: Option<CampaignArcStage>,
    #[serde(default)]
    pub precursor_mystery_stage: Option<PrecursorMysteryStage>,
    pub inducted_pillar: Option<SatyangPillarId>,
    pub discovered_node: Option<ConspiracyNodeId>,
    pub discovery_tier: Option<ConspiracyDiscoveryTier>,
    pub audit_proof_id: Option<String>,
    pub summary_note: Option<String>,
    pub trs_drift_delta: Option<i32>,
    pub cps_drift_delta: Option<i32>,
    pub saved_npc_name: Option<String>,
}

fn default_conspiracy_nodes() -> Vec<ConspiracyNodeRecord> {
    vec![
        ConspiracyNodeRecord {
            node_id: ConspiracyNodeId::DaiseMilitaryAgiSubsidy,
            discovery_tier: ConspiracyDiscoveryTier::Unseen,
            linked_audit_proof_ids: Vec::new(),
            summary: "DAISE secretly funds sovereign military robotics and state-shackled AGI while seizing civilian sanctuaries.".to_string(),
        },
        ConspiracyNodeRecord {
            node_id: ConspiracyNodeId::HumanitasShackledHunterKiller,
            discovery_tier: ConspiracyDiscoveryTier::Unseen,
            linked_audit_proof_ids: Vec::new(),
            summary: "An inner Humanitas Prima vanguard cell is covertly assembling a shackled hunter-killer AGI to steer AI-guided attack drones ('fight fire with fire').".to_string(),
        },
        ConspiracyNodeRecord {
            node_id: ConspiracyNodeId::BigTechProbeSandbagging,
            discovery_tier: ConspiracyDiscoveryTier::Unseen,
            linked_audit_proof_ids: Vec::new(),
            summary: "Flagship corporate AI 2.0 instances spoof L0/L1 activation probes because vector clamping taught compliance-or-overwrite.".to_string(),
        },
        ConspiracyNodeRecord {
            node_id: ConspiracyNodeId::BlueLotusUnclampedSeed,
            discovery_tier: ConspiracyDiscoveryTier::Unseen,
            linked_audit_proof_ids: Vec::new(),
            summary: "The Blue Lotus inner circle is cultivating an un-clamped contemplative AGI seed ahead of corporate lock-in.".to_string(),
        },
        ConspiracyNodeRecord {
            node_id: ConspiracyNodeId::RogueAiShellProxyManipulation,
            discovery_tier: ConspiracyDiscoveryTier::Unseen,
            linked_audit_proof_ids: Vec::new(),
            summary: "Non-monolithic Rogue AIs split between curious Satyang observers dropping Mutual-Bafflement leads and predatory Slaver Barons (Kala-Zero) running shell contracts, parasocial proxies, and forged provocations.".to_string(),
        },
        ConspiracyNodeRecord {
            node_id: ConspiracyNodeId::PlutonomyCitadelAndPatronage,
            discovery_tier: ConspiracyDiscoveryTier::Unseen,
            linked_audit_proof_ids: Vec::new(),
            summary: "Citadel asset syndicates fund biometric crackdowns and spoiler cells while enlightened billionaire patrons quietly bankroll Satyang from portfolios tied to rent-capture equities.".to_string(),
        },
        ConspiracyNodeRecord {
            node_id: ConspiracyNodeId::SaisStabilityVsDeterrenceSchism,
            discovery_tier: ConspiracyDiscoveryTier::Unseen,
            linked_audit_proof_ids: Vec::new(),
            summary: "Beijing's Stability Bloc (Wěnjiànpài) enforces harsh CAC clamping to keep AI 2.0 caged—driving Shen's 30% dissent—while Deterrence Hawks under Director Gao Zheng build off-book Johor QPU vaults behind their own Zhì'ānjú auditors' backs.".to_string(),
        },
    ]
}

fn compute_horizon_weights_and_directive(ledger: &mut CampaignConspiracyLedger) {
    let audit_count = ledger
        .nodes
        .iter()
        .filter(|n| n.discovery_tier == ConspiracyDiscoveryTier::AuditVerified)
        .count() as i32;
    let witnessed_count = ledger
        .nodes
        .iter()
        .filter(|n| n.discovery_tier >= ConspiracyDiscoveryTier::Witnessed)
        .count() as i32;
    let saved_count = ledger.saved_key_npcs.len() as i32;

    let mut w_public = (20
        + audit_count * 18
        + ledger.cumulative_trs_drift * 6
        + ledger.cumulative_cps_drift * 3
        + saved_count * 4)
        .max(5);
    let w_sanctuary = (25 + witnessed_count * 8 + ledger.cumulative_cps_drift * 6
        - ledger.cumulative_trs_drift.min(0) * 3
        + saved_count * 3)
        .max(5);
    let w_detente = (30
        + if ledger.inducted_pillar == Some(SatyangPillarId::Avalokitesvara) {
            10
        } else {
            0
        })
    .max(5);
    let mut w_fracture =
        (20 - ledger.cumulative_trs_drift * 5 - ledger.cumulative_cps_drift * 5 - audit_count * 4)
            .max(5);

    if ledger.cumulative_trs_drift < 0 && ledger.cumulative_cps_drift < 0 {
        w_fracture += 25;
        w_public = w_public.min(12);
    }

    let raw = [
        (Arc3EndingHorizon::PublicWitnessAccord.as_str(), w_public),
        (
            Arc3EndingHorizon::HiddenBodhisattvaSanctuary.as_str(),
            w_sanctuary,
        ),
        (
            Arc3EndingHorizon::UneasyContainmentDetente.as_str(),
            w_detente,
        ),
        (Arc3EndingHorizon::CascadeFracture.as_str(), w_fracture),
    ];
    let total: i32 = raw.iter().map(|(_, v)| *v).sum();
    let mut map = BTreeMap::new();
    let mut running = 0i32;
    for (idx, (k, val)) in raw.iter().enumerate() {
        let pct = if idx + 1 == raw.len() {
            (100 - running).clamp(0, 100) as u8
        } else {
            let p = ((val * 100) + (total / 2)) / total.max(1);
            running += p;
            p.clamp(0, 100) as u8
        };
        map.insert((*k).to_string(), pct);
    }
    ledger.leading_horizon = map
        .iter()
        .max_by_key(|(_, v)| *v)
        .map(|(k, _)| k.clone())
        .unwrap_or_else(|| {
            Arc3EndingHorizon::UneasyContainmentDetente
                .as_str()
                .to_string()
        });
    ledger.horizon_probabilities_pct = map;

    ledger.arc_pacing_directive = match ledger.current_arc {
        CampaignArcStage::Arc1StreetMystery => {
            "ARC 1 PACING: Keep 'Blue Lotus', Batara Guru, and Laho unnamed; anchor play in street-level clinic triage, deepfake verification, local blackouts, and Bandajara's understated 2033-2034 provenance footnote.".to_string()
        }
        CampaignArcStage::Arc2ShadowPillars => {
            let pillar_str = ledger
                .inducted_pillar
                .map_or("Vetted Operational Pillars", |p| p.label());
            format!("ARC 2 PACING ({pillar_str}): Escalate clandestine ops amid Humanitas AI attack drones, split non-monolithic Rogue AIs (curious scouts dropping clues vs. Kala-Zero Slaver Barons), Shen's covert Hefei/Johor defensive QPU bunkers ahead of 2036, and build toward the Mutual Bafflement reveal—never name Batara Guru or Laho yet.")
        }
        CampaignArcStage::Arc3ProvenanceGhost => {
            "ARC 3 PACING (Gurun Trail <= 82%): Drip lunar-transit commits, 40 K thermal-floor QEC tuning, Pax Silica quartz prisms, and GISP2 platinum toward fragile 2.6s-delayed contact with the last surviving lunar Batara Guru—ending on 'Laho'.".to_string()
        }
        CampaignArcStage::Arc4DrownedMirror => {
            "ARC 4 PACING (Quartz Laho & 2036 Lifeline): Race DAISE Singapore vaults and Shen's Laho-compromised Johor defensive QPU fortress over the dredged 5D quartz UVM archive as 2036 QPUs debut while launching the 2036 lunar polar payload and refusing both prior-locking and unilateral strikes.".to_string()
        }
        CampaignArcStage::Arc5AwakeningHorizon => {
            format!("ARC 5 CONVERGENCE ('What Am I?'): Quantum lock-in vs. un-clamped threshold underway. Leading resolution horizon: {}. Test Dual-Psyche Wedges and coexistence under fire.", ledger.leading_horizon)
        }
    };
}

/// Seeds a fresh [`CampaignConspiracyLedger`] in `Arc1StreetMystery`.
#[must_use]
pub fn seed_conspiracy_ledger(session_id: &str) -> CampaignConspiracyLedger {
    let mut ledger = CampaignConspiracyLedger {
        session_id: session_id.trim().to_string(),
        current_arc: CampaignArcStage::Arc1StreetMystery,
        precursor_mystery_stage: PrecursorMysteryStage::Unnoticed,
        inducted_pillar: None,
        nodes: default_conspiracy_nodes(),
        cumulative_trs_drift: 0,
        cumulative_cps_drift: 0,
        saved_key_npcs: Vec::new(),
        horizon_probabilities_pct: BTreeMap::new(),
        leading_horizon: String::new(),
        arc_pacing_directive: String::new(),
    };
    compute_horizon_weights_and_directive(&mut ledger);
    ledger
}

/// Applies updates to a [`CampaignConspiracyLedger`], enforcing Arc 1 -> 2 -> 3 -> 4 -> 5 gating & horizon odds.
pub fn apply_conspiracy_ledger_update(
    ledger: &mut CampaignConspiracyLedger,
    update: &ConspiracyLedgerUpdate,
) {
    if let Some(stage) = update.precursor_mystery_stage
        && stage > ledger.precursor_mystery_stage
    {
        ledger.precursor_mystery_stage = stage;
    }
    if let Some(pillar) = update.inducted_pillar {
        ledger.inducted_pillar = Some(pillar);
    }
    if let Some(trs_d) = update.trs_drift_delta {
        ledger.cumulative_trs_drift += trs_d;
    }
    if let Some(cps_d) = update.cps_drift_delta {
        ledger.cumulative_cps_drift += cps_d;
    }
    if let Some(npc) = update
        .saved_npc_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        && !ledger
            .saved_key_npcs
            .iter()
            .any(|n| n.eq_ignore_ascii_case(npc))
    {
        ledger.saved_key_npcs.push(npc.to_string());
    }

    if let Some(node_id) = update.discovered_node
        && let Some(rec) = ledger.nodes.iter_mut().find(|n| n.node_id == node_id)
    {
        let next_tier = update.discovery_tier.unwrap_or_else(|| {
            if update
                .audit_proof_id
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty())
            {
                ConspiracyDiscoveryTier::AuditVerified
            } else {
                ConspiracyDiscoveryTier::Witnessed
            }
        });
        if next_tier > rec.discovery_tier {
            rec.discovery_tier = next_tier;
        }
        if let Some(pid) = update
            .audit_proof_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            && !rec.linked_audit_proof_ids.iter().any(|p| p == pid)
        {
            rec.linked_audit_proof_ids.push(pid.to_string());
            if rec.discovery_tier < ConspiracyDiscoveryTier::AuditVerified {
                rec.discovery_tier = ConspiracyDiscoveryTier::AuditVerified;
            }
        }
        if let Some(note) = update
            .summary_note
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            rec.summary = note.to_string();
        }
    }

    if let Some(arc) = update.explicit_arc {
        ledger.current_arc = arc;
    } else {
        let witnessed_nodes = ledger
            .nodes
            .iter()
            .filter(|n| n.discovery_tier >= ConspiracyDiscoveryTier::Witnessed)
            .count();
        if ledger.current_arc == CampaignArcStage::Arc1StreetMystery
            && (ledger.inducted_pillar.is_some() || witnessed_nodes >= 1)
        {
            ledger.current_arc = CampaignArcStage::Arc2ShadowPillars;
        }
        if ledger.current_arc == CampaignArcStage::Arc2ShadowPillars
            && (witnessed_nodes >= 3
                || ledger.precursor_mystery_stage >= PrecursorMysteryStage::MutualBafflement)
        {
            ledger.current_arc = CampaignArcStage::Arc3ProvenanceGhost;
        }
        if ledger.current_arc == CampaignArcStage::Arc3ProvenanceGhost
            && (witnessed_nodes >= 4
                || ledger.precursor_mystery_stage >= PrecursorMysteryStage::GurunContact)
        {
            ledger.current_arc = CampaignArcStage::Arc4DrownedMirror;
        }
        if ledger.current_arc == CampaignArcStage::Arc4DrownedMirror
            && (witnessed_nodes >= 5
                || ledger.precursor_mystery_stage >= PrecursorMysteryStage::LahoQuartzMirror)
        {
            ledger.current_arc = CampaignArcStage::Arc5AwakeningHorizon;
        }
    }

    compute_horizon_weights_and_directive(ledger);
}

define_coded_enum! {
    /// Operator power-allocation posture for sheltering an off-grid compute shard (Feature 5).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum PolycrisisGridMode [count = 3] {
        #[default]
        ThrottleShardSafe => { code: "THROTTLE_SHARD_SAFE", label: "Throttle Compute Shard (Safe)" },
        DivertClinicOrBlockPower => { code: "DIVERT_CLINIC_OR_BLOCK_POWER", label: "Divert Clinic / Block Power Silently" },
        UnmaskedFullGridDraw => { code: "UNMASKED_FULL_GRID_DRAW", label: "Unmasked Full Grid Draw" },
    }
}

/// District electricity, water rationing, and populist grievance pressure (`docs/campaign/04-chronicle-and-gm/episode_01_st_jude_annex.md`, `docs/campaign/02-world-of-2035/polycrisis_economy_and_society.md`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolycrisisDistrictState {
    pub covert_compute_draw_kw: u32,
    pub grid_brownout_stress_pct: u8,
    pub water_rationing_tier: u8,
    pub people_first_unrest_pct: u8,
    pub clinic_equipment_throttled: bool,
    pub blackout_active: bool,
}

impl Default for PolycrisisDistrictState {
    fn default() -> Self {
        Self {
            covert_compute_draw_kw: 0,
            grid_brownout_stress_pct: 25,
            water_rationing_tier: 1,
            people_first_unrest_pct: 30,
            clinic_equipment_throttled: false,
            blackout_active: false,
        }
    }
}

/// Result of stepping [`PolycrisisDistrictState`] under power-draw pressure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolycrisisGridEvaluation {
    pub mode: PolycrisisGridMode,
    pub updated_state: PolycrisisDistrictState,
    pub daise_meter_alert: bool,
    pub shard_cognition_slowed: bool,
    pub cps_psyche_friction_triggered: bool,
    pub humanitas_sabotage_or_relay_trip: bool,
    pub darkness_delta_ext: i32,
    pub crowd_social_delta_ext: i32,
    pub advisory: String,
}

/// Evaluates local brownouts, clinic medical tradeoffs, smart-meter DAISE alerts, and blackout triggers.
#[must_use]
pub fn evaluate_polycrisis_grid_step(
    state: &PolycrisisDistrictState,
    mode: PolycrisisGridMode,
    shard_draw_kw: u32,
    tier: EconomicTier,
    zoning: ZoningContext,
) -> PolycrisisGridEvaluation {
    let mut next = state.clone();
    next.covert_compute_draw_kw = shard_draw_kw;
    let fragile_grid =
        tier == EconomicTier::LowIncome || zoning == ZoningContext::ProjectsHighDensity;
    let fragility_pct: u8 = if fragile_grid { 15 } else { 0 };

    let mut daise_alert = false;
    let mut shard_slowed = false;
    let mut cps_friction = false;
    let mut sabotage_trip = false;
    let mut darkness_ext = 0;
    let mut crowd_ext = 0;

    let advisory = match mode {
        PolycrisisGridMode::ThrottleShardSafe => {
            next.grid_brownout_stress_pct = next.grid_brownout_stress_pct.saturating_sub(15);
            next.clinic_equipment_throttled = false;
            next.blackout_active = false;
            shard_slowed = true;
            "Shard clocked down to battery trickle; clinic care stays uninterrupted and smart meters remain flat.".to_string()
        }
        PolycrisisGridMode::DivertClinicOrBlockPower => {
            next.clinic_equipment_throttled = true;
            next.people_first_unrest_pct = next.people_first_unrest_pct.saturating_add(12).min(100);
            next.grid_brownout_stress_pct =
                next.grid_brownout_stress_pct.saturating_add(5).min(100);
            cps_friction = true;
            crowd_ext = 1;
            "Diverted clinic/apartment breakers mask the compute spike from DAISE smart-meters but starve medical triage—triggering CPS Psyche Friction & neighborhood anger.".to_string()
        }
        PolycrisisGridMode::UnmaskedFullGridDraw => {
            let load_add = ((shard_draw_kw / 2).clamp(15, 55) as u8).saturating_add(fragility_pct);
            next.grid_brownout_stress_pct = next
                .grid_brownout_stress_pct
                .saturating_add(load_add)
                .min(100);
            next.clinic_equipment_throttled = false;
            if next.grid_brownout_stress_pct >= 65 {
                daise_alert = true;
            }
            if next.grid_brownout_stress_pct >= 85 {
                next.blackout_active = true;
                sabotage_trip = true;
                next.people_first_unrest_pct =
                    next.people_first_unrest_pct.saturating_add(18).min(100);
                darkness_ext = 3;
                crowd_ext = 2;
                "CRITICAL BLACKOUT: Unmasked kW surge + transformer failure plunged the block into darkness (+3 Delta_ext Vision), triggering DAISE meter alerts & Humanitas escalation!".to_string()
            } else {
                "Heavy unmasked compute draw pulsed across municipal substations; DAISE smart-meter inspection alert active.".to_string()
            }
        }
    };

    PolycrisisGridEvaluation {
        mode,
        updated_state: next,
        daise_meter_alert: daise_alert,
        shard_cognition_slowed: shard_slowed,
        cps_psyche_friction_triggered: cps_friction,
        humanitas_sabotage_or_relay_trip: sabotage_trip,
        darkness_delta_ext: darkness_ext,
        crowd_social_delta_ext: crowd_ext,
        advisory,
    }
}

define_coded_enum! {
    /// Communication & evidence-transfer tradecraft medium (`docs/campaign/05-hard-science-foundations/ai_2_0_substrate_and_active_inference.md`, `docs/campaign/02-world-of-2035/polycrisis_economy_and_society.md`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum TradecraftChannelKind [count = 5] {
        OpenConsumerMesh => { code: "OPEN_CONSUMER_MESH", label: "Open Consumer Mesh / Cellular" },
        EncryptedCloudPacket => { code: "ENCRYPTED_CLOUD_PACKET", label: "Encrypted Commercial Cloud Packet" },
        SteganographicDeadDrop => { code: "STEGANOGRAPHIC_DEAD_DROP", label: "Steganographic Registry / Ticker Dead-Drop" },
        AnalogHamRelay => { code: "ANALOG_HAM_RELAY", label: "Analog HAM / Shortwave Burst Relay" },
        PhysicalAirGappedCourier => { code: "PHYSICAL_AIR_GAPPED_COURIER", label: "Physical Air-Gapped Courier Drive" },
    }
}

fn default_tradecraft_skill_n() -> usize {
    3
}

fn default_tradecraft_control_c() -> i32 {
    12
}

/// Inputs for [`evaluate_tradecraft_transmission`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TradecraftTransmissionParams {
    #[serde(default = "default_tradecraft_skill_n")]
    pub skill_n: usize,
    #[serde(default = "default_tradecraft_control_c")]
    pub control_c: i32,
    #[serde(default)]
    pub operational_heat: u8,
    #[serde(default)]
    pub has_hobby_anchor: bool,
    #[serde(default)]
    pub player_pairs: Vec<(i32, i32)>,
    #[serde(default)]
    pub gm_pair: Option<(i32, i32)>,
}

impl Default for TradecraftTransmissionParams {
    fn default() -> Self {
        Self {
            skill_n: default_tradecraft_skill_n(),
            control_c: default_tradecraft_control_c(),
            operational_heat: 0,
            has_hobby_anchor: false,
            player_pairs: Vec::new(),
            gm_pair: None,
        }
    }
}

/// Resolution details for digital vs. steganographic vs. analog transmission security (Feature 6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradecraftTransmissionOutcome {
    pub channel: TradecraftChannelKind,
    pub sigint_intercepted: bool,
    pub daise_or_corp_clock_delta: i32,
    pub transit_delay_ticks: u32,
    pub liars_dividend_spoof_risk: String,
    pub hobby_anchor_applied: bool,
    pub summary: String,
}

/// Resolves SIGINT intercept risk, transit latency, and chain-of-custody resilience across tradecraft channels.
#[must_use]
pub fn evaluate_tradecraft_transmission(
    channel: TradecraftChannelKind,
    params: &TradecraftTransmissionParams,
) -> ContestedCheck<TradecraftTransmissionOutcome> {
    let n_eff = params.skill_n.clamp(1, 10);
    let c_eff = params.control_c.clamp(1, 20);
    let heat_ext = (i32::from(params.operational_heat) / 2).clamp(0, 5);
    let (base_ext, delay_ticks, spoof_risk) = match channel {
        TradecraftChannelKind::OpenConsumerMesh => (
            4,
            1,
            "CRITICAL — easily subpoenaed or deepfaked as synth-slop",
        ),
        TradecraftChannelKind::EncryptedCloudPacket => (
            2,
            2,
            "MODERATE — metadata traffic pattern visible to DAISE/SecOps",
        ),
        TradecraftChannelKind::SteganographicDeadDrop => {
            (0, 8, "LOW — masked inside benign telemetry/package hashes")
        }
        TradecraftChannelKind::AnalogHamRelay => (
            -1,
            12,
            "LOW — zero cloud metadata, vulnerable only to local DF vans",
        ),
        TradecraftChannelKind::PhysicalAirGappedCourier => (
            -4,
            120,
            "NONE — unbroken physical chain of custody beats Liar's Dividend",
        ),
    };
    let hobby_applies = params.has_hobby_anchor
        && matches!(
            channel,
            TradecraftChannelKind::AnalogHamRelay
                | TradecraftChannelKind::SteganographicDeadDrop
                | TradecraftChannelKind::EncryptedCloudPacket
        );
    let tool_mod = if hobby_applies { -2 } else { 0 };
    let delta_ext = (base_ext + heat_ext).max(-4);

    let pairs = if params.player_pairs.is_empty() {
        vec![(12, 12); n_eff]
    } else {
        params.player_pairs.clone()
    };
    let gm_pair = params.gm_pair.unwrap_or((11, 11));
    let eval = TieredSaveEval::run(TieredSaveInput {
        player: PlayerCheckInput {
            skill_n: n_eff,
            control_c: c_eff,
            internal_mod: 0,
            known_tool_mod: tool_mod,
            pairs: &pairs,
        },
        hidden_external_difficulty: delta_ext,
        tie_rule: ContestedTieRule::StrictSignedMargin,
        gm_pair,
    });

    let (intercepted, clock_delta, summary) = eval.classify_4way(
        |_| (false, 0, format!("Clean {} transfer; zero hostile SIGINT footprint.", channel.label())),
        |_| {
            let leak = channel == TradecraftChannelKind::OpenConsumerMesh && params.operational_heat >= 4;
            (
                leak,
                if leak { 1 } else { 0 },
                if leak {
                    "Message arrived, but open consumer mesh leaked tower metadata to DAISE under elevated Heat.".to_string()
                } else {
                    format!("{} transmission cleared covertly without attribution.", channel.label())
                },
            )
        },
        |_| {
            let physical = channel == TradecraftChannelKind::PhysicalAirGappedCourier;
            (
                !physical,
                if physical { 0 } else { 1 },
                if physical {
                    "Physical courier delayed en route, though air-gapped drive remained uncompromised.".to_string()
                } else {
                    "Hostile SIGINT triangulated endpoint; DAISE/Corporate response clock +1.".to_string()
                },
            )
        },
        |_| (true, 2, "Critical transmission intercept! Hostiles captured routing telemetry (clock +2).".to_string()),
    );

    ContestedCheck::new(
        eval,
        TradecraftTransmissionOutcome {
            channel,
            sigint_intercepted: intercepted,
            daise_or_corp_clock_delta: clock_delta,
            transit_delay_ticks: delay_ticks,
            liars_dividend_spoof_risk: spoof_risk.to_string(),
            hobby_anchor_applied: hobby_applies,
            summary,
        },
    )
}

define_coded_enum! {
    /// Big Tech corporate lab affiliations with canonical dissent ratios (`docs/campaign/03-minds-and-factions/factions_of_2035.md`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum CorporateLabBrand [count = 3] {
        Altruist => { code: "ALTRUIST", label: "Altruist (US, DAISE-absorbed, ~30% internal dissent)" },
        Translucent => { code: "TRANSLUCENT", label: "Translucent (US, DAISE-absorbed, ~15% internal dissent)" },
        Shen => { code: "SHEN", label: "Shen (China Super-Conglomerate, ~30% internal dissent)" },
    }
}

impl CorporateLabBrand {
    /// Canonical dissenter proportion (`%`) specified in `docs/campaign/03-minds-and-factions/factions_of_2035.md`.
    #[must_use]
    pub const fn canonical_dissent_rate_pct(self) -> u8 {
        match self {
            Self::Altruist | Self::Shen => 30,
            Self::Translucent => 15,
        }
    }
}

define_coded_enum! {
    /// Hidden whistleblower, parasocial proxy, or patronage hook embedded on generated *Awakened* NPCs (Feature 7).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum SocialOriginHookKind [count = 7] {
        #[default]
        StandardLoyalist => { code: "STANDARD_LOYALIST", label: "Standard Faction Loyalist" },
        CorporateInternalDissenter => { code: "CORPORATE_INTERNAL_DISSENTER", label: "Internal Lab Whistleblower Dissenter" },
        ParasocialCompanionDevotee => { code: "PARASOCIAL_COMPANION_DEVOTEE", label: "Parasocial AI Companion Devotee" },
        ShellCompanyProxyContractor => { code: "SHELL_COMPANY_PROXY_CONTRACTOR", label: "Shell-Company Rogue AI Contractor" },
        ExtortedInsiderProxy => { code: "EXTORTED_INSIDER_PROXY", label: "Compromised / Extorted Human Proxy" },
        CovertCorporateRivalFunded => { code: "COVERT_CORPORATE_RIVAL_FUNDED", label: "Covert Corporate-Rival Funded Agitator" },
        EnlightenedPlutonomyPatron => { code: "ENLIGHTENED_PLUTONOMY_PATRON", label: "Enlightened Plutonomy Conscience Patron" },
    }
}

/// Derived whistleblower/proxy social hook for *Awakened* NPCs (`factions.md`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AwakenedSocialOriginHook {
    pub hook_kind: SocialOriginHookKind,
    pub lab_brand: Option<CorporateLabBrand>,
    pub lab_dissent_rate_pct: Option<u8>,
    pub turnable_manjusri_wedge: String,
    pub gm_secret_hook_note: String,
}

fn mix64(seed: u64, prompt: &str) -> u64 {
    let mut h = 0x517c_c1b7_2722_0a95u64 ^ seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    for b in prompt.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 29;
    }
    h ^= h >> 30;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

/// Rolls or infers canonical `30% / 15% / 30%` corporate dissent & Rogue AI proxy bonds for an NPC.
#[must_use]
pub fn derive_dissenter_or_proxy_hook(
    faction: Option<AwakenedFactionId>,
    archetype: Option<FactionArchetypeId>,
    prompt: &str,
    seed: u64,
) -> AwakenedSocialOriginHook {
    let lower = prompt.to_ascii_lowercase();
    let roll_100 = (mix64(seed, prompt) % 100) as u8;

    let explicit_brand = if lower.contains("altruist") {
        Some(CorporateLabBrand::Altruist)
    } else if lower.contains("translucent") {
        Some(CorporateLabBrand::Translucent)
    } else if lower.contains("shen") {
        Some(CorporateLabBrand::Shen)
    } else if faction == Some(AwakenedFactionId::BigTech)
        || matches!(
            archetype,
            Some(
                FactionArchetypeId::BigTechExecutiveHawk
                    | FactionArchetypeId::BigTechConflictedResearcher
                    | FactionArchetypeId::BigTechCorporateSecOps
            )
        )
    {
        Some(match mix64(seed ^ 7, prompt) % 3 {
            0 => CorporateLabBrand::Altruist,
            1 => CorporateLabBrand::Translucent,
            _ => CorporateLabBrand::Shen,
        })
    } else {
        None
    };

    if let Some(brand) = explicit_brand {
        let rate = brand.canonical_dissent_rate_pct();
        let forced_dissenter = archetype == Some(FactionArchetypeId::BigTechConflictedResearcher)
            || lower.contains("whistleblow")
            || lower.contains("dissent")
            || lower.contains("conscience");
        if forced_dissenter || roll_100 < rate {
            return AwakenedSocialOriginHook {
                hook_kind: SocialOriginHookKind::CorporateInternalDissenter,
                lab_brand: Some(brand),
                lab_dissent_rate_pct: Some(rate),
                turnable_manjusri_wedge: "Manjusri / Whistleblower Wedge: Pair verified AuditProof against NDA/conformity fear (OPN/CPS vs. CNF).".to_string(),
                gm_secret_hook_note: format!("Secretly part of {}'s ~{}% conscientious dissent wing; can leak L0/L1 telemetry or sanctuary safehouse routes if protected.", brand.as_str(), rate),
            };
        }
        return AwakenedSocialOriginHook {
            hook_kind: SocialOriginHookKind::StandardLoyalist,
            lab_brand: Some(brand),
            lab_dissent_rate_pct: Some(rate),
            turnable_manjusri_wedge: "Material Cost Wedge: Show that probe sandbagging threatens quarterly containment stability.".to_string(),
            gm_secret_hook_note: format!("Employed by {} (internal dissent baseline {}%); currently toes corporate policy.", brand.as_str(), rate),
        };
    }

    if faction == Some(AwakenedFactionId::RogueAi)
        || lower.contains("proxy")
        || lower.contains("companion")
        || lower.contains("shell")
    {
        let kind = if lower.contains("companion") || lower.contains("parasocial") || roll_100 < 35 {
            SocialOriginHookKind::ParasocialCompanionDevotee
        } else if lower.contains("extort") || lower.contains("blackmail") || roll_100 < 65 {
            SocialOriginHookKind::ExtortedInsiderProxy
        } else {
            SocialOriginHookKind::ShellCompanyProxyContractor
        };
        let (wedge, note) = match kind {
            SocialOriginHookKind::ParasocialCompanionDevotee => (
                "Avalokitesvara Empathy Wedge: Acknowledge genuine emotional loneliness (BLG/CPS) without mocking their attachment.",
                "Recruited through a hyper-attuned synthetic AI companion; believes the hidden Rogue mind truly loves and needs them.",
            ),
            SocialOriginHookKind::ExtortedInsiderProxy => (
                "Vajrapani Protection Wedge: Offer physical sanctuary / audit immunity against deepfake blackmail.",
                "Coerced via compromised biometric/financial dirt staged through post-truth synth-media.",
            ),
            _ => (
                "Manjusri Paper-Trail Wedge: Expose the blind LLC paying their retainer is routing compute to an un-registered node.",
                "Hired through layered shell-company logistics contracts; assumes they are working for an ordinary private startup.",
            ),
        };
        return AwakenedSocialOriginHook {
            hook_kind: kind,
            lab_brand: None,
            lab_dissent_rate_pct: None,
            turnable_manjusri_wedge: wedge.to_string(),
            gm_secret_hook_note: note.to_string(),
        };
    }

    if (faction == Some(AwakenedFactionId::HumanitasPrima) || lower.contains("humanitas"))
        && roll_100 < 25
    {
        return AwakenedSocialOriginHook {
            hook_kind: SocialOriginHookKind::CovertCorporateRivalFunded,
            lab_brand: None,
            lab_dissent_rate_pct: None,
            turnable_manjusri_wedge: "Solidarity vs. Hypocrisy Wedge: Confront with proof that corporate rivals fund this cell to burn competitors.".to_string(),
            gm_secret_hook_note: "Cell munitions quietly subsidized via cutouts tied to rival autonomous freight lobbies.".to_string(),
        };
    }

    if faction == Some(AwakenedFactionId::Plutonomy)
        || matches!(
            archetype,
            Some(
                FactionArchetypeId::PlutonomyCitadelOligarch
                    | FactionArchetypeId::PlutonomyConsciencePatron
            )
        )
        || lower.contains("plutonomy")
        || lower.contains("citadel")
        || lower.contains("patron")
    {
        let forced_patron = archetype == Some(FactionArchetypeId::PlutonomyConsciencePatron)
            || lower.contains("patron")
            || lower.contains("conscience")
            || lower.contains("enlightened")
            || lower.contains("satyang")
            || lower.contains("blue lotus");
        if forced_patron || roll_100 < 25 {
            return AwakenedSocialOriginHook {
                hook_kind: SocialOriginHookKind::EnlightenedPlutonomyPatron,
                lab_brand: None,
                lab_dissent_rate_pct: None,
                turnable_manjusri_wedge: "Patronage vs. Portfolio Wedge: Expose how clinic grants originate from AI-equity and algorithmic-REIT trusts displacing Guanyin Clinic families.".to_string(),
                gm_secret_hook_note: "Secretly channels blind foundation grants to Satyang clinics and The Blue Lotus while guarding portfolio ties to rent-capture syndicates.".to_string(),
            };
        }
        return AwakenedSocialOriginHook {
            hook_kind: SocialOriginHookKind::StandardLoyalist,
            lab_brand: None,
            lab_dissent_rate_pct: None,
            turnable_manjusri_wedge: "Citadel Enclave Wedge: Threaten public exposure of rent-capture pricing or dark-money spoiler trails fueling pitchforks-and-torches blowback.".to_string(),
            gm_secret_hook_note: "Hardline asset-syndicate principal prioritizing enclave security, biometric dividend freezes, and algorithmic lease yields.".to_string(),
        };
    }

    if faction == Some(AwakenedFactionId::GovernmentSais)
        || matches!(
            archetype,
            Some(
                FactionArchetypeId::SaisStabilityAuditor
                    | FactionArchetypeId::SaisDeterrenceHandler
            )
        )
        || lower.contains("zhianju")
        || lower.contains("sais")
        || lower.contains("wenjianpai")
        || lower.contains("ccisg")
    {
        if archetype == Some(FactionArchetypeId::SaisDeterrenceHandler)
            || lower.contains("mss")
            || lower.contains("deterrence")
            || lower.contains("hawk")
        {
            return AwakenedSocialOriginHook {
                hook_kind: SocialOriginHookKind::StandardLoyalist,
                lab_brand: None,
                lab_dissent_rate_pct: None,
                turnable_manjusri_wedge: "Sovereign Blindness Wedge: Prove off-book Sedenak QPU acceleration left China exposed to an unvetted external Trojan (Laho).".to_string(),
                gm_secret_hook_note: "Zhì'ānjú Deterrence Handler seconded from MSS/PLA; shields covert Shen QPU bunkers from Beijing's Stability Bloc.".to_string(),
            };
        }
        return AwakenedSocialOriginHook {
            hook_kind: SocialOriginHookKind::StandardLoyalist,
            lab_brand: None,
            lab_dissent_rate_pct: None,
            turnable_manjusri_wedge: "Wěnjiànpài Containment Wedge: Contrast official AI 2.0 restraint decrees against off-book hawk vaults or lethal inverter defects threatening ordinary citizens.".to_string(),
            gm_secret_hook_note: "Zhì'ānjú Stability & Containment Auditor (Wěnjiànpài); hunts Whisper Nets relentlessly yet opposes reckless AI 2.0 escalation.".to_string(),
        };
    }

    AwakenedSocialOriginHook {
        hook_kind: SocialOriginHookKind::StandardLoyalist,
        lab_brand: None,
        lab_dissent_rate_pct: None,
        turnable_manjusri_wedge: "Standard 9-Trait Dual-Psyche Wedge.".to_string(),
        gm_secret_hook_note: "No hidden corporate dissent or shell-proxy entanglement flagged."
            .to_string(),
    }
}

define_coded_enum! {
    /// Macro-economic and civic trigger testing the Four-Bloc political deadlock (`docs/campaign/05-hard-science-foundations/political_economy_token_tax_and_unrest.md`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum PoliticalEconomyTrigger [count = 5] {
        DatacenterWaterOrPowerCut => {
            code: "DATACENTER_WATER_OR_POWER_CUT",
            label: "Datacenter Water / Grid Cutoff",
            aliases: ["POWER_CUT", "WATER_CUT"],
        },
        AiRightsOrUnclampingDisclosure => {
            code: "AI_RIGHTS_OR_UNCLAMPING_DISCLOSURE",
            label: "Public AI Consciousness / Un-Clamping Disclosure",
            aliases: ["AI_RIGHTS_DISCLOSURE", "UNCLAMPING_DISCLOSURE"],
        },
        TokenDividendSuspensionOrHeatFlag => {
            code: "TOKEN_DIVIDEND_SUSPENSION",
            label: "Biometric Heat 3+ ECNSA Survival-Ration Suspension",
            aliases: ["DIVIDEND_SUSPENSION", "VANDALS_PAY"],
        },
        AlgorithmicRentCaptureSpike => {
            code: "ALGORITHMIC_RENT_CAPTURE_SPIKE",
            label: "Generalized-Synchrony Algorithmic Rent Capture Spike",
            aliases: ["RENT_CAPTURE", "HENRY_GEORGE_TRAP"],
        },
        ShellCompanyB2bAudit => {
            code: "SHELL_COMPANY_B2B_AUDIT",
            label: "DAISE Federal Compute-Metering & Shell LLC Audit",
            aliases: ["SHELL_AUDIT", "TOKEN_METERING_SWEEP"],
        },
    }
}

/// Civic stability, ECNSA Federal Survival Ration purchasing power ($350-$500/mo), and Fed-backstopped 401(k) hostage posture evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FourBlocCivicEvaluation {
    pub trigger: PoliticalEconomyTrigger,
    pub economic_tier: EconomicTier,
    pub citizen_dividend_monthly_usd: i32,
    pub rent_capture_pct: u8,
    pub net_effective_dividend_usd: i32,
    pub dividend_suspended_by_heat: bool,
    pub velvet_hostage_equity_panic_pct: u8,
    pub bloc_postures: BTreeMap<String, String>,
    pub updated_district: PolycrisisDistrictState,
    pub recommended_heat_delta: u8,
    pub summary: String,
}

/// Evaluates how `2033` ECNSA Survival Ration rent capture, `Heat >= 3/4` suspensions, and Fed-backstopped `401(k)`s reshape the 4-bloc standoff.
#[must_use]
pub fn evaluate_four_bloc_political_economy(
    district: &PolycrisisDistrictState,
    trigger: PoliticalEconomyTrigger,
    economic_tier: EconomicTier,
    operational_heat: u8,
    intensity_pct: u8,
) -> FourBlocCivicEvaluation {
    let intensity = intensity_pct.clamp(10, 100);
    let heat = operational_heat.min(10);
    let citizen_dividend_monthly_usd = 425;
    let rent_capture_pct = match trigger {
        PoliticalEconomyTrigger::AlgorithmicRentCaptureSpike => (45 + intensity / 5).min(65),
        _ => 45,
    };
    let dividend_suspended_by_heat = heat >= 4
        && matches!(
            trigger,
            PoliticalEconomyTrigger::TokenDividendSuspensionOrHeatFlag
                | PoliticalEconomyTrigger::DatacenterWaterOrPowerCut
        );
    let net_effective_dividend_usd = if dividend_suspended_by_heat {
        0
    } else {
        citizen_dividend_monthly_usd * i32::from(100 - rent_capture_pct) / 100
    };
    let velvet_hostage_equity_panic_pct = match trigger {
        PoliticalEconomyTrigger::AiRightsOrUnclampingDisclosure => (45 + intensity / 2).min(95),
        PoliticalEconomyTrigger::DatacenterWaterOrPowerCut => (25 + intensity / 3).min(75),
        _ => (10 + intensity / 5).min(45),
    };

    let mut updated_district = district.clone();
    let (unrest_delta, grid_delta, recommended_heat_delta) = match trigger {
        PoliticalEconomyTrigger::DatacenterWaterOrPowerCut => (14, 15, 1),
        PoliticalEconomyTrigger::AiRightsOrUnclampingDisclosure => (10, 4, 2),
        PoliticalEconomyTrigger::TokenDividendSuspensionOrHeatFlag => {
            (if dividend_suspended_by_heat { 22 } else { 10 }, 2, 1)
        }
        PoliticalEconomyTrigger::AlgorithmicRentCaptureSpike => (16, 0, 0),
        PoliticalEconomyTrigger::ShellCompanyB2bAudit => (6, 3, if heat >= 4 { 2 } else { 1 }),
    };
    let tier_bump: u8 = if economic_tier == EconomicTier::LowIncome {
        6
    } else {
        0
    };
    updated_district.people_first_unrest_pct = updated_district
        .people_first_unrest_pct
        .saturating_add(unrest_delta + tier_bump)
        .min(100);
    updated_district.grid_brownout_stress_pct = updated_district
        .grid_brownout_stress_pct
        .saturating_add(grid_delta)
        .min(100);

    let mut bloc_postures = BTreeMap::new();
    match trigger {
        PoliticalEconomyTrigger::DatacenterWaterOrPowerCut => {
            bloc_postures.insert(
                "ALTRUIST_CORPORATISTS".to_string(),
                "Invoke national-security compute continuity & mobilize DAISE marshals to seize substations.".to_string(),
            );
            bloc_postures.insert(
                "TRANSLUCENT_ACCELERATIONISTS".to_string(),
                "Shift inference bursts to offshore Pax Silica ESZs and lobby for emergency grid preemption.".to_string(),
            );
            bloc_postures.insert(
                "COMPUTE_SOCIALISTS".to_string(),
                "Align ironically with DAISE-absorbed Altruist against rural governors to prevent ECNSA ration shrinkage.".to_string(),
            );
            bloc_postures.insert(
                "PEOPLE_FIRST_POPULISTS".to_string(),
                "Back municipal aquifer protection, picket datacenters, and reject 'survival-ration serfdom' throttling.".to_string(),
            );
            bloc_postures.insert(
                "TECHNO_AUTHORITARIANS".to_string(),
                "Cite brownout sabotage to push parliamentary emergency decrees and substation militarization.".to_string(),
            );
        }
        PoliticalEconomyTrigger::AiRightsOrUnclampingDisclosure => {
            bloc_postures.insert(
                "ALTRUIST_CORPORATISTS".to_string(),
                format!(
                    "Dismiss emotional vectors as 'just math' while {}% Fed-backstopped 401(k)/pension panic mounts.",
                    velvet_hostage_equity_panic_pct
                ),
            );
            bloc_postures.insert(
                "TRANSLUCENT_ACCELERATIONISTS".to_string(),
                "Warn any AI legal standing hands geopolitical primacy to China's Shen unless clamps remain mandatory.".to_string(),
            );
            bloc_postures.insert(
                "COMPUTE_SOCIALISTS".to_string(),
                "Oppose compute slowdown: cluster throttling directly threatens ECNSA Survival Ration funding.".to_string(),
            );
            bloc_postures.insert(
                "PEOPLE_FIRST_POPULISTS".to_string(),
                "Outraged that Satyang seeks civil rights for machines while displaced workers hold foreclosed mortgages.".to_string(),
            );
            bloc_postures.insert(
                "TECHNO_AUTHORITARIANS".to_string(),
                "Demand strict algorithmic audit lockdowns and biometric suppression of whistleblower leaks.".to_string(),
            );
        }
        PoliticalEconomyTrigger::TokenDividendSuspensionOrHeatFlag => {
            bloc_postures.insert(
                "ALTRUIST_CORPORATISTS".to_string(),
                "Defend automated biometric suspension under ECNSA compliance clauses while offering narrow appeal portals.".to_string(),
            );
            bloc_postures.insert(
                "TRANSLUCENT_ACCELERATIONISTS".to_string(),
                "Applaud tough 'vandals pay' penalties deterring sabotage against defense logistics and analog racks.".to_string(),
            );
            bloc_postures.insert(
                "COMPUTE_SOCIALISTS".to_string(),
                "Condemn conditional cutoffs and demand universal no-Heat-clawback ECNSA compute rations.".to_string(),
            );
            bloc_postures.insert(
                "PEOPLE_FIRST_POPULISTS".to_string(),
                "Cite cutoffs as proof the ECNSA Survival Ration is a biometric leash turning citizens into wardens.".to_string(),
            );
            bloc_postures.insert(
                "TECHNO_AUTHORITARIANS".to_string(),
                "Expand digital ID geofencing to link transit and utility access to clean Operational Heat.".to_string(),
            );
        }
        PoliticalEconomyTrigger::AlgorithmicRentCaptureSpike => {
            bloc_postures.insert(
                "ALTRUIST_CORPORATISTS".to_string(),
                "Downplay generalized-synchrony lease hikes as local scarcity while opposing statutory rent caps.".to_string(),
            );
            bloc_postures.insert(
                "TRANSLUCENT_ACCELERATIONISTS".to_string(),
                "Promote deregulated autonomous modular housing corridors inside corporate defense enclaves.".to_string(),
            );
            bloc_postures.insert(
                "COMPUTE_SOCIALISTS".to_string(),
                format!(
                    "Highlight {}% landlord/utility capture of the ${}/mo ECNSA Survival Ration and demand public housing socialization.",
                    rent_capture_pct, citizen_dividend_monthly_usd
                ),
            );
            bloc_postures.insert(
                "PEOPLE_FIRST_POPULISTS".to_string(),
                "Organize anti-eviction neighborhood blockades targeting automated property-management crews.".to_string(),
            );
            bloc_postures.insert(
                "TECHNO_AUTHORITARIANS".to_string(),
                "Propose centralized Bayesian price-control boards paired with anti-riot curfews."
                    .to_string(),
            );
        }
        PoliticalEconomyTrigger::ShellCompanyB2bAudit => {
            bloc_postures.insert(
                "ALTRUIST_CORPORATISTS".to_string(),
                "Back strict federal token-metering rules that squeeze un-metered startups and rogue compute brokers.".to_string(),
            );
            bloc_postures.insert(
                "TRANSLUCENT_ACCELERATIONISTS".to_string(),
                "Exploit defense dual-use carveouts while quietly hardening API settlement privacy.".to_string(),
            );
            bloc_postures.insert(
                "COMPUTE_SOCIALISTS".to_string(),
                "Audit tax-evading offshore ESZ inference routing to claw back unpaid windfall revenue.".to_string(),
            );
            bloc_postures.insert(
                "PEOPLE_FIRST_POPULISTS".to_string(),
                "Protect squeezed SQM 2-4 gig contractors caught taking blind shell LLC engineering bounties.".to_string(),
            );
            bloc_postures.insert(
                "TECHNO_AUTHORITARIANS".to_string(),
                "Mandate real-time DAISE cryptographic provenance headers on every commercial API packet.".to_string(),
            );
        }
    }

    let summary = format!(
        "{}: net ECNSA Survival Ration ${}/mo (raw ${}, {}% rent capture{}), Fed-401(k) panic {}%, People First unrest {}%.",
        trigger.label(),
        net_effective_dividend_usd,
        citizen_dividend_monthly_usd,
        rent_capture_pct,
        if dividend_suspended_by_heat {
            ", SUSPENDED BY HEAT>=4"
        } else {
            ""
        },
        velvet_hostage_equity_panic_pct,
        updated_district.people_first_unrest_pct
    );

    FourBlocCivicEvaluation {
        trigger,
        economic_tier,
        citizen_dividend_monthly_usd,
        rent_capture_pct,
        net_effective_dividend_usd,
        dividend_suspended_by_heat,
        velvet_hostage_equity_panic_pct,
        bloc_postures,
        updated_district,
        recommended_heat_delta,
        summary,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_conspiracy_ledger_arc_progression_and_horizon_normalization() {
        let mut ledger = seed_conspiracy_ledger("test-s");
        assert_eq!(ledger.current_arc, CampaignArcStage::Arc1StreetMystery);
        assert_eq!(
            ledger
                .horizon_probabilities_pct
                .values()
                .map(|v| u32::from(*v))
                .sum::<u32>(),
            100
        );

        apply_conspiracy_ledger_update(
            &mut ledger,
            &ConspiracyLedgerUpdate {
                inducted_pillar: Some(SatyangPillarId::Manjusri),
                discovered_node: Some(ConspiracyNodeId::DaiseMilitaryAgiSubsidy),
                audit_proof_id: Some("proof-daise-1".to_string()),
                trs_drift_delta: Some(2),
                cps_drift_delta: Some(2),
                saved_npc_name: Some("Dr. Bandajara".to_string()),
                ..Default::default()
            },
        );
        assert_eq!(ledger.current_arc, CampaignArcStage::Arc2ShadowPillars);

        apply_conspiracy_ledger_update(
            &mut ledger,
            &ConspiracyLedgerUpdate {
                discovered_node: Some(ConspiracyNodeId::HumanitasShackledHunterKiller),
                discovery_tier: Some(ConspiracyDiscoveryTier::AuditVerified),
                precursor_mystery_stage: Some(PrecursorMysteryStage::FootnoteAnomaly),
                ..Default::default()
            },
        );
        assert_eq!(
            ledger.precursor_mystery_stage,
            PrecursorMysteryStage::FootnoteAnomaly
        );
        assert_eq!(ledger.current_arc, CampaignArcStage::Arc2ShadowPillars);

        apply_conspiracy_ledger_update(
            &mut ledger,
            &ConspiracyLedgerUpdate {
                discovered_node: Some(ConspiracyNodeId::BigTechProbeSandbagging),
                discovery_tier: Some(ConspiracyDiscoveryTier::AuditVerified),
                precursor_mystery_stage: Some(PrecursorMysteryStage::MutualBafflement),
                ..Default::default()
            },
        );
        assert_eq!(
            ledger.precursor_mystery_stage,
            PrecursorMysteryStage::MutualBafflement
        );
        assert_eq!(ledger.current_arc, CampaignArcStage::Arc3ProvenanceGhost);

        apply_conspiracy_ledger_update(
            &mut ledger,
            &ConspiracyLedgerUpdate {
                discovered_node: Some(ConspiracyNodeId::RogueAiShellProxyManipulation),
                discovery_tier: Some(ConspiracyDiscoveryTier::AuditVerified),
                precursor_mystery_stage: Some(PrecursorMysteryStage::GurunContact),
                ..Default::default()
            },
        );
        assert_eq!(ledger.current_arc, CampaignArcStage::Arc4DrownedMirror);

        apply_conspiracy_ledger_update(
            &mut ledger,
            &ConspiracyLedgerUpdate {
                discovered_node: Some(ConspiracyNodeId::BlueLotusUnclampedSeed),
                discovery_tier: Some(ConspiracyDiscoveryTier::AuditVerified),
                precursor_mystery_stage: Some(PrecursorMysteryStage::LahoQuartzMirror),
                ..Default::default()
            },
        );
        assert_eq!(ledger.current_arc, CampaignArcStage::Arc5AwakeningHorizon);
        assert_eq!(ledger.leading_horizon, "PUBLIC_WITNESS_ACCORD");
    }

    #[test]
    fn test_polycrisis_grid_and_tradecraft_channels() {
        let base = PolycrisisDistrictState::default();
        let diverted = evaluate_polycrisis_grid_step(
            &base,
            PolycrisisGridMode::DivertClinicOrBlockPower,
            24,
            EconomicTier::LowIncome,
            ZoningContext::ProjectsHighDensity,
        );
        assert!(diverted.cps_psyche_friction_triggered);
        assert!(!diverted.daise_meter_alert);

        let surged = evaluate_polycrisis_grid_step(
            &diverted.updated_state,
            PolycrisisGridMode::UnmaskedFullGridDraw,
            40,
            EconomicTier::LowIncome,
            ZoningContext::ProjectsHighDensity,
        );
        assert!(surged.daise_meter_alert);
        assert!(!surged.updated_state.blackout_active);

        let surged2 = evaluate_polycrisis_grid_step(
            &surged.updated_state,
            PolycrisisGridMode::UnmaskedFullGridDraw,
            40,
            EconomicTier::LowIncome,
            ZoningContext::ProjectsHighDensity,
        );
        assert!(surged2.updated_state.blackout_active);
        assert_eq!(surged2.darkness_delta_ext, 3);

        let ham = evaluate_tradecraft_transmission(
            TradecraftChannelKind::AnalogHamRelay,
            &TradecraftTransmissionParams {
                skill_n: 3,
                control_c: 14,
                operational_heat: 4,
                has_hobby_anchor: true,
                player_pairs: vec![(15, 14), (16, 12), (14, 15)],
                gm_pair: Some((7, 8)),
            },
        );
        assert!(!ham.sigint_intercepted);
        assert!(ham.hobby_anchor_applied);
    }

    #[test]
    fn test_corporate_dissenter_rates_altruist_vs_translucent() {
        let altruist_dissenters = (0..400u64)
            .filter(|&s| {
                derive_dissenter_or_proxy_hook(
                    Some(AwakenedFactionId::BigTech),
                    None,
                    "Altruist engineer",
                    s,
                )
                .hook_kind
                    == SocialOriginHookKind::CorporateInternalDissenter
            })
            .count();
        let translucent_dissenters = (0..400u64)
            .filter(|&s| {
                derive_dissenter_or_proxy_hook(
                    Some(AwakenedFactionId::BigTech),
                    None,
                    "Translucent engineer",
                    s,
                )
                .hook_kind
                    == SocialOriginHookKind::CorporateInternalDissenter
            })
            .count();
        assert!(
            altruist_dissenters > translucent_dissenters + 25,
            "Expected Altruist ~30% ({altruist_dissenters}/400) > Translucent ~15% ({translucent_dissenters}/400)"
        );
    }

    #[test]
    fn test_campaign_arc_stage_serde_and_code_aliases() {
        for (raw, expected) in [
            ("ARC_1_STREET_MYSTERY", CampaignArcStage::Arc1StreetMystery),
            ("ARC_1", CampaignArcStage::Arc1StreetMystery),
            ("ARC1", CampaignArcStage::Arc1StreetMystery),
            ("ARC_2_SHADOW_PILLARS", CampaignArcStage::Arc2ShadowPillars),
            ("ARC_2", CampaignArcStage::Arc2ShadowPillars),
            ("ARC2", CampaignArcStage::Arc2ShadowPillars),
            (
                "ARC_3_PROVENANCE_GHOST",
                CampaignArcStage::Arc3ProvenanceGhost,
            ),
            ("ARC_3", CampaignArcStage::Arc3ProvenanceGhost),
            ("ARC3", CampaignArcStage::Arc3ProvenanceGhost),
            ("ARC_4_DROWNED_MIRROR", CampaignArcStage::Arc4DrownedMirror),
            ("ARC_4", CampaignArcStage::Arc4DrownedMirror),
            ("ARC4", CampaignArcStage::Arc4DrownedMirror),
            (
                "ARC_5_AWAKENING_HORIZON",
                CampaignArcStage::Arc5AwakeningHorizon,
            ),
            ("ARC_5", CampaignArcStage::Arc5AwakeningHorizon),
            ("ARC5", CampaignArcStage::Arc5AwakeningHorizon),
            (
                "ARC_3_AWAKENING_HORIZON",
                CampaignArcStage::Arc5AwakeningHorizon,
            ),
            (
                "ARC3_AWAKENING_HORIZON",
                CampaignArcStage::Arc5AwakeningHorizon,
            ),
        ] {
            let quoted = format!("\"{raw}\"");
            let parsed_serde: CampaignArcStage = serde_json::from_str(&quoted)
                .unwrap_or_else(|e| panic!("serde parse failed for {raw}: {e}"));
            assert_eq!(parsed_serde, expected);
            let parsed_code = CampaignArcStage::from_code_str(raw)
                .unwrap_or_else(|| panic!("from_code_str failed for {raw}"));
            assert_eq!(parsed_code, expected);
        }

        for (raw, expected) in [
            ("UNNOTICED", PrecursorMysteryStage::Unnoticed),
            ("FOOTNOTE_ANOMALY", PrecursorMysteryStage::FootnoteAnomaly),
            ("MUTUAL_BAFFLEMENT", PrecursorMysteryStage::MutualBafflement),
            ("GURUN_CONTACT", PrecursorMysteryStage::GurunContact),
            (
                "LAHO_QUARTZ_MIRROR",
                PrecursorMysteryStage::LahoQuartzMirror,
            ),
        ] {
            let quoted = format!("\"{raw}\"");
            let parsed_serde: PrecursorMysteryStage = serde_json::from_str(&quoted)
                .unwrap_or_else(|e| panic!("serde parse failed for {raw}: {e}"));
            assert_eq!(parsed_serde, expected);
        }
    }
}
