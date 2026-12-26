---
name: satya-rust-workspace
description: >-
  Universal Rust architecture, modularization, and anti-bloat steering guide for all
  crates in the Satya workspace (satya-schema, satya-rules-book, satya-engine,
  satya-maps, satya-campaign, satya-web, satya-py-*, satya-signaling, satya-storage).
  Activate this skill whenever creating, modifying, or refactoring any Rust (.rs),
  Python (.py), stylesheet (.css), or documentation (.md) file in the repository.
---

# Satya Rust Workspace Steering Skill (`satya-rust-workspace`)

Canonical universal rules for **every** crate in the Satya Rust workspace (`crates/*`).

Domain-specific workflows and module maps:
- **`satya-rust-engine`**: [`.agents/skills/satya-rust-engine/SKILL.md`](../satya-rust-engine/SKILL.md)
- **`satya-rust-web`**: [`.agents/skills/satya-rust-web/SKILL.md`](../satya-rust-web/SKILL.md)
- **`satya-python-ai`**: [`.agents/skills/satya-python-ai/SKILL.md`](../satya-python-ai/SKILL.md)

---

## 1. Responsibility-Driven Modularization (Cohesion Over File Size)

1. **Design Focused Submodules Upfront**:
   - Split modules strictly by **distinct responsibility and domain ownership** — never to stay under a line-count or byte-size cap. A single-responsibility Rust module may legitimately grow large due to `rustfmt`-expanded fluent/builder chains (`sqlx::query().bind()`, `Request::builder()`, `wgpu` descriptors), exhaustive `match` arms, or ownership/borrowing scopes where extracting closures/helpers hurts clarity.
   - Never split tightly coupled handlers from their private SQL/state helpers, and never compress readable fluent chains or docstrings just to reduce line count. Navigate larger cohesive files via `rg -n` + bounded `read_file(StartLine, EndLine)` (or sequential range reads).
   - Split into companion modules only when separating genuinely independent concerns (e.g., OAuth/Picker integration vs. Document Vault CRUD, or Omnisearch UI vs. Scenario Director).
2. **Flat Companion Re-Exports Without Duplicate Glob Imports**:
   - When splitting `foo.rs` into `foo.rs` + `foo_sub.rs`, put `pub use crate::...::foo_sub::*;` in `foo.rs` and declare `pub mod foo_sub;` in the parent `lib.rs` / `mod.rs` (keeping `pub use foo::*;` in `lib.rs` / `mod.rs` without ALSO adding `pub use foo_sub::*;` there, which triggers `unused_imports` under `clippy -- -D warnings`).
3. **Crate-Level Modularization & Anti-Monolith Firewall (Unidirectional DAGs)**:
   - Keep crates focused by **dependency profile and consumer boundary** (never arbitrary line-count caps). Extract a focused library crate when a subtree has (a) heavy target/framework deps (`web-sys`, `wgpu`, `leptos`, `axum`, `sqlx`, `pyo3`) that unrelated consumers (`satya-signaling`, offline tools, tests) shouldn't pull, (b) pure CPU algorithms/contracts reusable by host tests or another crate, or (c) `> 25–30k` LOC of distinct procedural generators hurting incremental rebuilds.
   - Maintain a clean **unidirectional DAG** (e.g., `satya-schema -> satya-maps-core -> {satya-map-art, satya-3d-core -> satya-3d-diorama -> satya-3d-assets} -> satya-ui-core -> {satya-web, satya-web-ssr}` and `satya-config -> satya-storage -> satya-session-store -> {satya-ai-bridge, satya-cloud-integrations} -> satya-signaling`) so pure data, SVG/mesh math, UI formatters, persistence, and SSR templates stay independently host-testable without framework coupling.
   - **Verified Dependency Firewall (`cargo tree --offline -e normal`)**: Preserve these hard architectural boundaries whenever adding dependencies:
     - `satya-config`: zero direct `apache-avro` (transitive via `satya-schema` only) and zero `object_store`, `tokio`, `axum`, `sqlx`, or `satya-signaling`.
     - `satya-ui-core`: zero `web-sys`, `wasm-bindgen`, `js-sys`, `wgpu`, or `leptos`.
     - `satya-web-ssr` & `satya-signaling` (normal `[dependencies]`): zero `satya-web`; `satya-signaling` also keeps `sqlx` in `[dev-dependencies]` only.
     - `satya-3d-core` / `satya-3d-diorama` / `satya-3d-assets`: zero `satya-map-art` and zero `satya-maps-gen`.
     - `satya-map-art` & `satya-session-store`: zero `satya-maps-gen`.
     - `satya-ai-bridge` & `satya-cloud-integrations`: zero `axum` anywhere and zero direct `satya-storage`.

