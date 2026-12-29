"""Static HTML Guided Examples of Play Book generator for `docs/ttrpg-examples/`.

Compiles the 9 human-table guided play walkthroughs (`01`–`09`) plus the
cast/mental-models overview (`README.md`) and printable melee kit into
paginated HTML spreads (`docs/ttrpg-examples-book/`) sharing the
`satya_book.css` / `satya_book.js` engine and defaulting to the Chan Wood
(`chan-sanctuary`) theme.
"""

from __future__ import annotations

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
from satya_ml.build_campaign_book import CAMPAIGN_CHAPTER_SPECS
from satya_ml.build_rules_book import BOOK_CHAPTER_SPECS, using_satya_py_backend

EXAMPLES_CHAPTER_SPECS: list[dict[str, str]] = [
    {
        "chapter_id": "01_lifepath_session_zero",
        "part": "Part I: Session Zero, Dice & Action Clock",
        "title": "Guide 01: Session Zero — Lifepaths, Characteristics, Economy & Heat",
        "relative_path": "01-lifepath-session-zero.md",
        "audience": "ALL",
        "description": "35 attributes without arbitrary cutoffs; walking Mateo, Linnea, and Amara through childhood, adult terms, 17 careers, Dual Standing, [Access], and Heat.",
    },
    {
        "chapter_id": "02_cascading_dice_and_tasks",
        "part": "Part I: Session Zero, Dice & Action Clock",
        "title": "Guide 02: Cascading 2d20xN Dice, Fog of War & Always-Contested Tasks",
        "relative_path": "02-cascading-dice-and-tasks.md",
        "audience": "ALL",
        "description": "Gate Classes A/B/C, TN_P vs. hidden TN_GM, +6 momentum & stumble recovery, all 7 Contested Outcomes, KNO -> PHY teamwork, and Extended Project Clocks.",
    },
    {
        "chapter_id": "03_ooda_clock_and_stealth",
        "part": "Part I: Session Zero, Dice & Action Clock",
        "title": "Guide 03: The 0.25s Count-Up Clock, OODA & Multi-Sensory Stealth",
        "relative_path": "03-ooda-clock-and-stealth.md",
        "audience": "ALL",
        "description": "Tracking a paper Tick strip, Passive Awareness vs. Active Observation, 4-stage Alertness Ladder, acoustic surfaces, 4-Pillar OODA, interrupts, and pivots.",
    },
    {
        "chapter_id": "04_psyche_morale_and_social_combat",
        "part": "Part II: Psyche, Melee & Firefights",
        "title": "Guide 04: Psyche, Friction, Morale & Social Combat",
        "relative_path": "04-psyche-morale-and-social-combat.md",
        "audience": "ALL",
        "description": "Using the 9 Psyche axes with Discipline Friction checks, Empathy probes, Dual-Standing leverage, Doubt & Cognitive Dissonance, and Conviction Surges.",
    },
    {
        "chapter_id": "05_melee_and_tactical_triad",
        "part": "Part II: Psyche, Melee & Firefights",
        "title": "Guide 05: Close-Quarters Melee & The Tactical Triad (Tempo · Control · Force)",
        "relative_path": "05-melee-and-tactical-triad.md",
        "audience": "ALL",
        "description": "Tactical Pool Envelope & Fill, 6-Pillar Styles, Measure ladder, Suki openings, Parry/Counter/Interrupts, Kuzushi throws, shields, wounds, and D&D crossover FAQ.",
    },
    {
        "chapter_id": "06_firefights_trauma_and_survival",
        "part": "Part II: Psyche, Melee & Firefights",
        "title": "Guide 06: Firefights, Ballistics, Zero-HP Trauma & Survival",
        "relative_path": "06-firefights-trauma-and-survival.md",
        "audience": "ALL",
        "description": "Draw times, Bracing (-3 R_eff) vs. muzzle climb & jams, Kevlar PR vs. BABT, 10.0-Unit bleed, 6s CAT tourniquet, Vehicle Triad, EV fires, and field pharmacology.",
    },
    {
        "chapter_id": "07_tradecraft_contacts_cover_and_investigation",
        "part": "Part III: Tradecraft, Workshops & 2035 Electronic Warfare",
        "title": "Guide 07: Contacts, Cover Identities, Safehouses, Urban Tails & Forensics",
        "relative_path": "07-tradecraft-contacts-cover-and-investigation.md",
        "audience": "ALL",
        "description": "Calling in Contact favors (Reach, Trust, Exposure), Tier 1–4 Cover IDs & Social Stealth, 3-Leg urban tails (SDR), Faraday safehouses, and 2035 deepfake forensics.",
    },
    {
        "chapter_id": "08_engineering_workshops_and_custom_gear",
        "part": "Part III: Tradecraft, Workshops & 2035 Electronic Warfare",
        "title": "Guide 08: Workshops, Custom Hardware, Drones, AI Co-Design & Cyber-Prosthetics",
        "relative_path": "08-engineering-workshops-and-custom-gear.md",
        "audience": "ALL",
        "description": "Workshop tiers, Masterwork rifles & Prototype Quirks, custom armor & shaped charges, modular drones & C-UAS, AI Verification Debt, and clinical cyber-prosthetics.",
    },
    {
        "chapter_id": "09_electronic_warfare_and_surveillance",
        "part": "Part III: Tradecraft, Workshops & 2035 Electronic Warfare",
        "title": "Guide 09: 2035 Surveillance, Air-Gapped Hacking, Jamming & Counter-AI Electronic Warfare",
        "relative_path": "09-electronic-warfare-and-surveillance.md",
        "audience": "ALL",
        "description": "2035 Surveillance Stack & PQC encryption, Hard Air-Gap physical taps & 4-phase network intrusion, ECM vs. ECCM & R_DF triangulation, and beating fiber/AI drones.",
    },
]


