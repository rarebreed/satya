"""Static HTML Rules Book generator and Python/Marimo helper bridge for `docs/ttrpg/`.

Can use the compiled Rust `satya_py` PyO3 extension when installed, and includes a 100%
compatible pure-Python fallback so Marimo notebooks (`notebooks/satya_rules_book.py`) and
`python -m satya_ml.build_rules_book` work in any environment.
"""

from __future__ import annotations

import html
import json
import math
from pathlib import Path
import re
from typing import TYPE_CHECKING, Any, Final

if TYPE_CHECKING:
    from satya_py.combat import TacticalPoolDict
    from satya_py.dice import CascadeOutcomeDict

_dice_compute_stats: Any = None
_dice_paired_list_signed_margin_pmfs: Any = None


def using_satya_py_backend() -> bool:
    """Return True when the native ``satya_py`` extension is loaded."""
    return _satya_py is not None


try:
    from satya_ml.dice_probabilities import (
        compute_stats as _dice_compute_stats,
        paired_list_signed_margin_pmfs as _dice_paired_list_signed_margin_pmfs,
        using_satya_py_backend,
    )
except ImportError:
    pass

try:
    import satya_py as _satya_py
except ImportError:
    _satya_py = None  # type: ignore[assignment]

BOOK_CHAPTER_SPECS: list[dict[str, str]] = [
    {
        "chapter_id": "design_philosophy",
        "part": "Part I: Foundation & Mathematical Calibration",
        "title": "An RPG for a More Civilized Age: Design Philosophy",
        "relative_path": "01-foundation/design_philosophy.md",
        "description": "Origins of Satya, realism vs. escapism, and how Satya solves 17 structural flaws of traditional RPG systems.",
    },
    {
        "chapter_id": "notation_glossary",
        "part": "Part I: Foundation & Mathematical Calibration",
        "title": "Mathematical Notation, Variables & Formula Glossary",
        "relative_path": "01-foundation/mathematical_notation_glossary.md",
        "description": "Canonical reference for every mathematical variable, subscript (_P, _GM, _n, _eff), dice/cascade symbol (TN_P, TN_GM, delta_over, delta_under, Delta M), attribute abbreviation, OODA/Action Clock metric, and Tactical Triad formula.",
    },
    {
        "chapter_id": "probability",
        "part": "Part I: Foundation & Mathematical Calibration",
        "title": "Probability & Calibration of the Cascading Dice Mechanic",
        "relative_path": "01-foundation/probability_and_calibration.md",
        "description": "Mathematical foundation, distribution topology (skewness, modality, tail behavior), scale invariance across K, avoiding the Skilled Botch Paradox, and the 1-Pair Tiered GM Resistance Rule.",
    },
    {
        "chapter_id": "tasks",
        "part": "Part II: Core Mechanics, Task Resolution & Action Economy",
        "title": "2d20xN Cascade Engine & Task Resolution",
        "relative_path": "02-core-mechanics/cascading_d20_and_tasks.md",
        "description": "Canonical 2d20xN cascade dice mechanic, TN_eff = 31 - C + Delta_ext, carry modes, signed outcome tiers, 5-step Task Pipeline, Tool Tiers, Gate Classifications, and Extended Project Clocks.",
    },
    {
        "chapter_id": "task_requirements_catalog",
        "part": "Part II: Core Mechanics, Task Resolution & Action Economy",
        "title": "Master Task Requirements Catalog",
        "relative_path": "02-core-mechanics/task_requirements_catalog.md",
        "description": "Reference tables mapping physical, technical, investigative, medical, and social tasks to Governing Skills, Characteristic Triads, Gate Classifications, Tool Tiers, and Time Scales.",
    },
    {
        "chapter_id": "action_economy",
        "part": "Part II: Core Mechanics, Task Resolution & Action Economy",
        "title": "Action Economy, OODA Loop & Time Scales",
        "relative_path": "02-core-mechanics/action_economy_and_ooda.md",
        "description": "Temporal calibration (4 ticks = 1s, 240 ticks = 1 min), Full OODA Loop & Quick Thinking (D_cog), Count-Up Clock mechanics, Base TC tables, action_time_factor, and the Observe clock bridge.",
    },
    {
        "chapter_id": "stealth_and_awareness",
        "part": "Part II: Core Mechanics, Task Resolution & Action Economy",
        "title": "Stealth, Passive Awareness, Observation & Investigation",
        "relative_path": "02-core-mechanics/stealth_awareness_and_investigation.md",
        "description": "Passive Awareness (0 Ticks, AWR) vs. Active Observation (6 Ticks, 6-sense isolation), Attention States & Watch Fatigue, 4-stage Alertness Ladder, Acoustic/Thermal/RF/Social Stealth, Tail Craft (SDR), and Forensic Trace Decay.",
    },
    {
        "chapter_id": "characteristics",
        "part": "Part III: Character Architecture, Skills, Lifepaths & Economy",
        "title": "Characteristics, Senses, Psyche & Aptitudes",
        "relative_path": "03-character/characteristics_and_aptitudes.md",
        "description": "Physical, Mental, Social, Sensory, and 9 Psyche (EGO, SLF, OPN, BLG, EXT, CNF, AGG, TRS, CPS) characteristics on the 1-20 Controlling Scale, derived metrics, and domain Aptitudes (A in [-2, +3]).",
    },
    {
        "chapter_id": "skills_and_trees",
        "part": "Part III: Character Architecture, Skills, Lifepaths & Economy",
        "title": "Skill System & Hierarchical Skill Trees (Trees 1-4)",
        "relative_path": "03-character/skills_and_trees.md",
        "description": "Talents (TAL) vs. Physical (PHY), Knowledge (KNO), and Hybrid (PHY/KNO) skills, Multi-Category taxonomy, [Access] restriction tiers, and Hierarchical Skill Trees 1-4.",
    },
    {
        "chapter_id": "skills_trees_tactical_and_social",
        "part": "Part III: Character Architecture, Skills, Lifepaths & Economy",
        "title": "Hierarchical Skill Trees (Trees 5-8: Combat, Vehicles, Social & Tradecraft)",
        "relative_path": "03-character/skills_trees_tactical_and_social.md",
        "description": "Hierarchical Skill Trees 5-8: Close-Quarters & Ranged Combat, Vehicles & Piloting, Social & Psychological Manipulation, and Tradecraft, Intelligence & Survival.",
    },
    {
        "chapter_id": "lifepaths_and_economy",
        "part": "Part III: Character Architecture, Skills, Lifepaths & Economy",
        "title": "Lifepath Character Creation, Socioeconomic Upkeep, Contacts, Cover & Heat",
        "relative_path": "03-character/lifepaths_and_economy.md",
        "description": "Chronological Lifepath education & 14 career tracks (Ages 0-18+), DIS + Mental + APT advancement rolls, Socioeconomic Tier (SQM 1-10) upkeep, Black-Market [Access] gates, Operational Heat, Contacts & Favors, Cover Identities, and Safehouses.",
    },
    {
        "chapter_id": "lifepath_events_hobbies_and_factions",
        "part": "Part III: Character Architecture, Skills, Lifepaths & Economy",
        "title": "Lifepath Hobbies, Formative Life Events, Faction Templates & Walkthroughs",
        "relative_path": "03-character/lifepath_events_hobbies_and_factions.md",
        "description": "12 Personal Hobbies/Clubs (Experience SP), 2d20 Formative Life Events Table, 5 Awakened Faction Psyche & Lifepath Templates (TRS/CPS), and 4 Worked Walkthroughs.",
    },
    {
        "chapter_id": "psyche_and_social",
        "part": "Part IV: Psyche, Morale & Social Combat",
        "title": "Psyche, Morale & Social Combat",
        "relative_path": "04-psyche-and-social/psyche_morale_and_social_combat.md",
        "description": "Acting against Psyche (DIS Friction Checks & Trait Drift), Conviction Surges, Psychological Drives (Harm:Other vs. Self:Protect), the 5 Morale Conditions, and Social Combat (Cognitive Dissonance).",
    },
    {
        "chapter_id": "tactical_triad",
        "part": "Part V: Combat Architecture, Close Quarters & Firefights",
        "title": "Combat Architecture, Tactical Triad & Pools",
        "relative_path": "05-combat/tactical_triad_and_pools.md",
        "description": "Combat philosophy, anatomical trauma over Hit Points, Count-Up Action Clock overview, and the Envelope & Fill Tactical Pool Architecture (P_base = C_combat + 3N) across Tempo, Control, and Force.",
    },
    {
        "chapter_id": "melee_combat",
        "part": "Part V: Combat Architecture, Close Quarters & Firefights",
        "title": "Melee Combat, Close-Quarters Tactics & The Tactical Triad",
        "relative_path": "05-combat/melee_combat.md",
        "description": "Close-quarters anatomy, the Tactical Triad (Tempo, Control, Force), Guard & Seizing the Initiative, Root vs. throws, and Viktor vs. Elena walkthrough.",
    },
    {
        "chapter_id": "firearms_and_ballistics",
        "part": "Part V: Combat Architecture, Close Quarters & Firefights",
        "title": "Firearm Engineering & Internal/External/Terminal Ballistics",
        "relative_path": "05-combat/firearms_and_ballistics.md",
        "description": "Granular ammunition & cartridge physics (E_k = m*v^2/2000), terminal wound channel indices (I_KE + I_cal + W_yaw), firearm action mechanisms, mass/CoG/OAL handling, and barrel dynamics.",
    },
    {
        "chapter_id": "ranged_combat_and_armor",
        "part": "Part V: Combat Architecture, Close Quarters & Firefights",
        "title": "Ranged Combat, Suppression, Armor & Weapon Reliability",
        "relative_path": "05-combat/ranged_combat_and_armor.md",
        "description": "Ranged fire modes & Recoil Ratings (R), Suppression vs. Morale, Armor Penetration (PR) vs. Behind-Armor Blunt Trauma (BABT), Weapon Reliability (Rel) & Malfunctions, and firefight walkthroughs.",
    },
    {
        "chapter_id": "arsenal_and_explosives",
        "part": "Part V: Combat Architecture, Close Quarters & Firefights",
        "title": "Expanded Arsenal, Explosives, Breaching & Tactical Gear",
        "relative_path": "05-combat/arsenal_explosives_and_tactical_gear.md",
        "description": "Six extra calibers (.22 LR to .300 BLK), 10 expanded firearms (#13-#22 through .338 Lapua & .50 BMG), 5 specialty 12-Gauge shells, bows/crossbows & less-lethal systems, explosives/blast overpressure (1.5x indoor reflection), breaching vs. MaterialClass PR, and optics/gear.",
    },
    {
        "chapter_id": "health_and_trauma",
        "part": "Part VI: Health, Trauma, Movement, Vehicles & Survival",
        "title": "Health, Anatomical Trauma, Fatigue & Mental Conditions",
        "relative_path": "06-health-and-survival/health_and_trauma.md",
        "description": "1d20 Hit Locations & Called Shots, Fatigue, Structural Wounds, Broken Bones, Hemorrhaging & Blood Volume, Wound Shock, Status Effects, and Mental Trauma.",
    },
    {
        "chapter_id": "movement_and_vehicles",
        "part": "Part VI: Health, Trauma, Movement, Vehicles & Survival",
        "title": "Movement, Encumbrance & Vehicles",
        "relative_path": "06-health-and-survival/movement_encumbrance_and_vehicles.md",
        "description": "Combat movement gaits (m/tick), overland travel, FOR & MAS Encumbrance tiers, bulk/stowage slots, Vehicles & Chases, 2035 Vehicle Catalog, firing platforms, and component trauma.",
    },
    {
        "chapter_id": "environmental_hazards",
        "part": "Part VI: Health, Trauma, Movement, Vehicles & Survival",
        "title": "Environmental Hazards, Survival & Field Pharmacology",
        "relative_path": "06-health-and-survival/environmental_hazards_and_survival.md",
        "description": "Hydration, Starvation, Cold/Heat (CLO), Sleep, Hypoxia/Vacuum, Toxins, Radiation, Falling, Fire & Smoke, Electricity & EMP, Weather/Diving Pressure, Wound Sepsis, and Field Pharmacology.",
    },
    {
        "chapter_id": "engineering_and_weapon_design",
        "part": "Part VII: Engineering, Robotics, AI Architectures & Electronic Warfare",
        "title": "Engineering, Workshops & Custom Weapon/Armor Design",
        "relative_path": "07-engineering-and-tech/engineering_and_weapon_design.md",
        "description": "4-tier Workshop Facilities (tau_max & Q_mfg ceilings), Project Clocks, Prototype Quirks, Bullet Construction & 17-caliber Custom Firearm Designer (wrapping ballistics.rs), Custom Melee/Shields, and Body Armor.",
    },
    {
        "chapter_id": "robotics_and_ai_architecture",
        "part": "Part VII: Engineering, Robotics, AI Architectures & Electronic Warfare",
        "title": "Robotics, Drones, AI 2.0 Architectures & Cyber-Prosthetics",
        "relative_path": "07-engineering-and-tech/robotics_drones_and_ai_architecture.md",
        "description": "Modular Drones/UGVs (6 chassis, 8 modules, battery endurance), Chassis Trauma & EMP, AI 2.0 Architecture Engineering & Verification Debt (bridging SyntheticMetabolicMode), and Clinical Cyber-Prosthetics & Myomer Augmentations.",
    },
    {
        "chapter_id": "electronic_warfare",
        "part": "Part VII: Engineering, Robotics, AI Architectures & Electronic Warfare",
        "title": "Electronic Warfare, 2035 Surveillance, ECM & ECCM",
        "relative_path": "07-engineering-and-tech/electronic_warfare_and_surveillance.md",
        "description": "7-node 2035 Surveillance Stack, 4-phase Network Intrusion & hard Air-Gap rule, 6 ECM & 5 ECCM methods, active RF DF Triangulation paradox, Optical/Fiber RF immunity, AI uplink severing, and Custom EW Hardware Designer.",
    },
]

