# Tab 2: 3D Dice Tray, Materials & Pair Palette (`#notebook-pane-dice`)

The **3D Dice** tab renders a synchronized **WebGPU (`wgpu`) 3D physics dice tray** (`WGPU_DICE_ROLL`) so every player at the table watches the exact same deterministic roll trajectory.

![3D Dice Tab with Translucent WebGPU Dice and Pair Palette](../../assets/manuals/10_tab_3d_dice.png)

---

## 1. Rolling Dice

- **Quick Polyhedral & Cascade Buttons**: Click `1d4`, `2d6`, `1d8`, `1d10`, `1d12`, `Roll 2d20`, `Roll 4d20`, `Roll 6d20`, or `Roll 8d20` in the top toolbar to immediately toss dice into the tray.
- **Roll Active Task**: Click **Roll Active Task** (`window.satyaRollTask()`) to execute the currently configured check in the [Task Roller](../workspace/task-roller.md) and animate its `2d20xN` pairs here.
- **Readouts**: `#wgpu-dice-readout` displays the live settled faces and summary, while `#wgpu-dice-history-list` keeps a scrollable **Recent 3D Roll Log**.

---

## 2. Dice Material & Translucency Controls

Customize the look of your dice locally (persisted across reloads):
- **Material Preset (`#dice-material-preset`)**: Choose `Translucent Sapphire`, `Amber Resin`, `Emerald Glass`, `Crimson Ruby`, `Amethyst Void`, or `Obsidian Opaque`.
- **Die Color (`#dice-base-color`) & Numeral Ink (`#dice-ink-color`)**: Pick custom hex colors for the die body and engraved numbers.
- **Opacity / Translucency (`#dice-opacity-slider`)**: Slide from `8%` (crystal clear) to `100%` (solid opaque).

---

## 3. Multi-`2d20` Pair Color Palette

Because Satya rolls sequential pairs of `2d20` (`P1` through `P10`), you can color-code each pair so Pair 1, Pair 2, Pair 3, etc. are unmistakable on the table:
- **`2d20 Pair Colors` (`#dice-pair-colors-enabled`)**: Enabled by default; assigns distinct colors to each pair slot (`P1`–`P10` die body + numeral ink swatches).
- **`Randomize Each Roll` (`#dice-pair-randomize-roll`)**: Automatically shuffles pair colors on every new roll.
- **Randomize Pairs / Reset Pairs**: Click **Randomize Pairs** for a fresh palette once, or **Reset Pairs** to restore defaults.

---

## 4. Camera Controls

- **Mouse / Touch on `#wgpu-dice-canvas`**:
  - **Drag**: Orbit viewing angle.
  - **Shift+Drag** or **Right-Drag**: Pan across the tray.
  - **Scroll Wheel**: Zoom in and out.
  - **Double-Click**: Reset camera view.
- **Toolbar Sliders & Pan Pad**:
  - **Orbit Yaw** (`-180°` to `+180°`), **Viewing Angle** (`12°` to `88°`), and **Zoom** (`40%` to `250%`).
  - **Pan arrows (`◀ ▲ ▼ ▶`)** + coordinate readout (`#dice-camera-pan-readout`) and **Reset View** (`#btn-reset-dice-camera`).
