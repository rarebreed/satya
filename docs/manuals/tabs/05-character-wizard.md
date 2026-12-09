# Tab 5: 6-Step Character Creation Wizard (`#notebook-pane-wizard`)

The **Character Wizard** guides you step-by-step through creating a rules-legal Satya character—enforcing all characteristic pools, correlated height/mass, 9-axis Psyche traits, `3d6` Domain Aptitudes, chronological 5-stage Lifepaths, and 8-tree DAG skill prerequisites—and lets you sync your finished operator straight into the **Character Sheet** and **Character Vault**.

![6-Step Character Creation Wizard](../../assets/manuals/12_tab_character_wizard.png)

---

## 1. Naming & Live Telemetry Header

At the top of the Wizard:
- **Character Name (`#wiz-char-name-input`)**: Enter your operator's name (updates the live draft immediately).
- **Status Pill (`#wizard-status-pill`)**: Tracks your current step and live derived metrics (`Step 1/6 · OODA · D_cog · POW`).

---

## 2. The 6 Creation Steps

1. **Step 1 — Primary & Sensory Pools + Correlated Height (`HGT`) & Mass (`MAS`)**
   - Allocate or roll your **Physical**, **Mental**, **Sensory**, and **Social** characteristics (`1–20`, with zero artificial step-bucket cutoffs) and set correlated height and body mass.
2. **Step 2 — 9-Axis Psyche Characteristics**
   - Configure the 9 behavioral/moral traits: `EGO` (Self-Interest/Pride), `SLF` (Selflessness), `OPN` (Openness), `BLG` (Belongingness), `EXT` (Extraversion), `CNF` (Conformity), `AGG` (Aggression), `TRS` (Trust), and `CPS` (Compassion).
3. **Step 3 — Domain Aptitudes (`11 × 3d6` Drop 2 Lowest → `9` Aptitudes)**
   - Roll or assign your 9 Domain Aptitudes (`-2` to `+3`) that shape learning efficiency across skill categories.
4. **Step 4 — Chronological 5-Stage Lifepath**
   - Step through your character's chronological background (schooling, adult 4-year career terms, hobbies, `2d20` life events, and `SQM` upkeep), which sets starting skill floors and unlocks access gates.
5. **Step 5 — 8-Tree DAG Skills (`ALL`, `TRAINED`, `UNLOCKABLE`)**
   - Filter across all 8 skill trees (`TREE_1` through `TREE_8`) and view modes (`ALL`, `TRAINED`, `UNLOCKABLE`).
   - Adjust ranks with `+1` / `-1`—the engine automatically enforces academic/tree prerequisites (such as *Arithmetic* → *Algebra* → *Calculus*), `[Access]` class gates, and Stage 1–4 school floors.
6. **Step 6 — Review & Finalize**
   - Review your complete derived stats, skill roster, and legality audit before transferring the character to your sheet.

---

## 3. End-to-End Pipeline: Wizard → Character Sheet → Character Vault → Session

Once your character is ready in the Wizard:
1. Click **Apply to Character Sheet** in Step 6 (or switch to the [Character Sheet/Status](./04-character-sheet.md) tab and click **Sync from Character Wizard**).
2. On the **Character Sheet/Status** tab, verify your stats, optionally add custom gear from the [Equipment Builder](./06-equipment-builder.md), and click **Character Vault** (`#btn-char-sheet-vault-toggle`).
3. Click **Save to Vault** (`#char-sheet-save-vault-btn`) to persist the character to SQLite (`data/auth/users.db`).
4. Click **Bind to Session** (`#char-sheet-bind-session-btn`)—or select the character later from `Operator Dossier` and click **Load & Bind**—so the **AI GM**, **Task Roller**, and **Combat Tracker** recognize your character in the active session.