_LEGACY_CHAPTER_ALIASES: dict[str, str] = {
    "background": "design-philosophy",
    "satya-d20-rules": "tasks",
    "skill-design": "skills-and-trees",
    "social-interactions": "psyche-and-social",
    "combat": "tactical-triad",
    "world-and-equipment-stubs": "ranged-combat-and-armor",
    "stealth-awareness-and-investigation": "stealth-and-awareness",
    "stealth-and-investigation": "stealth-and-awareness",
    "arsenal-explosives-and-tactical-gear": "arsenal-and-explosives",
    "explosives-and-arsenal": "arsenal-and-explosives",
    "movement-and-environment": "movement-and-vehicles",
    "movement-vehicles-and-environment": "movement-and-vehicles",
    "weapon-design": "engineering-and-weapon-design",
    "engineering-design": "engineering-and-weapon-design",
    "custom-weapons": "engineering-and-weapon-design",
    "robotics-drones-and-ai-architecture": "robotics-and-ai-architecture",
    "robotics-and-drones": "robotics-and-ai-architecture",
    "cyber-prosthetics": "robotics-and-ai-architecture",
    "ai-architecture": "robotics-and-ai-architecture",
    "electronic-warfare-and-surveillance": "electronic-warfare",
    "ecm-eccm": "electronic-warfare",
    "ew": "electronic-warfare",
    "surveillance-and-ew": "electronic-warfare",
}


def _default_repo_root() -> Path:
    return Path(__file__).resolve().parent.parent.parent


def extract_markdown_headings(markdown_text: str) -> list[str]:
    """Extract top-level `## ` and `### ` headings outside fenced code blocks."""
    headings: list[str] = []
    in_code = False
    for line in markdown_text.splitlines():
        s = line.strip()
        if s.startswith("```"):
            in_code = not in_code
            continue
        if in_code:
            continue
        if s.startswith("## "):
            headings.append(s[3:].strip())
        elif s.startswith("### "):
            headings.append(s[4:].strip())
    return headings


def load_chapter_markdown_by_id(chapter_id: str, repo_root: Path | None = None) -> str:
    """Load the canonical Markdown for `chapter_id` from `docs/ttrpg/` (or `satya_py`)."""
    raw_norm = chapter_id.strip().lower().replace("_", "-")
    norm = _LEGACY_CHAPTER_ALIASES.get(raw_norm, raw_norm)
    root = repo_root or _default_repo_root()
    for spec in BOOK_CHAPTER_SPECS:
        if spec["chapter_id"].lower().replace("_", "-") == norm:
            path = root / "docs" / "ttrpg" / spec["relative_path"]
            if path.exists():
                return path.read_text(encoding="utf-8")

    if _satya_py is not None:
        try:
            doc = _satya_py.get_rules_chapter(chapter_id)
            if doc is not None:
                return str(doc.markdown)
        except Exception:
            pass

    return f"# Chapter `{chapter_id}` not found"


_SEARCH_STOPWORDS: Final[frozenset[str]] = frozenset(
    {
        "in",
        "on",
        "at",
        "to",
        "of",
        "by",
        "or",
        "an",
        "as",
        "is",
        "it",
        "be",
        "the",
        "and",
        "for",
        "per",
        "with",
        "from",
        "into",
    }
)


