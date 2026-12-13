"""Tests for the static HTML Guided Examples of Play Book generator (`docs/ttrpg-examples-book/`)."""

from __future__ import annotations

import json
from pathlib import Path
import re

from satya_ml.build_campaign_book import build_campaign_book
from satya_ml.build_examples_book import EXAMPLES_CHAPTER_SPECS, build_examples_book
from satya_ml.build_rules_book import build_rules_book

_REPO_ROOT = Path(__file__).resolve().parent.parent


def test_examples_specs_cover_all_example_markdown_files() -> None:
    """Every Markdown file under `docs/ttrpg-examples/` (except README.md and AGENTS.md) is registered."""
    expected_paths = {
        p.relative_to(_REPO_ROOT / "docs" / "ttrpg-examples").as_posix()
        for p in (_REPO_ROOT / "docs" / "ttrpg-examples").rglob("*.md")
        if p.name.upper() not in {"README.MD", "AGENTS.MD", "SUMMARY.MD"}
    }
    registered_paths = {spec["relative_path"] for spec in EXAMPLES_CHAPTER_SPECS}
    assert registered_paths == expected_paths
    assert len(EXAMPLES_CHAPTER_SPECS) == 9


def test_build_static_examples_book_themes_links_hover_tips_and_assets(tmp_path: Path) -> None:
    """Verify 9-guide Examples Book build, Chan Wood theme, hover-tip titles, and link/asset resolution."""
    rules_out = tmp_path / "book"
    campaign_out = tmp_path / "campaign-book"
    examples_out = tmp_path / "ttrpg-examples-book"

    build_rules_book(output_dir=rules_out, repo_root=_REPO_ROOT)
    build_campaign_book(output_dir=campaign_out, repo_root=_REPO_ROOT)
    summary = build_examples_book(output_dir=examples_out, repo_root=_REPO_ROOT)

    assert summary["chapter_count"] == 9
    assert len(summary["generated_files"]) == 11
    assert (examples_out / "index.html").is_file()
    assert (examples_out / "01_lifepath_session_zero.html").is_file()
    assert (examples_out / "05_melee_and_tactical_triad.html").is_file()
    assert (examples_out / "09_electronic_warfare_and_surveillance.html").is_file()
    assert (examples_out / "tabletop-melee-kit.html").is_file()
    assert (examples_out / "satya_book.css").is_file()
    assert (examples_out / "satya_book.js").is_file()

    js_text = (examples_out / "satya_book.js").read_text(encoding="utf-8")
    assert 'window.location.pathname.includes("/ttrpg-examples-book")' in js_text
    assert "colCount === 3 && textLen / rowCount > 120" in js_text

    index_html = (examples_out / "index.html").read_text(encoding="utf-8")
    assert 'data-book-kind="examples"' in index_html
    assert 'data-default-theme="chan-sanctuary"' in index_html
    assert 'data-book-theme="chan-sanctuary"' in index_html
    assert 'href="../book/index.html"' in index_html
    assert 'href="../campaign-book/index.html"' in index_html
    assert 'href="../manuals-book/index.html"' in index_html
    assert 'href="tabletop-melee-kit.html"' in index_html

    # Verify CommonMark hover-tip titles with nested parens render clean href + title attrs
    assert 'href="../book/characteristics.html"' in index_html
    assert "striking force: (Force × Speed) / 10" in index_html

    rules_index_html = (rules_out / "index.html").read_text(encoding="utf-8")
    assert 'href="../ttrpg-examples-book/index.html"' in rules_index_html

    campaign_index_html = (campaign_out / "index.html").read_text(encoding="utf-8")
    assert 'href="../ttrpg-examples-book/index.html"' in campaign_index_html

    catalog = json.loads((examples_out / "catalog.json").read_text(encoding="utf-8"))
    assert catalog["chapter_count"] == 9
    assert len(catalog["chapters"]) == 9

    html_files = [p for p in examples_out.glob("*.html") if p.name != "tabletop-melee-kit.html"]
    img_re = re.compile(r'<img[^>]+src="([^"]+)"')
    href_re = re.compile(r'href="([^"]+)"')
    valid_html_names = {p.name for p in examples_out.glob("*.html")}
    existing_rules_html = {p.name for p in rules_out.glob("*.html")}
    existing_campaign_html = {p.name for p in campaign_out.glob("*.html")}

    for html_file in html_files:
        text = html_file.read_text(encoding="utf-8")
        assert "&amp;amp;" not in text
        for img_src in img_re.findall(text):
            assert img_src.startswith("../assets/"), f"Unexpected img src {img_src} in {html_file.name}"
            disk_img = _REPO_ROOT / "docs" / img_src.removeprefix("../")
            assert disk_img.is_file(), f"Missing image {disk_img} referenced in {html_file.name}"

        for raw_href in href_re.findall(text):
            assert "&quot;" not in raw_href, f"Malformed href containing &quot;: {raw_href} in {html_file.name}"
            if raw_href.startswith(("http://", "https://", "#")):
                continue
            target = raw_href.split("#", 1)[0]
            if not target or target.endswith((".css", ".js")):
                continue
            if target.startswith("../book/"):
                assert target[len("../book/") :] in existing_rules_html, f"{html_file.name}: missing {raw_href}"
            elif target.startswith("../campaign-book/"):
                assert target[len("../campaign-book/") :] in existing_campaign_html, f"{html_file.name}: missing {raw_href}"
            elif target == "../manuals-book/index.html":
                continue
            elif target.startswith("../../"):
                assert (_REPO_ROOT / target.removeprefix("../../")).is_file(), (
                    f"Missing repo file {target} in {html_file.name}"
                )
            elif target.endswith(".html"):
                assert target in valid_html_names, f"Broken internal link {raw_href} in {html_file.name}"
            else:
                raise AssertionError(f"Unexpected relative href {raw_href} in {html_file.name}")
