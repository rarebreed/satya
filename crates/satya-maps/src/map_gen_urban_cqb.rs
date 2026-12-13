//! # Urban CQB Procedural Sector Generators (`map_gen_urban_cqb`)
//!
//! Close-quarters urban tactical arenas built on the continuous `1.0m` battlemap engine:
//! - [`SectorPreset::UrbanBackAlley`]: brick tenement rear walls, service vestibules,
//!   concrete curb aprons, central alley lane, cross-alley flank, `FireEscapeStairs`,
//!   `WiringJunctionBox`, `PadTransformer`, `Dumpster`, `TrashCan`, and organic alley clutter.
//! - [`SectorPreset::ParkingGarage`]: multi-level (`1F` + `2F`) reinforced concrete deck
//!   with aligned [`PropKind::SwitchbackStairwell`] core, `StructuralPillar` grid, orthogonally
//!   parked vehicles, `JerseyBarrier` ramp dividers, attendant booth, and utility switchgear.

use satya_schema::{
    EdgeSide, MapFloorLevel, MaterialClass, PropKind, SurfaceFeatureKind, WallEdgeKind,
};

use crate::map_dressing::make_prop;
use crate::map_gen_common::{
    FloorContent, FloorDraft, PartitionStyle, PlaceSpec, attach_floor_levels, clamp_sector_dims,
    default_spawn_pads, trim_obstacles_until_connected,
};
use crate::map_gen_residential::LotBox;
use crate::map_outdoor_gen::OutdoorBuilder;
use crate::map_surface_queries::prune_occluded_surfaces;
use crate::tactical_map::{ProceduralSector, SectorPreset};

const BRICK_PART: PartitionStyle =
    PartitionStyle::solid(MaterialClass::Brick, false, MaterialClass::SheetSteel);
const CONCRETE_PART: PartitionStyle =
    PartitionStyle::solid(MaterialClass::ReinforcedConcrete, false, MaterialClass::SheetSteel);

/// Generates either [`SectorPreset::UrbanBackAlley`] or [`SectorPreset::ParkingGarage`].
#[must_use]
pub fn generate_urban_cqb_sector(
    preset: SectorPreset,
    width: i32,
    height: i32,
    seed: i64,
) -> ProceduralSector {
    match preset {
        SectorPreset::UrbanBackAlley => generate_urban_back_alley(width, height, seed),
        SectorPreset::ParkingGarage => generate_parking_garage(width, height, seed),
        _ => generate_urban_back_alley(width, height, seed),
    }
}

