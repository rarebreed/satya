//! Pure-Rust Tactical Map UI state, editor brush specs, 2D SVG battlemap composition helpers,
//! and SSR tactical map/HUD/token chip HTML formatters (`satya-ui-core`).

use std::fmt::Write as _;

use crate::html::{StickyHoldToggle, escape_html, escape_js_single_quoted_attr};
pub use satya_3d_assets::{
    DEFAULT_DICE_PAIR_PALETTE, DioramaLightingPreset, DioramaShaderMode, MapInteractionMode,
    TerrainBrush,
};
use satya_engine::ballistics::lookup_firearm_preset;
use satya_engine::environment_vehicles::CombatMovementGait;
pub use satya_map_art::BattlemapInkStyle;
use satya_map_art::{
    BATTLEMAP_CELL_PX, TokenRenderInput, battlemap_theme_for_preset, push_token_2d_svg,
};
use satya_maps::barrier_ballistics::{
    BallisticShotEvaluation, BallisticShotQuery, BarrierPenetrationVerdict, evaluate_ballistic_shot,
};
use satya_maps::map_dressing::make_prop_at_cm;
use satya_maps::tactical_map::{
    FacingAwarenessArc, GaitReachQuery, ReachableField, ReachableStrip, SectorPreset,
    TacticalLosEvaluation, TacticalSceneView, TokenFovOverlay, build_procedural_map_request,
    classify_relative_facing_arc, compass_label_for_deg, compute_reachable_continuous,
    compute_token_fov_overlay, evaluate_los_continuous,
};
use satya_maps::tactical_map_geom::{
    MapHoverCategory, MapHoverInspection, TOKEN_PICK_RADIUS_M, migrate_legacy_tiles_to_vector,
};
use satya_schema::{
    CoverGrade, GmMapUpdateRequest, MessageVisibility, PropKind, TokenPlacement,
    WallEdgeKind,
};

