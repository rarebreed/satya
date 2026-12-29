"""Static HTML Rules Book generator and Python/Marimo helper bridge for `docs/ttrpg/`.

All chapter metadata, Markdown/LaTeX/Mermaid HTML rendering, heading extraction,
full-text search, and interactive 2d20xN / Tactical Triad math delegate to the
compiled Rust `satya_py` PyO3 extensions (`satya_py.rules`, `satya_py.dice`, `satya_py.combat`).
"""

from __future__ import annotations

import html
from pathlib import Path
from typing import TYPE_CHECKING, Any, Final

from satya_py.combat import (
    compute_tactical_pool_dict,
    evaluate_tactical_triad_from_dict,
)
from satya_py.dice import (
    compute_stats as _dice_compute_stats,
    evaluate_cascade_pairs_dict,
    paired_list_signed_margin_pmfs as _dice_paired_list_signed_margin_pmfs,
)
from satya_py.rules import (
    get_rules_chapter,
    list_rules_chapters,
    search_rules_book,
)

from satya_ml.book_common import (
    copy_book_assets,
    default_repo_root as _default_repo_root,
    extract_markdown_headings,
    load_interactive_widget_html,
    render_markdown_to_html,
    resolve_book_asset_prefix,
    rewrite_links_ordered,
    wrap_book_page_html,
    write_catalog_json,
)

if TYPE_CHECKING:
    from satya_py.combat import TacticalPoolDict
    from satya_py.dice import CascadeOutcomeDict


def using_satya_py_backend() -> bool:
    """Return True — the Rust ``satya_py`` Option B extensions are always active."""
    return True


BOOK_CHAPTER_SPECS: list[dict[str, str]] = [
    {
        "chapter_id": ch.chapter_id,
        "part": ch.part,
        "title": ch.title,
        "relative_path": ch.relative_path,
        "description": ch.description,
    }
    for ch in list_rules_chapters()
]

