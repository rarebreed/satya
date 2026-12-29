"""Shared static HTML book compiler primitives for Rules, Campaign, Examples, and Manuals books."""

from __future__ import annotations

from collections.abc import Callable, Sequence
import html
import json
import os
from pathlib import Path
from typing import Any, Final

from satya_py.rules import (
    extract_markdown_headings as _rust_extract_markdown_headings,
    render_rules_markdown_to_html as _rust_render_rules_markdown_to_html,
)

from satya_ml.signaling_client import repo_root as _default_repo_root

BOOK_ASSETS: Final[tuple[str, str]] = ("satya_book.css", "satya_book.js")


def default_repo_root() -> Path:
    """Return the workspace repository root directory."""
    return _default_repo_root()


def book_assets_dir(root: Path | None = None) -> Path:
    """Locate `crates/satya-rules-book/assets/rules_book/`."""
    candidate = (root or _default_repo_root()) / "crates" / "satya-rules-book" / "assets" / "rules_book"
    if candidate.exists():
        return candidate
    return _default_repo_root() / "crates" / "satya-rules-book" / "assets" / "rules_book"


def resolve_book_asset_prefix(asset_base_url: str | None = None) -> str:
    """Resolve the image `src=` prefix for compiled static HTML books (`../assets/` by default)."""
    candidate = (
        asset_base_url
        if asset_base_url is not None
        else os.environ.get("SATYA_BOOK_ASSET_BASE_URL", "")
    )
    cleaned = candidate.strip().rstrip("/")
    if cleaned:
        return f"{cleaned}/"
    return "../assets/"


def load_interactive_widget_html(root: Path | None = None) -> str:
    """Load the canonical interactive 2d20/Tactical-Pool HTML widget shared with `satya-rules-book`."""
    widget_path = book_assets_dir(root) / "interactive_widget.html"
    return widget_path.read_text(encoding="utf-8")


def copy_book_assets(out_dir: Path, root: Path | None = None) -> list[str]:
    """Copy `satya_book.css` and `satya_book.js` into `out_dir` and return destination paths."""
    assets_dir = book_assets_dir(root)
    copied: list[str] = []
    for asset_name in BOOK_ASSETS:
        src_asset = assets_dir / asset_name
        dst_asset = out_dir / asset_name
        if src_asset.exists():
            dst_asset.write_text(src_asset.read_text(encoding="utf-8"), encoding="utf-8")
            copied.append(str(dst_asset))
    return copied


def extract_markdown_headings(markdown_text: str) -> list[str]:
    """Extract top-level `## ` and `### ` headings outside fenced code blocks via Rust."""
    return list(_rust_extract_markdown_headings(markdown_text))


def render_markdown_to_html(markdown_text: str) -> str:
    """Render Markdown/LaTeX/Mermaid into book HTML via compiled `satya_py.rules`."""
    return str(_rust_render_rules_markdown_to_html(markdown_text))


def part_index_from_label(part_label: str) -> int:
    """Map `'Part I..VII ...'` labels to their 1-based Part integer."""
    for idx, prefix in (
        (7, "Part VII"),
        (6, "Part VI"),
        (5, "Part V"),
        (4, "Part IV"),
        (3, "Part III"),
        (2, "Part II"),
    ):
        if part_label.startswith(prefix):
            return idx
    return 1


def rewrite_links_ordered(
    rendered_html: str,
    link_pairs: Sequence[tuple[str, str]],
    extra_replacements: Sequence[tuple[str, str]] = (),
) -> str:
    """Apply ordered `href` substitutions followed by static prefix/asset normalizations."""
    out = rendered_html
    for src, dst in link_pairs:
        out = out.replace(f'href="{src}"', f'href="{dst}"')
        out = out.replace(f'href="{src}#', f'href="{dst}#')
    for old, new in extra_replacements:
        out = out.replace(old, new)
    return out


