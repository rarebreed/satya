# Satya (`Satsang`) — User Manuals

> **Static HTML Book Edition**: Browse these manuals as a paginated, printable book in [`docs/manuals-book/index.html`](../manuals-book/index.html) (or via `/manuals-book/index.html` while running `pixi run serve`), alongside the [TTRPG Rules Book](../book/index.html) and [Awakened Campaign Book](../campaign-book/index.html).

Welcome to the **Satya** user manual suite. Every guide below matches the current `Satsang` web interface, workspace drawers, and 11 Tabletop Notebook tabs.

---

## Quick Navigation by Role

- **Brand-New Players**: Start with [Getting Started & Lobby](./getting-started-and-lobby.md) → [Session Chat](./workspace/session-chat.md) → [Task Roller](./workspace/task-roller.md) → [Character Wizard](./tabs/05-character-wizard.md) → [Character Sheet & Vault](./tabs/04-character-sheet.md).
- **Solo Players (`TTRPG_SOLO_AI_GM`)**: Read [AI GM User Guide](./ai-gm-user-guide.md), [Settings & Menu](./settings-and-menu.md) (Spoiler Shield & BYOK), [Maps](./tabs/01-maps.md), [NPC List](./tabs/07-npc-list.md), and [GM Docs & Scenario Director](./tabs/10-gm-docs.md).
- **Human GMs (`TTRPG` / `TTRPG_GM_AI`)**: Focus on [Maps (Draft Mode & Battlemap Editor)](./tabs/01-maps.md), [NPC List](./tabs/07-npc-list.md), [Combat Tracker](./tabs/08-combat-tracker.md), and [GM Docs & Scenario Director](./tabs/10-gm-docs.md).
- **Deployment Admins**: See [Apache Iggy, Topics & PyLance](./tabs/11-apache-iggy.md).

---

## Workspace Overview (The 3-Column Layout)

![Satya 3-Column Workspace Overview](../assets/manuals/03_workspace_overview.png)

When you join or create a session, `Satsang` opens a **3-column workspace** (`#workspace-panel`):

1. **Left Column — Tabbed Tabletop Notebook (`#notebook-column`)**: Hosts the 11 feature tabs (`Maps`, `3D Dice`, `3D Model`, `Character Sheet/Status`, `Character Wizard`, `Equipment Builder`, `NPC List`, `Combat Tracker`, `Rules & Lore`, `GM Docs`, and the opt-in `Apache Iggy` tab).
2. **Center Column (`#center-column`)**:
   - **Top**: [Session Chat](./workspace/session-chat.md) (`#chat-card`) for public roleplay, OOC questions, mixed IC/OOC prompts, private whispers, and `/roll` / `/msg` commands.
   - **Bottom**: [Task Resolution & Action Pool](./workspace/task-roller.md) (`#ttrpg-drawer`) for `2d20xN` cascade checks, Combat Techniques, and `Tempo / Control / Force` Triad allocation.
3. **Right Column (`#webrtc-dock-column`)**: [Web Cams & Audio](./workspace/webcams-and-audio.md) (`#webrtc-card`) for peer-to-peer WebRTC audio/video, Voice Activity Detection (`VAD`), and the live Session Roster.

### Resizing, Floating & Collapsing Panes

- **Resize Left vs. Center**: Drag the vertical splitter bar (`#workspace-col-splitter`) between the Notebook and Session Chat. **Double-click** the splitter to reset the column width.
- **Resize Chat vs. Task Roller**: Drag the horizontal splitter (`#center-row-splitter`) between Session Chat and Task Resolution (or focus it and press arrow keys). **Double-click** to reset.
- **Detach as Floating Window (`Float`)**: Click **Float** in the header of **Session Chat**, **Task Roller**, or **Web Cams** to pop that pane out into a draggable floating card (drag its header bar or use keyboard arrows when focused). Click **Dock** / **Float** again to snap it back into its column.
- **Collapse to Edge Rail (`Collapse ▸`)**: Click **Collapse ▸** on any right/center drawer (or toggle them from the [Hamburger Menu](./settings-and-menu.md)) to reclaim screen space. Collapsed panes appear as vertical tabs along the right edge (`#right-drawer-rails`)—click any rail tab to slide it back out.

---

## Complete Manual Directory

### Part I — Getting Started, Settings & AI GM

