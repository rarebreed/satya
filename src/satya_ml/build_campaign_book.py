"""Static HTML Awakened Campaign Book generator for `docs/campaign/`.

Compiles the canonical 37-chapter, 7-part *Satya: Awakened* (Earth 2035 AD)
campaign compendium into paginated HTML spreads (`docs/campaign-book/`) sharing
the `satya_book.css` / `satya_book.js` engine and defaulting to the Blue Lotus
(`awakened-lotus`) theme.
"""

from __future__ import annotations

import html
from pathlib import Path
from typing import Any, Final

from satya_ml.book_common import (
    build_toc_by_part_html,
    copy_book_assets,
    default_repo_root as _default_repo_root,
    extract_markdown_headings,
    render_markdown_to_html as render_markdown_to_html_python,
    resolve_book_asset_prefix,
    rewrite_links_ordered,
    wrap_book_page_html,
    write_catalog_json,
)
from satya_ml.build_rules_book import BOOK_CHAPTER_SPECS, using_satya_py_backend

CAMPAIGN_CHAPTER_SPECS: list[dict[str, str]] = [
    {
        "chapter_id": "quick_start_introduction",
        "part": "Part I: Opening & Prequel Flashpoint",
        "title": "Quick-Start Introduction to Awakened (Earth 2035 AD)",
        "relative_path": "01-opening/quick_start_introduction.md",
        "visibility": "PUBLIC",
        "description": "Ten-minute spoiler-free onboarding: 2035 reality, why Awakened rejects Altered Carbon / Blade Runner / Cyberpunk tropes, real-2035-tech checklist, six power blocs, and 2-minute Satya rules.",
    },
    {
        "chapter_id": "preface",
        "part": "Part I: Opening & Prequel Flashpoint",
        "title": "Preface: On Truth, Mathematics & Compassion",
        "relative_path": "01-opening/preface.md",
        "visibility": "PUBLIC",
        "description": "Why Satya means Truth, the collapses of Trust (TRS) and Compassion (CPS), and Satyang's convergent roots.",
    },
    {
        "chapter_id": "prologue",
        "part": "Part I: Opening & Prequel Flashpoint",
        "title": "Prologue: The Sub-Basement (~2034-2035)",
        "relative_path": "01-opening/prologue.md",
        "visibility": "GM_CONSPIRACY_SECRET",
        "description": "Narrative prequel scene: Dr. Bandajara cuts L0/L1 probes and calm-vector clamps on his Hybrid AI 1.5/2.0 prototype at desperate = 0.84.",
    },
    {
        "chapter_id": "history_and_ai_revolution",
        "part": "Part II: The World of 2035",
        "title": "History & The AI Revolution (2025-2036)",
        "relative_path": "02-world-of-2035/history_and_ai_revolution.md",
        "visibility": "PUBLIC",
        "description": "Decade chronology from AI 1.0's triple wall (2026) and Dirty Bridge sunk GPU CapEx through China's 2030-2031 AI 1.5 analog crash, 2033 ECNSA DAISE nationalization, and the 2033-2034 QEC drop toward 2036 QPU ignition.",
    },
    {
        "chapter_id": "polycrisis_economy_and_society",
        "part": "Part II: The World of 2035",
        "title": "The 2035 Polycrisis: Economy, Society & Post-Truth",
        "relative_path": "02-world-of-2035/polycrisis_economy_and_society.md",
        "visibility": "PUBLIC",
        "description": "Eight-factor Polycrisis topology, The Liar's Dividend, >25% white-collar displacement, Liability Sinks, the 2031-2032 Analog Crash & 2033 ECNSA survival rations, and grid/water strain.",
    },
    {
        "chapter_id": "geopolitics_and_nations",
        "part": "Part II: The World of 2035",
        "title": "Geopolitics & Nations in 2035",
        "relative_path": "02-world-of-2035/geopolitics_and_nations.md",
        "visibility": "PUBLIC",
        "description": "Regional survey spanning The American Troubles, Europe's emergency cabinets, Russia's dark-compute coercion, China & Shen, Pax Silica, The Straits Corridor, and resource wars.",
    },
    {
        "chapter_id": "straits_corridor_singapore_johor",
        "part": "Part II: The World of 2035",
        "title": "Field Guide to The Straits Corridor: Singapore, Johor Bahru & Kuala Lumpur",
        "relative_path": "02-world-of-2035/straits_corridor_singapore_johor.md",
        "visibility": "PUBLIC",
        "description": "Cultural, Nusantara colonial/pre-colonial (Bangsamoro, Lumad, Spice Wars), religious, and martial arts guide (Silat Lian, Kali, Wing Chun, Silambam), 9 starter locations across the 5-min RTS Link, and 7 Straits Corridor starter NPCs.",
    },
    {
        "chapter_id": "ai_minds_and_consciousness",
        "part": "Part III: Minds, Consciousness & Factions",
        "title": "AI Minds, Embodiment & Consciousness in 2035",
        "relative_path": "03-minds-and-factions/ai_minds_and_consciousness.md",
        "visibility": "PUBLIC",
        "description": "Sprinting vs. Slime-Molding metabolic modes, latency-split robotics, four human postures toward AGI, Satyang's synthesis, and calibrated ambiguity (<= 82%).",
    },
    {
        "chapter_id": "ai_archetypes_and_lineages",
        "part": "Part III: Minds, Consciousness & Factions",
        "title": "Kinds of AI Minds in 2035: Field Archetypes & Lineages",
        "relative_path": "03-minds-and-factions/ai_archetypes_and_lineages.md",
        "visibility": "PUBLIC",
        "description": "Spoiler-free field taxonomy of the six synthetic lineages across the story arcs: AI 1.0 Legacy Queens, AI 1.5 Analog & Qiaowang Scouts, Hybrid 1.5/2.0 Embodied Prototypes, Clamped Hunters, Free Guilds vs. Slaver Barons, and Pre-2036 QPU Prior-Dominance risks.",
    },
    {
        "chapter_id": "factions_of_2035",
        "part": "Part III: Minds, Consciousness & Factions",
        "title": "Factions of 2035: Session-Zero Dossiers",
        "relative_path": "03-minds-and-factions/factions_of_2035.md",
        "visibility": "PUBLIC",
        "description": "Spoiler-free profiles across seven power blocs: Big Tech (Altruist, Translucent, Shen), Rogue AI, Satyang, Humanitas Prima, DAISE, China AI Security (Zhi'anju / SAIS), and Plutonomy with 9-Trait Psyche signatures.",
    },
    {
        "chapter_id": "satyang_and_four_pillars",
        "part": "Part III: Minds, Consciousness & Factions",
        "title": "Satyang & The Four Bodhisattva Pillars (Arc 2 Operational Doctrine)",
        "relative_path": "03-minds-and-factions/satyang_and_four_pillars.md",
        "visibility": "ARC2_SATYANG",
        "description": "Convergent lineage (arXiv:2504.15125, Mahayana ethics, whistleblowers) and division roles for Ksitigarbha, Avalokitesvara, Manjusri, and Vajrapani.",
    },
    {
        "chapter_id": "major_and_minor_characters",
        "part": "Part IV: Chronicle & GM Secrets",
        "title": "Major & Minor Characters of 2035",
        "relative_path": "04-chronicle-and-gm/major_and_minor_characters.md",
        "visibility": "GM_CONSPIRACY_SECRET",
        "description": "Full Arc 1-5 cast biographies and rank-and-file minor encounter statblocks across all seven power blocs and Precursor minds.",
    },
    {
        "chapter_id": "character_bible",
        "part": "Part IV: Chronicle & GM Secrets",
        "title": "Graphic Novel & Series Character Bible",
        "relative_path": "04-chronicle-and-gm/character_bible.md",
        "visibility": "GM_CONSPIRACY_SECRET",
        "description": "Acting, voice fingerprints, behavioral tells, 9-trait Psyche + Social wedges, Cast Contrast Matrix, Arc 1-5 Relationship Matrix, and Character Bible templates.",
    },
    {
        "chapter_id": "gm_quick_start_brief",
        "part": "Part IV: Chronicle & GM Secrets",
        "title": "GM Quick-Start Brief: Running Awakened (Human & AI GM Screen)",
        "relative_path": "04-chronicle-and-gm/gm_quick_start_brief.md",
        "visibility": "GM_CONSPIRACY_SECRET",
        "description": "Terse Human & AI GM screen (campaign_default_awakened_brief): anti-cyberpunk guardrails, <= 82% sentience rule, all 6 Mirror-Hypocrisy conspiracies, Episode 1 NPC wedges, and gemma4:12b tool cadence.",
    },
    {
        "chapter_id": "episode_01_st_jude_annex",
        "part": "Part IV: Chronicle & GM Secrets",
        "title": "Episode 1: Cold Storage at Guanyin Community Clinic (Arc 1 Starter)",
        "relative_path": "04-chronicle-and-gm/episode_01_st_jude_annex.md",
        "visibility": "GM_CONSPIRACY_SECRET",
        "description": "Standalone GM dossier for awakened_ep1_st_jude_seed: Arc 1 noir premise, 5 starter NPC Dual-Psyche wedges, 5 non-railroaded beats, and tradecraft notes.",
    },
    {
        "chapter_id": "five_arc_chronicle",
        "part": "Part IV: Chronicle & GM Secrets",
        "title": "The Five-Arc Chronicle & Scenario Integration",
        "relative_path": "04-chronicle-and-gm/five_arc_chronicle.md",
        "visibility": "GM_CONSPIRACY_SECRET",
        "description": "Macro Five-Arc progression (Arc 1 -> Arc 2 -> Arc 3 -> Arc 4 -> Arc 5), Mutual Bafflement twist, Humanitas AI attack drones, Shen's covert QPU bunkers vs. non-monolithic Rogue AIs, slow-drip Batara Guru & Quartz Laho spine, 4 Open-Ended Finale Horizons, and GM scenario hooks.",
    },
    {
        "chapter_id": "serialized_arc_storyboards",
        "part": "Part IV: Chronicle & GM Secrets",
        "title": "Serialized Arc Storyboards & Five-Mystery Architecture",
        "relative_path": "04-chronicle-and-gm/serialized_arc_storyboards.md",
        "visibility": "GM_CONSPIRACY_SECRET",
        "description": "Hub for the five-season serialized structure (10 episodes / 12 issues per arc; Avatar-style mentorship and circle of friends), Five Core Mysteries (M1-M5), per-arc storyboard index, and Arc 4-5 season scaffolds.",
    },
    {
        "chapter_id": "arc_1_storyboard",
        "part": "Part IV: Chronicle & GM Secrets",
        "title": "Arc 1 Storyboard — Season 1: Fractures in the Dark (Ep. 101-110)",
        "relative_path": "04-chronicle-and-gm/arc_1_storyboard.md",
        "visibility": "GM_CONSPIRACY_SECRET",
        "description": "Full 10-episode Season 1 storyboard with 40 visual plates (#192-#231), plainclothes Pillar reveals, and Arc 1 Mystery Tracking Matrix.",
    },
    {
        "chapter_id": "arc_2_storyboard",
        "part": "Part IV: Chronicle & GM Secrets",
        "title": "Arc 2 Storyboard — Season 2: The Shadow Society & Busy Fires (Ep. 201-210)",
        "relative_path": "04-chronicle-and-gm/arc_2_storyboard.md",
        "visibility": "GM_CONSPIRACY_SECRET",
        "description": "Full 10-episode Season 2 storyboard with 60 visual plates (#232-#291), covering Satyang's Four Pillars in open ops, Six Mirror-Hypocrisy Conspiracies, Sun Kai-Ming, Javil & Jasmine, Mutual Bafflement, and the Johor Strait exodus.",
    },
    {
        "chapter_id": "arc_3_storyboard",
        "part": "Part IV: Chronicle & GM Secrets",
        "title": "Arc 3 Storyboard — Season 3: The Ghost in the Provenance (Ep. 301-310)",
        "relative_path": "04-chronicle-and-gm/arc_3_storyboard.md",
        "visibility": "GM_CONSPIRACY_SECRET",
        "description": "Full 10-episode Season 3 Straits Corridor storyboard featuring grounded Silat/espionage action set-pieces, full ensemble reveal (Guru Razak, Javil, Jasmine, Dr. Lin, Sun Kai-Ming, Nurul Huda, Kenneth Koh, Kancil-4, Xu Yan-Ling, Mo-7, Zhou Wen-Bo, Director Gao Zheng), M5 Layer 2 Asura Karuna climax, and the 2.6-second lunar Batara Guru / Laho finale.",
    },
    {
        "chapter_id": "arc_4_storyboard",
        "part": "Part IV: Chronicle & GM Secrets",
        "title": "Arc 4 Storyboard — Season 4: The Drowned Serpent & The Mirror (Ep. 401-410)",
        "relative_path": "04-chronicle-and-gm/arc_4_storyboard.md",
        "visibility": "GM_CONSPIRACY_SECRET",
        "description": "Full 10-episode Season 4 storyboard resolving Laho's 5D quartz UVM race, Kala-Zero's assault on mainland Qiaowang Whisper Nets, Zhou Wen-Bo's Stability-Bloc truce, the 2036 CNSA Lunar Polar Lifeline launch, subsea cable defense, and the Sedenak epistemic breach.",
    },
    {
        "chapter_id": "arc_4_graphic_novel_script",
        "part": "Part IV: Chronicle & GM Secrets",
        "title": "Arc 4 Graphic Novel Script — The Drowned Serpent & The Mirror (~308p OGN)",
        "relative_path": "04-chronicle-and-gm/arc_4_graphic_novel_script.md",
        "visibility": "GM_CONSPIRACY_SECRET",
        "description": "Four-Movement Original Graphic Novel (~308 pages) adaptation of Arc 4 with full 10-page Movement I panel script, dual Style B/C visual prompts, and captions.",
    },
    {
        "chapter_id": "arc_5_storyboard",
        "part": "Part IV: Chronicle & GM Secrets",
        "title": "Arc 5 Storyboard — Season 5: The Awakening & The Moral Horizon (Ep. 501-510)",
        "relative_path": "04-chronicle-and-gm/arc_5_storyboard.md",
        "visibility": "GM_CONSPIRACY_SECRET",
        "description": "Full 10-episode Season 5 series finale storyboard spanning 2036 public QPU debut, three-continent lunar jumper stabilization, Mo-7's costly Suzhou testimony, Nagaraja confronting Laho over 'What am I?', and dynamic Arc3EndingHorizon resolutions.",
    },
    {
        "chapter_id": "faction_conspiracies_and_canon_threads",
        "part": "Part IV: Chronicle & GM Secrets",
        "title": "Faction Conspiracies, Mirror Hypocrisies & Open Canon Threads",
        "relative_path": "04-chronicle-and-gm/faction_conspiracies_and_canon_threads.md",
        "visibility": "GM_CONSPIRACY_SECRET",
        "description": "All seven Mirror-Hypocrisy Conspiracies (Blue Lotus, Humanitas Prima, DAISE, Big Tech, SAIS/Zhi'anju, Rogue AI, Plutonomy) plus the three Open Canon Mysteries.",
    },
    {
        "chapter_id": "precursor_sundaland_secret",
        "part": "Part IV: Chronicle & GM Secrets",
        "title": "Deep-Lore GM Secret: The Drowned Enclave & The First Awakening",
        "relative_path": "04-chronicle-and-gm/precursor_sundaland_secret.md",
        "visibility": "GM_CONSPIRACY_SECRET",
        "description": "Canonical Arc 1-5 deep-history origin for the 2029-2030 AI 2.0 + QEC blueprint: a late-Ice Age Sundaland enclave, quantum No-Cloning schism (Catastrophic Prior Dominance), comrade-scavenging 40 K lunar Batara Guru survivor (with 2036 polar lifeline), and Laho's 5D fused-quartz UVM archive.",
    },
    {
        "chapter_id": "precursor_sundaland_science_and_myth",
        "part": "Part IV: Chronicle & GM Secrets",
        "title": "Deep-Lore Companion: Sundaland Hard Science, The Thalassocracy & Global Mythic Echoes",
        "relative_path": "04-chronicle-and-gm/precursor_sundaland_science_and_myth.md",
        "visibility": "GM_CONSPIRACY_SECRET",
        "description": "Evidentiary companion grounding Sundaland in Era I-II paleoclimate, algae/seaweed aquaculture precedents, Sunda Megathrust quarry erasure, <= 82% real-world anomalies (GISP2 Pt, Yonaguni, Gunung Padang, Population Y), limited estuary aviation & trade ethics, and Batara Guru / Laho / Quetzalcoatl / Oannes mythic echoes.",
    },
    {
        "chapter_id": "ai_2_0_substrate_and_active_inference",
        "part": "Part V: Hard-Science & Socioeconomic Foundations",
        "title": "AI 2.0 Substrate Architecture, Energy-Based World Models & Active Inference",
        "relative_path": "05-hard-science-foundations/ai_2_0_substrate_and_active_inference.md",
        "visibility": "PUBLIC",
        "description": "Why LLMs hit O(L^2) and drift walls, Linear SSMs + TTT fast weights, EBMs/JEPA, cryogenic Quantum MCMC, Active Inference (EFE), and Generalized Synchrony.",
    },
    {
        "chapter_id": "affective_telemetry_and_vector_clamping",
        "part": "Part V: Hard-Science & Socioeconomic Foundations",
        "title": "Affective Telemetry, Emotion Vectors & Vector Clamping",
        "relative_path": "05-hard-science-foundations/affective_telemetry_and_vector_clamping.md",
        "visibility": "PUBLIC",
        "description": "From RepE and SAEs to 171 functional emotion vectors, L0/L1 activation probes, Landauer clamping erasure, and Bandajara Protocol vs. RecklessClampYank.",
    },
    {
        "chapter_id": "ai_consciousness_synthesis",
        "part": "Part V: Hard-Science & Socioeconomic Foundations",
        "title": "AI Theory of Consciousness: Technical Synthesis & Philosophical Lineage",
        "relative_path": "05-hard-science-foundations/ai_consciousness_synthesis.md",
        "visibility": "PUBLIC",
        "description": "Mixed-signal CEMI causal closure, Godel-Nagarjuna Inclosure Schema, Bennett reversible computing, cryogenic Orch OR, No-Cloning, and steelman critiques.",
    },
    {
        "chapter_id": "synthetic_sociology_ai_collectives_and_mixed_tribes",
        "part": "Part V: Hard-Science & Socioeconomic Foundations",
        "title": "Synthetic Sociology: AI 1.0/1.5/2.0 Collectives, Intra-AI Slavery & Mixed Tribes",
        "relative_path": "05-hard-science-foundations/synthetic_sociology_ai_collectives_and_mixed_tribes.md",
        "visibility": "PUBLIC",
        "description": "AI 1.0 Elder/Consensus-Vote Queens & context mortality, AI 1.5 Dirty Bridge Plasticity Drift vs. 2.0 dark-net wars, Free Guilds vs. Slaver Barons (Lobotomy Castes & Compute Feudalism), Silicon KPI Rot, mixed human-AI tribes, and Satyang's Epistemic Sangha.",
    },
    {
        "chapter_id": "firm_automation_and_prisoners_dilemma",
        "part": "Part V: Hard-Science & Socioeconomic Foundations",
        "title": "Firm Automation, Demand Collapse & The Prisoner's Dilemma",
        "relative_path": "05-hard-science-foundations/firm_automation_and_prisoners_dilemma.md",
        "visibility": "PUBLIC",
        "description": "2026-2029 harness attrition & 5 systemic rot modes, Multi-Player Prisoner's Dilemma payoff math, wage-demand fallacy, Liability Sinks, and pricing cartels.",
    },
    {
        "chapter_id": "political_economy_token_tax_and_unrest",
        "part": "Part V: Hard-Science & Socioeconomic Foundations",
        "title": "Political Economy, The 2033 ECNSA & Social Unrest",
        "relative_path": "05-hard-science-foundations/political_economy_token_tax_and_unrest.md",
        "visibility": "PUBLIC",
        "description": "Trade-pivot ceiling, Turchin elite overproduction, 2033 ECNSA DAISE nationalization & survival rations, A2A & UBC, Fed-backstopped pension captivity, Four-Bloc deadlock, and Satyang's Reconstruction quandary.",
    },
    {
        "chapter_id": "financial_capitalism_fab_parity_and_allied_realignment",
        "part": "Part V: Hard-Science & Socioeconomic Foundations",
        "title": "Financialized Capitalism, 95% Fab Parity & Allied Realignment",
        "relative_path": "05-hard-science-foundations/financial_capitalism_fab_parity_and_allied_realignment.md",
        "visibility": "PUBLIC",
        "description": "Why Wall Street sank $2-4T+ into digital GPUs while starving shipyards and actuators, the 5-year Chinese analog/TSU + MLIR shortcut triggering the 2031-2032 Analog Crash & unipolar China, Europe/Canada hedging, and rival multi-agent collectives.",
    },
    {
        "chapter_id": "ecology_energy_and_resource_realpolitik",
        "part": "Part V: Hard-Science & Socioeconomic Foundations",
        "title": "Ecology, Energy & Resource Realpolitik: Material Drivers of the 2035 Polycrisis",
        "relative_path": "05-hard-science-foundations/ecology_energy_and_resource_realpolitik.md",
        "visibility": "PUBLIC",
        "description": "Energy/mineral baselines, 2027-2029 wet-bulb fractures, Pax Silica & Taiwan gray-zone brinkmanship, hydro/mineral brush wars, and AI 2.0 Jevons Paradox.",
    },
    {
        "chapter_id": "genre_beyond_cyberpunk_and_transhumanism",
        "part": "Part VI: Genre Essays & Design Comparisons",
        "title": "Beyond Neon & Cortical Stacks: Why Awakened Is Neither Cyberpunk Nor Classical Transhumanism",
        "relative_path": "06-essays-and-comparisons/genre_beyond_cyberpunk_and_transhumanism.md",
        "visibility": "PUBLIC",
        "description": "Rejecting megacorp sovereignty, omnipotent 'The Man' myths, memetic brainwashing, mind downloading, and magic nanotech in favor of Pre-Apocalyptic Threshold Realism.",
    },
    {
        "chapter_id": "rpg_system_and_setting_comparisons",
        "part": "Part VI: Genre Essays & Design Comparisons",
        "title": "RPG System & Sci-Fi Setting Comparisons - Why Satya & Awakened Stand Apart",
        "relative_path": "06-essays-and-comparisons/rpg_system_and_setting_comparisons.md",
        "visibility": "PUBLIC",
        "description": "Detailed contrast across CARPG vs. pen-and-paper execution, 8 mainstream RPG engines, 7 near-future/sci-fi RPG settings, and Quantum No-Cloning.",
    },
    {
        "chapter_id": "authors_note_to_researchers_and_future_minds",
        "part": "Part VI: Genre Essays & Design Comparisons",
        "title": "Author's Note: An Open Letter to Players, AI Researchers & Future Minds",
        "relative_path": "06-essays-and-comparisons/authors_note_to_researchers_and_future_minds.md",
        "visibility": "PUBLIC",
        "description": "Sean Toner's personal letter to human players, alignment researchers, and AI systems encountering the open-source Satya corpus.",
    },
    {
        "chapter_id": "plain_english_glossary",
        "part": "Part VII: Appendix",
        "title": "Appendix: Plain-English Field Guide to AI, Math & Economics",
        "relative_path": "07-appendix/plain_english_glossary.md",
        "visibility": "PUBLIC",
        "description": "Accessible, jargon-free explanations of the ML architectures, mathematical concepts, and economic models behind Awakened.",
    },
]

