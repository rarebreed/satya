"""Static HTML User Manuals Book generator for `docs/manuals/`.

Compiles the 17-chapter, 3-part Satya (`Satsang`) web interface and AI GM user
manuals into paginated HTML spreads (`docs/manuals-book/`) sharing the
`satya_book.css` / `satya_book.js` engine and defaulting to the `tactical-hud`
theme.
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
from satya_ml.build_campaign_book import CAMPAIGN_CHAPTER_SPECS
from satya_ml.build_rules_book import BOOK_CHAPTER_SPECS, using_satya_py_backend

MANUAL_CHAPTER_SPECS: list[dict[str, str]] = [
    {
        "chapter_id": "getting_started_and_lobby",
        "part": "Part I: Getting Started, Settings & AI GM",
        "title": "Getting Started, Authentication & Campaign Lobby",
        "relative_path": "getting-started-and-lobby.md",
        "audience": "ALL",
        "description": "Launching local servers, account registration/login, recovery, Google drive.file linking, 3-step Campaign Lobby, join requests, and .satyasession backups.",
    },
    {
        "chapter_id": "settings_and_menu",
        "part": "Part I: Getting Started, Settings & AI GM",
        "title": "Header Bar, Hamburger Menu & All Settings",
        "relative_path": "settings-and-menu.md",
        "audience": "ALL",
        "description": "Status pills, Solo Spoiler Shield, Alerts bell, pane visibility toggles, Appearance & Theme (13 palettes), Chat filters, AI GM (BYOK), AI Player bots, and Advanced switches.",
    },
    {
        "chapter_id": "ai_gm_user_guide",
        "part": "Part I: Getting Started, Settings & AI GM",
        "title": "AI GM User Guide & Session Persistence Walkthrough",
        "relative_path": "ai-gm-user-guide.md",
        "audience": "GM / SOLO",
        "description": "How LangGraph + SQLite checkpointing saves conversation history, context compaction, Ollama vs. BYOK credentials, table modes, and logout/restart persistence.",
    },
    {
        "chapter_id": "session_chat",
        "part": "Part II: Core Workspace Panes",
        "title": "Session Chat (Markdown, IC/OOC, Whispers & Commands)",
        "relative_path": "workspace/session-chat.md",
        "audience": "ALL",
        "description": "Broadcast vs. private recipient whispers, Markdown/LaTeX/Mermaid composer, IC/OOC/GM toggles, Mixed IC+OOC blocks, /msg, /roll, /help, and .md/.json exports.",
    },
    {
        "chapter_id": "task_roller",
        "part": "Part II: Core Workspace Panes",
        "title": "Task Resolution & Action Pool (2d20xN & T/C/F Triad)",
        "relative_path": "workspace/task-roller.md",
        "audience": "ALL",
        "description": "Searchable skills, 2d20xN cascade inputs, Fatigue/Wound Shock, live odds readout, 30 Combat Techniques, Tempo/Control/Force allocation, and Advanced controls.",
    },
    {
        "chapter_id": "webcams_and_audio",
        "part": "Part II: Core Workspace Panes",
        "title": "Web Cams, P2P Audio & Session Roster",
        "relative_path": "workspace/webcams-and-audio.md",
        "audience": "ALL",
        "description": "Enable Cam/Mic, Mute Mic/Video, Log VAD Turn & live RMS readout, 1-col vs. 2-col layout, Float/Collapse rails, Session Roster, and Disconnect.",
    },
    {
        "chapter_id": "tab_maps",
        "part": "Part III: Tabletop Notebook Tabs",
        "title": "Tab 1: Tactical Maps, Draft Mode & Battlemap Editor",
        "relative_path": "tabs/01-maps.md",
        "audience": "ALL",
        "description": "Procedural sector generation, Draft Mode -> Push to Session, 3D Diorama vs. 2D battlemap, Battlemap Editor (Objects, Walls/Doors, Zones, Ground), Save/Load .satyamap, Cover -> 2d20, and Miniatures.",
    },
    {
        "chapter_id": "tab_3d_dice",
        "part": "Part III: Tabletop Notebook Tabs",
        "title": "Tab 2: 3D Dice Tray, Materials & Pair Palette",
        "relative_path": "tabs/02-3d-dice.md",
        "audience": "ALL",
        "description": "Quick polyhedral & 2d20-8d20 rolls, deterministic seed sync, translucent material presets, Multi-2d20 Pair Palette, and 3D camera controls.",
    },
    {
        "chapter_id": "tab_3d_model",
        "part": "Part III: Tabletop Notebook Tabs",
        "title": "Tab 3: 3D Model Viewer & glTF (.glb) Export/Import",
        "relative_path": "tabs/03-3d-model.md",
        "audience": "ALL",
        "description": "Built-in miniature rigs & Airlock scene, 6 shader modes, 5 lighting presets, armor tint, and importing/downloading .glb models for Blender.",
    },
    {
        "chapter_id": "tab_character_sheet",
        "part": "Part III: Tabletop Notebook Tabs",
        "title": "Tab 4: Character Sheet / Status & Character Vault",
        "relative_path": "tabs/04-character-sheet.md",
        "audience": "ALL",
        "description": "Operator Dossier picker, Sync from Character Wizard, Character Vault (Save, Load & Bind, .satyachar import/export, portraits), and dossier tabs.",
    },
    {
        "chapter_id": "tab_character_wizard",
        "part": "Part III: Tabletop Notebook Tabs",
        "title": "Tab 5: 6-Step Character Creation Wizard",
        "relative_path": "tabs/05-character-wizard.md",
        "audience": "ALL",
        "description": "Full 6-step character creation walkthrough (Attributes, 9-Axis Psyche, Aptitudes, 5-Stage Lifepath, 8-Tree DAG Skills, Finalize) and Wizard -> Sheet -> Vault pipeline.",
    },
    {
        "chapter_id": "tab_equipment_builder",
        "part": "Part III: Tabletop Notebook Tabs",
        "title": "Tab 6: Modular Equipment Builder",
        "relative_path": "tabs/06-equipment-builder.md",
        "audience": "ALL",
        "description": "Designing Weapons, Drones (with AI 2.0 Core), Comms/EW, and Portable Compute; Quick Presets, Build Outcomes, Add to Character Sheet, and Export JSON.",
    },
    {
        "chapter_id": "tab_npc_list",
        "part": "Part III: Tabletop Notebook Tabs",
        "title": "Tab 7: NPC List, Starter Catalog & Quick Roll-Up Generator",
        "relative_path": "tabs/07-npc-list.md",
        "audience": "ALL",
        "description": "Role/Spoiler-Shield visibility, inspecting session NPCs, 1-click Starter Campaign NPC Catalog, Quick NPC Roll-Up Generator, and Open in Character Sheet.",
    },
    {
        "chapter_id": "tab_combat_tracker",
        "part": "Part III: Tabletop Notebook Tabs",
        "title": "Tab 8: Combat Tracker & Count-Up Tick Timeline",
        "relative_path": "tabs/08-combat-tracker.md",
        "audience": "ALL",
        "description": "0.25s Count-Up Tick clock, +1/+5/Reset controls, Stances & 30 Combat Techniques x TCF Triad reference table, and Active Combatants order.",
    },
    {
        "chapter_id": "tab_rules_and_lore",
        "part": "Part III: Tabletop Notebook Tabs",
        "title": "Tab 9: Rules Book & Awakened Campaign Lore Reader",
        "relative_path": "tabs/09-rules-and-lore.md",
        "audience": "ALL",
        "description": "Switching TTRPG Rules Book vs. Campaign Lore, jumping chapters, live full-text search, standalone HTML book links, and spoiler gating.",
    },
    {
        "chapter_id": "tab_gm_docs",
        "part": "Part III: Tabletop Notebook Tabs",
        "title": "Tab 10: Campaign — Scenario Director, Combat Simulator, Omnisearch & GM Vault",
        "relative_path": "tabs/10-gm-docs.md",
        "audience": "GM / SOLO",
        "description": "Scenario Director flow modes, Melee/Ranged Combat Simulator, game-time subjective pacing & 12 event dials, GM Archivist Omnisearch, GM_ONLY Docs & Google Drive Picker, and Persistent GM Memory Notes.",
    },
    {
        "chapter_id": "tab_apache_iggy",
        "part": "Part III: Tabletop Notebook Tabs",
        "title": "Tab 11: Apache Iggy, Topics & PyLance (Admin Telemetry)",
        "relative_path": "tabs/11-apache-iggy.md",
        "audience": "ADMIN",
        "description": "Opt-in Settings -> Advanced toggle, Admin-only access notice, live Avro/Iggy topic offsets, CRC-64 fingerprints, and manual batch flushes.",
    },
]

_AUDIENCE_BADGES: dict[str, tuple[str, str]] = {
    "ALL": ("ALL", "book-vis-badge--public"),
    "GM / SOLO": ("GM / SOLO", "book-vis-badge--arc2"),
    "ADMIN": ("ADMIN", "book-vis-badge--gm"),
}


def load_manual_chapter_markdown_by_id(
    chapter_id: str,
    repo_root: Path | None = None,
) -> str:
    """Load canonical Markdown for `chapter_id` from `docs/manuals/`."""
    norm = chapter_id.strip().lower().replace("-", "_")
    root = repo_root or _default_repo_root()
    for spec in MANUAL_CHAPTER_SPECS:
        if spec["chapter_id"].lower() == norm:
            path = root / "docs" / "manuals" / spec["relative_path"]
            if path.exists():
                return path.read_text(encoding="utf-8")
    return f"# Manual Chapter `{chapter_id}` not found"


def _build_manual_link_pairs() -> list[tuple[str, str]]:
    """Build ordered `(src_href, dst_href)` link rewrites from longest to shortest."""
    pairs: list[tuple[str, str]] = [
        ("../../README.md", "../README.md"),
        ("../README.md", "index.html"),
        ("./README.md", "index.html"),
        ("README.md", "index.html"),
        ("../SUMMARY.md", "index.html"),
        ("SUMMARY.md", "index.html"),
        ("../manuals-book/index.html", "index.html"),
        ("../technical/ai-gm-agent-design.md", "../technical/ai-gm-agent-design.md"),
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
    for spec in MANUAL_CHAPTER_SPECS:
        rel = spec["relative_path"]
        dst = f"{spec['chapter_id']}.html"
        pairs.append((f"../{rel}", dst))
        pairs.append((f"./{rel}", dst))
        pairs.append((rel, dst))
        pairs.append((f"./{Path(rel).name}", dst))
        pairs.append((Path(rel).name, dst))
    pairs.sort(key=lambda item: len(item[0]), reverse=True)
    return pairs


_MANUAL_LINK_PAIRS = _build_manual_link_pairs()

_MANUAL_THEME_BUTTONS: Final[tuple[tuple[str, str, str], ...]] = (
    ("tactical-hud", "Tactical HUD", ""),
    ("sangha-robes", "Sangha Robes", ""),
    ("awakened-lotus", "Blue Lotus", ""),
    ("chan-sanctuary", "Chan Wood", ""),
)

_MANUAL_CROSS_LINKS: Final[tuple[tuple[str, str, bool], ...]] = (
    ("../book/index.html", "&larr; TTRPG Rules Book", False),
    ("../campaign-book/index.html", "Awakened Campaign Book &rarr;", False),
    ("../ttrpg-examples-book/index.html", "Guided Play Examples &rarr;", False),
)

_MANUAL_BODY_ATTRS: Final[tuple[tuple[str, str], ...]] = (
    ("data-book-kind", "manuals"),
    ("data-default-theme", "tactical-hud"),
    ("data-book-header", "SATYA // USER MANUALS"),
    ("data-book-footer-left", "SATSANG WEB INTERFACE &amp; AI GM"),
    ("data-book-footer-right", "SATYA // USER MANUALS"),
    ("data-book-notes-label", "Operator Field Manual // Notes"),
)


def _rewrite_manual_links(rendered_html: str, asset_base_url: str | None = None) -> str:
    """Rewrite relative `.md`, cross-book, and screenshot paths for `docs/manuals-book/`."""
    asset_prefix = resolve_book_asset_prefix(asset_base_url)
    return rewrite_links_ordered(
        rendered_html,
        _MANUAL_LINK_PAIRS,
        extra_replacements=(
            ('src="/docs-assets/', f'src="{asset_prefix}'),
            ('src="../../assets/', f'src="{asset_prefix}'),
        ),
    )


def _audience_badge_html(audience: str, include_all: bool = False) -> str:
    if audience == "ALL" and not include_all:
        return ""
    label, cls = _AUDIENCE_BADGES.get(audience, ("ALL", "book-vis-badge--public"))
    return f'<span class="book-vis-badge {cls}">{html.escape(label)}</span>'


def _wrap_manual_page_html(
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
        specs=MANUAL_CHAPTER_SPECS,
        page_title_suffix="Satya User Manuals",
        toolbar_brand="SATYA // USER MANUALS",
        sidebar_brand="SATYA // USER MANUALS",
        sidebar_sub="Satsang Web UI &amp; AI GM Operator Guide",
        index_nav_label="0. Manual Overview &amp; Workspace Tour",
        default_part_label="Satya User Manuals",
        default_theme="tactical-hud",
        theme_buttons=_MANUAL_THEME_BUTTONS,
        cross_links=_MANUAL_CROSS_LINKS,
        body_extra_attrs=_MANUAL_BODY_ATTRS,
        nav_badge_fn=lambda spec: _audience_badge_html(spec["audience"], include_all=False),
        prev_spec=prev_spec,
        next_spec=next_spec,
    )


def build_static_manuals_book(
    output_dir: Path | None = None,
    repo_root: Path | None = None,
    asset_base_url: str | None = None,
) -> dict[str, Any]:
    """Compile all 17 `docs/manuals/` chapters into static HTML pages and `catalog.json` inside `docs/manuals-book/`."""
    root = repo_root or _default_repo_root()
    out_dir = output_dir or (root / "docs" / "manuals-book")
    out_dir.mkdir(parents=True, exist_ok=True)

    asset_files = copy_book_assets(out_dir, root=root)

    catalog_chapters: list[dict[str, Any]] = []
    generated_files: list[str] = []
    total_words = 0

    for idx, spec in enumerate(MANUAL_CHAPTER_SPECS):
        cid = spec["chapter_id"]
        md = load_manual_chapter_markdown_by_id(cid, repo_root=root)
        total_words += len(md.split())
        headings = extract_markdown_headings(md)
        rendered = _rewrite_manual_links(
            render_markdown_to_html_python(md),
            asset_base_url=asset_base_url,
        )

        prev_spec = MANUAL_CHAPTER_SPECS[idx - 1] if idx > 0 else None
        next_spec = (
            MANUAL_CHAPTER_SPECS[idx + 1] if idx + 1 < len(MANUAL_CHAPTER_SPECS) else None
        )
        page_html = _wrap_manual_page_html(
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

    readme_md_path = root / "docs" / "manuals" / "README.md"
    readme_html = (
        _rewrite_manual_links(
            render_markdown_to_html_python(readme_md_path.read_text(encoding="utf-8")),
            asset_base_url=asset_base_url,
        )
        if readme_md_path.exists()
        else ""
    )
    toc_html = build_toc_by_part_html(
        catalog_chapters,
        "docs/manuals",
        badge_fn=lambda ch: _audience_badge_html(str(ch["audience"]), include_all=True),
    )

    index_body = f"""
    {readme_html}
    <h2>Chapter Directory</h2>
    {toc_html}
    """

    index_html = _wrap_manual_page_html(
        title="Manual Overview & Workspace Tour",
        active_chapter_id="index",
        body_html=index_body,
        prev_spec=None,
        next_spec=MANUAL_CHAPTER_SPECS[0],
    )
    index_path = out_dir / "index.html"
    index_path.write_text(index_html, encoding="utf-8")
    generated_files.append(str(index_path))

    catalog_path = write_catalog_json(
        out_dir,
        book_title="Satya (Satsang) Web Interface & AI GM User Manuals",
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


build_manuals_book = build_static_manuals_book


if __name__ == "__main__":
    import argparse

    parser = argparse.ArgumentParser(description="Build static Satya User Manuals Book HTML.")
    parser.add_argument("--asset-base-url", type=str, default=None)
    args = parser.parse_args()
    summary = build_static_manuals_book(asset_base_url=args.asset_base_url)
    print(
        f"Built Satya User Manuals Book ({summary['chapter_count']} chapters) in {summary['output_dir']} "
        f"(satya_py active: {summary['using_satya_py']})"
    )
