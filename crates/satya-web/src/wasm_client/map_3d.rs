//! Interactive `1.0m` Tactical Map State, Grid Coordinate Math, LoS/Cover & Gait Reach Overlays,
//! and DOM / Stage Refresh Synchronization (`#notebook-pane-maps`).
//!
//! Companion modules:
//! - [`crate::wasm_client::map_3d_input`] handles click/movement/generation actions and REST sync.
//! - [`crate::wasm_client::map_3d_wgpu`] drives the live `wgpu` 3D Diorama / 2D Ortho canvas
//!   (`#wgpu-map-canvas`) and `.glb` character miniatures.
//! - [`crate::wasm_client::map_2d_art`] renders the illustrated 2D battlemap (`#tabletop-map-svg-fallback`),
//!   which is both the user-selectable `Mode: 2D Battlemap` view and the automatic no-WebGPU fallback.

pub use crate::wasm_client::map_2d_art::*;
pub use crate::wasm_client::map_3d_input::*;
pub use crate::wasm_client::map_3d_wgpu::*;
pub use crate::wasm_client::map_edge_edit::*;
pub use crate::wasm_client::map_editor::*;
pub use crate::wasm_client::map_token_spawner::*;
pub use crate::wasm_client::map_vault::*;
pub use satya_3d_assets::{
    DioramaLightingPreset, DioramaShaderMode, MapInteractionMode, TerrainBrush,
};

use crate::wasm_client::dom::{
    escape_html, escape_js_single_quoted_attr, get_element, local_storage_get, local_storage_set,
    set_class, set_display, set_html, set_input_value, set_select_value, set_text,
};
use satya_engine::ballistics::lookup_firearm_preset;
use satya_engine::environment_vehicles::CombatMovementGait;
use satya_maps::barrier_ballistics::{
    BallisticShotEvaluation, BallisticShotQuery, BarrierPenetrationVerdict, evaluate_ballistic_shot,
};
use satya_maps::tactical_map::{
    FacingAwarenessArc, GaitReachQuery, ReachableField, ReachableStrip, SectorPreset,
    TacticalLosEvaluation, TacticalSceneView, TokenFovOverlay, build_procedural_map_request,
    classify_relative_facing_arc, compass_label_for_deg, compute_reachable_continuous,
    compute_token_fov_overlay, evaluate_los_continuous,
};
use satya_maps::tactical_map_geom::{
    MapHoverInspection, TOKEN_PICK_RADIUS_M, migrate_legacy_tiles_to_vector,
};
use satya_schema::{CoverGrade, GmMapUpdateRequest, MessageVisibility, TokenPlacement};
use std::cell::RefCell;
use wasm_bindgen::JsCast;

/// Storage key persisting whether the Map tab's left Sector & View drawer is expanded.
const STORAGE_KEY_MAP_CONTROLS_DRAWER_OPEN: &str = "satya.map.controls_drawer_open";

/// Client-side interactive state for the `Maps` notebook tab.
#[derive(Debug, Clone)]
pub struct TacticalMapUiState {
    pub map: GmMapUpdateRequest,
    pub selected_entity_id: Option<String>,
    pub hovered_cell: Option<(i32, i32)>,
    /// Continuous cursor coordinate in meters (`0.0..board_w_m`, `0.0..board_h_m`).
    pub hovered_point_m: Option<(f32, f32)>,
    /// Live Object & Ground Hover Inspector result at `hovered_point_m`.
    pub hover_inspection: Option<MapHoverInspection>,
    /// Pinned `[I]` / `#btn-map-inspect-toggle` floating inspector card state.
    pub inspect_mode_pinned: bool,
    /// Temporary `Alt`-key hold state for floating inspector card.
    pub alt_inspect_held: bool,
    /// Persistent toggle showing the selected miniature's wall-clipped FOV & awareness cones (`#btn-map-fov-toggle` / `V`).
    pub show_fov_overlay: bool,
    /// Temporary `Ctrl`-key hold state rotating the selected miniature toward the cursor (`Ctrl` [Hold]).
    pub ctrl_aim_held: bool,
    /// `true` when `ctrl_aim_held` modified the selected miniature's facing locally and needs session sync on release.
    pub ctrl_aim_dirty: bool,
    /// Bitmask of currently held Arrow keys (`UP=1, RIGHT=2, DOWN=4, LEFT=8`) for 8-way compass snap.
    pub held_compass_arrows: u8,
    /// Cached wall-clipped focal & peripheral FOV cones for the selected miniature when `show_fov_overlay || ctrl_aim_held`.
    pub selected_fov: Option<TokenFovOverlay>,
    /// Optional `0.50m` increment snapping when placing props in `edit_terrain` mode.
    pub snap_to_half_meter: bool,
    pub gait: CombatMovementGait,
    pub tick_budget: u32,
    /// Active toolbar pointer interaction mode (`MoveOrSelect`, `MeasureLos`, or `EditTerrain`).
    pub interaction_mode: MapInteractionMode,
    pub selected_weapon_id: String,
    pub wall_cutaway: bool,
    pub last_los: Option<TacticalLosEvaluation>,
    pub last_ballistic: Option<BallisticShotEvaluation>,
    pub reachable_field: Option<ReachableField>,
    pub reachable_strips: Vec<ReachableStrip>,
    pub seed_counter: i64,
    /// `true` shows the illustrated 2D battlemap instead of the WebGPU diorama (`#btn-map-view-mode`).
    pub view_battlemap: bool,
    /// Draws the visual `1.0m` / `5.0m` scale grid overlay on the 2D battlemap (`#btn-map-grid-overlay`).
    pub show_grid_overlay: bool,
    /// Paper/ink SVG filter style for the 2D battlemap (`#map-ink-style-select`).
    pub ink_style: satya_map_art::BattlemapInkStyle,
    /// Ground & prop material mode (`Painted` WebP tiles vs. `ProceduralVector` SVG fills).
    pub texture_mode: satya_map_art::BattlemapTextureMode,
    /// Active brush selection in `EditTerrain` mode (`WallEdge`, `Erase`, or `Prop(PropKind)`).
    pub edit_prop_brush: TerrainBrush,
    /// Clockwise placement rotation (`0..=359°`, `+15°` steps or direct numeric input) when placing props.
    pub edit_prop_rotation_deg: i32,
    /// 2D SVG battlemap viewport zoom/pan camera and drag state.
    pub camera_2d: satya_map_art::BattlemapCamera2d,
    /// Direction of an in-flight local continuation click/overscroll so the incoming map nudges into the new area.
    pub pending_stitch_nudge: Option<satya_schema::MapContinuationDir>,
    /// True while a `/map` procedural continuation POST request is in flight.
    pub continuation_in_flight: bool,
    /// When `true`, map edits, generation, and vault loads stay local instead of overwriting the session map.
    pub draft_mode: bool,
    /// Snapshot of the last authoritative session map before entering `draft_mode` (updated if WS pushes while drafting).
    pub active_session_map_backup: Option<GmMapUpdateRequest>,
    /// `true` when the server broadcast a newer session map while `draft_mode` was active.
    pub session_map_updated_while_drafting: bool,
    /// `true` when the Add Miniature drawer (`#map-token-spawner-panel`) is expanded.
    pub token_spawner_open: bool,
    /// When `Some`, the next left-click on the map places this miniature at the clicked location.
    pub pending_token_spawn: Option<PendingTokenSpawn>,
    /// `true` when the Map tab's left Sector & View slider drawer (`#map-controls-drawer`) is open.
    pub controls_drawer_open: bool,
}

