//! # Restaurant Sector Generators (`map_gen_restaurants`)
//!
//! Three dedicated food-service tactical presets with proper wall-aligned [`PropKind::Booth`] seating,
//! continuous full-length [`PropKind::BarCounter`] / [`PropKind::FastFoodCounter`] runs, back-of-house
//! commercial kitchens, outdoor [`WallEdgeKind::LowWallStone`] patio walls, periodic [`PropKind::StructuralPillar`]
//! grids on large spans, beverage/snack vending machines, and public Men's / Women's / Family restrooms:
//! - [`SectorPreset::FastFoodRestaurant`]: Single-story (`1F`) quick-service restaurant with a wrapping
//!   U-shaped drive-thru lane, [`PropKind::DriveThruMenuBoard`], [`PropKind::SodaFountain`], and
//!   [`PropKind::DeepFryerStation`].
//! - [`SectorPreset::BistroDiner`]: Casual streetfront café/diner (`1F`, optional `2F` loft when `w >= 26 && h >= 20`)
//!   with stone patio wall seating, diner bar counter + stools, booths, and kitchen.
//! - [`SectorPreset::FineDiningRestaurant`]: Large upscale dining hall (`1F`, plus `2F` Private Dining & Banquet
//!   mezzanine when `w >= 32 && h >= 24`) with courtyard entrance, [`PropKind::HostStand`], cocktail bar,
//!   [`PropKind::BuffetCounter`], full 3-room restrooms, and periodic structural pillars.

use satya_schema::{
    EdgeSide, MapFloorLevel, MaterialClass, PropKind, SurfaceFeatureKind, WallEdgeKind,
};

use crate::map_dressing::make_prop;
use crate::map_gen_common::{
    FloorDraft, PartitionStyle, PlaceSpec, attach_floor_levels, clamp_sector_dims, cm,
};
use crate::map_gen_residential::{
    CardinalEntry, LotBox, floor_lot_connected, trim_floor_props_to_connected,
};
use crate::map_outdoor_gen::{OutdoorBuilder, RectM};
use crate::map_restroom_gen::build_public_restroom_suite_in_lot;
use crate::map_room_furnish::place_structural_pillar_grid;
use crate::map_surface_queries::prune_occluded_surfaces;
use crate::tactical_map::{ProceduralSector, SectorPreset};

struct BohLayout {
    split_y: i32,
    kitchen_x1: i32,
    kitchen_bay: LotBox,
    rest_bay: LotBox,
    dining_bay: LotBox,
}

fn compute_boh_layout(
    lot: LotBox,
    split_pct: i32,
    force_restroom: bool,
    rest_min_w: i32,
) -> BohLayout {
    let split_y =
        (lot.y0 + (lot.h() * split_pct) / 100).clamp(lot.y0 + 2, (lot.y1 - 4).max(lot.y0 + 2));
    let kx_lo = (lot.x0 + 3).min(lot.x1);
    let kx_hi = (lot.x1 - rest_min_w).max(kx_lo);
    let kitchen_x1 = if force_restroom || lot.w() >= 15 {
        let target = if split_pct == 40 {
            lot.x1 - 7.min(lot.w() / 2)
        } else if split_pct == 34 {
            lot.x0 + (lot.w() * 55) / 100
        } else {
            lot.x0 + lot.w() / 2
        };
        target.clamp(kx_lo, kx_hi)
    } else {
        lot.x1
    };
    BohLayout {
        split_y,
        kitchen_x1,
        kitchen_bay: LotBox::new(lot.x0, lot.y0, kitchen_x1, split_y),
        rest_bay: LotBox::new(kitchen_x1, lot.y0, lot.x1, split_y),
        dining_bay: LotBox::new(lot.x0, split_y, lot.x1, lot.y1),
    }
}

struct BohSetupSpec<'a> {
    door_xs: &'a [i32],
    kitchen_doors: &'a [i32],
    restroom_family: bool,
    restroom_seed: u64,
    kitchen_seed: u32,
}