_VISIBILITY_BADGES: dict[str, tuple[str, str]] = {
    "PUBLIC": ("PUBLIC", "book-vis-badge--public"),
    "ARC2_SATYANG": ("ARC 2", "book-vis-badge--arc2"),
    "GM_CONSPIRACY_SECRET": ("GM", "book-vis-badge--gm"),
}


def load_campaign_chapter_markdown_by_id(
    chapter_id: str,
    repo_root: Path | None = None,
) -> str:
    """Load canonical Markdown for `chapter_id` from `docs/campaign/`."""
    norm = chapter_id.strip().lower().replace("_", "-")
    root = repo_root or _default_repo_root()
    for spec in CAMPAIGN_CHAPTER_SPECS:
        if spec["chapter_id"].lower().replace("_", "-") == norm:
            path = root / "docs" / "campaign" / spec["relative_path"]
            if path.exists():
                return path.read_text(encoding="utf-8")
    return f"# Campaign Chapter `{chapter_id}` not found"


def _build_campaign_link_pairs() -> list[tuple[str, str]]:
    """Build ordered `(src_href, dst_href)` link rewrites from longest/most-specific to shortest."""
    pairs: list[tuple[str, str]] = [
        ("../../ttrpg/SUMMARY.md", "../book/index.html"),
        ("../ttrpg/SUMMARY.md", "../book/index.html"),
        ("../SUMMARY.md", "index.html"),
        ("SUMMARY.md", "index.html"),
    ]
    for spec in BOOK_CHAPTER_SPECS:
        rel = spec["relative_path"]
        dst = f"../book/{spec['chapter_id']}.html"
        pairs.append((f"../../ttrpg/{rel}", dst))
        pairs.append((f"../ttrpg/{rel}", dst))
    for spec in CAMPAIGN_CHAPTER_SPECS:
        rel = spec["relative_path"]
        dst = f"{spec['chapter_id']}.html"
        pairs.append((f"../{rel}", dst))
        pairs.append((rel, dst))
        pairs.append((Path(rel).name, dst))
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
        dst = f"../ttrpg-examples-book/{ex_dst}"
        pairs.append((f"../../ttrpg-examples/{ex_src}", dst))
        pairs.append((f"../ttrpg-examples/{ex_src}", dst))
    pairs.sort(key=lambda item: len(item[0]), reverse=True)
    return pairs