impl Default for TacticalMapUiState {
    fn default() -> Self {
        let map =
            build_procedural_map_request("map-starter", SectorPreset::default(), None, 20, 14, 42);
        let selected = map.tokens.first().map(|t| t.entity_id.clone());
        let camera_2d = satya_map_art::BattlemapCamera2d::default();
        let mut st = Self {
            map,
            selected_entity_id: selected,
            hovered_cell: None,
            hovered_point_m: None,
            hover_inspection: None,
            inspect_mode_pinned: false,
            alt_inspect_held: false,
            show_fov_overlay: false,
            ctrl_aim_held: false,
            ctrl_aim_dirty: false,
            held_compass_arrows: 0,
            selected_fov: None,
            snap_to_half_meter: false,
            gait: CombatMovementGait::CombatGlideTacticalWalk,
            tick_budget: 8,
            interaction_mode: MapInteractionMode::MoveOrSelect,
            selected_weapon_id: "hk416_carbine_556".to_string(),
            wall_cutaway: true,
            last_los: None,
            last_ballistic: None,
            reachable_field: None,
            reachable_strips: Vec::new(),
            seed_counter: 42,
            view_battlemap: false,
            show_grid_overlay: true,
            ink_style: satya_map_art::BattlemapInkStyle::default(),
            texture_mode: satya_map_art::BattlemapTextureMode::default(),
            edit_prop_brush: TerrainBrush::WallEdge,
            edit_prop_rotation_deg: 0,
            camera_2d,
            pending_stitch_nudge: None,
            continuation_in_flight: false,
            draft_mode: false,
            active_session_map_backup: None,
            session_map_updated_while_drafting: false,
            token_spawner_open: false,
            pending_token_spawn: None,
            controls_drawer_open: false,
        };
        st.recompute_overlays();
        st
    }
}

impl TacticalMapUiState {
    /// Enters local draft preview mode, backing up the current active scene map.
    pub fn enter_draft_mode(&mut self) {
        if !self.draft_mode {
            self.draft_mode = true;
            self.active_session_map_backup = Some(self.map.clone());
            self.session_map_updated_while_drafting = false;
        }
    }

    /// Exits local draft preview mode and restores the backed-up active scene map if present.
    pub fn exit_draft_mode_restore_backup(&mut self) -> bool {
        self.draft_mode = false;
        self.session_map_updated_while_drafting = false;
        if let Some(saved) = self.active_session_map_backup.take() {
            self.map = saved;
            self.recompute_overlays();
            true
        } else {
            false
        }
    }

    /// Buffers an incoming server session map broadcast while drafting so the local preview isn't clobbered.
    pub fn buffer_incoming_session_map_if_drafting(
        &mut self,
        incoming: &GmMapUpdateRequest,
    ) -> bool {
        if self.draft_mode {
            self.active_session_map_backup = Some(incoming.clone());
            self.session_map_updated_while_drafting = true;
            true
        } else {
            false
        }
    }
    pub fn ensure_vector_scene_populated(&mut self) {
        if !self.map.tiles.is_empty() {
            migrate_legacy_tiles_to_vector(
                &self.map.tiles,
                self.map.grid_width,
                self.map.grid_height,
                &mut self.map.wall_edges,
                &mut self.map.props,
            );
            self.map.tiles.clear();
        }
    }

    pub fn recompute_overlays(&mut self) {
        self.ensure_vector_scene_populated();
        if self.selected_entity_id.is_none()
            || !self
                .map
                .tokens
                .iter()
                .any(|t| Some(&t.entity_id) == self.selected_entity_id.as_ref())
        {
            self.selected_entity_id = self
                .map
                .tokens
                .iter()
                .find(|t| self.map.token_floor(&t.entity_id) == self.map.active_floor)
                .or_else(|| self.map.tokens.first())
                .map(|t| t.entity_id.clone());
        }

        let (board_w_m, board_h_m) = self.map.board_size_m();
        if let Some(sel_id) = self.selected_entity_id.as_deref()
            && self.map.token_floor(sel_id) == self.map.active_floor
            && let Some(sel_tok) = self.map.tokens.iter().find(|t| t.entity_id == sel_id)
        {
            let start_m = self.map.token_pos_m(sel_tok);
            let occupied: Vec<(f32, f32)> = self
                .map
                .tokens
                .iter()
                .filter(|t| {
                    t.entity_id != sel_id
                        && self.map.token_floor(&t.entity_id) == self.map.active_floor
                })
                .map(|t| self.map.token_pos_m(t))
                .collect();
            let scene = TacticalSceneView {
                width_m: board_w_m,
                height_m: board_h_m,
                edges: &self.map.wall_edges,
                props: &self.map.props,
                surfaces: &self.map.surfaces,
            };
            let field = compute_reachable_continuous(
                &scene,
                &occupied,
                GaitReachQuery {
                    start_m,
                    spd_eff: 11,
                    hgt_m: 1.80,
                    gait: self.gait,
                    tick_budget: self.tick_budget,
                },
            );
            self.reachable_strips = field.merged_row_runs();
            self.reachable_field = Some(field);
        } else {
            self.reachable_field = None;
            self.reachable_strips.clear();
        }
        self.recompute_hover_los();
        self.recompute_selected_fov();
    }

    /// Recomputes only [`Self::last_los`] and [`Self::last_ballistic`] from the selected miniature
    /// to [`Self::hovered_point_m`] (falling back to [`Self::hovered_cell`] or another token)
    /// without re-running the gait flood-fill or FOV raycasts.
    pub fn recompute_hover_los(&mut self) {
        let (board_w_m, board_h_m) = self.map.board_size_m();
        let cell_m = self.map.cell_size_m();
        if let Some(sel_id) = self.selected_entity_id.as_deref()
            && self.map.token_floor(sel_id) == self.map.active_floor
            && let Some(sel_tok) = self.map.tokens.iter().find(|t| t.entity_id == sel_id)
        {
            let start_m = self.map.token_pos_m(sel_tok);
            let scene = TacticalSceneView {
                width_m: board_w_m,
                height_m: board_h_m,
                edges: &self.map.wall_edges,
                props: &self.map.props,
                surfaces: &self.map.surfaces,
            };
            let target_m = self
                .hovered_point_m
                .or_else(|| {
                    self.hovered_cell
                        .map(|(gx, gy)| ((gx as f32 + 0.5) * cell_m, (gy as f32 + 0.5) * cell_m))
                })
                .or_else(|| {
                    self.map
                        .tokens
                        .iter()
                        .find(|t| {
                            t.entity_id != sel_id
                                && self.map.token_floor(&t.entity_id) == self.map.active_floor
                        })
                        .map(|t| self.map.token_pos_m(t))
                });
            let last_los = target_m.map(|tm| evaluate_los_continuous(&scene, start_m, tm));
            let firearm = lookup_firearm_preset(&self.selected_weapon_id)
                .or_else(|| lookup_firearm_preset("hk416_carbine_556"));
            self.last_ballistic = target_m.zip(firearm).map(|(tm, f)| {
                evaluate_ballistic_shot(BallisticShotQuery {
                    scene: &scene,
                    attacker_m: start_m,
                    target_m: tm,
                    firearm: f,
                    net_successes: 0,
                    hit_frame_or_stud: false,
                })
            });
            self.last_los = last_los;
        } else {
            self.last_los = None;
            self.last_ballistic = None;
        }
    }

