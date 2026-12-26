//! # Specialized Civic & Commercial Facility Generators (`map_gen_civic_retail`)
//!
//! Procedural vector generators for three signature civic and retail presets:
//! - [`SectorPreset::Hospital`]: multi-floor (`1F`/`2F`) hospital campus with exterior ambulance bay,
//!   canopy sidewalk, triage waiting room, patient wards (`HospitalBed`, `PrivacyCurtain`), surgical
//!   suite (`SurgicalTable`), diagnostic imaging (`ImagingScanner`), and aligned [`PropKind::Stairwell`].
//! - [`SectorPreset::ShoppingPlaza`]: curving landscaped parking lot, shaded outdoor concrete
//!   promenade with patio seating & [`PropKind::MallKiosk`], and `3–6` varied store units.
//! - [`SectorPreset::ShoppingMall`]: multi-floor (`1F`/`2F`) enclosed galleria with concourse kiosks,
//!   [`PropKind::PlanterTable`] atrium greenery, department anchors, boutiques, food court, and a `2F`
//!   [`SurfaceFeatureKind::BridgeDeck`] skybridge overlook.

use satya_schema::{
    EdgeSide, MapFloorLevel, MapPointCm, MapPropPlacement, MapSurfaceFeature, MapWallEdge,
    MaterialClass, PropKind, StoreArchetype, SurfaceFeatureKind, SurfaceShapeKind, WallEdgeKind,
};

use crate::map_dressing::{
    PropObstruction, effective_obstruction, make_prop, make_prop_at_cm, prop_spec,
};
use crate::map_gen_commercial::generate_store_unit;
use crate::map_gen_common::{
    FloorDraft, PartitionStyle, PlaceSpec, attach_floor_levels, blocks_any_door, clamp_sector_dims,
    cm, safe_x_span, upsert_wall_edge,
};
use crate::map_gen_residential::{
    CardinalEntry, LotBox, floor_lot_connected, trim_floor_props_to_connected,
};
use crate::map_outdoor_gen::{OutdoorBuilder, RectM};
use crate::map_surface_queries::prune_occluded_surfaces;
use crate::tactical_map::{ProceduralSector, SectorPreset};

const HOSPITAL_H_PART: PartitionStyle =
    PartitionStyle::solid(MaterialClass::Drywall, true, MaterialClass::SheetSteel);
const HOSPITAL_V_PART: PartitionStyle =
    PartitionStyle::solid(MaterialClass::Drywall, false, MaterialClass::Drywall);

/// Checks AABB wall-crossing, doorway clearance, + solid prop overlap inside `bay`.
fn place_hospital_checked(d: &mut FloorDraft<'_>, bay: LotBox, cand: MapPropPlacement) -> bool {
    if cand.x < bay.x0
        || cand.y < bay.y0
        || cand.x + cand.w_cells > bay.x1
        || cand.y + cand.h_cells > bay.y1
        || crate::tactical_map_geom::prop_crosses_wall_edge(&cand, d.edges)
    {
        return false;
    }
    let check_door_and_overlap = !prop_spec(cand.kind).floor_layer || cand.kind.is_vertical_portal();
    if check_door_and_overlap && blocks_any_door(d.edges, &cand) {
        return false;
    }
    if check_door_and_overlap
        && d.props.iter().any(|e| {
            (!prop_spec(e.kind).floor_layer || e.kind.is_vertical_portal())
                && crate::tactical_map_geom::props_overlap_continuous(&cand, e)
        })
    {
        return false;
    }
    d.props.push(cand);
    true
}

fn try_hospital_spec(d: &mut FloorDraft<'_>, bay: LotBox, spec: PlaceSpec, seed: u32) -> bool {
    place_hospital_checked(
        d,
        bay,
        make_prop(
            spec.kind,
            spec.x,
            spec.y,
            spec.rot_deg,
            spec.length_cells,
            seed,
        ),
    )
}

fn place_hospital_batch(d: &mut FloorDraft<'_>, bay: LotBox, seed_base: u32, specs: &[PlaceSpec]) {
    for (i, &spec) in specs.iter().enumerate() {
        let _ = try_hospital_spec(d, bay, spec, seed_base.wrapping_add(i as u32));
    }
}

fn place_hospital_first(
    d: &mut FloorDraft<'_>,
    bay: LotBox,
    seed_base: u32,
    specs: &[PlaceSpec],
) -> bool {
    for (i, &spec) in specs.iter().enumerate() {
        if try_hospital_spec(d, bay, spec, seed_base.wrapping_add(i as u32)) {
            return true;
        }
    }
    false
}

/// Splits `[start, end)` into sub-spans of width `>= min_w` (`<= 4` rooms).
fn split_wing_spans(start: i32, end: i32, target_w: i32, min_w: i32) -> Vec<(i32, i32)> {
    let total = end - start;
    if total < min_w * 2 {
        return vec![(start, end)];
    }
    let count = (total / target_w.max(min_w)).clamp(2, 4);
    let mut xs = Vec::with_capacity(count as usize + 1);
    xs.push(start);
    for i in 1..count {
        xs.push(start + (total * i) / count);
    }
    xs.push(end);
    xs.windows(2).map(|w| (w[0], w[1])).collect()
}

/// Carves a `2x2` or `3x2` partitioned en-suite bathroom inside a corner of `room` opposite `door_top`
/// (`true` when the room's corridor doorway is along its South border `room.y1`). Returns the bath
/// rectangle when carved so surrounding flooring avoids covering `CeramicTileFloor`.
fn add_ensuite_bathroom(
    d: &mut FloorDraft<'_>,
    room: LotBox,
    corridor_on_south: bool,
    s: u32,
) -> Option<LotBox> {
    if room.w() < 5 || room.h() < 4 {
        return None;
    }
    let bath_w = if room.w() >= 6 && room.h() >= 5 { 3 } else { 2 };
    let bx0 = room.x1 - bath_w;
    let bx1 = room.x1;
    let (by0, by1, h_wall_y) = if corridor_on_south {
        (room.y0, room.y0 + 2, room.y0 + 2)
    } else {
        (room.y1 - 2, room.y1, room.y1 - 2)
    };
    let bath = LotBox::new(bx0, by0, bx1, by1);
    d.v_partition(bx0, by0, by1, &[], HOSPITAL_V_PART);
    d.h_partition(h_wall_y, bx0, bx1, &[bx0], HOSPITAL_H_PART);
    d.push_rect_surface(
        bath,
        SurfaceFeatureKind::CeramicTileFloor,
        0,
        s.wrapping_add(5),
    );

    let (fixture_y, toilet_rot, bin_y) = if corridor_on_south {
        (by0, 0, by1 - 1)
    } else {
        (by1 - 1, 180, by0)
    };
    let toilet_x = if bath_w >= 3 { bx1 - 2 } else { bx0 };
    place_hospital_batch(
        d,
        bath,
        s + 1,
        &[
            PlaceSpec::rot(PropKind::Toilet, toilet_x, fixture_y, toilet_rot),
            PlaceSpec::rot(PropKind::BathroomSink, bx1 - 1, fixture_y, 90),
            PlaceSpec::at(PropKind::BathroomTrashCan, bx1 - 1, bin_y),
        ],
    );
    if bath_w >= 3 {
        let _ = try_hospital_spec(
            d,
            bath,
            PlaceSpec::at(PropKind::ShowerStall, bx0, fixture_y),
            s + 3,
        );
    }
    Some(bath)
}

