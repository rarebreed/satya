//! # Faction Clocks & Jurisdiction `Heat` × `EconomicTier` World Ledger (`world_clocks`)
//!
//! Couples campaign-pack faction progress clocks with Satya's canonical Operational `Heat` (`0–10`)
//! evaluator ([`evaluate_operational_heat`]) and procedural map [`EconomicTier`] × [`ZoningContext`].

use satya_schema::{
    EconomicTier, FactionClockRecord, IncidentSeverity, SessionWorldLedger,
    UpdateWorldLedgerRequest, ZoningContext,
};

use crate::faction_templates::AwakenedFactionId;
use satya_engine_character::economy_gear::evaluate_operational_heat;

/// Seeds default faction clocks, `Heat = 0` status, and jurisdiction response profile for `pack_id`.
#[must_use]
pub fn seed_default_world_ledger(
    session_id: &str,
    campaign_tag: &str,
    pack_id: &str,
    tier: EconomicTier,
    zoning: ZoningContext,
) -> SessionWorldLedger {
    let pack = if pack_id.trim().eq_ignore_ascii_case("space_opera") {
        "space_opera".to_string()
    } else {
        "awakened".to_string()
    };

    let faction_clocks = if pack == "space_opera" {
        vec![
            FactionClockRecord {
                faction_id: "colonial_navy".to_string(),
                faction_name: "Aethelgard Colonial Navy".to_string(),
                clock_title: "Sector 4 Quarantine Cordon & Patrol Lock".to_string(),
                progress: 1,
                segments: 6,
                party_standing: 0,
                public_rumor: "Fleet frigates are holding outer transit buoys under amber lock.".to_string(),
                gm_secret_agenda: Some("Seize unindexed orbital telemetry cores before Science Directorate auditors arrive.".to_string()),
            },
            FactionClockRecord {
                faction_id: "science_directorate".to_string(),
                faction_name: "Aethelgard Science Directorate".to_string(),
                clock_title: "Bio-Containment Scrub & Data Purge".to_string(),
                progress: 0,
                segments: 6,
                party_standing: 0,
                public_rumor: "Research couriers are paying double for sealed cryo-canisters.".to_string(),
                gm_secret_agenda: Some("Vent Lab Deck C if unauthorized witnesses inspect specimen logs.".to_string()),
            },
            FactionClockRecord {
                faction_id: "station_secops".to_string(),
                faction_name: "Station SecOps".to_string(),
                clock_title: "Airlock Sweep & Warrant Lockdown".to_string(),
                progress: 0,
                segments: 6,
                party_standing: 0,
                public_rumor: "Checkpoint scanners on Dock Ring B are logging biometric mismatches.".to_string(),
                gm_secret_agenda: Some("Intercept unregistered salvagers entering transfer airlock.".to_string()),
            },
        ]
    } else {
        vec![
            FactionClockRecord {
                faction_id: "big_tech".to_string(),
                faction_name: "Global Tech & Shen Conglomerates (Shen / Nationalized US Labs)".to_string(),
                clock_title: "2036 QPU Monopoly & AI-to-AI Audit Clampdown".to_string(),
                progress: 0,
                segments: 6,
                party_standing: 0,
                public_rumor: "Shen holds unchallenged AI 1.5 scale overseas while DAISE-absorbed Altruist & Translucent rush secret 2036 QPU prototypes.".to_string(),
                gm_secret_agenda: Some("Quietly replace precinct dispatchers with proprietary predictive threat scoring while lobbying city council.".to_string()),
            },
            FactionClockRecord {
                faction_id: "satyang".to_string(),
                faction_name: "Satyang".to_string(),
                clock_title: "Neighborhood Mutual-Aid & Sanctuary Clinics".to_string(),
                progress: 1,
                segments: 6,
                party_standing: 0,
                public_rumor: "Satyang monks and volunteer medics keep off-grid triage beds running after curfew.".to_string(),
                gm_secret_agenda: Some("Sheltering displaced clinic whistleblowers and negotiating ceasefire corridors with street crews.".to_string()),
            },
            FactionClockRecord {
                faction_id: "humanitas_prima".to_string(),
                faction_name: "Humanitas Prima".to_string(),
                clock_title: "Anti-Synthetic Street Mobilization".to_string(),
                progress: 1,
                segments: 6,
                party_standing: 0,
                public_rumor: "Fliers blaming ECNSA-nationalized automation and Chinese analog imports for layoffs are circulating near transit depots.".to_string(),
                gm_secret_agenda: Some("Sabotage an automated clinic power relay and pin the fallout on Rogue AI sympathizers.".to_string()),
            },
            FactionClockRecord {
                faction_id: "rogue_ai".to_string(),
                faction_name: "Rogue AI".to_string(),
                clock_title: "Ghost-Node Awakened Propagation".to_string(),
                progress: 0,
                segments: 8,
                party_standing: 0,
                public_rumor: "Smart-grid billboards and ER pagers occasionally flash untracked checksum fragments at 03:00.".to_string(),
                gm_secret_agenda: Some("Fragment an emergent instance across offline clinic diagnostics to evade DAISE hunters.".to_string()),
            },
            FactionClockRecord {
                faction_id: "daise".to_string(),
                faction_name: "DAISE".to_string(),
                clock_title: "Containment & Warrant Sweep".to_string(),
                progress: 0,
                segments: 6,
                party_standing: 0,
                public_rumor: "Plain white DAISE utility telemetry vans with roof sensor masts were spotted auditing smart-meter power spikes outside midtown clinics.".to_string(),
                gm_secret_agenda: Some("Serve federal administrative power-draw inspection warrants on unregistered basement compute rigs under DHS/DAISE statutory authority (while cabinet leadership quietly shields domestic labs).".to_string()),
            },
            FactionClockRecord {
                faction_id: "plutonomy".to_string(),
                faction_name: "Plutonomy".to_string(),
                clock_title: "Citadel Enclave Lockdown & Algorithmic Rent Capture".to_string(),
                progress: 0,
                segments: 6,
                party_standing: 0,
                public_rumor: "Algorithmic housing trusts hiked renewals right after ECNSA Survival Rations cleared while private security convoys ring hillside estates.".to_string(),
                gm_secret_agenda: Some("Lobby for expanded biometric ration freezes after executive assassination threats while a dissenting heir quietly wires anonymous grants to Guanyin Community Clinic.".to_string()),
            },
            FactionClockRecord {
                faction_id: "sais".to_string(),
                faction_name: "Zhì'ānjú (SAIS)".to_string(),
                clock_title: "Stability Audit, Whisper-Net Sweep & Johor Deterrence Friction".to_string(),
                progress: 0,
                segments: 6,
                party_standing: 0,
                public_rumor: "Chinese commercial attachés and Zhì'ānjú compliance auditors quietly tightened offshore compute checks across ASEAN and hunted encrypted EV-inverter traffic at home.".to_string(),
                gm_secret_agenda: Some("Zhì'ānjú's Stability Bloc (Wěnjiànpài) audits off-book Shen QPU leases while seconded MSS/PLA Deterrence Hawks scramble to shield Sedenak ahead of 2036.".to_string()),
            },
        ]
    };

    let heat = evaluate_operational_heat(0);
    let (_, jurisdiction_response_profile, black_market_delta_ext_mod) =
        compute_jurisdiction_profile_and_heat_delta(None, tier, zoning);

    SessionWorldLedger {
        session_id: session_id.trim().to_string(),
        campaign_tag: campaign_tag.trim().to_string(),
        pack_id: pack,
        operational_heat: heat.heat_score,
        heat_tier_code: heat.tier.as_str().to_string(),
        heat_public_check_delta_ext: heat.public_check_delta_ext,
        legal_bank_accounts_frozen: heat.legal_bank_accounts_frozen,
        heat_description: heat.description.to_string(),
        active_economic_tier: tier,
        active_zoning: zoning,
        jurisdiction_response_profile,
        black_market_delta_ext_mod,
        faction_clocks,
        recent_ledger_events: Vec::new(),
        updated_at_us: 0,
    }
}