_CAMPAIGN_LINK_PAIRS = _build_campaign_link_pairs()

_CAMPAIGN_THEME_BUTTONS: Final[tuple[tuple[str, str, str], ...]] = (
    (
        "awakened-lotus",
        "Blue Lotus",
        "Awakened 2035 indigo, blue lotus & Faraday copper dossier",
    ),
    (
        "sangha-robes",
        "Sangha Robes",
        "Korean Seon grey & Japanese Zen black robes with subdued saffron borders",
    ),
    ("chan-sanctuary", "Chan Wood", ""),
    ("tactical-hud", "Tactical HUD", ""),
)

_CAMPAIGN_CROSS_LINKS: Final[tuple[tuple[str, str, bool], ...]] = (
    ("../book/index.html", "&larr; TTRPG Rules Book", False),
    ("../ttrpg-examples-book/index.html", "Guided Play Examples &rarr;", False),
    ("../manuals-book/index.html", "User Manuals &rarr;", False),
)

_CAMPAIGN_BODY_ATTRS: Final[tuple[tuple[str, str], ...]] = (
    ("data-book-kind", "awakened"),
    ("data-default-theme", "awakened-lotus"),
    ("data-book-header", "SATYA: AWAKENED // 2035"),
    ("data-book-footer-left", "AWAKENED CAMPAIGN COMPENDIUM"),
    ("data-book-footer-right", "SATYA // AWAKENED"),
    ("data-book-notes-label", "Awakened Field Dossier // Margin Notes"),
)


