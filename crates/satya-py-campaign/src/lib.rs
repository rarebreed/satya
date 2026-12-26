//! PyO3 extension (`satya_py._campaign`) for *Awakened* campaign packs, hooks, NPCs,
//! lore visibility, substrates, conspiracy ledgers, and world clocks.

pub mod awakened_systems_py;
pub mod hooks_and_npc_py;

use pyo3::prelude::*;
use satya_py_bridge::define_wire_enum_registry;

define_wire_enum_registry! {
    coded: [
        ("AffectiveSteeringMode", satya_campaign::AffectiveSteeringMode),
        ("Arc3EndingHorizon", satya_campaign::Arc3EndingHorizon),
        ("AwakenedFactionId", satya_campaign::AwakenedFactionId),
        ("CageInterventionAction", satya_campaign::CageInterventionAction),
        ("CampaignArcStage", satya_campaign::CampaignArcStage),
        ("ConspiracyDiscoveryTier", satya_campaign::ConspiracyDiscoveryTier),
        ("ConspiracyNodeId", satya_campaign::ConspiracyNodeId),
        ("CorporateLabBrand", satya_campaign::CorporateLabBrand),
        ("FactionArchetypeId", satya_campaign::FactionArchetypeId),
        ("NpcTemplateKind", satya_campaign::NpcTemplateKind),
        ("PoliticalEconomyTrigger", satya_campaign::PoliticalEconomyTrigger),
        ("PolycrisisGridMode", satya_campaign::PolycrisisGridMode),
        ("PrecursorMysteryStage", satya_campaign::PrecursorMysteryStage),
        ("SatyangPillarId", satya_campaign::SatyangPillarId),
        ("SocialOriginHookKind", satya_campaign::SocialOriginHookKind),
        ("SubstrateCounterplayAction", satya_campaign::SubstrateCounterplayAction),
        ("SyntheticInteriorityProfile", satya_campaign::SyntheticInteriorityProfile),
        ("TradecraftChannelKind", satya_campaign::TradecraftChannelKind),
    ],
    custom: []
}

/// PyO3 native extension module (`satya_py._campaign`).
#[pymodule(name = "_campaign")]
pub fn _campaign(m: &Bound<'_, PyModule>) -> PyResult<()> {
    hooks_and_npc_py::register_hooks_and_npc_functions(m)?;
    awakened_systems_py::register_awakened_systems_functions(m)?;
    m.add_function(wrap_pyfunction!(list_wire_enum_codes, m)?)?;
    m.add_function(wrap_pyfunction!(list_wire_enum_names, m)?)?;
    Ok(())
}