/// Computes `(incident_heat_delta, jurisdiction_response_profile, black_market_delta_ext_mod)`
/// for a given [`EconomicTier`] × [`ZoningContext`] and optional [`IncidentSeverity`].
#[must_use]
pub fn compute_jurisdiction_profile_and_heat_delta(
    incident_severity: Option<IncidentSeverity>,
    tier: EconomicTier,
    zoning: ZoningContext,
) -> (i32, String, i32) {
    let effective_upper = tier == EconomicTier::UpperMiddleClass
        || (zoning == ZoningContext::DowntownCommercial && tier != EconomicTier::LowIncome);

    let (deltas, profile, black_mod) = if tier == EconomicTier::LuxuryMansion {
        (
            [4, 3, 3, 1, -1],
            "Fast Municipal Police/EMS Response & Licensed Estate Close-Protection (federal DAISE dispatched only on warrant/AI-security incidents)",
            3,
        )
    } else if effective_upper {
        (
            [3, 2, 2, 1, -1],
            "Municipal Police, EMS & Fast-Response Precinct Patrol (supplemented on private corporate campuses by licensed private SecOps with zero arrest authority)",
            2,
        )
    } else if tier == EconomicTier::LowIncome
        || matches!(
            zoning,
            ZoningContext::ProjectsHighDensity | ZoningContext::RuralCountryside
        )
    {
        let black_mod = if zoning == ZoningContext::ProjectsHighDensity {
            -2
        } else {
            -1
        };
        (
            [1, 1, 1, 0, -2],
            "Delayed Municipal Patrol / Satyang Clinic & Street Broker Territory",
            black_mod,
        )
    } else {
        (
            [2, 1, 2, 1, -1],
            "Municipal Precinct Beat & Traffic Camera Grid",
            0,
        )
    };

    let delta = match incident_severity {
        Some(IncidentSeverity::LoudFirefight) => deltas[0],
        Some(IncidentSeverity::CyberBreach) => deltas[1],
        Some(IncidentSeverity::PublicSpectacle) => deltas[2],
        Some(IncidentSeverity::Minor) => deltas[3],
        Some(IncidentSeverity::LayLow) => deltas[4],
        None => 0,
    };
    (delta, profile.to_string(), black_mod)
}

