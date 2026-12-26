//! # Tactical Map Legacy Migration, Connectivity Verification & Point Hover Inspection
//!
//! Companion module to [`crate::tactical_map_geom`] housing:
//! - [`migrate_legacy_tiles_to_vector`] for upgrading legacy saved maps with populated `tiles`,
//! - [`all_walkable_areas_connected`] for `0.5m` lattice traversability verification,
//! - [`inspect_map_point`] (`MapHoverCategory`, `MapHoverInspection`) powering the UI hover status
//!   bar and inspect tooltip across 2D SVG and 3D WebGPU viewports.

use serde::{Deserialize, Serialize};

use satya_engine_core::action_catalog_stealth::AcousticSurfaceKind;
use satya_engine_survival::environmental_hazards::SurfaceTractionTier;
use satya_schema::{
    CoverGrade, EdgeSide, GmMapUpdateRequest, MapPropPlacement, MapWallEdge, MaterialClass,
    MessageVisibility, PropKind, SurfaceFeatureKind, SurveillanceNodeKind, TacticalTileKind,
    WallEdgeKind,
};

use crate::map_dressing::{effective_obstruction, make_prop, prop_spec};
use crate::tactical_map::{TacticalSceneView, evaluate_los_continuous};
use crate::tactical_map_geom::{
    EDGE_PICK_HALF_THICK_M, TOKEN_PICK_RADIUS_M, TOKEN_RADIUS_M, distance_point_to_segment,
    edge_endpoints_m, prop_contains_point, vehicle_point_is_engine_bay,
};
use crate::tactical_map_spatial::{SpatialObstacleIndex, SpatialWallFilter};

satya_schema::define_wire_enum! {
    /// High-level map object class reported by [`inspect_map_point`].
    #[derive(Default)]
    pub enum MapHoverCategory [count = 5] {
        Token => ("TOKEN", "Token"),
        EdgeBarrier => ("EDGE_BARRIER", "Wall / Door Edge"),
        SolidProp => ("SOLID_PROP", "Solid Object"),
        SurfaceProp => ("SURFACE_PROP", "Surface Layer"),
        #[default]
        Ground => ("GROUND", "Ground / Floor"),
    }
}

/// Unified object & ground inspection snapshot for both 2D SVG and 3D WebGPU viewports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct MapHoverInspection {
    pub category: MapHoverCategory,
    pub title: String,
    pub subtitle: String,
    pub material_label: String,
    pub cover_label: String,
    pub height_cm: i32,
    pub elevation_cm: i32,
    pub rotation_deg: Option<i32>,
    pub world_x_m: f32,
    pub world_y_m: f32,
    /// Stable highlight reference (`entity_id`, `"edge:x:y:side"`, `"prop:idx"`, or `"ground"`).
    pub target_ref: String,
    #[serde(default)]
    pub acoustic_surface: Option<AcousticSurfaceKind>,
    #[serde(default)]
    pub acoustic_stealth_delta_ext: i32,
    #[serde(default)]
    pub traction_tier: Option<SurfaceTractionTier>,
    #[serde(default)]
    pub in_faraday_zone: bool,
    #[serde(default)]
    pub ambient_light_delta_ext: i32,
}

/// Maps a continuous [`SurfaceFeatureKind`] to its Ch. 7 acoustic stealth surface class.
#[must_use]
pub const fn surface_acoustic_kind(kind: SurfaceFeatureKind) -> AcousticSurfaceKind {
    match kind {
        SurfaceFeatureKind::LawnGrassZone
        | SurfaceFeatureKind::CarpetFloor
        | SurfaceFeatureKind::MulchZone
        | SurfaceFeatureKind::GardenBedZone => AcousticSurfaceKind::ThickCarpetOrTurf,
        SurfaceFeatureKind::InteriorFloor
        | SurfaceFeatureKind::WoodDeck
        | SurfaceFeatureKind::FaradayCopperFloor => AcousticSurfaceKind::HardwoodOrCreakyStairs,
        SurfaceFeatureKind::GravelRoad
        | SurfaceFeatureKind::DirtTrail
        | SurfaceFeatureKind::DefensiveTrench
        | SurfaceFeatureKind::DrainageDitch
        | SurfaceFeatureKind::FloodedAsphalt => AcousticSurfaceKind::GravelOrDryLeaves,
        SurfaceFeatureKind::SteelPlateFloor
        | SurfaceFeatureKind::BridgeDeck
        | SurfaceFeatureKind::SubstationGrating => AcousticSurfaceKind::BrokenGlassOrMetalGrate,
        SurfaceFeatureKind::CreekChannel
        | SurfaceFeatureKind::StoneWalk
        | SurfaceFeatureKind::BrickPaverWalk
        | SurfaceFeatureKind::ConcreteWalk
        | SurfaceFeatureKind::AsphaltRoad
        | SurfaceFeatureKind::PoolWater
        | SurfaceFeatureKind::StainedConcreteFloor
        | SurfaceFeatureKind::CeramicTileFloor
        | SurfaceFeatureKind::MarbleFloor
        | SurfaceFeatureKind::ClinicalVinylFloor
        | SurfaceFeatureKind::LinoleumCheckFloor
        | SurfaceFeatureKind::TerrazzoFloor
        | SurfaceFeatureKind::AntiStaticCleanroomFloor => {
            AcousticSurfaceKind::ConcreteAsphaltOrTile
        }
    }
}

