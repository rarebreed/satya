# Tab 8: Combat Tracker & Count-Up Tick Timeline (`#notebook-pane-combat`)

The **Combat Tracker** tab drives Satya's continuous **`0.25s` Count-Up Tick Timeline** (`1 Tick = 0.25s`, `1 Window = 20 Ticks = 5.0s`), tracks active combatants' next-action ticks and stances, and provides a complete reference table for all **30 Combat Techniques × TCF Triad**.

![Combat Tracker Tab — Count-Up Tick Timeline & Techniques Table](../../assets/manuals/16_tab_combat_tracker.png)

---

## 1. Count-Up Tick Clock Controls

- **Round & Tick Pill (`#combat-round-pill`)**: Displays the current Round/Window and active Tick.
- **`+1 Tick` / `+5 Ticks`**: Advances the shared session clock by `1` (`0.25s`) or `5` (`1.25s`) ticks (`window.satyaAdvanceCombatTick`).
- **`Reset Clock`**: Resets the combat clock back to Round 1 / Tick 0 (`tick_delta = 0`).

---

## 2. Combat Action / Technique Selector & Active Combatants

- **Combat Action / Technique (`#ttrpg-stance`)**: Pick `Non-Combat Task (TC 10)`, one of the 5 classic stances (`MANEUVER`, `POWER`, `STABILITY`, `RANGED_AIMED`, `RANGED_SNAP`), or any of the **30 canonical Combat Techniques** (`[Category] Name (Base TC = decide + act)`). Changing this stays synchronized with `#combat-action-mode-readout` and the [Task Roller](../workspace/task-roller.md).
- **Active Combatants & Session Order (`#combat-tracker-list`)**: Lists every player and NPC combatant in the encounter ordered by `next_action_tick`, along with stance, fatigue/wound shock, and map coordinates (`(grid_x, grid_y)` / `[zone_label]`).
- **30 Combat Techniques Reference Table**: Scrollable matrix showing every technique's **Base TC (`TC_decide + TC_act`)**, **Minimum Floor / Impact (`× POW`, `Guard`, `Root`)**, and **TCF Triad Execution notes**.
