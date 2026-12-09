# Task Resolution & Action Pool (`#ttrpg-drawer`)

The **Task Resolution & Action Pool** drawer at the bottom of the center column runs authoritative Satya `2d20xN` cascade skill checks and Combat Action Mode (`Tempo / Control / Force`) Triad maneuvers—automatically updating the session log, 3D WebGPU dice tray, and Combat Tracker.

![Task Resolution & Action Pool Drawer with Combat Technique and Triad](../../assets/manuals/06_task_roller_triad.png)

---

## 1. Header Controls

- **Live Odds Pill (`#ttrpg-odds-pill`)**: Displays a real-time hit probability summary for your current `N`, `C`, and modifiers.
- **Float (`#btn-toggle-ttrpg-float`)** / **Collapse ▸ (`#btn-toggle-ttrpg-drawer`)**: Detach into a floating draggable window or collapse to the right-edge `#ttrpg-drawer-rail` (`Task Roller`).

---

## 2. Core `2d20xN` Cascade Inputs

| Field | ID | Description |
| :--- | :--- | :--- |
| **Skill Name** | `#ttrpg-skill` | Searchable combobox of canonical Satya skills (click `▾` or type to filter; arrow keys navigate). Selecting a bound Character Sheet auto-populates your skill level `N` and governing characteristic `C`. |
| **Skill Level `N`** | `#ttrpg-skill-level` | Number of sequential `2d20` pairs to roll (`1–10`). |
| **Control Characteristic `C`** | `#ttrpg-control-c` | Governing characteristic score (`1–20`), setting your base target number `TN_P = 31 - C + Δ_tool`. |
| **Internal Mod `Δ_int`** | `#ttrpg-internal-mod` | Internal penalty/bonus (`-2` to `+10`). |
| **Tool Mod `Δ_tool`** | `#ttrpg-tool-mod` | Equipment/tool modifier (`-4` to `+12`). |
| **External Mod `Δ_ext`** | `#ttrpg-external-mod` | Situational cover, range, lighting, or difficulty modifier (`-10` to `+16`). You can populate this directly from the [Maps tab](../tabs/01-maps.md) using **Send Cover `Δ_ext` → `2d20`**. |
| **Fatigue Level** | `#ttrpg-fatigue` | Current fatigue tier (`0–10`). |
| **Wound Shock Index** | `#ttrpg-wound-shock` | Current shock penalty (`0–10` in `0.5` steps). |

Below the inputs, **`#ttrpg-odds-readout`** previews exact `TN_eff`, success probability, critical/botch risk, and (when a Combat Technique is chosen) `Base TC -> Effective Ticks`, aspect ceilings (`T_max / C_max / F_max`), `Tech Δ_ext`, `Guard`, `Root`, `Strike Impact`, `Recoil R_eff`, and `Exertion`.

---

## 3. Combat Techniques & Tactical Triad (`T / C / F`)

1. **Action / Combat Technique (`#ttrpg-action-technique`)**:
   - Leave on **`Non-Combat Task / General Skill`** for standard skill checks.
   - Or choose any of the **30 Combat Techniques** grouped across `Control`, `Strike`, `Intercept`, `Maneuver`, `Ranged Shot`, and `Ranged Maneuver` (each showing its `Base TC` and `Δ_ext`).
2. **Tactical Pool Allocation (`Tempo`, `Control`, `Force`)**:
   - **Tempo Pool `T` (`#ttrpg-pool-tempo`)**: Speed / `-Ticks` (compresses `Effective TC` above neutral baseline `B`).
   - **Control Pool `C` (`#ttrpg-pool-control`)**: Guard / Kuzushi precision (`Δ_ext` and defensive margin).
   - **Force Pool `F` (`#ttrpg-pool-force`)**: Strike Impact, Root stability, and Ranged Recoil bracing (`R_eff`).
   - If your `T + C + F` sum exceeds your envelope or violates an anatomical limb ceiling, `#ttrpg-triad-warning` displays an alert with a 1-click **Combat Tracker ↗** shortcut.
3. Click **Roll Satya Task** (`window.satyaRollTask()`) to execute the authoritative server roll, spawn synchronized 3D dice in the **3D Dice** tab, log the outcome to chat, and (for Combat Techniques) advance your `next_action_tick` in the **Combat Tracker**.

---

## 4. Advanced Task Roller Controls (Optional)

Enable **Show Advanced Task Roller Controls** under [Settings → Advanced](../settings-and-menu.md#35-advanced-btn-menu-toggle-advanced-settings) to reveal three additional selectors (kept hidden by default):
- **Cascade Carry Mode (`#ttrpg-carry-mode`)**: `Markov Step (Standard)` *(default)*, `Cumulative Snowball`, or `Linear Margin`.
- **Botch Severity Rule (`#ttrpg-botch-rule`)**: `Closest Miss (Paradox-Free)` *(default)* or `Floor Breach (<2 Complication)`.
- **Triad Allocation Preset (`#ttrpg-triad-preset`)**: `Balanced (B / B / B)` *(default)*, `Blitz Tempo (Max T · Fast Tick)`, `Precision & Guard (Max C)`, `Heavy Force (Max F · Impact/Root/Recoil)`, or `Custom T / C / F Split`.
