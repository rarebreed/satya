//! # Shared Procedural Generator Primitives (`map_gen_common`)
//!
//! Crate-internal foundation shared by all indoor, outdoor, residential, civic,
//! zoning, agro-industrial, and *Awakened* procedural sector generators:
//! - [`MapRng`]: canonical SplitMix64 deterministic PRNG (`next`, `range`, `chance`, `f32_range`).
//! - [`LotBox`] & [`RectM`]: cell-integer and metric-float bounding rectangles.
//! - [`CardinalEntry`]: 4-way cardinal facing/side helper (`opposite`, `rot_deg`, `edge_side`).
//! - [`FloorDraft`] & [`PlaceSpec`]: edge-indexed wall/partition/surface/prop drafting canvas.
//! - [`FloorContent`] & [`FloorStack`]: composable `B1`/`1F`/`2F` level stack & wire emission.

use std::f32::consts::TAU;

use satya_schema::{
    EdgeSide, MapFloorLevel, MapPointCm, MapPropPlacement, MapSurfaceFeature, MapWallEdge,
    MaterialClass, PropKind, SurfaceFeatureKind, SurfaceShapeKind, WallEdgeKind,
};

use crate::map_dressing::{PropObstruction, effective_obstruction, make_prop, prop_spec};
use crate::map_gen_residential::GeneratedHome;
pub(crate) use crate::map_surface_queries::RectM;
use crate::map_surface_queries::prune_occluded_surfaces;
pub use crate::tactical_map::FloorContent;
use crate::tactical_map::{MAX_SECTOR_DIM, MIN_SECTOR_DIM, ProceduralSector};
use crate::tactical_map_edges::WallEdgeIndex;
use crate::tactical_map_geom::{
    all_walkable_areas_connected, prop_crosses_wall_edge, prop_intersects_circle,
    props_overlap_continuous,
};

/// Converts `f32` meters to rounded `i32` centimeters.
#[inline]
pub(crate) fn cm(v_m: f32) -> i32 {
    (v_m * 100.0).round() as i32
}

/// Clamps requested sector `(width, height)` to `[MIN_SECTOR_DIM, MAX_SECTOR_DIM]`.
#[inline]
pub(crate) fn clamp_sector_dims(w: i32, h: i32) -> (i32, i32) {
    (
        w.clamp(MIN_SECTOR_DIM, MAX_SECTOR_DIM),
        h.clamp(MIN_SECTOR_DIM, MAX_SECTOR_DIM),
    )
}

/// Default West/East tactical entry spawn pads centered along `h / 2`.
pub(crate) fn default_spawn_pads(w: i32, h: i32) -> Vec<(f32, f32)> {
    let mid_y = (h / 2) as f32;
    let sara_y = (h / 2 - 1).max(1) as f32;
    vec![
        (2.5, sara_y + 0.5),
        (2.5, mid_y + 0.5),
        ((w - 3) as f32 + 0.5, mid_y + 0.5),
        ((w - 3) as f32 + 0.5, ((h / 2 + 1).min(h - 2)) as f32 + 0.5),
    ]
}

/// Safe building column envelope `[x0, x1)` reserving East/West spawn pads on standard boards.
pub(crate) fn safe_x_span(w: i32) -> (i32, i32) {
    let pad = if w >= 16 {
        4
    } else if w >= 12 {
        3
    } else {
        2
    };
    (pad, (w - pad).max(pad + 4).min(w - 1))
}

/// Canonical deterministic SplitMix64 PRNG shared across all procedural map generators.
#[derive(Debug, Clone, Copy)]
pub(crate) struct MapRng(pub(crate) u64);

impl MapRng {
    pub(crate) fn next(&mut self) -> u64 {
        satya_schema::splitmix64_step(&mut self.0)
    }

    pub(crate) fn range(&mut self, lo: i32, hi_excl: i32) -> i32 {
        if hi_excl <= lo {
            lo
        } else {
            lo + (self.next() % (hi_excl - lo) as u64) as i32
        }
    }

    pub(crate) fn chance(&mut self, num: u64, den: u64) -> bool {
        den > 0 && (self.next() % den) < num
    }