#[derive(Clone, Copy)]
struct PatientRoomSpec {
    room: LotBox,
    idx: usize,
    corridor_on_south: bool,
    is_upper: bool,
    s: u32,
}

/// Dresses an individual hospital patient room (`HospitalBed` / `Cot` / `Gurney`, centered or gently
/// angled `±8°..±14°`, `TelemetryMonitor`, visitor seating, counter/sink, biohazard & linen bins).
fn furnish_patient_room(d: &mut FloorDraft<'_>, spec: PatientRoomSpec) {
    let PatientRoomSpec {
        room,
        idx,
        corridor_on_south,
        is_upper,
        s,
    } = spec;
    if room.w() <= 0 || room.h() <= 0 {
        return;
    }
    if let Some(bath) = add_ensuite_bathroom(d, room, corridor_on_south, s + 70) {
        if bath.x0 > room.x0 {
            d.push_rect_surface(
                LotBox::new(room.x0, room.y0, bath.x0, room.y1),
                SurfaceFeatureKind::ClinicalVinylFloor,
                0,
                s.wrapping_add(31),
            );
        }
        let rem = if corridor_on_south {
            LotBox::new(bath.x0, bath.y1, room.x1, room.y1)
        } else {
            LotBox::new(bath.x0, room.y0, room.x1, bath.y0)
        };
        if rem.w() > 0 && rem.h() > 0 {
            d.push_rect_surface(
                rem,
                SurfaceFeatureKind::ClinicalVinylFloor,
                0,
                s.wrapping_add(33),
            );
        }
    } else {
        d.push_rect_surface(
            room,
            SurfaceFeatureKind::ClinicalVinylFloor,
            0,
            s.wrapping_add(31),
        );
    }

    let bed_kind = match (is_upper, idx % 4) {
        (false, 2) => PropKind::Gurney,
        (_, 3) => PropKind::Cot,
        _ => PropKind::HospitalBed,
    };
    let angle_offset = match (idx + usize::from(is_upper)) % 3 {
        1 => 10,
        2 => -11,
        _ => 0,
    };
    let cx_cm = (room.x0 + (room.w() / 2).max(1)) * 100 + 25;
    let cy_cm = if corridor_on_south {
        (room.y0 + ((room.h() * 2) / 3).max(1)) * 100 - 30
    } else {
        (room.y0 + (room.h() / 3).max(1)) * 100 + 30
    };
    let bx_lo = room.x0 * 100 + 110;
    let by_lo = room.y0 * 100 + 85;
    let centered_bed = make_prop_at_cm(
        bed_kind,
        cx_cm.clamp(bx_lo, (room.x1 * 100 - 110).max(bx_lo)),
        cy_cm.clamp(by_lo, (room.y1 * 100 - 85).max(by_lo)),
        angle_offset,
        None,
        s + 10,
    );
    let fallback_y = if corridor_on_south {
        room.y1 - 2
    } else {
        room.y0 + 1
    };
    let bed_placed = if place_hospital_checked(d, room, centered_bed) {
        Some(centered_bed)
    } else {
        let ax = make_prop(bed_kind, room.x0, room.y0, 90 + angle_offset, None, s + 11);
        if place_hospital_checked(d, room, ax) {
            Some(ax)
        } else {
            let b2 = make_prop(bed_kind, room.x0, fallback_y, 0, None, s + 12);
            place_hospital_checked(d, room, b2).then_some(b2)
        }
    };

    if let Some(bed) = bed_placed {
        let _ = try_hospital_spec(
            d,
            room,
            PlaceSpec::at(
                PropKind::TelemetryMonitor,
                (bed.x - 1).clamp(room.x0, room.x1 - 1),
                bed.y.clamp(room.y0, room.y1 - 1),
            ),
            s + 15,
        );
        if room.w() >= 5 {
            let curt_y = if corridor_on_south {
                room.y1 - 2
            } else {
                room.y0
            };
            let curt_alt_y = if corridor_on_south {
                room.y0 + 1
            } else {
                room.y1 - 3
            };
            place_hospital_first(
                d,
                room,
                s + 16,
                &[
                    PlaceSpec::len(
                        PropKind::PrivacyCurtain,
                        (bed.x + bed.w_cells).min(room.x1 - 1),
                        curt_y.clamp(room.y0, (room.y1 - 2).max(room.y0)),
                        90,
                        2,
                    ),
                    PlaceSpec::len(
                        PropKind::PrivacyCurtain,
                        (room.x0 + 1).min(room.x1 - 2),
                        curt_alt_y.clamp(room.y0, room.y1 - 1),
                        0,
                        2,
                    ),
                ],
            );
        }
    }

    let counter_y = if corridor_on_south {
        room.y1 - 1
    } else {
        room.y0
    };
    let seat_y = if corridor_on_south {
        room.y0 + 2
    } else {
        room.y1 - 2
    };
    let seat_kind = if room.w() >= 6 && idx.is_multiple_of(2) {
        PropKind::Loveseat
    } else {
        PropKind::ReclinerChair
    };
    place_hospital_first(
        d,
        room,
        s + 20,
        &[
            PlaceSpec::len(PropKind::MedicalCounter, room.x0, room.y0, 0, 2),
            PlaceSpec::at(PropKind::MedicalCounter, room.x0, counter_y),
        ],
    );
    place_hospital_batch(
        d,
        room,
        s + 22,
        &[
            PlaceSpec::rot(seat_kind, room.x0, seat_y.clamp(room.y0, room.y1 - 1), 90),
            PlaceSpec::at(PropKind::BiohazardBin, room.x1 - 1, counter_y),
            PlaceSpec::at(
                PropKind::IndoorTrashCan,
                (room.x0 + 1).min(room.x1 - 1),
                room.y0,
            ),
        ],
    );
    place_hospital_first(
        d,
        room,
        s + 25,
        &[
            PlaceSpec::at(PropKind::LinenCart, room.x0, (room.y0 + 1).min(room.y1 - 1)),
            PlaceSpec::at(PropKind::LinenCart, (room.x1 - 2).max(room.x0), counter_y),
            PlaceSpec::rot(PropKind::LinenCart, room.x0, room.y0, 90),
        ],
    );
}

