//! Left-column Tabbed Tabletop Notebook (`NotebookColumn`) rendering the tab header and
//! the primary interactive stages (`Maps`, `3D Dice`, `3D Model`, `Character Sheet/Status`,
//! and `6-Step Character Wizard`), plus [`NotebookReferencePanes`] for `Combat Tracker`,
//! `Rules Book`, `NPCs`, `GM_ONLY Document Vault`, and `Apache Iggy`.

pub use crate::views_notebook_docs::*;
pub use crate::views_notebook_map::*;

use crate::wasm_client;
use leptos::prelude::*;

/// Quick-roll 3D polyhedral dice button specifications (`(notation, button_label)`).
const QUICK_3D_DICE_SPECS: &[(&str, &str)] = &[
    ("1d4", "1d4"),
    ("2d6", "2d6"),
    ("1d8", "1d8"),
    ("1d10", "1d10"),
    ("1d12", "1d12"),
    ("2d20", "Roll 2d20"),
    ("4d20", "Roll 4d20"),
    ("6d20", "Roll 6d20"),
    ("8d20", "Roll 8d20"),
];

/// Shared 3D character miniature rig presets (`(preset_id, short_token_label, full_stage_label)`).
pub(crate) const MODEL_RIG_OPTIONS: &[(&str, &str, &str)] = &[
    ("valkyrie_rig", "Valkyrie Rig", "Valkyrie Exo-Rig (Sara)"),
    ("recon_mk4", "Recon Mk-IV", "Recon Suit Mk-IV (Marcus)"),
    ("secops_sentry", "SecOps Sentry", "SecOps Heavy Sentry"),
    (
        "operative_light",
        "Light Operative",
        "Light Tactical Operative",
    ),
];

/// 3D Dice translucent material presets (`(value, label)`).
const DICE_MATERIAL_OPTIONS: &[(&str, &str)] = &[
    ("translucent_sapphire", "Translucent Sapphire"),
    ("amber_resin", "Amber Resin"),
    ("emerald_glass", "Emerald Glass"),
    ("crimson_ruby", "Crimson Ruby"),
    ("amethyst_void", "Amethyst Void"),
    ("obsidian_opaque", "Obsidian Opaque"),
];

/// 3D Dice camera range slider specifications:
/// `(input_id, readout_id, label, min, max, step, default_val, aria_valuetext, init_readout)`.
type DiceCameraSliderSpec = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

const DICE_CAMERA_SLIDERS: &[DiceCameraSliderSpec] = &[
    (
        "dice-camera-yaw",
        "dice-camera-yaw-readout",
        "Orbit Yaw",
        "-180",
        "180",
        "1",
        "0",
        "0 degrees yaw",
        "0°",
    ),
    (
        "dice-camera-pitch",
        "dice-camera-pitch-readout",
        "Viewing Angle",
        "12",
        "88",
        "1",
        "55",
        "55 degrees pitch",
        "55°",
    ),
    (
        "dice-camera-zoom",
        "dice-camera-zoom-readout",
        "Zoom",
        "40",
        "250",
        "5",
        "100",
        "100% zoom",
        "100%",
    ),
];

/// 3D Dice camera pan button specifications: `(btn_id, title, dx, dy, onclick_js, glyph)`.
const DICE_PAN_BUTTONS: &[(&str, &str, f32, f32, &str, &str)] = &[
    (
        "btn-dice-pan-left",
        "Pan camera left",
        -0.6,
        0.0,
        "window.satyaPanDiceCamera(-0.6, 0.0)",
        "◀",
    ),
    (
        "btn-dice-pan-up",
        "Pan camera forward",
        0.0,
        0.6,
        "window.satyaPanDiceCamera(0.0, 0.6)",
        "▲",
    ),
    (
        "btn-dice-pan-down",
        "Pan camera backward",
        0.0,
        -0.6,
        "window.satyaPanDiceCamera(0.0, -0.6)",
        "▼",
    ),
    (
        "btn-dice-pan-right",
        "Pan camera right",
        0.6,
        0.0,
        "window.satyaPanDiceCamera(0.6, 0.0)",
        "▶",
    ),
];