def search_rules_book_python(
    query: str,
    max_results: int = 5,
    repo_root: Path | None = None,
) -> list[dict[str, Any]]:
    """Search across all 24 canonical Satya Rules Book chapters and return ranked section dicts."""
    if _satya_py is not None:
        try:
            if len(_satya_py.list_rules_chapters()) == len(BOOK_CHAPTER_SPECS):
                hits = _satya_py.search_rules_book(query, max_results)
                return [
                    {
                        "chapter_id": h.chapter_id,
                        "chapter_title": h.chapter_title,
                        "relative_path": h.relative_path,
                        "section_heading": h.section_heading,
                        "snippet": h.snippet,
                        "score": int(h.score),
                    }
                    for h in hits
                ]
        except Exception:
            pass

    root = repo_root or _default_repo_root()
    q_clean = query.strip().lower()
    tokens = [
        t
        for t in re.split(r"[^a-z0-9_]+", q_clean)
        if len(t) >= 2 and t not in _SEARCH_STOPWORDS
    ]
    results: list[dict[str, Any]] = []

    for spec in BOOK_CHAPTER_SPECS:
        path = root / "docs" / "ttrpg" / spec["relative_path"]
        if not path.exists():
            continue
        md = path.read_text(encoding="utf-8")
        sections = md.split("\n## ")
        for idx, raw_sec in enumerate(sections):
            sec_text = raw_sec.strip() if idx == 0 else f"## {raw_sec}".strip()
            if not sec_text:
                continue
            first_line = sec_text.splitlines()[0].lstrip("#").strip() or spec["title"]
            body_low = sec_text.lower()
            head_low = f"{spec['chapter_id']} {spec['title']} {first_line}".lower()
            score = 0
            if q_clean and q_clean in head_low:
                score += 25
            if q_clean and q_clean in body_low:
                score += 15
            distinct_hits = 0
            for tok in tokens:
                h_cnt = min(head_low.count(tok), 4)
                b_cnt = min(body_low.count(tok), 8)
                if h_cnt > 0 or b_cnt > 0:
                    distinct_hits += 1
                score += h_cnt * 8 + b_cnt * 2
            score += distinct_hits * 12
            if score > 0 or not tokens:
                snippet = sec_text[:700] + ("..." if len(sec_text) > 700 else "")
                results.append(
                    {
                        "chapter_id": spec["chapter_id"],
                        "chapter_title": spec["title"],
                        "relative_path": spec["relative_path"],
                        "section_heading": first_line,
                        "snippet": snippet,
                        "score": max(score, 1),
                    }
                )

    results.sort(key=lambda item: int(item["score"]), reverse=True)
    return results[: max(1, max_results)]


def evaluate_cascade_pairs_python(
    skill_level: int,
    control_c: int,
    internal_mod: int,
    external_mod: int,
    pairs: list[tuple[int, int]],
    carry_mode: str = "markov_step",
    botch_rule: str = "closest_miss",
) -> CascadeOutcomeDict:
    """Evaluate a concrete sequence of `(die_a, die_b)` `2d20` pairs via Rust ``satya_py.dice``."""
    from satya_py.dice import evaluate_cascade_pairs_dict

    return evaluate_cascade_pairs_dict(
        skill_level=skill_level,
        control_c=control_c,
        internal_mod=internal_mod,
        external_mod=external_mod,
        pairs=pairs,
        carry_mode=carry_mode,
        botch_rule=botch_rule,
    )


def compute_tactical_pool_python(
    spd: int = 12,
    for_stat: int = 12,
    dex: int = 13,
    kin: int = 13,
    sig: int = 11,
    ins: int = 12,
    itu: int = 12,
    dis: int = 12,
    fit: int = 12,
    mass_kg: float = 75.0,
    skill_c: int = 14,
    skill_n: int = 4,
    is_ranged: bool = False,
    fatigue_level: int = 0,
    wound_shock_index: int = 0,
    leg_wound_penalty: int = 0,
    arm_head_wound_penalty: int = 0,
    torso_shoulder_wound_penalty: int = 0,
    morale_state: str = "steady",
    ana: int = 12,
    cre: int = 12,
    foc: int = 12,
) -> TacticalPoolDict:
    """Compute the Satya Combat Tactical Pool ('Envelope & Fill') parameters via Rust ``satya_py.combat``."""
    from satya_py.combat import compute_tactical_pool_dict

    return compute_tactical_pool_dict(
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
    )


def evaluate_tactical_triad_python(
    envelope: dict[str, Any],
    base_weapon_tc: int,
    tempo: int,
    control: int,
    force: int,
) -> dict[str, Any]:
    """Validate and score a `(Tempo, Control, Force)` allocation via Rust `satya_py.combat`."""
    from satya_py.combat import evaluate_tactical_triad_from_dict

    return evaluate_tactical_triad_from_dict(
        envelope,
        base_weapon_tc,
        tempo,
        control,
        force,
    )