fn hospital_corridor_bounds(lot: LotBox) -> (i32, i32, i32, i32, i32, i32) {
    let bw = lot.w();
    let bh = lot.h();
    let v_pad = if bh >= 8 {
        3
    } else {
        2.min((bh - 1).max(0) / 2)
    };
    let corr_h = if bh >= 13 {
        3
    } else {
        2.min((bh - 2 * v_pad).max(1))
    };
    let mid_lo = lot.y0 + v_pad;
    let mid_hi = (lot.y1 - v_pad - 1).max(mid_lo);
    let mid_y = (lot.y0 + bh / 2).clamp(mid_lo, mid_hi);
    let cy0_lo = lot.y0 + v_pad;
    let cy0_hi = (lot.y1 - v_pad - corr_h).max(cy0_lo);
    let corr_y0 = (mid_y - corr_h / 2).clamp(cy0_lo, cy0_hi);
    let corr_y1 = (corr_y0 + corr_h)
        .min(lot.y1 - v_pad)
        .max(corr_y0 + 1)
        .min(lot.y1);
    let wing_pad = if bw >= 12 { 4 } else { (bw / 3).max(1) };
    let tx_span = if bw >= 12 {
        4
    } else {
        (bw - 2 * wing_pad).max(1)
    };
    let tx0_lo = lot.x0 + wing_pad;
    let tx0_hi = (lot.x1 - wing_pad - tx_span).max(tx0_lo);
    let tx0 = (lot.x0 + bw / 2 - tx_span / 2).clamp(tx0_lo, tx0_hi);
    let tx1 = (tx0 + tx_span)
        .min(lot.x1 - wing_pad)
        .max(tx0 + 1)
        .min(lot.x1);
    (corr_y0, corr_y1, tx0, tx1, bw, bh)
}

fn hospital_core_x_span(lot: LotBox, tx0: i32) -> (i32, i32) {
    let bw = lot.w();
    let pad = if bw >= 10 { 3 } else { (bw / 3).max(1) };
    let nx_a_lo = lot.x0 + pad;
    let nx_a_hi = tx0.max(nx_a_lo).min((lot.x1 - pad - 1).max(nx_a_lo));
    let nx_a = (lot.x0 + bw / 3).clamp(nx_a_lo, nx_a_hi);
    let min_core = if bw >= 10 { 4 } else { 2 };
    let nx_b = (nx_a + (bw / 3).max(min_core))
        .min(lot.x1 - pad)
        .max(nx_a + 1)
        .min(lot.x1);
    (nx_a, nx_b)
}

fn bay_touches_exterior_door(bay: LotBox, lot: LotBox, edges: &[MapWallEdge]) -> bool {
    edges.iter().any(|e| {
        e.kind.is_door()
            && ((e.side == EdgeSide::North
                && ((bay.y0 == lot.y0 && e.y == lot.y0) || (bay.y1 == lot.y1 && e.y == lot.y1))
                && e.x >= bay.x0
                && e.x < bay.x1)
                || (e.side == EdgeSide::West
                    && ((bay.x0 == lot.x0 && e.x == lot.x0)
                        || (bay.x1 == lot.x1 && e.x == lot.x1))
                    && e.y >= bay.y0
                    && e.y < bay.y1))
    })
}

struct HospitalFloorSpec {
    lot: LotBox,
    stair_xy: (i32, i32),
    elev_pass_xy: (i32, i32),
    elev_serv_xy: (i32, i32),
    is_upper: bool,
    seed: u64,
}