    pub(crate) fn f32_range(&mut self, lo: f32, hi: f32) -> f32 {
        let u = (self.next() & 0x00ff_ffff) as f32 / 16_777_215.0;
        lo + (hi - lo) * u
    }
}

/// Integer cell bounding box `[x0, x1) × [y0, y1)` for a composable building lot, room, or bay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LotBox {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl LotBox {
    #[must_use]
    pub const fn new(x0: i32, y0: i32, x1: i32, y1: i32) -> Self {
        Self { x0, y0, x1, y1 }
    }

    #[must_use]
    pub const fn w(self) -> i32 {
        let d = self.x1 - self.x0;
        if d > 0 { d } else { 0 }
    }

    #[must_use]
    pub const fn h(self) -> i32 {
        let d = self.y1 - self.y0;
        if d > 0 { d } else { 0 }
    }

    #[must_use]
    pub const fn area(self) -> i32 {
        self.w() * self.h()
    }

    #[must_use]
    pub(crate) const fn as_room(self) -> Self {
        self
    }

    #[must_use]
    pub(crate) const fn poly_m(self) -> [(f32, f32); 4] {
        [
            (self.x0 as f32, self.y0 as f32),
            (self.x1 as f32, self.y0 as f32),
            (self.x1 as f32, self.y1 as f32),
            (self.x0 as f32, self.y1 as f32),
        ]
    }

    #[must_use]
    pub fn polygon_feature(
        self,
        kind: SurfaceFeatureKind,
        corner_cm: i32,
        seed: u32,
    ) -> MapSurfaceFeature {
        MapSurfaceFeature {
            kind,
            shape: SurfaceShapeKind::Polygon,
            points_cm: vec![
                MapPointCm::new(self.x0 * 100, self.y0 * 100),
                MapPointCm::new(self.x1 * 100, self.y0 * 100),
                MapPointCm::new(self.x1 * 100, self.y1 * 100),
                MapPointCm::new(self.x0 * 100, self.y1 * 100),
            ],
            width_cm: 0,
            border_style_cm: corner_cm,
            variant_seed: seed,
            tint_rgb: None,
        }
    }
}

/// Continuous metric bounding box `[x0, x1] × [y0, y1]` in meters.
/// Canvas helper trait / methods live on [`MapCanvas`]; metric [`RectM`] comes from `map_surface_queries`.
pub(crate) struct MapCanvas {
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) rng: MapRng,
    pub(crate) edges: Vec<MapWallEdge>,
    pub(crate) edge_idx: WallEdgeIndex,
    pub(crate) props: Vec<MapPropPlacement>,
    pub(crate) surfaces: Vec<MapSurfaceFeature>,
    pub(crate) blocked: Vec<bool>,
}

impl MapCanvas {
    pub(crate) fn new(w: i32, h: i32, seed: u64) -> Self {
        Self {
            w,
            h,
            rng: MapRng(seed),
            edges: Vec::new(),
            edge_idx: WallEdgeIndex::from_edges(w, h, &[]),
            props: Vec::new(),
            surfaces: Vec::new(),
            blocked: Vec::new(),
        }
    }

    pub(crate) fn new_with_blocked(w: i32, h: i32, seed: u64) -> Self {
        let mut c = Self::new(w, h, seed);
        c.blocked = vec![false; (w.max(1) * h.max(1)) as usize];
        c
    }

    pub(crate) const fn whole(&self) -> LotBox {
        LotBox::new(0, 0, self.w, self.h)
    }