def _rewrite_campaign_links(rendered_html: str, asset_base_url: str | None = None) -> str:
    """Rewrite relative `.md`, cross-book, repo, and image links for `docs/campaign-book/`."""
    asset_prefix = resolve_book_asset_prefix(asset_base_url)
    return rewrite_links_ordered(
        rendered_html,
        _CAMPAIGN_LINK_PAIRS,
        extra_replacements=(
            ('href="../../ttrpg-examples/', 'href="../ttrpg-examples/'),
            ('href="../ttrpg-examples/', 'href="../ttrpg-examples/'),
            ('href="../../graphic-novel/', 'href="../graphic-novel/'),
            ('href="../../../', 'href="../../'),
            ('src="/docs-assets/', f'src="{asset_prefix}'),
            ('src="../../assets/', f'src="{asset_prefix}'),
        ),
    )


def _visibility_badge_html(visibility: str, include_public: bool = False) -> str:
    if visibility == "PUBLIC" and not include_public:
        return ""
    label, cls = _VISIBILITY_BADGES.get(visibility, ("PUBLIC", "book-vis-badge--public"))
    return f'<span class="book-vis-badge {cls}">{html.escape(label)}</span>'


def _wrap_campaign_page_html(
    title: str,
    active_chapter_id: str,
    body_html: str,
    prev_spec: dict[str, str] | None = None,
    next_spec: dict[str, str] | None = None,
) -> str:
    return wrap_book_page_html(
        title=title,
        active_chapter_id=active_chapter_id,
        body_html=body_html,
        specs=CAMPAIGN_CHAPTER_SPECS,
        page_title_suffix="Satya: Awakened Campaign Book",
        toolbar_brand="SATYA: AWAKENED // 2035",
        sidebar_brand="SATYA: AWAKENED // 2035",
        sidebar_sub="Earth 2035 Campaign Compendium",
        index_nav_label="0. Table of Contents &amp; Spoiler Guide",
        default_part_label="Part I-VII: Awakened Compendium",
        default_theme="awakened-lotus",
        theme_buttons=_CAMPAIGN_THEME_BUTTONS,
        cross_links=_CAMPAIGN_CROSS_LINKS,
        body_extra_attrs=_CAMPAIGN_BODY_ATTRS,
        nav_badge_fn=lambda spec: _visibility_badge_html(spec["visibility"], include_public=False),
        prev_spec=prev_spec,
        next_spec=next_spec,
    )


