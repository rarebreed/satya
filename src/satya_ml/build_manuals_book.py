"""Static HTML User Manuals Book generator for `docs/manuals/`.

Compiles the 17-chapter, 3-part Satya (`Satsang`) web interface and AI GM user
manuals into paginated HTML spreads (`docs/manuals-book/`) sharing the
`satya_book.css` / `satya_book.js` engine and defaulting to the `tactical-hud`
theme.
"""

from __future__ import annotations

import html
import json
from pathlib import Path
from typing import Any

from satya_ml.build_campaign_book import CAMPAIGN_CHAPTER_SPECS
from satya_ml.build_rules_book import (
    BOOK_CHAPTER_SPECS,
    _default_repo_root,
    extract_markdown_headings,
    render_markdown_to_html_python,
    using_satya_py_backend,
)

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


def _rewrite_manual_links(rendered_html: str) -> str:
    """Rewrite relative `.md`, cross-book, and screenshot paths for `docs/manuals-book/`."""
    out = rendered_html
    for src, dst in _MANUAL_LINK_PAIRS:
        out = out.replace(f'href="{src}"', f'href="{dst}"')
        out = out.replace(f'href="{src}#', f'href="{dst}#')
    out = out.replace('src="/docs-assets/', 'src="../assets/')
    out = out.replace('src="../../assets/', 'src="../assets/')
    return out


def _part_index_from_label(part_label: str) -> int:
    if part_label.startswith("Part III"):
        return 3
    if part_label.startswith("Part II"):
        return 2
    return 1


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
    nav_items: list[str] = [
        f'<a href="index.html" class="book-nav-link {"active" if active_chapter_id == "index" else ""}">'
        "0. Manual Overview &amp; Workspace Tour</a>"
    ]
    current_part = ""
    chapter_num = 0
    part_label = "Satya User Manuals"
    for idx, spec in enumerate(MANUAL_CHAPTER_SPECS, start=1):
        if spec["part"] != current_part:
            current_part = spec["part"]
            nav_items.append(f'<div class="book-nav-part">{html.escape(current_part)}</div>')
        is_active = spec["chapter_id"] == active_chapter_id
        if is_active:
            chapter_num = idx
            part_label = spec["part"]
        cls = "book-nav-link active" if is_active else "book-nav-link"
        badge = _audience_badge_html(spec["audience"], include_all=False)
        nav_items.append(
            f'<a href="{spec["chapter_id"]}.html" class="{cls}">'
            f"{idx}. {html.escape(spec['title'])}{badge}</a>"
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
  <title>{esc_title} — Satya User Manuals</title>
  <link rel="stylesheet" href="satya_book.css"/>
  <script defer src="satya_book.js"></script>
</head>
<body
  data-book-kind="manuals"
  data-default-theme="tactical-hud"
  data-book-theme="tactical-hud"
  data-book-view="spread"
  data-book-header="SATYA // USER MANUALS"
  data-book-footer-left="SATSANG WEB INTERFACE &amp; AI GM"
  data-book-footer-right="SATYA // USER MANUALS"
  data-book-notes-label="Operator Field Manual // Notes"
  data-part-index="{part_index}"
  data-part-label="{esc_part}"
  data-chapter-num="{chapter_num}"
  data-chapter-title="{esc_title}"
  data-chapter-id="{esc_cid}"
>
  <header class="book-toolbar">
    <div class="toolbar-cluster">
      <button id="btn-toc-toggle" type="button" class="toolbar-btn" title="Toggle Chapters (T)">&#9776; Chapters</button>
      <a href="index.html" class="toolbar-brand">SATYA // USER MANUALS</a>
      <span class="toolbar-crumb">{esc_part_short} &middot; {esc_title}</span>
    </div>
    <div class="toolbar-cluster">
      <div class="toolbar-group" role="group" aria-label="Book Theme">
        <button type="button" class="toolbar-btn is-active" data-set-theme="tactical-hud">Tactical HUD</button>
        <button type="button" class="toolbar-btn" data-set-theme="sangha-robes">Sangha Robes</button>
        <button type="button" class="toolbar-btn" data-set-theme="awakened-lotus">Blue Lotus</button>
        <button type="button" class="toolbar-btn" data-set-theme="chan-sanctuary">Chan Wood</button>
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
      <div class="book-brand">SATYA // USER MANUALS</div>
      <div class="book-sub">Satsang Web UI &amp; AI GM Operator Guide</div>
      <a href="../book/index.html" class="book-cross-link">&larr; TTRPG Rules Book</a>
      <a href="../campaign-book/index.html" class="book-cross-link">Awakened Campaign Book &rarr;</a>
      <a href="../ttrpg-examples-book/index.html" class="book-cross-link">Guided Play Examples &rarr;</a>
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


def build_static_manuals_book(
    output_dir: Path | None = None,
    repo_root: Path | None = None,
) -> dict[str, Any]:
    """Compile all 17 `docs/manuals/` chapters into static HTML pages and `catalog.json` inside `docs/manuals-book/`."""
    root = repo_root or _default_repo_root()
    out_dir = output_dir or (root / "docs" / "manuals-book")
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

    for idx, spec in enumerate(MANUAL_CHAPTER_SPECS):
        cid = spec["chapter_id"]
        md = load_manual_chapter_markdown_by_id(cid, repo_root=root)
        total_words += len(md.split())
        headings = extract_markdown_headings(md)
        rendered = _rewrite_manual_links(render_markdown_to_html_python(md))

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
        _rewrite_manual_links(render_markdown_to_html_python(readme_md_path.read_text(encoding="utf-8")))
        if readme_md_path.exists()
        else ""
    )

    toc_sections: list[str] = []
    current_part = ""
    part_items: list[str] = []
    for idx, ch in enumerate(catalog_chapters, start=1):
        if ch["part"] != current_part:
            if part_items:
                toc_sections.append(f'<ul class="rules-list">{"".join(part_items)}</ul>')
                part_items = []
            current_part = ch["part"]
            toc_sections.append(f"<h3>{html.escape(current_part)}</h3>")
        badge = _audience_badge_html(ch["audience"], include_all=True)
        part_items.append(
            f'<li><strong><a href="{ch["html_file"]}">{idx}. {html.escape(ch["title"])}</a></strong> {badge} '
            f'<span class="rules-inline-code">docs/manuals/{html.escape(ch["relative_path"])}</span><br/>'
            f'{html.escape(ch["description"])}</li>'
        )
    if part_items:
        toc_sections.append(f'<ul class="rules-list">{"".join(part_items)}</ul>')

    index_body = f"""
    {readme_html}
    <h2>Chapter Directory</h2>
    {"".join(toc_sections)}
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

    catalog_payload = {
        "book_title": "Satya (Satsang) Web Interface & AI GM User Manuals",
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


build_manuals_book = build_static_manuals_book


if __name__ == "__main__":
    summary = build_static_manuals_book()
    print(
        f"Built Satya User Manuals Book ({summary['chapter_count']} chapters) in {summary['output_dir']} "
        f"(satya_py active: {summary['using_satya_py']})"
    )