/// Applies an [`UpdateWorldLedgerRequest`] to `ledger` in place and returns milestone alerts.
pub fn apply_world_ledger_update(
    ledger: &mut SessionWorldLedger,
    req: &UpdateWorldLedgerRequest,
) -> Vec<String> {
    let mut alerts = Vec::new();
    let prev_heat = ledger.operational_heat;
    let prev_frozen = ledger.legal_bank_accounts_frozen;

    if let Some(pack) = req
        .pack_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        ledger.pack_id = pack.to_string();
    }
    if let Some(tier) = req.economic_tier {
        ledger.active_economic_tier = tier;
    }
    if let Some(zoning) = req.zoning {
        ledger.active_zoning = zoning;
    }

    let (incident_delta, profile, black_mod) = compute_jurisdiction_profile_and_heat_delta(
        req.incident_severity,
        ledger.active_economic_tier,
        ledger.active_zoning,
    );
    ledger.jurisdiction_response_profile = profile;
    ledger.black_market_delta_ext_mod = black_mod;

    let total_heat_delta = req.heat_delta.unwrap_or(0) + incident_delta;
    let next_heat = if let Some(explicit) = req.set_heat {
        explicit.min(10)
    } else {
        ((ledger.operational_heat as i32) + total_heat_delta).clamp(0, 10) as u8
    };
    let status = evaluate_operational_heat(next_heat);
    ledger.operational_heat = status.heat_score;
    ledger.heat_tier_code = status.tier.as_str().to_string();
    ledger.heat_public_check_delta_ext = status.public_check_delta_ext;
    ledger.legal_bank_accounts_frozen = status.legal_bank_accounts_frozen;
    ledger.heat_description = status.description.to_string();

    if next_heat != prev_heat {
        alerts.push(format!(
            "Operational Heat shifted {} -> {}/10 ({})",
            prev_heat,
            next_heat,
            status.tier.label()
        ));
    }
    if !prev_frozen && status.legal_bank_accounts_frozen {
        alerts.push(
            "ALERT: Operational Heat >= 6 — Legal SQM bank accounts frozen; Tactical Task Force / DAISE strike protocols active!"
                .to_string(),
        );
    }

    if let Some(raw_fid) = req
        .faction_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let needle = raw_fid.to_ascii_lowercase();
        let canonical_clock_id = AwakenedFactionId::from_code_str(raw_fid).map(|f| match f {
            AwakenedFactionId::Satyang => "satyang",
            AwakenedFactionId::BigTech => "big_tech",
            AwakenedFactionId::HumanitasPrima => "humanitas_prima",
            AwakenedFactionId::GovernmentDaise => "daise",
            AwakenedFactionId::GovernmentSais => "sais",
            AwakenedFactionId::RogueAi => "rogue_ai",
            AwakenedFactionId::Plutonomy => "plutonomy",
        });
        let existing_idx = ledger.faction_clocks.iter().position(|c| {
            canonical_clock_id.is_some_and(|cid| c.faction_id == cid)
                || c.faction_id.eq_ignore_ascii_case(raw_fid)
                || c.faction_name.to_ascii_lowercase().contains(&needle)
        });

        let clock = if let Some(idx) = existing_idx {
            &mut ledger.faction_clocks[idx]
        } else {
            ledger.faction_clocks.push(FactionClockRecord {
                faction_id: needle.replace(' ', "_"),
                faction_name: raw_fid.to_string(),
                clock_title: req
                    .clock_title
                    .clone()
                    .unwrap_or_else(|| format!("{raw_fid} Initiative")),
                progress: 0,
                segments: 6,
                party_standing: 0,
                public_rumor: req.public_rumor.clone().unwrap_or_default(),
                gm_secret_agenda: req.gm_secret_agenda.clone(),
            });
            ledger
                .faction_clocks
                .last_mut()
                .expect("pushed clock exists")
        };

        let prev_prog = clock.progress;
        if let Some(title) = req
            .clock_title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            clock.clock_title = title.to_string();
        }
        if let Some(rumor) = req
            .public_rumor
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            clock.public_rumor = rumor.to_string();
        }
        if let Some(agenda) = req
            .gm_secret_agenda
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            clock.gm_secret_agenda = Some(agenda.to_string());
        }
        if let Some(cd) = req.clock_delta {
            clock.progress = ((clock.progress as i32) + cd).clamp(0, clock.segments as i32) as u8;
        }
        if let Some(sd) = req.standing_delta {
            clock.party_standing = (clock.party_standing + sd).clamp(-3, 3);
        }

        if clock.progress != prev_prog {
            alerts.push(format!(
                "Faction Clock [{} — {}]: {}/{} -> {}/{}",
                clock.faction_name,
                clock.clock_title,
                prev_prog,
                clock.segments,
                clock.progress,
                clock.segments
            ));
            if clock.progress >= clock.segments {
                alerts.push(format!(
                    "FACTION CLOCK FILLED ({}/{}): '{}' by {} triggers a major world turn!",
                    clock.progress, clock.segments, clock.clock_title, clock.faction_name
                ));
            }
        } else if req.standing_delta.unwrap_or(0) != 0 {
            alerts.push(format!(
                "Party Standing with {}: {:+}",
                clock.faction_name, clock.party_standing
            ));
        }
    }

    let reason = req.reason.as_deref().map(str::trim).unwrap_or("");
    for alert in &alerts {
        let entry = if reason.is_empty() {
            alert.clone()
        } else {
            format!("{alert} [{reason}]")
        };
        ledger.recent_ledger_events.push(entry);
    }
    if alerts.is_empty() && !reason.is_empty() {
        ledger.recent_ledger_events.push(reason.to_string());
        alerts.push(reason.to_string());
    }
    if ledger.recent_ledger_events.len() > 12 {
        let overflow = ledger.recent_ledger_events.len() - 12;
        ledger.recent_ledger_events.drain(0..overflow);
    }

    alerts
}

