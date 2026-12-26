//! Tactical Map Pane component ([`NotebookMapPane`]) extracted from [`crate::views_notebook`]
//! so each SSR view file stays concise while rendering `#notebook-pane-maps`.

use crate::render_option_list;
use crate::views_notebook::MODEL_RIG_OPTIONS;
use leptos::prelude::*;

/// Shared grouped figure `<optgroup>` + `<option>` list for miniature selectors.
fn render_token_figure_options() -> impl IntoView {
    view! {
        {satya_schema::TOKEN_FIGURE_GROUPS
            .iter()
            .copied()
            .map(|group_label| {
                view! {
                    <optgroup label=group_label>
                        {satya_schema::TOKEN_FIGURE_PRESETS
                            .iter()
                            .filter(|m| m.group == group_label)
                            .map(|meta| {
                                view! { <option value=meta.preset>{meta.label}</option> }
                            })
                            .collect_view()}
                    </optgroup>
                }
            })
            .collect_view()}
        <optgroup label="Legacy / 3D Rigs">
            {MODEL_RIG_OPTIONS
                .iter()
                .copied()
                .map(|(val, short_label, _)| {
                    view! { <option value=val>{short_label}</option> }
                })
                .collect_view()}
            <option value="custom_glb">"Custom .glb"</option>
        </optgroup>
    }
}