    pub(crate) const fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.w && y < self.h
    }

    pub(crate) fn put_edge(
        &mut self,
        x: i32,
        y: i32,
        side: EdgeSide,
        kind: WallEdgeKind,
        material: MaterialClass,
    ) {
        upsert_wall_edge(
            &mut self.edges,
            Some(&mut self.edge_idx),
            self.w,
            self.h,
            MapWallEdge {
                x,
                y,
                side,
                kind,
                material,
            },
        );
    }

    pub(crate) fn remove_edge(&mut self, x: i32, y: i32, side: EdgeSide) {
        self.edge_idx.set(x, y, side, None);
        self.edges
            .retain(|o| !(o.x == x && o.y == y && o.side == side));
    }

    pub(crate) fn add_ribbon_spline(
        &mut self,
        kind: SurfaceFeatureKind,
        ctrl_m: &[(f32, f32)],
        width_cm: i32,
        variant_seed: u32,
    ) -> usize {
        let idx = self.surfaces.len();
        self.surfaces
            .push(ribbon_surface_m(kind, ctrl_m, width_cm, variant_seed));
        idx
    }

    pub(crate) fn add_polygon_surface(
        &mut self,
        kind: SurfaceFeatureKind,
        pts_m: &[(f32, f32)],
        corner_radius_cm: i32,
        variant_seed: u32,
    ) -> usize {
        let idx = self.surfaces.len();
        self.surfaces
            .push(poly_surface_m(kind, pts_m, corner_radius_cm, variant_seed));
        idx
    }

    pub(crate) fn add_ribbon(
        &mut self,
        kind: SurfaceFeatureKind,
        ctrl_m: &[(f32, f32)],
        width_cm: i32,
    ) -> usize {
        let s = (self.rng.next() & 0xffff_ffff) as u32;
        self.add_ribbon_spline(kind, ctrl_m, width_cm, s)
    }

    pub(crate) fn add_poly(
        &mut self,
        kind: SurfaceFeatureKind,
        poly_m: &[(f32, f32)],
        corner_radius_cm: i32,
    ) -> usize {
        let s = (self.rng.next() & 0xffff_ffff) as u32;
        self.add_polygon_surface(kind, poly_m, corner_radius_cm, s)
    }

    pub(crate) fn reserve_cell(&mut self, x: i32, y: i32) {
        if self.in_bounds(x, y) && !self.blocked.is_empty() {
            self.blocked[(y * self.w + x) as usize] = true;
        }
    }

    /// Places perimeter windows keeping clear of corners, West/East entry doors, and internal partitions.
    pub(crate) fn add_perimeter_windows(&mut self, spacing: i32) {
        let idx = WallEdgeIndex::from_edges(self.w, self.h, &self.edges);
        let (w, h, mid_y) = (self.w, self.h, self.h / 2);
        let off = self.rng.range(0, spacing.max(2));
        let mut picks = Vec::new();
        let part_v = |x: i32, y: i32| idx.get(x, y, EdgeSide::West).is_some() && x > 0 && x < w;
        let part_h = |x: i32, y: i32| idx.get(x, y, EdgeSide::North).is_some() && y > 0 && y < h;
        for x in 1..(w - 1) {
            if (x + off) % spacing == 0 {
                if !part_v(x, 0) && !part_v(x + 1, 0) {
                    picks.push((x, 0, EdgeSide::North));
                }
                if !part_v(x, h - 1) && !part_v(x + 1, h - 1) {
                    picks.push((x, h, EdgeSide::North));
                }
            }
        }
        for y in 1..(h - 1) {
            if (y + off) % spacing == 0 && (y - mid_y).abs() > 1 {
                if !part_h(0, y) && !part_h(0, y + 1) {
                    picks.push((0, y, EdgeSide::West));
                }
                if !part_h(w - 1, y) && !part_h(w - 1, y + 1) {
                    picks.push((w, y, EdgeSide::West));
                }
            }
        }
        for (x, y, side) in picks {
            self.put_edge(x, y, side, WallEdgeKind::Window, MaterialClass::Glass);
        }
    }

    pub(crate) fn as_floor_draft<'a>(&'a mut self, spawn_pads: &'a [(f32, f32)]) -> FloorDraft<'a> {
        FloorDraft {
            edges: &mut self.edges,
            edge_idx: Some(&mut self.edge_idx),
            props: &mut self.props,
            surfaces: &mut self.surfaces,
            spawn_pads,
            w: self.w,
            h: self.h,
        }
    }

    pub(crate) fn into_floor_content(self) -> FloorContent {
        FloorContent {
            wall_edges: self.edges,
            props: self.props,
            surfaces: self.surfaces,
        }
    }

    pub(crate) fn into_sector(mut self, floor_lot: Option<LotBox>) -> ProceduralSector {
        trim_obstacles_until_connected(
            self.w,
            self.h,
            &self.edges,
            &mut self.props,
            &mut self.surfaces,
            floor_lot,
        );
        ProceduralSector {
            ground: self.into_floor_content(),
            ..ProceduralSector::default()
        }
    }
}