/// Grouped [`PropKind`] catalog displayed in `#map-prop-brush-select` when `edit_terrain` mode is active.
pub const PROP_BRUSH_GROUPS: &[(&str, &[PropKind])] = &[
    (
        "Living & Office",
        &[
            PropKind::Sofa,
            PropKind::Loveseat,
            PropKind::Armchair,
            PropKind::ReclinerChair,
            PropKind::CoffeeTable,
            PropKind::Rug,
            PropKind::RunnerRug,
            PropKind::RoundRug,
            PropKind::DiningTable,
            PropKind::RoundTable,
            PropKind::Booth,
            PropKind::Bed,
            PropKind::SingleBed,
            PropKind::Nightstand,
            PropKind::Dresser,
            PropKind::LinenCloset,
            PropKind::Desk,
            PropKind::DeskL,
            PropKind::DeskT,
            PropKind::DeskClutter,
            PropKind::DeskLamp,
            PropKind::StandingLamp,
            PropKind::TvStand,
            PropKind::Stereo,
            PropKind::Bookshelf,
            PropKind::FilingCabinet,
            PropKind::WaterCooler,
            PropKind::Wardrobe,
            PropKind::Bathtub,
            PropKind::ShowerStall,
            PropKind::SpaBath,
            PropKind::Toilet,
            PropKind::Urinal,
            PropKind::ChangingTable,
            PropKind::BathroomSink,
            PropKind::BathroomTrashCan,
            PropKind::WasherDryer,
            PropKind::FloorClothes,
            PropKind::FloorToys,
            PropKind::Planter,
        ],
    ),
    (
        "Kitchen, Cafe & Retail",
        &[
            PropKind::KitchenCounter,
            PropKind::Stove,
            PropKind::Fridge,
            PropKind::IndoorTrashCan,
            PropKind::BarCounter,
            PropKind::BackBarShelf,
            PropKind::BarStool,
            PropKind::PoolTable,
            PropKind::Jukebox,
            PropKind::EspressoCounter,
            PropKind::CommercialPrepTable,
            PropKind::CommercialGrillHood,
            PropKind::BuffetCounter,
            PropKind::FastFoodCounter,
            PropKind::SodaFountain,
            PropKind::DriveThruMenuBoard,
            PropKind::HostStand,
            PropKind::DeepFryerStation,
            PropKind::PatioUmbrellaTable,
            PropKind::DisplayRack,
            PropKind::CheckoutCounter,
            PropKind::MallKiosk,
            PropKind::RefrigeratedDisplayCase,
            PropKind::ClothingRack,
            PropKind::PharmacyCounter,
            PropKind::VendingMachine,
            PropKind::SnackVendingMachine,
            PropKind::AtmKiosk,
        ],
    ),
    (
        "Medical & Scientific",
        &[
            PropKind::HospitalBed,
            PropKind::Cot,
            PropKind::Gurney,
            PropKind::SurgicalTable,
            PropKind::ImagingScanner,
            PropKind::PrivacyCurtain,
            PropKind::MedicalCounter,
            PropKind::NurseStation,
            PropKind::TelemetryMonitor,
            PropKind::BiohazardBin,
            PropKind::LinenCart,
            PropKind::LabBench,
            PropKind::SolderingStation,
            PropKind::TestBench,
            PropKind::Printer3dStation,
            PropKind::AirCompressor,
            PropKind::CncMill,
            PropKind::ServerRack,
            PropKind::FumeHood,
        ],
    ),
    (
        "Industrial & Tactical",
        &[
            PropKind::WoodCrate,
            PropKind::DrumCluster,
            PropKind::CargoPallet,
            PropKind::SteelShelving,
            PropKind::FireExtinguisher,
            PropKind::AcUnit,
            PropKind::TrashCan,
            PropKind::GarbagePile,
            PropKind::StreetDebris,
            PropKind::Dumpster,
            PropKind::JerseyBarrier,
            PropKind::StructuralPillar,
            PropKind::ElevatedCatwalk,
            PropKind::Stairwell,
            PropKind::SwitchbackStairwell,
            PropKind::FireEscapeStairs,
            PropKind::ElevatorCar,
            PropKind::ServiceElevator,
            PropKind::ConveyorBelt,
            PropKind::IndustrialPress,
            PropKind::RoboticAssemblyArm,
            PropKind::ToolChestWorkbench,
            PropKind::PalletRack,
            PropKind::Forklift,
            PropKind::ShippingContainer,
            PropKind::CommandConsole,
            PropKind::EvaSuitLocker,
            PropKind::SciFiCargoPod,
            PropKind::HullDebris,
            PropKind::ConferenceTable,
            PropKind::CopyMachine,
        ],
    ),
    (
        "Awakened 2035 & Grid",
        &[
            PropKind::CryoComputeCluster,
            PropKind::BioServerVat,
            PropKind::AirGappedTerminal,
            PropKind::BiometricTurnstile,
            PropKind::SecurityCameraMast,
            PropKind::DroneDockPad,
            PropKind::HvTransformer,
            PropKind::PadTransformer,
            PropKind::DieselGenerator,
            PropKind::BatteryBankWall,
            PropKind::ElectricalSwitchgear,
            PropKind::WiringJunctionBox,
            PropKind::WaterPurifierKiosk,
        ],
    ),
    (
        "Outdoors & Vehicles",
        &[
            PropKind::LargeTree,
            PropKind::MediumTree,
            PropKind::Hedge,
            PropKind::Bush,
            PropKind::Boulder,
            PropKind::FallenLog,
            PropKind::ParkBench,
            PropKind::PicnicTable,
            PropKind::SmallFountain,
            PropKind::MediumFountain,
            PropKind::LargeFountain,
            PropKind::Gazebo,
            PropKind::BbqGrill,
            PropKind::GardenShed,
            PropKind::HotTub,
            PropKind::BrownstoneStoop,
            PropKind::AwningCanopy,
            PropKind::StreetLamp,
            PropKind::BusShelter,
            PropKind::CropRow,
            PropKind::HayBaleStack,
            PropKind::LivestockTrough,
            PropKind::Silo,
            PropKind::Wheelbarrow,
            PropKind::Horse,
            PropKind::Cow,
            PropKind::Pig,
            PropKind::Chicken,
            PropKind::Goat,
            PropKind::Dog,
            PropKind::PlanterTable,
            PropKind::ConservatorySpecimenIsland,
            PropKind::Car,
            PropKind::PickupTruck,
            PropKind::UtilityVan,
            PropKind::Tractor,
        ],
    ),
    (
        "Landscaping & Terrain",
        &[
            PropKind::GardenBed,
            PropKind::GardenEdging,
            PropKind::StonePath,
            PropKind::GravelPath,
            PropKind::DirtPath,
            PropKind::MulchBed,
            PropKind::CreekWater,
            PropKind::DrainageDitch,
            PropKind::AsphaltDrive,
            PropKind::HazardSpill,
        ],
    ),
];

