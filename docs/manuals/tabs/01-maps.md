# Tab 1: Tactical Maps, Draft Mode & Battlemap Editor (`#notebook-pane-maps`)

The **Maps** tab renders both a **3D WebGPU Diorama** and an **illustrated 2D battlemap** on a continuous `1.0m` metric grid, complete with procedural sector generation, an interactive **Battlemap Editor**, a **Map Vault** (`.satyamap`), multi-floor switching, seamless edge continuation, line-of-sight & cover measurement, and miniature controls.

![Tactical Maps Tab — 3D WebGPU Diorama](../../assets/manuals/08_tab_maps_3d_diorama.png)

---

## 1. Creating & Loading Fight-Scene Maps into a Session

### Generating a Procedural Map
1. Choose a **Sector** preset (`#map-preset-select`) grouped by environment (urban streets, labs, bunkers, rooftops, interiors, etc.).
2. Choose a **Scale** (`#map-scale-select`) to set physical dimensions.
3. Click **Generate Sector** (`#btn-map-generate`).
   - When **Draft Mode** is **Off**, generating or loading a map publishes it immediately as the active session battlemap for everyone at the table.
   - When **Draft Mode** is **On**, all generation, vault loading, and editing stays private to your browser until you explicitly push it!

### Using Draft Mode (Prep Without Disrupting a Live Fight)
1. Click **Draft Mode: Off** (`#btn-map-draft-mode`) so it switches to **Draft Mode: On** (the `#map-draft-banner` appears at the top of the viewport).
2. Generate a new sector, load a saved map from the **Map Vault**, or edit walls and props freely—players still see the current active scene.
3. When ready to launch the encounter, click **Push Draft to Session** (`#btn-map-push-draft` or **Push to Session** in the banner).
4. To cancel your local preview and revert to what the session currently has, click **Return to Active Scene** (`#btn-map-return-scene`), or click **Sync Scene Map** (`#btn-map-sync-session`) anytime to pull the latest AI GM or Human GM map update.

### Seamless Multi-Sector & Multi-Floor Expansion
- **Edge Continuation (`#btn-map-continue-north/south/west/east`)**: Click the edge arrows around the map viewport to procedurally generate and stitch a neighboring sector onto the North, South, East, or West border.
- **Multi-Floor Switcher (`#map-floor-switcher`)**: When a building or facility has multiple levels, click floor buttons in the switcher to move between stories.

---

## 2. View Modes, Shaders, Lighting & Camera

| Control | Purpose |
| :--- | :--- |
| **Mode: 3D Diorama / 2D Battlemap** (`#btn-map-view-mode`) | Switches between the WebGPU 3D diorama and the illustrated 2D SVG battlemap. |
| **View: 3D Diorama / 2D Top-Down** (`#btn-map-toggle-proj`) | Toggles between 3D perspective diorama and 2D top-down orthographic projection. |
| **Shader** (`#map-3d-shader-mode`) | In 3D mode: `Cel-Shaded (Style C)`, `Cel-Shaded (Graphic Novel Ink)`, `Clean PBR`, `Wireframe + PBR`, `Hit Zones`, or `Thermal / IR`. |
| **Lighting** (`#map-3d-lighting-mode`) | In 3D mode: `Studio Matte`, `Outdoor Daylight`, `Dramatic Rim`, `Warm Sunset`, or `Noir Moonlight`. |
| **Walls: Cutaway** (`#btn-map-wall-cutaway`) | Toggles between `0.6m` cutaway walls (easy interior visibility) and full `2.4m` bulkheads. |
| **2D Options** (`#btn-map-grid-overlay`, `#btn-map-tex-mode`, `#map-ink-style-select`) | In 2D mode: toggles the `1.0m / 5.0m` reference grid (`Grid: On`), painterly Gemini Nano Banana WebP textures vs. flat vector fills (`Textures: Painted`), and paper/ink finish (`Style`). |
| **Inspect `[Alt/I]`** (`#btn-map-inspect-toggle`) | Pins the docked **Object & Ground Inspector** tooltip (`#map-hover-tooltip`) showing cover, material, and coordinates (or hold `Alt` / press `I` while hovering). |
| **Camera & Zoom** | Drag to orbit (3D) or pan (2D), scroll wheel or click `+`/`−` (`#btn-map-zoom-in`/`out`) to zoom, and click **Reset View** (`#btn-map-reset-cam`) or double-click the canvas to reset. `#map-hover-coords-pill` shows live metric coordinates under your cursor. |

---

## 3. Battlemap Editor (`Editor [E]`): Adding & Editing Objects, Walls & Zones

![Tactical Maps Tab — 2D Battlemap Editor, Draft Mode & Map Vault](../../assets/manuals/09_tab_maps_2d_editor.png)

Click **Editor `[E]`** (`#btn-map-editor-toggle`) or press **`E`** to open `#map-editor-toolbar`:

### Editor Tools

