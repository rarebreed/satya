# Tab 4: Character Sheet / Status & Character Vault (`#notebook-pane-character`)

The **Character Sheet/Status** tab displays your active operator's complete Satya dossier—stats, 9-axis Psyche, skills, anatomical trauma, and equipment loadout—and manages saving, loading, importing/exporting, and binding characters to your live session via the **Character Vault**.

![Character Sheet Tab with Character Vault Panel Open](../../assets/manuals/13_tab_character_sheet_vault.png)

---

## 1. Loading a Character into the Sheet

You can populate the Character Sheet in three ways:
1. **Sync from Character Wizard**: After building or editing a character in the [Character Wizard](./05-character-wizard.md), click **Sync from Character Wizard** in the toolbar (or click **Apply to Character Sheet** inside the Wizard).
2. **Choose from `Operator Dossier` (`#char-sheet-preset-select`)**: Pick any saved character in your Character Vault directly from the dropdown.
3. **Open an NPC**: From the [NPC List](./07-npc-list.md) tab, click **Open Selected NPC in Character Sheet Tab** (GM / Solo mode).

---

## 2. Using the Character Vault (Save, Load & Bind, `.satyachar`, Portraits)

Click **Character Vault** (`#btn-char-sheet-vault-toggle`) to expand the Vault panel:

| Action | Button | What It Does |
| :--- | :--- | :--- |
| **Save to Vault** | `#char-sheet-save-vault-btn` | Saves the current character sheet to SQLite (`data/auth/users.db`) with an automatic engine legality audit. |
| **Bind / Unbind Session** | `#char-sheet-bind-session-btn` | Binds the active character to your user in the current session so the **AI GM**, **Task Roller**, and **Combat Tracker** use their real attributes, skills, and Tactical Pool envelope (`P_eff`). |
| **Load & Bind** | `Load & Bind` | Loads the selected Vault character into the sheet and binds them to your active session in one click. |
| **Refresh Vault** | `Refresh Vault` | Refreshes your saved character list from the server. |
| **Export `.satyachar`** | `#char-sheet-export-btn` | Downloads a portable `.satyachar` JSON file to back up or share your character. |
| **Import `.satyachar`** | `#char-sheet-import-file-input` | Imports a `.satyachar` JSON character file into your Vault. |
| **Upload Portrait / Asset** | `window.satyaCharSheetUploadAsset()` | Attaches a portrait or character asset to the Vault record. |

> [!TIP]
> **Always bind after creating a new character**: Creating a character in the Wizard only builds it in memory until you **Sync to Character Sheet → Open Character Vault → Save to Vault → Bind to Session** (or **Load & Bind**). Once bound, logging out and rejoining the same session preserves your character binding automatically.

---

## 3. Navigating Character Sheet Sections

Use the section tabs rendered inside `#char-sheet-stage-container` to inspect and roll directly from your sheet:
- **Overview / Attributes**: All Physical, Mental, Social, and Sensory characteristics (`1–20`), `HGT`, `MAS`, and derived metrics (`OODA`, `D_cog`, `POW`, Tactical Pool `P_base` and `T_max / C_max / F_max` ceilings).
- **9-Axis Psyche**: Bipolar trait scores (`EGO`, `SLF`, `OPN`, `BLG`, `EXT`, `CNF`, `AGG`, `TRS`, `CPS`) and morale/friction posture.
- **Skills**: Filterable by **Skill Tree** (`#char-sheet-tree-filter`) and **All vs. Trained** (`#char-sheet-skill-mode`), with direct click-to-populate into the [Task Roller](../workspace/task-roller.md).
- **Status & Trauma**: Anatomical diagram across all 13 hit zones, fatigue, blood volume (`10.0` units), fractures, and wound shock.
- **Equipment**: Equipped weapons, armor (`PR` vs. `BABT`), drones, comms, and carried mass (`kg`), including items added from the [Equipment Builder](./06-equipment-builder.md).