def render_markdown_to_html_python(markdown_text: str) -> str:
    """Render Satya Rules Book Markdown into safe HTML (using `satya_py` when available)."""
    if _satya_py is not None:
        try:
            return str(_satya_py.render_rules_markdown_to_html(markdown_text))
        except Exception:
            pass

    lines = markdown_text.splitlines()
    out: list[str] = ['<article class="satya-rules-article">']
    i = 0

    def _render_latex(expr: str, display: bool) -> str:
        inner = expr.strip().strip("$").strip()
        if not inner:
            return ""
        text = html.escape(inner)
        text = re.sub(
            r"\\(?:text|mathrm|operatorname)\{([^{}]*)\}",
            r'<span class="math-text">\1</span>',
            text,
        )
        text = re.sub(
            r"\\frac\{([^{}]*)\}\{([^{}]*)\}",
            r'<span class="math-frac"><span class="math-num">\1</span><span class="math-den">\2</span></span>',
            text,
        )
        for cmd, sym in [
            (r"\Delta", "Δ"),
            (r"\delta", "δ"),
            (r"\gamma", "γ"),
            (r"\kappa", "κ"),
            (r"\mu", "μ"),
            (r"\sigma", "σ"),
            (r"\times", "×"),
            (r"\cdot", "·"),
            (r"\pm", "±"),
            (r"\le", "≤"),
            (r"\leq", "≤"),
            (r"\ge", "≥"),
            (r"\geq", "≥"),
            (r"\ne", "≠"),
            (r"\neq", "≠"),
            (r"\approx", "≈"),
            (r"\implies", "⇒"),
            (r"\rightarrow", "→"),
            (r"\to", "→"),
            (r"\leftrightarrow", "↔"),
            (r"\in", "∈"),
            (r"\lfloor", "⌊"),
            (r"\rfloor", "⌋"),
            (r"\dots", "…"),
            (r"\ldots", "…"),
            (r"\quad", " "),
            (r"\qquad", "  "),
            (r"\left", ""),
            (r"\right", ""),
        ]:
            text = text.replace(cmd, sym)
        text = re.sub(r"_\{([^{}]*)\}", r"<sub>\1</sub>", text)
        text = re.sub(r"_([A-Za-z0-9])", r"<sub>\1</sub>", text)
        text = re.sub(r"\^\{([^{}]*)\}", r"<sup>\1</sup>", text)
        text = re.sub(r"\^([A-Za-z0-9+-])", r"<sup>\1</sup>", text)
        if display:
            return f'<div class="rules-math-block" role="math">{text}</div>'
        return f'<span class="rules-math-inline" role="math">{text}</span>'

    _IMAGE_LAYOUT_MAP = {
        "quarter": "quarter",
        "quarter-left": "quarter-left",
        "float-left": "quarter-left",
        "quarter-right": "quarter-right",
        "float-right": "quarter-right",
        "column": "column",
        "tall": "column",
        "half": "half",
        "half-top": "half-top",
        "half-bottom": "half-bottom",
        "full": "full",
        "full-page": "full",
        "spread": "spread",
        "double-spread": "spread",
    }

    def _split_img_url_and_layout(url: str) -> tuple[str, str | None]:
        trimmed = html.unescape(url).strip()
        if "#" in trimmed:
            base, frag = trimmed.split("#", 1)
            layout = _IMAGE_LAYOUT_MAP.get(frag.strip().lower())
            if layout is not None:
                return base.rstrip(), layout
        return trimmed, None

    def _is_safe_book_url(raw_url: str, *, allow_raster_data: bool = False) -> bool:
        decoded = html.unescape(str(raw_url or "")).strip()
        if not decoded:
            return False
        if any(ord(ch) < 32 for ch in decoded):
            return False
        low = decoded.lower()
        if allow_raster_data and re.match(r"^data:image/(?:png|jpe?g|webp);base64,[a-z0-9+/=]+$", low):
            return True
        if decoded.startswith(("/", "#")) or not re.match(r"^[a-zA-Z][a-zA-Z0-9+.-]*:", decoded):
            return True
        return low.startswith(("https://", "http://"))

    def _resolve_img_src(url: str) -> str:
        trimmed = html.unescape(url).strip()
        if not _is_safe_book_url(trimmed, allow_raster_data=True):
            return ""
        if trimmed.startswith("../../assets/"):
            return "/docs-assets/" + trimmed[len("../../assets/"):]
        return trimmed

    def _resolve_img_with_layout(url: str) -> tuple[str, str | None]:
        base, layout = _split_img_url_and_layout(url)
        return _resolve_img_src(base), layout

    def _inline_img_repl(match: re.Match[str]) -> str:
        src_val, layout = _resolve_img_with_layout(match.group(2))
        if not src_val:
            return html.escape(match.group(1), quote=True)
        cls = f"rules-image rules-image--{layout}" if layout else "rules-image"
        return (
            f'<img class="{cls}" src="{html.escape(src_val, quote=True)}" '
            f'alt="{match.group(1)}" loading="lazy"/>'
        )

    def _replace_markdown_links(escaped_line: str) -> str:
        """Replace `[label](url)` and `[label](url \"title\")` in HTML-escaped text."""
        n = len(escaped_line)
        chunks: list[str] = []
        pos = 0
        while pos < n:
            idx = escaped_line.find("[", pos)
            if idx == -1 or (idx > 0 and escaped_line[idx - 1] == "!"):
                if idx == -1:
                    chunks.append(escaped_line[pos:])
                    break
                chunks.append(escaped_line[pos : idx + 1])
                pos = idx + 1
                continue

            depth = 0
            b_idx = -1
            for j in range(idx, n):
                ch = escaped_line[j]
                if ch == "[":
                    depth += 1
                elif ch == "]":
                    depth -= 1
                    if depth == 0:
                        b_idx = j
                        break
            if b_idx == -1 or b_idx + 1 >= n or escaped_line[b_idx + 1] != "(":
                chunks.append(escaped_line[pos : idx + 1])
                pos = idx + 1
                continue

            paren_depth = 1
            in_quotes = False
            p_idx = -1
            k = b_idx + 2
            while k < n:
                if escaped_line.startswith("&quot;", k):
                    in_quotes = not in_quotes
                    k += 6
                    continue
                ch = escaped_line[k]
                if not in_quotes:
                    if ch == "(":
                        paren_depth += 1
                    elif ch == ")":
                        paren_depth -= 1
                        if paren_depth == 0:
                            p_idx = k
                            break
                k += 1

            if p_idx == -1:
                chunks.append(escaped_line[pos : idx + 1])
                pos = idx + 1
                continue

            label = escaped_line[idx + 1 : b_idx]
            raw_target = escaped_line[b_idx + 2 : p_idx].strip()
            href = raw_target
            title_attr = ""
            if raw_target.endswith("&quot;"):
                without_end = raw_target[:-6]
                q_start = without_end.find("&quot;")
                if q_start != -1:
                    before = without_end[:q_start].rstrip()
                    if before and len(before) < q_start:
                        href = before
                        title_val = without_end[q_start + 6 :]
                        title_attr = f' title="{title_val}"'

            chunks.append(escaped_line[pos:idx])
            if _is_safe_book_url(href):
                chunks.append(f'<a href="{href}"{title_attr} class="rules-link">{label}</a>')
            else:
                chunks.append(label)
            pos = p_idx + 1
        return "".join(chunks)

    def _inline(text: str) -> str:
        esc = html.escape(text)
        esc = re.sub(r"`([^`]+)`", r'<code class="rules-inline-code">\1</code>', esc)
        esc = re.sub(
            r"\$\$([^$]+)\$\$",
            lambda m: _render_latex(html.unescape(m.group(1)), True),
            esc,
        )
        esc = re.sub(
            r"\$([^\s$][^$]*?[^\s$]|[A-Za-z0-9])\$(?![0-9])",
            lambda m: _render_latex(html.unescape(m.group(1)), False),
            esc,
        )
        esc = re.sub(r"\*\*([^*]+)\*\*", r"<strong>\1</strong>", esc)
        esc = re.sub(r"\*([^*]+)\*", r"<em>\1</em>", esc)
        esc = re.sub(r"!\[([^\]]*)\]\(([^)]+)\)", _inline_img_repl, esc)
        esc = _replace_markdown_links(esc)
        return esc

    def _is_ordered_line(txt: str) -> str | None:
        m = re.match(r"^(\d+)\.\s+(.*)$", txt)
        return m.group(2) if m else None

    def _render_table(block_lines: list[str], idx: int) -> int:
        t_rows: list[str] = []
        while idx < len(block_lines) and block_lines[idx].strip().startswith("|") and block_lines[idx].strip().endswith("|"):
            t_rows.append(block_lines[idx].strip())
            idx += 1
        out.append('<div class="rules-table-wrap"><table class="rules-table">')
        header_emitted = False
        for r_str in t_rows:
            cells = [c.strip() for c in r_str.strip("|").split("|")]
            if all(c and all(ch in "-: " for ch in c) for c in cells):
                continue
            if not header_emitted:
                out.append(
                    "<thead><tr>"
                    + "".join(f"<th>{_inline(c)}</th>" for c in cells)
                    + "</tr></thead><tbody>"
                )
                header_emitted = True
            else:
                out.append("<tr>" + "".join(f"<td>{_inline(c)}</td>" for c in cells) + "</tr>")
        if header_emitted:
            out.append("</tbody>")
        out.append("</table></div>")
        return idx

    _CALLOUT_TAGS: tuple[tuple[str, str, str, str], ...] = (
        ("[!NOTE]", "blockquote", "rules-alert rules-alert-note", "NOTE"),
        ("[!TIP]", "blockquote", "rules-alert rules-alert-tip", "TIP"),
        ("[!IMPORTANT]", "blockquote", "rules-alert rules-alert-important", "IMPORTANT"),
        ("[!WARNING]", "blockquote", "rules-alert rules-alert-warning", "WARNING"),
        ("[!CAUTION]", "blockquote", "rules-alert rules-alert-caution", "CAUTION"),
        ("[!SIDEBAR]", "aside", "rules-alert rules-sidebar", "SIDEBAR"),
        ("[!EXAMPLE]", "aside", "rules-alert rules-example", "AT THE TABLE"),
        ("[!DOSSIER]", "aside", "rules-alert rules-dossier", "FIELD DOSSIER"),
        ("[!LORE]", "aside", "rules-alert rules-dossier", "FIELD DOSSIER"),
        ("[!STATBLOCK]", "aside", "rules-alert rules-statblock", "SPECIFICATION"),
    )

    def _parse_callout(first_line: str) -> tuple[str, str, str | None, int]:
        ft = first_line.strip()
        ft_low = ft.lower()
        for prefix, tag, cls, default_lbl in _CALLOUT_TAGS:
            p_low = prefix.lower()
            if ft_low.startswith(p_low) and (len(ft) == len(prefix) or ft[len(prefix)].isspace()):
                custom = ft[len(prefix):].strip()
                return tag, cls, (custom if custom else default_lbl), 1
        return "blockquote", "rules-blockquote", None, 0

    def _render_callout_body(q_lines: list[str]) -> None:
        q = 0
        while q < len(q_lines):
            qt = q_lines[q].strip()
            if not qt:
                q += 1
                continue
            if qt in {"---", "***"}:
                out.append('<hr class="rules-divider"/>')
                q += 1
                continue
            if qt.startswith("$$"):
                m_buf = [qt]
                if not qt.endswith("$$") or len(qt) == 2:
                    q += 1
                    while q < len(q_lines):
                        m_buf.append(q_lines[q].strip())
                        if q_lines[q].strip().endswith("$$"):
                            break
                        q += 1
                q += 1
                out.append(_render_latex("\n".join(m_buf), True))
                continue
            if qt.startswith(("#### ", "### ", "## ")):
                h_txt = qt.split(" ", 1)[1].strip()
                out.append(f'<h4 class="rules-callout-heading">{_inline(h_txt)}</h4>')
                q += 1
                continue
            if qt.startswith("|") and qt.endswith("|"):
                q = _render_table(q_lines, q)
                continue
            if qt.startswith("- ") or qt.startswith("* "):
                out.append('<ul class="rules-list">')
                while q < len(q_lines) and (q_lines[q].strip().startswith("- ") or q_lines[q].strip().startswith("* ")):
                    out.append(f"<li>{_inline(q_lines[q].strip()[2:])}</li>")
                    q += 1
                out.append("</ul>")
                continue
            if _is_ordered_line(qt) is not None:
                out.append('<ol class="rules-list rules-list-ordered">')
                while q < len(q_lines):
                    rest = _is_ordered_line(q_lines[q].strip())
                    if rest is not None:
                        out.append(f"<li>{_inline(rest)}</li>")
                        q += 1
                    else:
                        break
                out.append("</ol>")
                continue
            p_buf: list[str] = []
            while q < len(q_lines):
                pt = q_lines[q].strip()
                if (
                    not pt
                    or pt in {"---", "***"}
                    or pt.startswith(("#", "$$", "- ", "* "))
                    or (pt.startswith("|") and pt.endswith("|"))
                    or _is_ordered_line(pt) is not None
                ):
                    break
                p_buf.append(pt)
                q += 1
            if p_buf:
                out.append(f"<p>{_inline(' '.join(p_buf))}</p>")

    while i < len(lines):
        s = lines[i].strip()
        if not s:
            i += 1
            continue
        if s.lower() == "<!-- pagebreak -->":
            out.append('<div class="rules-page-break" data-break="page" aria-hidden="true"></div>')
            i += 1
            continue
        if s.lower() == "<!-- colbreak -->":
            out.append('<div class="rules-col-break" data-break="column" aria-hidden="true"></div>')
            i += 1
            continue
        if s.startswith("$$"):
            math_buf = [s]
            if not s.endswith("$$") or len(s) == 2:
                i += 1
                while i < len(lines):
                    math_buf.append(lines[i].strip())
                    if lines[i].strip().endswith("$$"):
                        break
                    i += 1
            i += 1
            out.append(_render_latex("\n".join(math_buf), True))
            continue
        if s.startswith("```"):
            lang = s[3:].strip()
            i += 1
            buf: list[str] = []
            while i < len(lines) and not lines[i].strip().startswith("```"):
                buf.append(lines[i])
                i += 1
            if i < len(lines):
                i += 1
            if lang == "mermaid":
                nodes_html: list[str] = []
                for m_line in buf:
                    for m_match in re.finditer(r'([A-Za-z0-9_]+)\["([^"]+)"\]', m_line):
                        lbl = (
                            html.escape(m_match.group(2))
                            .replace("\\n", "<br/>")
                            .replace("&lt;br/&gt;", "<br/>")
                            .replace("&lt;br /&gt;", "<br/>")
                            .replace("&lt;br&gt;", "<br/>")
                        )
                        nodes_html.append(
                            f'<div class="mermaid-node"><div class="mermaid-node-body">{lbl}</div></div>'
                        )
                if nodes_html:
                    out.append(
                        '<div class="mermaid rules-mermaid rules-mermaid-lr">'
                        '<div class="mermaid-flow-track mermaid-flow-lr">'
                        + '<div class="mermaid-connector" aria-hidden="true"><span class="mermaid-arrow-glyph">→</span></div>'.join(
                            nodes_html
                        )
                        + "</div></div>"
                    )
                else:
                    out.append(f'<div class="mermaid rules-mermaid">{html.escape(chr(10).join(buf))}</div>')
            else:
                out.append(
                    f'<pre class="rules-code-block"><code class="language-{html.escape(lang)}">'
                    f"{html.escape(chr(10).join(buf))}</code></pre>"
                )
            continue
        if s in {"---", "***"}:
            out.append('<hr class="rules-divider"/>')
            i += 1
            continue
        if s.startswith("#### "):
            out.append(f'<h4 class="rules-h4">{_inline(s[5:])}</h4>')
            i += 1
            continue
        if s.startswith("### "):
            out.append(f'<h3 class="rules-h3">{_inline(s[4:])}</h3>')
            i += 1
            continue
        if s.startswith("## "):
            out.append(f'<h2 class="rules-h2">{_inline(s[3:])}</h2>')
            i += 1
            continue
        if s.startswith("# "):
            out.append(f'<h1 class="rules-h1">{_inline(s[2:])}</h1>')
            i += 1
            continue
        img_match = re.fullmatch(r"!\[([^\]]*)\]\(([^)]+)\)", s)
        if img_match:
            alt_raw, url_raw = img_match.group(1), img_match.group(2)
            resolved_src, layout = _resolve_img_with_layout(url_raw)
            if not resolved_src:
                out.append(f"<p>{_inline(s)}</p>")
                i += 1
                continue
            src_val = html.escape(resolved_src, quote=True)
            alt_esc = html.escape(alt_raw, quote=True)
            fig_cls = f"rules-figure rules-figure--{layout}" if layout else "rules-figure"
            layout_attr = f' data-layout="{layout}"' if layout else ""
            cap_html = (
                f'<figcaption class="rules-figcaption">{_inline(alt_raw.strip())}</figcaption>'
                if alt_raw.strip()
                else ""
            )
            out.append(
                f'<figure class="{fig_cls}"{layout_attr}>'
                f'<img class="rules-image" src="{src_val}" alt="{alt_esc}" loading="lazy"/>'
                f"{cap_html}</figure>"
            )
            i += 1
            continue
        if s.startswith(">"):
            q_lines: list[str] = []
            while i < len(lines) and lines[i].strip().startswith(">"):
                after_gt = lines[i].strip()[1:]
                q_lines.append(after_gt[1:] if after_gt.startswith(" ") else after_gt)
                i += 1
            first_q = q_lines[0] if q_lines else ""
            tag, cls, lbl, body_start = _parse_callout(first_q)
            out.append(f'<{tag} class="{cls}">')
            if lbl is not None:
                out.append(f'<div class="rules-alert-title">{_inline(lbl)}</div>')
            _render_callout_body(q_lines[body_start:])
            out.append(f"</{tag}>")
            continue
        if s.startswith("|") and s.endswith("|"):
            i = _render_table(lines, i)
            continue
        if s.startswith("- ") or s.startswith("* "):
            out.append('<ul class="rules-list">')
            while i < len(lines) and (lines[i].strip().startswith("- ") or lines[i].strip().startswith("* ")):
                out.append(f"<li>{_inline(lines[i].strip()[2:])}</li>")
                i += 1
            out.append("</ul>")
            continue
        if _is_ordered_line(s) is not None:
            out.append('<ol class="rules-list rules-list-ordered">')
            while i < len(lines):
                rest = _is_ordered_line(lines[i].strip())
                if rest is not None:
                    out.append(f"<li>{_inline(rest)}</li>")
                    i += 1
                else:
                    break
            out.append("</ol>")
            continue
        out.append(f"<p>{_inline(s)}</p>")
        i += 1

    out.append("</article>")
    return "\n".join(out)