    /// Recomputes [`Self::selected_fov`] when `show_fov_overlay` or `ctrl_aim_held` is active.
    pub fn recompute_selected_fov(&mut self) {
        if !(self.show_fov_overlay || self.ctrl_aim_held) {
            self.selected_fov = None;
            return;
        }
        let Some(sel_id) = self.selected_entity_id.as_deref() else {
            self.selected_fov = None;
            return;
        };
        if self.map.token_floor(sel_id) != self.map.active_floor {
            self.selected_fov = None;
            return;
        }
        let Some(tok) = self.map.tokens.iter().find(|t| t.entity_id == sel_id) else {
            self.selected_fov = None;
            return;
        };
        let origin_m = self.map.token_pos_m(tok);
        let (_, _, facing_deg) = resolve_token_visual(&self.map, tok);
        let scene = TacticalSceneView::from_map(&self.map);
        self.selected_fov = Some(compute_token_fov_overlay(
            &scene,
            &tok.entity_id,
            origin_m,
            facing_deg,
        ));
    }
}

thread_local! {
    static MAP_UI_STATE: RefCell<TacticalMapUiState> =
        RefCell::new(TacticalMapUiState::default());
}

pub fn with_map_ui<F, R>(f: F) -> R
where
    F: FnOnce(&TacticalMapUiState) -> R,
{
    MAP_UI_STATE.with(|c| f(&c.borrow()))
}

pub fn with_map_ui_mut<F, R>(f: F) -> R
where
    F: FnOnce(&mut TacticalMapUiState) -> R,
{
    MAP_UI_STATE.with(|c| f(&mut c.borrow_mut()))
}

/// Converts grid coordinates `(gx, gy)` to centered world-space `(wx, wz)` in meters.
#[must_use]
pub fn grid_cell_to_world_xz(
    gx: i32,
    gy: i32,
    grid_w: i32,
    grid_h: i32,
    cell_size_m: f32,
) -> [f32; 2] {
    let wx = ((gx as f32 + 0.5) - (grid_w as f32 * 0.5)) * cell_size_m;
    let wz = ((gy as f32 + 0.5) - (grid_h as f32 * 0.5)) * cell_size_m;
    [wx, wz]
}

/// Converts world-space `(wx, wz)` in meters back into `(gx, gy)` grid indices if inside bounds.
#[must_use]
pub fn world_xz_to_grid_cell(
    wx: f32,
    wz: f32,
    grid_w: i32,
    grid_h: i32,
    cell_size_m: f32,
) -> Option<(i32, i32)> {
    let scale = cell_size_m.max(0.25);
    let gx = ((wx / scale) + (grid_w as f32 * 0.5)).floor() as i32;
    let gy = ((wz / scale) + (grid_h as f32 * 0.5)).floor() as i32;
    if gx >= 0 && gy >= 0 && gx < grid_w && gy < grid_h {
        Some((gx, gy))
    } else {
        None
    }
}

pub fn parse_movement_gait_code(code: &str) -> CombatMovementGait {
    match code.trim() {
        "prone_crawl" => CombatMovementGait::ProneLowCrawl,
        "stealth_creep" => CombatMovementGait::StealthCreepCrouchWalk,
        "bounding_run" => CombatMovementGait::BoundingRunHustle,
        "all_out_sprint" => CombatMovementGait::AllOutSprint,
        _ => CombatMovementGait::CombatGlideTacticalWalk,
    }
}

/// Resolves `(model_preset, color_hex, facing_deg)` for a token on `map`.
#[must_use]
pub fn resolve_token_visual(
    map: &GmMapUpdateRequest,
    tok: &TokenPlacement,
) -> (String, String, f32) {
    if let Some(v) = map.visual_for(&tok.entity_id) {
        return (
            v.model_preset.clone(),
            v.color_hex.clone(),
            v.facing_deg as f32,
        );
    }
    let low = tok.label.to_ascii_lowercase();
    let is_hostile = low.contains("sentry")
        || low.contains("secops")
        || low.contains("hostile")
        || low.contains("daise")
        || tok.visibility == MessageVisibility::GmOnly;
    let preset = satya_schema::infer_token_model_preset_str(
        &tok.label,
        tok.visibility == MessageVisibility::GmOnly,
    );
    let color = if is_hostile { "#f87171" } else { "#38bdf8" };
    let facing = if is_hostile { 270.0 } else { 90.0 };
    (preset.to_string(), color.to_string(), facing)
}