| Tool Button | What It Does |
| :--- | :--- |
| **Select / Move** (`#btn-editor-tool-select`) | Click any object or floor zone to select it; drag an object on the canvas to reposition it. |
| **`+ Add Object`** (`#btn-editor-tool-prop`) | Places props from categorized groups (`#map-editor-prop-select` — furniture, vehicles, barriers, tech, foliage, etc.). Set initial **Rot°** (`#map-editor-prop-rot`, or press **`R`** to rotate `+15°`), check **Visual Only (No Cover/LoS)** (`#map-editor-prop-decorative`) for non-blocking clutter, or pick a custom **Tint** (`#map-editor-prop-tint` / **No Tint**). |
| **Walls & Doors** (`#btn-editor-tool-wall`) | Draws or removes architectural edges (`#map-editor-wall-kind`: `Solid Wall`, `Closed Door`, `Open Door`, `Window Sill`, `Wooden Fence`, `Wire / Chain-Link Fence`, `Stone Low Wall`, `Restroom Stall Divider`, or `Remove Wall / Open`) with selectable **Material** (`#map-editor-wall-mat`). |
| **Floor / Ground Zone** (`#btn-editor-tool-surface`) | Paints surface features (`#map-editor-surface-kind`) using `Rectangle Drag`, `Multi-Point Polygon`, or `Curved Path / Ribbon` (`#map-editor-surface-shape` + `Width(cm)`). Click **✓ Finish Zone** or **✕ Cancel** for polygon/ribbon strokes. |
| **Base Ground** (`#btn-editor-tool-ground`) | Overrides the map's underlying ground texture (`#map-editor-ground-override`) and **Ground Tint** (`#map-editor-ground-tint`), or clicks **Reset Ground**. |
| **Erase** (`#btn-editor-tool-erase`) | Click props, walls, or zones to delete them. |

### Precision, Undo/Redo & Selection Inspector
- **`0.5m Snap` (`#map-editor-snap-chk`)**: Snaps placement and movement to `0.50m` increments instead of free continuous coordinates.
- **Undo (`Ctrl+Z`) / Redo (`Ctrl+Y`)**: Step backward or forward through edits (`#btn-editor-undo`, `#btn-editor-redo`).
- **Selection Inspector (`#map-editor-inspector`)**: When an object or zone is selected, adjust rotation (`⟲ -15°`, `⟳ +15°`, or exact `Deg`), **Span `−`/`+`**, toggle **Visual Only**, **Duplicate**, swap **Zone Texture**, apply/clear **Tint**, or **Delete**.

---

## 4. Save / Load Map Vault (`.satyamap`)

Click **Save / Load** (`#btn-map-vault-toggle`)—or **Load / Export** inside the editor—to open `#map-vault-bar`:
- **Title & Save**: Enter a **Map Title** (`#map-save-title-input`) and click **Save** (`Ctrl+S` in Editor mode) or **Save As New** (creates a fresh map ID).
- **Load / Delete / Refresh**: Pick a saved battlemap from **Saved Maps** (`#map-saved-select`) and click **Load** (respects Draft Mode if active!), **Delete**, or **Refresh**.
- **Portable Files**: Click **Export `.satyamap`** (`#btn-map-export-file`) to download a JSON battlemap file, or **Import `.satyamap`** (`#map-import-file-input`) to load a `.satyamap`/`.json` map from disk.

---

## 5. Tactical Movement, Cover Measurement & Miniatures

At the bottom of the sidebar (`Tactical & Miniature` toolbar):
1. **Weapon (`#map-weapon-select`)**: Select your active firearm (e.g., `5.56mm HK416 (Pen 6)`, `9mm P320 JHP (Pen 2)`, `7.62 NATO SCAR-H (Pen 7)`, `6.5 CM AT-X (Pen 8)`) so line-of-sight checks accurately grade hard cover vs. concealment.
2. **Gait (`#map-gait-select`) & Ticks (`#map-ticks-input`)**: Choose `Combat Glide (Walk)`, `Prone Low Crawl`, `Stealth Creep`, `Bounding Run`, or `All-Out Sprint` and a tick budget (`1–40`) to preview reachable movement envelopes.
3. **Click Mode (`#map-click-mode`)**:
   - `Select / Move / Door`: Select tokens, move them on the `1.0m` grid, or toggle doors open/closed.
   - `Measure Range & Cover`: Click two points/tokens to measure metric range, penetration, and cover in `#tabletop-map-los-hud`, then click **Send Cover `Δ_ext` → `2d20`** (`#btn-map-apply-cover`) to push that modifier straight into the [Task Roller](../workspace/task-roller.md).
   - `Paint Cover / Wall / Prop`: Quick-paint props (`#map-prop-brush-select`), rotate (`R`), or toggle `0.50m` snap without opening the full editor bar.
4. **Adding & Removing Miniatures (`+ Add Miniature`)**:
   - Click **`+ Add Miniature`** (`#btn-map-add-token-toggle` in **Tactical & Miniature**, or in the **Battlemap Editor**) to spawn tokens from **Characters (Party & Vault)**, **Session NPCs**, or **Quick Templates** (Allied Operative, Hostile Guard, Hidden Ambush [GM Only], Civilian, Security Android).
   - Customize **Label**, **Role**, **Figure**, **Tint**, and **Visibility** (`Public` or `GM Only (Hidden)`), then click **Place on Map** for automatic unobstructed placement or **Click Map to Place** (press `Esc` to cancel) to drop the miniature at an exact spot on the active floor.
   - GMs can also click **Place on Battlemap** on any NPC card in the **NPCs** tab, and players/GMs can click **Remove Selected** (`#btn-map-remove-token`) or adjust **Visibility** (`#map-token-visibility-select`) for existing tokens.
5. **Miniature Customization & Character Assignment**:
   - Select any token on the canvas or in the bottom `#tabletop-token-list` chip bar to update its **Figure** (`#map-token-model-select`, including presets, 3D rigs, or `Custom .glb`), **Stance** (`Standing`, `Kneeling`, `Prone`), **Tint** (`#map-token-color`), and **Visibility** (`#map-token-visibility-select`).
   - On the **Character Sheet** tab, use the **Battlemap Miniature** bar (`#char-sheet-miniature-bar`) to assign a persistent **Figure**, **Default Tint**, or upload a **Tactical Map Token** / **Portrait Image** / **3D Miniature (`.glb`)** via Character Assets—the assignment is automatically used whenever that character is spawned onto a battlemap.