def wrap_book_page_html(
    *,
    title: str,
    active_chapter_id: str,
    body_html: str,
    specs: Sequence[dict[str, str]],
    page_title_suffix: str,
    toolbar_brand: str,
    sidebar_brand: str,
    sidebar_sub: str,
    index_nav_label: str,
    default_part_label: str,
    default_theme: str,
    theme_buttons: Sequence[tuple[str, str, str]],
    cross_links: Sequence[tuple[str, str, bool]],
    body_extra_attrs: Sequence[tuple[str, str]] = (),
    toc_toggle_label: str = "&#9776; Chapters",
    toc_toggle_title: str = "Toggle Chapters (T)",
    nav_badge_fn: Callable[[dict[str, str]], str] | None = None,
    prev_spec: dict[str, str] | None = None,
    next_spec: dict[str, str] | None = None,
) -> str:
    """Wrap rendered chapter/index HTML in the shared responsive book toolbar/sidebar/pager shell."""
    nav_items: list[str] = [
        f'<a href="index.html" class="book-nav-link {"active" if active_chapter_id == "index" else ""}">'
        f"{index_nav_label}</a>"
    ]
    current_part = ""
    chapter_num = 0
    part_label = default_part_label
    for idx, spec in enumerate(specs, start=1):
        if spec["part"] != current_part:
            current_part = spec["part"]
            nav_items.append(f'<div class="book-nav-part">{html.escape(current_part)}</div>')
        is_active = spec["chapter_id"] == active_chapter_id
        if is_active:
            chapter_num = idx
            part_label = spec["part"]
        cls = "book-nav-link active" if is_active else "book-nav-link"
        badge = nav_badge_fn(spec) if nav_badge_fn is not None else ""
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

    theme_btn_html = "".join(
        f'<button type="button" class="toolbar-btn{" is-active" if tid == default_theme else ""}" '
        f'data-set-theme="{html.escape(tid)}"'
        f'{f" title=\"{html.escape(ttitle)}\"" if ttitle else ""}>{html.escape(tlabel)}</button>'
        for tid, tlabel, ttitle in theme_buttons
    )
    cross_link_html = "".join(
        f'<a href="{html.escape(href)}"'
        f'{" target=\"_blank\" rel=\"noopener\"" if new_tab else ""}'
        f' class="book-cross-link">{label}</a>'
        for href, label, new_tab in cross_links
    )
    extra_attr_html = "\n  ".join(
        f'{attr_name}="{html.escape(attr_val)}"' for attr_name, attr_val in body_extra_attrs
    )
    extra_attr_block = f"\n  {extra_attr_html}" if extra_attr_html else ""

    part_index = part_index_from_label(part_label)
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
  <title>{esc_title} — {html.escape(page_title_suffix)}</title>
  <link rel="stylesheet" href="satya_book.css"/>
  <script defer src="satya_book.js"></script>
</head>
<body{extra_attr_block}
  data-book-theme="{html.escape(default_theme)}"
  data-book-view="spread"
  data-part-index="{part_index}"
  data-part-label="{esc_part}"
  data-chapter-num="{chapter_num}"
  data-chapter-title="{esc_title}"
  data-chapter-id="{esc_cid}"
>
  <header class="book-toolbar">
    <div class="toolbar-cluster">
      <button id="btn-toc-toggle" type="button" class="toolbar-btn" title="{html.escape(toc_toggle_title)}">{toc_toggle_label}</button>
      <a href="index.html" class="toolbar-brand">{html.escape(toolbar_brand)}</a>
      <span class="toolbar-crumb">{esc_part_short} &middot; {esc_title}</span>
    </div>
    <div class="toolbar-cluster">
      <div class="toolbar-group" role="group" aria-label="Book Theme">
        {theme_btn_html}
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
      <div class="book-brand">{html.escape(sidebar_brand)}</div>
      <div class="book-sub">{sidebar_sub}</div>
      {cross_link_html}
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


def build_toc_by_part_html(
    catalog_chapters: Sequence[dict[str, Any]],
    source_prefix: str,
    badge_fn: Callable[[dict[str, Any]], str] | None = None,
) -> str:
    """Render part-grouped Table of Contents lists from compiled `catalog_chapters`."""
    toc_sections: list[str] = []
    current_part = ""
    part_items: list[str] = []
    for idx, ch in enumerate(catalog_chapters, start=1):
        if ch["part"] != current_part:
            if part_items:
                toc_sections.append(f'<ul class="rules-list">{"".join(part_items)}</ul>')
                part_items = []
            current_part = str(ch["part"])
            toc_sections.append(f"<h3>{html.escape(current_part)}</h3>")
        badge = badge_fn(ch) if badge_fn is not None else ""
        badge_sep = f" {badge}" if badge else ""
        part_items.append(
            f'<li><strong><a href="{ch["html_file"]}">{idx}. {html.escape(str(ch["title"]))}</a></strong>{badge_sep} '
            f'<span class="rules-inline-code">{html.escape(source_prefix)}/{html.escape(str(ch["relative_path"]))}</span><br/>'
            f'{html.escape(str(ch["description"]))}</li>'
        )
    if part_items:
        toc_sections.append(f'<ul class="rules-list">{"".join(part_items)}</ul>')
    return "".join(toc_sections)


def write_catalog_json(
    out_dir: Path,
    book_title: str,
    catalog_chapters: Sequence[dict[str, Any]],
    using_satya_py: bool = True,
) -> Path:
    """Write `catalog.json` inside `out_dir` and return its path."""
    catalog_payload = {
        "book_title": book_title,
        "using_satya_py": using_satya_py,
        "chapter_count": len(catalog_chapters),
        "chapters": list(catalog_chapters),
    }
    catalog_path = out_dir / "catalog.json"
    catalog_path.write_text(json.dumps(catalog_payload, indent=2), encoding="utf-8")
    return catalog_path