/// Cardinal side of a [`LotBox`] facing a street, breezeway, wall, or approach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardinalEntry {
    North,
    South,
    West,
    East,
}

impl CardinalEntry {
    pub(crate) const ALL: [Self; 4] = [Self::North, Self::East, Self::South, Self::West];

    #[must_use]
    pub const fn opposite(self) -> Self {
        match self {
            Self::North => Self::South,
            Self::South => Self::North,
            Self::West => Self::East,
            Self::East => Self::West,
        }
    }

    /// Rotation in degrees (`0° = North`, `90° = East`, `180° = South`, `270° = West`).
    #[must_use]
    pub const fn rot_deg(self) -> i32 {
        match self {
            Self::North => 0,
            Self::East => 90,
            Self::South => 180,
            Self::West => 270,
        }
    }

    #[must_use]
    pub(crate) const fn rot(self) -> i32 {
        self.rot_deg()
    }

    #[must_use]
    pub const fn is_horizontal(self) -> bool {
        matches!(self, Self::North | Self::South)
    }

    #[must_use]
    pub const fn edge_side(self) -> EdgeSide {
        match self {
            Self::North | Self::South => EdgeSide::North,
            Self::West | Self::East => EdgeSide::West,
        }
    }

    #[must_use]
    pub const fn from_rot_deg(rot: i32) -> Self {
        match rot.rem_euclid(360) {
            90 => Self::East,
            180 => Self::South,
            270 => Self::West,
            _ => Self::North,
        }
    }
}

/// Builds a wire [`MapFloorLevel`] from a [`FloorContent`] payload.
#[must_use]
pub(crate) fn floor_level_from_content(
    floor_index: i32,
    label: &str,
    elevation_cm: i32,
    content: FloorContent,
    ground_floor_override: Option<&str>,
) -> MapFloorLevel {
    MapFloorLevel {
        floor_index,
        label: label.to_string(),
        elevation_cm,
        wall_edges: content.wall_edges,
        props: content.props,
        surfaces: content.surfaces,
        ground_floor_override: ground_floor_override.map(str::to_string),
        ..Default::default()
    }
}

/// Clones `1F` ground geometry into `floor_index = 0`, appends extra floors (`B1` / `2F`), and sorts ascending.
pub(crate) fn attach_floor_levels(
    sector: &mut ProceduralSector,
    ground_label: &str,
    mut extra_floors: Vec<MapFloorLevel>,
) {
    if extra_floors.is_empty() {
        return;
    }
    extra_floors.push(MapFloorLevel {
        floor_index: 0,
        label: ground_label.to_string(),
        elevation_cm: 0,
        wall_edges: sector.wall_edges.clone(),
        props: sector.props.clone(),
        surfaces: sector.surfaces.clone(),
        ..Default::default()
    });
    extra_floors.sort_by_key(|f| f.floor_index);
    sector.floors = extra_floors;
    sector.active_floor = 0;
}

/// Accumulates `B1` cellar and `2F` upper levels across one or more buildings in a sector.
#[derive(Default)]
pub(crate) struct FloorStack {
    pub(crate) b1: FloorContent,
    pub(crate) f2: FloorContent,
}

impl FloorStack {
    pub(crate) fn absorb_ground(
        b: &mut crate::map_outdoor_gen::OutdoorBuilder,
        ground: FloorContent,
    ) {
        for e in ground.wall_edges {
            b.put_edge(e.x, e.y, e.side, e.kind, e.material);
        }
        b.props.extend(ground.props);
        b.surfaces.extend(ground.surfaces);
    }

    pub(crate) fn absorb_home(
        &mut self,
        b: &mut crate::map_outdoor_gen::OutdoorBuilder,
        home: GeneratedHome,
        allow_basement: bool,
    ) {
        Self::absorb_ground(b, home.ground);
        if allow_basement && let Some(b1) = home.basement {
            self.b1.wall_edges.extend(b1.wall_edges);
            self.b1.props.extend(b1.props);
            self.b1.surfaces.extend(b1.surfaces);
        }
        if let Some(f2) = home.upper {
            self.absorb_upper(f2);
        }
    }

