# `satya-engine` Agent Coding & Architecture Rules

Activate [`satya-rust-engine`](../../.agents/skills/satya-rust-engine/SKILL.md) and [`satya-rust-workspace`](../../.agents/skills/satya-rust-workspace/SKILL.md) before modifying `crates/satya-engine*` or `docs/ttrpg/`.

1. **5-Crate Unidirectional DAG & Backward-Compatible Facade**:
   - **`satya-engine-core`** (`satya-schema`, `serde`, `serde_json`): `primitives`, `dice_pools`, `dice_probabilities`, `contested_cascade`, `characteristics`, `task_resolution`, `action_economy`, `action_catalog_stealth`, plus declarative macros (`define_coded_enum!`, `impl_static_catalog!`).
   - **`satya-engine-character`** (+ `satya-engine-core`): `skills_catalog`, `skills_trees`, `economy_gear`, `psyche_social`, `social_combat`, `lifepath_specialties`, `lifepath_catalog`, `lifepath_hobbies_events`, `lifepath_economy`, `character_audit`, `walkthroughs`.
   - **`satya-engine-survival`** (+ `satya-engine-core`): `status_and_triage`, `health_survival`, `environment_vehicles`, `environmental_hazards`.
   - **`satya-engine-combat`** (+ `satya-engine-core`, `satya-engine-survival`): `ballistics`, `ballistics_catalog`, `ranged_combat`, `explosives_and_arsenal`, `combat`, `combat_techniques`.
   - **`satya-engine-tech`** (+ `satya-engine-core`, `satya-engine-survival`, `satya-engine-combat`): `loadout_carry`, `engineering_design`, `electronic_warfare`, `robotics_and_ai_design`, `portable_computing`.
   - **`satya-engine`**: Umbrella facade re-exporting all 5 sub-crates, hosting `character_digest` and integration tests (`crates/satya-engine/tests/{tests,tests_domain,tests_phase2}.rs`).
2. **Shared Primitives, Static Tables, & Sign Conventions**:
   - Build on `Triad<T>`, `ContestedCheck<D>` + `TieredSaveEval::run`, `ConditionSource` + `ConditionImpact`, `define_coded_enum!`, `&'static [...]` `const` tables in `*_catalog.rs`, and `Index`/`IndexMut` on stat blocks (`crates/satya-engine-core/src/primitives.rs`).
   - Preserve exact sign conventions: `Δ_int` positive = wider failure stumble penalty (`6 + Δ_int`); direct characteristic/pool modifiers negative = penalty; `Δ_ext` / `Δ_tool` positive = harder target number (`TN_P = 31 - C_P + Δ_tool`, `TN_GM = 21 - Δ_ext`).
3. **Boundary with Extracted Sibling Crates (`satya-rules-book`, `satya-maps*`, `satya-campaign`)**:
   - `satya-engine*` must stay **setting-agnostic** and **acyclic** (never depend on `satya-maps*`, `satya-campaign`, or `satya-rules-book`). Keep `MaterialBallisticProfile` / `MATERIAL_BALLISTIC_PROFILES` (`satya-engine-combat::ballistics_catalog`), `SyntheticMetabolicMode` (`satya-engine-core::primitives`), and `LifepathBuildConfig.faction_archetype: Option<String>` (`satya-engine-character::lifepath_economy`) setting- and geometry-free.
   - `satya-rules-book` (`book-builder`) depends only on `satya-engine-core`; `satya-maps-core` depends on `satya-engine-core` + `satya-engine-survival` + `satya-engine-combat`; `satya-campaign` depends on `satya-engine-core` + `satya-engine-character`.
4. **Bidirectional `docs/ttrpg/` <-> Rust Sync (5 Registries)**:
   - When adding, renaming, or splitting any `docs/ttrpg/` chapter, update `docs/ttrpg/SUMMARY.md`, `crates/satya-rules-book/src/lib.rs` + `rules_book_html.rs`, `crates/satya-rules-book/src/bin/build_rules_book.rs`, `src/satya_ml/build_rules_book.py` + `notebooks/satya_rules_book.py`, and `src/satya_ml/ai_gm/tools.py`, then run `pixi run test-rules-book` (~1s); treat `pixi run build-book` as optional unless regenerating `docs/book/` HTML is requested or needed for changed chapters/links.
