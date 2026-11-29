"""Campaign lifepaths, motivational hooks, NPC generation, campaign packs & world ledgers backed by Rust."""

from __future__ import annotations

from satya_py._native import (
    audit_canonical_lifepath_character,
    build_character_equipment_digest,
    build_character_status_digest,
    build_character_summary_digest,
    compile_party_motivational_hooks,
    compute_lifepath_skill_progression,
    evaluate_educational_advancement_roll,
    extract_character_lifepath_anchors,
    format_character_compact_index_line,
    generate_npc_profile,
    get_campaign_default_gm_docs,
    get_campaign_player_setting_guardrails,
    get_embedded_campaign_config,
    normalize_character_sheet_record,
    seed_or_update_world_ledger,
)
from satya_py.schema import CharacterSheetRecordDict

__all__ = [
    "CharacterSheetRecordDict",
    "audit_canonical_lifepath_character",
    "build_character_equipment_digest",
    "build_character_status_digest",
    "build_character_summary_digest",
    "compile_party_motivational_hooks",
    "compute_lifepath_skill_progression",
    "evaluate_educational_advancement_roll",
    "extract_character_lifepath_anchors",
    "format_character_compact_index_line",
    "generate_npc_profile",
    "get_campaign_default_gm_docs",
    "get_campaign_player_setting_guardrails",
    "get_embedded_campaign_config",
    "normalize_character_sheet_record",
    "seed_or_update_world_ledger",
]