def load_example_chapter_markdown_by_id(
    chapter_id: str,
    repo_root: Path | None = None,
) -> str:
    """Load canonical Markdown for `chapter_id` from `docs/ttrpg-examples/`."""
    norm = chapter_id.strip().lower().replace("-", "_")
    root = repo_root or _default_repo_root()
    for spec in EXAMPLES_CHAPTER_SPECS:
        if spec["chapter_id"].lower() == norm:
            path = root / "docs" / "ttrpg-examples" / spec["relative_path"]
            if path.exists():
                return path.read_text(encoding="utf-8")
    return f"# Play Example `{chapter_id}` not found"


def _build_examples_link_pairs() -> list[tuple[str, str]]:
    """Build ordered `(src_href, dst_href)` link rewrites from longest to shortest."""
    pairs: list[tuple[str, str]] = [
        ("../README.md", "index.html"),
        ("./README.md", "index.html"),
        ("README.md", "index.html"),
        ("../../ttrpg/SUMMARY.md", "../book/index.html"),
        ("../ttrpg/SUMMARY.md", "../book/index.html"),
        ("../../campaign/SUMMARY.md", "../campaign-book/index.html"),
        ("../campaign/SUMMARY.md", "../campaign-book/index.html"),
    ]
    for spec in BOOK_CHAPTER_SPECS:
        rel = spec["relative_path"]
        dst = f"../book/{spec['chapter_id']}.html"
        pairs.append((f"../../ttrpg/{rel}", dst))
        pairs.append((f"../ttrpg/{rel}", dst))
    for spec in CAMPAIGN_CHAPTER_SPECS:
        rel = spec["relative_path"]
        dst = f"../campaign-book/{spec['chapter_id']}.html"
        pairs.append((f"../../campaign/{rel}", dst))
        pairs.append((f"../campaign/{rel}", dst))
    for spec in EXAMPLES_CHAPTER_SPECS:
        rel = spec["relative_path"]
        dst = f"{spec['chapter_id']}.html"
        pairs.append((f"./{rel}", dst))
        pairs.append((rel, dst))
    pairs.sort(key=lambda item: len(item[0]), reverse=True)
    return pairs


_EXAMPLES_LINK_PAIRS = _build_examples_link_pairs()

_EXAMPLES_THEME_BUTTONS: Final[tuple[tuple[str, str, str], ...]] = (
    ("chan-sanctuary", "Chan Wood", ""),
    ("sangha-robes", "Sangha Robes", ""),
    ("awakened-lotus", "Blue Lotus", ""),
    ("tactical-hud", "Tactical HUD", ""),
)

_EXAMPLES_CROSS_LINKS: Final[tuple[tuple[str, str, bool], ...]] = (
    ("../book/index.html", "&larr; TTRPG Rules Book", False),
    ("../campaign-book/index.html", "Awakened Campaign Book &rarr;", False),
    ("../manuals-book/index.html", "User Manuals &rarr;", False),
    ("tabletop-melee-kit.html", "Printable Melee Kit &#8599;", True),
)

_EXAMPLES_BODY_ATTRS: Final[tuple[tuple[str, str], ...]] = (
    ("data-book-kind", "examples"),
    ("data-default-theme", "chan-sanctuary"),
    ("data-book-header", "SATYA // PLAY EXAMPLES"),
    ("data-book-footer-left", "GUIDED EXAMPLES OF PLAY"),
    ("data-book-footer-right", "SATYA // PLAY EXAMPLES"),
    ("data-book-notes-label", "Table Walkthrough // GM Coaching"),
)