fn setup_restaurant_boh(
    d: &mut FloorDraft<'_>,
    lot: LotBox,
    boh: &BohLayout,
    spec: &BohSetupSpec<'_>,
) {
    let part = PartitionStyle::solid(MaterialClass::Drywall, true, MaterialClass::SolidWood);
    let v_part = PartitionStyle::solid(MaterialClass::Drywall, false, MaterialClass::SolidWood);
    d.enclose_rect(lot, MaterialClass::Brick, 2, None);
    for &dx in spec.door_xs {
        d.upsert(
            dx,
            lot.y1,
            EdgeSide::North,
            WallEdgeKind::DoorOpen,
            MaterialClass::Glass,
        );
    }
    d.h_partition(
        boh.split_y,
        lot.x0,
        boh.kitchen_x1,
        spec.kitchen_doors,
        part,
    );
    if boh.kitchen_x1 < lot.x1 {
        d.v_partition(boh.kitchen_x1, lot.y0, boh.split_y, &[], v_part);
    }
    d.push_rect_surface(
        boh.dining_bay,
        SurfaceFeatureKind::InteriorFloor,
        0,
        spec.kitchen_seed,
    );
    if boh.kitchen_x1 < lot.x1 {
        build_public_restroom_suite_in_lot(
            &crate::map_restroom_gen::PublicRestroomRequest {
                bay: boh.rest_bay,
                entry_side: CardinalEntry::South,
                include_family_if_large: spec.restroom_family,
                wall_mat: MaterialClass::Brick,
                seed: spec.restroom_seed,
            },
            d.edges,
            d.props,
            d.surfaces,
        );
    }
    furnish_commercial_kitchen(d, boh.kitchen_bay, spec.kitchen_seed + 10);
}

fn place_bar_and_stools(
    d: &mut FloorDraft<'_>,
    bay: LotBox,
    x: i32,
    y: i32,
    len: i32,
    stools_y: i32,
    seed: u32,
) {
    if d.try_place_in_bay(
        bay,
        PlaceSpec::len(PropKind::BarCounter, x, y, 0, len),
        seed,
    ) {
        let dy_cm = if stools_y > y { -16 } else { 16 };
        for i in 0..len {
            if d.try_place_in_bay(
                bay,
                PlaceSpec::at(PropKind::BarStool, x + i, stools_y),
                seed + 10 + i as u32,
            ) && let Some(stool) = d.props.last_mut()
            {
                stool.center_y_cm = Some(stool.center_cm().1 + dy_cm);
            }
        }
    }
}

fn place_vending_pair(d: &mut FloorDraft<'_>, bay: LotBox, x: i32, y: i32, step_y: i32, seed: u32) {
    d.place_bay_batch(
        bay,
        seed,
        &[
            PlaceSpec::rot(PropKind::VendingMachine, x, y, 90),
            PlaceSpec::rot(
                PropKind::SnackVendingMachine,
                x,
                (y + step_y).min(bay.y1 - 2),
                90,
            ),
        ],
    );
}

fn place_booth_columns(
    d: &mut FloorDraft<'_>,
    bay: LotBox,
    y_start: i32,
    y_end: i32,
    east_min_y: Option<i32>,
    seed: u32,
) {
    let mut by = y_start;
    let mut bi = 0u32;
    while by + 2 <= y_end {
        let _ = d.try_place_in_bay(bay, PlaceSpec::at(PropKind::Booth, bay.x0, by), seed + bi);
        if let Some(min_y) = east_min_y
            && by > min_y
        {
            let _ = d.try_place_in_bay(
                bay,
                PlaceSpec::rot(PropKind::Booth, bay.x1 - 2, by, 180),
                seed + 10 + bi,
            );
        }
        by += 3;
        bi += 1;
    }
}

fn place_dining_grid(
    d: &mut FloorDraft<'_>,
    bay: LotBox,
    x_range: std::ops::Range<i32>,
    y_range: std::ops::Range<i32>,
    step_x: usize,
    step_y: usize,
    seed: u32,
) {
    for (ri, ty) in y_range.step_by(step_y).enumerate() {
        for (ci, tx) in x_range.clone().step_by(step_x).enumerate() {
            let kind = if (ri + ci).is_multiple_of(2) {
                PropKind::DiningTable
            } else {
                PropKind::RoundTable
            };
            let _ = d.try_place_in_bay(
                bay,
                PlaceSpec::at(kind, tx, ty),
                seed + (ri * 8 + ci) as u32,
            );
        }
    }
}