def _rewrite_chapter_links(rendered_html: str) -> str:
    """Rewrite relative `.md` links in rendered HTML so static book chapters link to `<chapter_id>.html`."""
    mapping = {
        "01-foundation/design_philosophy.md": "design_philosophy.html",
        "../01-foundation/design_philosophy.md": "design_philosophy.html",
        "design_philosophy.md": "design_philosophy.html",
        "01-foundation/mathematical_notation_glossary.md": "notation_glossary.html",
        "../01-foundation/mathematical_notation_glossary.md": "notation_glossary.html",
        "mathematical_notation_glossary.md": "notation_glossary.html",
        "01-foundation/probability_and_calibration.md": "probability.html",
        "../01-foundation/probability_and_calibration.md": "probability.html",
        "probability_and_calibration.md": "probability.html",
        "02-core-mechanics/cascading_d20_and_tasks.md": "tasks.html",
        "../02-core-mechanics/cascading_d20_and_tasks.md": "tasks.html",
        "cascading_d20_and_tasks.md": "tasks.html",
        "02-core-mechanics/task_requirements_catalog.md": "task_requirements_catalog.html",
        "../02-core-mechanics/task_requirements_catalog.md": "task_requirements_catalog.html",
        "task_requirements_catalog.md": "task_requirements_catalog.html",
        "02-core-mechanics/action_economy_and_ooda.md": "action_economy.html",
        "../02-core-mechanics/action_economy_and_ooda.md": "action_economy.html",
        "action_economy_and_ooda.md": "action_economy.html",
        "02-core-mechanics/stealth_awareness_and_investigation.md": "stealth_and_awareness.html",
        "../02-core-mechanics/stealth_awareness_and_investigation.md": "stealth_and_awareness.html",
        "stealth_awareness_and_investigation.md": "stealth_and_awareness.html",
        "03-character/characteristics_and_aptitudes.md": "characteristics.html",
        "../03-character/characteristics_and_aptitudes.md": "characteristics.html",
        "characteristics_and_aptitudes.md": "characteristics.html",
        "03-character/skills_and_trees.md": "skills_and_trees.html",
        "../03-character/skills_and_trees.md": "skills_and_trees.html",
        "skills_and_trees.md": "skills_and_trees.html",
        "03-character/skills_trees_tactical_and_social.md": "skills_trees_tactical_and_social.html",
        "../03-character/skills_trees_tactical_and_social.md": "skills_trees_tactical_and_social.html",
        "skills_trees_tactical_and_social.md": "skills_trees_tactical_and_social.html",
        "03-character/lifepaths_and_economy.md": "lifepaths_and_economy.html",
        "../03-character/lifepaths_and_economy.md": "lifepaths_and_economy.html",
        "lifepaths_and_economy.md": "lifepaths_and_economy.html",
        "03-character/lifepath_events_hobbies_and_factions.md": "lifepath_events_hobbies_and_factions.html",
        "../03-character/lifepath_events_hobbies_and_factions.md": "lifepath_events_hobbies_and_factions.html",
        "lifepath_events_hobbies_and_factions.md": "lifepath_events_hobbies_and_factions.html",
        "04-psyche-and-social/psyche_morale_and_social_combat.md": "psyche_and_social.html",
        "../04-psyche-and-social/psyche_morale_and_social_combat.md": "psyche_and_social.html",
        "psyche_morale_and_social_combat.md": "psyche_and_social.html",
        "05-combat/tactical_triad_and_pools.md": "tactical_triad.html",
        "../05-combat/tactical_triad_and_pools.md": "tactical_triad.html",
        "tactical_triad_and_pools.md": "tactical_triad.html",
        "05-combat/melee_combat.md": "melee_combat.html",
        "../05-combat/melee_combat.md": "melee_combat.html",
        "melee_combat.md": "melee_combat.html",
        "05-combat/firearms_and_ballistics.md": "firearms_and_ballistics.html",
        "../05-combat/firearms_and_ballistics.md": "firearms_and_ballistics.html",
        "firearms_and_ballistics.md": "firearms_and_ballistics.html",
        "05-combat/ranged_combat_and_armor.md": "ranged_combat_and_armor.html",
        "../05-combat/ranged_combat_and_armor.md": "ranged_combat_and_armor.html",
        "ranged_combat_and_armor.md": "ranged_combat_and_armor.html",
        "05-combat/arsenal_explosives_and_tactical_gear.md": "arsenal_and_explosives.html",
        "../05-combat/arsenal_explosives_and_tactical_gear.md": "arsenal_and_explosives.html",
        "arsenal_explosives_and_tactical_gear.md": "arsenal_and_explosives.html",
        "06-health-and-survival/health_and_trauma.md": "health_and_trauma.html",
        "../06-health-and-survival/health_and_trauma.md": "health_and_trauma.html",
        "health_and_trauma.md": "health_and_trauma.html",
        "06-health-and-survival/movement_encumbrance_and_vehicles.md": "movement_and_vehicles.html",
        "../06-health-and-survival/movement_encumbrance_and_vehicles.md": "movement_and_vehicles.html",
        "movement_encumbrance_and_vehicles.md": "movement_and_vehicles.html",
        "06-health-and-survival/environmental_hazards_and_survival.md": "environmental_hazards.html",
        "../06-health-and-survival/environmental_hazards_and_survival.md": "environmental_hazards.html",
        "environmental_hazards_and_survival.md": "environmental_hazards.html",
        "06-health-and-survival/movement_vehicles_and_environment.md": "movement_and_vehicles.html",
        "../06-health-and-survival/movement_vehicles_and_environment.md": "movement_and_vehicles.html",
        "movement_vehicles_and_environment.md": "movement_and_vehicles.html",
        "07-engineering-and-tech/engineering_and_weapon_design.md": "engineering_and_weapon_design.html",
        "../07-engineering-and-tech/engineering_and_weapon_design.md": "engineering_and_weapon_design.html",
        "engineering_and_weapon_design.md": "engineering_and_weapon_design.html",
        "07-engineering-and-tech/robotics_drones_and_ai_architecture.md": "robotics_and_ai_architecture.html",
        "../07-engineering-and-tech/robotics_drones_and_ai_architecture.md": "robotics_and_ai_architecture.html",
        "robotics_drones_and_ai_architecture.md": "robotics_and_ai_architecture.html",
        "07-engineering-and-tech/electronic_warfare_and_surveillance.md": "electronic_warfare.html",
        "../07-engineering-and-tech/electronic_warfare_and_surveillance.md": "electronic_warfare.html",
        "electronic_warfare_and_surveillance.md": "electronic_warfare.html",
    }
    out = rendered_html
    for src, dst in mapping.items():
        out = out.replace(f'href="{src}"', f'href="{dst}"')
        out = out.replace(f'href="{src}#', f'href="{dst}#')
    for ex_src, ex_dst in (
        ("README.md", "index.html"),
        ("01-lifepath-session-zero.md", "01_lifepath_session_zero.html"),
        ("02-cascading-dice-and-tasks.md", "02_cascading_dice_and_tasks.html"),
        ("03-ooda-clock-and-stealth.md", "03_ooda_clock_and_stealth.html"),
        ("04-psyche-morale-and-social-combat.md", "04_psyche_morale_and_social_combat.html"),
        ("05-melee-and-tactical-triad.md", "05_melee_and_tactical_triad.html"),
        ("06-firefights-trauma-and-survival.md", "06_firefights_trauma_and_survival.html"),
        ("07-tradecraft-contacts-cover-and-investigation.md", "07_tradecraft_contacts_cover_and_investigation.html"),
        ("08-engineering-workshops-and-custom-gear.md", "08_engineering_workshops_and_custom_gear.html"),
        ("09-electronic-warfare-and-surveillance.md", "09_electronic_warfare_and_surveillance.html"),
    ):
        for prefix in ("../../ttrpg-examples/", "../ttrpg-examples/"):
            out = out.replace(f'href="{prefix}{ex_src}"', f'href="../ttrpg-examples-book/{ex_dst}"')
            out = out.replace(f'href="{prefix}{ex_src}#', f'href="../ttrpg-examples-book/{ex_dst}#')
    out = out.replace('href="../../ttrpg-examples/', 'href="../ttrpg-examples/')
    out = out.replace('href="../ttrpg-examples/', 'href="../ttrpg-examples/')
    out = out.replace(
        'href="../../campaign/06-essays-and-comparisons/rpg_system_and_setting_comparisons.md',
        'href="../campaign-book/rpg_system_and_setting_comparisons.html',
    )
    out = out.replace(
        'href="../campaign/06-essays-and-comparisons/rpg_system_and_setting_comparisons.md',
        'href="../campaign-book/rpg_system_and_setting_comparisons.html',
    )
    out = out.replace(
        'href="../../campaign/03-minds-and-factions/factions_of_2035.md',
        'href="../campaign-book/factions_of_2035.html',
    )
    out = out.replace(
        'href="../campaign/03-minds-and-factions/factions_of_2035.md',
        'href="../campaign-book/factions_of_2035.html',
    )
    out = out.replace('href="../../campaign/SUMMARY.md', 'href="../campaign-book/index.html')
    out = out.replace('href="../campaign/SUMMARY.md', 'href="../campaign-book/index.html')
    out = out.replace('href="../../campaign/', 'href="../campaign/')
    out = out.replace('src="/docs-assets/', 'src="../assets/')
    out = out.replace('src="../../assets/', 'src="../assets/')
    return out