/// Left-column Tabbed Tabletop Notebook (`#notebook-column`).
#[component]
pub fn NotebookColumn() -> impl IntoView {
    view! {
        <div id="notebook-column" class="col-notebook">
            <div id="tabletop-canvas-card" class="card tabletop-canvas-card notebook-card">
                <div class="notebook-header">
                    <div class="notebook-title-row">
                        <div>
                            <h2>"Tabletop Notebook"</h2>
                        </div>
                        <span id="canvas-map-pill" class="pill pill-muted">"Standby Grid"</span>
                    </div>
                    <div class="notebook-tabs" role="tablist" aria-label="Tabletop Notebook Views">
                        {wasm_client::NOTEBOOK_TAB_SPECS
                            .iter()
                            .enumerate()
                            .map(|(idx, (key, btn_id, pane_id, label))| {
                                let is_first = idx == 0;
                                let aria_sel = if is_first { "true" } else { "false" };
                                let cls = if is_first {
                                    "notebook-tab active"
                                } else {
                                    "notebook-tab"
                                };
                                let onclick_js = format!("window.satyaSelectNotebookTab('{key}')");
                                let key_owned = (*key).to_string();
                                let initial_style =
                                    (*key == "iggy").then_some("display: none");
                                let icon_svg = wasm_client::notebook_tab_icon_svg(key);
                                view! {
                                    <button
                                        type="button"
                                        id=*btn_id
                                        role="tab"
                                        aria-selected=aria_sel
                                        aria-controls=*pane_id
                                        data-notebook-tab=*key
                                        class=cls
                                        style=initial_style
                                        onclick=onclick_js
                                        on:click=move |_| {
                                            wasm_client::satya_select_notebook_tab(key_owned.clone())
                                        }
                                    >
                                        <span
                                            class="notebook-tab-icon"
                                            aria-hidden="true"
                                            inner_html=icon_svg
                                        ></span>
                                        <span class="notebook-tab-label">{*label}</span>
                                    </button>
                                }
                            })
                            .collect_view()}
                    </div>
                </div>

                <div class="notebook-body">
                    <NotebookMapPane/>
                    <NotebookDicePane/>
                    <NotebookModelAndCharacterPanes/>
                    <NotebookReferencePanes/>
                </div>
            </div>
        </div>
    }
}