/// Furnishes a commercial back-of-house kitchen bay (`DeepFryerStation`, `CommercialGrillHood`,
/// scaled cookline appliances, central stainless prep islands, and perimeter counters).
fn furnish_commercial_kitchen(d: &mut FloorDraft<'_>, bay: LotBox, seed: u32) {
    d.push_rect_surface(bay, SurfaceFeatureKind::LinoleumCheckFloor, 0, seed);
    if bay.w() < 3 || bay.h() < 2 {
        return;
    }
    // 1. North cookline: repeat fryer/grill/cold-storage/counter stations across wide kitchens.
    let mut kx = bay.x0;
    let mut ki = 0u32;
    while kx + 2 <= bay.x1 - 2 {
        let kind = match ki % 4 {
            0 => PropKind::DeepFryerStation,
            1 => PropKind::CommercialGrillHood,
            2 => PropKind::KitchenCounter,
            _ => PropKind::RefrigeratedDisplayCase,
        };
        let len = (kind == PropKind::KitchenCounter).then_some(2);
        let _ = d.try_place_in_bay(
            bay,
            PlaceSpec {
                kind,
                x: kx,
                y: bay.y0,
                rot_deg: 0,
                length_cells: len,
            },
            seed + 1 + ki,
        );
        kx += 3;
        ki += 1;
    }
    let cold_spec = if bay.w() >= 6 {
        PlaceSpec::at(PropKind::RefrigeratedDisplayCase, bay.x1 - 2, bay.y0)
    } else {
        PlaceSpec::at(PropKind::Fridge, bay.x1 - 1, bay.y0)
    };
    let _ = d.try_place_in_bay(bay, cold_spec, seed + 20);

    // 2. Interior stainless CommercialPrepTable island rows (maintaining >= 2m aisles).
    if bay.h() >= 3 {
        let mut py = bay.y0 + 2;
        let mut pi = 0u32;
        let max_py = if bay.h() >= 5 { bay.y1 - 2 } else { bay.y0 + 2 };
        while py <= max_py {
            let mut px = bay.x0 + 2;
            while px + 3 <= bay.x1 - 2 {
                let prep_len = (bay.x1 - 2 - px).clamp(2, 4);
                let _ = d.try_place_in_bay(
                    bay,
                    PlaceSpec::len(PropKind::CommercialPrepTable, px, py, 0, prep_len),
                    seed + 30 + pi,
                );
                px += prep_len + 2;
                pi += 1;
            }
            py += 3;
        }
    }

    // 3. South & West service/prep counters (`KitchenCounter`), `StorageShelf`, `TrashCan`, `FireExtinguisher`.
    let mut sx = bay.x0 + 2;
    let mut si = 0u32;
    while sx + 2 <= bay.x1 - 2 {
        let clen = (bay.x1 - 2 - sx).clamp(2, 3);
        let _ = d.try_place_in_bay(
            bay,
            PlaceSpec::len(PropKind::KitchenCounter, sx, bay.y1 - 1, 180, clen),
            seed + 50 + si,
        );
        sx += clen + 1;
        si += 1;
    }
    if bay.h() >= 5 {
        let _ = d.try_place_in_bay(
            bay,
            PlaceSpec::rot(PropKind::SteelShelving, bay.x0, bay.y0 + 2, 270),
            seed + 60,
        );
    }
    d.place_bay_batch(
        bay,
        seed + 61,
        &[
            PlaceSpec::at(PropKind::IndoorTrashCan, bay.x0, bay.y1 - 2),
            PlaceSpec::at(PropKind::FireExtinguisher, bay.x1 - 1, bay.y1 - 1),
        ],
    );
}

/// Emits a `LowWallStone` patio divider border along `x0..x1` at row `y` with open gaps at `gaps`.
fn put_stone_patio_border_h(b: &mut OutdoorBuilder, y: i32, x0: i32, x1: i32, gaps: &[i32]) {
    for x in x0..x1 {
        if !gaps.contains(&x) {
            b.put_edge(
                x,
                y,
                EdgeSide::North,
                WallEdgeKind::LowWallStone,
                MaterialClass::ConcreteBlock,
            );
        }
    }
}