pub const GROUND_OVERRIDE_OPTIONS: &[(&str, &str)] = &[
    ("", "Theme Default (Auto)"),
    ("grass_meadow", "Meadow Grass"),
    ("grass_lush", "Lush Suburban Lawn"),
    ("grass_dry", "Dry Field Grass"),
    ("hardwood_plank", "Warm Hardwood Plank"),
    ("hardwood_walnut", "Dark Walnut Hardwood"),
    ("hardwood_ash", "Pale Ash Hardwood"),
    ("clinical_vinyl", "Clinical Hospital Vinyl"),
    ("linoleum_check", "Checkered Linoleum"),
    ("terrazzo_stone", "Polished Terrazzo"),
    ("ceramic_tile", "Ceramic Bath Tile"),
    ("marble_floor", "Polished Marble"),
    ("carpet_plush", "Plush Woven Carpet"),
    ("concrete_slab", "Clean Concrete Slab"),
    ("stained_concrete", "Stained Utility Concrete"),
    ("asphalt_road", "Asphalt Roadway"),
    ("herringbone_brick", "Herringbone Brick Pavers"),
    ("flagstone_paver", "Flagstone Courtyard"),
    ("server_raised_tile", "Server Room Raised Steel"),
    ("wood_deck", "Timber Decking"),
    ("packed_dirt", "Packed Dirt"),
    ("gravel_shoal", "Natural Gravel"),
];

satya_schema::define_flexible_wire_enum! {
    /// Edge stroke kind for [`EditorTool::PaintWall`].
    #[derive(Default)]
    pub enum WallBrushMode {
        #[default]
        Wall => ("wall", "Solid Wall"),
        DoorClosed => ("door_closed", "Closed Door"),
        DoorOpen => ("door_open", "Open Door"),
        Window => ("window", "Window Sill"),
        FenceWood => ("fence_wood", "Wooden Fence"),
        FenceWire => ("fence_wire", "Wire / Chain-Link Fence"),
        LowWallStone => ("low_wall_stone", "Stone Low Wall"),
        StallPartition => ("stall_partition", "Restroom Stall Divider"),
        EraseEdge => ("erase", "Remove Wall / Open"),
    }
}

impl WallBrushMode {
    #[must_use]
    pub fn parse_code(raw: &str) -> Self {
        Self::from_code_str(raw).unwrap_or_default()
    }

    #[must_use]
    pub const fn to_edge_kind(self) -> Option<WallEdgeKind> {
        match self {
            Self::Wall => Some(WallEdgeKind::Wall),
            Self::DoorClosed => Some(WallEdgeKind::DoorClosed),
            Self::DoorOpen => Some(WallEdgeKind::DoorOpen),
            Self::Window => Some(WallEdgeKind::Window),
            Self::FenceWood => Some(WallEdgeKind::FenceWood),
            Self::FenceWire => Some(WallEdgeKind::FenceWire),
            Self::LowWallStone => Some(WallEdgeKind::LowWallStone),
            Self::StallPartition => Some(WallEdgeKind::StallPartition),
            Self::EraseEdge => None,
        }
    }
}