#[component]
fn NotebookDicePane() -> impl IntoView {
    view! {
        <div
            id="notebook-pane-dice"
            role="tabpanel"
            aria-labelledby="tab-btn-dice"
            data-notebook-pane="dice"
            class="notebook-pane"
            style="display: none;"
        >
            <div class="pane-toolbar">
                <div>
                    <span class="subtitle">"Synchronized 3D Physics Dice (`WGPU_DICE_ROLL` · Deterministic Seed Sync)"</span>
                </div>
                <div class="btn-row-compact">
                    {QUICK_3D_DICE_SPECS
                        .iter()
                        .copied()
                        .map(|(notation, label)| {
                            let onclick_js = format!("window.satyaQuick3dDiceRoll('{notation}')");
                            view! {
                                <button
                                    type="button"
                                    class="btn btn-sm btn-secondary"
                                    onclick=onclick_js
                                    on:click=move |_| {
                                        wasm_client::satya_quick_3d_dice_roll(notation.to_string())
                                    }
                                >
                                    {label}
                                </button>
                            }
                        })
                        .collect_view()}
                    <button
                        type="button"
                        class="btn btn-sm btn-accent"
                        onclick="window.satyaRollTask()"
                        on:click=move |_| wasm_client::satya_roll_task()
                    >
                        "Roll Active Task"
                    </button>
                </div>
            </div>
            <div class="dice-material-toolbar" role="group" aria-label="3D Dice Material & Translucency Controls">
                <label class="inline-label" for="dice-material-preset">
                    <span>"Material Preset"</span>
                    <select
                        id="dice-material-preset"
                        onchange="window.satyaSelectDiceMaterialPreset()"
                        on:change=move |_| wasm_client::satya_select_dice_material_preset()
                    >
                        {DICE_MATERIAL_OPTIONS
                            .iter()
                            .copied()
                            .map(|(val, label)| view! { <option value=val>{label}</option> })
                            .collect_view()}
                    </select>
                </label>
                <label class="inline-label" for="dice-base-color">
                    <span>"Die Color"</span>
                    <input
                        type="color"
                        id="dice-base-color"
                        class="dice-color-input"
                        value="#0ea5e9"
                        oninput="window.satyaUpdateDiceMaterial()"
                        on:input=move |_| wasm_client::satya_update_dice_material()
                    />
                </label>
                <label class="inline-label" for="dice-ink-color">
                    <span>"Numeral Ink"</span>
                    <input
                        type="color"
                        id="dice-ink-color"
                        class="dice-color-input"
                        value="#f8fafc"
                        oninput="window.satyaUpdateDiceMaterial()"
                        on:input=move |_| wasm_client::satya_update_dice_material()
                    />
                </label>
                <label class="inline-label dice-slider-label" for="dice-opacity-slider">
                    <span>"Opacity / Translucency"</span>
                    <input
                        type="range"
                        id="dice-opacity-slider"
                        class="dice-opacity-slider"
                        min="8"
                        max="100"
                        step="1"
                        value="38"
                        aria-valuetext="38% opacity"
                        oninput="window.satyaUpdateDiceMaterial()"
                        on:input=move |_| wasm_client::satya_update_dice_material()
                    />
                    <span id="dice-opacity-readout" class="mono">"38%"</span>
                </label>
                <span id="wgpu-status-pill" class="pill pill-iggy">"WebGPU Ready · 2-Pass Translucent"</span>
            </div>
            <div class="dice-pair-palette-toolbar" role="group" aria-label="Multi-2d20 Pair Color Palette">
                <div class="dice-pair-controls-row">
                    <div class="dice-pair-actions">
                        <label class="inline-label" for="dice-pair-colors-enabled">
                            <input
                                type="checkbox"
                                id="dice-pair-colors-enabled"
                                checked
                                onchange="window.satyaUpdateDicePairPalette()"
                                on:change=move |_| wasm_client::satya_update_dice_pair_palette()
                            />
                            <span>"2d20 Pair Colors"</span>
                        </label>
                        <label class="inline-label" for="dice-pair-randomize-roll">
                            <input
                                type="checkbox"
                                id="dice-pair-randomize-roll"
                                onchange="window.satyaUpdateDicePairPalette()"
                                on:change=move |_| wasm_client::satya_update_dice_pair_palette()
                            />
                            <span>"Randomize Each Roll"</span>
                        </label>
                    </div>
                    <div class="dice-pair-actions">
                        <button
                            type="button"
                            id="btn-dice-randomize-pairs"
                            class="btn btn-sm btn-secondary"
                            onclick="window.satyaRandomizeDicePairColors()"
                            on:click=move |_| wasm_client::satya_randomize_dice_pair_colors()
                        >
                            "Randomize Pairs"
                        </button>
                        <button
                            type="button"
                            id="btn-dice-reset-pairs"
                            class="btn btn-sm btn-secondary"
                            onclick="window.satyaResetDicePairColors()"
                            on:click=move |_| wasm_client::satya_reset_dice_pair_colors()
                        >
                            "Reset Pairs"
                        </button>
                    </div>
                </div>
                <div class="dice-pair-swatches">
                    {wasm_client::DEFAULT_DICE_PAIR_PALETTE
                        .iter()
                        .copied()
                        .enumerate()
                        .map(|(idx, (base_hex, ink_hex))| {
                            let slot = idx + 1;
                            let base_id = format!("dice-pair-base-{slot}");
                            let ink_id = format!("dice-pair-ink-{slot}");
                            let label = format!("P{slot}");
                            let base_title = format!("Pair {slot} die color");
                            let ink_title = format!("Pair {slot} numeral ink color");
                            view! {
                                <div class="dice-pair-chip">
                                    <span class="dice-pair-label mono">{label}</span>
                                    <input
                                        type="color"
                                        id=base_id
                                        class="dice-pair-color-input"
                                        title=base_title
                                        value=base_hex
                                        oninput="window.satyaUpdateDicePairPalette()"
                                        on:input=move |_| wasm_client::satya_update_dice_pair_palette()
                                    />
                                    <input
                                        type="color"
                                        id=ink_id
                                        class="dice-pair-color-input dice-pair-ink-input"
                                        title=ink_title
                                        value=ink_hex
                                        oninput="window.satyaUpdateDicePairPalette()"
                                        on:input=move |_| wasm_client::satya_update_dice_pair_palette()
                                    />
                                </div>
                            }
                        })
                        .collect_view()}
                </div>
            </div>
            <div class="dice-camera-toolbar" role="group" aria-label="3D Dice Camera Angle, Pan & Zoom Controls">
                {DICE_CAMERA_SLIDERS
                    .iter()
                    .copied()
                    .map(|(input_id, readout_id, label, min, max, step, def_val, valuetext, init_ro)| {
                        view! {
                            <label class="inline-label dice-camera-slider-label" for=input_id>
                                <span>{label}</span>
                                <input
                                    type="range"
                                    id=input_id
                                    class="dice-opacity-slider"
                                    min=min
                                    max=max
                                    step=step
                                    value=def_val
                                    aria-valuetext=valuetext
                                    oninput="window.satyaUpdateDiceCamera()"
                                    on:input=move |_| wasm_client::satya_update_dice_camera()
                                />
                                <span id=readout_id class="mono">{init_ro}</span>
                            </label>
                        }
                    })
                    .collect_view()}
                <div class="dice-pan-controls">
                    <span class="subtitle">"Pan:"</span>
                    {DICE_PAN_BUTTONS
                        .iter()
                        .copied()
                        .map(|(btn_id, title, dx, dy, onclick_js, glyph)| {
                            view! {
                                <button
                                    type="button"
                                    id=btn_id
                                    class="btn btn-sm btn-secondary"
                                    title=title
                                    aria-label=title
                                    onclick=onclick_js
                                    on:click=move |_| wasm_client::satya_pan_dice_camera(dx, dy)
                                >
                                    {glyph}
                                </button>
                            }
                        })
                        .collect_view()}
                    <span id="dice-camera-pan-readout" class="mono">"(+0.0, +0.0)"</span>
                    <button
                        type="button"
                        id="btn-reset-dice-camera"
                        class="btn btn-sm btn-secondary"
                        title="Reset camera angle, pan, and zoom (or double-click canvas)"
                        onclick="window.satyaResetDiceCamera()"
                        on:click=move |_| wasm_client::satya_reset_dice_camera()
                    >
                        "Reset View"
                    </button>
                </div>
            </div>
            <div id="wgpu-dice-tray" class="wgpu-dice-tray notebook-dice-stage">
                <span class="roster-title">"3D Physics Dice Tray (`wgpu` Seed Sync · Drag: Orbit Angle · Shift+Drag / Right-Drag: Pan · Wheel: Zoom):"</span>
                <div class="wgpu-dice-canvas-wrap">
                    <canvas
                        id="wgpu-dice-canvas"
                        class="wgpu-dice-canvas"
                        width="640"
                        height="320"
                        aria-label="3D WebGPU Polyhedral Dice Stage"
                    ></canvas>
                </div>
                <div id="wgpu-dice-readout" class="wgpu-dice-readout" aria-live="polite">
                    "No 3D dice rolls spawned yet."
                </div>
                <div id="wgpu-dice-history" class="wgpu-dice-history">
                    <div class="roster-title">"Recent 3D Roll Log:"</div>
                    <div id="wgpu-dice-history-list" class="dice-history-list">
                        <span class="subtitle">"Roll via Die Roller, `/roll`, or quick buttons above to populate 3D trajectory log."</span>
                    </div>
                </div>
            </div>
        </div>
    }
}