_INTERACTIVE_WIDGET_HTML = """
<section class="book-interactive-widget">
  <h2>Interactive Satya 2d20xN Cascade &amp; Tactical Pool Calculator</h2>
  <p class="widget-sub">
    Powered by the Satya Four-Factor Cascade formula
    (<code>TN_eff = 31 - C + &Delta;_ext</code>, <code>&delta;_over = +6</code>, <code>&delta;_under = -(6 + &Delta;_int)</code>)
    and the Combat Tactical Pool (<code>P_base = C_combat + 3N</code>).
  </p>
  <div class="widget-grid">
    <div class="widget-panel">
      <h3>1. 2d20xN Cascade Simulator</h3>
      <div class="widget-controls">
        <label>Skill Level (N Pairs: 1..8)
          <input id="bk-n" type="number" min="1" max="8" value="4" onchange="satyaBookRecalc()"/>
        </label>
        <label>Controlling Characteristic (C: 1..20)
          <input id="bk-c" type="number" min="1" max="20" value="11" onchange="satyaBookRecalc()"/>
        </label>
        <label>Internal Mod (&Delta;_int: Fatigue/Shock)
          <input id="bk-dint" type="number" min="-2" max="10" value="2" onchange="satyaBookRecalc()"/>
        </label>
        <label>External Mod (&Delta;_ext: Difficulty/Tools)
          <input id="bk-dext" type="number" min="-6" max="12" value="2" onchange="satyaBookRecalc()"/>
        </label>
      </div>
      <div class="widget-presets">
        <button type="button" onclick="satyaBookLoadPreset(4,11,2,2,'14+11, 8+7, 15+13, 17+12')">Sarah's Lockpick</button>
        <button type="button" onclick="satyaBookLoadPreset(5,16,0,2,'12+10, 9+11, 14+8, 16+9, 11+12')">Elena's Probe</button>
        <button type="button" onclick="satyaBookLoadPreset(4,13,0,3,'15+11, 7+6, 13+10, 18+9')">Viktor's Cleave</button>
        <button type="button" onclick="satyaBookRandomRoll()">Roll Random N&times;2d20</button>
      </div>
      <label class="full-width">Rolled 2d20 Pairs (A+B, comma-separated):
        <input id="bk-pairs" type="text" value="14+11, 8+7, 15+13, 17+12" oninput="satyaBookRecalc()"/>
      </label>
      <div id="bk-cascade-readout" class="widget-readout"></div>
    </div>

    <div class="widget-panel">
      <h3>2. Combat Tactical Pool (Tempo &middot; Control &middot; Force)</h3>
      <div class="widget-controls">
        <label>Combat Readiness C_combat
          <input id="bk-ccombat" type="number" min="1" max="20" value="13" onchange="satyaBookRecalc()"/>
        </label>
        <label>Skill Level N
          <input id="bk-combat-n" type="number" min="1" max="8" value="4" onchange="satyaBookRecalc()"/>
        </label>
        <label>Tempo (T)
          <input id="bk-t" type="number" min="0" max="20" value="9" onchange="satyaBookRecalc()"/>
        </label>
        <label>Control (C)
          <input id="bk-ctrl" type="number" min="0" max="20" value="9" onchange="satyaBookRecalc()"/>
        </label>
        <label>Force (F)
          <input id="bk-f" type="number" min="0" max="20" value="7" onchange="satyaBookRecalc()"/>
        </label>
        <label>Base Weapon TC
          <input id="bk-wtc" type="number" min="4" max="16" value="8" onchange="satyaBookRecalc()"/>
        </label>
      </div>
      <div id="bk-tactical-readout" class="widget-readout"></div>
    </div>
  </div>
</section>
<script>
function satyaBookLoadPreset(n, c, dint, dext, pairs) {
  document.getElementById('bk-n').value = n;
  document.getElementById('bk-c').value = c;
  document.getElementById('bk-dint').value = dint;
  document.getElementById('bk-dext').value = dext;
  document.getElementById('bk-pairs').value = pairs;
  satyaBookRecalc();
}
function satyaBookRandomRoll() {
  const n = Math.max(1, Math.min(8, parseInt(document.getElementById('bk-n').value || '3', 10)));
  const rolls = [];
  for (let i = 0; i < n; i++) {
    const a = Math.floor(Math.random() * 20) + 1;
    const b = Math.floor(Math.random() * 20) + 1;
    rolls.push(a + '+' + b);
  }
  document.getElementById('bk-pairs').value = rolls.join(', ');
  satyaBookRecalc();
}
function satyaBookRecalc() {
  const n = Math.max(1, Math.min(8, parseInt(document.getElementById('bk-n').value || '4', 10)));
  const c = Math.max(1, Math.min(20, parseInt(document.getElementById('bk-c').value || '11', 10)));
  const dint = parseInt(document.getElementById('bk-dint').value || '0', 10);
  const dext = parseInt(document.getElementById('bk-dext').value || '0', 10);
  const tnEff = 31 - c + dext;
  const dOver = 6;
  const dUnder = Math.max(0, 6 + dint);
  const rawPairs = (document.getElementById('bk-pairs').value || '').split(',');
  let carry = 0, succ = 0, botch = 0, minMissTier = 5;
  let rows = [];
  for (let i = 0; i < n; i++) {
    const token = (rawPairs[i] || '11+10').trim().split('+');
    const a = parseInt(token[0] || '11', 10) || 11;
    const b = parseInt(token[1] || '10', 10) || 10;
    const raw = a + b;
    const yn = raw + carry;
    let status = 'Miss';
    let nextCarry = 0;
    if (yn > tnEff) {
      succ += 1;
      minMissTier = 0;
      status = '<strong style="color:#34d399">SUCCESS (+1)</strong>';
      nextCarry = dOver;
    } else if (yn < tnEff) {
      const dist = tnEff - yn;
      minMissTier = Math.min(minMissTier, Math.min(5, Math.floor(dist / 4)));
      if (yn < 2) {
        botch += 1;
        status = '<strong style="color:#fb7185">FLOOR BREACH (&lt;2)</strong>';
      }
      nextCarry = -dUnder;
    } else {
      minMissTier = 0;
      status = 'Exact Tie (0)';
      nextCarry = 0;
    }
    rows.push('<tr><td>#' + (i+1) + '</td><td>' + a + '+' + b + '=' + raw + '</td><td>' + (carry>=0?'+'+carry:carry) + '</td><td><strong>' + yn + '</strong></td><td>' + tnEff + '</td><td>' + status + '</td><td>' + (nextCarry>=0?'+'+nextCarry:nextCarry) + '</td></tr>');
    carry = nextCarry;
  }
  const effBotch = succ === 0 ? minMissTier : botch;
  const margin = succ > 0 ? '+' + succ : String(-effBotch);
  const tier = (succ >= 3 && botch === 0) ? 'EXTRAORDINARY_SUCCESS' : (succ >= 1 && botch === 0) ? 'SUCCESS' : (succ >= 1 && botch >= 1) ? 'PARTIAL_SUCCESS (Complication)' : (effBotch === 0 ? 'CLEAN_FAILURE' : 'CRITICAL_FAILURE');
  document.getElementById('bk-cascade-readout').innerHTML =
    '<div><strong>TN_eff = ' + tnEff + '</strong> | &delta;_over = +' + dOver + ' | &delta;_under = -' + dUnder + ' | <strong>Outcome: ' + tier + ' (Margin ' + margin + ')</strong></div>' +
    '<table class="rules-table" style="margin-top:8px"><thead><tr><th>Pair</th><th>Roll</th><th>Carry In</th><th>Y_n</th><th>TN_eff</th><th>Result</th><th>Carry Out</th></tr></thead><tbody>' + rows.join('') + '</tbody></table>';

  const cCombat = parseInt(document.getElementById('bk-ccombat').value || '13', 10);
  const combatN = parseInt(document.getElementById('bk-combat-n').value || '4', 10);
  const pBase = cCombat + 3 * combatN;
  const bVal = Math.floor(pBase / 3);
  const tVal = parseInt(document.getElementById('bk-t').value || '0', 10);
  const ctrlVal = parseInt(document.getElementById('bk-ctrl').value || '0', 10);
  const fVal = parseInt(document.getElementById('bk-f').value || '0', 10);
  const wTc = parseInt(document.getElementById('bk-wtc').value || '8', 10);
  const sumTcf = tVal + ctrlVal + fVal;
  const effTc = Math.max(3, wTc - Math.floor((tVal - bVal) / 2));
  const impactMult = (fVal / Math.max(1, bVal)).toFixed(2);
  const validBadge = sumTcf <= pBase
    ? '<span style="color:#34d399">VALID (' + sumTcf + ' / ' + pBase + ' pts)</span>'
    : '<span style="color:#fb7185">OVER POOL (' + sumTcf + ' &gt; ' + pBase + ' pts)</span>';
  document.getElementById('bk-tactical-readout').innerHTML =
    '<p><strong>Pool P_base = ' + pBase + '</strong> | Neutral Baseline <strong>B = ' + bVal + '</strong> | Allocation: ' + validBadge + '</p>' +
    '<ul><li><strong>Effective Action Cost (TC)</strong>: <code>' + effTc + ' ticks</code> (Base Weapon TC ' + wTc + ')</li>' +
    '<li><strong>Control Task Bonus</strong>: <code>' + (ctrlVal - bVal >= 0 ? '+' + (ctrlVal - bVal) : (ctrlVal - bVal)) + '</code> vs. Neutral Baseline</li>' +
    '<li><strong>Force Impact Multiplier</strong>: <code>' + impactMult + '&times; POW</code></li></ul>';
}
window.addEventListener('DOMContentLoaded', satyaBookRecalc);
</script>
"""