_LEGACY_CHAPTER_ALIASES: Final[dict[str, str]] = {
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

_WIDGET_CHAPTER_IDS: Final[frozenset[str]] = frozenset(
    {"tasks", "tactical_triad", "melee_combat", "ranged_combat_and_armor"}
)

_RULES_THEME_BUTTONS: Final[tuple[tuple[str, str, str], ...]] = (
    (
        "sangha-robes",
        "Sangha Robes",
        "Korean Seon grey & Japanese Zen black robes with subdued saffron borders",
    ),
    ("chan-sanctuary", "Chan Wood", ""),
    ("awakened-lotus", "Blue Lotus", ""),
    ("tactical-hud", "Tactical HUD", ""),
)

_RULES_CROSS_LINKS: Final[tuple[tuple[str, str, bool], ...]] = (
    ("../campaign-book/index.html", "Awakened Campaign Book &rarr;", False),
    ("../ttrpg-examples-book/index.html", "Guided Play Examples &rarr;", False),
    ("../manuals-book/index.html", "User Manuals &rarr;", False),
)


def load_chapter_markdown_by_id(chapter_id: str, repo_root: Path | None = None) -> str:
    """Load canonical Markdown for `chapter_id` from `docs/ttrpg/` (or embedded `satya_py.rules`)."""
    raw_norm = chapter_id.strip().lower().replace("_", "-")
    norm = _LEGACY_CHAPTER_ALIASES.get(raw_norm, raw_norm)
    root = repo_root or _default_repo_root()
    for spec in BOOK_CHAPTER_SPECS:
        if spec["chapter_id"].lower().replace("_", "-") == norm:
            path = root / "docs" / "ttrpg" / spec["relative_path"]
            if path.exists():
                return path.read_text(encoding="utf-8")

    doc = get_rules_chapter(chapter_id)
    if doc is not None:
        return str(doc.markdown)
    return f"# Chapter `{chapter_id}` not found"


def search_rules_book_python(
    query: str,
    max_results: int = 5,
    repo_root: Path | None = None,
) -> list[dict[str, Any]]:
    """Search across all 24 canonical Satya Rules Book chapters via Rust ``satya_py.rules``."""
    del repo_root  # Canonical indexed corpus is embedded in `satya-rules-book`.
    hits = search_rules_book(query, max_results)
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
    """Validate and score a `(Tempo, Control, Force)` allocation via Rust ``satya_py.combat``."""
    return evaluate_tactical_triad_from_dict(
        envelope,
        base_weapon_tc,
        tempo,
        control,
        force,
    )


def render_markdown_to_html_python(markdown_text: str) -> str:
    """Render Satya Rules Book Markdown into safe HTML via Rust ``satya_py.rules``."""
    return render_markdown_to_html(markdown_text)


def _build_chapter_link_pairs() -> list[tuple[str, str]]:
    pairs: list[tuple[str, str]] = [
        ("06-health-and-survival/movement_vehicles_and_environment.md", "movement_and_vehicles.html"),
        ("../06-health-and-survival/movement_vehicles_and_environment.md", "movement_and_vehicles.html"),
        ("movement_vehicles_and_environment.md", "movement_and_vehicles.html"),
        ("campaign/06-essays-and-comparisons/rpg_system_and_setting_comparisons.md", "../campaign-book/rpg_system_and_setting_comparisons.html"),
        ("../campaign/06-essays-and-comparisons/rpg_system_and_setting_comparisons.md", "../campaign-book/rpg_system_and_setting_comparisons.html"),
        ("../../campaign/06-essays-and-comparisons/rpg_system_and_setting_comparisons.md", "../campaign-book/rpg_system_and_setting_comparisons.html"),
        ("campaign/03-minds-and-factions/factions_of_2035.md", "../campaign-book/factions_of_2035.html"),
        ("../campaign/03-minds-and-factions/factions_of_2035.md", "../campaign-book/factions_of_2035.html"),
        ("../../campaign/03-minds-and-factions/factions_of_2035.md", "../campaign-book/factions_of_2035.html"),
        ("../campaign/SUMMARY.md", "../campaign-book/index.html"),
        ("../../campaign/SUMMARY.md", "../campaign-book/index.html"),
    ]
    for spec in BOOK_CHAPTER_SPECS:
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


_CHAPTER_LINK_PAIRS: Final[list[tuple[str, str]]] = _build_chapter_link_pairs()


def _rewrite_chapter_links(rendered_html: str, asset_base_url: str | None = None) -> str:
    """Rewrite relative `.md` and cross-book links so static Rules Book HTML stays self-contained."""
    asset_prefix = resolve_book_asset_prefix(asset_base_url)
    return rewrite_links_ordered(
        rendered_html,
        _CHAPTER_LINK_PAIRS,
        extra_replacements=(
            ('href="../../ttrpg-examples/', 'href="../ttrpg-examples/'),
            ('href="../ttrpg-examples/', 'href="../ttrpg-examples/'),
            ('href="../../campaign/', 'href="../campaign/'),
            ('src="/docs-assets/', f'src="{asset_prefix}'),
            ('src="../../assets/', f'src="{asset_prefix}'),
        ),
    )


def _wrap_book_page_html(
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
        specs=BOOK_CHAPTER_SPECS,
        page_title_suffix="Satya TTRPG Rules Book",
        toolbar_brand="SATYA // RULES BOOK",
        sidebar_brand="SATYA // RULES BOOK",
        sidebar_sub="2d20xN Cascade &amp; Tactical Triad",
        index_nav_label="0. Table of Contents &amp; Interactive Sandbox",
        default_part_label="Part I-VII: Reference & Sandbox",
        default_theme="sangha-robes",
        theme_buttons=_RULES_THEME_BUTTONS,
        cross_links=_RULES_CROSS_LINKS,
        prev_spec=prev_spec,
        next_spec=next_spec,
    )


def build_static_rules_book(
    output_dir: Path | None = None,
    repo_root: Path | None = None,
    asset_base_url: str | None = None,
) -> dict[str, Any]:
    """Compile all 24 `docs/ttrpg/` chapters into static HTML pages and `catalog.json` inside `docs/book/`."""
    root = repo_root or _default_repo_root()
    out_dir = output_dir or (root / "docs" / "book")
    out_dir.mkdir(parents=True, exist_ok=True)

    asset_files = copy_book_assets(out_dir, root=root)
    widget_html = load_interactive_widget_html(root=root)

    catalog_chapters: list[dict[str, Any]] = []
    generated_files: list[str] = []
    total_words = 0

    for idx, spec in enumerate(BOOK_CHAPTER_SPECS):
        cid = spec["chapter_id"]
        md = load_chapter_markdown_by_id(cid, repo_root=root)
        total_words += len(md.split())
        headings = extract_markdown_headings(md)
        rendered = _rewrite_chapter_links(
            render_markdown_to_html_python(md),
            asset_base_url=asset_base_url,
        )
        if cid in _WIDGET_CHAPTER_IDS:
            rendered = f"{rendered}\n{widget_html}"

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

    ref_rows: list[str] = []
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

    toc_cards = [
        f'<li><strong><a href="{ch["html_file"]}">{idx}. {html.escape(ch["title"])}</a></strong> '
        f'<span class="rules-inline-code">docs/ttrpg/{html.escape(ch["relative_path"])}</span><br/>'
        f'{html.escape(ch["description"])}</li>'
        for idx, ch in enumerate(catalog_chapters, start=1)
    ]

    summary_md_path = root / "docs" / "ttrpg" / "SUMMARY.md"
    summary_html = (
        _rewrite_chapter_links(
            render_markdown_to_html_python(summary_md_path.read_text(encoding="utf-8")),
            asset_base_url=asset_base_url,
        )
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
    {widget_html}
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

    catalog_path = write_catalog_json(
        out_dir,
        book_title="Satya: A Grounded Tabletop Role-Playing System",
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


build_rules_book = build_static_rules_book


if __name__ == "__main__":
    import argparse

    parser = argparse.ArgumentParser(description="Build static Satya TTRPG Rules Book HTML.")
    parser.add_argument("--asset-base-url", type=str, default=None)
    args = parser.parse_args()
    summary = build_static_rules_book(asset_base_url=args.asset_base_url)
    print(
        f"Built Satya Static Rules Book ({summary['chapter_count']} chapters) in {summary['output_dir']} "
        f"(satya_py active: {summary['using_satya_py']})"
    )