/// Generates a single-story (`1F` only) quick-service fast food restaurant with a wrapping drive-thru lane.
fn generate_fast_food_restaurant(w: i32, h: i32, seed: i64) -> ProceduralSector {
    let mut b = OutdoorBuilder::new(w, h, seed);
    let s = (seed & 0xffff_ffff) as u32;
    let has_wrap_lane = w >= 20 && h >= 14;
    let pad_x = if has_wrap_lane {
        5.min((w - 10).max(3))
    } else {
        3.min((w - 6).max(2))
    };
    let bx0 = pad_x;
    let bx1 = (w - pad_x).max(bx0 + 8);
    let by0 = if has_wrap_lane { 3 } else { 1 };
    let by1 = (h - 4).max(by0 + 6);
    let lot = LotBox::new(bx0, by0, bx1, by1);

    // Main streetfront AsphaltRoad at south + optional wrapping U-shaped drive-thru lane.
    let road_y = h as f32 - 1.45;
    let main_road = b.add_ribbon(
        SurfaceFeatureKind::AsphaltRoad,
        &[
            (-0.5, road_y),
            (
                w as f32 * 0.5,
                road_y + ((seed.rem_euclid(5)) as f32 - 2.0) * 0.04,
            ),
            (w as f32 + 0.5, road_y),
        ],
        215,
    );
    let dt_road = has_wrap_lane.then(|| {
        let dt_w = (bx0 as f32 - 1.8).max(1.25);
        let dt_n = (by0 as f32 - 1.55).max(1.1);
        let dt_e = (bx1 as f32 + 1.8).min(w as f32 - 1.25);
        b.add_ribbon(
            SurfaceFeatureKind::AsphaltRoad,
            &[
                (dt_w, road_y - 0.3),
                (dt_w, dt_n + 0.3),
                (bx0 as f32 * 0.5 + bx1 as f32 * 0.5, dt_n),
                (dt_e, dt_n + 0.3),
                (dt_e, road_y - 0.3),
            ],
            145,
        )
    });
    let walk_y = by1 as f32 + 0.70;
    b.add_ribbon(
        SurfaceFeatureKind::ConcreteWalk,
        &[(bx0 as f32 + 0.3, walk_y), (bx1 as f32 - 0.3, walk_y)],
        105,
    );

    let boh = compute_boh_layout(lot, 40, false, 4);
    let front_door_x = (bx0 + lot.w() / 2 - 1).clamp(bx0 + 1, (bx1 - 2).max(bx0 + 1));
    let mut edges = Vec::new();
    let mut int_props = Vec::new();
    let mid_y = (h / 2).clamp(by0 + 1, by1 - 1);
    let counter_len = (boh.kitchen_x1 - (bx0 + 2)).clamp(3, 8);
    let counter_x = (bx0 + 2).min((boh.kitchen_x1 - counter_len).max(bx0));
    {
        let mut d = FloorDraft::new(&mut edges, &mut int_props, &mut b.surfaces, &[], w, h);
        setup_restaurant_boh(
            &mut d,
            lot,
            &boh,
            &BohSetupSpec {
                door_xs: &[front_door_x, (front_door_x + 1).min(bx1 - 1)],
                kitchen_doors: &[boh.kitchen_bay.x0 + 1],
                restroom_family: w >= 28 && h >= 20,
                restroom_seed: (seed as u64).wrapping_add(77),
                kitchen_seed: s + 20,
            },
        );
        d.upsert(
            bx0,
            mid_y,
            EdgeSide::West,
            WallEdgeKind::Window,
            MaterialClass::Glass,
        );
        let _ = d.try_place_in_bay(
            boh.dining_bay,
            PlaceSpec::len(
                PropKind::FastFoodCounter,
                counter_x,
                boh.split_y,
                180,
                counter_len,
            ),
            s + 60,
        );
        d.place_bay_first(
            boh.dining_bay,
            s + 61,
            &[
                PlaceSpec::at(
                    PropKind::SodaFountain,
                    (counter_x + counter_len + 1).min(boh.dining_bay.x1 - 2),
                    boh.split_y,
                ),
                PlaceSpec::rot(PropKind::SodaFountain, boh.dining_bay.x1 - 2, by1 - 1, 180),
            ],
        );
        place_vending_pair(
            &mut d,
            boh.dining_bay,
            boh.dining_bay.x1 - 1,
            boh.split_y + 2,
            1,
            s + 62,
        );
        place_booth_columns(&mut d, boh.dining_bay, boh.split_y + 1, by1, None, s + 70);
        let mut ty = boh.split_y + 3;
        let mut ti = 0u32;
        while ty < by1 - 2 {
            let mut tx = boh.dining_bay.x0 + 4;
            while tx < boh.dining_bay.x1 - 2 {
                let _ = d.try_place_in_bay(
                    boh.dining_bay,
                    PlaceSpec::at(PropKind::RoundTable, tx, ty),
                    s + 80 + ti,
                );
                tx += 4;
                ti += 1;
            }
            ty += 4;
        }
        let _ = d.try_place_in_bay(
            boh.dining_bay,
            PlaceSpec::at(
                PropKind::IndoorTrashCan,
                front_door_x.saturating_sub(1).max(boh.dining_bay.x0),
                by1 - 1,
            ),
            s + 89,
        );
    }

    for e in edges {
        b.put_edge(e.x, e.y, e.side, e.kind, e.material);
    }
    b.props.extend(int_props);

    if has_wrap_lane {
        let _ = b.try_place_cm(
            PropKind::DriveThruMenuBoard,
            cm(bx0 as f32 + 2.5),
            cm(by0 as f32 - 0.65),
            0,
            None,
            true,
        ) || b.try_place_cm(
            PropKind::DriveThruMenuBoard,
            cm(bx0 as f32 - 0.65),
            cm(by0 as f32 + 2.0),
            270,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::TrashCan,
            cm(bx0 as f32 - 0.65),
            cm(by1 as f32 - 1.5),
            270,
            None,
            true,
        );
        if let Some(dt_idx) = dt_road {
            let _ = b.place_vehicle_along_ribbon(PropKind::Car, dt_idx, 0.24, 0.0, 6);
            let _ = b.place_vehicle_along_ribbon(PropKind::PickupTruck, dt_idx, 0.62, 0.0, 6);
        }
    }
    let _ = b.place_vehicle_along_ribbon(PropKind::PickupTruck, main_road, 0.80, 0.0, 12);
    for (kind, xm, ym, rot) in [
        (PropKind::PicnicTable, bx0 as f32 + 1.5, walk_y + 0.05, 0),
        (PropKind::Dumpster, bx1 as f32 + 1.1, by0 as f32 + 1.2, 90),
        (PropKind::StreetLamp, bx0 as f32 + 0.6, walk_y, 0),
    ] {
        let _ = b.try_place_off_road_cm(kind, cm(xm), cm(ym), rot, None);
    }
    b.scatter_turf_prop_rot(
        PropKind::Bush,
        4,
        25,
        RectM {
            x0: 0.8,
            y0: 0.8,
            x1: w as f32 - 0.8,
            y1: road_y - 1.2,
        },
    );
    prune_occluded_surfaces(&mut b.surfaces, w, h);
    b.finalize_connected()
}