satya_schema::define_flexible_wire_enum! {
    /// Geometric drawing mode for [`EditorTool::PaintSurface`].
    #[derive(Default)]
    pub enum SurfaceBrushShape {
        #[default]
        Rect => ("rect", "Rectangle Drag"),
        Polygon => ("polygon", "Multi-Point Polygon"),
        Ribbon => ("ribbon", "Curved Path / Ribbon"),
    }
}

impl SurfaceBrushShape {
    #[must_use]
    pub fn parse_code(raw: &str) -> Self {
        Self::from_code_str(raw).unwrap_or_default()
    }
}

satya_schema::define_flexible_wire_enum! {
    /// Faction alignment presets for quick token tinting and role categorization.
    #[derive(Default)]
    pub enum SpawnFactionRole {
        PartyPc => ("party_pc", "Party Character (PC)", aliases: ["pc", "party"]),
        #[default]
        AllyNpc => ("ally_npc", "Ally NPC"),
        EnemyNpc => ("enemy_npc", "Enemy / Hostile", aliases: ["enemy", "hostile"]),
        NeutralNpc => ("neutral_npc", "Neutral / Civilian", aliases: ["neutral", "civilian"]),
    }
}

impl SpawnFactionRole {
    /// Parses a UI select slug into [`SpawnFactionRole`].
    #[must_use]
    pub fn from_slug(raw: &str) -> Self {
        Self::from_code_str(raw).unwrap_or_default()
    }

    /// Default miniature ring/tint color for this alignment.
    #[must_use]
    pub const fn default_color_hex(self) -> &'static str {
        match self {
            Self::PartyPc => "#38bdf8",
            Self::AllyNpc => "#4ade80",
            Self::EnemyNpc => "#f87171",
            Self::NeutralNpc => "#f59e0b",
        }
    }

    /// Infers alignment from an NPC disposition string (`ALLY`, `HOSTILE`, etc.).
    #[must_use]
    pub fn from_disposition(disposition: Option<&str>) -> Self {
        let low = disposition.unwrap_or("").trim().to_ascii_lowercase();
        if low.contains("hostile") || low.contains("enemy") || low.contains("antag") {
            Self::EnemyNpc
        } else if low.contains("ally") || low.contains("friendly") || low.contains("support") {
            Self::AllyNpc
        } else if low.contains("neutral") || low.contains("bystander") || low.contains("civil") {
            Self::NeutralNpc
        } else {
            Self::AllyNpc
        }
    }
}

