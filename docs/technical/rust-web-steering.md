# Rust Web & WebAssembly Steering Guide (`satya-web`)

> [!NOTE]
> The canonical, agent-loaded fast-path task router and architectural rules for the layered frontend crates (`satya-map-art`, `satya-3d-core`, `satya-3d-diorama`, `satya-3d-assets`, `satya-ui-core`, `satya-web`, `satya-web-ssr`: `SatyaApp` one-shot SSR, `bind_window_callbacks!`, `dom.rs` / `dom_tooltip.rs` / `wgpu_shared.rs`, and host verification) live in [`.agents/skills/satya-rust-web/SKILL.md`](../../.agents/skills/satya-rust-web/SKILL.md).

## Companion Architecture Chapters (`docs/technical/satya-web/`)

- **Crate Rules**: [`crates/satya-web/AGENTS.md`](../../crates/satya-web/AGENTS.md)
- **Overview & State Map**: [`docs/technical/satya-web/README.md`](satya-web/README.md)
- **Chapters**: [`01-ssr-shell-and-theming.md`](satya-web/01-ssr-shell-and-theming.md) · [`02-3d-tactical-map-diorama.md`](satya-web/02-3d-tactical-map-diorama.md) · [`03-3d-dice-and-glb-stage.md`](satya-web/03-3d-dice-and-glb-stage.md) · [`04-character-wizard-sheet-and-vault.md`](satya-web/04-character-wizard-sheet-and-vault.md) · [`05-session-webrtc-chat-and-gm-vault.md`](satya-web/05-session-webrtc-chat-and-gm-vault.md) · [`06-2d-battlemap-art.md`](satya-web/06-2d-battlemap-art.md)