/// Generates a streetfront Bistro / Diner (`1F`, plus optional `2F` café mezzanine when `w >= 26 && h >= 20`).
fn generate_bistro_diner(w: i32, h: i32, seed: i64) -> ProceduralSector {
    let mut b = OutdoorBuilder::new(w, h, seed);
    let s = (seed & 0xffff_ffff) as u32;
    let bx0 = if w >= 24 { 4 } else { 2 };
    let bx1 = (w - bx0).max(bx0 + 8);
    let by0 = 1;
    let by1 = (h - 5).max(by0 + 7);
    let lot = LotBox::new(bx0, by0, bx1, by1);
    let has_upper = w >= 26 && h >= 20;

    let road_y = h as f32 - 1.35;
    let road_idx = b.add_ribbon(
        SurfaceFeatureKind::AsphaltRoad,
        &[
            (-0.5, road_y),
            (w as f32 * 0.5, road_y + 0.1),
            (w as f32 + 0.5, road_y),
        ],
        210,
    );
    let patio_y = by1 as f32 + 1.05;
    b.add_ribbon(
        SurfaceFeatureKind::StoneWalk,
        &[(bx0 as f32 + 0.4, patio_y), (bx1 as f32 - 0.4, patio_y)],
        130,
    );
    let door_cx = bx0 + lot.w() / 2;
    put_stone_patio_border_h(
        &mut b,
        (by1 + 2).min(h - 2),
        bx0,
        bx1,
        &[door_cx - 1, door_cx, door_cx + 1],
    );

    let boh = compute_boh_layout(lot, 38, true, 4);
    let mut edges = Vec::new();
    let mut int_props = Vec::new();
    let stair_x = (bx1 - 3).max(bx0 + 4);
    let stair_y = boh.split_y + 1;
    let bar_len = ((boh.kitchen_x1 - bx0).max(4) - 1).clamp(3, 6);
    let bar_x = bx0 + 2;
    let bar_y = boh.split_y + 1;
    {
        let mut d = FloorDraft::new(&mut edges, &mut int_props, &mut b.surfaces, &[], w, h);
        setup_restaurant_boh(
            &mut d,
            lot,
            &boh,
            &BohSetupSpec {
                door_xs: &[door_cx - 1, door_cx],
                kitchen_doors: &[bx0 + 1],
                restroom_family: w >= 32 && h >= 22,
                restroom_seed: (seed as u64).wrapping_add(199),
                kitchen_seed: s + 10,
            },
        );
        if has_upper {
            d.props.push(make_prop(
                PropKind::Stairwell,
                stair_x,
                stair_y,
                0,
                None,
                s + 30,
            ));
        }
        place_bar_and_stools(
            &mut d,
            boh.dining_bay,
            bar_x,
            bar_y,
            bar_len,
            bar_y + 1,
            s + 31,
        );
        let _ = d.try_place_in_bay(
            boh.dining_bay,
            PlaceSpec::len(PropKind::EspressoCounter, bar_x, boh.split_y, 0, 2),
            s + 48,
        );
        let _ = d.try_place_in_bay(
            boh.dining_bay,
            PlaceSpec::rot(
                PropKind::HostStand,
                (door_cx - 2).max(bx0 + 1),
                by1 - 1,
                180,
            ),
            s + 50,
        );
        place_booth_columns(
            &mut d,
            boh.dining_bay,
            boh.split_y + 1,
            by1,
            Some(if has_upper { stair_y + 3 } else { i32::MIN }),
            s + 60,
        );
        place_dining_grid(
            &mut d,
            boh.dining_bay,
            (bx0 + 3)..(bx1 - 3),
            (bar_y + 3)..(by1 - 1),
            4,
            4,
            s + 80,
        );
    }

    for e in edges {
        b.put_edge(e.x, e.y, e.side, e.kind, e.material);
    }
    b.props.extend(int_props);

    b.place_cm_batch(&[
        (
            PropKind::PatioUmbrellaTable,
            cm(bx0 as f32 + 2.2),
            cm(patio_y - 0.1),
            0,
        ),
        (
            PropKind::PatioUmbrellaTable,
            cm(bx1 as f32 - 2.2),
            cm(patio_y - 0.1),
            0,
        ),
        (
            PropKind::PlanterTable,
            cm(door_cx as f32 - 2.0),
            cm(patio_y - 0.4),
            0,
        ),
    ]);
    let _ = b.try_place_off_road_cm(
        PropKind::StreetLamp,
        cm(bx0 as f32 + 0.5),
        cm(patio_y + 0.2),
        0,
        None,
    );
    let _ = b.place_vehicle_along_ribbon(PropKind::Car, road_idx, 0.25, 0.0, 12);
    let _ = b.place_vehicle_along_ribbon(PropKind::PickupTruck, road_idx, 0.78, 0.0, 12);
    b.scatter_turf_prop_rot(
        PropKind::Bush,
        4,
        25,
        RectM {
            x0: 0.8,
            y0: 0.8,
            x1: w as f32 - 0.8,
            y1: road_y - 1.2,
        },
    );
    prune_occluded_surfaces(&mut b.surfaces, w, h);
    let mut sec = b.finalize_connected();

    if has_upper {
        let mut f2_edges = Vec::new();
        let mut f2_props = vec![make_prop(
            PropKind::Stairwell,
            stair_x,
            stair_y,
            0,
            None,
            s + 300,
        )];
        let mut f2_surfaces =
            vec![lot.polygon_feature(SurfaceFeatureKind::InteriorFloor, 0, s + 301)];
        {
            let mut d = FloorDraft::new(&mut f2_edges, &mut f2_props, &mut f2_surfaces, &[], w, h);
            d.enclose_rect(lot, MaterialClass::Brick, 2, None);
            let _ = d.try_place_in_bay(
                lot,
                PlaceSpec::len(PropKind::EspressoCounter, bx0 + 1, by0, 0, 3),
                s + 302,
            );
            place_bar_and_stools(&mut d, lot, bx0 + 1, by0 + 2, 3, by0 + 3, s + 303);
            let mut wy = by0 + 1;
            while wy + 2 < by1 {
                let _ = d.try_place_in_bay(
                    lot,
                    PlaceSpec::at(PropKind::Booth, bx0, wy),
                    s + 320 + wy as u32,
                );
                wy += 4;
            }
            place_dining_grid(
                &mut d,
                lot,
                (bx0 + 5)..(bx1 - 3),
                (by0 + 1)..(by1 - 2),
                5,
                4,
                s + 340,
            );
        }
        place_structural_pillar_grid(lot, 6, 5, &f2_edges, &mut f2_props, s + 360);
        trim_floor_props_to_connected(w, h, lot, &f2_edges, &mut f2_props);
        prune_occluded_surfaces(&mut f2_surfaces, w, h);
        debug_assert!(floor_lot_connected(w, h, lot, &f2_edges, &f2_props));
        attach_floor_levels(
            &mut sec,
            "1F · Main Bistro Dining",
            vec![MapFloorLevel {
                floor_index: 1,
                label: "2F · Mezzanine Cafe Loft".to_string(),
                elevation_cm: 360,
                wall_edges: f2_edges,
                props: f2_props,
                surfaces: f2_surfaces,
                ..Default::default()
            }],
        );
    }

    sec
}