/// Complete specification for placing or clicking-to-place a miniature onto the active floor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingTokenSpawn {
    pub entity_id: Option<String>,
    pub label: String,
    pub model_preset: String,
    pub color_hex: String,
    pub portrait_url: Option<String>,
    pub visibility: MessageVisibility,
    pub is_template: bool,
}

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
    /// Pinned `[I]` / `#btn-map-inspect-toggle` and momentary `Alt`-hold state for floating inspector card.
    pub inspect_toggle: StickyHoldToggle,
    /// Persistent `[V]` / `#btn-map-fov-toggle` and momentary `Ctrl`-hold cursor aim state for miniature FOV.
    pub fov_toggle: StickyHoldToggle,
    /// `true` when `fov_toggle.hold_active` modified the selected miniature's facing locally and needs session sync on release.
    pub ctrl_aim_dirty: bool,
    /// Bitmask of currently held Arrow keys (`UP=1, RIGHT=2, DOWN=4, LEFT=8`) for 8-way compass snap.
    pub held_compass_arrows: u8,
    /// Cached wall-clipped focal & peripheral FOV cones for the selected miniature when `fov_toggle.is_visible()`.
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
            inspect_toggle: StickyHoldToggle::default(),
            fov_toggle: StickyHoldToggle::default(),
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

    /// Recomputes [`Self::selected_fov`] when `fov_toggle.is_visible()` is active.
    pub fn recompute_selected_fov(&mut self) {
        if !self.fov_toggle.is_visible() {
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
    CombatMovementGait::from_code_str(code).unwrap_or(CombatMovementGait::CombatGlideTacticalWalk)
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
            let safe_id = crate::html::escape_js_single_quoted_attr(&tok.entity_id);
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

/// FNV-1a hash over everything the static vector art layer depends on (`wall_edges`, `props`, theme, ink).
#[must_use]
pub fn battlemap_art_cache_key(ui: &TacticalMapUiState) -> String {
    satya_map_art::battlemap_art_cache_key_for_map(&ui.map, ui.ink_style, ui.texture_mode)
}

/// Static illustrated art layer (inner markup of `#battlemap-art`).
#[must_use]
pub fn format_battlemap_art_layer(ui: &TacticalMapUiState) -> String {
    satya_map_art::format_battlemap_art_layer_for_map(&ui.map, ui.ink_style, ui.texture_mode)
}

/// Dynamic tactical overlay (inner markup of `#battlemap-overlay`): grid, reach strips, hover, LoS, tokens.
#[must_use]
pub fn format_battlemap_overlay_inner_with(
    ui: &TacticalMapUiState,
    portrait_lookup: &dyn Fn(&str) -> Option<String>,
    editor_overlay_hook: &dyn Fn(&mut String, &TacticalMapUiState, f32),
) -> String {
    let t = battlemap_theme_for_preset(ui.map.theme_preset.as_deref());
    let (w, h) = (ui.map.grid_width.max(1), ui.map.grid_height.max(1));
    let c = BATTLEMAP_CELL_PX;
    let cf = c as f32;
    let (vw, vh) = (w * c, h * c);
    let mut out = String::with_capacity(16 * 1024);
    let _ = write!(
        out,
        r##"<rect width="{vw}" height="{vh}" fill="#000" fill-opacity="0"/>"##
    );

    if ui.show_grid_overlay {
        let ink = ui.ink_style.grid_ink_override().unwrap_or(t.grid_ink);
        let _ = write!(
            out,
            r##"<defs><pattern id="bmo-grid" width="{c}" height="{c}" patternUnits="userSpaceOnUse"><path d="M{c} 0H0V{c}" fill="none" stroke="{ink}" stroke-opacity=".24" stroke-width="1.1"/></pattern><pattern id="bmo-grid5" width="{c5}" height="{c5}" patternUnits="userSpaceOnUse"><path d="M{c5} 0H0V{c5}" fill="none" stroke="{ink}" stroke-opacity=".42" stroke-width="1.8"/></pattern></defs><rect width="{vw}" height="{vh}" fill="url(#bmo-grid)" pointer-events="none"/><rect width="{vw}" height="{vh}" fill="url(#bmo-grid5)" pointer-events="none"/><rect width="{vw}" height="{vh}" fill="none" stroke="{ink}" stroke-opacity=".42" stroke-width="2" pointer-events="none"/>"##,
            c5 = c * 5
        );
    }

    // Continuous 0.25m gait reach strips
    if !ui.reachable_strips.is_empty() {
        out.push_str(
            r##"<g pointer-events="none" fill="#10b981" fill-opacity=".17" stroke="#047857" stroke-opacity=".28" stroke-width="1">"##,
        );
        for s in &ui.reachable_strips {
            let x = s.x_min_m * cf;
            let y = (s.y_m - s.step_m * 0.5) * cf;
            let w_px = (s.x_max_m - s.x_min_m).max(0.05) * cf;
            let h_px = s.step_m * cf;
            let _ = write!(
                out,
                r#"<rect x="{x:.1}" y="{y:.1}" width="{w_px:.1}" height="{h_px:.1}" rx="3"/>"#
            );
        }
        out.push_str("</g>");
    }

    if let Some((hx_m, hy_m)) = ui.hovered_point_m {
        if ui.interaction_mode == crate::map_ui::MapInteractionMode::EditTerrain
            && ui.edit_prop_brush == crate::map_ui::TerrainBrush::Erase
        {
            let _ = write!(
                out,
                r##"<circle cx="{:.1}" cy="{:.1}" r="24" fill="#f43f5e" fill-opacity=".2" stroke="#e11d48" stroke-width="3" stroke-dasharray="7 4" pointer-events="none"/>"##,
                hx_m * cf,
                hy_m * cf,
            );
        } else if ui.interaction_mode == crate::map_ui::MapInteractionMode::EditTerrain
            && let Some(kind) = ui.edit_prop_brush.prop_kind()
        {
            let (px_m, py_m) = if ui.snap_to_half_meter {
                ((hx_m * 2.0).round() * 0.5, (hy_m * 2.0).round() * 0.5)
            } else {
                (hx_m, hy_m)
            };
            let p = make_prop_at_cm(
                kind,
                (px_m * 100.0).round() as i32,
                (py_m * 100.0).round() as i32,
                ui.edit_prop_rotation_deg,
                None,
                0,
            );
            let (pcx, pcy) = p.center_m();
            let (psw, psh) = p.local_span_m();
            let (bw, bh) = (psw * cf, psh * cf);
            let _ = write!(
                out,
                r##"<g transform="translate({:.1} {:.1}) rotate({})" pointer-events="none"><rect x="{:.1}" y="{:.1}" width="{bw:.1}" height="{bh:.1}" rx="5" fill="#0ea5e9" fill-opacity=".18" stroke="#0284c7" stroke-width="2.8" stroke-dasharray="7 4"/></g>"##,
                pcx * cf,
                pcy * cf,
                p.rotation_deg,
                -bw * 0.5,
                -bh * 0.5,
            );
        } else {
            if let Some(ins) = ui.hover_inspection.as_ref()
                && ins.category == MapHoverCategory::SolidProp
                && let Some(idx_str) = ins.target_ref.strip_prefix("prop:")
                && let Ok(idx) = idx_str.parse::<usize>()
                && let Some(p) = ui.map.props.get(idx)
            {
                let (pcx, pcy) = p.center_m();
                let (psw, psh) = p.local_span_m();
                let (bw, bh) = (psw * cf, psh * cf);
                let _ = write!(
                    out,
                    r##"<g transform="translate({:.1} {:.1}) rotate({})" pointer-events="none"><rect x="{:.1}" y="{:.1}" width="{bw:.1}" height="{bh:.1}" rx="6" fill="#0ea5e9" fill-opacity=".10" stroke="#0284c7" stroke-width="2.4"/></g>"##,
                    pcx * cf,
                    pcy * cf,
                    p.rotation_deg,
                    -bw * 0.5,
                    -bh * 0.5,
                );
            }
            let _ = write!(
                out,
                r##"<circle cx="{:.1}" cy="{:.1}" r="14" fill="#0ea5e9" fill-opacity=".12" stroke="#0284c7" stroke-width="2.2" pointer-events="none"/>"##,
                hx_m * cf,
                hy_m * cf,
            );
        }
    }

    editor_overlay_hook(&mut out, ui, cf);
    push_token_fov_overlay_svg(&mut out, ui, cf);

    if let Some(los) = ui.last_los.as_ref() {
        let (x1, y1) = (los.attacker_m.0 * cf, los.attacker_m.1 * cf);
        let (x2, y2) = (los.target_m.0 * cf, los.target_m.1 * cf);
        let blind_pen = ui
            .last_ballistic
            .as_ref()
            .is_some_and(|b| b.is_blind_fire && b.can_reach_target);
        let stroke = match los.cover_grade {
            CoverGrade::Clear => "#0891b2",
            CoverGrade::Concealment => "#16a34a",
            CoverGrade::LowCover => "#d97706",
            CoverGrade::HighCover => "#ea580c",
            CoverGrade::Blocked if blind_pen => "#9333ea",
            CoverGrade::Blocked => "#e11d48",
        };
        let ray_tag = ui
            .last_ballistic
            .as_ref()
            .filter(|b| b.effective_delta_ext != los.recommended_delta_ext)
            .map(|b| format!("{} (+{} Δ_ext)", b.verdict.label(), b.effective_delta_ext))
            .unwrap_or_else(|| los.cover_grade.label().to_string());
        let (mx, my) = ((x1 + x2) * 0.5, (y1 + y2) * 0.5);
        let _ = write!(
            out,
            r##"<g pointer-events="none"><line x1="{x1:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" stroke="#fff" stroke-opacity=".7" stroke-width="8" stroke-linecap="round"/><line x1="{x1:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" stroke="{stroke}" stroke-width="4" stroke-dasharray="11 7" stroke-linecap="round"/><circle cx="{x2:.1}" cy="{y2:.1}" r="13" fill="none" stroke="{stroke}" stroke-width="3"/><path d="M{x2:.1} {:.1}v10M{x2:.1} {:.1}v10M{:.1} {y2:.1}h10M{:.1} {y2:.1}h10" stroke="{stroke}" stroke-width="2.4"/>"##,
            y2 - 20.0,
            y2 + 10.0,
            x2 - 20.0,
            x2 + 10.0,
        );
        if los.distance_m >= 2.5 {
            let (dx, dy) = (x2 - x1, y2 - y1);
            let len = (dx * dx + dy * dy).sqrt().max(1.0);
            let (nx, ny) = (-dy / len * 22.0, dx / len * 22.0);
            let (nx, ny) = if ny > 0.0 { (-nx, -ny) } else { (nx, ny) };
            let _ = write!(
                out,
                r##"<text x="{:.0}" y="{:.0}" text-anchor="middle" font-family="ui-sans-serif,system-ui,sans-serif" font-weight="700" font-size="17" fill="{stroke}" stroke="#fff" stroke-width="4.5" paint-order="stroke">{:.1}m · {}</text>"##,
                mx + nx,
                my + ny + 6.0,
                los.distance_m,
                escape_html(&ray_tag),
            );
        }
        out.push_str("</g>");
    }

    for (idx, tok) in ui.map.tokens.iter().enumerate() {
        if ui.map.token_floor(&tok.entity_id) != ui.map.active_floor {
            continue;
        }
        let (preset, col, facing) = resolve_token_visual(&ui.map, tok);
        let vis = ui.map.visual_for(&tok.entity_id);
        let raw_portrait = vis.and_then(|v| v.portrait_url.as_deref());
        let cached_portrait = raw_portrait.and_then(portrait_lookup);
        let portrait_url = cached_portrait.as_deref().or(raw_portrait);
        let stance_pose = vis.map_or("standing", |v| v.stance_pose.as_wire_str());
        let is_sel = ui.selected_entity_id.as_deref() == Some(tok.entity_id.as_str());
        push_token_2d_svg(
            &mut out,
            &TokenRenderInput {
                idx,
                tok,
                pos_m: ui.map.token_pos_m(tok),
                preset: &preset,
                stance_pose,
                color_hex: &col,
                facing_deg: facing,
                portrait_url,
                is_selected: is_sel,
                cell_px: c,
                texture_mode: ui.texture_mode,
            },
        );
    }
    out
}

fn push_token_fov_overlay_svg(out: &mut String, ui: &TacticalMapUiState, cf: f32) {
    let Some(fov) = ui.selected_fov.as_ref() else {
        return;
    };
    let (ox, oy) = (fov.origin_m.0 * cf, fov.origin_m.1 * cf);
    let format_poly_points = |arc: &[(f32, f32)]| -> String {
        let mut pts = String::with_capacity(arc.len() * 14 + 16);
        let _ = write!(pts, "{ox:.1},{oy:.1}");
        for &(ax, ay) in arc {
            let _ = write!(pts, " {:.1},{:.1}", ax * cf, ay * cf);
        }
        pts
    };

    out.push_str(r##"<g class="map-token-fov-overlay" pointer-events="none">"##);
    if fov.peripheral_arc_m.len() >= 2 {
        let pts = format_poly_points(&fov.peripheral_arc_m);
        let _ = write!(
            out,
            r##"<polygon points="{pts}" fill="#38bdf8" fill-opacity=".10" stroke="#0284c7" stroke-opacity=".38" stroke-width="1.5" stroke-dasharray="5 4"/>"##
        );
    }
    if fov.focal_arc_m.len() >= 2 {
        let pts = format_poly_points(&fov.focal_arc_m);
        let _ = write!(
            out,
            r##"<polygon points="{pts}" fill="#22d3ee" fill-opacity=".20" stroke="#06b6d4" stroke-opacity=".70" stroke-width="1.8"/>"##
        );
        let mid = fov.focal_arc_m[fov.focal_arc_m.len() / 2];
        let _ = write!(
            out,
            r##"<line x1="{ox:.1}" y1="{oy:.1}" x2="{:.1}" y2="{:.1}" stroke="#06b6d4" stroke-opacity=".80" stroke-width="1.8" stroke-dasharray="6 4"/>"##,
            mid.0 * cf,
            mid.1 * cf,
        );
    }
    if ui.fov_toggle.hold_active {
        let facing_i = (fov.facing_deg.round() as i32).rem_euclid(360);
        let compass = compass_label_for_deg(facing_i);
        let _ = write!(
            out,
            r##"<text x="{ox:.1}" y="{:.1}" text-anchor="middle" font-family="ui-sans-serif,system-ui,sans-serif" font-weight="700" font-size="14" fill="#0891b2" stroke="#ffffff" stroke-width="4" paint-order="stroke">{facing_i:03}° {compass}</text>"##,
            oy - 32.0,
        );
    }
    out.push_str("</g>");
}

/// Full layered battlemap markup for `#tabletop-map-svg-fallback` (static art and interactive overlay).
#[must_use]
pub fn format_tactical_map_svg_markup_with(
    ui: &TacticalMapUiState,
    portrait_lookup: &dyn Fn(&str) -> Option<String>,
    editor_overlay_hook: &dyn Fn(&mut String, &TacticalMapUiState, f32),
) -> String {
    let (bw_m, bh_m) = ui.map.board_size_m();
    let view_box = ui
        .camera_2d
        .view_box_attr((bw_m, bh_m), ui.map.cell_size_m());
    let key = battlemap_art_cache_key(ui);
    format!(
        r#"<div class="battlemap-stack"><svg id="battlemap-art" class="battlemap-art" data-art-key="{key}" xmlns="http://www.w3.org/2000/svg" viewBox="{view_box}" preserveAspectRatio="xMidYMid meet" aria-hidden="true">{art}</svg><svg id="battlemap-overlay" class="battlemap-overlay" xmlns="http://www.w3.org/2000/svg" viewBox="{view_box}" preserveAspectRatio="xMidYMid meet" role="img" aria-label="Illustrated 2D tactical battlemap ({bw_m:.0}m x {bh_m:.0}m)" onwheel="event.preventDefault();window.satyaBattlemapWheel(event.deltaY,event.clientX,event.clientY)" onmousedown="window.satyaBattlemapMouseDown(event.button,event.clientX,event.clientY)" onmousemove="window.satyaBattlemapMouseMove(event.buttons,event.clientX,event.clientY)" onmouseup="window.satyaBattlemapMouseUp(event.button,event.clientX,event.clientY)" onmouseleave="window.satyaBattlemapMouseLeave()" ondblclick="window.satyaResetMapCamera()" oncontextmenu="event.preventDefault()">{overlay}</svg></div>"#,
        art = format_battlemap_art_layer(ui),
        overlay = format_battlemap_overlay_inner_with(ui, portrait_lookup, editor_overlay_hook),
    )
}

/// Pure host/SSR battlemap overlay markup without browser portrait cache or interactive editor overlay.
#[must_use]
pub fn format_battlemap_overlay_inner(ui: &TacticalMapUiState) -> String {
    format_battlemap_overlay_inner_with(ui, &|_| None, &|_, _, _| {})
}

/// Pure host/SSR layered battlemap markup (`#battlemap-art` + `#battlemap-overlay`).
#[must_use]
pub fn format_tactical_map_svg_markup(ui: &TacticalMapUiState) -> String {
    format_tactical_map_svg_markup_with(ui, &|_| None, &|_, _, _| {})
}