fn fill_hospital_floor(d: &mut FloorDraft<'_>, spec: &HospitalFloorSpec) {
    let &HospitalFloorSpec {
        lot,
        stair_xy,
        elev_pass_xy,
        elev_serv_xy,
        is_upper,
        seed,
    } = spec;
    let (corr_y0, corr_y1, tx0, tx1, _bw, _bh) = hospital_corridor_bounds(lot);
    let s = seed as u32;
    let (nx_a, nx_b) = hospital_core_x_span(lot, tx0);

    d.push_rect_surface(
        LotBox::new(lot.x0, corr_y0, lot.x1, corr_y1),
        SurfaceFeatureKind::TerrazzoFloor,
        0,
        s.wrapping_add(101),
    );

    let nw_room = LotBox::new(lot.x0, lot.y0, nx_a, corr_y0);
    let core_bay = LotBox::new(nx_a, lot.y0, nx_b, corr_y0);
    let ne_spans = split_wing_spans(nx_b, lot.x1, 5, 4);
    let mut north_doors = vec![lot.x0 + 1, nx_a + (core_bay.w() / 2).max(1)];
    north_doors.extend(ne_spans.iter().map(|&(sx0, sx1)| (sx0 + 1).min(sx1 - 1)));
    d.h_partition(corr_y0, lot.x0, lot.x1, &north_doors, HOSPITAL_H_PART);
    d.v_partition(nx_a, lot.y0, corr_y0, &[], HOSPITAL_V_PART);
    d.v_partition(nx_b, lot.y0, corr_y0, &[corr_y0 - 1], HOSPITAL_V_PART);
    for &(sx0, _) in ne_spans.iter().skip(1) {
        d.v_partition(sx0, lot.y0, corr_y0, &[], HOSPITAL_V_PART);
    }

    let sw_spans = split_wing_spans(lot.x0, tx0, 5, 4);
    let se_spans = split_wing_spans(tx1, lot.x1, 5, 4);
    let sw_doors: Vec<i32> = sw_spans
        .iter()
        .map(|&(sx0, sx1)| (sx0 + 1).min(sx1 - 1))
        .collect();
    let se_doors: Vec<i32> = se_spans
        .iter()
        .map(|&(sx0, sx1)| (sx0 + 1).min(sx1 - 1))
        .collect();
    d.h_partition(corr_y1, lot.x0, tx0, &sw_doors, HOSPITAL_H_PART);
    d.h_partition(corr_y1, tx1, lot.x1, &se_doors, HOSPITAL_H_PART);
    d.v_partition(tx0, corr_y1, lot.y1, &[corr_y1], HOSPITAL_V_PART);
    d.v_partition(tx1, corr_y1, lot.y1, &[corr_y1], HOSPITAL_V_PART);
    for &(sx0, _) in sw_spans.iter().skip(1).chain(se_spans.iter().skip(1)) {
        d.v_partition(sx0, corr_y1, lot.y1, &[], HOSPITAL_V_PART);
    }

    d.props.push(make_prop(
        PropKind::Stairwell,
        stair_xy.0,
        stair_xy.1,
        0,
        None,
        s,
    ));
    for cand in [
        make_prop(
            PropKind::ElevatorCar,
            elev_pass_xy.0,
            elev_pass_xy.1,
            0,
            None,
            s + 1,
        ),
        make_prop(PropKind::ElevatorCar, nx_a, corr_y0, 0, None, s + 1),
        make_prop(
            PropKind::ElevatorCar,
            (nx_b - 2).max(nx_a),
            corr_y0,
            0,
            None,
            s + 1,
        ),
    ] {
        if !crate::tactical_map_geom::prop_crosses_wall_edge(&cand, d.edges) {
            d.props.push(cand);
            break;
        }
    }
    d.props.push(make_prop(
        PropKind::ServiceElevator,
        elev_serv_xy.0,
        elev_serv_xy.1,
        0,
        None,
        s + 2,
    ));

    let nw_specs = if is_upper {
        [
            PlaceSpec::at(PropKind::HospitalBed, nw_room.x0, nw_room.y0),
            PlaceSpec::at(
                PropKind::TelemetryMonitor,
                (nw_room.x0 + 2).min(nw_room.x1 - 1),
                nw_room.y0,
            ),
            PlaceSpec::rot(PropKind::ReclinerChair, nw_room.x1 - 1, nw_room.y0, 90),
            PlaceSpec::at(PropKind::BiohazardBin, nw_room.x0, nw_room.y1 - 1),
        ]
    } else {
        [
            PlaceSpec::len(
                PropKind::CheckoutCounter,
                nw_room.x0 + 1,
                nw_room.y0 + 1,
                0,
                2,
            ),
            PlaceSpec::at(PropKind::Sofa, nw_room.x0, nw_room.y0),
            PlaceSpec::rot(PropKind::ReclinerChair, nw_room.x1 - 1, nw_room.y0, 180),
            PlaceSpec::at(PropKind::WaterCooler, nw_room.x0, nw_room.y1 - 1),
        ]
    };
    place_hospital_batch(d, nw_room, s + 3, &nw_specs);

    for (idx, &(sx0, sx1)) in ne_spans.iter().enumerate() {
        furnish_patient_room(
            d,
            PatientRoomSpec {
                room: LotBox::new(sx0, lot.y0, sx1, corr_y0),
                idx,
                corridor_on_south: true,
                is_upper,
                s: s + 100 + idx as u32 * 90,
            },
        );
    }

    for (idx, &(sx0, sx1)) in sw_spans.iter().enumerate() {
        let bay = LotBox::new(sx0, corr_y1, sx1, lot.y1);
        if idx == 0 {
            let sx = bay.x0 + (bay.w() / 2 - 1).max(0);
            let sy = bay.y0 + (bay.h() / 2 - 1).max(0);
            place_hospital_batch(
                d,
                bay,
                s + 40,
                &[
                    PlaceSpec::at(PropKind::SurgicalTable, sx, sy),
                    PlaceSpec::at(PropKind::TelemetryMonitor, (sx + 2).min(bay.x1 - 1), sy),
                    PlaceSpec::len(
                        PropKind::MedicalCounter,
                        bay.x0,
                        bay.y1 - 1,
                        0,
                        bay.w().min(2),
                    ),
                    PlaceSpec::at(PropKind::BiohazardBin, bay.x1 - 1, bay.y1 - 1),
                ],
            );
            place_hospital_first(
                d,
                bay,
                s + 44,
                &[
                    PlaceSpec::len(
                        PropKind::PrivacyCurtain,
                        (sx + 2).min(bay.x1 - 1),
                        sy,
                        90,
                        2,
                    ),
                    PlaceSpec::len(PropKind::PrivacyCurtain, bay.x0, bay.y0 + 1, 90, 2),
                ],
            );
        } else {
            furnish_patient_room(
                d,
                PatientRoomSpec {
                    room: bay,
                    idx: idx + 2,
                    corridor_on_south: false,
                    is_upper,
                    s: s + 300 + idx as u32 * 90,
                },
            );
        }
    }

    for (idx, &(sx0, sx1)) in se_spans.iter().enumerate() {
        let bay = LotBox::new(sx0, corr_y1, sx1, lot.y1);
        if idx == 0 {
            let ix = bay.x0 + (bay.w() / 2 - 1).max(0);
            let iy = bay.y0 + (bay.h() / 2 - 1).max(0);
            let _ = try_hospital_spec(
                d,
                bay,
                PlaceSpec::at(PropKind::ImagingScanner, ix, iy),
                s + 50,
            );
            if try_hospital_spec(
                d,
                bay,
                PlaceSpec::at(PropKind::Desk, bay.x1 - 2, bay.y0),
                s + 51,
            ) {
                let _ = try_hospital_spec(
                    d,
                    bay,
                    PlaceSpec::rot(PropKind::DeskClutter, bay.x1 - 2, bay.y0, 12),
                    s + 52,
                );
            }
            place_hospital_batch(
                d,
                bay,
                s + 53,
                &[
                    PlaceSpec::len(PropKind::MedicalCounter, bay.x0, bay.y1 - 1, 0, 2),
                    PlaceSpec::at(PropKind::BiohazardBin, bay.x1 - 1, bay.y1 - 1),
                ],
            );
        } else if idx + 1 == se_spans.len()
            && !bay_touches_exterior_door(bay, lot, d.edges)
            && ((bay.w() >= 4 && bay.h() >= 3) || (bay.w() >= 3 && bay.h() >= 4))
        {
            crate::map_restroom_gen::build_public_restroom_suite_in_lot(
                &crate::map_restroom_gen::PublicRestroomRequest {
                    bay,
                    entry_side: CardinalEntry::North,
                    include_family_if_large: lot.w() >= 28 && !is_upper,
                    wall_mat: MaterialClass::ReinforcedConcrete,
                    seed: seed.wrapping_add(820 + idx as u64),
                },
                d.edges,
                d.props,
                d.surfaces,
            );
        } else {
            furnish_patient_room(
                d,
                PatientRoomSpec {
                    room: bay,
                    idx: idx + 4,
                    corridor_on_south: false,
                    is_upper,
                    s: s + 500 + idx as u32 * 90,
                },
            );
        }
    }

    let corr_bay = LotBox::new(lot.x0, corr_y0, lot.x1, corr_y1);
    let mut nx = lot.x0 + 2;
    let mut n_idx = 0u32;
    while nx + 3 <= lot.x1 - 2 {
        if !(nx < elev_serv_xy.0 + 3 && nx + 3 > elev_serv_xy.0)
            && try_hospital_spec(
                d,
                corr_bay,
                PlaceSpec::at(PropKind::NurseStation, nx, corr_y0),
                s + 700 + n_idx,
            )
        {
            let _ = try_hospital_spec(
                d,
                corr_bay,
                PlaceSpec::at(PropKind::TelemetryMonitor, nx, corr_y0),
                s + 710 + n_idx,
            );
            let _ = try_hospital_spec(
                d,
                corr_bay,
                PlaceSpec::at(PropKind::BiohazardBin, (nx + 3).min(lot.x1 - 1), corr_y0),
                s + 720 + n_idx,
            );
            let _ = try_hospital_spec(
                d,
                corr_bay,
                PlaceSpec::at(PropKind::LinenCart, (nx - 2).max(lot.x0), corr_y0),
                s + 730 + n_idx,
            );
        }
        nx += 9;
        n_idx += 1;
    }
    let _ = try_hospital_spec(
        d,
        lot,
        PlaceSpec::at(PropKind::WaterCooler, tx0, corr_y1),
        s + 750,
    );
    place_hospital_batch(
        d,
        corr_bay,
        s + 752,
        &[
            PlaceSpec::rot(
                PropKind::VendingMachine,
                (tx1 - 1).max(lot.x0),
                corr_y0,
                180,
            ),
            PlaceSpec::rot(
                PropKind::SnackVendingMachine,
                (tx1 - 2).max(lot.x0),
                corr_y0,
                180,
            ),
        ],
    );
    let _ = try_hospital_spec(
        d,
        lot,
        PlaceSpec::at(PropKind::FireExtinguisher, lot.x0, corr_y0),
        s + 751,
    );
}

