//! # Public Restroom Suite Generator (`map_restroom_gen`)
//!
//! Splits commercial, hospitality, civic, and industrial restroom bays into separate **Men's**
//! and **Women's** restrooms (plus an optional **Family Room** in larger businesses), complete
//! with [`WallEdgeKind::StallPartition`] privacy dividers, stall doors, [`PropKind::Urinal`]
//! rows, [`PropKind::Toilet`] stalls, [`PropKind::ChangingTable`], and stretched
//! [`PropKind::BathroomSink`] vanities.

use satya_schema::{
    EdgeSide, MapPropPlacement, MapSurfaceFeature, MapWallEdge, MaterialClass, PropKind,
    SurfaceFeatureKind, WallEdgeKind,
};

use crate::map_dressing::make_prop;
use crate::map_gen_common::upsert_wall_edge;
use crate::map_gen_residential::{CardinalEntry, LotBox};

fn put_restroom_edge(
    edges: &mut Vec<MapWallEdge>,
    bay: LotBox,
    x: i32,
    y: i32,
    side: EdgeSide,
    kind: WallEdgeKind,
    material: MaterialClass,
) {
    upsert_wall_edge(
        edges,
        None,
        bay.x1,
        bay.y1,
        MapWallEdge {
            x,
            y,
            side,
            kind,
            material,
        },
    );
}