/// Formats the tactical Range, Line-of-Sight, Cover $\Delta_{\text{ext}}$, and Gait Reach readout bar HTML.
#[must_use]
pub fn format_map_tactical_hud_html(ui: &TacticalMapUiState) -> String {
    let sel_tok_info = ui
        .selected_entity_id
        .as_deref()
        .and_then(|id| ui.map.tokens.iter().find(|t| t.entity_id == id))
        .map(|t| {
            let (tx_m, ty_m) = ui.map.token_pos_m(t);
            let (_, _, facing_deg) = resolve_token_visual(&ui.map, t);
            let facing_i = (facing_deg.round() as i32).rem_euclid(360);
            let compass = compass_label_for_deg(facing_i);
            (
                format!(
                    "{} ({tx_m:.2}m, {ty_m:.2}m · {facing_i:03}° {compass})",
                    escape_html(&t.label)
                ),
                facing_deg,
            )
        });
    let sel_label = sel_tok_info
        .as_ref()
        .map(|(lbl, _)| lbl.clone())
        .unwrap_or_else(|| "None selected".to_string());

    let Some(los) = ui.last_los.as_ref() else {
        return format!(
            r#"<span class="map-los-hud-main"><strong>Selected:</strong> {sel_label} · <strong>Reach ({ticks}t):</strong> Free metric point-and-click · Hover or click anywhere to move or measure Range &amp; Cover.</span>"#,
            ticks = ui.tick_budget
        );
    };

    let target_token_opt = ui
        .map
        .tokens
        .iter()
        .map(|t| (t, ui.map.token_pos_m(t)))
        .find(|(_, (px, py))| {
            (px - los.target_m.0).hypot(py - los.target_m.1) <= TOKEN_PICK_RADIUS_M
        });
    let target_name = target_token_opt
        .map(|(t, (px, py))| format!("{} @ ({px:.2}m, {py:.2}m)", escape_html(&t.label)))
        .unwrap_or_else(|| {
            let (tx, ty) = los.target_m;
            format!("Point ({tx:.2}m, {ty:.2}m)")
        });
    let target_combat_btn = target_token_opt
        .filter(|(t, _)| ui.selected_entity_id.as_deref() != Some(t.entity_id.as_str()))
        .map(|(t, _)| {
            let js_id = escape_js_single_quoted_attr(&t.entity_id);
            format!(
                r#"<button type="button" class="btn-chip" onclick="window.satyaTargetMapTokenInCombat('{js_id}')" title="Focus this opponent in the Combat tab and sync Range &amp; Cover">Target in Combat &#8599;</button>"#
            )
        })
        .unwrap_or_default();

    let pill_cls = match los.cover_grade {
        CoverGrade::Clear => "pill pill-active",
        CoverGrade::Concealment | CoverGrade::LowCover | CoverGrade::HighCover => "pill pill-iggy",
        CoverGrade::Blocked => "pill pill-muted",
    };
    let reach_note = ui
        .reachable_field
        .as_ref()
        .and_then(|f| f.ticks_at_m(los.target_m.0, los.target_m.1))
        .map(|t| format!(" · Reach: {t}t"))
        .unwrap_or_default();

    let bal_html = ui
        .last_ballistic
        .as_ref()
        .map(|b| {
            let b_cls = match b.verdict {
                BarrierPenetrationVerdict::Unobstructed
                | BarrierPenetrationVerdict::ConcealmentOnly
                | BarrierPenetrationVerdict::OvermatchedCover => "pill pill-active",
                BarrierPenetrationVerdict::PenetratesWithLoss => "pill pill-iggy",
                BarrierPenetrationVerdict::StoppedByBarrier => "pill pill-muted",
            };
            format!(
                r#"<span class="{b_cls}">{}</span>"#,
                escape_html(&b.summary_label)
            )
        })
        .unwrap_or_default();

    let arc_html = sel_tok_info
        .as_ref()
        .map(|&(_, facing_deg)| {
            let arc = classify_relative_facing_arc(los.attacker_m, facing_deg, los.target_m);
            let a_cls = match arc {
                FacingAwarenessArc::FocalFront => "pill pill-active",
                FacingAwarenessArc::PeripheralFlank => "pill pill-iggy",
                FacingAwarenessArc::RearBlindspot => "pill pill-muted",
            };
            format!(r#"<span class="{a_cls}">{}</span>"#, arc.label())
        })
        .unwrap_or_default();

    format!(
        r#"<span class="map-los-hud-main"><strong>{sel_label}</strong> → <strong>{target_name}</strong> · Range: <span class="mono">{:.2}m</span>{reach_note}</span><span class="map-los-hud-pills"><span class="{pill_cls}">{}</span>{arc_html}{bal_html}{target_combat_btn}</span>"#,
        los.distance_m,
        los.cover_grade.label()
    )
}

/// Default SSR tactical SVG battlemap markup (`20m x 14m` Sector 4 Orbital Airlock).
#[must_use]
pub fn default_tactical_map_svg_html() -> String {
    format_tactical_map_svg_markup(&TacticalMapUiState::default())
}

/// Default SSR tactical Range / Cover / Gait Reach readout HTML.
#[must_use]
pub fn default_tactical_map_hud_html() -> String {
    format_map_tactical_hud_html(&TacticalMapUiState::default())
}

/// Default SSR selectable token chip bar HTML.
#[must_use]
pub fn default_tactical_map_tokens_html() -> String {
    let ui = TacticalMapUiState::default();
    format_selectable_token_chips_html(&ui.map, ui.selected_entity_id.as_deref())
}

/// Synchronizes `#map-weapon-select` options with the active Character Sheet's non-stowed firearms
/// (or full catalog when unselected / `show_all_catalog_weapons`), keeping `selected_weapon_id` valid.
pub(crate) fn sync_map_weapon_select_from_sheet() {
    let (catalog, preferred) = crate::wasm_client::state::with_state(|st| {
        let cat = crate::wasm_client::combat_targets::resolve_available_ranged_weapons(
            &st.character_sheet,
            st.combat_workbench.show_all_catalog_weapons,
        );
        (cat, st.combat_workbench.firearm_preset_id.clone())
    });
    let next_id = with_map_ui_mut(|ui| {
        if !catalog.choices.is_empty()
            && !catalog.choices.iter().any(|c| c.id == ui.selected_weapon_id)
        {
            let chosen = if catalog.choices.iter().any(|c| c.id == preferred) {
                preferred
            } else {
                catalog.choices[0].id.clone()
            };
            ui.selected_weapon_id = chosen;
            ui.recompute_overlays();
        }
        ui.selected_weapon_id.clone()
    });
    let options_html =
        crate::wasm_client::combat_targets::format_map_weapon_options_html(&catalog, &next_id);
    set_html("map-weapon-select", &options_html);
    if !next_id.is_empty() {
        set_select_value("map-weapon-select", &next_id);
    }
}

/// Synchronizes all DOM elements inside `#notebook-pane-maps` (pill, token chips, LoS HUD, 2D battlemap,
/// and `wgpu` canvas). In `Mode: 2D Battlemap` the WebGPU diorama is not rendered.
pub fn refresh_map_dom_and_wgpu() {
    ensure_battlemap_view_pref_loaded();
    sync_map_weapon_select_from_sheet();
    let svg_visible = get_element("tabletop-map-svg-fallback")
        .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
        .is_some_and(|h| h.style().get_property_value("display").unwrap_or_default() != "none");

    let (
        pill_txt,
        tokens_html,
        hud_html,
        battlemap_on,
        sel_preset,
        sel_stance,
        sel_color,
        sel_vis,
        sel_wpn,
        edit_on,
        prop_brush,
        prop_rot,
        snap_on,
        inspect_pinned,
        floor_html,
        has_multi_floors,
    ) = with_map_ui(|ui| {
        let (bw_m, bh_m) = ui.map.board_size_m();
        let pill = format!("{} ({bw_m:.0}m × {bh_m:.0}m · Free Metric)", ui.map.title);
        let chips = format_selectable_token_chips_html(&ui.map, ui.selected_entity_id.as_deref());
        let hud = format_map_tactical_hud_html(ui);
        let floor_bar = format_map_floor_switcher_html(&ui.map, ui.selected_entity_id.as_deref());
        let (preset, stance, color, vis_str) = ui
            .selected_entity_id
            .as_deref()
            .and_then(|id| ui.map.tokens.iter().find(|t| t.entity_id == id))
            .map(|tok| {
                let (p, c, _) = resolve_token_visual(&ui.map, tok);
                let norm_s = ui
                    .map
                    .visual_for(&tok.entity_id)
                    .map_or("standing", |v| v.stance_pose.as_wire_str())
                    .to_string();
                let v_str = if tok.visibility == MessageVisibility::GmOnly {
                    "GM_ONLY"
                } else {
                    "PUBLIC"
                };
                (p, norm_s, c, v_str)
            })
            .unwrap_or_else(|| {
                (
                    "civilian_unarmed".to_string(),
                    "standing".to_string(),
                    "#38bdf8".to_string(),
                    "PUBLIC",
                )
            });
        (
            pill,
            chips,
            hud,
            ui.view_battlemap,
            preset,
            stance,
            color,
            vis_str,
            ui.selected_weapon_id.clone(),
            ui.interaction_mode == MapInteractionMode::EditTerrain,
            ui.edit_prop_brush,
            ui.edit_prop_rotation_deg,
            ui.snap_to_half_meter,
            ui.inspect_mode_pinned,
            floor_bar,
            ui.map.has_multiple_floors(),
        )
    });

    set_text("canvas-map-pill", &pill_txt);
    set_class("canvas-map-pill", "pill pill-active");
    set_display("tabletop-map-placeholder", "none");
    set_html("map-floor-switcher", &floor_html);
    set_display(
        "map-floor-switcher",
        if has_multi_floors { "flex" } else { "none" },
    );
    set_select_value("map-weapon-select", &sel_wpn);
    set_select_value("map-token-model-select", &sel_preset);
    set_select_value("map-token-stance-select", &sel_stance);
    set_input_value("map-token-color", &sel_color);
    set_select_value("map-token-visibility-select", sel_vis);
    set_display(
        "map-prop-brush-wrap",
        if edit_on { "inline-flex" } else { "none" },
    );
    set_select_value("map-prop-brush-select", prop_brush.as_str());
    let show_rot = edit_on && prop_brush.prop_kind().is_some();
    set_display(
        "btn-map-prop-rotate",
        if show_rot { "inline-flex" } else { "none" },
    );
    set_display(
        "map-prop-rot-wrap",
        if show_rot { "inline-flex" } else { "none" },
    );
    set_text("btn-map-prop-rotate", &format!("Rot {prop_rot}°"));
    set_input_value("map-prop-rot-deg", &prop_rot.to_string());
    set_display(
        "btn-map-snap-toggle",
        if edit_on { "inline-flex" } else { "none" },
    );
    set_text(
        "btn-map-snap-toggle",
        if snap_on { "Snap: 0.5m" } else { "Snap: Free" },
    );
    set_text(
        "btn-map-inspect-toggle",
        if inspect_pinned {
            "Inspect: ON [I]"
        } else {
            "Inspect [Alt/I]"
        },
    );
    set_html("tabletop-map-los-hud", &hud_html);
    set_html("tabletop-token-list", &tokens_html);
    sync_map_fov_toggle_dom();
    crate::wasm_client::map_hover_inspect::refresh_inspect_popup_if_visible();

    if battlemap_on || svg_visible {
        sync_battlemap_svg_host();
    }
    if !battlemap_on {
        refresh_map_wgpu_if_active();
    }
    crate::wasm_client::map_2d_camera::sync_map_camera_and_edge_controls_dom();
    crate::wasm_client::map_editor::sync_map_editor_dom();
    crate::wasm_client::map_vault::sync_map_vault_dom();
    sync_map_draft_dom();
    crate::wasm_client::map_token_spawner::sync_map_token_spawner_dom();
    sync_map_controls_drawer_dom();
}

/// Computed DOM class, chevron, and ARIA attributes for `#map-controls-drawer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapControlsDrawerDomState {
    pub drawer_class: &'static str,
    pub chevron: &'static str,
    pub aria_expanded: &'static str,
    pub tab_title: &'static str,
    pub tab_aria_label: &'static str,
}