/// Generates [`SectorPreset::UrbanBackAlley`] (`w × h` meters, `1F` with rear building bays).
#[must_use]
pub fn generate_urban_back_alley(width: i32, height: i32, seed: i64) -> ProceduralSector {
    let (w, h) = clamp_sector_dims(width, height);
    let s = (seed as u64 & 0xffff_ffff) as u32;
    let mut b = OutdoorBuilder::new(w, h, seed);

    let bldg_d = (h / 4).clamp(2, 5);
    let alley_y0 = bldg_d;
    let alley_y1 = h - bldg_d;
    let has_cross_cut = w >= 22 && alley_y0 >= 3;
    let cut_x0 = (w / 2 - 1).max(6);
    let cut_x1 = (cut_x0 + 3).min(w - 6);

    // 1. Disjoint surfaces: North/South building interiors, cross-cut brick paver alley,
    //    concrete wall aprons, central asphalt service lane, and a rain-drainage puddle.
    if has_cross_cut {
        let north_west = LotBox::new(0, 0, cut_x0, alley_y0);
        let north_east = LotBox::new(cut_x1, 0, w, alley_y0);
        let cross_cut = LotBox::new(cut_x0, 0, cut_x1, alley_y0);
        b.surfaces.push(north_west.polygon_feature(
            SurfaceFeatureKind::StainedConcreteFloor,
            0,
            s + 1,
        ));
        b.surfaces.push(north_east.polygon_feature(
            SurfaceFeatureKind::InteriorFloor,
            0,
            s + 2,
        ));
        b.surfaces.push(cross_cut.polygon_feature(
            SurfaceFeatureKind::BrickPaverWalk,
            0,
            s + 3,
        ));

        let mut d = b.as_floor_draft();
        d.enclose_rect(north_west, MaterialClass::Brick, 0, None);
        d.enclose_rect(north_east, MaterialClass::Brick, 0, None);
        // Rear fire door & side alley service doors.
        d.upsert(
            (north_west.x0 + 3).min(north_west.x1 - 2),
            alley_y0,
            EdgeSide::North,
            WallEdgeKind::DoorClosed,
            MaterialClass::SheetSteel,
        );
        d.upsert(
            cut_x0,
            (alley_y0 - 2).max(1),
            EdgeSide::West,
            WallEdgeKind::DoorClosed,
            MaterialClass::SheetSteel,
        );
        d.upsert(
            (north_east.x1 - 3).max(north_east.x0 + 2),
            alley_y0,
            EdgeSide::North,
            WallEdgeKind::DoorClosed,
            MaterialClass::SheetSteel,
        );
        d.upsert(
            cut_x1,
            (alley_y0 - 2).max(1),
            EdgeSide::West,
            WallEdgeKind::DoorClosed,
            MaterialClass::SheetSteel,
        );
    } else {
        let north_bldg = LotBox::new(0, 0, w, alley_y0);
        let mid_x = w / 2;
        b.surfaces.push(north_bldg.polygon_feature(
            SurfaceFeatureKind::StainedConcreteFloor,
            0,
            s + 1,
        ));
        let mut d = b.as_floor_draft();
        d.enclose_rect(north_bldg, MaterialClass::Brick, 0, None);
        d.v_partition(mid_x, 0, alley_y0, &[1], BRICK_PART);
        d.upsert(
            3.min(mid_x - 1),
            alley_y0,
            EdgeSide::North,
            WallEdgeKind::DoorClosed,
            MaterialClass::SheetSteel,
        );
        d.upsert(
            (mid_x + 3).min(w - 2),
            alley_y0,
            EdgeSide::North,
            WallEdgeKind::DoorClosed,
            MaterialClass::SheetSteel,
        );
    }

    // South tenement rear row divided into two rear utility rooms.
    let south_mid = w / 2;
    let south_west = LotBox::new(0, alley_y1, south_mid, h);
    let south_east = LotBox::new(south_mid, alley_y1, w, h);
    b.surfaces.push(south_west.polygon_feature(
        SurfaceFeatureKind::InteriorFloor,
        0,
        s + 4,
    ));
    b.surfaces.push(south_east.polygon_feature(
        SurfaceFeatureKind::StainedConcreteFloor,
        0,
        s + 5,
    ));
    {
        let mut d = b.as_floor_draft();
        d.enclose_rect(south_west, MaterialClass::Brick, 0, None);
        d.enclose_rect(south_east, MaterialClass::Brick, 0, Some(south_west));
        d.v_partition(south_mid, alley_y1, h, &[h - 2], BRICK_PART);
        d.upsert(
            (south_mid - 3).max(2),
            alley_y1,
            EdgeSide::North,
            WallEdgeKind::DoorClosed,
            MaterialClass::SheetSteel,
        );
        d.upsert(
            (south_mid + 3).min(w - 2),
            alley_y1,
            EdgeSide::North,
            WallEdgeKind::DoorClosed,
            MaterialClass::SheetSteel,
        );
    }

    // Central service alley: North & South concrete aprons framing an asphalt lane + drainage puddle.
    let puddle_x0 = (w / 3).max(4);
    let puddle_x1 = (puddle_x0 + 3).min(w - 4);
    b.surfaces.push(
        LotBox::new(0, alley_y0, w, alley_y0 + 1).polygon_feature(
            SurfaceFeatureKind::ConcreteWalk,
            0,
            s + 6,
        ),
    );
    b.surfaces.push(
        LotBox::new(0, alley_y1 - 1, puddle_x0, alley_y1).polygon_feature(
            SurfaceFeatureKind::ConcreteWalk,
            0,
            s + 7,
        ),
    );
    b.surfaces.push(
        LotBox::new(puddle_x0, alley_y1 - 1, puddle_x1, alley_y1).polygon_feature(
            SurfaceFeatureKind::FloodedAsphalt,
            0,
            s + 8,
        ),
    );
    b.surfaces.push(
        LotBox::new(puddle_x1, alley_y1 - 1, w, alley_y1).polygon_feature(
            SurfaceFeatureKind::ConcreteWalk,
            0,
            s + 9,
        ),
    );
    b.surfaces.push(
        LotBox::new(0, alley_y0 + 1, w, alley_y1 - 1).polygon_feature(
            SurfaceFeatureKind::AsphaltRoad,
            0,
            s + 10,
        ),
    );

    // 2. Place authentic alley infrastructure & CQB cover via FloorDraft (guards doors & spawn pads).
    let mut specs = vec![
        // Wall-backed iron fire escapes on opposing facades (facing outward into the alley).
        PlaceSpec::rot(PropKind::FireEscapeStairs, 2, alley_y0, 0),
        PlaceSpec::rot(PropKind::FireEscapeStairs, (w - 5).max(8), alley_y1 - 1, 180),
        // Wall-mounted electrical junction boxes & HVAC condensers beside doors/facades.
        PlaceSpec::rot(PropKind::WiringJunctionBox, 5, alley_y0, 0),
        PlaceSpec::rot(PropKind::WiringJunctionBox, (w - 3).max(10), alley_y1 - 1, 180),
        PlaceSpec::rot(PropKind::AcUnit, (w - 5).max(8), alley_y0, 0),
        PlaceSpec::rot(PropKind::AcUnit, 5, alley_y1 - 1, 180),
        // Dumpsters along wall aprons (PadTransformer placed right after via place_first).
        PlaceSpec::rot(PropKind::Dumpster, 7.min(w - 4), alley_y0, 0),
        PlaceSpec::rot(PropKind::Dumpster, 2, alley_y1 - 1, 180),
        PlaceSpec::rot(PropKind::Dumpster, (south_mid + 1).min(w - 4), alley_y1 - 1, 180),
        // Trash cans, alley street lamps, security mast & interior storeroom clutter.
        PlaceSpec::at(PropKind::TrashCan, 1, alley_y0),
        PlaceSpec::at(PropKind::TrashCan, (w - 2).max(9), alley_y0 + 1),
        PlaceSpec::at(PropKind::StreetLamp, 0, alley_y0),
        PlaceSpec::at(PropKind::StreetLamp, w - 1, alley_y1 - 1),
        PlaceSpec::at(PropKind::SecurityCameraMast, (w / 2).max(6), alley_y0),
        PlaceSpec::at(PropKind::SteelShelving, 1, 1),
        PlaceSpec::at(PropKind::WoodCrate, (w - 2).max(8), 1),
        PlaceSpec::at(PropKind::ToolChestWorkbench, 1, h - 2),
        PlaceSpec::at(PropKind::DrumCluster, (w - 3).max(8), h - 2),
        PlaceSpec::at(PropKind::IndoorTrashCan, (south_mid - 1).max(3), h - 2),
    ];

    if has_cross_cut {
        specs.push(PlaceSpec::rot(
            PropKind::WiringJunctionBox,
            cut_x0,
            1.min(alley_y0 - 1),
            270,
        ));
        specs.push(PlaceSpec::at(PropKind::TrashCan, cut_x1 - 1, 0));
    }

    {
        let mut d = b.as_floor_draft();
        let _ = d.place_first(
            s + 18,
            &[
                PlaceSpec::rot(PropKind::PadTransformer, (w - 9).max(cut_x1 + 1).min(w - 3), alley_y0, 0),
                PlaceSpec::rot(PropKind::PadTransformer, (cut_x1 + 2).min(w - 3), alley_y0, 0),
                PlaceSpec::rot(PropKind::PadTransformer, 6.min(w - 3), alley_y1 - 1, 180),
            ],
        );
        d.place_batch(s + 20, &specs);

        // Unmaintained alley trash & street debris permit slight organic rotational jitter.
        let trash_x0 = (w / 2 - 4).max(5);
        let debris_specs = [
            (PropKind::GarbagePile, trash_x0, alley_y0, 18),
            (PropKind::StreetDebris, trash_x0 + 4, alley_y1 - 2, -24),
            (PropKind::GarbagePile, (w - 7).max(9), alley_y1 - 1, 165),
        ];
        for (idx, (kind, px, py, rot)) in debris_specs.into_iter().enumerate() {
            let _ = d.try_place(PlaceSpec::rot(kind, px, py, rot), s + 80 + idx as u32);
        }

        // Service van parked along the East end of the alley if board width gives ample lane space.
        if w >= 22 && alley_y1 - alley_y0 >= 6 {
            let _ = d.try_place(
                PlaceSpec::rot(PropKind::UtilityVan, w - 6, alley_y0 + 1, 90),
                s + 99,
            );
        }
    }

    b.finalize_connected()
}

