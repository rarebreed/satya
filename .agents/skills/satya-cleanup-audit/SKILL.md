---
name: satya-cleanup-audit
description: >-
  Repeatable workspace-wide cleanup, DRY/abstraction audit, crate-boundary check,
  stub/contract parity check, and documentation link synchronization runbook for
  the Satya workspace. Activate when the user asks for a periodic cleanup review,
  DRY/drift audit, crate modularization pass, or documentation sync audit.
---

# Satya Periodic Cleanup, DRY & Drift Audit Skill (`satya-cleanup-audit`)

Use alongside [`satya-rust-workspace`](../satya-rust-workspace/SKILL.md) whenever auditing the repository for accumulated duplication, schema/type/doc drift, bloated modules, or eroding crate boundaries.

---

## 1. Parallel Read-Only Discovery Phase

Split broad workspace audits into 5 focused read-only lenses (via parallel `research` subagents or targeted `rg` passes):
1. **Engine & Schema**: Duplicate domain structs/constants, unused macros/scaffolds, `define_wire_enum!` vs. `define_flexible_wire_enum!` mismatches, hardcoded Avro versions, and `docs/ttrpg/` source links.
2. **Maps, 2D Art & 3D Assets**: `PropKind` exhaustiveness (`dressing_geom.rs`, `sprites.rs`, `map_dressing.rs`), duplicated geometry/theme tables, and `satya-maps-gen` leakage into lightweight crates.
3. **Frontend (`satya-ui-core`, `satya-web`, `satya-web-ssr`)**: Browser/Wasm leakage into `satya-ui-core`, `satya-web` leakage into `satya-web-ssr`, duplicate HTML/CSS helpers, and `bind_window_callbacks!` parity.
4. **Backend, Storage & Option B PyO3 (`satya-config`, `satya-storage`, `satya-session-store`, `satya-ai-bridge`, `satya-cloud-integrations`, `satya-signaling`, `satya-py-{bridge,core,rules-book,maps,campaign}`)**: Runtime `sqlx` in `satya-signaling`, `axum` in bridge crates, glob re-exports in `lib.rs`, crate-wide `#![allow(...)]`, Option B PyO3 crate boundary isolation (`satya-py-rules-book` -> `satya-rules-book` only; `satya-py-core` -> zero `satya-maps`/`satya-campaign`/`satya-rules-book`), and `_stubgen.py` (`_EXTENSION_STUB_SPECS`) / `enums.pyi` drift.
5. **Python Packages & PyO3 Parity (`src/satya_py/`, `src/satya_ml/`, `notebooks/`, `tests/`, `e2e/`)**:
   - **Rust↔Python Parity**: Zero duplicated Rust formulas, Dice/Stats math, TOML/SSRF config parsing, Rules Book HTML/Markdown/LaTeX/Mermaid renderers, starter NPCs, lore visibility markers, scenario defaults, or map collision/LoS validators in Python; verify `_EXTENSION_STUB_SPECS`, `enums.py`, and `tests/test_schema_contracts.py`.
   - **Shared `satya_ml` Infrastructure**: Keep cross-cutting telemetry (`telemetry.py`), LLM factories/SSL setup (`llm_models.py`), 9-axis psyche extraction (`psyche_utils.py`), book shell builders (`book_common.py`), Playwright harnesses (`playwright_harness.py`), checkpoints (`checkpoint_store.py`), stores (`session_store.py`), HTTP (`signaling_client.py`), and FastAPI scaffolding (`agent_server.py`) centralized and acyclic (`telemetry.py` never imports `signaling_client.py`).
   - **Cohesive `ai_gm/` Splits & Monkeypatch Seams**: Keep `ai_gm/` domain splits (`session_stores.py`, `maps_state.py`, `prompts_and_compaction.py`, `npc_tools.py`, `rules_and_memory_tools.py`) re-exported cleanly via `tools.py`, `maps.py`, and `graph.py` with dynamic facade helpers so test monkeypatches apply identically, and keep tests free of redundant `sys.path.insert` boilerplate (centralized in `tests/conftest.py`).

---

## 2. High-Signal Drift & Bloat Checks

