# Tab 6: Modular Equipment Builder (`#notebook-pane-equipment`)

The **Equipment Builder** is a 2035 engineering workbench for designing rules-accurate **Weapons**, **Drones**, **Comms / Electronic Warfare (EW)**, and **Portable Compute** rigs—calculating mass (`kg`), cost (`$`), and access class (`CLASS_*`) in real time and adding finished gear straight to your Character Sheet.

![Modular Equipment Builder Tab](../../assets/manuals/14_tab_equipment_builder.png)

---

## 1. Equipment Categories & Quick Presets

Choose one of the 4 workbench categories at the top of `#equip-builder-stage-container`:
1. **Weapons**: Barrel, chambering/grains, action/tolerances (`τ_tol` vs. reliability), optics, suppressors, stocks, and weapon accessories (`weapon_accessory` checkboxes showing each attachment's mass and cost).
2. **Drones**: Airframe/chassis, propulsion, sensor payload, cooling, and **Onboard AI 2.0 Core** (`#equip-drone-ai`: `None (Pure Teleop / MCU)` or embodied AI core tiers).
3. **Comms / EW**: Transceivers, antennas, frequency agility, encryption, and ECM/ECCM suites.
4. **Portable Compute**: Edge compute decks, batteries, thermal dissipation, and AI/quantum co-processor modules.

Use **Quick Preset (`#equip-builder-preset-select`)** to load a baseline 2035 template before customizing individual modules.

---

## 2. Build Outcome, Telemetry & Exporting to Your Sheet

- **Build Outcome (`#equip-outcome-select`)**:
  - `Clean Standard` — Standard factory/workshop build.
  - `Masterwork Extraordinary (+1)` — High-tolerance custom tuning (`+1`).
  - `Rushed / Floor Breach (+Quirk)` — Field-expedient assembly carrying a mechanical quirk.
- **Status Pill (`#equip-builder-status-pill`)**: Continuously updates item category, total mass (`kg`), cost (`$`), and legality/access tier (`CLASS_...`).
- **Add to Character Sheet (`#btn-equip-add-sheet`)**: Equips the built item directly onto your active operator in the [Character Sheet](./04-character-sheet.md) tab.
- **Export JSON (`#btn-equip-export-json`)**: Downloads the item's structured JSON blueprint.