/// Pure host-testable mapping from `open` state to `#map-controls-drawer` DOM state.
#[must_use]
pub const fn compute_map_controls_drawer_dom_state(open: bool) -> MapControlsDrawerDomState {
    if open {
        MapControlsDrawerDomState {
            drawer_class: "map-controls-drawer",
            chevron: "◂",
            aria_expanded: "true",
            tab_title: "Slide Sector & View Controls Drawer closed",
            tab_aria_label: "Collapse Sector & View Controls Drawer",
        }
    } else {
        MapControlsDrawerDomState {
            drawer_class: "map-controls-drawer is-collapsed",
            chevron: "▸",
            aria_expanded: "false",
            tab_title: "Slide out Sector & View Controls Drawer",
            tab_aria_label: "Expand Sector & View Controls Drawer",
        }
    }
}

/// Parses a persisted `localStorage` boolean string for `#map-controls-drawer`.
#[must_use]
pub fn parse_saved_map_drawer_open(raw: Option<&str>) -> bool {
    matches!(raw.map(str::trim), Some("1") | Some("true") | Some("TRUE"))
}

/// Reconciles `#map-controls-drawer`, `#map-controls-sidebar` inert/ARIA, and pull-tab state.
pub fn sync_map_controls_drawer_dom() {
    let open = with_map_ui(|ui| ui.controls_drawer_open);
    let spec = compute_map_controls_drawer_dom_state(open);

    set_class("map-controls-drawer", spec.drawer_class);
    if let Some(aside) = get_element("map-controls-sidebar") {
        if open {
            let _ = aside.remove_attribute("aria-hidden");
            let _ = aside.remove_attribute("inert");
        } else {
            let _ = aside.set_attribute("aria-hidden", "true");
            let _ = aside.set_attribute("inert", "");
        }
    }
    if let Some(tab) = get_element("btn-map-controls-drawer-tab") {
        let _ = tab.set_attribute("aria-expanded", spec.aria_expanded);
        let _ = tab.set_attribute("title", spec.tab_title);
        let _ = tab.set_attribute("aria-label", spec.tab_aria_label);
    }
    set_text("map-controls-drawer-chevron", spec.chevron);
    if let Some(close_btn) = get_element("btn-collapse-map-controls") {
        let _ = close_btn.set_attribute("aria-expanded", spec.aria_expanded);
    }
}

/// Sets the Sector & View slider drawer open/closed, optionally persisting to `localStorage`.
pub fn set_map_controls_drawer_open(open: bool, persist: bool) {
    with_map_ui_mut(|ui| {
        ui.controls_drawer_open = open;
    });
    if persist {
        local_storage_set(
            STORAGE_KEY_MAP_CONTROLS_DRAWER_OPEN,
            if open { "1" } else { "0" },
        );
    }
    sync_map_controls_drawer_dom();
}

