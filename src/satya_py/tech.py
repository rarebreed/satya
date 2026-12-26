"""Ch. 7, 11, 18, and 20-24 technical/engineering/EW/hazard helpers backed by Rust (`satya_py._core`)."""

from __future__ import annotations

from satya_py._loader import ensure_extension_loaded

ensure_extension_loaded("_core")

from satya_py._core import (  # noqa: E402
    evaluate_blast_and_fragmentation,
    evaluate_contact_favor,
    evaluate_cover_identity_scrutiny,
    evaluate_custom_ew_hardware,
    evaluate_custom_gear_design,
    evaluate_cyber_augmentation_loadout,
    evaluate_ecm_vs_eccm,
    evaluate_environmental_hazard,
    evaluate_explosive_breach,
    evaluate_forensic_clue_search,
    evaluate_human_ai_codesign,
    evaluate_modular_drone_design,
    evaluate_multi_spectrum_stealth,
    evaluate_network_intrusion,
    evaluate_robot_chassis_damage,
    evaluate_safehouse_compromise,
    evaluate_surveillance_tail,
    evaluate_vehicle_chase,
    evaluate_vehicle_component_damage,
    evaluate_verification_debt_audit,
)

__all__ = [
    "evaluate_blast_and_fragmentation",
    "evaluate_contact_favor",
    "evaluate_cover_identity_scrutiny",
    "evaluate_custom_ew_hardware",
    "evaluate_custom_gear_design",
    "evaluate_cyber_augmentation_loadout",
    "evaluate_ecm_vs_eccm",
    "evaluate_environmental_hazard",
    "evaluate_explosive_breach",
    "evaluate_forensic_clue_search",
    "evaluate_human_ai_codesign",
    "evaluate_modular_drone_design",
    "evaluate_multi_spectrum_stealth",
    "evaluate_network_intrusion",
    "evaluate_robot_chassis_damage",
    "evaluate_safehouse_compromise",
    "evaluate_surveillance_tail",
    "evaluate_vehicle_chase",
    "evaluate_vehicle_component_damage",
    "evaluate_verification_debt_audit",
]
