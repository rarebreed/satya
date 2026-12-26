"""Rules Book catalog, search, channel parsing, and Markdown-to-HTML rendering backed by Rust."""

from __future__ import annotations

from satya_py._loader import ensure_extension_loaded

ensure_extension_loaded("_rules_book")
ensure_extension_loaded("_core")

from satya_py._core import (  # noqa: E402
    get_action_mode_combat_primer,
    get_core_rules_cheatsheet_base,
    query_character_skills_digest,
)
from satya_py._rules_book import (  # noqa: E402
    RulesChapterDocument,
    RulesChapterSummary,
    RulesSearchHit,
    extract_markdown_headings,
    get_rules_chapter,
    list_rules_chapters,
    parse_chat_channel_segments,
    render_rules_markdown_to_html,
    search_rules_book,
)


def get_core_rules_cheatsheet(pack_name: str | None = None) -> str:
    """Return the Satya Core Rules & 10 Skill Categories Cheat-Sheet plus active campaign primer."""
    _campaign = ensure_extension_loaded("_campaign")
    core = get_core_rules_cheatsheet_base()
    hint = _campaign.get_campaign_setting_hint(pack_name)
    return f"{core}\n{hint}"


__all__ = [
    "RulesChapterDocument",
    "RulesChapterSummary",
    "RulesSearchHit",
    "extract_markdown_headings",
    "get_action_mode_combat_primer",
    "get_core_rules_cheatsheet",
    "get_core_rules_cheatsheet_base",
    "get_rules_chapter",
    "list_rules_chapters",
    "parse_chat_channel_segments",
    "query_character_skills_digest",
    "render_rules_markdown_to_html",
    "search_rules_book",
]