/// Restores the user's last Sector & View drawer open/closed preference on startup.
pub fn restore_saved_map_controls_drawer() {
    let raw = local_storage_get(STORAGE_KEY_MAP_CONTROLS_DRAWER_OPEN);
    let open = parse_saved_map_drawer_open(raw.as_deref());
    set_map_controls_drawer_open(open, false);
}

/// Toggles the Map tab's left Sector & View slider drawer (`#map-controls-drawer`).
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn satya_toggle_map_controls_drawer() {
    let next_open = with_map_ui(|ui| !ui.controls_drawer_open);
    set_map_controls_drawer_open(next_open, true);
}

/// Syncs `#btn-map-fov-toggle` label and highlight state from [`TacticalMapUiState`].
pub fn sync_map_fov_toggle_dom() {
    let (show_fov, ctrl_aim) = with_map_ui(|ui| (ui.show_fov_overlay, ui.ctrl_aim_held));
    set_text(
        "btn-map-fov-toggle",
        if show_fov {
            "FOV: ON [V]"
        } else if ctrl_aim {
            "FOV: Aim [Ctrl]"
        } else {
            "FOV: Off [V]"
        },
    );
    set_class(
        "btn-map-fov-toggle",
        if show_fov || ctrl_aim {
            "btn btn-sm btn-accent"
        } else {
            "btn btn-sm btn-secondary"
        },
    );
}

/// Formats the floating floor switcher pill bar + cross-floor move buttons for multi-floor maps.
#[must_use]
pub fn format_map_floor_switcher_html(
    map: &GmMapUpdateRequest,
    selected_id: Option<&str>,
) -> String {
    if !map.has_multiple_floors() {
        return String::new();
    }
    let mut levels = map.floors.clone();
    levels.sort_by_key(|f| f.floor_index);
    let mut out = String::new();
    for fl in &levels {
        let count = map
            .tokens
            .iter()
            .filter(|t| map.token_floor(&t.entity_id) == fl.floor_index)
            .count();
        let active_cls = if fl.floor_index == map.active_floor {
            " active"
        } else {
            ""
        };
        let badge = escape_html(&fl.short_badge());
        let label = escape_html(&fl.label);
        let count_txt = if count > 0 {
            format!(" · {count}")
        } else {
            String::new()
        };
        let _ = std::fmt::Write::write_fmt(
            &mut out,
            format_args!(
                r#"<button type="button" class="map-floor-pill{active_cls}" title="{label}" onclick="window.satyaSelectMapFloor({})">{badge}{count_txt}</button>"#,
                fl.floor_index
            ),
        );
    }
    if let Some(sel_id) = selected_id
        && map.tokens.iter().any(|t| t.entity_id == sel_id)
    {
        let cur_fl = map.token_floor(sel_id);
        for fl in &levels {
            if fl.floor_index == cur_fl {
                continue;
            }
            let badge = escape_html(&fl.short_badge());
            let label = escape_html(&fl.label);
            let _ = std::fmt::Write::write_fmt(
                &mut out,
                format_args!(
                    r#"<button type="button" class="map-floor-move-btn" title="Move selected miniature to {label}" onclick="window.satyaMoveTokenToFloor({})">Move → {badge}</button>"#,
                    fl.floor_index
                ),
            );
        }
    }
    out
}