fn generate_hospital(w: i32, h: i32, seed: i64) -> ProceduralSector {
    let mut b = OutdoorBuilder::new(w, h, seed);
    let (bx0, bx1) = safe_x_span(w);
    let by0 = 1;
    let by1 = (h - 4).max(by0 + 7);
    let lot = LotBox::new(bx0, by0, bx1, by1);
    let (corr_y0, _corr_y1, tx0, tx1, _bw, _bh) = hospital_corridor_bounds(lot);

    let road_y = h as f32 - 1.35;
    let ctrl_road = [
        (-0.5, road_y - 0.15),
        (w as f32 * 0.25, road_y + b.rng.f32_range(-0.25, 0.25)),
        (w as f32 * 0.50, road_y - 0.20),
        (w as f32 * 0.75, road_y + b.rng.f32_range(-0.25, 0.25)),
        (w as f32 + 0.5, road_y - 0.10),
    ];
    let road_idx = b.add_ribbon(SurfaceFeatureKind::AsphaltRoad, &ctrl_road, 210);
    let walk_y = by1 as f32 + 0.65;
    b.add_ribbon(
        SurfaceFeatureKind::ConcreteWalk,
        &[
            (bx0 as f32 + 1.0, walk_y),
            (w as f32 * 0.5, walk_y + 0.08),
            (bx1 as f32 - 1.0, walk_y),
        ],
        115,
    );

    let floor_seed = (b.rng.next() & 0xffff_ffff) as u32;
    let (nx_a, _nx_b) = hospital_core_x_span(lot, tx0);
    let stair_xy = (nx_a, by0);
    let elev_pass_xy = ((nx_a + 2).min((bx1 - 3).max(nx_a)), by0);
    let elev_serv_xy = (tx0, corr_y0);
    let er_x = (tx0 + (tx1 - tx0) / 2 - 1).clamp(bx0 + 1, (bx1 - 2).max(bx0 + 1));

    let mut f1_props = Vec::new();
    {
        let mut d = FloorDraft::new(
            &mut b.canvas.edges,
            &mut f1_props,
            &mut b.canvas.surfaces,
            &[],
            w,
            h,
        );
        d.push_rect_surface(lot, SurfaceFeatureKind::InteriorFloor, 0, floor_seed);
        d.enclose_rect(lot, MaterialClass::ReinforcedConcrete, 3, None);
        for (px, py, side, kind, mat) in [
            (
                er_x,
                by1,
                EdgeSide::North,
                WallEdgeKind::DoorOpen,
                MaterialClass::Glass,
            ),
            (
                er_x + 1,
                by1,
                EdgeSide::North,
                WallEdgeKind::DoorOpen,
                MaterialClass::Glass,
            ),
            (
                bx0,
                corr_y0,
                EdgeSide::West,
                WallEdgeKind::DoorOpen,
                MaterialClass::Glass,
            ),
            (
                bx0,
                corr_y0 + 1,
                EdgeSide::West,
                WallEdgeKind::DoorOpen,
                MaterialClass::Glass,
            ),
            (
                bx1,
                corr_y0,
                EdgeSide::West,
                WallEdgeKind::DoorOpen,
                MaterialClass::Glass,
            ),
            (
                bx1,
                corr_y0 + 1,
                EdgeSide::West,
                WallEdgeKind::DoorOpen,
                MaterialClass::Glass,
            ),
            (
                bx0 + 1,
                by0,
                EdgeSide::North,
                WallEdgeKind::DoorClosed,
                MaterialClass::SheetSteel,
            ),
        ] {
            d.upsert(px, py, side, kind, mat);
        }
        fill_hospital_floor(
            &mut d,
            &HospitalFloorSpec {
                lot,
                stair_xy,
                elev_pass_xy,
                elev_serv_xy,
                is_upper: false,
                seed: seed as u64,
            },
        );
    }
    trim_floor_props_to_connected(w, h, lot, &b.edges, &mut f1_props);
    for p in f1_props {
        let (cx, cy) = p.center_cm();
        let len = prop_spec(p.kind).stretchable.then_some(p.local_span_cm().0);
        if is_non_blocking_prop_safe(&p) {
            b.props.push(p);
        } else {
            let _ = b.try_place_cm(p.kind, cx, cy, p.rotation_deg, len, true);
        }
    }

    let _ = b.place_vehicle_along_ribbon(PropKind::UtilityVan, road_idx, 0.42, 0.0, 5);
    let _ = b.place_vehicle_along_ribbon(PropKind::Car, road_idx, 0.70, 0.0, 6);
    for gx in [2.0, w as f32 - 2.0] {
        let _ = b.try_add_organic_patch(
            SurfaceFeatureKind::GardenBedZone,
            (gx, 2.3),
            (1.3, 1.1),
            0.30,
            28,
        );
    }
    for (x0, x1) in [(1.2, bx0 as f32 - 0.5), (bx1 as f32 + 0.5, w as f32 - 1.2)] {
        b.scatter_trees(
            PropKind::MediumTree,
            4,
            2.8,
            RectM {
                x0,
                y0: 1.2,
                x1,
                y1: by1 as f32,
            },
        );
    }
    b.scatter_turf_prop_rot(
        PropKind::ParkBench,
        2,
        15,
        RectM {
            x0: 1.2,
            y0: 1.2,
            x1: bx0 as f32 - 0.4,
            y1: h as f32 - 3.5,
        },
    );

    let mut f2_edges = Vec::new();
    let mut f2_props = Vec::new();
    let mut f2_surfaces = vec![lot.polygon_feature(
        SurfaceFeatureKind::InteriorFloor,
        0,
        floor_seed.wrapping_add(19),
    )];
    {
        let mut d = FloorDraft::new(&mut f2_edges, &mut f2_props, &mut f2_surfaces, &[], w, h);
        d.enclose_rect(lot, MaterialClass::ReinforcedConcrete, 3, None);
        fill_hospital_floor(
            &mut d,
            &HospitalFloorSpec {
                lot,
                stair_xy,
                elev_pass_xy,
                elev_serv_xy,
                is_upper: true,
                seed: (seed as u64).wrapping_add(77),
            },
        );
    }
    trim_floor_props_to_connected(w, h, lot, &f2_edges, &mut f2_props);
    prune_occluded_surfaces(&mut f2_surfaces, w, h);

    let mut sec = b.finalize_connected();
    attach_floor_levels(
        &mut sec,
        "1F · Emergency & Trauma Wing",
        vec![MapFloorLevel {
            floor_index: 1,
            label: "2F · Inpatient & Surgical Ward".to_string(),
            elevation_cm: 360,
            wall_edges: f2_edges,
            props: f2_props,
            surfaces: f2_surfaces,
            ..Default::default()
        }],
    );
    sec
}

