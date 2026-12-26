"""Campaign lifepaths, motivational hooks, NPC generation, campaign packs & world ledgers backed by Rust."""

from __future__ import annotations

from satya_py._loader import ensure_extension_loaded

ensure_extension_loaded("_campaign")
ensure_extension_loaded("_core")

from satya_py._campaign import (  # noqa: E402
    classify_lore_visibility_tier,
    compile_party_motivational_hooks,
    extract_character_lifepath_anchors,
    find_starter_npc_entry,
    generate_npc_profile,
    get_campaign_default_gm_docs,
    get_campaign_player_setting_guardrails,
    get_campaign_setting_hint,
    get_embedded_campaign_config,
    get_lore_visibility_markers,
    load_starter_npc_entries,
    resolve_awakened_faction_id,
    seed_or_update_world_ledger,
)
from satya_py._core import (  # noqa: E402
    audit_canonical_lifepath_character,
    build_character_equipment_digest,
    build_character_status_digest,
    build_character_summary_digest,
    compute_lifepath_skill_progression,
    evaluate_educational_advancement_roll,
    format_character_compact_index_line,
    normalize_character_sheet_record,
)
from satya_py.schema import CharacterSheetRecordDict  # noqa: E402

__all__ = [
    "CharacterSheetRecordDict",
    "audit_canonical_lifepath_character",
    "build_character_equipment_digest",
    "build_character_status_digest",
    "build_character_summary_digest",
    "classify_lore_visibility_tier",
    "compile_party_motivational_hooks",
    "compute_lifepath_skill_progression",
    "evaluate_educational_advancement_roll",
    "extract_character_lifepath_anchors",
    "find_starter_npc_entry",
    "format_character_compact_index_line",
    "generate_npc_profile",
    "get_campaign_default_gm_docs",
    "get_campaign_player_setting_guardrails",
    "get_campaign_setting_hint",
    "get_embedded_campaign_config",
    "get_lore_visibility_markers",
    "load_starter_npc_entries",
    "normalize_character_sheet_record",
    "resolve_awakened_faction_id",
    "seed_or_update_world_ledger",
]