- **Dead Code & Unused Abstractions**: Delete unused macros/traits/DTOs rather than keeping dormant scaffolds.
- **Exhaustive Catalog Matching**: Replace `_ =>` fallbacks on `PropKind` / domain enums with exhaustive matches so new variants trigger compile errors everywhere required.
- **Avro & Wire Safety**: Verify zero `#[serde(flatten)]` on Avro event structs and `schema_id`-grouped topic flushes in `satya-storage`.
- **Single-Source Metadata**: Keep floor/texture tables in `satya-maps-core::map_theme`, wire DTOs in `satya-schema`, and Rust->Python wire enums dynamically generated via `src/satya_py/enums.py` + `src/satya_py/_stubgen.py`.

---

## 3. Co-Move Checklist (Every Crate or Module Split)

Before considering any refactor done, synchronize all five downstream surfaces:
1. **Workspace & Crate Rules**: `AGENTS.md`, `.agents/skills/*/SKILL.md`, `crates/*/AGENTS.md`.
2. **Task Runner**: `pixi.toml` `test-*` crate lists.
3. **PyO3 Stubs**: `src/satya_py/_stubgen.py` `_EXTENSION_STUB_SPECS` + `pixi run gen-stubs` + `pixi run check-stubs` + `ast.parse` on `_{core,rules_book,maps,campaign,enums}.pyi`.
4. **Contract Tests**: Check `tests/test_schema_contracts.py` (and similar source-scanning tests) for moved `.rs` paths.
5. **Docs & Relative Links**: `README.md`, `docs/technical/satya-web/`, `docs/technical/rust-*-steering.md`, `docs/ttrpg/SUMMARY.md`, and `docs/ttrpg/**/*.md` (`> **Rust Engine Implementation**:` lines).

---

## 4. Mandatory Verification Suite (Run Sequentially on Windows)

1. **Clippy & Tests**:
   - `pixi run cargo clippy --offline --workspace --exclude satya-py-bridge --exclude satya-py-core --exclude satya-py-rules-book --exclude satya-py-maps --exclude satya-py-campaign --all-targets -- -D warnings`
   - `pixi run cargo test --offline --workspace --exclude satya-py-bridge --exclude satya-py-core --exclude satya-py-rules-book --exclude satya-py-maps --exclude satya-py-campaign --no-fail-fast`
   - `pixi run cargo check --offline -p satya-web --target wasm32-unknown-unknown`
   - `pixi run cargo clippy --offline --no-default-features -p satya-py-bridge -p satya-py-core -p satya-py-rules-book -p satya-py-maps -p satya-py-campaign --all-targets -- -D warnings`
   - `pixi run test-py-ext`
2. **Dependency Firewall (`cargo tree --offline -e normal`)**:
   - `satya-config`: no direct `apache-avro` (transitive via `satya-schema` only) and no `object_store`, `tokio`, `axum`, `sqlx`, `satya-signaling`.
   - `satya-ui-core`: no `web-sys`, `wasm-bindgen`, `js-sys`, `wgpu`, `leptos`.
   - `satya-web-ssr` & `satya-signaling`: no `satya-web`; no direct `sqlx` in `satya-signaling`.
   - `satya-3d-*`: no `satya-map-art`, no `satya-maps-gen`.
   - `satya-map-art` & `satya-session-store`: no `satya-maps-gen`.
   - `satya-ai-bridge` & `satya-cloud-integrations`: no `axum`, no direct `satya-storage`.
   - `satya-py-rules-book`: no `satya-engine*`, `satya-maps*`, `satya-campaign`.
   - `satya-py-core`: no `satya-maps*`, `satya-campaign`, `satya-rules-book`.
3. **Python & Docs**:
   - **Python Import-DAG Firewall**: Verify via `rg` that shared `src/satya_ml/*.py` infra, `src/satya_ml/{ai_player,rag,texture_gen}/`, `build_*_book.py`, and `e2e/` contain zero imports from `satya_ml.ai_gm`, and that sibling modules keep dynamic `_facade()` lookups rather than adding import cycles across `ai_gm/{graph,tools,maps}.py`.
   - `pixi run build-py`, `pixi run gen-stubs`, `pixi run check-stubs`, `pixi run pyrefly check src/satya_py src/satya_ml`, `pixi run test-py` (or `pytest -n auto --dist loadfile tests`), and `pixi run test-rules-book`.
   - Run a relative-link audit script over `AGENTS.md`, `.agents/`, `crates/*/AGENTS.md`, `docs/technical/satya-web/`, `docs/technical/rust-*-steering.md`, and `docs/ttrpg/` asserting `0` broken links.