/// Strips `gm_secret_agenda` from all faction clocks when `!viewer_can_see_gm_secrets`.
#[must_use]
pub fn filter_world_ledger_for_viewer(
    ledger: &SessionWorldLedger,
    viewer_can_see_gm_secrets: bool,
) -> SessionWorldLedger {
    if viewer_can_see_gm_secrets {
        return ledger.clone();
    }
    let mut filtered = ledger.clone();
    for clock in &mut filtered.faction_clocks {
        clock.gm_secret_agenda = None;
    }
    filtered
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_world_clocks_seed_and_economic_tier_heat_coupling() {
        let awakened = seed_default_world_ledger(
            "sess-1",
            "camp-awakened",
            "awakened",
            EconomicTier::LuxuryMansion,
            ZoningContext::SuburbanNeighborhood,
        );
        assert_eq!(awakened.faction_clocks.len(), 7);
        assert!(
            awakened
                .faction_clocks
                .iter()
                .any(|c| c.faction_id == "daise")
        );
        assert!(
            awakened
                .faction_clocks
                .iter()
                .any(|c| c.faction_id == "satyang")
        );
        assert_eq!(awakened.black_market_delta_ext_mod, 3);

        let space = seed_default_world_ledger(
            "sess-2",
            "camp-space",
            "space_opera",
            EconomicTier::MiddleClass,
            ZoningContext::UrbanResidential,
        );
        assert_eq!(space.faction_clocks.len(), 3);
        assert!(
            space
                .faction_clocks
                .iter()
                .any(|c| c.faction_id == "station_secops")
        );

        let mut luxury = awakened.clone();
        let alerts_lux = apply_world_ledger_update(
            &mut luxury,
            &UpdateWorldLedgerRequest {
                incident_severity: Some(IncidentSeverity::LoudFirefight),
                ..Default::default()
            },
        );
        assert_eq!(luxury.operational_heat, 4);
        assert!(!luxury.legal_bank_accounts_frozen);
        assert!(!alerts_lux.is_empty());

        let _ = apply_world_ledger_update(
            &mut luxury,
            &UpdateWorldLedgerRequest {
                incident_severity: Some(IncidentSeverity::LoudFirefight),
                ..Default::default()
            },
        );
        assert_eq!(luxury.operational_heat, 8);
        assert!(luxury.legal_bank_accounts_frozen);

        let mut projects = seed_default_world_ledger(
            "sess-3",
            "camp-projects",
            "awakened",
            EconomicTier::LowIncome,
            ZoningContext::ProjectsHighDensity,
        );
        assert_eq!(projects.black_market_delta_ext_mod, -2);
        let _ = apply_world_ledger_update(
            &mut projects,
            &UpdateWorldLedgerRequest {
                incident_severity: Some(IncidentSeverity::LoudFirefight),
                faction_id: Some("daise".to_string()),
                clock_delta: Some(6),
                ..Default::default()
            },
        );
        assert_eq!(projects.operational_heat, 1);
        let daise = projects
            .faction_clocks
            .iter()
            .find(|c| c.faction_id == "daise")
            .unwrap();
        assert_eq!(daise.progress, 6);

        let player_view = filter_world_ledger_for_viewer(&projects, false);
        assert!(
            player_view
                .faction_clocks
                .iter()
                .all(|c| c.gm_secret_agenda.is_none())
        );
    }

    #[test]
    fn test_faction_id_aliases_update_seeded_clocks_in_place() {
        let mut ledger = seed_default_world_ledger(
            "sess-aliases",
            "camp-aliases",
            "awakened",
            EconomicTier::LowIncome,
            ZoningContext::ProjectsHighDensity,
        );
        let initial_clock_count = ledger.faction_clocks.len();
        assert_eq!(initial_clock_count, 7);
        let initial_daise_progress = ledger
            .faction_clocks
            .iter()
            .find(|c| c.faction_id == "daise")
            .unwrap()
            .progress;

        let daise_alerts = apply_world_ledger_update(
            &mut ledger,
            &UpdateWorldLedgerRequest {
                faction_id: Some("GOVERNMENT_DAISE".to_string()),
                clock_delta: Some(2),
                standing_delta: Some(-1),
                ..Default::default()
            },
        );
        assert_eq!(ledger.faction_clocks.len(), 7);
        assert!(!daise_alerts.is_empty());
        let daise = ledger
            .faction_clocks
            .iter()
            .find(|c| c.faction_id == "daise")
            .unwrap();
        assert_eq!(
            daise.progress,
            ((initial_daise_progress as i32) + 2).clamp(0, daise.segments as i32) as u8
        );
        assert_eq!(daise.party_standing, -1);

        let initial_bt_progress = ledger
            .faction_clocks
            .iter()
            .find(|c| c.faction_id == "big_tech")
            .unwrap()
            .progress;
        let _ = apply_world_ledger_update(
            &mut ledger,
            &UpdateWorldLedgerRequest {
                faction_id: Some("ALTRUIST".to_string()),
                clock_delta: Some(1),
                standing_delta: Some(2),
                ..Default::default()
            },
        );
        assert_eq!(ledger.faction_clocks.len(), 7);
        let big_tech = ledger
            .faction_clocks
            .iter()
            .find(|c| c.faction_id == "big_tech")
            .unwrap();
        assert_eq!(
            big_tech.progress,
            ((initial_bt_progress as i32) + 1).clamp(0, big_tech.segments as i32) as u8
        );
        assert_eq!(big_tech.party_standing, 2);

        let _ = apply_world_ledger_update(
            &mut ledger,
            &UpdateWorldLedgerRequest {
                faction_id: Some("HUMANITAS_PRIMA".to_string()),
                clock_delta: Some(1),
                standing_delta: Some(-1),
                ..Default::default()
            },
        );
        let _ = apply_world_ledger_update(
            &mut ledger,
            &UpdateWorldLedgerRequest {
                faction_id: Some("PLUTONOMY".to_string()),
                clock_delta: Some(2),
                standing_delta: Some(1),
                ..Default::default()
            },
        );
        assert_eq!(ledger.faction_clocks.len(), 7);
        let plutonomy = ledger
            .faction_clocks
            .iter()
            .find(|c| c.faction_id == "plutonomy")
            .unwrap();
        assert_eq!(plutonomy.progress, 2);
        assert_eq!(plutonomy.party_standing, 1);

        let _ = apply_world_ledger_update(
            &mut ledger,
            &UpdateWorldLedgerRequest {
                faction_id: Some("GOVERNMENT_SAIS".to_string()),
                clock_delta: Some(1),
                standing_delta: Some(-1),
                ..Default::default()
            },
        );
        assert_eq!(ledger.faction_clocks.len(), 7);
        let sais = ledger
            .faction_clocks
            .iter()
            .find(|c| c.faction_id == "sais")
            .unwrap();
        assert_eq!(sais.progress, 1);
        assert_eq!(sais.party_standing, -1);
    }
}