    pub(crate) fn absorb_upper(&mut self, f2: FloorContent) {
        self.f2.wall_edges.extend(f2.wall_edges);
        self.f2.props.extend(f2.props);
        self.f2.surfaces.extend(f2.surfaces);
    }

    pub(crate) fn into_floors(mut self, w: i32, h: i32) -> Vec<MapFloorLevel> {
        let mut extra = Vec::new();
        if !self.b1.wall_edges.is_empty() {
            prune_occluded_surfaces(&mut self.b1.surfaces, w, h);
            extra.push(floor_level_from_content(
                -1,
                "B1 · Cellar & Vault",
                -320,
                self.b1,
                None,
            ));
        }
        if !self.f2.wall_edges.is_empty() {
            prune_occluded_surfaces(&mut self.f2.surfaces, w, h);
            extra.push(floor_level_from_content(
                1,
                "2F · Upper Level",
                340,
                self.f2,
                None,
            ));
        }
        extra
    }

    pub(crate) fn into_sector(self, b: crate::map_outdoor_gen::OutdoorBuilder) -> ProceduralSector {
        let (w, h) = (b.w, b.h);
        let mut sec = b.finalize_connected();
        let extra = self.into_floors(w, h);
        attach_floor_levels(&mut sec, "1F · Ground", extra);
        sec
    }
}

/// Inserts or replaces a bounded [`MapWallEdge`] in `edges`, optionally keeping `edge_idx` synced.
pub(crate) fn upsert_wall_edge(
    edges: &mut Vec<MapWallEdge>,
    edge_idx: Option<&mut WallEdgeIndex>,
    w: i32,
    h: i32,
    edge: MapWallEdge,
) {
    if !edge.in_bounds(w, h) {
        return;
    }
    if let Some(idx) = edge_idx {
        idx.set(edge.x, edge.y, edge.side, Some(edge.kind));
    }
    match edges
        .iter_mut()
        .find(|o| o.x == edge.x && o.y == edge.y && o.side == edge.side)
    {
        Some(slot) => *slot = edge,
        None => edges.push(edge),
    }
}

/// Returns `true` if placing `cand` covers either side of any door edge.
pub(crate) fn blocks_any_door(edges: &[MapWallEdge], cand: &MapPropPlacement) -> bool {
    edges.iter().any(|e| {
        e.kind.is_door()
            && match e.side {
                EdgeSide::West => cand.covers(e.x - 1, e.y) || cand.covers(e.x, e.y),
                EdgeSide::North => cand.covers(e.x, e.y - 1) || cand.covers(e.x, e.y),
            }
    })
}

/// Declarative prop placement entry for [`FloorDraft::place_batch`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct PlaceSpec {
    pub(crate) kind: PropKind,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) rot_deg: i32,
    pub(crate) length_cells: Option<i32>,
}

impl PlaceSpec {
    pub(crate) const fn at(kind: PropKind, x: i32, y: i32) -> Self {
        Self {
            kind,
            x,
            y,
            rot_deg: 0,
            length_cells: None,
        }
    }

    pub(crate) const fn rot(kind: PropKind, x: i32, y: i32, rot_deg: i32) -> Self {
        Self {
            kind,
            x,
            y,
            rot_deg,
            length_cells: None,
        }
    }

    pub(crate) const fn len(
        kind: PropKind,
        x: i32,
        y: i32,
        rot_deg: i32,
        length_cells: i32,
    ) -> Self {
        Self {
            kind,
            x,
            y,
            rot_deg,
            length_cells: Some(length_cells),
        }
    }
}

/// Partition style options for [`FloorDraft::h_partition`] and [`FloorDraft::v_partition`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct PartitionStyle {
    pub(crate) wall_mat: MaterialClass,
    pub(crate) door_open: bool,
    pub(crate) door_mat: MaterialClass,
    pub(crate) glass_partition: bool,
}

impl PartitionStyle {
    pub(crate) const fn solid(
        wall_mat: MaterialClass,
        door_open: bool,
        door_mat: MaterialClass,
    ) -> Self {
        Self {
            wall_mat,
            door_open,
            door_mat,
            glass_partition: false,
        }
    }