/// Generates a large upscale Fine Dining Restaurant (`1F` Grand Hall + `2F` Private Dining & Banquet when `w >= 32 && h >= 24`).
fn generate_fine_dining_restaurant(w: i32, h: i32, seed: i64) -> ProceduralSector {
    let mut b = OutdoorBuilder::new(w, h, seed);
    let s = (seed & 0xffff_ffff) as u32;
    let bx0 = if w >= 22 { 4 } else { 3.min((w - 5).max(1)) };
    let bx1 = (w - bx0).max(bx0 + 6);
    let by0 = 1;
    let by1 = (h - 5).max(by0 + 6);
    let lot = LotBox::new(bx0, by0, bx1, by1);
    let has_upper = w >= 32 && h >= 24;

    let road_y = h as f32 - 1.35;
    let road_idx = b.add_ribbon(
        SurfaceFeatureKind::AsphaltRoad,
        &[
            (-0.5, road_y),
            (
                w as f32 * 0.5,
                road_y + ((seed.rem_euclid(5)) as f32 - 2.0) * 0.04,
            ),
            (w as f32 + 0.5, road_y),
        ],
        220,
    );
    let terrace_y = by1 as f32 + 1.05;
    b.add_ribbon(
        SurfaceFeatureKind::StoneWalk,
        &[(bx0 as f32, terrace_y), (bx1 as f32, terrace_y)],
        150,
    );
    let door_cx = bx0 + lot.w() / 2;
    put_stone_patio_border_h(
        &mut b,
        (by1 + 2).min(h - 2),
        bx0,
        bx1,
        &[door_cx - 1, door_cx, door_cx + 1],
    );

    let boh = compute_boh_layout(lot, 34, true, 5);
    let mut edges = Vec::new();
    let mut int_props = Vec::new();
    let stair_x = (bx1 - 3).max(bx0 + 5);
    let stair_y = boh.split_y + 1;
    let bar_len = (lot.w() / 4).clamp(4, 7);
    let bar_x = bx0 + 3;
    let bar_y = boh.split_y + 2;
    {
        let mut d = FloorDraft::new(&mut edges, &mut int_props, &mut b.surfaces, &[], w, h);
        setup_restaurant_boh(
            &mut d,
            lot,
            &boh,
            &BohSetupSpec {
                door_xs: &[door_cx - 1, door_cx],
                kitchen_doors: &[bx0 + 1, boh.kitchen_x1 - 2],
                restroom_family: true,
                restroom_seed: (seed as u64).wrapping_add(501),
                kitchen_seed: s + 10,
            },
        );
        if has_upper {
            d.props.push(make_prop(
                PropKind::Stairwell,
                stair_x,
                stair_y,
                0,
                None,
                s + 30,
            ));
        }
    }
    place_structural_pillar_grid(
        LotBox::new(bx0, boh.split_y, bx1, by1),
        7,
        5,
        &edges,
        &mut int_props,
        s + 40,
    );
    {
        let mut dummy_surf = Vec::new();
        let mut d = FloorDraft::new(&mut edges, &mut int_props, &mut dummy_surf, &[], w, h);
        d.place_bay_batch(
            boh.dining_bay,
            s + 50,
            &[
                PlaceSpec::rot(PropKind::HostStand, door_cx - 2, by1 - 1, 180),
                PlaceSpec::at(PropKind::PlanterTable, door_cx + 1, by1 - 2),
                PlaceSpec::len(
                    PropKind::BuffetCounter,
                    (boh.kitchen_x1 - 6).max(bar_x + bar_len + 1),
                    boh.split_y,
                    0,
                    3,
                ),
            ],
        );
        place_bar_and_stools(
            &mut d,
            boh.dining_bay,
            bar_x,
            bar_y,
            bar_len,
            bar_y + 1,
            s + 52,
        );
        let _ = d.try_place_in_bay(
            boh.dining_bay,
            PlaceSpec::len(
                PropKind::BackBarShelf,
                bar_x,
                boh.split_y,
                0,
                bar_len.min(4),
            ),
            s + 70,
        );
        if w >= 32 {
            let _ = d.try_place_in_bay(
                boh.dining_bay,
                PlaceSpec::rot(PropKind::Sofa, bx1 - 3, by1 - 3, 270),
                s + 74,
            );
        }
        place_booth_columns(
            &mut d,
            boh.dining_bay,
            boh.split_y + 1,
            by1 - 1,
            Some(if has_upper { stair_y + 3 } else { i32::MIN }),
            s + 80,
        );
        place_dining_grid(
            &mut d,
            boh.dining_bay,
            (bx0 + 3)..(bx1 - 3),
            (boh.split_y + 4)..(by1 - 2),
            4,
            3,
            s + 110,
        );
    }

    for e in edges {
        b.put_edge(e.x, e.y, e.side, e.kind, e.material);
    }
    b.props.extend(int_props);

    b.place_cm_batch(&[
        (
            PropKind::SmallFountain,
            cm(door_cx as f32 + 3.2),
            cm(terrace_y - 0.1),
            0,
        ),
        (
            PropKind::PatioUmbrellaTable,
            cm(bx0 as f32 + 2.2),
            cm(terrace_y - 0.1),
            0,
        ),
        (
            PropKind::PatioUmbrellaTable,
            cm(bx1 as f32 - 2.2),
            cm(terrace_y - 0.1),
            0,
        ),
    ]);
    let _ = b.place_vehicle_along_ribbon(PropKind::Car, road_idx, 0.25, 0.0, 12);
    let _ = b.place_vehicle_along_ribbon(PropKind::Car, road_idx, 0.72, 0.0, 12);
    b.scatter_trees(
        PropKind::MediumTree,
        4,
        2.6,
        RectM {
            x0: 0.8,
            y0: 0.8,
            x1: bx0 as f32 - 0.5,
            y1: road_y - 1.2,
        },
    );
    b.scatter_turf_prop_rot(
        PropKind::Hedge,
        4,
        0,
        RectM {
            x0: bx1 as f32 + 0.4,
            y0: 1.0,
            x1: w as f32 - 0.8,
            y1: road_y - 1.2,
        },
    );
    prune_occluded_surfaces(&mut b.surfaces, w, h);
    let mut sec = b.finalize_connected();

    if has_upper {
        let mut f2_edges = Vec::new();
        let vip_x1 = bx0 + (lot.w() / 3).clamp(7, 11);
        let pdr_y1 = by0 + (lot.h() / 2).clamp(5, 10);
        let mut f2_props = vec![make_prop(
            PropKind::Stairwell,
            stair_x,
            stair_y,
            0,
            None,
            s + 500,
        )];
        let vip_north = LotBox::new(bx0, by0, vip_x1, by1);
        let banquet_top = LotBox::new(vip_x1, by0, stair_x - 1, pdr_y1);
        let mezzanine = LotBox::new(vip_x1, pdr_y1, bx1, by1);
        let mut f2_surfaces = vec![
            lot.polygon_feature(SurfaceFeatureKind::InteriorFloor, 0, s + 501),
            banquet_top.polygon_feature(SurfaceFeatureKind::CarpetFloor, 0, s + 502),
        ];
        {
            let mut d = FloorDraft::new(&mut f2_edges, &mut f2_props, &mut f2_surfaces, &[], w, h);
            let glass = PartitionStyle::glass(false, MaterialClass::SolidWood);
            d.enclose_rect(lot, MaterialClass::Brick, 2, None);
            d.v_partition(vip_x1, by0, by1, &[by0 + 2, by1 - 3], glass);
            d.h_partition(pdr_y1, vip_x1, stair_x - 1, &[vip_x1 + 2], glass);

            let mut vy = by0 + 2;
            let mut vi = 0u32;
            while vy + 2 < by1 {
                let tbl = if vi.is_multiple_of(2) {
                    PropKind::ConferenceTable
                } else {
                    PropKind::DiningTable
                };
                d.place_bay_batch(
                    vip_north,
                    s + 510 + vi,
                    &[
                        PlaceSpec::at(PropKind::Booth, bx0, vy),
                        PlaceSpec::at(tbl, bx0 + 3, vy),
                    ],
                );
                vy += 4;
                vi += 1;
            }
            let _ = d.try_place_in_bay(
                vip_north,
                PlaceSpec::len(PropKind::BuffetCounter, bx0 + 1, by0, 0, 2),
                s + 518,
            );
            for (bi, tx) in ((vip_x1 + 2)..(stair_x - 3)).step_by(5).enumerate() {
                d.place_bay_batch(
                    banquet_top,
                    s + 520 + bi as u32,
                    &[
                        PlaceSpec::at(PropKind::ConferenceTable, tx, by0 + 2),
                        PlaceSpec::len(
                            PropKind::BuffetCounter,
                            (tx - 1).max(vip_x1 + 1),
                            by0,
                            0,
                            3,
                        ),
                    ],
                );
            }
            place_bar_and_stools(
                &mut d,
                mezzanine,
                vip_x1 + 1,
                pdr_y1 + 1,
                4,
                pdr_y1 + 2,
                s + 530,
            );
            place_vending_pair(&mut d, mezzanine, bx1 - 1, pdr_y1, 1, s + 540);
            place_dining_grid(
                &mut d,
                mezzanine,
                (vip_x1 + 2)..(bx1 - 3),
                (pdr_y1 + 4)..(by1 - 2),
                5,
                4,
                s + 542,
            );
        }
        place_structural_pillar_grid(lot, 7, 5, &f2_edges, &mut f2_props, s + 550);
        trim_floor_props_to_connected(w, h, lot, &f2_edges, &mut f2_props);
        prune_occluded_surfaces(&mut f2_surfaces, w, h);
        debug_assert!(floor_lot_connected(w, h, lot, &f2_edges, &f2_props));
        attach_floor_levels(
            &mut sec,
            "1F · Grand Dining Room",
            vec![MapFloorLevel {
                floor_index: 1,
                label: "2F · Private Dining & Banquet".to_string(),
                elevation_cm: 400,
                wall_edges: f2_edges,
                props: f2_props,
                surfaces: f2_surfaces,
                ..Default::default()
            }],
        );
    }

    sec
}

/// Dispatches all three dedicated restaurant sector presets (`FastFoodRestaurant`, `BistroDiner`, `FineDiningRestaurant`).
#[must_use]
pub fn generate_restaurant_sector(
    preset: SectorPreset,
    width: i32,
    height: i32,
    seed: i64,
) -> ProceduralSector {
    let (w, h) = clamp_sector_dims(width, height);
    match preset {
        SectorPreset::FastFoodRestaurant => generate_fast_food_restaurant(w, h, seed),
        SectorPreset::BistroDiner => generate_bistro_diner(w, h, seed),
        SectorPreset::FineDiningRestaurant => generate_fine_dining_restaurant(w, h, seed),
        _ => ProceduralSector::default(),
    }
}