/// Maps a continuous [`SurfaceFeatureKind`] and weather flag to its Ch. 21 footing traction tier.
#[must_use]
pub const fn surface_traction_tier(
    kind: SurfaceFeatureKind,
    wet_weather: bool,
) -> SurfaceTractionTier {
    match kind {
        SurfaceFeatureKind::CreekChannel
        | SurfaceFeatureKind::DrainageDitch
        | SurfaceFeatureKind::PoolWater
        | SurfaceFeatureKind::DefensiveTrench
        | SurfaceFeatureKind::GravelRoad
        | SurfaceFeatureKind::MulchZone
        | SurfaceFeatureKind::GardenBedZone
        | SurfaceFeatureKind::FloodedAsphalt => SurfaceTractionTier::MudGravelOilSlick,
        SurfaceFeatureKind::DirtTrail | SurfaceFeatureKind::LawnGrassZone => {
            if wet_weather {
                SurfaceTractionTier::MudGravelOilSlick
            } else {
                SurfaceTractionTier::DrySolid
            }
        }
        SurfaceFeatureKind::AsphaltRoad
        | SurfaceFeatureKind::ConcreteWalk
        | SurfaceFeatureKind::BrickPaverWalk
        | SurfaceFeatureKind::StoneWalk
        | SurfaceFeatureKind::WoodDeck
        | SurfaceFeatureKind::BridgeDeck
        | SurfaceFeatureKind::SubstationGrating => {
            if wet_weather {
                SurfaceTractionTier::WetRainPavement
            } else {
                SurfaceTractionTier::DrySolid
            }
        }
        SurfaceFeatureKind::InteriorFloor
        | SurfaceFeatureKind::StainedConcreteFloor
        | SurfaceFeatureKind::CeramicTileFloor
        | SurfaceFeatureKind::MarbleFloor
        | SurfaceFeatureKind::CarpetFloor
        | SurfaceFeatureKind::ClinicalVinylFloor
        | SurfaceFeatureKind::LinoleumCheckFloor
        | SurfaceFeatureKind::TerrazzoFloor
        | SurfaceFeatureKind::SteelPlateFloor
        | SurfaceFeatureKind::FaradayCopperFloor
        | SurfaceFeatureKind::AntiStaticCleanroomFloor => SurfaceTractionTier::DrySolid,
    }
}

/// Optional floor-prop acoustic override (`Rug`, `ElevatedCatwalk`, `StreetDebris`, `Stairwell`, `DroneDockPad`).
#[must_use]
pub const fn prop_acoustic_override(kind: PropKind) -> Option<AcousticSurfaceKind> {
    match kind {
        PropKind::Rug | PropKind::RunnerRug | PropKind::RoundRug => {
            Some(AcousticSurfaceKind::ThickCarpetOrTurf)
        }
        PropKind::ElevatedCatwalk | PropKind::StreetDebris | PropKind::DroneDockPad => {
            Some(AcousticSurfaceKind::BrokenGlassOrMetalGrate)
        }
        PropKind::Stairwell | PropKind::SwitchbackStairwell | PropKind::FireEscapeStairs => {
            Some(AcousticSurfaceKind::HardwoodOrCreakyStairs)
        }
        _ => None,
    }
}

/// Detection result from a fixed map [`satya_schema::MapSurveillanceNode`] against a continuous point.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurveillanceDetectionHit {
    pub node_id: String,
    pub label: String,
    pub node_kind_code: SurveillanceNodeKind,
    pub distance_m: f32,
    pub has_los: bool,
    pub detected: bool,
}

/// Evaluates all surveillance nodes on `floor_index` against continuous coordinate `(x_m, y_m)`.
///
/// When `blackout_active` is `true`, grid-powered cameras/checkpoints/turrets go offline while
/// battery/air-gapped `AIR_GAPPED_SCADA` enclaves remain active.
#[must_use]
pub fn evaluate_surveillance_detection_at_point(
    map: &GmMapUpdateRequest,
    x_m: f32,
    y_m: f32,
    floor_index: i32,
    blackout_active: bool,
) -> Vec<SurveillanceDetectionHit> {
    if map.surveillance_nodes.is_empty() {
        return Vec::new();
    }
    let Some(scene) = TacticalSceneView::from_map_floor(map, floor_index) else {
        return Vec::new();
    };
    let mut hits = Vec::new();

    for node in &map.surveillance_nodes {
        if node.floor_index != floor_index || !node.powered {
            continue;
        }
        if blackout_active && node.node_kind_code != SurveillanceNodeKind::AirGappedScadaEnclave {
            continue;
        }
        let nx_m = node.x_cm as f32 / 100.0;
        let ny_m = node.y_cm as f32 / 100.0;
        let dx = x_m - nx_m;
        let dy = y_m - ny_m;
        let dist_m = dx.hypot(dy);
        let max_range_m = (node.range_cm.max(0) as f32) / 100.0;
        if dist_m > max_range_m {
            continue;
        }
        let in_fov = if node.fov_deg >= 360 || dist_m <= 0.1 {
            true
        } else {
            let bearing_deg = (dx.atan2(-dy).to_degrees() + 360.0).rem_euclid(360.0);
            let facing = node.facing_deg.rem_euclid(360) as f32;
            let diff = ((bearing_deg - facing + 540.0) % 360.0) - 180.0;
            diff.abs() <= (node.fov_deg.max(0) as f32) * 0.5
        };
        if !in_fov {
            continue;
        }
        let los = evaluate_los_continuous(&scene, (nx_m, ny_m), (x_m, y_m));
        let is_acoustic = node.node_kind_code == SurveillanceNodeKind::PassiveAcousticGunshotArray;
        let detected = is_acoustic || los.has_los;
        if detected {
            hits.push(SurveillanceDetectionHit {
                node_id: node.node_id.clone(),
                label: node.label.clone(),
                node_kind_code: node.node_kind_code,
                distance_m: crate::tactical_map_geom::round_cm_m(dist_m),
                has_los: los.has_los,
                detected,
            });
        }
    }
    hits
}