def _part_index_from_label(part_label: str) -> int:
    if part_label.startswith("Part VII"):
        return 7
    if part_label.startswith("Part VI"):
        return 6
    if part_label.startswith("Part V"):
        return 5
    if part_label.startswith("Part IV"):
        return 4
    if part_label.startswith("Part III"):
        return 3
    if part_label.startswith("Part II"):
        return 2
    return 1


def _wrap_book_page_html(
    title: str,
    active_chapter_id: str,
    body_html: str,
    prev_spec: dict[str, str] | None = None,
    next_spec: dict[str, str] | None = None,
) -> str:
    nav_items: list[str] = [
        f'<a href="index.html" class="book-nav-link {"active" if active_chapter_id == "index" else ""}">'
        "0. Table of Contents &amp; Interactive Sandbox</a>"
    ]
    current_part = ""
    chapter_num = 0
    part_label = "Part I-VII: Reference & Sandbox"
    for idx, spec in enumerate(BOOK_CHAPTER_SPECS, start=1):
        if spec["part"] != current_part:
            current_part = spec["part"]
            nav_items.append(f'<div class="book-nav-part">{html.escape(current_part)}</div>')
        is_active = spec["chapter_id"] == active_chapter_id
        if is_active:
            chapter_num = idx
            part_label = spec["part"]
        cls = "book-nav-link active" if is_active else "book-nav-link"
        nav_items.append(
            f'<a href="{spec["chapter_id"]}.html" class="{cls}">'
            f"{idx}. {html.escape(spec['title'])}</a>"
        )

    footer_links: list[str] = []
    if prev_spec is not None:
        footer_links.append(
            f'<a class="book-pager-btn" href="{prev_spec["chapter_id"]}.html">&larr; Previous: {html.escape(prev_spec["title"])}</a>'
        )
    else:
        footer_links.append('<a class="book-pager-btn" href="index.html">&larr; Table of Contents</a>')
    if next_spec is not None:
        footer_links.append(
            f'<a class="book-pager-btn" href="{next_spec["chapter_id"]}.html">Next: {html.escape(next_spec["title"])} &rarr;</a>'
        )

    part_index = _part_index_from_label(part_label)
    part_short = part_label.split(":", 1)[0].strip()
    esc_title = html.escape(title)
    esc_part = html.escape(part_label)
    esc_part_short = html.escape(part_short)
    esc_cid = html.escape(active_chapter_id)

    return f"""<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8"/>
  <meta name="viewport" content="width=device-width, initial-scale=1"/>
  <title>{esc_title} — Satya TTRPG Rules Book</title>
  <link rel="stylesheet" href="satya_book.css"/>
  <script defer src="satya_book.js"></script>
</head>
<body
  data-book-theme="sangha-robes"
  data-book-view="spread"
  data-part-index="{part_index}"
  data-part-label="{esc_part}"
  data-chapter-num="{chapter_num}"
  data-chapter-title="{esc_title}"
  data-chapter-id="{esc_cid}"
>
  <header class="book-toolbar">
    <div class="toolbar-cluster">
      <button id="btn-toc-toggle" type="button" class="toolbar-btn" title="Toggle Chapters (T)">&#9776; Chapters</button>
      <a href="index.html" class="toolbar-brand">SATYA // RULES BOOK</a>
      <span class="toolbar-crumb">{esc_part_short} &middot; {esc_title}</span>
    </div>
    <div class="toolbar-cluster">
      <div class="toolbar-group" role="group" aria-label="Book Theme">
        <button type="button" class="toolbar-btn is-active" data-set-theme="sangha-robes" title="Korean Seon grey &amp; Japanese Zen black robes with subdued saffron borders">Sangha Robes</button>
        <button type="button" class="toolbar-btn" data-set-theme="chan-sanctuary">Chan Wood</button>
        <button type="button" class="toolbar-btn" data-set-theme="tactical-hud">Tactical HUD</button>
      </div>
      <div class="toolbar-group" role="group" aria-label="Page View">
        <button type="button" class="toolbar-btn is-active" data-set-view="spread">2-Page Spread</button>
        <button type="button" class="toolbar-btn" data-set-view="single">Single Page</button>
        <button type="button" class="toolbar-btn" data-set-view="scroll">Scroll</button>
      </div>
    </div>
    <div class="toolbar-cluster">
      <button id="btn-page-prev" type="button" class="toolbar-btn" title="Previous Page (Left Arrow)">&larr; Prev</button>
      <label class="page-jump-wrap" aria-label="Jump to Page">
        <span>Pg</span>
        <input id="book-page-input" type="number" min="1" value="1"/>
        <span id="book-page-total">/ 1</span>
      </label>
      <button id="btn-page-next" type="button" class="toolbar-btn" title="Next Page (Right Arrow)">Next &rarr;</button>
      <button id="btn-book-print" type="button" class="toolbar-btn" title="Print or Save PDF">Print / PDF</button>
    </div>
  </header>
  <div class="book-shell">
    <aside id="book-sidebar" class="book-sidebar">
      <div class="book-brand">SATYA // RULES BOOK</div>
      <div class="book-sub">2d20xN Cascade &amp; Tactical Triad</div>
      <a href="../campaign-book/index.html" class="book-cross-link">Awakened Campaign Book &rarr;</a>
      <a href="../ttrpg-examples-book/index.html" class="book-cross-link">Guided Play Examples &rarr;</a>
      <a href="../manuals-book/index.html" class="book-cross-link">User Manuals &rarr;</a>
      {"".join(nav_items)}
    </aside>
    <main class="book-workspace">
      <div id="book-source" class="book-source-content">
        {body_html}
      </div>
      <div id="book-stage" class="book-stage" aria-live="polite"></div>
      <div class="book-pager">
        {"".join(footer_links)}
      </div>
    </main>
  </div>
</body>
</html>
"""