/// Shared deck builder for one level (`1F` or `2F`) of [`SectorPreset::ParkingGarage`].
fn build_parking_deck_floor(
    w: i32,
    h: i32,
    floor_idx: i32,
    seed: u32,
    spawn_pads: &[(f32, f32)],
) -> FloorContent {
    let mut fc = FloorContent::default();
    let deck = LotBox::new(0, 0, w, h);

    // Flush the enclosed stairwell core into the North-West corner (0..4, 0..4)
    // so spawn pads along h/2 stay completely clear and there is no dead crevice behind the core.
    let lane_y0 = (h / 2 - 1).clamp(2, (h - 4).max(2));
    let lane_y1 = (lane_y0 + 3).min(h - 1).max(lane_y0 + 1);
    let core_w = 4.min((w - 2).max(2));
    let core_h = 4.min(lane_y0.max(2));
    let core = LotBox::new(0, 0, core_w, core_h);

    // 1. Disjoint surface layout across the parking deck.
    fc.surfaces
        .push(core.polygon_feature(SurfaceFeatureKind::ConcreteWalk, 0, seed + 1));
    fc.surfaces.push(
        LotBox::new(core.x1, 0, w, core.y1).polygon_feature(
            SurfaceFeatureKind::StainedConcreteFloor,
            0,
            seed + 2,
        ),
    );
    if core.y1 < lane_y0 {
        fc.surfaces.push(
            LotBox::new(0, core.y1, w, lane_y0).polygon_feature(
                SurfaceFeatureKind::StainedConcreteFloor,
                0,
                seed + 4,
            ),
        );
    }
    fc.surfaces.push(
        LotBox::new(0, lane_y0, w, lane_y1).polygon_feature(
            SurfaceFeatureKind::AsphaltRoad,
            0,
            seed + 5,
        ),
    );
    if lane_y1 < h {
        fc.surfaces.push(
            LotBox::new(0, lane_y1, w, h).polygon_feature(
                SurfaceFeatureKind::StainedConcreteFloor,
                0,
                seed + 6,
            ),
        );
    }

    // 2. Perimeter concrete structure + aligned stairwell core + fire door.
    let mut d = FloorDraft::new(&mut fc.wall_edges, &mut fc.props, &mut fc.surfaces, spawn_pads, w, h);
    let win_step = if floor_idx > 0 { 4 } else { 0 };
    d.enclose_rect(deck, MaterialClass::ReinforcedConcrete, win_step, None);

    // Entry/exit portals at West and East ramp thresholds for connectivity and egress.
    d.upsert(
        0,
        (lane_y0 + 1).min(h - 1),
        EdgeSide::West,
        WallEdgeKind::DoorOpen,
        MaterialClass::SheetSteel,
    );
    d.upsert(
        w,
        (lane_y0 + 1).min(h - 1),
        EdgeSide::West,
        WallEdgeKind::DoorOpen,
        MaterialClass::SheetSteel,
    );

    // Enclose stairwell core with steel fire door opening South toward the drive lane.
    d.h_partition(core.y1, core.x0, core.x1, &[core.x1 - 2], CONCRETE_PART);
    d.v_partition(core.x1, core.y0, core.y1, &[], CONCRETE_PART);

    // Attendant booth on 1F flush in the South-West corner away from spawn pads.
    if floor_idx == 0 && w >= 18 && lane_y1 + 3 <= h {
        let booth = LotBox::new(0, h - 3, 4, h);
        d.h_partition(
            booth.y0,
            booth.x0,
            booth.x1,
            &[1],
            PartitionStyle::glass(true, MaterialClass::SheetSteel),
        );
        d.v_partition(
            booth.x1,
            booth.y0,
            booth.y1,
            &[],
            PartitionStyle::glass(true, MaterialClass::SheetSteel),
        );
        let _ = d.try_place(PlaceSpec::at(PropKind::Desk, 0, h - 1), seed + 10);
        let _ = d.try_place(PlaceSpec::at(PropKind::IndoorTrashCan, 3, h - 1), seed + 11);
    }

    // 3. Aligned SwitchbackStairwell directly inside the stairwell core on every floor!
    let (sx, sy) = if core_w >= 3 && core_h >= 3 { (1, 1) } else { (0, 0) };
    let stair = make_prop(PropKind::SwitchbackStairwell, sx, sy, 0, None, seed + 12);
    let _ = d.try_place_prop(stair);

    // 4. Structural reinforced-concrete pillars along the drive-lane shoulders (PR 6 cover).
    let pillar_xs: [i32; 4] = [5, w / 2 - 1, w - 6, w - 3];
    for (idx, px) in pillar_xs.into_iter().enumerate() {
        if px > core.x1 && px < w - 1 {
            let _ = d.try_place(
                PlaceSpec::at(PropKind::StructuralPillar, px, (lane_y0 - 1).max(1)),
                seed + 20 + idx as u32,
            );
            let _ = d.try_place(
                PlaceSpec::at(PropKind::StructuralPillar, px, lane_y1),
                seed + 30 + idx as u32,
            );
        }
    }

    // 5. Orthogonally parked vehicles in South and North stalls + ramp Jersey barriers.
    let north_vehicle_slots = [
        (PropKind::Car, 6, 1, 0),
        (PropKind::UtilityVan, (w / 2).max(10), 1, 180),
        (PropKind::Car, (w - 4).max(14), 1, 0),
    ];
    for (idx, (kind, vx, vy, rot)) in north_vehicle_slots.into_iter().enumerate() {
        if vy + 5 <= lane_y0 {
            let _ = d.try_place(PlaceSpec::rot(kind, vx, vy, rot), seed + 40 + idx as u32);
        } else if vx + 5 < w {
            // Parallel park when deck depth is compact (e.g., 14m test grid).
            let _ = d.try_place(
                PlaceSpec::rot(kind, vx, 1, 90),
                seed + 40 + idx as u32,
            );
        }
    }

    let south_stalls_y = lane_y1 + 1;
    if south_stalls_y + 2 < h {
        let _ = d.try_place(
            PlaceSpec::rot(PropKind::PickupTruck, (w / 2 - 4).max(6), south_stalls_y, 90),
            seed + 50,
        );
        let _ = d.try_place(
            PlaceSpec::rot(PropKind::Car, (w - 6).max(12), south_stalls_y, 270),
            seed + 51,
        );
    }

    // Ramp divider Jersey barriers, electrical junction box, switchgear & fire extinguishers.
    let infra_specs = [
        PlaceSpec::rot(PropKind::JerseyBarrier, (w - 4).max(12), lane_y0, 0),
        PlaceSpec::rot(PropKind::WiringJunctionBox, 4, 1, 90),
        PlaceSpec::rot(PropKind::ElectricalSwitchgear, (w - 3).max(10), 0, 180),
        PlaceSpec::at(PropKind::FireExtinguisher, 4, 3),
        PlaceSpec::at(PropKind::SecurityCameraMast, (w / 2).max(7), 0),
        PlaceSpec::at(PropKind::TrashCan, (w - 2).max(10), h - 2),
    ];
    d.place_batch(seed + 60, &infra_specs);

    trim_obstacles_until_connected(w, h, &fc.wall_edges, &mut fc.props, &mut fc.surfaces, None);
    fc
}