#[component]
fn NotebookModelAndCharacterPanes() -> impl IntoView {
    view! {
        // --- TAB 3: 3D MODEL ---
        <div
            id="notebook-pane-model"
            role="tabpanel"
            aria-labelledby="tab-btn-model"
            data-notebook-pane="model"
            class="notebook-pane"
            style="display: none;"
        >
            <div class="pane-toolbar">
                <div class="model-controls-row">
                    <label class="inline-label" for="model-preset-select">
                        <span>"3D Asset"</span>
                        <select
                            id="model-preset-select"
                            onchange="window.satyaUpdate3dModelView()"
                            on:change=move |_| wasm_client::satya_update_3d_model_view()
                        >
                            {MODEL_RIG_OPTIONS
                                .iter()
                                .copied()
                                .map(|(val, _, full_label)| {
                                    view! { <option value=val>{full_label}</option> }
                                })
                                .collect_view()}
                            <option value="sector4_airlock">"Sector 4 Orbital Airlock"</option>
                            <option value="custom_glb">"Custom Imported (.glb)"</option>
                        </select>
                    </label>
                    <label class="inline-label" for="model-render-mode">
                        <span>"Shader Mode"</span>
                        <select
                            id="model-render-mode"
                            onchange="window.satyaUpdate3dModelView()"
                            on:change=move |_| wasm_client::satya_update_3d_model_view()
                        >
                            <option value="wireframe_pbr">"Wireframe + PBR"</option>
                            <option value="pbr">"Clean PBR Armor"</option>
                            <option value="cel">"Cel-Shaded (Style C)"</option>
                            <option value="cel_graphic_novel">"Cel-Shaded (Graphic Novel Ink)"</option>
                            <option value="hit_zones">"Anatomical Hit Zones"</option>
                            <option value="thermal">"Thermal / IR Sensor"</option>
                        </select>
                    </label>
                    <label class="inline-label" for="model-lighting-mode">
                        <span>"Lighting"</span>
                        <select
                            id="model-lighting-mode"
                            onchange="window.satyaUpdate3dModelView()"
                            on:change=move |_| wasm_client::satya_update_3d_model_view()
                        >
                            <option value="studio_matte">"Studio Matte"</option>
                            <option value="daylight">"Outdoor Daylight"</option>
                            <option value="dramatic_rim">"Dramatic Rim"</option>
                            <option value="sunset">"Warm Sunset"</option>
                            <option value="noir_night">"Noir Moonlight"</option>
                        </select>
                    </label>
                    <label class="inline-label" for="model-tint-color">
                        <span>"Armor Tint"</span>
                        <input
                            type="color"
                            id="model-tint-color"
                            class="dice-color-input"
                            value="#0ea5e9"
                            oninput="window.satyaUpdate3dModelView()"
                            on:input=move |_| wasm_client::satya_update_3d_model_view()
                        />
                    </label>
                    <button
                        type="button"
                        id="btn-reset-model-camera"
                        class="btn btn-sm btn-secondary"
                        onclick="window.satyaResetModelCamera()"
                        on:click=move |_| wasm_client::satya_reset_model_camera()
                    >
                        "Reset View"
                    </button>
                    <label class="btn btn-sm btn-secondary model-glb-upload-label" for="model-glb-file-input">
                        "Load .glb"
                    </label>
                    <input
                        type="file"
                        id="model-glb-file-input"
                        accept=".glb,model/gltf-binary"
                        style="display: none;"
                        onchange="window.satyaImportCustomGlbModel()"
                        on:change=move |_| wasm_client::satya_import_custom_glb_model()
                    />
                    <button
                        type="button"
                        id="btn-export-glb-model"
                        class="btn btn-sm btn-accent"
                        title="Download spec-compliant glTF 2.0 binary (.glb) to edit in Blender"
                        onclick="window.satyaExportCurrentGlbModel()"
                        on:click=move |_| wasm_client::satya_export_current_glb_model()
                    >
                        "Download .glb"
                    </button>
                </div>
                <div class="btn-row-compact">
                    <span id="model-telemetry-pill" class="pill pill-iggy">"Mesh: Valkyrie Exo-Rig · 14.2k tris"</span>
                    <span id="model-wgpu-status-pill" class="pill pill-muted">"WebGPU glTF 2.0 (.glb) Turntable"</span>
                </div>
            </div>
            <div id="wgpu-model-canvas-wrap" class="wgpu-model-canvas-wrap">
                <canvas
                    id="wgpu-model-canvas"
                    class="wgpu-model-canvas"
                    width="640"
                    height="340"
                    aria-label="Rotatable 3D WebGPU glTF 2.0 (.glb) Character Model Stage"
                ></canvas>
            </div>
            <div
                id="model-preview-stage"
                class="model-preview-stage"
                inner_html=wasm_client::default_3d_model_stage_html()
            ></div>
        </div>

        // --- TAB 4: CHARACTER SHEET / STATUS ---
        <div
            id="notebook-pane-character"
            role="tabpanel"
            aria-labelledby="tab-btn-character"
            data-notebook-pane="character"
            class="notebook-pane"
            style="display: none;"
        >
            <div class="pane-toolbar">
                <div class="model-controls-row">
                    <label class="inline-label" for="char-sheet-preset-select">
                        <span>"Operator Dossier"</span>
                        <select
                            id="char-sheet-preset-select"
                            onchange="window.satyaCharSheetLoadPreset(this.value)"
                            on:change=move |ev| {
                                let val = ev
                                    .target()
                                    .and_then(|t| {
                                        wasm_bindgen::JsCast::dyn_into::<
                                            web_sys::HtmlSelectElement,
                                        >(t)
                                        .ok()
                                    })
                                    .map(|s| s.value())
                                    .unwrap_or_default();
                                wasm_client::satya_char_sheet_load_preset(val);
                            }
                        >
                            <option value="" selected>"Choose Character"</option>
                            <option value="sara_valkyrie">"Sara \"Valkyrie\" Lin (Med-Assault Operator)"</option>
                            <option value="mateo_vance">"Mateo Vance (Syndicate Enforcer)"</option>
                            <option value="priya_nair">"Dr. Priya Nair (AI & Robotics Lead)"</option>
                            <option value="amara_okafor">"Amara Okafor (Frontier Recon Ranger)"</option>
                            <option value="linnea_cho">"Linnea Cho (Satyang Ethicist & Mediator)"</option>
                            <option value="custom_wizard">"Custom Character (From Character Wizard)"</option>
                        </select>
                    </label>
                    <button
                        type="button"
                        class="btn btn-sm btn-secondary"
                        onclick="window.satyaWizardApplyToSheet()"
                        on:click=move |_| wasm_client::satya_wizard_apply_to_sheet()
                    >
                        "Sync from Character Wizard"
                    </button>
                </div>
                <span id="char-sheet-status-pill" class="pill pill-muted">
                    "No Character Selected"
                </span>
            </div>
            <div
                id="char-sheet-stage-container"
                class="char-sheet-stage-container"
                inner_html=wasm_client::default_character_sheet_html()
            ></div>
        </div>

        // --- TAB 4B: CHARACTER CREATION WIZARD ---
        <div
            id="notebook-pane-wizard"
            role="tabpanel"
            aria-labelledby="tab-btn-wizard"
            data-notebook-pane="wizard"
            class="notebook-pane"
            style="display: none;"
        >
            <div class="pane-toolbar">
                <div class="model-controls-row">
                    <label class="inline-label" for="wiz-char-name-input">
                        <span>"Character Name"</span>
                        <input
                            id="wiz-char-name-input"
                            name="wiz_char_name"
                            type="text"
                            autocorrect="off"
                            spellcheck="false"
                            value="New Operator"
                            onchange="window.satyaWizardNameChanged()"
                        />
                    </label>
                </div>
                <span id="wizard-status-pill" class="pill pill-active">
                    "Step 1/6 · OODA 10 · D_cog 10 · POW 10.0"
                </span>
            </div>
            <div id="wizard-feedback" class="feedback-box" aria-live="polite"></div>
            <div
                id="wizard-stage-container"
                class="wizard-stage-container"
                inner_html=wasm_client::default_character_wizard_html()
            ></div>
        </div>

        // --- TAB 4C: 4-CATEGORY EQUIPMENT BUILDER ---
        <div
            id="notebook-pane-equipment"
            role="tabpanel"
            aria-labelledby="tab-btn-equipment"
            data-notebook-pane="equipment"
            class="notebook-pane"
            style="display: none;"
        >
            <div class="pane-toolbar">
                <div>
                    <span class="subtitle">"2035 Modular Engineering Workbench · Weapons · Drones · Comms/EW · Portable Compute"</span>
                </div>
                <span id="equip-builder-status-pill" class="pill pill-active">
                    "Custom Weapon · 3.92 kg · $4800 · CLASS_3"
                </span>
            </div>
            <div id="equip-builder-feedback" class="feedback-box" aria-live="polite"></div>
            <div
                id="equip-builder-stage-container"
                class="equip-builder-stage-container"
                inner_html=wasm_client::default_equipment_builder_html()
            ></div>
        </div>
    }
}