---

## 2. Density Over Boilerplate

1. **Zero Parallel Domain Types or Duplicated Formulas**:
   - Never redefine a struct, enum, geometry helper, or mathematical formula in a downstream crate (`satya-web`, `satya-signaling`, `satya-py`, `src/satya_ml/`) when a canonical definition already exists in `satya-schema` or `satya-engine` (`MapPropPlacement::footprint_m()`, `PropFootprintM`).
   - **Schema-First Wire DTOs & Validators**: Put every cross-crate REST/WS request/response DTO, canonical bounds constant, and input validator (`IssueWsTicketRequest`/`WsTicketResponse`, `validate_map_dimensions`, `MapWallEdge::in_bounds`, `MapSurfaceFeature::validate_points`, `is_campaign_default_id`, `ScenarioDirectorConfig`) once in `satya-schema` — never re-declare local `struct Req/Resp` mirrors or duplicate validation helpers in `satya-web` and `satya-signaling`.
2. **Declarative Macros & Static Lookup Tables Over Repetitive Code**:
   - Use `satya_schema::define_wire_enum!` for `SCREAMING_SNAKE_CASE` wire enums (`aliases`, `as_str`, `code`, `label`, `from_code_str`), `satya_engine::define_coded_enum!` for domain enums, `bind_window_callbacks!` for Wasm globals, and `&'static [...]` `const` slice tables instead of runtime heap `Vec` catalogs.
   - **No Stringly-Typed Modes, Parallel Tables, or Fragile UI Substring Checks**: Model finite UI tabs, interaction modes, shader/lighting presets, brushes, filter pills, and Python sprite/CLI modes as real enums (`enum NotebookTab`, `MapInteractionMode`, `TerrainBrush`, `DioramaShaderMode`, Python `StrEnum`) holding single-source metadata (`slug()`, `label()`, `icon_svg()`) rather than parallel `CONST_A`/`CONST_B` slices or `String` flags; expose explicit boolean/enum flags in `satya-schema` DTOs (e.g., `is_unloaded_campaign_npc`) rather than checking `.contains("Not Loaded")` on formatted UI subtitles.