    pub(crate) const fn glass(door_open: bool, door_mat: MaterialClass) -> Self {
        Self {
            wall_mat: MaterialClass::Glass,
            door_open,
            door_mat,
            glass_partition: true,
        }
    }
}

/// Mutable floor canvas combining wall edges, optional [`WallEdgeIndex`], props, and surfaces.
pub(crate) struct FloorDraft<'a> {
    pub(crate) edges: &'a mut Vec<MapWallEdge>,
    pub(crate) edge_idx: Option<&'a mut WallEdgeIndex>,
    pub(crate) props: &'a mut Vec<MapPropPlacement>,
    pub(crate) surfaces: &'a mut Vec<MapSurfaceFeature>,
    pub(crate) spawn_pads: &'a [(f32, f32)],
    pub(crate) w: i32,
    pub(crate) h: i32,
}

impl<'a> FloorDraft<'a> {
    pub(crate) fn new(
        edges: &'a mut Vec<MapWallEdge>,
        props: &'a mut Vec<MapPropPlacement>,
        surfaces: &'a mut Vec<MapSurfaceFeature>,
        spawn_pads: &'a [(f32, f32)],
        w: i32,
        h: i32,
    ) -> Self {
        Self {
            edges,
            edge_idx: None,
            props,
            surfaces,
            spawn_pads,
            w,
            h,
        }
    }

    pub(crate) fn upsert(
        &mut self,
        x: i32,
        y: i32,
        side: EdgeSide,
        kind: WallEdgeKind,
        material: MaterialClass,
    ) {
        upsert_wall_edge(
            self.edges,
            self.edge_idx.as_deref_mut(),
            self.w,
            self.h,
            MapWallEdge {
                x,
                y,
                side,
                kind,
                material,
            },
        );
    }

    pub(crate) fn enclose_rect(
        &mut self,
        lot: LotBox,
        wall_mat: MaterialClass,
        win_step: i32,
        skip_seam: Option<LotBox>,
    ) {
        for x in lot.x0..lot.x1 {
            let win = win_step > 0 && (x - lot.x0) % win_step == 1 && x + 1 < lot.x1;
            let (k, m) = if win {
                (WallEdgeKind::Window, MaterialClass::Glass)
            } else {
                (WallEdgeKind::Wall, wall_mat)
            };
            if !skip_seam.is_some_and(|s| s.y1 == lot.y0 && x >= s.x0 && x < s.x1) {
                self.upsert(x, lot.y0, EdgeSide::North, k, m);
            }
            if !skip_seam.is_some_and(|s| s.y0 == lot.y1 && x >= s.x0 && x < s.x1) {
                self.upsert(x, lot.y1, EdgeSide::North, k, m);
            }
        }
        for y in lot.y0..lot.y1 {
            let win = win_step > 0 && (y - lot.y0) % win_step == 1 && y + 1 < lot.y1;
            let (k, m) = if win {
                (WallEdgeKind::Window, MaterialClass::Glass)
            } else {
                (WallEdgeKind::Wall, wall_mat)
            };
            if !skip_seam.is_some_and(|s| s.x1 == lot.x0 && y >= s.y0 && y < s.y1) {
                self.upsert(lot.x0, y, EdgeSide::West, k, m);
            }
            if !skip_seam.is_some_and(|s| s.x0 == lot.x1 && y >= s.y0 && y < s.y1) {
                self.upsert(lot.x1, y, EdgeSide::West, k, m);
            }
        }
    }

    pub(crate) fn v_partition(
        &mut self,
        x: i32,
        y0: i32,
        y1: i32,
        doors: &[i32],
        style: PartitionStyle,
    ) {
        let dk = if style.door_open {
            WallEdgeKind::DoorOpen
        } else {
            WallEdgeKind::DoorClosed
        };
        let (wk, wm) = if style.glass_partition {
            (WallEdgeKind::Window, MaterialClass::Glass)
        } else {
            (WallEdgeKind::Wall, style.wall_mat)
        };
        for y in y0..y1 {
            if doors.contains(&y) {
                self.upsert(x, y, EdgeSide::West, dk, style.door_mat);
            } else {
                self.upsert(x, y, EdgeSide::West, wk, wm);
            }
        }
    }

