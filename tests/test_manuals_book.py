"""Tests for the static HTML Satya User Manuals Book generator (`docs/manuals-book/`)."""

from __future__ import annotations

import json
from pathlib import Path
import re

from satya_ml.build_manuals_book import MANUAL_CHAPTER_SPECS, build_manuals_book

_REPO_ROOT = Path(__file__).resolve().parent.parent


def test_manuals_specs_cover_all_manual_markdown_files() -> None:
    """Every Markdown file under `docs/manuals/` (except README.md and SUMMARY.md) is registered."""
    expected_paths = {
        p.relative_to(_REPO_ROOT / "docs" / "manuals").as_posix()
        for p in (_REPO_ROOT / "docs" / "manuals").rglob("*.md")
        if p.name.upper() not in {"README.MD", "SUMMARY.MD"}
    }
    registered_paths = {spec["relative_path"] for spec in MANUAL_CHAPTER_SPECS}
    assert registered_paths == expected_paths
    assert len(MANUAL_CHAPTER_SPECS) == 17


def test_build_static_manuals_book_themes_links_and_screenshots(tmp_path: Path) -> None:
    """Verify 17-chapter Manuals Book build, Tactical HUD theme, assets, and screenshot/link resolution."""
    manuals_out = tmp_path / "manuals-book"
    summary = build_manuals_book(output_dir=manuals_out, repo_root=_REPO_ROOT)

    assert summary["chapter_count"] == 17
    assert len(summary["generated_files"]) == 19
    assert len(summary["asset_files"]) == 2
    assert (manuals_out / "index.html").is_file()
    assert (manuals_out / "getting_started_and_lobby.html").is_file()
    assert (manuals_out / "tab_maps.html").is_file()
    assert (manuals_out / "tab_apache_iggy.html").is_file()

    js_text = (manuals_out / "satya_book.js").read_text(encoding="utf-8")
    assert 'window.location.pathname.includes("/manuals-book")' in js_text

    index_html = (manuals_out / "index.html").read_text(encoding="utf-8")
    assert 'data-book-kind="manuals"' in index_html
    assert 'data-default-theme="tactical-hud"' in index_html
    assert 'data-book-theme="tactical-hud"' in index_html
    assert 'href="../book/index.html"' in index_html
    assert 'href="../campaign-book/index.html"' in index_html
    assert 'href="../ttrpg-examples-book/index.html"' in index_html

    catalog = json.loads((manuals_out / "catalog.json").read_text(encoding="utf-8"))
    assert catalog["chapter_count"] == 17
    assert len(catalog["chapters"]) == 17

    html_files = list(manuals_out.glob("*.html"))
    img_re = re.compile(r'<img[^>]+src="([^"]+)"')
    href_re = re.compile(r'href="([^"]+)"')
    valid_html_names = {p.name for p in html_files}

    for html_file in html_files:
        text = html_file.read_text(encoding="utf-8")
        for img_src in img_re.findall(text):
            assert img_src.startswith("../assets/manuals/"), f"Unexpected img src {img_src} in {html_file.name}"
            disk_img = _REPO_ROOT / "docs" / img_src.removeprefix("../")
            assert disk_img.is_file(), f"Missing screenshot {disk_img} referenced in {html_file.name}"

        for raw_href in href_re.findall(text):
            if raw_href.startswith(("http://", "https://", "#")):
                continue
            target = raw_href.split("#", 1)[0]
            if not target or target.endswith((".css", ".js")):
                continue
            if target.startswith("../"):
                if target.startswith(("../book/", "../campaign-book/", "../ttrpg-examples-book/")):
                    continue
                if target.startswith("../technical/"):
                    assert (_REPO_ROOT / "docs" / target.removeprefix("../")).is_file(), (
                        f"Missing technical doc {target} in {html_file.name}"
                    )
                    continue
                if target.startswith("../../"):
                    assert (_REPO_ROOT / target.removeprefix("../../")).is_file(), (
                        f"Missing repo file {target} in {html_file.name}"
                    )
                    continue
                raise AssertionError(f"Unexpected relative href {raw_href} in {html_file.name}")
            assert target in valid_html_names, f"Broken internal link {raw_href} in {html_file.name}"