def build_static_rules_book(
    output_dir: Path | None = None,
    repo_root: Path | None = None,
) -> dict[str, Any]:
    """Compile all 24 `docs/ttrpg/` chapters into static HTML pages and `catalog.json` inside `docs/book/`."""
    root = repo_root or _default_repo_root()
    out_dir = output_dir or (root / "docs" / "book")
    out_dir.mkdir(parents=True, exist_ok=True)

    assets_dir = root / "crates" / "satya-rules-book" / "assets" / "rules_book"
    if not assets_dir.exists():
        assets_dir = _default_repo_root() / "crates" / "satya-rules-book" / "assets" / "rules_book"
    asset_files: list[str] = []
    for asset_name in ("satya_book.css", "satya_book.js"):
        src_asset = assets_dir / asset_name
        dst_asset = out_dir / asset_name
        if src_asset.exists():
            dst_asset.write_text(src_asset.read_text(encoding="utf-8"), encoding="utf-8")
            asset_files.append(str(dst_asset))

    catalog_chapters: list[dict[str, Any]] = []
    generated_files: list[str] = []
    total_words = 0

    for idx, spec in enumerate(BOOK_CHAPTER_SPECS):
        cid = spec["chapter_id"]
        md = load_chapter_markdown_by_id(cid, repo_root=root)
        total_words += len(md.split())
        headings = extract_markdown_headings(md)
        rendered = _rewrite_chapter_links(render_markdown_to_html_python(md))
        if cid in {"tasks", "tactical_triad", "melee_combat", "ranged_combat_and_armor"}:
            rendered = rendered + "\n" + _INTERACTIVE_WIDGET_HTML

        prev_spec = BOOK_CHAPTER_SPECS[idx - 1] if idx > 0 else None
        next_spec = BOOK_CHAPTER_SPECS[idx + 1] if idx + 1 < len(BOOK_CHAPTER_SPECS) else None
        page_html = _wrap_book_page_html(
            title=spec["title"],
            active_chapter_id=cid,
            body_html=rendered,
            prev_spec=prev_spec,
            next_spec=next_spec,
        )
        chapter_file = out_dir / f"{cid}.html"
        chapter_file.write_text(page_html, encoding="utf-8")
        generated_files.append(str(chapter_file))

        catalog_chapters.append(
            {
                "chapter_id": cid,
                "part": spec["part"],
                "title": spec["title"],
                "relative_path": spec["relative_path"],
                "description": spec["description"],
                "headings": headings,
                "html_file": f"{cid}.html",
            }
        )

    # Precompute a reference K=20 calibration table for the index page when dice_probabilities loaded
    ref_rows: list[str] = []
    if _dice_paired_list_signed_margin_pmfs is not None and _dice_compute_stats is not None:
        for c_val in (8, 10, 12, 14, 16):
            tn_eff = 31 - c_val
            for n_pairs in (2, 3, 4, 5):
                odds = _dice_paired_list_signed_margin_pmfs(
                    num_pairs=n_pairs,
                    sides=20,
                    characteristic_c=tn_eff,
                    delta_over=6,
                    delta_under=6,
                    mode="markov_step",
                    count_under_as_success=False,
                    botch_rule="closest_miss",
                )
                m_stats = _dice_compute_stats(odds.signed_margin_pmf)
                ref_rows.append(
                    f"<tr><td><code>C={c_val}</code></td><td><code>TN_eff={tn_eff}</code></td>"
                    f"<td><code>N={n_pairs}</code></td>"
                    f"<td><strong>{odds.prob_any_success * 100:.1f}%</strong></td>"
                    f"<td>{odds.prob_clean_failure * 100:.1f}%</td>"
                    f"<td>{odds.prob_botch_failure * 100:.1f}%</td>"
                    f"<td><code>{m_stats.mean:+.2f}</code></td></tr>"
                )

    toc_cards: list[str] = []
    for idx, ch in enumerate(catalog_chapters, start=1):
        toc_cards.append(
            f'<li><strong><a href="{ch["html_file"]}">{idx}. {html.escape(ch["title"])}</a></strong> '
            f'<span class="rules-inline-code">docs/ttrpg/{html.escape(ch["relative_path"])}</span><br/>'
            f'{html.escape(ch["description"])}</li>'
        )

    summary_md_path = root / "docs" / "ttrpg" / "SUMMARY.md"
    summary_html = (
        _rewrite_chapter_links(render_markdown_to_html_python(summary_md_path.read_text(encoding="utf-8")))
        if summary_md_path.exists()
        else ""
    )

    index_body = f"""
    <h1>Satya TTRPG Rules Book &amp; Interactive 2d20 Reference</h1>
    <p><em>Created &amp; Directed by Sean Toner, in collaboration with Gemini</em></p>
    <p>
      Welcome to the static HTML &amp; Marimo Rules Book generated from <code>docs/ttrpg/</code>.
      Every chapter is also accessible inside the <strong>Satya Web Client (<code>Rules Book</code> Notebook Tab)</strong>,
      via the REST API (<code>GET /api/rules</code> and <code>GET /api/rules/:chapter_id</code>), and interactively
      in Marimo (<code>marimo run notebooks/satya_rules_book.py</code>).
    </p>
    {_INTERACTIVE_WIDGET_HTML}
    <h2>Chapter Directory</h2>
    <ul class="rules-list">{"".join(toc_cards)}</ul>
    <h2>Reference Calibration Table (<code>K = 20</code>, <code>TN_eff = 31 - C</code>, <code>&delta; = &pm;6</code>)</h2>
    <div class="rules-table-wrap">
      <table class="rules-table">
        <thead>
          <tr>
            <th>Control C</th><th>TN_eff</th><th>Skill N</th>
            <th>P(Success &ge; 1)</th><th>P(Clean Fail)</th><th>P(Botch Fail)</th><th>E[Margin]</th>
          </tr>
        </thead>
        <tbody>{"".join(ref_rows)}</tbody>
      </table>
    </div>
    {summary_html}
    """

    index_html = _wrap_book_page_html(
        title="Table of Contents & Interactive Sandbox",
        active_chapter_id="index",
        body_html=index_body,
        prev_spec=None,
        next_spec=BOOK_CHAPTER_SPECS[0],
    )
    index_path = out_dir / "index.html"
    index_path.write_text(index_html, encoding="utf-8")
    generated_files.append(str(index_path))

    catalog_payload = {
        "book_title": "Satya: A Grounded Tabletop Role-Playing System",
        "using_satya_py": using_satya_py_backend(),
        "chapter_count": len(catalog_chapters),
        "chapters": catalog_chapters,
    }
    catalog_path = out_dir / "catalog.json"
    catalog_path.write_text(json.dumps(catalog_payload, indent=2), encoding="utf-8")
    generated_files.append(str(catalog_path))

    return {
        "output_dir": str(out_dir),
        "chapter_count": len(catalog_chapters),
        "total_words": total_words,
        "generated_files": generated_files,
        "asset_files": asset_files,
        "using_satya_py": using_satya_py_backend(),
    }


build_rules_book = build_static_rules_book


if __name__ == "__main__":
    summary = build_static_rules_book()
    print(
        f"Built Satya Static Rules Book ({summary['chapter_count']} chapters) in {summary['output_dir']} "
        f"(satya_py active: {summary['using_satya_py']})"
    )
