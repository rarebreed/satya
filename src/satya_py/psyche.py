"""9-axis Psyche, social combat, cognitive dissonance & morale resolution backed by Rust (`satya_py._core`)."""

from __future__ import annotations

from satya_py._loader import ensure_extension_loaded

ensure_extension_loaded("_core")

from satya_py._core import (  # noqa: E402
    apply_psyche_drift_mark,
    compute_lifepath_socioeconomic_profile,
    compute_social_dissonance_check,
    evaluate_combat_morale_roll,
    evaluate_combat_motivation,
    evaluate_conviction_surge,
    evaluate_emotional_trigger,
    evaluate_empathy_read,
    evaluate_psyche_friction_check,
    evaluate_social_exchange,
    evaluate_social_standing_leverage,
    list_psyche_trait_descriptors,
    resolve_cognitive_dissonance,
)

__all__ = [
    "apply_psyche_drift_mark",
    "compute_lifepath_socioeconomic_profile",
    "compute_social_dissonance_check",
    "evaluate_combat_morale_roll",
    "evaluate_combat_motivation",
    "evaluate_conviction_surge",
    "evaluate_emotional_trigger",
    "evaluate_empathy_read",
    "evaluate_psyche_friction_check",
    "evaluate_social_exchange",
    "evaluate_social_standing_leverage",
    "list_psyche_trait_descriptors",
    "resolve_cognitive_dissonance",
]