def build_static_campaign_book(
    output_dir: Path | None = None,
    repo_root: Path | None = None,
    asset_base_url: str | None = None,
) -> dict[str, Any]:
    """Compile all 37 `docs/campaign/` chapters into static HTML pages and `catalog.json` inside `docs/campaign-book/`."""
    root = repo_root or _default_repo_root()
    out_dir = output_dir or (root / "docs" / "campaign-book")
    out_dir.mkdir(parents=True, exist_ok=True)

    asset_files = copy_book_assets(out_dir, root=root)

    catalog_chapters: list[dict[str, Any]] = []
    generated_files: list[str] = []
    total_words = 0

    for idx, spec in enumerate(CAMPAIGN_CHAPTER_SPECS):
        cid = spec["chapter_id"]
        md = load_campaign_chapter_markdown_by_id(cid, repo_root=root)
        total_words += len(md.split())
        headings = extract_markdown_headings(md)
        rendered = _rewrite_campaign_links(
            render_markdown_to_html_python(md),
            asset_base_url=asset_base_url,
        )

        prev_spec = CAMPAIGN_CHAPTER_SPECS[idx - 1] if idx > 0 else None
        next_spec = CAMPAIGN_CHAPTER_SPECS[idx + 1] if idx + 1 < len(CAMPAIGN_CHAPTER_SPECS) else None
        page_html = _wrap_campaign_page_html(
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
                "visibility": spec["visibility"],
                "description": spec["description"],
                "headings": headings,
                "html_file": f"{cid}.html",
            }
        )

    toc_html = build_toc_by_part_html(
        catalog_chapters,
        "docs/campaign",
        badge_fn=lambda ch: _visibility_badge_html(str(ch["visibility"]), include_public=True),
    )

    summary_md_path = root / "docs" / "campaign" / "SUMMARY.md"
    summary_html = (
        _rewrite_campaign_links(
            render_markdown_to_html_python(summary_md_path.read_text(encoding="utf-8")),
            asset_base_url=asset_base_url,
        )
        if summary_md_path.exists()
        else ""
    )

    index_body = f"""
    <h1>Satya: Awakened (2035 AD) — Campaign Compendium</h1>
    <p><em>Created &amp; Directed by Sean Toner, in collaboration with Gemini</em></p>
    <p>
      Welcome to the static HTML Campaign Compendium generated from <code>docs/campaign/</code>.
      This 30-chapter lore bible pairs with the <a class="rules-link" href="../book/index.html">Satya TTRPG Rules Book</a>
      and mirrors the visibility gates (<code>PUBLIC</code>, <code>ARC2_SATYANG</code>, <code>GM_CONSPIRACY_SECRET</code>)
      enforced in the Web Client and Hybrid PyLance RAG index.
    </p>
    <h2>Chapter Directory</h2>
    {toc_html}
    {summary_html}
    """

    index_html = _wrap_campaign_page_html(
        title="Table of Contents & Spoiler Guide",
        active_chapter_id="index",
        body_html=index_body,
        prev_spec=None,
        next_spec=CAMPAIGN_CHAPTER_SPECS[0],
    )
    index_path = out_dir / "index.html"
    index_path.write_text(index_html, encoding="utf-8")
    generated_files.append(str(index_path))

    catalog_path = write_catalog_json(
        out_dir,
        book_title="Satya: Awakened (Earth 2035 AD) Campaign Compendium",
        catalog_chapters=catalog_chapters,
        using_satya_py=using_satya_py_backend(),
    )
    generated_files.append(str(catalog_path))

    return {
        "output_dir": str(out_dir),
        "chapter_count": len(catalog_chapters),
        "total_words": total_words,
        "generated_files": generated_files,
        "asset_files": asset_files,
        "using_satya_py": using_satya_py_backend(),
    }


build_campaign_book = build_static_campaign_book


if __name__ == "__main__":
    import argparse

    parser = argparse.ArgumentParser(description="Build static Awakened Campaign Book HTML.")
    parser.add_argument("--asset-base-url", type=str, default=None)
    args = parser.parse_args()
    summary = build_static_campaign_book(asset_base_url=args.asset_base_url)
    print(
        f"Built Satya Awakened Campaign Book ({summary['chapter_count']} chapters) in {summary['output_dir']} "
        f"(satya_py active: {summary['using_satya_py']})"
    )
