"""Combat Tactical Triad, Count-Up Tick OODA, trauma, and gear helpers backed by Rust (`satya_py._core`)."""

from __future__ import annotations

from collections.abc import Mapping
from typing import Any, TypedDict, cast

from satya_py._loader import ensure_extension_loaded

ensure_extension_loaded("_core")

from satya_py._core import (  # noqa: E402
    TacticalPoolEnvelope,
    TacticalTriadEvaluation,
    build_martial_style,
    compute_character_tactical_envelope as _rust_compute_character_tactical_envelope,
    compute_effective_melee_reach,
    compute_ooda_reset_pivot_ticks,
    compute_starting_tick,
    compute_tactical_pool,
    compute_tactical_pool_envelope,
    evaluate_combat_technique_triad,
    evaluate_custom_style_access,
    evaluate_health_fatigue_and_bleed,
    evaluate_movement_and_encumbrance,
    evaluate_ranged_recoil_and_suppression,
    evaluate_tactical_triad_contest,
    evaluate_tactical_triad_from_dict,
    evaluate_technique_skill_access,
    evaluate_two_component_action_cost,
    list_combat_techniques,
    list_martial_styles,
    resolve_canonical_armor_impact,
    resolve_hit_location_d20,
    resolve_melee_engagement_beat,
    resolve_melee_wound,
)


class TacticalPoolDict(TypedDict):
    """Plain dictionary projection of Rust `TacticalPoolEnvelope`."""

    d_cog: int
    ooda_init: int
    combat_readiness_c: int
    p_base: int
    p_eff: int
    neutral_baseline_b: int
    tempo_cap: int
    control_cap: int
    force_cap: int
    mastery_overflow: int
    power_pow: float
    momentum_mass_factor_mmf: float
    fatigue_threshold_ft: int
    action_time_factor: float
    morale_state: str
    min_force_required: int
    max_control_allowed: int
    max_force_allowed: int
    force_must_not_exceed_control: bool
    height_reach_edge: int
    unarmed_reach_index: int


class CharacterTacticalEnvelope(TypedDict):
    """Compact tactical envelope and initial tick summary for character sheets."""

    p_base: int
    p_eff: int
    neutral_baseline: int
    max_tempo: int
    max_control: int
    max_force: int
    ooda: int
    starting_tick: int


def compute_tactical_pool_dict(
    spd: int = 10,
    for_stat: int = 10,
    dex: int = 10,
    kin: int = 10,
    sig: int = 10,
    ins: int = 10,
    itu: int = 10,
    dis: int = 10,
    fit: int = 10,
    mass_kg: float = 70.0,
    skill_c: int = 10,
    skill_n: int = 3,
    is_ranged: bool = False,
    fatigue_level: int = 0,
    wound_shock_index: int = 0,
    leg_wound_penalty: int = 0,
    arm_head_wound_penalty: int = 0,
    torso_shoulder_wound_penalty: int = 0,
    morale_state: str = "steady",
    ana: int = 10,
    cre: int = 10,
    foc: int = 10,
    hgt_m: float = 1.75,
) -> TacticalPoolDict:
    """Compute a Satya Tactical Pool Envelope via Rust and return a plain dictionary."""
    env = compute_tactical_pool(
        spd=spd,
        for_stat=for_stat,
        dex=dex,
        kin=kin,
        sig=sig,
        ins=ins,
        itu=itu,
        dis=dis,
        fit=fit,
        mass_kg=mass_kg,
        skill_c=skill_c,
        skill_n=skill_n,
        is_ranged=is_ranged,
        fatigue_level=fatigue_level,
        wound_shock_index=wound_shock_index,
        leg_wound_penalty=leg_wound_penalty,
        arm_head_wound_penalty=arm_head_wound_penalty,
        torso_shoulder_wound_penalty=torso_shoulder_wound_penalty,
        morale_state=morale_state,
        ana=ana,
        cre=cre,
        foc=foc,
        hgt_m=hgt_m,
    )
    return cast(TacticalPoolDict, env.to_dict())


def compute_character_tactical_envelope(
    char_sheet: Mapping[str, Any],
) -> CharacterTacticalEnvelope:
    """Compute a normalized character sheet's Satya Tactical Pool and OODA `starting_tick` via Rust."""
    return cast(
        CharacterTacticalEnvelope,
        _rust_compute_character_tactical_envelope(char_sheet),
    )


__all__ = [
    "CharacterTacticalEnvelope",
    "TacticalPoolDict",
    "TacticalPoolEnvelope",
    "TacticalTriadEvaluation",
    "build_martial_style",
    "compute_character_tactical_envelope",
    "compute_effective_melee_reach",
    "compute_ooda_reset_pivot_ticks",
    "compute_starting_tick",
    "compute_tactical_pool",
    "compute_tactical_pool_dict",
    "compute_tactical_pool_envelope",
    "evaluate_combat_technique_triad",
    "evaluate_custom_style_access",
    "evaluate_health_fatigue_and_bleed",
    "evaluate_movement_and_encumbrance",
    "evaluate_ranged_recoil_and_suppression",
    "evaluate_tactical_triad_contest",
    "evaluate_tactical_triad_from_dict",
    "evaluate_technique_skill_access",
    "evaluate_two_component_action_cost",
    "list_combat_techniques",
    "list_martial_styles",
    "resolve_canonical_armor_impact",
    "resolve_hit_location_d20",
    "resolve_melee_engagement_beat",
    "resolve_melee_wound",
]