fn is_non_blocking_prop_safe(p: &MapPropPlacement) -> bool {
    effective_obstruction(p) == PropObstruction::FloorLayer
}

fn generate_shopping_plaza(w: i32, h: i32, seed: i64) -> ProceduralSector {
    let mut b = OutdoorBuilder::new(w, h, seed);
    let (bx0, bx1) = safe_x_span(w);
    let bw = bx1 - bx0;
    let by0 = 1;
    let store_h = ((h * 38) / 100).clamp(5, (h - 7).max(5));
    let by1 = (by0 + store_h).min(h - 6);

    let prom_y = by1 as f32 + 1.05;
    b.add_ribbon(
        SurfaceFeatureKind::ConcreteWalk,
        &[
            (1.0, prom_y),
            (w as f32 * 0.5, prom_y + 0.05),
            (w as f32 - 1.0, prom_y),
        ],
        200,
    );

    let lot_y = (by1 as f32 + 3.70).min(h as f32 - 1.45);
    let wob = b.rng.f32_range(-0.35, 0.35);
    let road_idx = b.add_ribbon(
        SurfaceFeatureKind::AsphaltRoad,
        &[
            (-0.5, lot_y - wob),
            (w as f32 * 0.25, lot_y + wob),
            (w as f32 * 0.50, lot_y - wob * 0.6),
            (w as f32 * 0.75, lot_y + wob * 0.8),
            (w as f32 + 0.5, lot_y),
        ],
        250,
    );

    let store_count = (bw / 7).clamp(3, 6);
    let archetypes = [
        StoreArchetype::CafeRestaurant,
        StoreArchetype::ConvenienceBodega,
        StoreArchetype::Pharmacy,
        StoreArchetype::ApparelBoutique,
        StoreArchetype::Electronics,
        StoreArchetype::DepartmentAnchor,
    ];
    let offset = (seed.unsigned_abs() as usize) % archetypes.len();
    let mut cur_x = bx0;
    for i in 0..store_count {
        let next_x = if i + 1 == store_count {
            bx1
        } else {
            bx0 + ((i + 1) * bw) / store_count
        };
        let bay = LotBox::new(cur_x, by0, next_x, by1);
        cur_x = next_x;
        let arch = archetypes[(offset + i as usize) % archetypes.len()];
        let unit = generate_store_unit(&crate::map_gen_commercial::StoreUnitRequest {
            board_w: w,
            board_h: h,
            bay,
            archetype: arch,
            front_side: CardinalEntry::South,
            rear_door: true,
            extra_reserves: &b.spawn_pads_m,
            seed: (seed as u64).wrapping_add(i as u64 * 131),
        });
        for e in unit.wall_edges {
            b.put_edge(e.x, e.y, e.side, e.kind, e.material);
        }
        b.surfaces.extend(unit.surfaces);
        b.props.extend(unit.props);
    }

    let kiosk_cx = cm(w as f32 * 0.5 + b.rng.f32_range(-1.5, 1.5));
    let prom_cy = cm(prom_y - 0.15);
    let patio_cy = cm(prom_y + 0.05);
    let vend_x = (w as f32 * 0.64).min(bx1 as f32 - 8.0);
    for (kind, x_cm, y_cm, rot) in [
        (PropKind::MallKiosk, kiosk_cx, prom_cy, 0),
        (PropKind::RoundTable, cm(bx0 as f32 + 2.5), prom_cy, 0),
        (
            PropKind::PatioUmbrellaTable,
            cm(bx0 as f32 + 5.5),
            patio_cy,
            0,
        ),
        (
            PropKind::PatioUmbrellaTable,
            cm(bx1 as f32 - 5.5),
            patio_cy,
            0,
        ),
        (
            PropKind::AtmKiosk,
            cm((w as f32 * 0.36).max(bx0 as f32 + 8.0)),
            prom_cy,
            0,
        ),
        (PropKind::VendingMachine, cm(vend_x), prom_cy, 0),
        (PropKind::SnackVendingMachine, cm(vend_x + 1.15), prom_cy, 0),
        (PropKind::ParkBench, cm(bx1 as f32 - 2.5), prom_cy, 180),
        (PropKind::StreetLamp, cm(bx0 as f32 + 1.2), prom_cy, 0),
        (PropKind::StreetLamp, cm(bx1 as f32 - 1.2), prom_cy, 0),
    ] {
        let _ = b.try_place_off_road_cm(kind, x_cm, y_cm, rot, None);
    }
    if w >= 28 {
        let _ = b.try_place_off_road_cm(
            PropKind::BusShelter,
            cm((bx0 as f32 + 9.5).min(w as f32 * 0.30)),
            cm(prom_y + 0.35),
            0,
            None,
        );
    }

    for (idx, frac) in [0.18_f32, 0.38, 0.62, 0.82].iter().enumerate() {
        let veh = if idx % 3 == 2 {
            PropKind::UtilityVan
        } else {
            PropKind::Car
        };
        let _ = b.place_vehicle_along_ribbon(veh, road_idx, *frac, 0.0, 22);
    }

    for gx in [1.9, w as f32 - 1.9] {
        let _ = b.try_add_organic_patch(
            SurfaceFeatureKind::GardenBedZone,
            (gx, 2.6),
            (1.3, 1.2),
            0.30,
            28,
        );
    }
    for (x0, x1) in [(1.0, bx0 as f32 - 0.5), (bx1 as f32 + 0.5, w as f32 - 1.0)] {
        b.scatter_trees(
            PropKind::MediumTree,
            4,
            2.5,
            RectM {
                x0,
                y0: 1.0,
                x1,
                y1: prom_y - 1.2,
            },
        );
    }
    b.scatter_turf_prop_rot(
        PropKind::Bush,
        4,
        25,
        RectM {
            x0: 0.8,
            y0: 0.8,
            x1: w as f32 - 0.8,
            y1: prom_y - 1.0,
        },
    );

    b.finalize_connected()
}

fn build_mall_concourse_shell(d: &mut FloorDraft<'_>, conc_y0: i32, conc_y1: i32, is_upper: bool) {
    let (w, h) = (d.w, d.h);
    d.enclose_rect(
        LotBox::new(0, 0, w, h),
        MaterialClass::ReinforcedConcrete,
        3,
        None,
    );
    if !is_upper {
        for dx in [(w / 2 - 1).max(0), w / 2] {
            d.upsert(
                dx,
                0,
                EdgeSide::North,
                WallEdgeKind::DoorOpen,
                MaterialClass::Glass,
            );
            d.upsert(
                dx,
                h,
                EdgeSide::North,
                WallEdgeKind::DoorOpen,
                MaterialClass::Glass,
            );
        }
        for dy in [(h / 2 - 1).max(0), h / 2] {
            if dy >= conc_y0 && dy < conc_y1 {
                d.upsert(
                    0,
                    dy,
                    EdgeSide::West,
                    WallEdgeKind::DoorOpen,
                    MaterialClass::Glass,
                );
                d.upsert(
                    w,
                    dy,
                    EdgeSide::West,
                    WallEdgeKind::DoorOpen,
                    MaterialClass::Glass,
                );
            }
        }
    }
}