| Manual | Topics Covered |
| :--- | :--- |
| [1. Getting Started & Lobby](./getting-started-and-lobby.md) | Starting servers, Login/Register, Password Recovery, Google `drive.file` link, Campaigns Directory, Join Requests, Create/Resume Session, `.satyasession` backup/import |
| [2. Settings & Header Menu](./settings-and-menu.md) | Header pills, Solo Spoiler Shield, Alerts bell, Hamburger Menu, Appearance & Theme (13 themes), Chat Filters, AI GM (BYOK), AI Player (Test Bot), Advanced toggles |
| [3. AI GM User Guide](./ai-gm-user-guide.md) | How LangGraph + SQLite checkpointing saves history, Ollama vs. BYOK credentials, table modes, mixed IC/OOC prompts, logout/restart persistence matrix |

### Part II — Core Workspace Panes

| Manual | Topics Covered |
| :--- | :--- |
| [4. Session Chat](./workspace/session-chat.md) | Broadcast vs. private recipient whispers, Markdown/LaTeX/Mermaid composer, IC/OOC/GM toggles, Mixed IC+OOC blocks, `/msg`, `/roll`, `/help`, `.md`/`.json` export |
| [5. Task Roller (`2d20` & Triad)](./workspace/task-roller.md) | Searchable skills, `N`/`C`/`Δ_int`/`Δ_tool`/`Δ_ext`, Fatigue & Wound Shock, live odds readout, 30 Combat Techniques, `Tempo / Control / Force`, Advanced controls |
| [6. Web Cams & P2P Audio](./workspace/webcams-and-audio.md) | `Enable Cam/Mic`, `Mute Mic` / `Mute Video`, `Log VAD Turn` & `RMS` readout, 1-col vs. 2-col grid, Session Roster, `Disconnect` |

### Part III — Tabletop Notebook Tabs

| Tab # | Manual | Topics Covered |
| :---: | :--- | :--- |
| 1 | [Maps](./tabs/01-maps.md) | Procedural generation, **Draft Mode** → Push to Session, 3D Diorama vs. 2D Battlemap, **Battlemap Editor (`E`)** (Objects, Walls/Doors, Zones, Ground), **Save/Load `.satyamap`**, Cover `Δ_ext` → `2d20`, Miniatures |
| 2 | [3D Dice](./tabs/02-3d-dice.md) | Quick polyhedral & `2d20`–`8d20` rolls, deterministic seed sync, material/translucency, Multi-2d20 pair color palette, camera orbit/pan/zoom |
| 3 | [3D Model](./tabs/03-3d-model.md) | Built-in miniature rigs & Airlock scene, 6 shader modes, 5 lighting presets, armor tint, import/download `.glb` for Blender |
| 4 | [Character Sheet / Status](./tabs/04-character-sheet.md) | Operator Dossier picker, **Sync from Character Wizard**, **Character Vault** (`Save`, `Load & Bind`, `.satyachar` import/export, portraits), sheet sections |
| 5 | [Character Wizard](./tabs/05-character-wizard.md) | Complete 6-step character creation walkthrough (Attributes, 9-Axis Psyche, Aptitudes, 5-Stage Lifepath, 8-Tree DAG Skills, Finalize) + Wizard → Sheet → Vault workflow |
| 6 | [Equipment Builder](./tabs/06-equipment-builder.md) | Modular Weapons, Drones (AI 2.0 Core), Comms/EW, and Portable Compute; Quick Presets, Build Outcomes, Add to Character Sheet & Export JSON |
| 7 | [NPC List](./tabs/07-npc-list.md) | Role/Spoiler-Shield filtering, Starter Campaign NPC Catalog (1-click Load), Quick NPC Roll-Up Generator, Open in Character Sheet |
| 8 | [Combat Tracker](./tabs/08-combat-tracker.md) | `0.25s` Count-Up Tick timeline, `+1` / `+5` / `Reset Clock`, Stances & 30 Techniques × TCF Triad table, Active Combatants list |
| 9 | [Rules & Lore](./tabs/09-rules-and-lore.md) | TTRPG Rules Book vs. Awakened Campaign Lore reader, chapter jump, live search, standalone HTML book links, spoiler gating |
| 10 | [GM Docs & Scenario Director](./tabs/10-gm-docs.md) | Scenario Director flow modes & 12 event dials, GM Archivist Omnisearch, `GM_ONLY` Doc Vault & Google Drive Picker, Persistent GM Memories |
| 11 | [Apache Iggy, Topics & PyLance](./tabs/11-apache-iggy.md) | Opt-in Admin telemetry tab (`Settings -> Advanced`), live Avro/Iggy topic offsets, CRC-64 fingerprints, manual batch flush |
