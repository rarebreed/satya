"""Rules Book catalog, search, and Markdown-to-HTML rendering backed by Rust."""

from __future__ import annotations

from satya_py._native import (
    RulesChapterDocument,
    RulesChapterSummary,
    RulesSearchHit,
    get_action_mode_combat_primer,
    get_core_rules_cheatsheet,
    get_rules_chapter,
    list_rules_chapters,
    query_character_skills_digest,
    render_rules_markdown_to_html,
    search_rules_book,
)

__all__ = [
    "RulesChapterDocument",
    "RulesChapterSummary",
    "RulesSearchHit",
    "get_action_mode_combat_primer",
    "get_core_rules_cheatsheet",
    "get_rules_chapter",
    "list_rules_chapters",
    "query_character_skills_digest",
    "render_rules_markdown_to_html",
    "search_rules_book",
]
