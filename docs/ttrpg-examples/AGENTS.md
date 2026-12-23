# `docs/ttrpg-examples/` — Human-Only Prose Play Guides (Read-Off-Limits as Spec, Required Downstream Sync)

> [!IMPORTANT]
> **Read-vs-Sync Boundary for AI Agents & Research Subagents**:
> This directory contains verbose, conversational, human-oriented play examples (`01–09`, `README.md`, `tabletop-melee-kit.html`) excluded from `STATIC_CHAPTERS` and PyLance RAG.
> - **Never read or cite as a reference**: For canonical mechanics and exact formulas, always read [`docs/ttrpg/`](../ttrpg/SUMMARY.md) and [`crates/satya-engine/`](../../crates/satya-engine/src/lib.rs).
> - **Always sync downstream on rule changes**: Whenever a task changes player-facing mechanics, skill names/trees, formulas, or combat/morale tables in `docs/ttrpg/` or `crates/satya-engine*`, use targeted `rg` on only the affected guide(s) (see the mapping table in [`.agents/skills/satya-rust-engine/SKILL.md`](../../.agents/skills/satya-rust-engine/SKILL.md)) and update them surgically following the rules below.

---

## Authoring Rules (When Explicitly Editing `docs/ttrpg-examples/`)

1. **Organize by Logical Consistency & Continuity**:
   - Keep related mechanics and continuous scenes together in one cohesive guide regardless of length; split chapters only along genuine domain or narrative boundaries. Use strict `LF` (`\n`) line endings across all Markdown files in this folder.
2. **Preserve 100% Mechanical Fidelity to `docs/ttrpg/` & `crates/satya-engine`**:
   - Never invent mechanics or alter canonical sign conventions (`Δ_int` positive = wider stumble penalty `6 + Δ_int`; `Δ_tool` and `Δ_ext` positive = harder target `TN_P = 31 - C_P + Δ_tool`, `TN_GM = 21 - Δ_ext`; direct Characteristic/Pool modifiers negative = penalty).
   - Every worked dice cascade, Tick cost, Tactical Triad allocation, ballistic value, and trauma step must reproduce the exact rules in [`docs/ttrpg/`](../ttrpg/SUMMARY.md) and [`crates/satya-engine/`](../../crates/satya-engine/src/lib.rs).
3. **Maintain RAG & Rules-Book Isolation**:
   - Do **not** register `docs/ttrpg-examples/` files in `STATIC_CHAPTERS` ([`crates/satya-rules-book/src/lib.rs`](../../crates/satya-rules-book/src/lib.rs)), `_CANONICAL_RULES_FILES` ([`src/satya_ml/ai_gm/tools.py`](../../src/satya_ml/ai_gm/tools.py)), `BOOK_CHAPTER_SPECS` ([`src/satya_ml/build_rules_book.py`](../../src/satya_ml/build_rules_book.py)), or `build_ttrpg_rules_chunks` ([`src/satya_ml/rag/corpus_builder.py`](../../src/satya_ml/rag/corpus_builder.py)) unless explicitly requested.
4. **Formatting Hygiene**:
   - Escape literal currency `$` in prose (`\$650`) or wrap dollar amounts in backticks (`` `$650` ``) so currency signs never collide with inline KaTeX/LaTeX math delimiters.
   - Always quote Mermaid node labels containing punctuation (`id["Label (Detail)"]`).
5. **Human-First Prose & Hover-Tip Acronyms**:
   - Write for human players and Game Masters rather than programmers: avoid raw Rust/engine identifiers (e.g. use *Grazing Tie*, *Floor Breach*, *Wound Shock*, or *action slowdown multiplier* instead of `GrazingTieSuccess`, `SuccessWithFloorBreach`, `wound_shock_index`, or `action_time_factor`).
   - Whenever an acronym or sheet shorthand appears, attach a hover-tip hyperlink using CommonMark link titles—for example, `[OODA](../ttrpg/02-core-mechanics/action_economy_and_ooda.md "Observe, Orient, Decide, Act — the four-step reaction loop that sets how fast you act")`—and never wrap a Markdown link in backticks.