/// Migrates legacy tile-array maps (`tiles` non-empty) into vector `wall_edges` + `props`, leaving
/// empty tiles so legacy saved campaigns upgrade automatically to the vector pipeline.
pub fn migrate_legacy_tiles_to_vector(
    tiles: &[TacticalTileKind],
    width: i32,
    height: i32,
    edges: &mut Vec<MapWallEdge>,
    props: &mut Vec<MapPropPlacement>,
) {
    if width <= 0 || height <= 0 || tiles.len() < (width * height) as usize {
        return;
    }
    let tile_at = |x: i32, y: i32| -> TacticalTileKind {
        if x < 0 || y < 0 || x >= width || y >= height {
            TacticalTileKind::FullWall
        } else {
            tiles[(y * width + x) as usize]
        }
    };
    let mut push_edge_unique = |e: MapWallEdge| {
        if !edges
            .iter()
            .any(|x| x.x == e.x && x.y == e.y && x.side == e.side)
        {
            edges.push(e);
        }
    };
    for y in 0..height {
        for x in 0..width {
            let t = tile_at(x, y);
            let covered_by_prop = props.iter().any(|p| p.covers(x, y));
            if covered_by_prop {
                continue;
            }
            match t {
                TacticalTileKind::FullWall => {
                    // Add StructuralPillar if isolated 1x1 block, else boundary edges against walkable floor.
                    let adj_floor = [(x, y - 1), (x, y + 1), (x - 1, y), (x + 1, y)]
                        .into_iter()
                        .all(|(nx, ny)| tile_at(nx, ny) != TacticalTileKind::FullWall);
                    if adj_floor {
                        props.push(make_prop(PropKind::StructuralPillar, x, y, 0, None, 0));
                    } else {
                        for (nx, ny, ex, ey, side) in [
                            (x, y - 1, x, y, EdgeSide::North),
                            (x, y + 1, x, y + 1, EdgeSide::North),
                            (x - 1, y, x, y, EdgeSide::West),
                            (x + 1, y, x + 1, y, EdgeSide::West),
                        ] {
                            if nx >= 0
                                && ny >= 0
                                && nx < width
                                && ny < height
                                && tile_at(nx, ny) != TacticalTileKind::FullWall
                            {
                                push_edge_unique(MapWallEdge {
                                    x: ex,
                                    y: ey,
                                    side,
                                    kind: WallEdgeKind::Wall,
                                    material: MaterialClass::Brick,
                                });
                            }
                        }
                    }
                }
                TacticalTileKind::DoorClosed | TacticalTileKind::DoorOpen => {
                    let kind = if t == TacticalTileKind::DoorClosed {
                        WallEdgeKind::DoorClosed
                    } else {
                        WallEdgeKind::DoorOpen
                    };
                    let side = if tile_at(x - 1, y) == TacticalTileKind::FullWall {
                        EdgeSide::North
                    } else {
                        EdgeSide::West
                    };
                    push_edge_unique(MapWallEdge {
                        x,
                        y,
                        side,
                        kind,
                        material: MaterialClass::SolidWood,
                    });
                }
                TacticalTileKind::HalfCover => {
                    props.push(make_prop(PropKind::JerseyBarrier, x, y, 0, Some(1), 0));
                }
                TacticalTileKind::Concealment => {
                    props.push(make_prop(PropKind::Bush, x, y, 0, None, 0));
                }
                TacticalTileKind::HazardZone => {
                    props.push(make_prop(PropKind::HazardSpill, x, y, 0, Some(1), 0));
                }
                TacticalTileKind::ElevatedPlatform => {
                    props.push(make_prop(PropKind::ElevatedCatwalk, x, y, 0, Some(1), 0));
                }
                TacticalTileKind::Floor => {}
            }
        }
    }
}

