"""Awakened AI substrates, L0/L1 cages, conspiracies, polycrisis & tradecraft backed by Rust (`satya_py._campaign`)."""

from __future__ import annotations

from satya_py._loader import ensure_extension_loaded

ensure_extension_loaded("_campaign")

from satya_py._campaign import (  # noqa: E402
    default_polycrisis_district_state,
    derive_dissenter_or_proxy_hook,
    evaluate_affective_vector_clamping,
    evaluate_ambiguous_sentience_read,
    evaluate_cage_or_hunter_ai,
    evaluate_four_bloc_political_economy,
    evaluate_polycrisis_grid_step,
    evaluate_substrate_condition_impact,
    evaluate_synthetic_substrate_action,
    evaluate_tradecraft_channel,
    seed_or_update_conspiracy_ledger,
    seed_synthetic_substrate_state,
)

__all__ = [
    "default_polycrisis_district_state",
    "derive_dissenter_or_proxy_hook",
    "evaluate_affective_vector_clamping",
    "evaluate_ambiguous_sentience_read",
    "evaluate_cage_or_hunter_ai",
    "evaluate_four_bloc_political_economy",
    "evaluate_polycrisis_grid_step",
    "evaluate_substrate_condition_impact",
    "evaluate_synthetic_substrate_action",
    "evaluate_tradecraft_channel",
    "seed_or_update_conspiracy_ledger",
    "seed_synthetic_substrate_state",
]