fn generate_shopping_mall(w: i32, h: i32, seed: i64) -> ProceduralSector {
    let mut b = OutdoorBuilder::new(w, h, seed);
    let conc_half = if h >= 28 { 3 } else { 2 };
    let conc_y0 = (h / 2 - conc_half).clamp(4, (h - 7).max(4));
    let conc_y1 = (h / 2 + conc_half).clamp(conc_y0 + 3, (h - 4).max(conc_y0 + 3));
    let trans_half = if w >= 36 { 3 } else { 2 };
    let cx0_lo = 4.min((w - 3).max(1));
    let cx0 = (w / 2 - trans_half).clamp(cx0_lo, (w - 7).max(cx0_lo));
    let cx1_lo = (cx0 + 3).min((w - 1).max(cx0 + 1));
    let cx1 = (w / 2 + trans_half).clamp(cx1_lo, (w - 4).max(cx1_lo));

    let full_lot = LotBox::new(0, 0, w, h);
    let floor_seed = (seed as u32).wrapping_add(0x4A11);
    b.add_polygon_surface(
        SurfaceFeatureKind::InteriorFloor,
        &[
            (0.0, 0.0),
            (w as f32, 0.0),
            (w as f32, h as f32),
            (0.0, h as f32),
        ],
        0,
        floor_seed,
    );

    let archetypes = [
        StoreArchetype::DepartmentAnchor,
        StoreArchetype::ApparelBoutique,
        StoreArchetype::CafeRestaurant,
        StoreArchetype::Electronics,
        StoreArchetype::Pharmacy,
        StoreArchetype::Grocery,
    ];
    let mut wing_lots: Vec<(LotBox, CardinalEntry, StoreArchetype)> = Vec::new();
    for (qi, &(qx0, qx1, qy0, qy1, entry)) in [
        (0, cx0, 0, conc_y0, CardinalEntry::South),
        (cx1, w, 0, conc_y0, CardinalEntry::South),
        (0, cx0, conc_y1, h, CardinalEntry::North),
        (cx1, w, conc_y1, h, CardinalEntry::North),
    ]
    .iter()
    .enumerate()
    {
        let qw = qx1 - qx0;
        if qw >= 14 {
            let split = qx0 + qw / 2;
            wing_lots.push((
                LotBox::new(qx0, qy0, split, qy1),
                entry,
                archetypes[(qi * 2) % archetypes.len()],
            ));
            wing_lots.push((
                LotBox::new(split, qy0, qx1, qy1),
                entry,
                archetypes[(qi * 2 + 1) % archetypes.len()],
            ));
        } else if qw >= 4 && (qy1 - qy0) >= 4 {
            wing_lots.push((
                LotBox::new(qx0, qy0, qx1, qy1),
                entry,
                archetypes[qi % archetypes.len()],
            ));
        }
    }

    let mut restroom_bay: Option<(LotBox, CardinalEntry)> = None;
    if let Some(&(last_bay, last_entry, _)) = wing_lots.last() {
        if last_bay.w() >= 12 && last_bay.h() >= 4 {
            let split = last_bay.x1 - 6.min(last_bay.w() / 2);
            if let Some(last) = wing_lots.last_mut() {
                last.0 = LotBox::new(last_bay.x0, last_bay.y0, split, last_bay.y1);
            }
            restroom_bay = Some((
                LotBox::new(split, last_bay.y0, last_bay.x1, last_bay.y1),
                last_entry,
            ));
        } else if wing_lots.len() >= 5 && last_bay.w() >= 6 && last_bay.h() >= 4 {
            restroom_bay = Some((last_bay, last_entry));
            let _ = wing_lots.pop();
        }
    }

    for (bi, &(bay, entry, arch)) in wing_lots.iter().enumerate() {
        let unit = generate_store_unit(&crate::map_gen_commercial::StoreUnitRequest {
            board_w: w,
            board_h: h,
            bay,
            archetype: arch,
            front_side: entry,
            rear_door: false,
            extra_reserves: &b.spawn_pads_m,
            seed: (seed as u64).wrapping_add(bi as u64 * 97),
        });
        for e in unit.wall_edges {
            b.put_edge(e.x, e.y, e.side, e.kind, e.material);
        }
        b.props.extend(unit.props);
    }
    if let Some((r_bay, r_entry)) = restroom_bay {
        let mut rest_edges = Vec::new();
        let mut rest_props = Vec::new();
        let mut rest_surfaces = Vec::new();
        crate::map_restroom_gen::build_public_restroom_suite_in_lot(
            &crate::map_restroom_gen::PublicRestroomRequest {
                bay: r_bay,
                entry_side: r_entry,
                include_family_if_large: w >= 32,
                wall_mat: MaterialClass::ReinforcedConcrete,
                seed: (seed as u64).wrapping_add(0xBA74),
            },
            &mut rest_edges,
            &mut rest_props,
            &mut rest_surfaces,
        );
        for e in rest_edges {
            b.put_edge(e.x, e.y, e.side, e.kind, e.material);
        }
        b.props.extend(rest_props);
        b.surfaces.extend(rest_surfaces);
    }

    {
        let mut dummy_props = Vec::new();
        let mut dummy_surf = Vec::new();
        let mut d = FloorDraft::new(&mut b.edges, &mut dummy_props, &mut dummy_surf, &[], w, h);
        build_mall_concourse_shell(&mut d, conc_y0, conc_y1, false);
    }

    let stair_x = (cx0 + 1).clamp(4, (w - 6).max(4));
    let stair_y = conc_y0;
    b.props.push(make_prop(
        PropKind::Stairwell,
        stair_x,
        stair_y,
        0,
        None,
        floor_seed,
    ));

    let cy_mid_cm = cm((conc_y0 + conc_y1) as f32 * 0.5);
    b.place_cm_batch(&[
        (
            PropKind::MallKiosk,
            cm((cx0 + cx1) as f32 * 0.5 + 1.5),
            cy_mid_cm,
            0,
        ),
        (
            PropKind::AtmKiosk,
            cm(cx0 as f32 + 0.8),
            cm(conc_y0 as f32 + 1.5),
            0,
        ),
        (
            PropKind::VendingMachine,
            cm(cx1 as f32 - 0.8),
            cm(conc_y1 as f32 - 0.8),
            0,
        ),
        (
            PropKind::SnackVendingMachine,
            cm(cx1 as f32 - 1.9),
            cm(conc_y1 as f32 - 0.8),
            0,
        ),
    ]);
    let _ = b.try_place_cm(
        PropKind::PlanterTable,
        cm((cx0 + 1) as f32),
        cm(conc_y1 as f32 - 0.6),
        0,
        Some(200),
        true,
    );
    if w >= 28 {
        b.place_cm_batch(&[
            (PropKind::MallKiosk, cm(w as f32 * 0.28), cy_mid_cm, 0),
            (PropKind::MallKiosk, cm(w as f32 * 0.72), cy_mid_cm, 0),
            (
                PropKind::EspressoCounter,
                cm(w as f32 * 0.50),
                cm(conc_y0 as f32 + 1.0),
                0,
            ),
            (
                PropKind::PatioUmbrellaTable,
                cm(w as f32 * 0.34),
                cy_mid_cm,
                0,
            ),
            (
                PropKind::PatioUmbrellaTable,
                cm(w as f32 * 0.66),
                cy_mid_cm,
                0,
            ),
            (PropKind::SmallFountain, cm(w as f32 * 0.40), cy_mid_cm, 0),
            (
                PropKind::ParkBench,
                cm(w as f32 * 0.60),
                cm(conc_y0 as f32 + 0.7),
                0,
            ),
            (
                PropKind::TrashCan,
                cm(w as f32 * 0.62),
                cm(conc_y0 as f32 + 0.7),
                0,
            ),
        ]);
    }
    crate::map_room_furnish::place_structural_pillar_grid(
        LotBox::new(cx0, conc_y0, cx1, conc_y1),
        6,
        5,
        &b.canvas.edges,
        &mut b.canvas.props,
        floor_seed + 40,
    );
    prune_occluded_surfaces(&mut b.surfaces, w, h);

    let mut sec = b.finalize_connected();

    let mut f2_edges = Vec::new();
    let mut f2_props = Vec::new();
    for (bi, &(bay, entry, arch)) in wing_lots.iter().enumerate() {
        let f2_arch = match arch {
            StoreArchetype::DepartmentAnchor => StoreArchetype::ApparelBoutique,
            StoreArchetype::Grocery => StoreArchetype::CafeRestaurant,
            other => other,
        };
        let unit = generate_store_unit(&crate::map_gen_commercial::StoreUnitRequest {
            board_w: w,
            board_h: h,
            bay,
            archetype: f2_arch,
            front_side: entry,
            rear_door: false,
            extra_reserves: &[],
            seed: (seed as u64).wrapping_add(500 + bi as u64 * 59),
        });
        for e in unit.wall_edges {
            upsert_wall_edge(&mut f2_edges, None, w, h, e);
        }
        f2_props.extend(unit.props);
    }
    f2_props.push(make_prop(
        PropKind::Stairwell,
        stair_x,
        stair_y,
        0,
        None,
        floor_seed + 1,
    ));

    let mut f2_surfaces = vec![
        full_lot.polygon_feature(SurfaceFeatureKind::InteriorFloor, 0, floor_seed + 7),
        MapSurfaceFeature {
            kind: SurfaceFeatureKind::BridgeDeck,
            shape: SurfaceShapeKind::Polygon,
            points_cm: vec![
                MapPointCm::new(cx0 * 100, conc_y0 * 100),
                MapPointCm::new(cx1 * 100, conc_y0 * 100),
                MapPointCm::new(cx1 * 100, conc_y1 * 100),
                MapPointCm::new(cx0 * 100, conc_y1 * 100),
            ],
            width_cm: 0,
            border_style_cm: 12,
            variant_seed: floor_seed + 8,
            tint_rgb: None,
        },
    ];
    let kiosk_x_lo = 3.min((w - 1).max(0));
    {
        let mut d = FloorDraft::new(&mut f2_edges, &mut f2_props, &mut f2_surfaces, &[], w, h);
        build_mall_concourse_shell(&mut d, conc_y0, conc_y1, true);
        place_hospital_batch(
            &mut d,
            full_lot,
            floor_seed + 2,
            &[
                PlaceSpec::at(
                    PropKind::MallKiosk,
                    (w / 2 - 1).clamp(kiosk_x_lo, (w - 4).max(kiosk_x_lo)),
                    conc_y0 + 1,
                ),
                PlaceSpec::len(PropKind::PlanterTable, cx0, conc_y1 - 1, 0, 2),
            ],
        );
        place_hospital_batch(
            &mut d,
            full_lot,
            floor_seed + 10,
            &[
                PlaceSpec::len(PropKind::EspressoCounter, (w / 4).max(2), conc_y0 + 1, 0, 2),
                PlaceSpec::at(
                    PropKind::PatioUmbrellaTable,
                    (w / 4 + 4).min(cx0 - 2),
                    conc_y0 + 2,
                ),
                PlaceSpec::at(
                    PropKind::PatioUmbrellaTable,
                    (3 * w / 4 - 2).min(w - 4),
                    conc_y0 + 2,
                ),
                PlaceSpec::at(PropKind::AtmKiosk, cx0, conc_y0 + 3),
                PlaceSpec::at(PropKind::VendingMachine, cx1 - 1, conc_y1 - 1),
                PlaceSpec::at(PropKind::ParkBench, (w * 3 / 5).min(w - 4), conc_y0),
                PlaceSpec::at(PropKind::TrashCan, (w * 3 / 5 + 2).min(w - 2), conc_y0),
                PlaceSpec::at(
                    PropKind::SnackVendingMachine,
                    (cx1 - 2).max(cx0),
                    conc_y1 - 1,
                ),
            ],
        );
    }
    crate::map_room_furnish::place_structural_pillar_grid(
        LotBox::new(cx0, conc_y0, cx1, conc_y1),
        6,
        5,
        &f2_edges,
        &mut f2_props,
        floor_seed + 50,
    );
    trim_floor_props_to_connected(w, h, full_lot, &f2_edges, &mut f2_props);
    prune_occluded_surfaces(&mut f2_surfaces, w, h);
    debug_assert!(floor_lot_connected(w, h, full_lot, &f2_edges, &f2_props));

    attach_floor_levels(
        &mut sec,
        "1F · Galleria Concourse",
        vec![MapFloorLevel {
            floor_index: 1,
            label: "2F · Mezzanine Gallery".to_string(),
            elevation_cm: 420,
            wall_edges: f2_edges,
            props: f2_props,
            surfaces: f2_surfaces,
            ..Default::default()
        }],
    );
    sec
}

/// Dispatches Phase 5 civic and commercial facility sector presets (`Hospital`, `ShoppingPlaza`, `ShoppingMall`).
#[must_use]
pub fn generate_civic_or_retail_sector(
    preset: SectorPreset,
    width: i32,
    height: i32,
    seed: i64,
) -> ProceduralSector {
    let (w, h) = clamp_sector_dims(width, height);
    match preset {
        SectorPreset::Hospital => generate_hospital(w, h, seed),
        SectorPreset::ShoppingPlaza => generate_shopping_plaza(w, h, seed),
        SectorPreset::ShoppingMall => generate_shopping_mall(w, h, seed),
        _ => ProceduralSector::default(),
    }
}