/// Checks that all traversable `1.0m` cell centers inside `region` (`(x0, y0, x1, y1)`, or
/// the entire `(board_w × board_h)` board when `None`) form one connected component on a `0.5m`
/// lattice, treating closed doors as traversable passages and blocking only `Wall`/`Window` edges
/// and movement-blocking props.
#[must_use]
pub fn walkable_region_connected(
    board_w: i32,
    board_h: i32,
    region: Option<(i32, i32, i32, i32)>,
    edges: &[MapWallEdge],
    props: &[MapPropPlacement],
) -> bool {
    let (rx0, ry0, rx1, ry1) = region.unwrap_or((0, 0, board_w, board_h));
    let rw = rx1 - rx0;
    let rh = ry1 - ry0;
    if rw <= 0 || rh <= 0 || rx0 < 0 || ry0 < 0 {
        return false;
    }
    let bw = board_w.max(rx1) as f32;
    let bh = board_h.max(ry1) as f32;
    let spatial = SpatialObstacleIndex::new(bw, bh, edges, props);
    let cols = (rw * 2) as usize;
    let rows = (rh * 2) as usize;
    let stair = region.and_then(|_| props.iter().find(|p| p.kind.is_vertical_portal()));
    let mut open = vec![false; cols * rows];
    let mut first = None;
    let mut preferred = None;
    for iy in 0..rows {
        for ix in 0..cols {
            let px = rx0 as f32 + (ix as f32 + 0.5) * 0.5;
            let py = ry0 as f32 + (iy as f32 + 0.5) * 0.5;
            if !spatial.any_full_obstacle_prop_intersects_circle(px, py, 0.20) {
                open[iy * cols + ix] = true;
                if first.is_none() {
                    first = Some((ix, iy));
                }
                if let Some(st) = stair
                    && st.covers(px.floor() as i32, py.floor() as i32)
                {
                    preferred = Some((ix, iy));
                }
            }
        }
    }
    if region.is_none() {
        // Prefer starting near the West deployment pad `(2.5m, h/2 + 0.5m)` when unobstructed.
        let pref_ix = ((2.5_f32 / 0.5).floor() as usize).min(cols.saturating_sub(1));
        let pref_iy =
            ((((board_h / 2) as f32 + 0.5) / 0.5).floor() as usize).min(rows.saturating_sub(1));
        if open[pref_iy * cols + pref_ix] {
            preferred = Some((pref_ix, pref_iy));
        }
    }
    let Some(start) = preferred.or(first) else {
        return false;
    };
    let mut visited = vec![false; cols * rows];
    let mut queue = std::collections::VecDeque::new();
    visited[start.1 * cols + start.0] = true;
    queue.push_back(start);
    while let Some((cx, cy)) = queue.pop_front() {
        for (dx, dy) in [(-1isize, 0isize), (1, 0), (0, -1), (0, 1)] {
            let nx = cx as isize + dx;
            let ny = cy as isize + dy;
            if nx < 0 || ny < 0 || nx >= cols as isize || ny >= rows as isize {
                continue;
            }
            let (ux, uy) = (nx as usize, ny as usize);
            let nidx = uy * cols + ux;
            if !open[nidx] || visited[nidx] {
                continue;
            }
            let gcx = (rx0 * 2) as usize + cx;
            let gcy = (ry0 * 2) as usize + cy;
            let gux = (rx0 * 2) as usize + ux;
            let guy = (ry0 * 2) as usize + uy;
            if spatial.half_meter_step_blocked_by_wall_or_window(gcx, gcy, gux, guy) {
                continue;
            }
            visited[nidx] = true;
            queue.push_back((ux, uy));
        }
    }
    for gy in ry0..ry1 {
        for gx in rx0..rx1 {
            let cx = gx as f32 + 0.5;
            let cy = gy as f32 + 0.5;
            if spatial.circle_hits_wall(
                cx,
                cy,
                TOKEN_RADIUS_M,
                SpatialWallFilter::WallsAndWindowsOnly,
            ) || spatial.any_full_obstacle_prop_intersects_circle(cx, cy, TOKEN_RADIUS_M - 1e-4)
            {
                continue;
            }
            let bx = ((gx - rx0) * 2) as usize;
            let by = ((gy - ry0) * 2) as usize;
            let reached = [
                (bx, by),
                ((bx + 1).min(cols - 1), by),
                (bx, (by + 1).min(rows - 1)),
                ((bx + 1).min(cols - 1), (by + 1).min(rows - 1)),
            ]
            .into_iter()
            .any(|(sx, sy)| visited[sy * cols + sx]);
            if !reached {
                return false;
            }
        }
    }
    true
}

/// Checks that all traversable `1.0m` cell centers form one connected region on a `0.5m` lattice
/// (treating closed doors as traversable passages and blocking only `Wall`/`Window` edges and
/// movement-blocking props).
#[must_use]
pub fn all_walkable_areas_connected(
    width: i32,
    height: i32,
    edges: &[MapWallEdge],
    props: &[MapPropPlacement],
) -> bool {
    walkable_region_connected(width, height, None, edges, props)
}

fn cover_label_for_grade(grade: CoverGrade) -> &'static str {
    match grade {
        CoverGrade::Clear => "No Cover",
        CoverGrade::Concealment => "Concealment",
        CoverGrade::LowCover => "Half Cover",
        CoverGrade::HighCover => "High / Corner Cover",
        CoverGrade::Blocked => "Full Cover",
    }
}