3. **Prefer Idiomatic High-Leverage Abstractions Over Verbose Procedural Plumbing**:
   - **Rust**: Use shared traits + generic parsers (e.g., `CodedEnum` / `FromStr` generic helpers generating valid-value errors from `T::ALL`) instead of per-enum `parse_*` boilerplate; use Serde tagged enums (`#[serde(tag = "action", rename_all = "SCREAMING_SNAKE_CASE")]`) and `#[serde(flatten)]` instead of manual `serde_json::Value` field probing; use PyO3 `FromPyObject`/`IntoPyObject` newtypes or `pythonize` rather than repeated manual JSON encode/decode wrappers.
   - **Python**: Use single-source registration decorators, `ABC` (`@abstractmethod`) + structural `Protocol` contracts, PEP 695 generics (`class SessionStore[T]`) / `type` aliases / `TypedDict` / `Final` + `MappingProxyType` tables, Pydantic v2 discriminated unions (`Annotated[..., Field(discriminator=...)]`), and functional helpers (`next(...)`, `sum(...)`, pure predicates) instead of `if/elif` chains, duplicated roll/reset boilerplate, mutable lookup dicts, or untyped `params_json: str` blobs.
   - **Anti-Bloat Litmus Test (Refactors & Cross-Language Unification)**: A refactor to centralize a single source of truth or extract shared abstractions must **shrink total code**, not expand it (net negative lines outside genuinely new tests or features). Watch out for four common traps:
     1. *Hand-Copied Cross-Language Mirrors*: Never duplicate Rust enum tables, TOML/URL config validators, HTML/Markdown book renderers, or DTO definitions by hand in Python (`src/satya_py/enums.py` synthesizes all wire `StrEnum`s dynamically from `_core` at import time and relies on `src/satya_py/_stubgen.py` to generate `enums.pyi` and `_{core,rules_book,maps,campaign}.pyi` for static type checkers).
     2. *Single-Use FFI Mirror / Projection Structs*: Add `#[serde(default)]` / `#[serde(flatten)]` directly on canonical `satya-engine` / `satya-schema` structs (and use `merge_object_defaults<T>` or `impl_from_fields!` for 1:1 `#[pyclass]` projections) instead of duplicating `*Input` / `*Dict` structs in `crates/satya-py-*`. (Keep `#[pyclass] pub struct Py*` definitions non-macro because `_stubgen.py` parses struct fields directly from `.rs` text.)
     3. *Multi-Listed Registries & Sibling Containers*: Drive catalog enumeration, default construction, and validation from a single macro/table (e.g., `schema_dto_registry!`) rather than 2–3 parallel `match` lists, and share one generic backing store (`_LockedStore[K, T]`) instead of duplicating CRUD/lock methods across sibling wrappers.
     4. *Dead Stdlib Fallbacks*: Never keep `urllib` / pure-Python fallback branches alongside guaranteed `pixi.toml` dependencies (`httpx`, `satya_py._{core,rules_book,maps,campaign}`).
4. **Maximum 5–6 Positional Parameters**:
   - When a function requires more than 6 inputs (`clippy::too_many_arguments`), group related parameters into a typed configuration/context struct or a scoped builder struct (e.g., `FloorCanvas<'a>` instead of threading `edges, w, h` through every helper). Never paper over avoidable parameter sprawl with `#[expect(clippy::too_many_arguments)]`.

---

## 3. High-Signal Documentation & Identifier Conventions

1. **High-Signal Docstrings (No `#![deny(missing_docs)]`)**:
   - Include a concise `//!` module header on every `.rs` file and `///` docstrings on public entrypoints, non-obvious structs, and mathematical calculators.
   - Never enable `#![deny(missing_docs)]` or add filler docstrings on self-explanatory fields or internal plumbing.
2. **Encode Units & Scales Directly in Identifiers**:
   - Use explicit unit suffixes (`_ms`, `_us`, `_deg`, `_rad`, `_m`, `_cm`, `_mm`, `_kg`, `_grains`, `_joules`, `_liters`, `_sv`, `_usd`, `_ticks`, `_pct`).
3. **Use Optional `$(#[$meta:meta])*` in `macro_rules!`**:
   - Never require artificial docstrings via `#[doc = $doc:literal]`.

---

## 4. Editing Hygiene, Strict `LF` (`\n`), & Cross-Crate Compilation

1. **Line Endings & `.gitattributes` (`* text=auto eol=lf`)**:
   - Repository [`.gitattributes`](../../../.gitattributes) enforces `* text=auto eol=lf`, so Git already normalizes tracked text files to `LF` in the index (`i/lf`) and on fresh checkouts.
   - Write **new** files with `LF` (`\n`) and never use PowerShell `Set-Content` / `Out-File` (or `"..."` strings containing backticks/`$`). Do **not** waste extra audit or conversion passes rewriting existing Windows working-tree files (`w/crlf`) unless a byte-exact test, parser, or shell script requires `LF` on disk (and if you do need to rewrite one in the Windows sandbox, prefer `write_file(..., Overwrite: true)` or atomic temp-file + `os.replace(...)`, since `path.write_bytes(...)` `O_TRUNC` can fail with `OSError: [Errno 22]`).
2. **Never Issue Parallel `edit_file` Calls on the Same File**:
   - On Windows, apply multiple edits to different regions of the same file sequentially, or combine them safely so stale targets/handles cannot conflict.
3. **Run Cross-Crate `cargo check --offline` Early**:
   - After modifying any shared DTO (`satya-schema`) or engine signature (`satya-engine`), immediately run `cargo check --offline` across downstream crates before writing more code.