    pub(crate) fn h_partition(
        &mut self,
        y: i32,
        x0: i32,
        x1: i32,
        doors: &[i32],
        style: PartitionStyle,
    ) {
        let dk = if style.door_open {
            WallEdgeKind::DoorOpen
        } else {
            WallEdgeKind::DoorClosed
        };
        let (wk, wm) = if style.glass_partition {
            (WallEdgeKind::Window, MaterialClass::Glass)
        } else {
            (WallEdgeKind::Wall, style.wall_mat)
        };
        for x in x0..x1 {
            if doors.contains(&x) {
                self.upsert(x, y, EdgeSide::North, dk, style.door_mat);
            } else {
                self.upsert(x, y, EdgeSide::North, wk, wm);
            }
        }
    }

    pub(crate) fn push_rect_surface(
        &mut self,
        lot: LotBox,
        kind: SurfaceFeatureKind,
        corner_cm: i32,
        seed: u32,
    ) {
        self.surfaces
            .push(lot.polygon_feature(kind, corner_cm, seed));
    }

    pub(crate) fn try_place_prop(&mut self, cand: MapPropPlacement) -> bool {
        let fp = cand.footprint_m();
        let (sw_cm, sh_cm) = cand.local_span_cm();
        let (hw_cm, hh_cm) =
            crate::map_dressing::rotated_aabb_half_extents_cm(sw_cm, sh_cm, cand.rotation_deg);
        let (hw, hh) = (hw_cm / 100.0, hh_cm / 100.0);
        if fp.cx_m - hw < 0.05
            || fp.cy_m - hh < 0.05
            || fp.cx_m + hw > self.w as f32 - 0.05
            || fp.cy_m + hh > self.h as f32 - 0.05
        {
            return false;
        }
        if prop_crosses_wall_edge(&cand, self.edges) {
            return false;
        }
        if !prop_spec(cand.kind).floor_layer || cand.kind.is_vertical_portal() {
            if blocks_any_door(self.edges, &cand) {
                return false;
            }
            for &(sx, sy) in self.spawn_pads {
                if prop_intersects_circle(&cand, sx, sy, 0.85) {
                    return false;
                }
            }
            for ex in self.props.iter() {
                if (!prop_spec(ex.kind).floor_layer || ex.kind.is_vertical_portal())
                    && props_overlap_continuous(&cand, ex)
                {
                    return false;
                }
            }
        }
        self.props.push(cand);
        true
    }

    pub(crate) fn try_place(&mut self, spec: PlaceSpec, seed: u32) -> bool {
        self.try_place_prop(make_prop(
            spec.kind,
            spec.x,
            spec.y,
            spec.rot_deg,
            spec.length_cells,
            seed,
        ))
    }

    pub(crate) fn try_place_in_bay(&mut self, bay: LotBox, spec: PlaceSpec, seed: u32) -> bool {
        let cand = make_prop(
            spec.kind,
            spec.x,
            spec.y,
            spec.rot_deg,
            spec.length_cells,
            seed,
        );
        if cand.x < bay.x0
            || cand.y < bay.y0
            || cand.x + cand.w_cells > bay.x1
            || cand.y + cand.h_cells > bay.y1
        {
            return false;
        }
        self.try_place_prop(cand)
    }

    pub(crate) fn place_batch(&mut self, seed_base: u32, specs: &[PlaceSpec]) {
        for (i, &spec) in specs.iter().enumerate() {
            let _ = self.try_place(spec, seed_base.wrapping_add(i as u32));
        }
    }

    pub(crate) fn place_bay_batch(&mut self, bay: LotBox, seed_base: u32, specs: &[PlaceSpec]) {
        for (i, &spec) in specs.iter().enumerate() {
            let _ = self.try_place_in_bay(bay, spec, seed_base.wrapping_add(i as u32));
        }
    }

    pub(crate) fn place_first(&mut self, seed_base: u32, specs: &[PlaceSpec]) -> bool {
        for (i, &spec) in specs.iter().enumerate() {
            if self.try_place(spec, seed_base.wrapping_add(i as u32)) {
                return true;
            }
        }
        false
    }