fn theme_is_interior(theme_name: &str) -> bool {
    let trimmed = theme_name.trim();
    if let Some(preset) = crate::tactical_map::SectorPreset::from_code_str(trimmed) {
        return preset.is_perimeter_walled_shell();
    }
    if let Some(preset) = crate::tactical_map::SectorPreset::ALL
        .iter()
        .copied()
        .find(|p| p.label().eq_ignore_ascii_case(trimmed))
    {
        return preset.is_perimeter_walled_shell();
    }
    let lower = trimmed.to_ascii_lowercase();
    [
        "apartment",
        "office",
        "subway",
        "warehouse",
        "diner",
        "bar",
        "interior",
        "room",
        "hospital",
        "mall",
        "lab",
        "clinic",
        "airlock",
        "corridor",
        "bay",
        "plant",
        "manufacturing",
        "bunker",
        "safehouse",
        "garage",
        "restaurant",
        "bistro",
        "depot",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
}

/// Inspects any continuous `(x_m, y_m)` cursor position on the battlemap and classifies the topmost
/// object or underlying ground surface in priority order:
/// Tokens -> Wall/Door/Window Edges -> Solid Props (incl. engine block & trunk vs. canopy) ->
/// Surface/Catwalk/Hazard Props -> Base Ground/Floor.
fn attach_environment_context(
    req: &GmMapUpdateRequest,
    x_m: f32,
    y_m: f32,
    prop_kind: Option<PropKind>,
    mut ins: MapHoverInspection,
) -> MapHoverInspection {
    let top_surf = crate::map_surface_geom::topmost_surface_at_m(&req.surfaces, x_m, y_m);
    let floor_prop_acoustic = req
        .props
        .iter()
        .rev()
        .filter(|p| prop_spec(p.kind).floor_layer && prop_contains_point(p, x_m, y_m, false))
        .find_map(|p| prop_acoustic_override(p.kind));
    let acoustic = prop_kind
        .and_then(prop_acoustic_override)
        .or(floor_prop_acoustic)
        .or_else(|| top_surf.map(|s| surface_acoustic_kind(s.kind)))
        .unwrap_or(AcousticSurfaceKind::ConcreteAsphaltOrTile);
    ins.acoustic_surface = Some(acoustic);
    ins.acoustic_stealth_delta_ext = acoustic.infiltrator_stealth_delta_ext();
    ins.traction_tier = Some(
        top_surf
            .map(|s| surface_traction_tier(s.kind, false))
            .unwrap_or(SurfaceTractionTier::DrySolid),
    );
    ins.in_faraday_zone = req
        .faraday_zones
        .iter()
        .any(|z| z.contains_point_m(x_m, y_m, req.active_floor));
    ins.ambient_light_delta_ext = req.ambient_light_delta_ext;
    ins
}

#[must_use]
pub fn inspect_map_point(
    req: &GmMapUpdateRequest,
    theme_name: &str,
    x_m: f32,
    y_m: f32,
) -> Option<MapHoverInspection> {
    inspect_map_point_raw(req, theme_name, x_m, y_m)
        .map(|(ins, prop_kind)| attach_environment_context(req, x_m, y_m, prop_kind, ins))
}

fn hover_item(
    category: MapHoverCategory,
    x_m: f32,
    y_m: f32,
    target_ref: String,
    title: String,
) -> MapHoverInspection {
    MapHoverInspection {
        category,
        title,
        world_x_m: x_m,
        world_y_m: y_m,
        target_ref,
        ..Default::default()
    }
}

fn inspect_map_point_raw(
    req: &GmMapUpdateRequest,
    theme_name: &str,
    x_m: f32,
    y_m: f32,
) -> Option<(MapHoverInspection, Option<PropKind>)> {
    let (bw, bh) = req.board_size_m();
    if x_m < 0.0 || y_m < 0.0 || x_m > bw || y_m > bh {
        return None;
    }
    inspect_token(req, x_m, y_m)
        .or_else(|| inspect_edge(req, x_m, y_m))
        .or_else(|| inspect_solid_prop(req, x_m, y_m))
        .or_else(|| inspect_surface_layer(req, x_m, y_m))
        .or_else(|| Some((inspect_ground(req, theme_name, x_m, y_m), None)))
}

fn inspect_token(
    req: &GmMapUpdateRequest,
    x_m: f32,
    y_m: f32,
) -> Option<(MapHoverInspection, Option<PropKind>)> {
    let tok = req
        .tokens
        .iter()
        .filter(|t| req.token_floor(&t.entity_id) == req.active_floor)
        .filter_map(|t| {
            let (tx, ty) = req.token_pos_m(t);
            let d = (x_m - tx).hypot(y_m - ty);
            (d <= TOKEN_PICK_RADIUS_M).then_some((t, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))?
        .0;
    let vis = req.visual_for(&tok.entity_id);
    let vis_tag = match tok.visibility {
        MessageVisibility::Public => "Public",
        MessageVisibility::GmOnly => "GM Only",
        _ => "Scoped",
    };
    let stance = vis.map_or("ready", |v| v.stance_pose.as_wire_str());
    let mut ins = hover_item(
        MapHoverCategory::Token,
        x_m,
        y_m,
        tok.entity_id.clone(),
        tok.label.clone(),
    );
    ins.subtitle = format!("{vis_tag} · {stance} · ({x_m:.2}m, {y_m:.2}m)");
    ins.material_label = "Actor".to_owned();
    ins.cover_label = "Mobile Miniature".to_owned();
    ins.height_cm = 175;
    ins.elevation_cm = vis.map_or(0, |v| v.elevation_cm);
    ins.rotation_deg = vis.map(|v| v.facing_deg);
    Some((ins, None))
}

fn edge_hover_summary(edge: &MapWallEdge) -> (String, &'static str, i32) {
    let default_h_cm = (edge.kind.nominal_height_m() * 100.0).round() as i32;
    match edge.kind {
        WallEdgeKind::Wall => (
            format!("{} Wall", edge.material.label()),
            "Full Cover / Blocks LoS",
            default_h_cm,
        ),
        WallEdgeKind::DoorClosed => (
            "Closed Door".to_owned(),
            "Full Cover / Blocks LoS (Interactable)",
            default_h_cm,
        ),
        WallEdgeKind::DoorOpen => ("Open Doorway".to_owned(), "Open Passage", default_h_cm),
        WallEdgeKind::Window if edge.material == MaterialClass::SheetSteel => (
            "Iron / Steel Security Grille".to_owned(),
            "Half Cover / Clear Sightline (Security Grille)",
            220,
        ),
        WallEdgeKind::Window => (
            "Glazed Window".to_owned(),
            "Half Cover / Clear Sightline",
            default_h_cm,
        ),
        WallEdgeKind::FenceWood => (
            "Wooden Fence".to_owned(),
            "Half Cover / Blocks Movement",
            default_h_cm,
        ),
        WallEdgeKind::FenceWire => (
            "Wire / Chain-Link Fence".to_owned(),
            "Blocks Movement / Clear Sightline",
            default_h_cm,
        ),
        WallEdgeKind::LowWallStone => (
            "Stone / Masonry Low Wall".to_owned(),
            "Half Cover / Blocks Movement",
            default_h_cm,
        ),
        WallEdgeKind::StallPartition => (
            "Restroom Stall Partition".to_owned(),
            "Full Cover / Blocks LoS",
            default_h_cm,
        ),
    }
}

fn inspect_edge(
    req: &GmMapUpdateRequest,
    x_m: f32,
    y_m: f32,
) -> Option<(MapHoverInspection, Option<PropKind>)> {
    let edge = req
        .wall_edges
        .iter()
        .filter_map(|e| {
            let (a, b) = edge_endpoints_m(e);
            let (d, _) = distance_point_to_segment(x_m, y_m, a, b);
            (d <= EDGE_PICK_HALF_THICK_M).then_some((e, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))?
        .0;
    let (title, cover_label, height_cm) = edge_hover_summary(edge);
    let orient_deg = match edge.side {
        EdgeSide::North => 0,
        EdgeSide::West => 90,
    };
    let mut ins = hover_item(
        MapHoverCategory::EdgeBarrier,
        x_m,
        y_m,
        format!("edge:{}:{}:{:?}", edge.x, edge.y, edge.side),
        title,
    );
    ins.subtitle = "Structural Edge".to_owned();
    ins.material_label = edge.material.label().to_owned();
    ins.cover_label = cover_label.to_owned();
    ins.height_cm = height_cm;
    ins.rotation_deg = Some(orient_deg);
    Some((ins, None))
}

fn inspect_solid_prop(
    req: &GmMapUpdateRequest,
    x_m: f32,
    y_m: f32,
) -> Option<(MapHoverInspection, Option<PropKind>)> {
    for (idx, p) in req.props.iter().enumerate().rev() {
        let spec = prop_spec(p.kind);
        if spec.floor_layer || !prop_contains_point(p, x_m, y_m, true) {
            continue;
        }
        let target_ref = format!("prop:{idx}");
        if !p.decorative && p.kind.is_tree() {
            let in_trunk = prop_contains_point(p, x_m, y_m, false);
            let mut ins = hover_item(
                MapHoverCategory::SolidProp,
                x_m,
                y_m,
                target_ref,
                format!(
                    "{} — {}",
                    p.kind.label(),
                    if in_trunk { "Trunk" } else { "Canopy" }
                ),
            );
            ins.subtitle = format!("{} · {}°", p.kind.label(), p.rotation_deg);
            ins.material_label = if in_trunk {
                MaterialClass::LiveWood.label()
            } else {
                MaterialClass::Foliage.label()
            }
            .to_owned();
            ins.cover_label = if in_trunk {
                "Full Cover (Solid Trunk)"
            } else {
                "Overhead Concealment"
            }
            .to_owned();
            ins.height_cm = spec.height_cm;
            ins.elevation_cm = if in_trunk { 0 } else { 210 };
            ins.rotation_deg = Some(p.rotation_deg);
            return Some((ins, Some(p.kind)));
        }
        if !p.decorative && p.kind.is_road_vehicle() && vehicle_point_is_engine_bay(p, x_m, y_m) {
            let mut ins = hover_item(
                MapHoverCategory::SolidProp,
                x_m,
                y_m,
                target_ref,
                format!("{} — Engine Block", p.kind.label()),
            );
            ins.subtitle = "Front Hood Hard Cover".to_owned();
            ins.material_label = MaterialClass::ArmorSteel.label().to_owned();
            ins.cover_label = "Half Cover (Engine Armor)".to_owned();
            ins.height_cm = spec.height_cm.min(115);
            ins.rotation_deg = Some(p.rotation_deg);
            return Some((ins, Some(p.kind)));
        }
        let eff_obs = effective_obstruction(p);
        let cover = if p.decorative {
            "Visual Only (No Cover)"
        } else if p.kind == PropKind::BarStool {
            "Seat / Low Obstacle"
        } else if eff_obs == crate::map_dressing::PropObstruction::FloorLayer {
            "Accent / Non-Blocking"
        } else {
            cover_label_for_grade(eff_obs.cover_grade())
        };
        let mut ins = hover_item(
            MapHoverCategory::SolidProp,
            x_m,
            y_m,
            target_ref,
            p.kind.label().to_owned(),
        );
        ins.subtitle = if p.decorative {
            format!("Visual Only · {}°", p.rotation_deg)
        } else {
            format!("Solid Prop · {}°", p.rotation_deg)
        };
        ins.material_label = spec.material.label().to_owned();
        ins.cover_label = cover.to_owned();
        ins.height_cm = spec.height_cm;
        ins.rotation_deg = Some(p.rotation_deg);
        return Some((ins, Some(p.kind)));
    }
    None
}

fn inspect_surface_layer(
    req: &GmMapUpdateRequest,
    x_m: f32,
    y_m: f32,
) -> Option<(MapHoverInspection, Option<PropKind>)> {
    let top_surf = crate::map_surface_geom::topmost_surface_at_m(&req.surfaces, x_m, y_m);
    if let Some(surf) = top_surf
        && surf.kind == satya_schema::SurfaceFeatureKind::BridgeDeck
    {
        let mut ins = hover_item(
            MapHoverCategory::SurfaceProp,
            x_m,
            y_m,
            "surface:bridge".to_owned(),
            surf.kind.label().to_owned(),
        );
        ins.subtitle = "Elevated Bridge / Overpass (+15 cm)".to_owned();
        ins.material_label = surf.kind.material().label().to_owned();
        ins.cover_label = "Walkable Surface".to_owned();
        ins.height_cm = 15;
        ins.elevation_cm = 15;
        return Some((ins, None));
    }

    for (idx, p) in req.props.iter().enumerate().rev() {
        let spec = prop_spec(p.kind);
        if !spec.floor_layer || !prop_contains_point(p, x_m, y_m, false) {
            continue;
        }
        let (subtitle, cover_label, elevation_cm) = if p.decorative && !p.kind.is_vertical_portal()
        {
            ("Visual Only Layer".to_owned(), "Visual Only (No Cover)", 0)
        } else if p.kind.is_vertical_portal() {
            (
                match p.kind {
                    PropKind::ElevatorCar => "Passenger Elevator · Connects Adjacent Floors",
                    PropKind::ServiceElevator => {
                        "Hospital Gurney / Freight Elevator · Connects Adjacent Floors"
                    }
                    _ => "Vertical Transit · Connects Adjacent Floors",
                }
                .to_owned(),
                match p.kind {
                    PropKind::Stairwell => "Stairwell Access",
                    PropKind::SwitchbackStairwell => "Switchback Stairwell",
                    _ => "Elevator Access",
                },
                0,
            )
        } else if p.kind == PropKind::ElevatedCatwalk {
            (
                "Elevated Walkway (+15 cm)".to_owned(),
                "Elevated Surface",
                15,
            )
        } else if p.kind == PropKind::Gazebo {
            (
                "Timber Garden Pavilion (Canopy Overhead)".to_owned(),
                "Walkable Deck + Overhead Cover",
                5,
            )
        } else if spec.move_cost_mult > 1.1 {
            (
                format!("Difficult Ground ({:.1}x Move Cost)", spec.move_cost_mult),
                "Hazardous Footing",
                0,
            )
        } else {
            ("Surface Layer".to_owned(), "Walkable Surface", 0)
        };
        let mut ins = hover_item(
            MapHoverCategory::SurfaceProp,
            x_m,
            y_m,
            format!("prop:{idx}"),
            p.kind.label().to_owned(),
        );
        ins.subtitle = subtitle;
        ins.material_label = spec.material.label().to_owned();
        ins.cover_label = cover_label.to_owned();
        ins.height_cm = spec.height_cm;
        ins.elevation_cm = elevation_cm;
        ins.rotation_deg = Some(p.rotation_deg);
        return Some((ins, Some(p.kind)));
    }

    let surf = top_surf?;
    let kind = surf.kind;
    let cost = kind.move_cost_mult();
    let (mut subtitle, cover_label, elevation_cm) = match kind {
        satya_schema::SurfaceFeatureKind::DefensiveTrench => (
            format!("Excavated Trench ({cost:.1}x Move Cost)"),
            "Low Cover (Trench)",
            -40,
        ),
        satya_schema::SurfaceFeatureKind::PoolWater => (
            format!("Swimming Pool ({cost:.1}x Move Cost)"),
            "Wading / Swimming Water",
            -20,
        ),
        satya_schema::SurfaceFeatureKind::CreekChannel
        | satya_schema::SurfaceFeatureKind::DrainageDitch => (
            format!("Difficult Ground ({cost:.1}x Move Cost)"),
            "Hazardous Footing",
            -25,
        ),
        satya_schema::SurfaceFeatureKind::GardenBedZone => (
            format!("Planted Soil ({cost:.2}x Move Cost)"),
            "Soft Ground",
            8,
        ),
        _ => ("Vector Surface Layer".to_owned(), "Walkable Surface", 0),
    };
    if req.world_sectors.len() > 1
        && let Some(sec) = req.sector_at_m(x_m, y_m)
        && let Some(sp) = crate::tactical_map::SectorPreset::from_code_str(&sec.preset)
    {
        subtitle.push_str(&format!(
            " · {} ({}, {})",
            sp.label(),
            sec.sector_x,
            sec.sector_y
        ));
    }
    let mut ins = hover_item(
        MapHoverCategory::SurfaceProp,
        x_m,
        y_m,
        format!("surface:{}", kind.as_str()),
        kind.label().to_owned(),
    );
    ins.subtitle = subtitle;
    ins.material_label = kind.material().label().to_owned();
    ins.cover_label = cover_label.to_owned();
    ins.elevation_cm = elevation_cm;
    Some((ins, None))
}

fn inspect_ground(
    req: &GmMapUpdateRequest,
    theme_name: &str,
    x_m: f32,
    y_m: f32,
) -> MapHoverInspection {
    let sector_ctx = (req.world_sectors.len() > 1)
        .then(|| req.sector_at_m(x_m, y_m))
        .flatten();
    let stitched_preset =
        sector_ctx.and_then(|s| crate::tactical_map::SectorPreset::from_code_str(&s.preset));
    let theme_label = stitched_preset.map(|p| p.label()).unwrap_or_else(|| {
        if theme_name.trim().is_empty() {
            "Tactical Floor"
        } else {
            theme_name.trim()
        }
    });
    let is_interior = stitched_preset
        .or_else(|| {
            req.theme_preset
                .as_deref()
                .and_then(crate::tactical_map::SectorPreset::from_code_str)
        })
        .map(|p| p.is_perimeter_walled_shell())
        .unwrap_or_else(|| theme_is_interior(theme_label));
    let (title, material_label) = if is_interior {
        (
            format!("Interior Floor — {theme_label}"),
            "Finished Flooring",
        )
    } else {
        (
            format!("Open Ground — {theme_label}"),
            "Natural / Paved Ground",
        )
    };
    let mut ins = hover_item(
        MapHoverCategory::Ground,
        x_m,
        y_m,
        "ground".to_owned(),
        title,
    );
    ins.subtitle = if let Some(sec) = sector_ctx {
        format!(
            "Sector ({}, {}) · {} · ({x_m:.2}m, {y_m:.2}m)",
            sec.sector_x, sec.sector_y, theme_label
        )
    } else {
        format!("Clear Terrain · ({x_m:.2}m, {y_m:.2}m)")
    };
    ins.material_label = material_label.to_owned();
    ins.cover_label = "No Cover".to_owned();
    ins
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map_dressing::make_prop_at_cm;
    use crate::tactical_map_geom::{intersect_segment_prop, resolve_token_destination_cm};
    use satya_schema::{TokenPlacement, TokenVisualSpec};

    fn sample_req() -> GmMapUpdateRequest {
        let mut req = GmMapUpdateRequest {
            map_id: "m1".to_owned(),
            title: "Suburban Park".to_owned(),
            image_url: String::new(),
            grid_width: 12,
            grid_height: 10,
            cell_size_cm: 100,
            theme_preset: Some("wooded_park".to_owned()),
            props: vec![
                make_prop_at_cm(PropKind::Car, 500, 450, 30, None, 0),
                make_prop_at_cm(PropKind::LargeTree, 200, 200, 0, None, 0),
                make_prop(PropKind::HazardSpill, 8, 7, 0, Some(2), 0),
                make_prop(PropKind::ElevatedCatwalk, 8, 2, 0, Some(3), 0),
            ],
            wall_edges: vec![MapWallEdge {
                x: 1,
                y: 5,
                side: EdgeSide::West,
                kind: WallEdgeKind::Wall,
                material: MaterialClass::Brick,
            }],
            tokens: vec![TokenPlacement {
                entity_id: "pc1".to_owned(),
                label: "Vance".to_owned(),
                x: 4,
                y: 8,
                visibility: MessageVisibility::Public,
            }],
            token_visuals: vec![TokenVisualSpec {
                entity_id: "pc1".to_owned(),
                model_preset: "valkyrie_rig".to_owned(),
                color_hex: "#38bdf8".to_owned(),
                facing_deg: 90,
                elevation_cm: 0,
                floor_index: 0,
                stance_pose: satya_schema::TokenStanceKind::Standing,
                portrait_url: None,
                pos_x_cm: Some(450),
                pos_y_cm: Some(850),
            }],
            ..GmMapUpdateRequest::default()
        };
        req.set_token_pos_cm("pc1", 450, 850);
        req
    }

    #[test]
    fn car_30_deg_engine_bay_ray_and_hover_classify_armor_steel() {
        let car = make_prop_at_cm(PropKind::Car, 500, 450, 30, None, 0);
        let (dx, dy) = car.footprint_m().local_dir_to_world(0.0, 2.0);
        let hit = intersect_segment_prop(&car, (3.0, 4.5 + dy), (7.0, 4.5 + dy)).unwrap();
        assert!(hit.is_engine_bay);
        assert_eq!(hit.material, MaterialClass::ArmorSteel);

        let mut req = sample_req();
        req.props = vec![car];
        let eng = inspect_map_point(&req, "Suburban Park", 5.0 + dx, 4.5 + dy).unwrap();
        assert!(eng.title.contains("Engine Block"));
        assert_eq!(eng.material_label, MaterialClass::ArmorSteel.label());

        let cab = inspect_map_point(&req, "Suburban Park", 5.0, 4.5).unwrap();
        assert_eq!(cab.material_label, MaterialClass::VehicleBody.label());
    }

    #[test]
    fn hover_inspects_tokens_edges_trees_surfaces_and_ground() {
        let req = sample_req();
        let tok = inspect_map_point(&req, "Suburban Park", 4.6, 8.55).unwrap();
        assert_eq!(tok.category, MapHoverCategory::Token);
        assert_eq!(tok.title, "Vance");

        let edge = inspect_map_point(&req, "Suburban Park", 1.05, 5.5).unwrap();
        assert_eq!(edge.category, MapHoverCategory::EdgeBarrier);
        assert!(
            edge.title.contains("Brick masonry Wall"),
            "title={}",
            edge.title
        );

        let trunk = inspect_map_point(&req, "Suburban Park", 2.0, 2.0).unwrap();
        assert!(trunk.title.contains("Trunk"));
        let canopy = inspect_map_point(&req, "Suburban Park", 2.75, 2.0).unwrap();
        assert!(canopy.title.contains("Canopy"));

        let spill = inspect_map_point(&req, "Suburban Park", 8.8, 7.5).unwrap();
        assert_eq!(spill.category, MapHoverCategory::SurfaceProp);
        assert!(spill.subtitle.contains("2.0x"));

        let catwalk = inspect_map_point(&req, "Suburban Park", 9.5, 2.5).unwrap();
        assert_eq!(catwalk.elevation_cm, 15);

        let ground = inspect_map_point(&req, "Suburban Park", 0.5, 0.5).unwrap();
        assert_eq!(ground.category, MapHoverCategory::Ground);
        assert!(ground.title.contains("Open Ground"));
    }

    #[test]
    fn token_slide_snap_near_wall_and_reject_deep_obstacle() {
        let req = sample_req();
        // Clicking at x=1.20 next to West brick wall at x=1.00 nudges right to >= 1.375m.
        let snapped = resolve_token_destination_cm(&req, "pc1", 120, 550).unwrap();
        assert!(
            snapped.0 >= 137 && snapped.0 <= 145,
            "snapped x={}",
            snapped.0
        );
        // Clicking deep inside the car cabin (500, 450) rejects.
        assert!(resolve_token_destination_cm(&req, "pc1", 500, 450).is_err());
    }

    #[test]
    fn test_decorative_tree_and_vehicle_report_visual_only_no_cover() {
        let mut car = make_prop_at_cm(PropKind::Car, 500, 450, 0, None, 0);
        car.decorative = true;
        let (eng_dx, eng_dy) = car.footprint_m().local_dir_to_world(0.0, 2.0);
        let mut tree = make_prop_at_cm(PropKind::LargeTree, 200, 200, 0, None, 0);
        tree.decorative = true;

        let mut req = sample_req();
        req.props = vec![car, tree];

        let car_cab = inspect_map_point(&req, "Suburban Park", 5.0, 4.5).unwrap();
        assert_eq!(car_cab.cover_label, "Visual Only (No Cover)");
        assert!(car_cab.subtitle.contains("Visual Only"));

        let car_eng = inspect_map_point(&req, "Suburban Park", 5.0 + eng_dx, 4.5 + eng_dy).unwrap();
        assert_eq!(car_eng.cover_label, "Visual Only (No Cover)");
        assert!(car_eng.subtitle.contains("Visual Only"));
        assert!(!car_eng.title.contains("Engine Block"));

        let tree_trunk = inspect_map_point(&req, "Suburban Park", 2.0, 2.0).unwrap();
        assert_eq!(tree_trunk.cover_label, "Visual Only (No Cover)");
        assert!(tree_trunk.subtitle.contains("Visual Only"));

        let tree_canopy = inspect_map_point(&req, "Suburban Park", 2.75, 2.0).unwrap();
        assert_eq!(tree_canopy.cover_label, "Visual Only (No Cover)");
        assert!(tree_canopy.subtitle.contains("Visual Only"));
    }
}
