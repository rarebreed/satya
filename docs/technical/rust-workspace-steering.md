# Rust Workspace Technical Steering Guide (`satya-rust-workspace`)

> [!NOTE]
> The canonical, agent-loaded rulebook for universal Satya Rust architecture, responsibility-driven modularization, `LF` (`\n`) endings, and offline Windows Cargo/PyO3/pytest commands lives in [`.agents/skills/satya-rust-workspace/SKILL.md`](../../.agents/skills/satya-rust-workspace/SKILL.md).

## Crate Rulebooks & Companion Guides

- **Root Index**: [`AGENTS.md`](../../AGENTS.md)
- **Schemas & Avro Wire Registry (`crates/satya-schema`)**: [`crates/satya-schema/AGENTS.md`](../../crates/satya-schema/AGENTS.md)
- **Game Engine & TTRPG Mechanics (`crates/satya-engine*`)**: [`satya-rust-engine` Skill](../../.agents/skills/satya-rust-engine/SKILL.md) · [`crates/satya-engine/AGENTS.md`](../../crates/satya-engine/AGENTS.md)
- **Tactical Maps & Generators (`crates/satya-maps*`)**: [`satya-maps` Skill](../../.agents/skills/satya-maps/SKILL.md) · [`crates/satya-maps/AGENTS.md`](../../crates/satya-maps/AGENTS.md)
- **Config, Apache Iggy WAL & Avro Sinks (`crates/satya-config`, `crates/satya-storage`)**: [`crates/satya-storage/AGENTS.md`](../../crates/satya-storage/AGENTS.md)
- **SQLite Session Store, AI/Cloud Bridges & Axum Signaling (`satya-session-store`, `satya-ai-bridge`, `satya-cloud-integrations`, `satya-signaling`)**: [`crates/satya-session-store/AGENTS.md`](../../crates/satya-session-store/AGENTS.md) · [`crates/satya-signaling/AGENTS.md`](../../crates/satya-signaling/AGENTS.md)
- **Frontend 2D/3D, Pure UI Core, Wasm & Leptos SSR (`satya-map-art`, `satya-3d-*`, `satya-ui-core`, `satya-web`, `satya-web-ssr`)**: [`satya-rust-web` Skill](../../.agents/skills/satya-rust-web/SKILL.md) · [`crates/satya-web/AGENTS.md`](../../crates/satya-web/AGENTS.md) · [`docs/technical/satya-web/README.md`](satya-web/README.md)
- **PyO3 Python Bindings (`crates/satya-py-*`: `bridge`, `core`, `rules-book`, `maps`, `campaign`)**: [`crates/satya-py-bridge/AGENTS.md`](../../crates/satya-py-bridge/AGENTS.md) · [`src/satya_ml/ai_gm/AGENTS.md`](../../src/satya_ml/ai_gm/AGENTS.md)
