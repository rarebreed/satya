# Tab 7: NPC List, Starter Catalog & Quick Roll-Up Generator (`#notebook-pane-npcs`)

The **NPC List** tab lets you inspect active session NPCs, load canonical campaign starter NPCs in one click, and procedurally roll up new rules-legal NPCs from natural-language prompts—with automatic **role-based and Spoiler Shield redaction**.

![NPC List Tab with Starter Catalog & Quick Roll-Up Generator](../../assets/manuals/15_tab_npc_list.png)

---

## 1. Role-Filtered Visibility & Spoiler Shield

The badge (`#npc-list-visibility-badge`) indicates what level of detail you see:
- **Players (`PLAYER` / `OBSERVER`)**: See only **Public Appearance & Apparent Demeanor**—attribute numbers, full skill trees, hidden 9-axis Psyche values, and secret agendas are redacted.
- **Human GM (`GM`) & Solo Co-GM (`SOLO_GM`)**: See full stats, **9 Bipolar Psyche Highlights** (`EGO`, `SLF`, `OPN`, `BLG`, `EXT`, `CNF`, `AGG`, `TRS`, `CPS`), and GM-only secrets.
- **Spoiler Shield (`ON` in Solo Co-GM mode)**: Redacts GM-only secrets and hidden Psyche motives so solo players can keep surprises intact while retaining table controls.

---

## 2. Inspecting Session NPCs & Loading Campaign Starters

1. **Select Session NPC (`#npc-roster-select`)**: Pick any NPC currently in the session to inspect their card (`#npc-selected-card-container`). Click **Refresh NPCs** anytime to sync newly generated AI GM NPCs.
2. **Campaign NPC Catalog (`#npc-campaign-catalog-list`)**: Lists starter NPCs from the active campaign pack (such as `awakened`) with **1-click Load into Session**.

---

## 3. Quick NPC Roll-Up Generator (`#npc-generator-panel`, GM & Solo Mode Only)

Create a complete Satya NPC in seconds:
1. **Natural-Language Description (`#npc-gen-prompt`)**: Describe personality, job, and quirks (e.g., *"Terry is a kind general MD, but needs to feel like she belongs"*).
2. **Archetype Template (`#npc-gen-template`)**: Leave on `Auto-Infer from Prompt` (`AUTO`), pick a core archetype (`MEDICAL_DOCTOR`, `COMBAT_SOLDIER`, `DETECTIVE_INVESTIGATOR`, `SYNDICATE_ENFORCER`, `STEM_ENGINEER`, `INTELLIGENCE_OPERATIVE`, `BLUE_COLLAR_TECH`, `FRONTIER_RANGER`), or choose an **Awakened Campaign Faction Archetype**.
3. **Optional Name Override (`#npc-gen-name`)** and **Adult 4-Year Career Terms (`#npc-gen-terms`)** (`1` to `4` terms, Ages `22`–`34`).
4. **Optional GM-Only Secret Agenda (`#npc-gen-secret`)**: Never exposed to non-GM players.
5. **Persist Across Sessions (`#npc-gen-persist`)**: Checked by default so the NPC persists in SQLite (`data/auth/users.db`).
6. Click **Roll Up NPC & Assign Skills + Psyche** (`#btn-generate-npc`), or click **Open Selected NPC in Character Sheet Tab** to inspect their full dossier and roll checks for them.