/// Formats clickable token chips for `#tabletop-token-list` allowing 1-click selection of any miniature.
#[must_use]
pub fn format_selectable_token_chips_html(
    map: &GmMapUpdateRequest,
    selected_id: Option<&str>,
) -> String {
    if map.tokens.is_empty() {
        return r#"<span class="pill pill-muted">No tokens on map</span>"#.to_string();
    }
    let multi_floor = map.has_multiple_floors();
    map.tokens
        .iter()
        .map(|tok| {
            let vis_suffix = if tok.visibility != MessageVisibility::Public {
                format!(" · {:?}", tok.visibility)
            } else {
                String::new()
            };
            let active_cls = if selected_id == Some(tok.entity_id.as_str()) {
                "pill pill-active"
            } else {
                "pill pill-iggy"
            };
            let safe_id = crate::wasm_client::dom::escape_js_single_quoted_attr(&tok.entity_id);
            let (px_cm, py_cm) = map.token_pos_cm(tok);
            let cell_cx = tok.x * map.cell_size_cm.max(25) + map.cell_size_cm.max(25) / 2;
            let cell_cy = tok.y * map.cell_size_cm.max(25) + map.cell_size_cm.max(25) / 2;
            let coord_label = if (px_cm - cell_cx).abs() <= 2 && (py_cm - cell_cy).abs() <= 2 {
                format!("({}, {})", tok.x, tok.y)
            } else {
                format!("({:.2}m, {:.2}m)", px_cm as f32 / 100.0, py_cm as f32 / 100.0)
            };
            let floor_prefix = if multi_floor {
                format!("[{}] ", satya_schema::default_floor_badge(map.token_floor(&tok.entity_id)))
            } else {
                String::new()
            };
            format!(
                r#"<button type="button" class="btn-chip {active_cls}" onclick="window.satyaSelectMapToken('{safe_id}')">{floor_prefix}{} {coord_label}{vis_suffix}</button>"#,
                escape_html(&tok.label),
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Ingests an authoritative [`GmMapUpdateRequest`] from `ServerWsPacket::MapUpdated` or REST history.
pub fn apply_incoming_map_update(incoming: &GmMapUpdateRequest) {
    let (old_size, new_size, stitch_dir, nudge, size_changed, new_map_id) = with_map_ui_mut(|ui| {
        let new_map_id = incoming.map_id != ui.map.map_id;
        let old_size = ui.map.board_size_m();
        let new_size = incoming.board_size_m();
        let size_changed =
            incoming.grid_width != ui.map.grid_width || incoming.grid_height != ui.map.grid_height;
        let explicit_nudge = ui.pending_stitch_nudge.take();
        ui.continuation_in_flight = false;
        let stitch_dir = satya_map_art::detect_map_stitch_dir(&ui.map, incoming, explicit_nudge);
        if let Some(dir) = stitch_dir {
            ui.camera_2d
                .adjust_after_stitch(old_size, new_size, dir, explicit_nudge.is_some());
        } else if size_changed {
            ui.camera_2d.reset_for_board(new_size);
        }
        ui.map = incoming.clone();
        ui.recompute_overlays();
        (
            old_size,
            new_size,
            stitch_dir,
            explicit_nudge.is_some(),
            size_changed,
            new_map_id,
        )
    });
    if new_map_id {
        crate::wasm_client::map_editor::reset_editor_selection_and_drafts(true);
    }
    if let Some(dir) = stitch_dir {
        crate::wasm_client::map_3d_wgpu::shift_3d_camera_on_stitch(old_size, new_size, dir, nudge);
    } else if size_changed {
        crate::wasm_client::map_3d_wgpu::reset_3d_map_camera_for_board(new_size);
    }
    mark_map_wgpu_dirty();
    if !incoming.image_url.is_empty()
        && incoming.tiles.is_empty()
        && let Some(img) = get_element("tabletop-map-img")
    {
        let _ = img.set_attribute("src", &incoming.image_url);
    }
    refresh_map_dom_and_wgpu();
    crate::wasm_client::combat_tracker::notify_map_state_changed();
}

/// Returns `true` when the Maps tab is in Local Draft / Preview mode.
#[must_use]
pub fn is_map_draft_mode() -> bool {
    with_map_ui(|ui| ui.draft_mode)
}

/// Synchronizes the Draft Mode toolbar buttons and `#map-draft-banner` visibility/text.
pub fn sync_map_draft_dom() {
    let (draft_on, bg_updated) =
        with_map_ui(|ui| (ui.draft_mode, ui.session_map_updated_while_drafting));
    set_text(
        "btn-map-draft-mode",
        if draft_on {
            "Draft Mode: ON"
        } else {
            "Draft Mode: Off"
        },
    );
    set_class(
        "btn-map-draft-mode",
        if draft_on {
            "btn btn-sm btn-accent"
        } else {
            "btn btn-sm btn-secondary"
        },
    );
    set_display(
        "btn-map-push-draft",
        if draft_on { "inline-flex" } else { "none" },
    );
    set_display(
        "btn-map-return-scene",
        if draft_on { "inline-flex" } else { "none" },
    );
    set_display("map-draft-banner", if draft_on { "flex" } else { "none" });
    set_text(
        "map-draft-banner-text",
        if bg_updated {
            "LOCAL DRAFT PREVIEW — Active session map updated in background (click Return to Active Scene to view)"
        } else {
            "LOCAL DRAFT PREVIEW — Edits, Generate Sector, and Load stay local until pushed"
        },
    );
}

/// Handles an incoming `ServerWsPacket::MapUpdated` frame, buffering it if Draft Mode is active.
pub fn handle_server_session_map_broadcast(incoming: &GmMapUpdateRequest) {
    let buffered = with_map_ui_mut(|ui| ui.buffer_incoming_session_map_if_drafting(incoming));
    if buffered {
        sync_map_draft_dom();
    } else {
        apply_incoming_map_update(incoming);
    }
}

/// Fetches the authoritative active tactical map from `GET /api/sessions/:session_id/map` and renders it.
pub fn sync_session_map_from_server(announce: bool) {
    let (auth_token, session_id, shielded) = crate::wasm_client::state::with_state(|st| {
        (
            st.auth_token.clone(),
            st.session_id.clone(),
            st.solo_spoiler_shield,
        )
    });
    let (Some(token), Some(sid)) = (auth_token, session_id) else {
        if announce {
            crate::wasm_client::chat_and_ttrpg::append_system_notice(
                "Join or resume a session to sync its active tactical map.",
            );
        }
        return;
    };

    #[cfg(target_arch = "wasm32")]
    {
        use crate::wasm_client::dom::fetch_json;
        use wasm_bindgen_futures::spawn_local;

        let url = if shielded {
            format!("/api/sessions/{sid}/map?spoiler_shield=true")
        } else {
            format!("/api/sessions/{sid}/map")
        };
        spawn_local(async move {
            match fetch_json::<(), GmMapUpdateRequest>("GET", &url, Some(&token), None).await {
                Ok(map) => {
                    let title = map.title.clone();
                    let map_id = map.map_id.clone();
                    apply_incoming_map_update(&map);
                    if announce {
                        crate::wasm_client::chat_and_ttrpg::append_system_notice(&format!(
                            "Synced active scene map: {title} ({map_id})"
                        ));
                    }
                }
                Err(err) => {
                    if announce {
                        crate::wasm_client::chat_and_ttrpg::append_system_notice(&format!(
                            "Could not sync session map: {err}"
                        ));
                    }
                }
            }
        });
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (token, sid, shielded, announce);
}

/// Manual button handler for `#btn-map-sync-session` (`Sync Scene Map`).
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn satya_sync_session_map() {
    with_map_ui_mut(|ui| {
        ui.draft_mode = false;
        ui.active_session_map_backup = None;
        ui.session_map_updated_while_drafting = false;
    });
    sync_map_draft_dom();
    sync_session_map_from_server(true);
}

/// Toggles Local Draft / Preview mode so generating, loading, or editing maps does not overwrite the session map.
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn satya_toggle_map_draft_mode() {
    if is_map_draft_mode() {
        satya_return_to_active_scene_map();
        return;
    }
    with_map_ui_mut(|ui| ui.enter_draft_mode());
    sync_map_draft_dom();
    crate::wasm_client::chat_and_ttrpg::append_system_notice(
        "Map Draft Mode enabled — local changes will not overwrite the active session scene.",
    );
}

/// Exits Draft Mode, restores the backed-up scene map, and refreshes from the active session if connected.
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn satya_return_to_active_scene_map() {
    let restored = with_map_ui_mut(|ui| ui.exit_draft_mode_restore_backup());
    if restored {
        crate::wasm_client::map_editor::reset_editor_selection_and_drafts(true);
    }
    mark_map_wgpu_dirty();
    refresh_map_dom_and_wgpu();
    let connected = crate::wasm_client::state::with_state(|st| {
        st.auth_token.is_some() && st.session_id.is_some()
    });
    if connected {
        sync_session_map_from_server(true);
    }
}

/// Returns `(auth_token, session_id)` if currently authenticated inside an active session.
pub(crate) fn session_map_auth() -> Option<(String, String)> {
    crate::wasm_client::state::with_state(|st| {
        Some((st.auth_token.clone()?, st.session_id.clone()?))
    })
}

/// Issues `POST /api/sessions/{sid}/map` with `req`.
pub(crate) async fn request_session_map_post(
    sid: &str,
    token: &str,
    req: &satya_schema::GenerateSessionMapRequest,
) -> Result<GmMapUpdateRequest, String> {
    crate::wasm_client::dom::fetch_json::<_, GmMapUpdateRequest>(
        "POST",
        &format!("/api/sessions/{sid}/map"),
        Some(token),
        Some(req),
    )
    .await
}

/// Posts a session map mutation to `POST /api/sessions/{sid}/map` when online and not in Draft Mode,
/// applying the authoritative server response via [`apply_incoming_map_update`].
pub(crate) fn post_session_map_edit(req: satya_schema::GenerateSessionMapRequest) {
    if is_map_draft_mode() {
        return;
    }
    let Some((token, sid)) = session_map_auth() else {
        return;
    };
    #[cfg(target_arch = "wasm32")]
    {
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(updated) = request_session_map_post(&sid, &token, &req).await {
                apply_incoming_map_update(&updated);
            }
        });
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (token, sid, req);
}

/// Publishes the current local draft map to the active session (`POST /api/sessions/:id/map`) and exits Draft Mode.
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn satya_push_draft_map_to_session() {
    if !crate::wasm_client::map_2d_camera::local_user_can_author_map() {
        return;
    }
    let Some((token, sid)) = session_map_auth() else {
        crate::wasm_client::chat_and_ttrpg::append_system_notice(
            "Join a session as GM / Solo GM to push a draft map.",
        );
        return;
    };
    let mut draft = with_map_ui(|ui| ui.map.clone());
    draft.sync_active_floor_snapshot();

    #[cfg(target_arch = "wasm32")]
    {
        use satya_schema::GenerateSessionMapRequest;
        use wasm_bindgen_futures::spawn_local;

        let req = GenerateSessionMapRequest {
            load_map: Some(Box::new(draft)),
            populate_roster_tokens: false,
            ..Default::default()
        };
        spawn_local(async move {
            match request_session_map_post(&sid, &token, &req).await {
                Ok(updated) => {
                    with_map_ui_mut(|ui| {
                        ui.draft_mode = false;
                        ui.active_session_map_backup = None;
                        ui.session_map_updated_while_drafting = false;
                    });
                    apply_incoming_map_update(&updated);
                    crate::wasm_client::chat_and_ttrpg::append_system_notice(
                        "Pushed draft map to active session.",
                    );
                }
                Err(err) => {
                    crate::wasm_client::chat_and_ttrpg::append_system_notice(&format!(
                        "Failed to push draft map to session: {err}"
                    ));
                }
            }
        });
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (token, sid, draft);
}

#[cfg(test)]
mod tests {
    use super::*;
    use satya_maps::tactical_map_geom::resolve_token_destination_cm;

    #[test]
    fn test_world_xz_and_grid_cell_roundtrip_and_svg_hud_formatters() {
        for gy in 0..14 {
            for gx in 0..20 {
                let [wx, wz] = grid_cell_to_world_xz(gx, gy, 20, 14, 1.0);
                assert_eq!(world_xz_to_grid_cell(wx, wz, 20, 14, 1.0), Some((gx, gy)));
            }
        }
        let [wx, wz] = metric_to_world_xz(7.35, 4.18, 20.0, 14.0);
        let round = world_xz_to_metric(wx, wz, 20.0, 14.0).expect("in bounds");
        assert!((round.0 - 7.35).abs() < 1e-4 && (round.1 - 4.18).abs() < 1e-4);

        let mut ui = TacticalMapUiState::default();
        assert!(ui.map.tiles.is_empty());
        let hud = format_map_tactical_hud_html(&ui);
        assert!(hud.contains("Sara (Valkyrie)"));
        let svg = format_tactical_map_svg_markup(&ui);
        assert!(svg.starts_with(r#"<div class="battlemap-stack">"#));
        assert!(svg.ends_with("</svg></div>"));

        // Continuous off-grid point movement
        let sel = ui.selected_entity_id.clone().unwrap();
        let ok = resolve_token_destination_cm(&ui.map, &sel, 263, 418).is_ok();
        assert!(ok, "continuous metric movement should succeed in open deck");

        // Verify weapon-graded barrier HUD across Apartment drywall/furniture & Estate masonry/foliage
        ui.map = build_procedural_map_request(
            "apt",
            SectorPreset::ResidentialApartment,
            None,
            20,
            14,
            42,
        );
        ui.selected_weapon_id = "sig_p320_9mm".to_string();
        ui.recompute_overlays();
        assert!(ui.last_ballistic.is_some());
        let hud_9mm = format_map_tactical_hud_html(&ui);
        ui.selected_weapon_id = "scar_h_762x51".to_string();
        ui.recompute_overlays();
        let hud_762 = format_map_tactical_hud_html(&ui);
        assert_ne!(hud_9mm, hud_762);

        // Verify multi-floor Luxurious Mansion formats #map-floor-switcher & token badges
        let mansion =
            build_procedural_map_request("mansion", SectorPreset::LuxuryMansion, None, 24, 18, 42);
        let sel_id = mansion.tokens.first().map(|t| t.entity_id.as_str());
        let switcher_html = format_map_floor_switcher_html(&mansion, sel_id);
        assert!(
            switcher_html.contains("satyaSelectMapFloor("),
            "{switcher_html}"
        );
        assert!(
            switcher_html.contains("satyaMoveTokenToFloor("),
            "{switcher_html}"
        );
        let chips_html = format_selectable_token_chips_html(&mansion, sel_id);
        assert!(chips_html.contains("[1F]"), "{chips_html}");
    }

    #[test]
    fn test_map_draft_mode_backups_buffers_broadcasts_and_restores() {
        let mut ui = TacticalMapUiState {
            map: build_procedural_map_request(
                "map-fight-1",
                SectorPreset::CommunityClinicAnnex,
                None,
                20,
                14,
                7,
            ),
            ..Default::default()
        };
        assert!(!ui.draft_mode);

        // Entering draft mode snapshots the active scene
        ui.enter_draft_mode();
        assert!(ui.draft_mode);
        assert_eq!(
            ui.active_session_map_backup
                .as_ref()
                .map(|m| m.map_id.as_str()),
            Some("map-fight-1")
        );

        // Local draft replacement does not touch the backup
        ui.map = build_procedural_map_request(
            "map-local-draft",
            SectorPreset::WoodlandCreek,
            None,
            24,
            18,
            99,
        );
        assert_eq!(ui.map.map_id, "map-local-draft");

        // Incoming WS map broadcast updates the backup without overwriting the local draft
        let newer_session_map = build_procedural_map_request(
            "map-fight-2",
            SectorPreset::CorporateServerBunker,
            None,
            20,
            14,
            11,
        );
        assert!(ui.buffer_incoming_session_map_if_drafting(&newer_session_map));
        assert!(ui.session_map_updated_while_drafting);
        assert_eq!(ui.map.map_id, "map-local-draft");

        // Exiting draft mode restores the latest buffered active session map
        assert!(ui.exit_draft_mode_restore_backup());
        assert!(!ui.draft_mode);
        assert!(!ui.session_map_updated_while_drafting);
        assert!(ui.active_session_map_backup.is_none());
        assert_eq!(ui.map.map_id, "map-fight-2");
    }

    #[test]
    fn test_map_controls_drawer_default_persistence_and_dom_state() {
        let ui = TacticalMapUiState::default();
        assert!(!ui.controls_drawer_open);

        assert!(!parse_saved_map_drawer_open(None));
        assert!(!parse_saved_map_drawer_open(Some("0")));
        assert!(!parse_saved_map_drawer_open(Some("false")));
        assert!(parse_saved_map_drawer_open(Some("1")));
        assert!(parse_saved_map_drawer_open(Some("true")));

        let closed = compute_map_controls_drawer_dom_state(false);
        assert_eq!(closed.drawer_class, "map-controls-drawer is-collapsed");
        assert_eq!(closed.chevron, "▸");
        assert_eq!(closed.aria_expanded, "false");

        let open = compute_map_controls_drawer_dom_state(true);
        assert_eq!(open.drawer_class, "map-controls-drawer");
        assert_eq!(open.chevron, "◂");
        assert_eq!(open.aria_expanded, "true");
    }
}
