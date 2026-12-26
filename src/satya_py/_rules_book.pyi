"""Auto-generated PEP 484 type stubs for the compiled Rust ``satya_py._rules_book`` PyO3 extension."""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from typing import Any


class RulesChapterDocument:
    chapter_id: str
    part: str
    title: str
    relative_path: str
    description: str
    headings: list[str]
    markdown: str
    rendered_html: str

class RulesChapterSummary:
    chapter_id: str
    part: str
    title: str
    relative_path: str
    description: str
    headings: list[str]

class RulesSearchHit:
    chapter_id: str
    chapter_title: str
    relative_path: str
    section_heading: str
    snippet: str
    score: int


# ---------------------------------------------------------------------------
# Canonical 24-chapter Rules Book catalog, channel parsing, search & Markdown rendering (`lib.rs`)
# ---------------------------------------------------------------------------

def extract_markdown_headings(markdown: str) -> list[str]: ...
def get_rules_chapter(chapter_id: str) -> RulesChapterDocument | None: ...
def list_rules_chapters() -> list[RulesChapterSummary]: ...
def parse_chat_channel_segments(markdown: str, channel_context: str = "IN_CHARACTER") -> dict[str, Any]: ...
def render_rules_markdown_to_html(markdown: str) -> str: ...
def search_rules_book(query: str, max_results: int = 5) -> list[RulesSearchHit]: ...