def _rewrite_example_links(rendered_html: str, asset_base_url: str | None = None) -> str:
    """Rewrite relative `.md`, cross-book, and artwork asset paths for `docs/ttrpg-examples-book/`."""
    asset_prefix = resolve_book_asset_prefix(asset_base_url)
    return rewrite_links_ordered(
        rendered_html,
        _EXAMPLES_LINK_PAIRS,
        extra_replacements=(
            ('src="/docs-assets/', f'src="{asset_prefix}'),
            ('src="../../assets/', f'src="{asset_prefix}'),
        ),
    )


def _wrap_example_page_html(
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
        specs=EXAMPLES_CHAPTER_SPECS,
        page_title_suffix="Satya Guided Examples of Play",
        toolbar_brand="SATYA // PLAY EXAMPLES",
        sidebar_brand="SATYA // PLAY EXAMPLES",
        sidebar_sub="Friday-Night Table &amp; GM Coaching Walkthroughs",
        index_nav_label="0. Cast, Mental Models &amp; Guide Index",
        default_part_label="Satya Guided Examples of Play",
        default_theme="chan-sanctuary",
        theme_buttons=_EXAMPLES_THEME_BUTTONS,
        cross_links=_EXAMPLES_CROSS_LINKS,
        body_extra_attrs=_EXAMPLES_BODY_ATTRS,
        toc_toggle_label="&#9776; Guides",
        toc_toggle_title="Toggle Guides (T)",
        prev_spec=prev_spec,
        next_spec=next_spec,
    )


def build_static_examples_book(
    output_dir: Path | None = None,
    repo_root: Path | None = None,
    asset_base_url: str | None = None,
) -> dict[str, Any]:
    """Compile all 9 `docs/ttrpg-examples/` guides into static HTML pages and `catalog.json` inside `docs/ttrpg-examples-book/`."""
    root = repo_root or _default_repo_root()
    out_dir = output_dir or (root / "docs" / "ttrpg-examples-book")
    out_dir.mkdir(parents=True, exist_ok=True)

    asset_files = copy_book_assets(out_dir, root=root)

    melee_kit_src = root / "docs" / "ttrpg-examples" / "tabletop-melee-kit.html"
    if melee_kit_src.exists():
        melee_kit_dst = out_dir / "tabletop-melee-kit.html"
        melee_kit_dst.write_text(melee_kit_src.read_text(encoding="utf-8"), encoding="utf-8")
        asset_files.append(str(melee_kit_dst))

    catalog_chapters: list[dict[str, Any]] = []
    generated_files: list[str] = []
    total_words = 0

    for idx, spec in enumerate(EXAMPLES_CHAPTER_SPECS):
        cid = spec["chapter_id"]
        md = load_example_chapter_markdown_by_id(cid, repo_root=root)
        total_words += len(md.split())
        headings = extract_markdown_headings(md)
        rendered = _rewrite_example_links(
            render_markdown_to_html_python(md),
            asset_base_url=asset_base_url,
        )

        prev_spec = EXAMPLES_CHAPTER_SPECS[idx - 1] if idx > 0 else None
        next_spec = (
            EXAMPLES_CHAPTER_SPECS[idx + 1] if idx + 1 < len(EXAMPLES_CHAPTER_SPECS) else None
        )
        page_html = _wrap_example_page_html(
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
                "audience": spec["audience"],
                "description": spec["description"],
                "headings": headings,
                "html_file": f"{cid}.html",
            }
        )

    readme_md_path = root / "docs" / "ttrpg-examples" / "README.md"
    readme_html = (
        _rewrite_example_links(
            render_markdown_to_html_python(readme_md_path.read_text(encoding="utf-8")),
            asset_base_url=asset_base_url,
        )
        if readme_md_path.exists()
        else ""
    )
    toc_html = build_toc_by_part_html(catalog_chapters, "docs/ttrpg-examples")

    index_body = f"""
    {readme_html}
    <h2>Guided Play Directory</h2>
    {toc_html}
    """

    index_html = _wrap_example_page_html(
        title="Cast, Mental Models & Guide Index",
        active_chapter_id="index",
        body_html=index_body,
        prev_spec=None,
        next_spec=EXAMPLES_CHAPTER_SPECS[0],
    )
    index_path = out_dir / "index.html"
    index_path.write_text(index_html, encoding="utf-8")
    generated_files.append(str(index_path))

    catalog_path = write_catalog_json(
        out_dir,
        book_title="Satya Guided Examples of Play",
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


build_examples_book = build_static_examples_book


if __name__ == "__main__":
    import argparse

    parser = argparse.ArgumentParser(description="Build static Guided Examples of Play Book HTML.")
    parser.add_argument("--asset-base-url", type=str, default=None)
    args = parser.parse_args()
    summary = build_static_examples_book(asset_base_url=args.asset_base_url)
    print(
        f"Built Satya Guided Examples of Play Book ({summary['chapter_count']} guides) in {summary['output_dir']} "
        f"(satya_py active: {summary['using_satya_py']})"
    )