/// Interactive Tactical Map pane (`#notebook-pane-maps`) hosting WebGPU 3D/2D diorama,
/// illustrated 2D SVG battlemap, zoom/pan controls, boundary continuation buttons,
/// and the docked top-right Inspector pop-up pane (`#map-hover-tooltip`).
#[component]
pub fn NotebookMapPane() -> impl IntoView {
    view! {
        <div
            id="notebook-pane-maps"
            role="tabpanel"
            aria-labelledby="tab-btn-maps"
            data-notebook-pane="maps"
            class="notebook-pane active"
        >
            <div class="map-sector-bar">
                <span id="canvas-map-pill" class="pill pill-muted">"Standby Grid"</span>
            </div>
            <div class="map-workspace-layout">
            <div id="map-controls-drawer" class="map-controls-drawer is-collapsed">
            <aside
                id="map-controls-sidebar"
                class="map-controls-sidebar"
                aria-label="Tactical Map Controls"
                aria-hidden="true"
                inert=true
            >
            <div class="pane-toolbar map-tactical-toolbar">
                <div class="map-ctrl-section-header">
                    <div class="map-ctrl-section-title">"Sector & View"</div>
                    <button
                        type="button"
                        id="btn-collapse-map-controls"
                        class="btn btn-sm btn-secondary map-drawer-close-btn"
                        title="Slide Sector & View drawer closed"
                        aria-label="Collapse Sector & View Drawer"
                        aria-expanded="false"
                        aria-controls="map-controls-sidebar"
                        onclick="window.satyaToggleMapControlsDrawer()"
                    >
                        "◂ Hide"
                    </button>
                </div>
                <div class="model-controls-row map-controls-col">
                    <label class="inline-label" for="map-preset-select">
                        <span>"Sector"</span>
                        <select id="map-preset-select">
                            {satya_maps_core::SECTOR_PRESET_GROUPS
                                .iter()
                                .map(|grp| {
                                    view! {
                                        <optgroup label=grp.label>
                                            {grp.presets
                                                .iter()
                                                .map(|preset| {
                                                    view! { <option value=preset.as_str()>{preset.label()}</option> }
                                                })
                                                .collect_view()}
                                        </optgroup>
                                    }
                                })
                                .collect_view()}
                        </select>
                    </label>
                    <label class="inline-label" for="map-scale-select">
                        <span>"Scale"</span>
                        <select id="map-scale-select">
                            {satya_schema::tactical_map_dto::MapScalePreset::ALL
                                .iter()
                                .map(|scale| {
                                    view! { <option value=scale.as_str()>{scale.label()}</option> }
                                })
                                .collect_view()}
                        </select>
                    </label>
                    <button
                        type="button"
                        id="btn-map-generate"
                        class="btn btn-sm btn-accent"
                        onclick="window.satyaGenerateProceduralMap()"
                    >
                        "Generate Sector"
                    </button>
                    <button
                        type="button"
                        id="btn-map-sync-session"
                        class="btn btn-sm btn-secondary"
                        title="Fetch and display the active tactical map from the current session (e.g. AI GM generated scene)"
                        onclick="window.satyaSyncSessionMap()"
                    >
                        "Sync Scene Map"
                    </button>
                    <button
                        type="button"
                        id="btn-map-draft-mode"
                        class="btn btn-sm btn-secondary"
                        title="Toggle Local Draft Preview mode so generating, loading, or editing maps does not overwrite the active session scene"
                        onclick="window.satyaToggleMapDraftMode()"
                    >
                        "Draft Mode: Off"
                    </button>
                    <button
                        type="button"
                        id="btn-map-push-draft"
                        class="btn btn-sm btn-accent"
                        title="Publish the local draft map as the active session scene"
                        style="display: none;"
                        onclick="window.satyaPushDraftMapToSession()"
                    >
                        "Push Draft to Session"
                    </button>
                    <button
                        type="button"
                        id="btn-map-return-scene"
                        class="btn btn-sm btn-secondary"
                        title="Discard draft preview and return to the active session tactical map"
                        style="display: none;"
                        onclick="window.satyaReturnToActiveSceneMap()"
                    >
                        "Return to Active Scene"
                    </button>
                    <button
                        type="button"
                        id="btn-map-view-mode"
                        class="btn btn-sm btn-accent"
                        title="Switch between the WebGPU 3D diorama and the illustrated 2D battlemap"
                        onclick="window.satyaToggleBattlemapView()"
                    >
                        "Mode: 3D Diorama"
                    </button>
                    <button
                        type="button"
                        id="btn-map-toggle-proj"
                        class="btn btn-sm btn-secondary"
                        title="Switch between 3D Perspective Diorama and 2D Top-Down Orthographic Grid"
                        onclick="window.satyaToggleMapProjection()"
                    >
                        "View: 3D Diorama"
                    </button>
                    <button
                        type="button"
                        id="btn-map-grid-overlay"
                        class="btn btn-sm btn-secondary"
                        title="Show or hide the 1.0m / 5.0m visual reference grid on the 2D battlemap"
                        style="display: none;"
                        onclick="window.satyaToggleBattlemapGrid()"
                    >
                        "Grid: On"
                    </button>
                    <button
                        type="button"
                        id="btn-map-tex-mode"
                        class="btn btn-sm btn-secondary"
                        title="Toggle painterly Gemini Nano Banana WebP textures vs. flat vector patterns"
                        style="display: none;"
                        onclick="window.satyaToggleBattlemapTextures()"
                    >
                        "Textures: Painted"
                    </button>
                    <label
                        id="map-ink-style-wrap"
                        class="inline-label"
                        for="map-ink-style-select"
                        style="display: none;"
                    >
                        <span>"Style"</span>
                        <select
                            id="map-ink-style-select"
                            title="2D SVG battlemap paper and ink filter finish"
                            onchange="window.satyaSetBattlemapInkStyle()"
                        >
                            {render_option_list(
                                satya_ui_core::BattlemapInkStyle::ALL
                                    .iter()
                                    .map(|style| (style.as_str(), style.label(), false)),
                            )}
                        </select>
                    </label>
                    <label
                        id="map-3d-shader-wrap"
                        class="inline-label"
                        for="map-3d-shader-mode"
                    >
                        <span>"Shader"</span>
                        <select
                            id="map-3d-shader-mode"
                            title="3D Diorama surface and miniature shader style"
                            onchange="window.satyaUpdate3dMapStyle()"
                        >
                            {render_option_list(
                                satya_ui_core::DioramaShaderMode::ALL.iter().map(|mode| {
                                    (
                                        mode.as_str(),
                                        mode.label(),
                                        matches!(*mode, satya_ui_core::DioramaShaderMode::Cel),
                                    )
                                }),
                            )}
                        </select>
                    </label>
                    <label
                        id="map-3d-lighting-wrap"
                        class="inline-label"
                        for="map-3d-lighting-mode"
                    >
                        <span>"Lighting"</span>
                        <select
                            id="map-3d-lighting-mode"
                            title="3D Diorama key/fill lighting preset"
                            onchange="window.satyaUpdate3dMapStyle()"
                        >
                            {render_option_list(
                                satya_ui_core::DioramaLightingPreset::ALL
                                    .iter()
                                    .map(|preset| {
                                        (
                                            preset.as_str(),
                                            preset.label(),
                                            matches!(
                                                *preset,
                                                satya_ui_core::DioramaLightingPreset::StudioMatte
                                            ),
                                        )
                                    }),
                            )}
                        </select>
                    </label>
                    <button
                        type="button"
                        id="btn-map-wall-cutaway"
                        class="btn btn-sm btn-secondary"
                        title="Toggle full 2.4m bulkheads vs. 0.6m cutaway walls"
                        onclick="window.satyaToggleMapWallCutaway()"
                    >
                        "Walls: Cutaway"
                    </button>
                    <div class="map-ctrl-section-title">"Tools & Camera"</div>
                    <button
                        type="button"
                        id="btn-map-inspect-toggle"
                        class="btn btn-sm btn-secondary"
                        title="Pin the docked Object & Ground Inspector pane (or hold Alt / press I while hovering)"
                        onclick="window.satyaToggleMapInspectMode()"
                    >
                        "Inspect [Alt/I]"
                    </button>
                    <button
                        type="button"
                        id="btn-map-fov-toggle"
                        class="btn btn-sm btn-secondary"
                        title="Toggle selected miniature's wall-clipped Field-of-View & awareness cones (hotkey V; also shown while holding Ctrl to aim)"
                        onclick="window.satyaToggleMapFov()"
                    >
                        "FOV: Off [V]"
                    </button>
                    <button
                        type="button"
                        id="btn-map-editor-toggle"
                        class="btn btn-sm btn-secondary"
                        title="Toggle interactive 2D/3D Battlemap Editor Mode (hotkey E)"
                        onclick="window.satyaToggleMapEditor()"
                    >
                        "Editor [E]"
                    </button>
                    <button
                        type="button"
                        id="btn-map-vault-toggle"
                        class="btn btn-sm btn-secondary"
                        title="Save, load, export, or import edited battlemaps (.satyamap)"
                        onclick="window.satyaToggleMapVault()"
                    >
                        "Save / Load"
                    </button>
                    <div class="map-zoom-row">
                        <button
                            type="button"
                            id="btn-map-zoom-out"
                            class="btn btn-sm btn-secondary"
                            title="Zoom out tactical map"
                            onclick="window.satyaZoomMapOut()"
                        >
                            "−"
                        </button>
                        <span
                            id="map-zoom-readout"
                            class="pill pill-muted mono map-zoom-pill"
                            title="Current tactical map zoom scale"
                        >
                            "100%"
                        </span>
                        <button
                            type="button"
                            id="btn-map-zoom-in"
                            class="btn btn-sm btn-secondary"
                            title="Zoom in tactical map"
                            onclick="window.satyaZoomMapIn()"
                        >
                            "+"
                        </button>
                    </div>
                    <button
                        type="button"
                        id="btn-map-reset-cam"
                        class="btn btn-sm btn-secondary"
                        title="Reset camera angle, pan, and zoom (or double-click canvas)"
                        onclick="window.satyaResetMapCamera()"
                    >
                        "Reset View"
                    </button>
                    <span
                        id="map-hover-coords-pill"
                        class="pill pill-muted mono map-coords-pill"
                        title="Cursor metric coordinates"
                    >
                        "Hover: --"
                    </span>
                </div>
            </div>

            <div
                id="map-vault-bar"
                class="map-editor-toolbar map-vault-bar"
                style="display: none;"
                role="region"
                aria-label="Save and Load Battlemaps"
            >
                <div class="map-ctrl-section-title">"Save / Load Map"</div>
                <div class="map-editor-row">
                    <label class="inline-label" for="map-save-title-input">
                        <span>"Map Title"</span>
                        <input
                            type="text"
                            id="map-save-title-input"
                            class="map-save-title-input"
                            maxlength="120"
                            placeholder="Untitled Battlemap"
                        />
                    </label>
                    <button
                        type="button"
                        id="btn-map-save"
                        class="btn btn-sm btn-accent"
                        title="Save current battlemap (Ctrl+S in Editor mode)"
                        onclick="window.satyaSaveBattlemap(false)"
                    >
                        "Save"
                    </button>
                    <button
                        type="button"
                        id="btn-map-save-as"
                        class="btn btn-sm btn-secondary"
                        title="Save a new copy with a fresh map ID"
                        onclick="window.satyaSaveBattlemap(true)"
                    >
                        "Save As New"
                    </button>
                    <button
                        type="button"
                        id="btn-map-export-file"
                        class="btn btn-sm btn-secondary"
                        title="Download this battlemap as a portable .satyamap JSON file"
                        onclick="window.satyaExportBattlemapFile()"
                    >
                        "Export .satyamap"
                    </button>
                    <label
                        class="btn btn-sm btn-secondary map-import-file-btn"
                        for="map-import-file-input"
                        title="Load a battlemap from a .satyamap or .json file"
                    >
                        "Import .satyamap"
                        <input
                            type="file"
                            id="map-import-file-input"
                            accept=".satyamap,.json,application/json"
                            style="display: none;"
                            onchange="window.satyaImportBattlemapFile()"
                        />
                    </label>
                </div>
                <div class="map-editor-row">
                    <label class="inline-label" for="map-saved-select">
                        <span>"Saved Maps"</span>
                        <select id="map-saved-select" class="map-saved-select">
                            <option value="">"-- No saved maps yet --"</option>
                        </select>
                    </label>
                    <button
                        type="button"
                        id="btn-map-load-saved"
                        class="btn btn-sm btn-accent"
                        onclick="window.satyaLoadSavedMap()"
                    >
                        "Load"
                    </button>
                    <button
                        type="button"
                        id="btn-map-delete-saved"
                        class="btn btn-sm btn-danger"
                        onclick="window.satyaDeleteSavedMap()"
                    >
                        "Delete"
                    </button>
                    <button
                        type="button"
                        id="btn-map-refresh-saved"
                        class="btn btn-sm btn-secondary"
                        onclick="window.satyaRefreshSavedMaps()"
                    >
                        "Refresh"
                    </button>
                    <span id="map-vault-feedback" class="map-editor-status-pill"></span>
                </div>
            </div>

            <div
                id="map-editor-toolbar"
                class="map-editor-toolbar"
                style="display: none;"
                role="region"
                aria-label="Interactive Battlemap Editor"
            >
                <div class="map-ctrl-section-title">"Battlemap Editor"</div>
                <div class="map-editor-row">
                    <button
                        type="button"
                        id="btn-editor-tool-select"
                        class="btn btn-sm btn-accent"
                        onclick="window.satyaSetMapEditorTool('select')"
                    >
                        "Select / Move"
                    </button>
                    <button
                        type="button"
                        id="btn-editor-tool-prop"
                        class="btn btn-sm btn-secondary"
                        onclick="window.satyaSetMapEditorTool('prop')"
                    >
                        "+ Add Object"
                    </button>
                    <button
                        type="button"
                        id="btn-editor-add-miniature"
                        class="btn btn-sm btn-accent"
                        title="Open the Add Miniature spawner for PCs, Allies, and Enemies"
                        onclick="window.satyaToggleMapTokenSpawner()"
                    >
                        "+ Add Miniature"
                    </button>
                    <button
                        type="button"
                        id="btn-editor-tool-wall"
                        class="btn btn-sm btn-secondary"
                        onclick="window.satyaSetMapEditorTool('wall')"
                    >
                        "Walls & Doors"
                    </button>
                    <button
                        type="button"
                        id="btn-editor-tool-surface"
                        class="btn btn-sm btn-secondary"
                        onclick="window.satyaSetMapEditorTool('surface')"
                    >
                        "Floor / Ground Zone"
                    </button>
                    <button
                        type="button"
                        id="btn-editor-tool-ground"
                        class="btn btn-sm btn-secondary"
                        onclick="window.satyaSetMapEditorTool('ground')"
                    >
                        "Base Ground"
                    </button>
                    <button
                        type="button"
                        id="btn-editor-tool-erase"
                        class="btn btn-sm btn-secondary"
                        onclick="window.satyaSetMapEditorTool('erase')"
                    >
                        "Erase"
                    </button>
                    <label class="inline-label" for="map-editor-snap-chk">
                        <input
                            type="checkbox"
                            id="map-editor-snap-chk"
                            onchange="window.satyaUpdateEditorBrushControls()"
                        />
                        <span>"0.5m Snap"</span>
                    </label>
                    <button
                        type="button"
                        id="btn-editor-undo"
                        class="btn btn-sm btn-secondary"
                        title="Undo (Ctrl+Z)"
                        onclick="window.satyaEditorUndo()"
                    >
                        "↶ Undo"
                    </button>
                    <button
                        type="button"
                        id="btn-editor-redo"
                        class="btn btn-sm btn-secondary"
                        title="Redo (Ctrl+Y)"
                        onclick="window.satyaEditorRedo()"
                    >
                        "↷ Redo"
                    </button>
                    <button
                        type="button"
                        id="btn-editor-save-map"
                        class="btn btn-sm btn-accent"
                        title="Save active battlemap (Ctrl+S)"
                        onclick="window.satyaSaveBattlemap(false)"
                    >
                        "Save Map"
                    </button>
                    <button
                        type="button"
                        id="btn-editor-vault-open"
                        class="btn btn-sm btn-secondary"
                        title="Open Save / Load / Export battlemap bar"
                        onclick="window.satyaToggleMapVault()"
                    >
                        "Load / Export"
                    </button>
                    <span id="map-editor-status-pill" class="map-editor-status-pill">
                        "Click prop/zone to select · Drag prop to move"
                    </span>
                </div>

                <div id="map-editor-panel-prop" class="map-editor-row" style="display: none;">
                    <label class="inline-label" for="map-editor-prop-select">
                        <span>"Object"</span>
                        <select
                            id="map-editor-prop-select"
                            onchange="window.satyaUpdateEditorBrushControls()"
                        >
                            {satya_ui_core::PROP_BRUSH_GROUPS
                                .iter()
                                .map(|&(group_label, kinds)| {
                                    view! {
                                        <optgroup label=group_label>
                                            {kinds
                                                .iter()
                                                .map(|kind| {
                                                    view! { <option value=kind.as_str()>{kind.label()}</option> }
                                                })
                                                .collect_view()}
                                        </optgroup>
                                    }
                                })
                                .collect_view()}
                        </select>
                    </label>
                    <label class="inline-label" for="map-editor-prop-rot">
                        <span>"Rot°"</span>
                        <input
                            type="number"
                            id="map-editor-prop-rot"
                            class="map-ticks-input"
                            min="0"
                            max="359"
                            step="15"
                            value="0"
                            onchange="window.satyaUpdateEditorBrushControls()"
                        />
                    </label>
                    <label class="inline-label" for="map-editor-prop-decorative">
                        <input
                            type="checkbox"
                            id="map-editor-prop-decorative"
                            onchange="window.satyaUpdateEditorBrushControls()"
                        />
                        <span>"Visual Only (No Cover/LoS)"</span>
                    </label>
                    <label class="inline-label" for="map-editor-prop-tint">
                        <span>"Tint"</span>
                        <input
                            type="color"
                            id="map-editor-prop-tint"
                            class="dice-color-input"
                            value="#7c8ea6"
                            onchange="window.satyaSetEditorBrushTint('prop')"
                        />
                    </label>
                    <button
                        type="button"
                        id="btn-editor-brush-tint-clear"
                        class="btn btn-sm btn-secondary"
                        onclick="window.satyaClearEditorBrushTint()"
                    >
                        "No Tint"
                    </button>
                </div>

                <div id="map-editor-panel-wall" class="map-editor-row" style="display: none;">
                    <label class="inline-label" for="map-editor-wall-kind">
                        <span>"Edge"</span>
                        <select
                            id="map-editor-wall-kind"
                            onchange="window.satyaUpdateEditorBrushControls()"
                        >
                            {satya_ui_core::WallBrushMode::ALL
                                .iter()
                                .map(|brush| {
                                    view! { <option value=brush.code()>{brush.label()}</option> }
                                })
                                .collect_view()}
                        </select>
                    </label>
                    <label class="inline-label" for="map-editor-wall-mat">
                        <span>"Material"</span>
                        <select
                            id="map-editor-wall-mat"
                            onchange="window.satyaUpdateEditorBrushControls()"
                        >
                            {satya_schema::MaterialClass::ALL
                                .iter()
                                .map(|m| {
                                    view! { <option value=m.as_str()>{m.label()}</option> }
                                })
                                .collect_view()}
                        </select>
                    </label>
                </div>

                <div id="map-editor-panel-surface" class="map-editor-row" style="display: none;">
                    <label class="inline-label" for="map-editor-surface-kind">
                        <span>"Texture"</span>
                        <select
                            id="map-editor-surface-kind"
                            onchange="window.satyaUpdateEditorBrushControls()"
                        >
                            {satya_schema::SurfaceFeatureKind::ALL
                                .iter()
                                .map(|sk| {
                                    view! { <option value=sk.as_str()>{sk.label()}</option> }
                                })
                                .collect_view()}
                        </select>
                    </label>
                    <label class="inline-label" for="map-editor-surface-shape">
                        <span>"Shape"</span>
                        <select
                            id="map-editor-surface-shape"
                            onchange="window.satyaUpdateEditorBrushControls()"
                        >
                            {satya_ui_core::SurfaceBrushShape::ALL
                                .iter()
                                .map(|shape| {
                                    view! { <option value=shape.code()>{shape.label()}</option> }
                                })
                                .collect_view()}
                        </select>
                    </label>
                    <label class="inline-label" for="map-editor-surface-width">
                        <span>"Width(cm)"</span>
                        <input
                            type="number"
                            id="map-editor-surface-width"
                            class="map-ticks-input"
                            min="40"
                            max="1200"
                            step="20"
                            value="180"
                            onchange="window.satyaUpdateEditorBrushControls()"
                        />
                    </label>
                    <label class="inline-label" for="map-editor-surface-tint">
                        <span>"Tint"</span>
                        <input
                            type="color"
                            id="map-editor-surface-tint"
                            class="dice-color-input"
                            value="#7c8ea6"
                            onchange="window.satyaSetEditorBrushTint('surface')"
                        />
                    </label>
                    <button
                        type="button"
                        id="btn-editor-surface-tint-clear"
                        class="btn btn-sm btn-secondary"
                        onclick="window.satyaClearEditorBrushTint()"
                    >
                        "No Tint"
                    </button>
                    <button
                        type="button"
                        id="btn-editor-surface-finish"
                        class="btn btn-sm btn-accent"
                        style="display: none;"
                        onclick="window.satyaFinishEditorSurface()"
                    >
                        "✓ Finish Zone"
                    </button>
                    <button
                        type="button"
                        id="btn-editor-surface-cancel"
                        class="btn btn-sm btn-secondary"
                        style="display: none;"
                        onclick="window.satyaCancelEditorDraft()"
                    >
                        "✕ Cancel"
                    </button>
                </div>

                <div id="map-editor-panel-ground" class="map-editor-row" style="display: none;">
                    <label class="inline-label" for="map-editor-ground-override">
                        <span>"Base Texture"</span>
                        <select
                            id="map-editor-ground-override"
                            onchange="window.satyaApplyEditorGroundStyle()"
                        >
                            {satya_ui_core::GROUND_OVERRIDE_OPTIONS
                                .iter()
                                .map(|&(val, label)| {
                                    view! { <option value=val>{label}</option> }
                                })
                                .collect_view()}
                        </select>
                    </label>
                    <label class="inline-label" for="map-editor-ground-tint">
                        <span>"Ground Tint"</span>
                        <input
                            type="color"
                            id="map-editor-ground-tint"
                            class="dice-color-input"
                            value="#6b7280"
                            onchange="window.satyaApplyEditorGroundStyle()"
                        />
                    </label>
                    <button
                        type="button"
                        id="btn-editor-ground-clear"
                        class="btn btn-sm btn-secondary"
                        onclick="window.satyaClearEditorGroundStyle()"
                    >
                        "Reset Ground"
                    </button>
                </div>

                <div
                    id="map-editor-inspector"
                    class="map-editor-inspector"
                    style="display: none;"
                >
                    <span id="map-editor-sel-label" class="map-editor-sel-label">"Selected"</span>
                    <span id="map-editor-sel-prop-controls" class="map-editor-row">
                        <button
                            type="button"
                            id="btn-editor-sel-rot-ccw"
                            class="btn btn-sm btn-secondary"
                            onclick="window.satyaEditorRotateSelected(-15)"
                        >
                            "⟲ -15°"
                        </button>
                        <button
                            type="button"
                            id="btn-editor-sel-rot-cw"
                            class="btn btn-sm btn-secondary"
                            onclick="window.satyaEditorRotateSelected(15)"
                        >
                            "⟳ +15°"
                        </button>
                        <label class="inline-label" for="map-editor-sel-rot">
                            <span>"Deg"</span>
                            <input
                                type="number"
                                id="map-editor-sel-rot"
                                class="map-ticks-input"
                                min="0"
                                max="359"
                                step="5"
                                value="0"
                                onchange="window.satyaEditorSetSelectedRot()"
                            />
                        </label>
                        <button
                            type="button"
                            id="btn-editor-sel-shrink"
                            class="btn btn-sm btn-secondary"
                            onclick="window.satyaEditorStretchSelected(-25)"
                        >
                            "Span −"
                        </button>
                        <button
                            type="button"
                            id="btn-editor-sel-stretch"
                            class="btn btn-sm btn-secondary"
                            onclick="window.satyaEditorStretchSelected(25)"
                        >
                            "Span +"
                        </button>
                        <label class="inline-label" for="map-editor-sel-decorative">
                            <input
                                type="checkbox"
                                id="map-editor-sel-decorative"
                                onchange="window.satyaEditorToggleSelectedDecorative()"
                            />
                            <span>"Visual Only"</span>
                        </label>
                        <button
                            type="button"
                            id="btn-editor-sel-dup"
                            class="btn btn-sm btn-secondary"
                            onclick="window.satyaEditorDuplicateSelected()"
                        >
                            "Duplicate"
                        </button>
                    </span>
                    <span
                        id="map-editor-sel-surface-wrap"
                        class="map-editor-row"
                        style="display: none;"
                    >
                        <label class="inline-label" for="map-editor-sel-surface-kind">
                            <span>"Zone Texture"</span>
                            <select
                                id="map-editor-sel-surface-kind"
                                onchange="window.satyaEditorSetSelectedSurfaceKind()"
                            >
                                {satya_schema::SurfaceFeatureKind::ALL
                                    .iter()
                                    .map(|sk| {
                                        view! { <option value=sk.as_str()>{sk.label()}</option> }
                                    })
                                    .collect_view()}
                            </select>
                        </label>
                    </span>
                    <label class="inline-label" for="map-editor-sel-tint">
                        <span>"Tint"</span>
                        <input
                            type="color"
                            id="map-editor-sel-tint"
                            class="dice-color-input"
                            value="#7c8ea6"
                            oninput="window.satyaEditorSetSelectedTint()"
                        />
                    </label>
                    <button
                        type="button"
                        id="btn-editor-sel-tint-clear"
                        class="btn btn-sm btn-secondary"
                        onclick="window.satyaEditorClearSelectedTint()"
                    >
                        "Clear Tint"
                    </button>
                    <button
                        type="button"
                        id="btn-editor-sel-del"
                        class="btn btn-sm btn-danger"
                        onclick="window.satyaEditorDeleteSelected()"
                    >
                        "Delete"
                    </button>
                </div>
            </div>

            <div class="dice-material-toolbar map-tactical-subbar" role="group" aria-label="Tactical Movement, Cover & Miniature Controls">
                <div class="map-ctrl-section-title">"Tactical & Miniature"</div>
                <label class="inline-label" for="map-weapon-select">
                    <span>"Weapon"</span>
                    <select
                        id="map-weapon-select"
                        title="Active firearm used to grade cover penetration vs. concealment"
                        onchange="window.satyaUpdateMapTacticalControls()"
                    >
                        {[
                            "hk416_carbine_556",
                            "sig_p320_9mm",
                            "mp7_pdw_57",
                            "benelli_m4_12ga",
                            "akm_762x39",
                            "scar_h_762x51",
                            "ai_atx_65cm",
                        ]
                        .into_iter()
                        .filter_map(|id| {
                            satya_engine::lookup_firearm_preset(id).map(|spec| (id, spec))
                        })
                        .map(|(id, spec)| {
                            let pen = satya_engine::evaluate_granular_firearm_ballistics(spec, 15.0)
                                .base_armor_pen;
                            let label = format!("{} (Pen {pen})", spec.name);
                            view! { <option value=id>{label}</option> }
                        })
                        .collect_view()}
                    </select>
                </label>
                <label class="inline-label" for="map-gait-select">
                    <span>"Gait"</span>
                    <select
                        id="map-gait-select"
                        onchange="window.satyaUpdateMapTacticalControls()"
                    >
                        {satya_engine::environment_vehicles::CombatMovementGait::ALL
                            .iter()
                            .copied()
                            .map(|gait| {
                                let sel = gait == satya_engine::environment_vehicles::CombatMovementGait::CombatGlideTacticalWalk;
                                view! { <option value=gait.code() selected=sel>{gait.label()}</option> }
                            })
                            .collect_view()}
                    </select>
                </label>
                <label class="inline-label" for="map-ticks-input">
                    <span>"Ticks"</span>
                    <input
                        type="number"
                        id="map-ticks-input"
                        class="map-ticks-input"
                        min="1"
                        max="40"
                        value="8"
                        onchange="window.satyaUpdateMapTacticalControls()"
                    />
                </label>
                <label class="inline-label" for="map-click-mode">
                    <span>"Click"</span>
                    <select
                        id="map-click-mode"
                        onchange="window.satyaUpdateMapTacticalControls()"
                    >
                        {satya_ui_core::MapInteractionMode::ALL
                            .iter()
                            .map(|mode| view! { <option value=mode.code()>{mode.label()}</option> })
                            .collect_view()}
                    </select>
                </label>
                <label
                    id="map-prop-brush-wrap"
                    class="inline-label"
                    for="map-prop-brush-select"
                    style="display: none;"
                >
                    <span>"Brush"</span>
                    <select
                        id="map-prop-brush-select"
                        title="Choose Tile/Wall cycle, Erase Prop, or a multi-cell prop to place in Paint mode"
                        onchange="window.satyaUpdateMapPropBrush()"
                    >
                        <option value="">"Wall / Door / Window Edge"</option>
                        <option value="__erase__">"Erase Prop"</option>
                        {satya_ui_core::PROP_BRUSH_GROUPS
                            .iter()
                            .map(|&(group_label, kinds)| {
                                view! {
                                    <optgroup label=group_label>
                                        {kinds
                                            .iter()
                                            .map(|kind| {
                                                view! { <option value=kind.as_str()>{kind.label()}</option> }
                                            })
                                            .collect_view()}
                                    </optgroup>
                                }
                            })
                            .collect_view()}
                    </select>
                </label>
                <button
                    type="button"
                    id="btn-map-prop-rotate"
                    class="btn btn-sm btn-secondary"
                    title="Rotate prop brush clockwise by +15° (full 360° orientation; hotkey R)"
                    style="display: none;"
                    onclick="window.satyaRotateMapPropBrush()"
                >
                    "Rot +15°"
                </button>
                <label
                    id="map-prop-rot-wrap"
                    class="inline-label"
                    for="map-prop-rot-deg"
                    style="display: none;"
                >
                    <span>"Deg"</span>
                    <input
                        type="number"
                        id="map-prop-rot-deg"
                        class="map-ticks-input"
                        min="0"
                        max="359"
                        step="5"
                        value="0"
                        title="Exact 0..359° prop orientation angle"
                        onchange="window.satyaSetMapPropRotationDeg()"
                    />
                </label>
                <button
                    type="button"
                    id="btn-map-snap-toggle"
                    class="btn btn-sm btn-secondary"
                    title="Toggle free continuous placement vs. 0.50m increment snapping"
                    style="display: none;"
                    onclick="window.satyaToggleMapGridSnap()"
                >
                    "Snap: Free"
                </button>
                <label class="inline-label" for="map-token-model-select">
                    <span>"Figure"</span>
                    <select
                        id="map-token-model-select"
                        onchange="window.satyaUpdateSelectedTokenVisual()"
                    >
                        {render_token_figure_options()}
                    </select>
                </label>
                <label class="inline-label" for="map-token-stance-select">
                    <span>"Stance"</span>
                    <select
                        id="map-token-stance-select"
                        title="Selected token posture (Standing, Kneeling, or Prone)"
                        onchange="window.satyaUpdateSelectedTokenVisual()"
                    >
                        {satya_schema::TokenStanceKind::ALL
                            .iter()
                            .map(|stance| {
                                view! { <option value=stance.as_wire_str()>{stance.label()}</option> }
                            })
                            .collect_view()}
                    </select>
                </label>
                <label class="inline-label" for="map-token-color">
                    <span>"Tint"</span>
                    <input
                        type="color"
                        id="map-token-color"
                        class="dice-color-input"
                        value="#38bdf8"
                        oninput="window.satyaUpdateSelectedTokenVisual()"
                    />
                </label>
                <label
                    id="map-token-visibility-wrap"
                    class="inline-label"
                    for="map-token-visibility-select"
                >
                    <span>"Visibility"</span>
                    <select
                        id="map-token-visibility-select"
                        title="Selected token visibility (Public or GM Only hidden)"
                        onchange="window.satyaUpdateSelectedTokenVisual()"
                    >
                        {[
                            satya_schema::MessageVisibility::Public,
                            satya_schema::MessageVisibility::GmOnly,
                        ]
                        .into_iter()
                        .map(|vis| view! { <option value=vis.code()>{vis.label()}</option> })
                        .collect_view()}
                    </select>
                </label>
                <div class="map-editor-row">
                    <button
                        type="button"
                        id="btn-map-add-token-toggle"
                        class="btn btn-sm btn-accent"
                        title="Add a character, ally, or enemy miniature to the battlemap"
                        onclick="window.satyaToggleMapTokenSpawner()"
                    >
                        "+ Add Miniature"
                    </button>
                    <button
                        type="button"
                        id="btn-map-remove-token"
                        class="btn btn-sm btn-danger"
                        title="Remove the currently selected miniature from the map (GM / Solo)"
                        onclick="window.satyaRemoveSelectedMapToken()"
                    >
                        "Remove Selected"
                    </button>
                </div>
                <div id="map-active-tokens-list" class="map-active-tokens-list"></div>
                <div
                    id="map-token-spawner-panel"
                    class="map-token-spawner-panel"
                    style="display: none;"
                    role="region"
                    aria-label="Add Miniature to Battlemap"
                >
                    <label class="inline-label" for="map-spawn-source-select">
                        <span>"Source"</span>
                        <select
                            id="map-spawn-source-select"
                            onchange="window.satyaSelectMapSpawnSource()"
                        >
                            <option value="tpl:enemy">"Hostile Guard (Enemy)"</option>
                        </select>
                    </label>
                    <label class="inline-label" for="map-spawn-label-input">
                        <span>"Label"</span>
                        <input
                            type="text"
                            id="map-spawn-label-input"
                            class="map-save-title-input"
                            placeholder="Name (e.g. Dr. Vance, SecOps #1)"
                        />
                    </label>
                    <label class="inline-label" for="map-spawn-faction-select">
                        <span>"Role"</span>
                        <select
                            id="map-spawn-faction-select"
                            onchange="window.satyaSpawnFactionChanged()"
                        >
                            {satya_ui_core::SpawnFactionRole::ALL
                                .iter()
                                .map(|role| view! { <option value=role.code()>{role.label()}</option> })
                                .collect_view()}
                        </select>
                    </label>
                    <label class="inline-label" for="map-spawn-model-select">
                        <span>"Figure"</span>
                        <select id="map-spawn-model-select">
                            {render_token_figure_options()}
                        </select>
                    </label>
                    <label class="inline-label" for="map-spawn-color-input">
                        <span>"Tint"</span>
                        <input
                            type="color"
                            id="map-spawn-color-input"
                            class="dice-color-input"
                            value="#f87171"
                        />
                    </label>
                    <label
                        id="map-spawn-visibility-wrap"
                        class="inline-label"
                        for="map-spawn-visibility-select"
                    >
                        <span>"Visibility"</span>
                        <select id="map-spawn-visibility-select">
                            {[
                                satya_schema::MessageVisibility::Public,
                                satya_schema::MessageVisibility::GmOnly,
                            ]
                            .into_iter()
                            .map(|vis| view! { <option value=vis.code()>{vis.label()}</option> })
                            .collect_view()}
                        </select>
                    </label>
                    <div class="map-editor-row">
                        <button
                            type="button"
                            id="btn-map-spawn-auto"
                            class="btn btn-sm btn-accent"
                            onclick="window.satyaSpawnMapTokenNow()"
                        >
                            "Place on Map"
                        </button>
                        <button
                            type="button"
                            id="btn-map-spawn-click-mode"
                            class="btn btn-sm btn-secondary"
                            onclick="window.satyaToggleMapClickPlaceMode()"
                        >
                            "Click Map to Place"
                        </button>
                    </div>
                    <span id="map-spawn-status-hint" class="stat-note"></span>
                </div>
                <button
                    type="button"
                    id="btn-map-apply-cover"
                    class="btn btn-sm btn-secondary"
                    title="Send evaluated Cover Δ_ext into the Task Resolution 2d20 drawer"
                    onclick="window.satyaApplyMapCoverToRoller()"
                >
                    "Send Cover Δ_ext → 2d20"
                </button>
            </div>
            </aside>
            <button
                type="button"
                id="btn-map-controls-drawer-tab"
                class="btn-map-drawer-tab"
                title="Slide out Sector & View Controls Drawer"
                aria-label="Expand Sector & View Controls Drawer"
                aria-expanded="false"
                aria-controls="map-controls-sidebar"
                onclick="window.satyaToggleMapControlsDrawer()"
            >
                <span id="map-controls-drawer-chevron" class="drawer-tab-chevron" aria-hidden="true">"▸"</span>
                <span class="drawer-tab-label">"Sector & View"</span>
            </button>
            </div>

            <div id="tabletop-map-viewport" class="tabletop-map-viewport">
                <div
                    id="map-draft-banner"
                    class="map-draft-banner"
                    role="status"
                    style="display: none;"
                >
                    <span id="map-draft-banner-text">
                        "LOCAL DRAFT PREVIEW — Edits, Generate Sector, and Load stay local until pushed"
                    </span>
                    <button
                        type="button"
                        class="btn btn-sm btn-accent"
                        onclick="window.satyaPushDraftMapToSession()"
                    >
                        "Push to Session"
                    </button>
                    <button
                        type="button"
                        class="btn btn-sm btn-secondary"
                        onclick="window.satyaReturnToActiveSceneMap()"
                    >
                        "Return to Active Scene"
                    </button>
                </div>
                <div id="wgpu-map-canvas-wrap" class="wgpu-map-canvas-wrap">
                    <canvas
                        id="wgpu-map-canvas"
                        class="wgpu-map-canvas"
                        width="720"
                        height="420"
                        aria-label="3D/2D WebGPU Tactical Diorama Battlemap (1.0m Grid)"
                    ></canvas>
                </div>
                <div
                    id="tabletop-map-svg-fallback"
                    class="tabletop-map-svg-fallback"
                    style="display: none;"
                    inner_html=satya_ui_core::default_tactical_map_svg_html()
                ></div>
                <div
                    id="tabletop-map-placeholder"
                    class="tabletop-map-placeholder"
                    style="display: none;"
                >
                    "Awaiting tactical map generation (`generate_tactical_map`) or GM map update..."
                </div>
                <img
                    id="tabletop-map-img"
                    class="tabletop-map-img"
                    alt="Tactical Battlemap"
                    style="display: none;"
                />
                <button
                    type="button"
                    id="btn-map-continue-north"
                    class="btn btn-sm btn-accent map-edge-continue-btn map-edge-north"
                    title="Generate a seamless procedural sector north of this map edge"
                    style="display: none;"
                    onclick="window.satyaContinueMapDir('NORTH')"
                >
                    "▲ Continue North"
                </button>
                <button
                    type="button"
                    id="btn-map-continue-south"
                    class="btn btn-sm btn-accent map-edge-continue-btn map-edge-south"
                    title="Generate a seamless procedural sector south of this map edge"
                    style="display: none;"
                    onclick="window.satyaContinueMapDir('SOUTH')"
                >
                    "▼ Continue South"
                </button>
                <button
                    type="button"
                    id="btn-map-continue-west"
                    class="btn btn-sm btn-accent map-edge-continue-btn map-edge-west"
                    title="Generate a seamless procedural sector west of this map edge"
                    style="display: none;"
                    onclick="window.satyaContinueMapDir('WEST')"
                >
                    "◀ Continue West"
                </button>
                <button
                    type="button"
                    id="btn-map-continue-east"
                    class="btn btn-sm btn-accent map-edge-continue-btn map-edge-east"
                    title="Generate a seamless procedural sector east of this map edge"
                    style="display: none;"
                    onclick="window.satyaContinueMapDir('EAST')"
                >
                    "Continue East ▶"
                </button>
                <div
                    id="map-floor-switcher"
                    class="map-floor-switcher"
                    style="display: none;"
                    aria-label="Floor Level Switcher"
                ></div>
                <div
                    id="map-hover-tooltip"
                    class="map-hover-tooltip"
                    role="status"
                    style="display: none;"
                ></div>
            </div>
            </div>
            <div
                id="tabletop-map-los-hud"
                class="map-los-hud"
                aria-live="polite"
                inner_html=satya_ui_core::default_tactical_map_hud_html()
            ></div>
            <div class="roster-bar">
                <span class="roster-title">"Miniatures (1.0m Grid · Wheel: Zoom · Drag: Pan [2D] / Orbit [3D] · Click: Move · Ctrl+Hover: Aim · Arrows: Compass · V: FOV):"</span>
                <div
                    id="tabletop-token-list"
                    class="roster-chips"
                    inner_html=satya_ui_core::default_tactical_map_tokens_html()
                ></div>
            </div>
        </div>
    }
}