4. **Test-Only Imports & Avoiding `cargo fix --all-targets` Traps**:
   - Keep imports used exclusively by unit tests inside `#[cfg(test)] mod tests` rather than at module top level. Avoid running `cargo fix --all-targets` blindly on crates with large `#[cfg(test)]` suites (it strips top-level imports unused by lib targets and breaks test compilation).

---

## 5. Pixi Verification & Git Worktree Workflow

Always invoke tools via `pixi run ...` (never call `.pixi/envs/default/*.exe` directly or hardcode external `uv` Python paths). Run Cargo invocations sequentially so `target/` locks do not contend:

### Scoped Verification Matrix (Fast Path Before Full Suites)

| Change Scope | Exact Fast Commands | Avoid Running Unnecessarily |
| :--- | :--- | :--- |
| **Non-embedded Docs Only** (`docs/campaign/`, `docs/ttrpg-examples/`, `docs/technical/`, `README.md`) | Link/anchor validation; `pixi run build-rag` (only if `docs/campaign/` changed); targeted `PYTHONPATH=src pixi run python -m pytest tests/test_awakened_part1_and_hybrid_rag.py tests/test_phase1_2_awakened_hooks_and_maps.py` | **Zero** `cargo clippy` / `cargo test`, **zero** `satya-signaling` integration suites, and avoid `pixi run test-py` / `build-book` (`build-py` `--release` trigger) |
| **Rules Book Markdown** (`docs/ttrpg/*.md` — embedded via `include_str!` in `satya-rules-book`) | `pixi run test-rules-book` (~1s) | Full `satya-engine` / `satya-maps` suites, `satya-signaling` integration tests, and `pixi run build-book` (optional/on-demand only) |
| **Python-Only** (`src/satya_ml/`, `tests/` without `.rs` or `docs/ttrpg/` edits) | `pixi run pyrefly check <edited_files>` and `PYTHONPATH=src pixi run python -m pytest <targeted_files_or_-n_auto>` | `pixi run test-py` (forces `depends-on = ["build-py"]` release Rust build) |
| **Targeted Rust Crate Edits** (`crates/satya-{signaling,engine,maps,campaign,rules-book}`) | `pixi run test-{rules-book,engine,maps,campaign}` or filtered `pixi run cargo test --offline -p <crate> <filter>` while iterating | Full multi-crate `clippy` / `test` suites until cross-crate verification or explicit full-suite checks are needed |

- **Core Rust Workspace (non-PyO3 crates)**:
  ```powershell
  pixi run cargo clippy --offline --workspace --exclude satya-py-bridge --exclude satya-py-core --exclude satya-py-rules-book --exclude satya-py-maps --exclude satya-py-campaign --all-targets -- -D warnings
  pixi run cargo test --offline --workspace --exclude satya-py-bridge --exclude satya-py-core --exclude satya-py-rules-book --exclude satya-py-maps --exclude satya-py-campaign --no-fail-fast
  ```
- **Option B PyO3 Extensions (`satya-py-{bridge,core,rules-book,maps,campaign}`)**: use `--no-default-features` (`auto-initialize` off) for Rust unit tests/clippy, and `pixi run build-py` to compile release extensions into `src/satya_py/_{core,rules_book,maps,campaign}.pyd`:
  ```powershell
  pixi run cargo clippy --offline --no-default-features -p satya-py-bridge -p satya-py-core -p satya-py-rules-book -p satya-py-maps -p satya-py-campaign --all-targets -- -D warnings
  pixi run test-py-ext
  pixi run build-py
  ```
- **Python Static Check, RAG Index & Parallel Pytest (`pytest-xdist`)**:
  ```powershell
  pixi run pyrefly check src/satya_ml tests
  pixi run build-rag
  pixi run test-py
  ```
- **Git Worktrees**: Branch worktrees (`worktrees/satya/<branch>`) reference the primary `.git` directory where `main` is checked out (`git worktree list`). Never run `git checkout main` inside a branch worktree; merge `main` into a feature worktree with `git merge main`, and merge a feature branch back into `main` via `git -C <main-worktree-path> merge <branch>`.