    pub(crate) fn place_bay_first(
        &mut self,
        bay: LotBox,
        seed_base: u32,
        specs: &[PlaceSpec],
    ) -> bool {
        for (i, &spec) in specs.iter().enumerate() {
            if self.try_place_in_bay(bay, spec, seed_base.wrapping_add(i as u32)) {
                return true;
            }
        }
        false
    }
}

/// Inserts floor-layer props ahead of solid props so Z-order sorting remains deterministic.
pub(crate) fn merge_props_layered(
    dst: &mut Vec<MapPropPlacement>,
    incoming: impl IntoIterator<Item = MapPropPlacement>,
) {
    let (floor_props, solid_props): (Vec<_>, Vec<_>) = incoming
        .into_iter()
        .partition(|p| prop_spec(p.kind).floor_layer);
    let insert_at = dst
        .iter()
        .position(|p| !prop_spec(p.kind).floor_layer)
        .unwrap_or(dst.len());
    dst.splice(insert_at..insert_at, floor_props);
    dst.extend(solid_props);
}

/// Prunes occluded surfaces and iteratively removes blocking props until the sector is connected.
pub(crate) fn trim_obstacles_until_connected(
    w: i32,
    h: i32,
    edges: &[MapWallEdge],
    props: &mut Vec<MapPropPlacement>,
    surfaces: &mut Vec<MapSurfaceFeature>,
    floor_lot: Option<LotBox>,
) {
    prune_occluded_surfaces(surfaces, w, h);
    let mut guard = 0;
    while guard < 64 {
        guard += 1;
        let connected = match floor_lot {
            Some(lot) => crate::map_gen_residential::floor_lot_connected(w, h, lot, edges, props),
            None => all_walkable_areas_connected(w, h, edges, props),
        };
        if connected {
            break;
        }
        match props
            .iter()
            .rposition(|p| effective_obstruction(p) == PropObstruction::FullObstacle)
            .or_else(|| {
                floor_lot.and_then(|_| {
                    props
                        .iter()
                        .rposition(|p| effective_obstruction(p) == PropObstruction::HalfCover)
                })
            }) {
            Some(i) => {
                props.remove(i);
            }
            None => break,
        }
    }
}

/// Builds a [`SurfaceShapeKind::Polygon`] feature from metric `(x_m, y_m)` vertices.
#[must_use]
pub(crate) fn poly_surface_m(
    kind: SurfaceFeatureKind,
    pts_m: &[(f32, f32)],
    corner_radius_cm: i32,
    seed: u32,
) -> MapSurfaceFeature {
    MapSurfaceFeature {
        kind,
        shape: SurfaceShapeKind::Polygon,
        points_cm: pts_m
            .iter()
            .map(|&(x, y)| MapPointCm::new(cm(x), cm(y)))
            .collect(),
        width_cm: 0,
        border_style_cm: corner_radius_cm,
        variant_seed: seed,
        tint_rgb: None,
    }
}

/// Builds a [`SurfaceShapeKind::RibbonSpline`] feature from metric `(x_m, y_m)` control points.
#[must_use]
pub(crate) fn ribbon_surface_m(
    kind: SurfaceFeatureKind,
    ctrl_m: &[(f32, f32)],
    width_cm: i32,
    seed: u32,
) -> MapSurfaceFeature {
    MapSurfaceFeature {
        kind,
        shape: SurfaceShapeKind::RibbonSpline,
        points_cm: ctrl_m
            .iter()
            .map(|&(x, y)| MapPointCm::new(cm(x), cm(y)))
            .collect(),
        width_cm,
        border_style_cm: 0,
        variant_seed: seed,
        tint_rgb: None,
    }
}

/// Samples an elliptical `(x_m, y_m)` polygon ring centered at `(cx, cy)`.
#[must_use]
pub(crate) fn ellipse_poly_m(cx: f32, cy: f32, rx: f32, ry: f32, steps: usize) -> Vec<(f32, f32)> {
    (0..steps)
        .map(|i| {
            let a = (i as f32 / steps as f32) * TAU;
            (cx + a.cos() * rx, cy + a.sin() * ry)
        })
        .collect()
}
