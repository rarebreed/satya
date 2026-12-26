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

Split broad workspace audits into 4 focused read-only lenses (via parallel `research` subagents or targeted `rg` passes):
1. **Engine & Schema**: Duplicate domain structs/constants, unused macros/scaffolds, `define_wire_enum!` vs. `define_flexible_wire_enum!` mismatches, hardcoded Avro versions, and `docs/ttrpg/` source links.
2. **Maps, 2D Art & 3D Assets**: `PropKind` exhaustiveness (`dressing_geom.rs`, `sprites.rs`, `map_dressing.rs`), duplicated geometry/theme tables, and `satya-maps-gen` leakage into lightweight crates.
3. **Frontend (`satya-ui-core`, `satya-web`, `satya-web-ssr`)**: Browser/Wasm leakage into `satya-ui-core`, `satya-web` leakage into `satya-web-ssr`, duplicate HTML/CSS helpers, and `bind_window_callbacks!` parity.
4. **Backend, Storage & PyO3 (`satya-config`, `satya-storage`, `satya-session-store`, `satya-ai-bridge`, `satya-cloud-integrations`, `satya-signaling`, `satya-py`)**: Runtime `sqlx` in `satya-signaling`, `axum` in bridge crates, glob re-exports in `lib.rs`, crate-wide `#![allow(...)]`, and `_stubgen.py` / `enums.pyi` drift.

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
3. **PyO3 Stubs**: `src/satya_py/_stubgen.py` `_RUST_SOURCES` + `pixi run gen-stubs` + `pixi run check-stubs` + `ast.parse` on `_native.pyi` and `enums.pyi`.
4. **Contract Tests**: Check `tests/test_schema_contracts.py` (and similar source-scanning tests) for moved `.rs` paths.
5. **Docs & Relative Links**: `README.md`, `docs/technical/satya-web/`, `docs/technical/rust-*-steering.md`, `docs/ttrpg/SUMMARY.md`, and `docs/ttrpg/**/*.md` (`> **Rust Engine Implementation**:` lines).

---

## 4. Mandatory Verification Suite (Run Sequentially on Windows)

1. **Clippy & Tests**:
   - `pixi run cargo clippy --offline --workspace --exclude satya-py --all-targets -- -D warnings`
   - `pixi run cargo test --offline --workspace --exclude satya-py --no-fail-fast`
   - `pixi run cargo check --offline -p satya-web --target wasm32-unknown-unknown`
   - `pixi run cargo clippy --offline -p satya-py --no-default-features --all-targets -- -D warnings`
   - `pixi run cargo test --offline -p satya-py --no-default-features`
2. **Dependency Firewall (`cargo tree --offline -e normal`)**:
   - `satya-config`: no `apache-avro`, `object_store`, `tokio`.
   - `satya-ui-core`: no `web-sys`, `wasm-bindgen`, `js-sys`, `wgpu`, `leptos`.
   - `satya-web-ssr` & `satya-signaling`: no `satya-web`; no direct `sqlx` in `satya-signaling`.
   - `satya-3d-*`: no `satya-map-art`, no `satya-maps-gen`.
   - `satya-map-art` & `satya-session-store`: no `satya-maps-gen`.
   - `satya-ai-bridge` & `satya-cloud-integrations`: no `axum`, no direct `satya-storage`.
3. **Python & Docs**:
   - `pixi run build-py`, `pixi run gen-stubs`, `pixi run check-stubs`, `pixi run pyrefly check src/satya_py`, `pixi run test-py` (or `pytest -n auto --dist loadfile tests`), and `pixi run test-rules-book`.
   - Run a relative-link audit script over `AGENTS.md`, `.agents/`, `crates/*/AGENTS.md`, `docs/technical/satya-web/`, `docs/technical/rust-*-steering.md`, and `docs/ttrpg/` asserting `0` broken links.