/// Generates [`SectorPreset::ParkingGarage`] (`1F · Main Deck` + `2F · Upper Deck`) with an
/// aligned [`PropKind::SwitchbackStairwell`] core across both levels.
#[must_use]
pub fn generate_parking_garage(width: i32, height: i32, seed: i64) -> ProceduralSector {
    let (w, h) = clamp_sector_dims(width, height);
    let s = (seed as u64 & 0xffff_ffff) as u32;
    let spawn_pads = default_spawn_pads(w, h);

    let mut f1 = build_parking_deck_floor(w, h, 0, s, &spawn_pads);
    let mut f2 = build_parking_deck_floor(w, h, 1, s + 500, &spawn_pads);
    prune_occluded_surfaces(&mut f1.surfaces, w, h);
    prune_occluded_surfaces(&mut f2.surfaces, w, h);

    let mut sec = ProceduralSector {
        wall_edges: f1.wall_edges,
        props: f1.props,
        surfaces: f1.surfaces,
        floors: Vec::new(),
        active_floor: 0,
        faraday_zones: Vec::new(),
        surveillance_nodes: Vec::new(),
    };
    attach_floor_levels(
        &mut sec,
        "1F · Parking Deck",
        vec![MapFloorLevel {
            floor_index: 1,
            label: "2F · Upper Parking Deck".to_string(),
            elevation_cm: 340,
            wall_edges: f2.wall_edges,
            props: f2.props,
            surfaces: f2.surfaces,
            ..Default::default()
        }],
    );
    sec
}