/// Converts any existing windows/doors along `bay`'s perimeter to solid `Wall` edges (preserving
/// structural masonry on exterior faces) so restroom plumbing walls stay private and solid-backed.
fn solidify_restroom_perimeter(
    bay: LotBox,
    entry_side: CardinalEntry,
    wall_mat: MaterialClass,
    edges: &mut Vec<MapWallEdge>,
) {
    let n_mat = if entry_side == CardinalEntry::North {
        MaterialClass::Drywall
    } else {
        wall_mat
    };
    let s_mat = if entry_side == CardinalEntry::South {
        MaterialClass::Drywall
    } else {
        wall_mat
    };
    for x in bay.x0..bay.x1 {
        put_restroom_edge(
            edges,
            bay,
            x,
            bay.y0,
            EdgeSide::North,
            WallEdgeKind::Wall,
            n_mat,
        );
        put_restroom_edge(
            edges,
            bay,
            x,
            bay.y1,
            EdgeSide::North,
            WallEdgeKind::Wall,
            s_mat,
        );
    }
    let w_mat = if entry_side == CardinalEntry::West {
        MaterialClass::Drywall
    } else {
        wall_mat
    };
    let e_mat = if entry_side == CardinalEntry::East {
        MaterialClass::Drywall
    } else {
        wall_mat
    };
    for y in bay.y0..bay.y1 {
        put_restroom_edge(
            edges,
            bay,
            bay.x0,
            y,
            EdgeSide::West,
            WallEdgeKind::Wall,
            w_mat,
        );
        put_restroom_edge(
            edges,
            bay,
            bay.x1,
            y,
            EdgeSide::West,
            WallEdgeKind::Wall,
            e_mat,
        );
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RestroomKind {
    Women,
    Men,
    Family,
}

#[derive(Debug, Clone, Copy)]
struct RestroomSubBay {
    lot: LotBox,
    kind: RestroomKind,
}

/// Maps `(span_idx, depth_idx)` inside `sub` (where `depth_idx = 0` is on `entry_side` and
/// `depth_idx = depth - 1` is the opposite back wall) to `(cell_x, cell_y)`.
const fn sub_cell(sub: LotBox, entry_side: CardinalEntry, s: i32, d: i32) -> (i32, i32) {
    match entry_side {
        CardinalEntry::West => (sub.x0 + d, sub.y0 + s),
        CardinalEntry::East => (sub.x1 - 1 - d, sub.y0 + s),
        CardinalEntry::North => (sub.x0 + s, sub.y0 + d),
        CardinalEntry::South => (sub.x0 + s, sub.y1 - 1 - d),
    }
}

const fn span_depth(lot: LotBox, entry_side: CardinalEntry) -> (i32, i32) {
    match entry_side {
        CardinalEntry::West | CardinalEntry::East => (lot.h(), lot.w()),
        CardinalEntry::North | CardinalEntry::South => (lot.w(), lot.h()),
    }
}

/// Rotation facing away from the back wall (opposite `entry_side`) into the room.
const fn back_wall_prop_rot(entry_side: CardinalEntry) -> i32 {
    match entry_side {
        CardinalEntry::West => 90,
        CardinalEntry::East => 270,
        CardinalEntry::North => 180,
        CardinalEntry::South => 0,
    }
}

/// Rotation facing away from the `entry_side` wall into the room.
const fn front_wall_prop_rot(entry_side: CardinalEntry) -> i32 {
    match entry_side {
        CardinalEntry::West => 270,
        CardinalEntry::East => 90,
        CardinalEntry::North => 0,
        CardinalEntry::South => 180,
    }
}

fn put_room_edge_door(
    suite_bay: LotBox,
    sub: LotBox,
    entry_side: CardinalEntry,
    (s_idx, d_idx): (i32, i32),
    open: bool,
    mat: MaterialClass,
    edges: &mut Vec<MapWallEdge>,
) {
    let kind = if open {
        WallEdgeKind::DoorOpen
    } else {
        WallEdgeKind::DoorClosed
    };
    let (cx, cy) = sub_cell(sub, entry_side, s_idx, d_idx);
    let (ex, ey, side) = match entry_side {
        CardinalEntry::West => (cx, cy, EdgeSide::West),
        CardinalEntry::East => (cx + 1, cy, EdgeSide::West),
        CardinalEntry::North => (cx, cy, EdgeSide::North),
        CardinalEntry::South => (cx, cy + 1, EdgeSide::North),
    };
    put_restroom_edge(edges, suite_bay, ex, ey, side, kind, mat);
}

/// Emits a `WallEdgeKind::StallPartition` between span slot `s_idx` and `s_idx + 1` at `depth_idx`.
fn put_stall_divider(
    suite_bay: LotBox,
    sub: LotBox,
    entry_side: CardinalEntry,
    s_idx: i32,
    d_idx: i32,
    edges: &mut Vec<MapWallEdge>,
) {
    let (cx, cy) = sub_cell(sub, entry_side, s_idx + 1, d_idx);
    let side = match entry_side {
        CardinalEntry::West | CardinalEntry::East => EdgeSide::North,
        CardinalEntry::North | CardinalEntry::South => EdgeSide::West,
    };
    put_restroom_edge(
        edges,
        suite_bay,
        cx,
        cy,
        side,
        WallEdgeKind::StallPartition,
        MaterialClass::SheetSteel,
    );
}

fn place_vanity_and_bin(
    sub: LotBox,
    entry_side: CardinalEntry,
    span: i32,
    depth: i32,
    props: &mut Vec<MapPropPlacement>,
    vseed: u32,
) {
    if depth >= 2 && span >= 2 {
        let front_rot = front_wall_prop_rot(entry_side);
        let sink_len = (span - 1).clamp(1, 3);
        let (sx, sy) = sub_cell(sub, entry_side, 1, 0);
        props.push(make_prop(
            PropKind::BathroomSink,
            sx,
            sy,
            front_rot,
            (sink_len > 1).then_some(sink_len),
            vseed,
        ));
        if span > 1 + sink_len {
            let (bx, by) = sub_cell(sub, entry_side, span - 1, 0);
            props.push(make_prop(
                PropKind::BathroomTrashCan,
                bx,
                by,
                front_rot,
                None,
                vseed.wrapping_add(1),
            ));
        }
    }
}

fn populate_single_restroom(
    suite_bay: LotBox,
    sub: LotBox,
    kind: RestroomKind,
    entry_side: CardinalEntry,
    seed: u64,
    edges: &mut Vec<MapWallEdge>,
    props: &mut Vec<MapPropPlacement>,
) {
    let (span, depth) = span_depth(sub, entry_side);
    if span <= 0 || depth <= 0 {
        return;
    }
    put_room_edge_door(
        suite_bay,
        sub,
        entry_side,
        (0, 0),
        (seed & 1) == 0,
        MaterialClass::SolidWood,
        edges,
    );

    let back_d = depth - 1;
    let back_rot = back_wall_prop_rot(entry_side);
    let front_rot = front_wall_prop_rot(entry_side);
    let has_aisle = depth >= 3;
    let vseed = (seed & 0xffff_ffff) as u32;

    match kind {
        RestroomKind::Family => {
            let (tx, ty) = sub_cell(sub, entry_side, 0, back_d);
            props.push(make_prop(PropKind::Toilet, tx, ty, back_rot, None, vseed));
            if span >= 2 {
                let (sx, sy) = sub_cell(
                    sub,
                    entry_side,
                    span - 1,
                    if depth >= 2 { 0 } else { back_d },
                );
                props.push(make_prop(
                    PropKind::BathroomSink,
                    sx,
                    sy,
                    if depth >= 2 { front_rot } else { back_rot },
                    None,
                    vseed.wrapping_add(1),
                ));
            }
            if span >= 3 && depth >= 2 {
                let (cx, cy) = sub_cell(sub, entry_side, 1, back_d);
                props.push(make_prop(
                    PropKind::ChangingTable,
                    cx,
                    cy,
                    back_rot,
                    None,
                    vseed.wrapping_add(2),
                ));
            }
            if span >= 2 && depth >= 3 {
                let (bx, by) = sub_cell(sub, entry_side, span - 1, back_d);
                props.push(make_prop(
                    PropKind::BathroomTrashCan,
                    bx,
                    by,
                    back_rot,
                    None,
                    vseed.wrapping_add(3),
                ));
            }
        }
        RestroomKind::Women => {
            let stall_count = span.clamp(1, 5);
            for i in 0..stall_count {
                let (tx, ty) = sub_cell(sub, entry_side, i, back_d);
                props.push(make_prop(
                    PropKind::Toilet,
                    tx,
                    ty,
                    back_rot,
                    None,
                    vseed.wrapping_add(i as u32),
                ));
                if i + 1 < stall_count {
                    put_stall_divider(suite_bay, sub, entry_side, i, back_d, edges);
                }
                if has_aisle {
                    let is_open = seed.wrapping_add(i as u64).is_multiple_of(3);
                    put_room_edge_door(
                        suite_bay,
                        sub,
                        entry_side,
                        (i, back_d),
                        is_open,
                        MaterialClass::SheetSteel,
                        edges,
                    );
                }
            }
            place_vanity_and_bin(sub, entry_side, span, depth, props, vseed.wrapping_add(10));
        }
        RestroomKind::Men => {
            let n_toilets = (span / 2).clamp(1, 2);
            let n_urinals = (span - n_toilets).clamp(0, 4);
            for i in 0..n_toilets {
                let (tx, ty) = sub_cell(sub, entry_side, i, back_d);
                props.push(make_prop(
                    PropKind::Toilet,
                    tx,
                    ty,
                    back_rot,
                    None,
                    vseed.wrapping_add(i as u32),
                ));
                if i + 1 < n_toilets + n_urinals {
                    put_stall_divider(suite_bay, sub, entry_side, i, back_d, edges);
                }
                if has_aisle {
                    let is_open = seed.wrapping_add(i as u64).is_multiple_of(2);
                    put_room_edge_door(
                        suite_bay,
                        sub,
                        entry_side,
                        (i, back_d),
                        is_open,
                        MaterialClass::SheetSteel,
                        edges,
                    );
                }
            }
            for u in 0..n_urinals {
                let s_idx = n_toilets + u;
                let (ux, uy) = sub_cell(sub, entry_side, s_idx, back_d);
                props.push(make_prop(
                    PropKind::Urinal,
                    ux,
                    uy,
                    back_rot,
                    None,
                    vseed.wrapping_add(20 + u as u32),
                ));
                if u + 1 < n_urinals {
                    put_stall_divider(suite_bay, sub, entry_side, s_idx, back_d, edges);
                }
            }
            place_vanity_and_bin(sub, entry_side, span, depth, props, vseed.wrapping_add(30));
        }
    }
}

/// Request parameters for [`build_public_restroom_suite_in_lot`].
#[derive(Debug, Clone, Copy)]
pub struct PublicRestroomRequest {
    pub bay: LotBox,
    pub entry_side: CardinalEntry,
    pub include_family_if_large: bool,
    pub wall_mat: MaterialClass,
    pub seed: u64,
}

/// Builds a complete public restroom suite inside `req.bay` with entry doors facing `req.entry_side`.
pub fn build_public_restroom_suite_in_lot(
    req: &PublicRestroomRequest,
    edges: &mut Vec<MapWallEdge>,
    props: &mut Vec<MapPropPlacement>,
    surfaces: &mut Vec<MapSurfaceFeature>,
) {
    let &PublicRestroomRequest {
        bay,
        entry_side,
        include_family_if_large,
        wall_mat,
        seed,
    } = req;
    if bay.w() < 2 || bay.h() < 2 {
        return;
    }
    solidify_restroom_perimeter(bay, entry_side, wall_mat, edges);
    surfaces.push(bay.polygon_feature(
        SurfaceFeatureKind::CeramicTileFloor,
        0,
        (seed & 0xffff_ffff) as u32,
    ));

    let (span, depth) = span_depth(bay, entry_side);
    let split_sub = |s0: i32, s1: i32| -> LotBox {
        match entry_side {
            CardinalEntry::West | CardinalEntry::East => {
                LotBox::new(bay.x0, bay.y0 + s0, bay.x1, bay.y0 + s1)
            }
            CardinalEntry::North | CardinalEntry::South => {
                LotBox::new(bay.x0 + s0, bay.y0, bay.x0 + s1, bay.y1)
            }
        }
    };
    let add_dividing_wall = |s_cut: i32, edges: &mut Vec<MapWallEdge>| match entry_side {
        CardinalEntry::West | CardinalEntry::East => {
            for x in bay.x0..bay.x1 {
                put_restroom_edge(
                    edges,
                    bay,
                    x,
                    bay.y0 + s_cut,
                    EdgeSide::North,
                    WallEdgeKind::Wall,
                    MaterialClass::Drywall,
                );
            }
        }
        CardinalEntry::North | CardinalEntry::South => {
            for y in bay.y0..bay.y1 {
                put_restroom_edge(
                    edges,
                    bay,
                    bay.x0 + s_cut,
                    y,
                    EdgeSide::West,
                    WallEdgeKind::Wall,
                    MaterialClass::Drywall,
                );
            }
        }
    };

    let subs: Vec<RestroomSubBay> = if span >= 10 && depth >= 3 && include_family_if_large {
        let fam_w = if span >= 12 { 3 } else { 2 };
        let rem = span - fam_w;
        let women_w = rem / 2;
        add_dividing_wall(women_w, edges);
        add_dividing_wall(rem, edges);
        vec![
            RestroomSubBay {
                lot: split_sub(0, women_w),
                kind: RestroomKind::Women,
            },
            RestroomSubBay {
                lot: split_sub(women_w, rem),
                kind: RestroomKind::Men,
            },
            RestroomSubBay {
                lot: split_sub(rem, span),
                kind: RestroomKind::Family,
            },
        ]
    } else if span >= 6 && depth >= 2 {
        let women_w = span / 2;
        add_dividing_wall(women_w, edges);
        vec![
            RestroomSubBay {
                lot: split_sub(0, women_w),
                kind: RestroomKind::Women,
            },
            RestroomSubBay {
                lot: split_sub(women_w, span),
                kind: RestroomKind::Men,
            },
        ]
    } else {
        vec![RestroomSubBay {
            lot: bay,
            kind: RestroomKind::Family,
        }]
    };

    for (idx, sub) in subs.into_iter().enumerate() {
        populate_single_restroom(
            bay,
            sub.lot,
            sub.kind,
            entry_side,
            seed.wrapping_add((idx as u64 + 1).wrapping_mul(0x9E37_79B9)),
            edges,
            props,
        );
    }
}
