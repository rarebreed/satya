# Tab 10: GM Docs, Scenario Director, Omnisearch & Memories (`#notebook-pane-docs`)

The **GM Docs** tab is the Human GM and Solo Co-GM command center for pacing the **AI GM Scenario Director**, searching across every session data source with **GM Archivist Omnisearch**, uploading private `GM_ONLY` documents (including via **Google Drive Picker**), and pinning persistent **GM Memory Notes**.

![GM Docs Tab — Scenario Director, Omnisearch, Document Vault & Memories](../../assets/manuals/18_tab_gm_docs_director.png)

---

## 1. Scenario & Campaign Director (`#scenario-director-designer-panel`)

Tune how proactively the AI GM drives story momentum without railroading:
- **Quick Dial Presets**: One-click chips (`Balanced Mix`, `Combat & Tactical Heavy`, `Intrigue & High Drama`, `Investigation & Heist`).
- **Director Flow Mode (`#scenario-flow-mode`)**:
  - `Hybrid`: Alternates between adapting your planned milestones and sampling emergent weighted events.
  - `Scenario-Driven`: Adapts overarching plot milestones organically to player choices and locations.
  - `Free-Form Sandbox`: Samples purely from the 12 Event Probability Dials.
- **Campaign Premise (`#scenario-premise`)** & **Planned Scenario Milestones (`#scenario-planned-beats`)** (one beat per line).
- **Per-Turn Emergent Beat Probability (`#scenario-beat-prob`, `0–100%`)** & **Max Rabbit-Hole Turn Ceiling (`#scenario-beat-interval`, `1–20` turns)**.
- **12 Event Probability Dials (`0–100`)**: Raise weights for pillars you want more of, or set any dial to **`0`** to disable that event type completely.
- **Save & Pin Scenario Director Config (`#btn-save-scenario-director`)**: Persists configuration to `mem-scenario-director` in SQLite when **Persist Scenario Director Config** (`#scenario-persistent`) is checked.

---

## 2. GM Archivist Omnisearch

Search across every live and saved source (`#gm-omnisearch-input`) filtered by **Lookup Scope (`#gm-omnisearch-scope`)**:
`ALL`, `RULES`, `GM_DOCS`, `GM_MEMORY`, `CHARACTERS`, `NPCS`, `LORE`, `COMBAT`, or `MAP`. Click any hit in `#gm-omnisearch-results` to open the full entry in the `#gm-archivist-modal` reader.

---

## 3. `GM_ONLY` Documents (Local Files & Google Drive Picker)

Upload confidential GM briefs, NPC notes, or player backstories (`Player -> GM & AI GM Only`):
- **Local File (`#gm-doc-file-input`)**: Upload `.txt`, `.md`, `.markdown`, `.csv`, or `.tsv` (`<= 32 KB`), paste directly into `#gm-doc-content`, or load the **Demo Presets** (`Sara Dossier` / `Squad Loadout`).
- **Google Docs / Sheets (`drive.file` Single-File Scope)**: Switch `#gm-doc-source` to `Google Doc` or `Google Sheet`, paste a file ID/URL or click **Pick from Google Drive (`drive.file`)...** (`#btn-google-picker`; configure optional Client ID / Picker API Key via `#btn-toggle-google-oauth-cfg` if not set in `config/storage.toml`).
- **Persistence & Campaign Tag**: Check **Persist across sessions** (`#gm-doc-persistent`) and optionally set a **Campaign Tag / Scope** (`#gm-doc-campaign-tag`) to share documents across multiple sessions in a campaign.
- **Sanitization**: HTML, embedded images, and prompt-injection markers are automatically neutralized on ingest.

---

## 4. Persistent GM Memory Notes & Pinned AI GM Facts

Record structured facts (`<= 16 KB`) shared between Human GMs and the AI GM:
- **Title (`#gm-memory-title`)**, **Category (`#gm-memory-category`)** (`SCENE_STATE`, `NPC_SECRET`, `QUEST_HOOK`, `RULING`, `ROLLING_SUMMARY`), and **Content (`#gm-memory-content`)**.
- **Pin to AI GM Core Working Memory (`#gm-memory-pinned`)**: Keeps the note visible inside the AI GM's `[GM Vault & Session Index]` on every turn, even after long chat threads are compacted.
- **Persist across sessions (`#gm-memory-persistent`)**: Stores the note permanently in SQLite (`data/auth/users.db`) so it survives logouts and server restarts.
