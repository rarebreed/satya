//! # *Awakened* 2035 Procedural Venue Generators (`map_gen_awakened`)
//!
//! Four scenario-grounded 2035 near-future battlemap generators pairing bespoke 2035 props
//! (`CryoComputeCluster`, `BioServerVat`, `AirGappedTerminal`, `BiometricTurnstile`,
//! `SecurityCameraMast`, `DroneDockPad`, `HvTransformer`, `DieselGenerator`, `BatteryBankWall`,
//! `WaterPurifierKiosk`) and surfaces (`FaradayCopperFloor`, `AntiStaticCleanroomFloor`,
//! `SubstationGrating`, `FloodedAsphalt`) with Faraday shielding and surveillance metadata:
//! - [`SectorPreset::CommunityClinicAnnex`] (*Episode 1: Cold Storage at Guanyin Community Clinic*, `1F` + `B1` vault)
//! - [`SectorPreset::CorporateServerBunker`] (Hardened AI 2.0 cryo-compute hall + biometric mantrap)
//! - [`SectorPreset::SatyangSafehouse`] (Covert copper-mesh shophouse & `B1` SIGINT sanctuary)
//! - [`SectorPreset::BrownoutLogisticsDepot`] (Logistics bay + fenced `500 kV` substation + wet-bulb shelter)

use satya_schema::{
    EdgeSide, MapFaradayZone, MapFloorLevel, MapPropPlacement, MapSurveillanceNode, MapWallEdge,
    MaterialClass, MessageVisibility, PropKind, SurfaceFeatureKind, SurveillanceNodeKind,
    WallEdgeKind,
};

use crate::map_dressing::make_prop;
use crate::map_gen_common::{FloorDraft, PartitionStyle, PlaceSpec, clamp_sector_dims};
use crate::map_gen_residential::{LotBox, trim_floor_props_to_connected};
use crate::map_outdoor_gen::OutdoorBuilder;
use crate::map_surface_queries::prune_occluded_surfaces;
use crate::tactical_map::{ProceduralSector, SectorPreset};

fn push_cands(b: &mut OutdoorBuilder, cands: impl IntoIterator<Item = MapPropPlacement>) {
    let mut d = b.as_floor_draft();
    for cand in cands {
        let _ = d.try_place_prop(cand);
    }
}

fn push_floor_cands(
    edges: &mut Vec<MapWallEdge>,
    props: &mut Vec<MapPropPlacement>,
    spawn_pads: &[(f32, f32)],
    w: i32,
    h: i32,
    cands: impl IntoIterator<Item = MapPropPlacement>,
) {
    let mut dummy_surfaces = Vec::new();
    let mut d = FloorDraft::new(edges, props, &mut dummy_surfaces, spawn_pads, w, h);
    for cand in cands {
        let _ = d.try_place_prop(cand);
    }
}

fn emit_awakened_lot_surroundings(
    b: &mut OutdoorBuilder,
    lot: LotBox,
    has_street: bool,
    west_surface: SurfaceFeatureKind,
    east_surface: SurfaceFeatureKind,
    flooded_corner: bool,
    s: u32,
) {
    let (w, h) = (b.w, b.h);
    if w >= 12 && lot.x0 >= 3 {
        if flooded_corner && lot.h() >= 5 {
            let puddle_x1 = 2.min(lot.x0);
            b.surfaces
                .push(LotBox::new(0, lot.y0, lot.x0, lot.y1 - 2).polygon_feature(
                    west_surface,
                    0,
                    s + 1,
                ));
            b.surfaces.push(
                LotBox::new(0, lot.y1 - 2, puddle_x1, lot.y1).polygon_feature(
                    SurfaceFeatureKind::FloodedAsphalt,
                    0,
                    s + 12,
                ),
            );
            if puddle_x1 < lot.x0 {
                b.surfaces.push(
                    LotBox::new(puddle_x1, lot.y1 - 2, lot.x0, lot.y1).polygon_feature(
                        west_surface,
                        0,
                        s + 13,
                    ),
                );
            }
        } else {
            b.surfaces
                .push(LotBox::new(0, lot.y0, lot.x0, lot.y1).polygon_feature(
                    west_surface,
                    0,
                    s + 1,
                ));
        }
    }
    if w >= 12 && lot.x1 + 3 <= w {
        b.surfaces
            .push(LotBox::new(lot.x1, lot.y0, w, lot.y1).polygon_feature(east_surface, 0, s + 2));
    }
    if has_street {
        b.surfaces.push(
            LotBox::new(0, lot.y1, w, (lot.y1 + 1).min(h)).polygon_feature(
                SurfaceFeatureKind::ConcreteWalk,
                0,
                s + 3,
            ),
        );
        if lot.y1 + 2 <= h {
            b.surfaces
                .push(LotBox::new(0, lot.y1 + 1, w, h).polygon_feature(
                    SurfaceFeatureKind::AsphaltRoad,
                    0,
                    s + 4,
                ));
        }
    }
}

fn make_surveillance_node(
    node_id: &str,
    label: &str,
    node_kind_code: SurveillanceNodeKind,
    floor_index: i32,
    pos_cm: (i32, i32),
    cone: (i32, i32, i32),
    visibility: MessageVisibility,
) -> MapSurveillanceNode {
    MapSurveillanceNode {
        node_id: node_id.to_string(),
        label: label.to_string(),
        node_kind_code,
        floor_index,
        x_cm: pos_cm.0,
        y_cm: pos_cm.1,
        facing_deg: cone.0,
        fov_deg: cone.1,
        range_cm: cone.2,
        powered: true,
        visibility,
    }
}

fn safe_interior_lot(w: i32, h: i32, has_south_street: bool) -> LotBox {
    let lx0 = if w >= 16 {
        4
    } else if w >= 12 {
        3
    } else {
        1
    };
    let lx1 = w - lx0;
    let ly0 = if h >= 14 { 2 } else { 1 };
    let ly1 = if has_south_street && h >= 14 {
        h - 4
    } else {
        h - 1
    };
    LotBox::new(lx0, ly0, lx1.max(lx0 + 4), ly1.max(ly0 + 4))
}

fn furnish_clinic_pharmacy_and_restroom(
    b: &mut OutdoorBuilder,
    pharm: LotBox,
    bath: Option<LotBox>,
    s: u32,
) {
    let mut d = b.as_floor_draft();
    d.place_batch(
        s + 100,
        &[
            PlaceSpec::len(PropKind::MedicalCounter, pharm.x0 + 1, pharm.y0, 0, 2),
            PlaceSpec::at(PropKind::Fridge, pharm.x1 - 1, pharm.y0),
            PlaceSpec::rot(PropKind::SteelShelving, pharm.x1 - 1, pharm.y0 + 2, 90),
            PlaceSpec::at(PropKind::LabBench, pharm.x0 + 1, pharm.y0 + 3),
            PlaceSpec::at(PropKind::DeskClutter, pharm.x0 + 1, pharm.y0 + 3),
            PlaceSpec::at(PropKind::FilingCabinet, pharm.x0, pharm.y1 - 1),
            PlaceSpec::at(PropKind::BiohazardBin, pharm.x1 - 1, pharm.y1 - 1),
            PlaceSpec::at(PropKind::IndoorTrashCan, pharm.x0 + 1, pharm.y1 - 2),
        ],
    );
    if let Some(br) = bath {
        d.place_batch(
            s + 110,
            &[
                PlaceSpec::at(PropKind::Toilet, br.x0, br.y0),
                PlaceSpec::rot(PropKind::BathroomSink, br.x0, br.y1 - 1, 90),
                PlaceSpec::at(PropKind::BathroomTrashCan, br.x1 - 1, br.y0),
            ],
        );
    }
}

#[derive(Clone, Copy)]
struct ClinicLayout {
    lot: LotBox,
    split_x: i32,
    front_door_x: i32,
    lobby_top_y: i32,
    has_pharm: bool,
    portal_x: i32,
    portal_y: i32,
}

fn furnish_clinic_intake_lobby(b: &mut OutdoorBuilder, layout: ClinicLayout, s: u32) {
    let ClinicLayout {
        lot,
        split_x,
        front_door_x,
        lobby_top_y,
        has_pharm,
        ..
    } = layout;
    let lobby_w = split_x - lot.x0;
    let lobby_h = lot.y1 - lobby_top_y;
    let mut d = b.as_floor_draft();
    let _ = d.place_first(
        s + 120,
        &[
            PlaceSpec::at(PropKind::NurseStation, lot.x0 + 1, lot.y1 - 4),
            PlaceSpec::at(PropKind::NurseStation, lot.x0 + 1, lot.y1 - 3),
        ],
    );
    d.place_batch(
        s + 122,
        &[
            PlaceSpec::at(PropKind::DeskClutter, lot.x0 + 2, lot.y1 - 4),
            PlaceSpec::at(PropKind::BiometricTurnstile, front_door_x + 1, lot.y1 - 1),
            PlaceSpec::at(PropKind::WaterPurifierKiosk, split_x - 1, lot.y1 - 1),
            PlaceSpec::at(PropKind::WaterCooler, split_x - 2, lot.y0 + 4),
            PlaceSpec::at(PropKind::FireExtinguisher, split_x - 1, lot.y0 + 3),
            PlaceSpec::rot(PropKind::FilingCabinet, lot.x0, lot.y1 - 4, 270),
            PlaceSpec::at(PropKind::IndoorTrashCan, lot.x0, lot.y1 - 1),
            PlaceSpec::at(PropKind::Planter, front_door_x - 1, lot.y1 - 1),
            PlaceSpec::at(PropKind::Planter, split_x - 1, lot.y1 - 2),
        ],
    );
    if !has_pharm {
        d.place_batch(
            s + 131,
            &[
                PlaceSpec::at(PropKind::Desk, lot.x0 + 1, lot.y0),
                PlaceSpec::at(PropKind::DeskClutter, lot.x0 + 1, lot.y0),
                PlaceSpec::rot(PropKind::SteelShelving, lot.x0, lot.y0 + 2, 270),
                PlaceSpec::at(PropKind::Fridge, lot.x0 + 3, lot.y0),
                PlaceSpec::len(PropKind::MedicalCounter, lot.x0 + 4, lot.y0, 0, 2),
            ],
        );
    }

    let lounge_x = lot.x0 + (lobby_w / 2).max(3);
    let lounge_y = (lobby_top_y + 1).max(lot.y0 + 4);
    d.place_batch(
        s + 140,
        &[
            PlaceSpec::at(PropKind::Rug, (lounge_x - 1).max(lot.x0 + 1), lounge_y),
            PlaceSpec::rot(PropKind::Sofa, split_x - 1, lounge_y, 90),
            PlaceSpec::rot(PropKind::CoffeeTable, lounge_x, lounge_y + 1, 90),
            PlaceSpec::rot(
                PropKind::Loveseat,
                lounge_x,
                (lot.y1 - 3).max(lounge_y + 3),
                180,
            ),
            PlaceSpec::rot(PropKind::ReclinerChair, lot.x0, lot.y0 + 2, 90),
            PlaceSpec::at(PropKind::ReclinerChair, lounge_x - 1, lounge_y + 2),
            PlaceSpec::at(PropKind::StandingLamp, split_x - 1, lot.y1 - 3),
            PlaceSpec::at(PropKind::LinenCloset, split_x - 1, lot.y0),
        ],
    );
    if lobby_w >= 11 && lobby_h >= 8 {
        d.place_batch(
            s + 148,
            &[
                PlaceSpec::rot(PropKind::TvStand, split_x - 3, lot.y1 - 1, 180),
                PlaceSpec::at(PropKind::Sofa, lounge_x - 2, lounge_y + 3),
                PlaceSpec::at(PropKind::CoffeeTable, lounge_x - 1, lounge_y + 5),
                PlaceSpec::rot(PropKind::Armchair, lounge_x - 3, lounge_y + 3, 90),
                PlaceSpec::rot(PropKind::Armchair, lounge_x - 3, lounge_y + 5, 90),
                PlaceSpec::rot(PropKind::Desk, lot.x0 + 4, lot.y1 - 1, 180),
                PlaceSpec::at(PropKind::DeskClutter, lot.x0 + 4, lot.y1 - 1),
                PlaceSpec::len(PropKind::RunnerRug, split_x - 3, lot.y0 + 1, 0, 2),
                PlaceSpec::at(PropKind::SteelShelving, lot.x0 + 7, lot.y0),
            ],
        );
    }
}

fn furnish_clinic_east_wards(
    b: &mut OutdoorBuilder,
    lot: LotBox,
    split_x: i32,
    split_y: i32,
    diag_x: Option<i32>,
    s: u32,
) {
    // NE Trauma & Urgent Care Ward (split_x..lot.x1, lot.y0..split_y).
    let mut ne_props = Vec::new();
    let bay_start_x = (split_x + 4).min(lot.x1 - 3);
    let bay_end_x = (lot.x1 - 2).max(bay_start_x);
    let mut bx = bay_start_x;
    let mut idx = 0_u32;
    while bx <= bay_end_x {
        let bed_kind = match idx % 3 {
            0 => PropKind::HospitalBed,
            1 => PropKind::Gurney,
            _ => PropKind::SurgicalTable,
        };
        let rot = if bed_kind == PropKind::Gurney { 0 } else { 90 };
        ne_props.push(make_prop(
            bed_kind,
            bx,
            lot.y0,
            rot,
            None,
            s + 170 + idx * 4,
        ));
        if bx + 1 < lot.x1 - 1 {
            ne_props.push(make_prop(
                PropKind::TelemetryMonitor,
                bx + 1,
                lot.y0,
                0,
                None,
                s + 171 + idx * 4,
            ));
        }
        if bx + 2 < lot.x1 - 2 {
            ne_props.push(make_prop(
                PropKind::PrivacyCurtain,
                bx + 2,
                lot.y0 + 1,
                90,
                Some(2),
                s + 172 + idx * 4,
            ));
        }
        bx += 4;
        idx += 1;
    }

    ne_props.extend([
        make_prop(
            PropKind::HospitalBed,
            lot.x1 - 2,
            split_y - 3,
            90,
            None,
            s + 190,
        ),
        make_prop(
            PropKind::TelemetryMonitor,
            lot.x1 - 1,
            split_y - 4,
            0,
            None,
            s + 191,
        ),
        make_prop(
            PropKind::MedicalCounter,
            split_x + 1,
            split_y - 1,
            180,
            Some(2),
            s + 192,
        ),
        make_prop(
            PropKind::LinenCart,
            lot.x1 - 3,
            split_y - 1,
            180,
            None,
            s + 193,
        ),
        make_prop(
            PropKind::BiohazardBin,
            split_x + 3,
            split_y - 1,
            0,
            None,
            s + 194,
        ),
        make_prop(
            PropKind::IndoorTrashCan,
            lot.x1 - 1,
            split_y - 1,
            0,
            None,
            s + 195,
        ),
        make_prop(
            PropKind::FireExtinguisher,
            split_x,
            split_y - 1,
            0,
            None,
            s + 196,
        ),
        make_prop(
            PropKind::SteelShelving,
            lot.x1 - 2,
            lot.y0,
            0,
            None,
            s + 197,
        ),
    ]);
    if lot.x1 - split_x >= 10 && split_y - lot.y0 >= 8 {
        let mid_x = split_x + (lot.x1 - split_x) / 2;
        let mid_y = lot.y0 + (split_y - lot.y0) / 2;
        ne_props.extend([
            make_prop(PropKind::SurgicalTable, mid_x - 1, mid_y, 0, None, s + 200),
            make_prop(
                PropKind::TelemetryMonitor,
                mid_x + 1,
                mid_y,
                0,
                None,
                s + 201,
            ),
            make_prop(PropKind::LinenCart, mid_x - 1, mid_y + 2, 0, None, s + 202),
            make_prop(PropKind::Desk, split_x, lot.y0 + 3, 270, None, s + 203),
            make_prop(PropKind::DeskClutter, split_x, lot.y0 + 3, 0, None, s + 204),
            make_prop(
                PropKind::MedicalCounter,
                lot.x1 - 4,
                lot.y0 + 4,
                90,
                Some(2),
                s + 205,
            ),
        ]);
    }
    push_cands(b, ne_props);

    // SE Recovery Ward & Diagnostics Suite (split_x..lot.x1, split_y..lot.y1).
    let mut se_props = Vec::new();
    if let Some(dx) = diag_x {
        // Recovery / Cot Ward (split_x..dx)
        se_props.extend([
            make_prop(PropKind::Cot, split_x + 1, split_y, 0, None, s + 210),
            make_prop(
                PropKind::PrivacyCurtain,
                split_x + 2,
                split_y + 1,
                90,
                Some(2),
                s + 211,
            ),
            make_prop(PropKind::Cot, split_x + 4, split_y, 0, None, s + 212),
            make_prop(
                PropKind::TelemetryMonitor,
                split_x + 5,
                split_y,
                0,
                None,
                s + 213,
            ),
            make_prop(
                PropKind::HospitalBed,
                split_x + 1,
                lot.y1 - 2,
                270,
                None,
                s + 214,
            ),
            make_prop(
                PropKind::TelemetryMonitor,
                split_x + 2,
                lot.y1 - 1,
                0,
                None,
                s + 215,
            ),
            make_prop(
                PropKind::ReclinerChair,
                split_x + 3,
                lot.y1 - 1,
                180,
                None,
                s + 216,
            ),
            make_prop(PropKind::ReclinerChair, dx - 2, split_y, 0, None, s + 217),
            make_prop(
                PropKind::MedicalCounter,
                dx - 3,
                lot.y1 - 1,
                180,
                Some(2),
                s + 218,
            ),
            make_prop(
                PropKind::LinenCart,
                split_x + 1,
                split_y + 3,
                0,
                None,
                s + 219,
            ),
            make_prop(PropKind::BiohazardBin, dx - 1, lot.y1 - 1, 0, None, s + 220),
            make_prop(PropKind::WaterCooler, split_x, lot.y1 - 1, 0, None, s + 221),
        ]);
        // Diagnostics & Lab Suite (dx..lot.x1)
        se_props.extend([
            make_prop(
                PropKind::ImagingScanner,
                lot.x1 - 3,
                split_y + 1,
                0,
                None,
                s + 230,
            ),
            make_prop(PropKind::FumeHood, dx + 1, split_y, 0, None, s + 231),
            make_prop(
                PropKind::LabBench,
                dx + 1,
                lot.y1 - 1,
                180,
                Some(2),
                s + 232,
            ),
            make_prop(PropKind::DeskClutter, dx + 1, lot.y1 - 1, 0, None, s + 233),
            make_prop(
                PropKind::AirGappedTerminal,
                dx + 4,
                lot.y1 - 1,
                180,
                None,
                s + 234,
            ),
            make_prop(
                PropKind::SteelShelving,
                lot.x1 - 1,
                split_y + 4,
                90,
                None,
                s + 235,
            ),
            make_prop(
                PropKind::MedicalCounter,
                lot.x1 - 3,
                lot.y1 - 1,
                180,
                Some(2),
                s + 236,
            ),
            make_prop(
                PropKind::BiohazardBin,
                lot.x1 - 1,
                lot.y1 - 1,
                0,
                None,
                s + 237,
            ),
            make_prop(PropKind::IndoorTrashCan, dx, split_y, 0, None, s + 238),
        ]);
    } else {
        se_props.extend([
            make_prop(PropKind::Cot, split_x + 1, split_y + 1, 0, None, s + 240),
            make_prop(
                PropKind::PrivacyCurtain,
                split_x + 2,
                split_y + 1,
                90,
                Some(2),
                s + 241,
            ),
            make_prop(
                PropKind::HospitalBed,
                lot.x1 - 2,
                split_y + 1,
                90,
                None,
                s + 242,
            ),
            make_prop(
                PropKind::TelemetryMonitor,
                lot.x1 - 1,
                split_y,
                0,
                None,
                s + 243,
            ),
            make_prop(
                PropKind::MedicalCounter,
                lot.x1 - 3,
                lot.y1 - 1,
                180,
                Some(2),
                s + 244,
            ),
            make_prop(
                PropKind::LabBench,
                split_x + 1,
                lot.y1 - 1,
                180,
                None,
                s + 245,
            ),
            make_prop(
                PropKind::DeskClutter,
                split_x + 1,
                lot.y1 - 1,
                0,
                None,
                s + 246,
            ),
            make_prop(
                PropKind::LinenCart,
                split_x + 3,
                lot.y1 - 1,
                180,
                None,
                s + 247,
            ),
            make_prop(
                PropKind::ReclinerChair,
                lot.x1 - 4,
                lot.y1 - 1,
                180,
                None,
                s + 248,
            ),
            make_prop(
                PropKind::BiohazardBin,
                lot.x1 - 1,
                lot.y1 - 1,
                0,
                None,
                s + 249,
            ),
            make_prop(
                PropKind::SteelShelving,
                split_x + 4,
                split_y,
                0,
                None,
                s + 250,
            ),
        ]);
    }
    push_cands(b, se_props);
}

fn furnish_clinic_exterior(
    b: &mut OutdoorBuilder,
    w: i32,
    h: i32,
    lot: LotBox,
    front_door_x: i32,
    has_street: bool,
) {
    if w >= 12 && lot.x0 >= 3 {
        let alley_x = 110.min(lot.x0 * 100 - 80).max(70);
        let _ = b.try_place_cm(
            PropKind::Dumpster,
            alley_x,
            lot.y0 * 100 + 300,
            90,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::DrumCluster,
            alley_x,
            lot.y0 * 100 + 120,
            0,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::GarbagePile,
            alley_x,
            lot.y1 * 100 - 280,
            90,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::WoodCrate,
            alley_x,
            lot.y1 * 100 - 120,
            15,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::StreetDebris,
            160,
            lot.y1 * 100 - 110,
            15,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::SecurityCameraMast,
            70,
            lot.y1 * 100 - 70,
            0,
            None,
            true,
        );
    }
    if w >= 12 && lot.x1 + 3 <= w {
        let pad_x = (lot.x1 * 100 + 200).min(w * 100 - 100);
        let _ = b.try_place_cm(
            PropKind::AcUnit,
            lot.x1 * 100 + 100,
            lot.y0 * 100 + 520,
            0,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::AcUnit,
            lot.x1 * 100 + 100,
            lot.y0 * 100 + 660,
            0,
            None,
            true,
        );
        if !b.try_place_cm(
            PropKind::DieselGenerator,
            pad_x,
            lot.y0 * 100 + 260,
            90,
            None,
            true,
        ) {
            let _ = b.try_place_cm(
                PropKind::DieselGenerator,
                pad_x,
                lot.y1 * 100 - 220,
                90,
                None,
                true,
            );
        }
        let _ = b.try_place_cm(
            PropKind::BatteryBankWall,
            lot.x1 * 100 + 100,
            lot.y1 * 100 - 200,
            90,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::DrumCluster,
            pad_x,
            lot.y1 * 100 - 90,
            0,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::SecurityCameraMast,
            (w * 100 - 70).max(pad_x),
            lot.y1 * 100 - 70,
            0,
            None,
            true,
        );
    }
    if has_street {
        let walk_y = lot.y1 * 100 + 50;
        let _ = b.try_place_cm(
            PropKind::JerseyBarrier,
            (front_door_x - 2).max(1) * 100 + 50,
            walk_y,
            0,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::WaterPurifierKiosk,
            (front_door_x + 2).min(w - 2) * 100 + 50,
            walk_y,
            0,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::ParkBench,
            (front_door_x + 5).min(lot.x1 - 1) * 100,
            walk_y,
            0,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::Planter,
            (lot.x0 * 100 + 80).min((front_door_x - 4) * 100),
            walk_y,
            0,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::TrashCan,
            (front_door_x + 7).min(lot.x1) * 100 + 50,
            walk_y,
            0,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::SecurityCameraMast,
            lot.x0 * 100 + 50,
            walk_y,
            0,
            None,
            true,
        );
        if lot.y1 + 2 <= h {
            let road_y = (lot.y1 + 2).min(h - 1) * 100;
            let _ = b.try_place_cm(
                PropKind::UtilityVan,
                (lot.x1 - 3).max(4) * 100 + 50,
                road_y,
                90,
                None,
                true,
            );
            if w >= 26 {
                let _ = b.try_place_cm(
                    PropKind::Car,
                    (lot.x0 + 2) * 100 + 50,
                    road_y,
                    270,
                    None,
                    true,
                );
            }
        }
    }
}

fn build_clinic_b1_vault_floor(
    w: i32,
    h: i32,
    layout: ClinicLayout,
    spawn_pads: &[(f32, f32)],
    s: u32,
) -> (MapFloorLevel, MapFaradayZone) {
    let ClinicLayout {
        lot,
        split_x,
        portal_x,
        portal_y,
        ..
    } = layout;
    let mut b1_edges = Vec::new();
    let mut b1_props = vec![
        make_prop(
            PropKind::Stairwell,
            portal_x.max(lot.x0),
            portal_y,
            0,
            None,
            s + 40,
        ),
        make_prop(
            PropKind::ServiceElevator,
            split_x.min(lot.x1 - 3),
            lot.y0,
            0,
            None,
            s + 41,
        ),
    ];
    let portal_count = b1_props.len();
    let mut b1_surfaces = vec![
        LotBox::new(lot.x0, lot.y0, split_x, lot.y1).polygon_feature(
            SurfaceFeatureKind::AntiStaticCleanroomFloor,
            0,
            s + 50,
        ),
        LotBox::new(split_x, lot.y0, lot.x1, lot.y1).polygon_feature(
            SurfaceFeatureKind::FaradayCopperFloor,
            0,
            s + 51,
        ),
    ];
    {
        let mut d = FloorDraft::new(
            &mut b1_edges,
            &mut b1_props,
            &mut b1_surfaces,
            spawn_pads,
            w,
            h,
        );
        d.enclose_rect(lot, MaterialClass::ReinforcedConcrete, 0, None);
        d.v_partition(
            split_x,
            lot.y0,
            lot.y1,
            &[lot.y0 + lot.h() / 2],
            PartitionStyle::solid(MaterialClass::ArmorSteel, false, MaterialClass::SheetSteel),
        );
        d.place_batch(
            s + 42,
            &[
                PlaceSpec::at(PropKind::DieselGenerator, lot.x0, lot.y1 - 1),
                PlaceSpec::len(PropKind::BatteryBankWall, lot.x0, lot.y0 + 1, 270, 2),
                PlaceSpec::at(PropKind::AirCompressor, lot.x0 + 3, lot.y1 - 1),
                PlaceSpec::at(PropKind::FumeHood, lot.x0 + 2, lot.y0),
                PlaceSpec::at(PropKind::Fridge, lot.x0 + 5, lot.y0),
                PlaceSpec::at(PropKind::SteelShelving, lot.x0 + 2, lot.y0 + 3),
                PlaceSpec::len(PropKind::LabBench, lot.x0 + 2, lot.y1 - 3, 0, 2),
                PlaceSpec::at(PropKind::DeskClutter, lot.x0 + 2, lot.y1 - 3),
                PlaceSpec::at(PropKind::HazardSpill, split_x - 2, lot.y1 - 2),
                PlaceSpec::at(PropKind::DrumCluster, lot.x0 + 1, lot.y0 + 6),
                PlaceSpec::at(PropKind::WoodCrate, lot.x0 + 5, lot.y1 - 1),
                PlaceSpec::at(PropKind::FireExtinguisher, split_x - 1, lot.y0 + 4),
                PlaceSpec::at(PropKind::IndoorTrashCan, split_x - 1, lot.y1 - 1),
            ],
        );
        d.place_batch(
            s + 60,
            &[
                PlaceSpec::at(PropKind::CryoComputeCluster, lot.x1 - 2, lot.y0 + 1),
                PlaceSpec::at(PropKind::BioServerVat, lot.x1 - 1, lot.y1 - 2),
                PlaceSpec::rot(PropKind::AirGappedTerminal, split_x + 1, lot.y1 - 1, 180),
                PlaceSpec::len(PropKind::BatteryBankWall, split_x + 1, lot.y0 + 3, 270, 2),
                PlaceSpec::len(PropKind::ServerRack, lot.x1 - 1, lot.y0 + 4, 90, 2),
                PlaceSpec::rot(PropKind::LabBench, split_x + 4, lot.y1 - 1, 180),
                PlaceSpec::at(PropKind::DeskClutter, split_x + 4, lot.y1 - 1),
                PlaceSpec::at(PropKind::FireExtinguisher, split_x, lot.y1 - 1),
            ],
        );
        if lot.w() >= 20 && lot.h() >= 16 {
            d.place_batch(
                s + 70,
                &[
                    PlaceSpec::at(PropKind::SteelShelving, lot.x0 + 6, lot.y0 + 3),
                    PlaceSpec::at(PropKind::SteelShelving, lot.x0 + 2, lot.y0 + 9),
                    PlaceSpec::len(PropKind::LabBench, lot.x0 + 7, lot.y0 + 9, 0, 2),
                    PlaceSpec::at(PropKind::DeskClutter, lot.x0 + 7, lot.y0 + 9),
                    PlaceSpec::at(PropKind::CryoComputeCluster, split_x + 5, lot.y0 + 1),
                    PlaceSpec::at(PropKind::CryoComputeCluster, split_x + 5, lot.y0 + 5),
                    PlaceSpec::at(PropKind::CryoComputeCluster, lot.x1 - 4, lot.y0 + 5),
                    PlaceSpec::at(PropKind::BioServerVat, split_x + 3, lot.y0 + 8),
                    PlaceSpec::at(PropKind::BioServerVat, split_x + 6, lot.y0 + 8),
                    PlaceSpec::at(PropKind::BioServerVat, lot.x1 - 4, lot.y0 + 8),
                    PlaceSpec::at(PropKind::BioServerVat, lot.x1 - 2, lot.y0 + 11),
                    PlaceSpec::rot(PropKind::AirGappedTerminal, lot.x1 - 3, lot.y1 - 1, 180),
                    PlaceSpec::len(PropKind::ServerRack, lot.x1 - 1, lot.y0 + 8, 90, 2),
                    PlaceSpec::at(PropKind::SteelShelving, split_x + 2, lot.y0 + 12),
                    PlaceSpec::rot(PropKind::Desk, lot.x0 + 6, lot.y1 - 1, 180),
                    PlaceSpec::at(PropKind::DeskClutter, lot.x0 + 6, lot.y1 - 1),
                ],
            );
        }
    }
    if b1_props.len() > portal_count {
        trim_floor_props_to_connected(w, h, lot, &b1_edges, &mut b1_props);
    }
    prune_occluded_surfaces(&mut b1_surfaces, w, h);
    let floor = MapFloorLevel {
        floor_index: -1,
        label: "B1 · Cold Storage Vault".to_string(),
        elevation_cm: -320,
        wall_edges: b1_edges,
        props: b1_props,
        surfaces: b1_surfaces,
        ground_floor_override: Some("faraday_copper_mesh".to_string()),
        ground_tint_rgb: None,
    };
    let faraday = MapFaradayZone {
        zone_id: "faraday-clinic-b1-vault".to_string(),
        label: "B1 Cryogenic Seed Vault (Reinforced Faraday Bay)".to_string(),
        floor_index: -1,
        x0_cm: split_x * 100,
        y0_cm: lot.y0 * 100,
        x1_cm: lot.x1 * 100,
        y1_cm: lot.y1 * 100,
        attenuation_db: 90,
        forces_severed_faraday_reflex: true,
    };
    (floor, faraday)
}

fn generate_community_clinic_annex(w: i32, h: i32, seed: i64) -> ProceduralSector {
    let mut b = OutdoorBuilder::new(w, h, seed);
    let has_street = h >= 14;
    let lot = safe_interior_lot(w, h, has_street);
    let s = (b.rng.next() & 0xffff_ffff) as u32;
    emit_awakened_lot_surroundings(
        &mut b,
        lot,
        has_street,
        SurfaceFeatureKind::BrickPaverWalk,
        SurfaceFeatureKind::StainedConcreteFloor,
        true,
        s,
    );

    let split_x = lot.x0 + lot.w() / 2;
    let split_y = lot.y0 + lot.h() / 2;
    let has_two_wings = lot.w() >= 10 && lot.h() >= 7;
    let portal_x = if has_two_wings { split_x - 2 } else { lot.x0 };
    let portal_y = lot.y0;
    let front_door_x = lot.x0 + (lot.w() / 4).max(1);

    let pharm_box = (has_two_wings && split_x - lot.x0 >= 9 && lot.h() >= 14).then(|| {
        let pw = ((split_x - lot.x0) / 2)
            .clamp(4, 6)
            .min(portal_x - 1 - lot.x0);
        let ph = (lot.h() / 3).clamp(4, 6);
        LotBox::new(lot.x0, lot.y0, lot.x0 + pw, lot.y0 + ph)
    });
    let bath_box = pharm_box.and_then(|p| {
        (p.y1 + 5 <= lot.y1 && p.w() >= 4).then(|| LotBox::new(lot.x0, p.y1, lot.x0 + 3, p.y1 + 3))
    });
    let diag_x = (has_two_wings && lot.x1 - split_x >= 10 && lot.y1 - split_y >= 8)
        .then(|| split_x + (lot.x1 - split_x) / 2);

    if has_two_wings {
        if let Some(pharm) = pharm_box {
            b.surfaces.push(pharm.polygon_feature(
                SurfaceFeatureKind::ClinicalVinylFloor,
                0,
                s + 5,
            ));
            b.surfaces.push(
                LotBox::new(pharm.x1, lot.y0, split_x, pharm.y1).polygon_feature(
                    SurfaceFeatureKind::TerrazzoFloor,
                    0,
                    s + 7,
                ),
            );
            let lobby_top_y = if let Some(bath) = bath_box {
                b.surfaces.push(bath.polygon_feature(
                    SurfaceFeatureKind::CeramicTileFloor,
                    0,
                    s + 8,
                ));
                b.surfaces.push(
                    LotBox::new(bath.x1, pharm.y1, split_x, bath.y1).polygon_feature(
                        SurfaceFeatureKind::TerrazzoFloor,
                        0,
                        s + 9,
                    ),
                );
                bath.y1
            } else {
                pharm.y1
            };
            b.surfaces.push(
                LotBox::new(lot.x0, lobby_top_y, split_x, lot.y1).polygon_feature(
                    SurfaceFeatureKind::TerrazzoFloor,
                    0,
                    s + 13,
                ),
            );
        } else {
            b.surfaces.push(
                LotBox::new(lot.x0, lot.y0, split_x, lot.y1).polygon_feature(
                    SurfaceFeatureKind::TerrazzoFloor,
                    0,
                    s + 5,
                ),
            );
        }
        b.surfaces.push(
            LotBox::new(split_x, lot.y0, lot.x1, lot.y1).polygon_feature(
                SurfaceFeatureKind::ClinicalVinylFloor,
                0,
                s + 6,
            ),
        );
    } else {
        b.surfaces
            .push(lot.polygon_feature(SurfaceFeatureKind::ClinicalVinylFloor, 0, s + 6));
    }

    {
        let mut d = b.as_floor_draft();
        let drywall_open =
            PartitionStyle::solid(MaterialClass::Drywall, true, MaterialClass::SheetSteel);
        let drywall_closed =
            PartitionStyle::solid(MaterialClass::Drywall, false, MaterialClass::SheetSteel);
        d.enclose_rect(lot, MaterialClass::Brick, 3, None);
        d.upsert(
            front_door_x,
            lot.y1,
            EdgeSide::North,
            WallEdgeKind::DoorOpen,
            MaterialClass::Glass,
        );
        d.upsert(
            lot.x0,
            lot.y0 + 1,
            EdgeSide::West,
            WallEdgeKind::DoorClosed,
            MaterialClass::SheetSteel,
        );
        d.upsert(
            lot.x1,
            lot.y0 + 1,
            EdgeSide::West,
            WallEdgeKind::DoorClosed,
            MaterialClass::SheetSteel,
        );
        if has_two_wings {
            if lot.h() >= 10 {
                let ne_door_y = lot.y0 + (split_y - lot.y0) / 2;
                let se_door_y = split_y + (lot.y1 - split_y) / 2;
                d.v_partition(
                    split_x,
                    lot.y0,
                    lot.y1,
                    &[ne_door_y, se_door_y],
                    drywall_open,
                );
            } else {
                d.v_partition(
                    split_x,
                    lot.y0,
                    lot.y1,
                    &[lot.y0 + lot.h() / 2],
                    drywall_open,
                );
            }
            let h_door_x = diag_x.map_or(split_x + (lot.x1 - split_x) / 2, |dx| {
                split_x + (dx - split_x) / 2
            });
            d.h_partition(split_y, split_x, lot.x1, &[h_door_x], drywall_open);
            if let Some(pharm) = pharm_box {
                d.v_partition(pharm.x1, pharm.y0, pharm.y1, &[], drywall_open);
                let p_door_x = (pharm.x0 + pharm.w() / 2).max(lot.x0 + 3).min(pharm.x1 - 1);
                d.h_partition(pharm.y1, pharm.x0, pharm.x1, &[p_door_x], drywall_open);
            }
            if let Some(bath) = bath_box {
                for y in bath.y0..bath.y1 {
                    d.upsert(
                        lot.x0,
                        y,
                        EdgeSide::West,
                        WallEdgeKind::Wall,
                        MaterialClass::Brick,
                    );
                }
                d.h_partition(bath.y1, bath.x0, bath.x1, &[], drywall_closed);
                d.v_partition(bath.x1, bath.y0, bath.y1, &[bath.y0 + 1], drywall_closed);
            }
            if let Some(dx) = diag_x {
                d.v_partition(
                    dx,
                    split_y,
                    lot.y1,
                    &[split_y + (lot.y1 - split_y) / 2],
                    drywall_open,
                );
            }
        }
    }

    let has_multi_floor = w >= 20 && h >= 14 && has_two_wings;
    let layout = ClinicLayout {
        lot,
        split_x,
        front_door_x,
        lobby_top_y: bath_box.or(pharm_box).map_or(lot.y0, |r| r.y1),
        has_pharm: pharm_box.is_some(),
        portal_x,
        portal_y,
    };
    b.as_floor_draft().place_batch(
        s + 10,
        &[
            PlaceSpec::at(PropKind::Stairwell, portal_x.max(lot.x0), portal_y),
            PlaceSpec::at(PropKind::ServiceElevator, split_x.min(lot.x1 - 3), lot.y0),
        ],
    );

    if has_two_wings {
        if let Some(pharm) = pharm_box {
            furnish_clinic_pharmacy_and_restroom(&mut b, pharm, bath_box, s);
        }
        furnish_clinic_intake_lobby(&mut b, layout, s);
        furnish_clinic_east_wards(&mut b, lot, split_x, split_y, diag_x, s);
    } else {
        b.as_floor_draft().place_batch(
            s + 20,
            &[
                PlaceSpec::len(PropKind::MedicalCounter, lot.x0 + 1, lot.y0 + 1, 0, 2),
                PlaceSpec::rot(PropKind::HospitalBed, lot.x1 - 2, lot.y0 + 1, 90),
                PlaceSpec::at(PropKind::Cot, lot.x1 - 2, lot.y1 - 2),
                PlaceSpec::at(PropKind::TelemetryMonitor, lot.x1 - 1, lot.y0 + 1),
                PlaceSpec::rot(PropKind::Desk, lot.x0 + 1, lot.y1 - 2, 180),
                PlaceSpec::at(PropKind::DeskClutter, lot.x0 + 1, lot.y1 - 2),
                PlaceSpec::rot(PropKind::ReclinerChair, lot.x0 + 3, lot.y1 - 1, 180),
                PlaceSpec::at(PropKind::BiohazardBin, lot.x0 + 1, lot.y1 - 1),
                PlaceSpec::at(PropKind::LinenCart, lot.x0 + 3, lot.y0 + 1),
                PlaceSpec::rot(PropKind::SteelShelving, lot.x0, lot.y0 + 2, 270),
                PlaceSpec::at(PropKind::FireExtinguisher, lot.x1 - 1, lot.y1 - 1),
            ],
        );
    }

    furnish_clinic_exterior(&mut b, w, h, lot, front_door_x, has_street);

    trim_floor_props_to_connected(
        w,
        h,
        LotBox::new(0, 0, w, h),
        &b.canvas.edges,
        &mut b.canvas.props,
    );
    prune_occluded_surfaces(&mut b.surfaces, w, h);

    let mut floors = Vec::new();
    let faraday_zones = if has_multi_floor {
        let (b1_floor, faraday) = build_clinic_b1_vault_floor(w, h, layout, &b.spawn_pads_m, s);
        floors.push(b1_floor);
        floors.push(MapFloorLevel {
            floor_index: 0,
            label: "1F · Mutual-Aid Clinic".to_string(),
            elevation_cm: 0,
            wall_edges: b.edges.clone(),
            props: b.props.clone(),
            surfaces: b.surfaces.clone(),
            ground_floor_override: None,
            ground_tint_rgb: None,
        });
        vec![faraday]
    } else {
        Vec::new()
    };

    let surveillance_nodes = vec![
        make_surveillance_node(
            "cam-clinic-vestibule",
            "Clinic Entry Biometric Scanner",
            SurveillanceNodeKind::BiometricFacialGaitCheckpoint,
            0,
            (front_door_x * 100 + 50, (lot.y1 - 1).max(lot.y0) * 100 + 50),
            (180, 110, 900),
            MessageVisibility::Public,
        ),
        make_surveillance_node(
            "cam-clinic-street-alpr",
            "Municipal ALPR Street Camera",
            SurveillanceNodeKind::AlprTrafficCamera,
            0,
            (
                (lot.x0 * 100 + 50).min(w * 100 - 150),
                (lot.y1 * 100 + 50).min(h * 100 - 100),
            ),
            (135, 120, 1600),
            MessageVisibility::Public,
        ),
    ];

    ProceduralSector {
        ground: b.canvas.into_floor_content(),
        floors,
        active_floor: 0,
        faraday_zones,
        surveillance_nodes,
    }
}

fn furnish_bunker_west_secops(
    b: &mut OutdoorBuilder,
    lot: LotBox,
    split_x: i32,
    sec_y: Option<i32>,
    s: u32,
) {
    let mid_y = lot.y0 + lot.h() / 2;
    let north_end = sec_y.unwrap_or(mid_y);
    let south_start = sec_y.map_or(mid_y + 1, |sy| sy + 1);
    let w_inner = split_x - lot.x0;
    let mut cands = Vec::new();

    // North SecOps / Biometric Control Wing
    cands.extend([
        make_prop(
            PropKind::BiometricTurnstile,
            lot.x0,
            mid_y + 1,
            0,
            None,
            s + 10,
        ),
        make_prop(
            PropKind::TelemetryMonitor,
            lot.x0 + 1,
            lot.y0,
            0,
            None,
            s + 11,
        ),
        make_prop(PropKind::DeskL, lot.x0 + 1, lot.y0 + 1, 0, None, s + 12),
        make_prop(PropKind::FilingCabinet, lot.x0, lot.y0, 0, None, s + 13),
        make_prop(
            PropKind::FireExtinguisher,
            split_x - 1,
            lot.y0,
            0,
            None,
            s + 14,
        ),
        make_prop(
            PropKind::FilingCabinet,
            split_x - 2,
            lot.y0,
            0,
            None,
            s + 15,
        ),
        make_prop(
            PropKind::IndoorTrashCan,
            lot.x0,
            lot.y0 + 2,
            0,
            None,
            s + 16,
        ),
    ]);
    if w_inner >= 6 && north_end - lot.y0 >= 4 {
        cands.extend([
            make_prop(
                PropKind::ServerRack,
                split_x - 1,
                lot.y0 + 1,
                0,
                None,
                s + 17,
            ),
            make_prop(PropKind::Desk, lot.x0 + 4, lot.y0 + 1, 0, None, s + 18),
            make_prop(
                PropKind::SteelShelving,
                lot.x0 + 1,
                north_end - 2,
                0,
                None,
                s + 19,
            ),
            make_prop(
                PropKind::WaterCooler,
                split_x - 2,
                north_end - 2,
                0,
                None,
                s + 20,
            ),
        ]);
    }
    if w_inner >= 9 && north_end - lot.y0 >= 5 {
        cands.extend([
            make_prop(PropKind::DeskT, lot.x0 + 4, lot.y0 + 3, 0, None, s + 21),
            make_prop(PropKind::FilingCabinet, lot.x0 + 6, lot.y0, 0, None, s + 22),
            make_prop(PropKind::LinenCloset, lot.x0, lot.y0 + 3, 0, None, s + 23),
            make_prop(PropKind::Sofa, lot.x0 + 1, lot.y0 + 4, 0, None, s + 24),
            make_prop(
                PropKind::DeskClutter,
                lot.x0 + 2,
                lot.y0 + 1,
                0,
                None,
                s + 24,
            ),
        ]);
    }

    // South Hardware Diagnostics & Quarantine Lab
    cands.extend([
        make_prop(
            PropKind::FilingCabinet,
            split_x - 1,
            lot.y1 - 1,
            0,
            None,
            s + 25,
        ),
        make_prop(
            PropKind::SteelShelving,
            lot.x0 + 1,
            lot.y1 - 1,
            0,
            None,
            s + 26,
        ),
        make_prop(
            PropKind::SolderingStation,
            lot.x0,
            lot.y1 - 2,
            0,
            None,
            s + 27,
        ),
        make_prop(
            PropKind::TestBench,
            lot.x0 + 2,
            south_start.min(lot.y1 - 2),
            0,
            None,
            s + 28,
        ),
        make_prop(
            PropKind::Printer3dStation,
            split_x - 2,
            lot.y1 - 2,
            0,
            None,
            s + 29,
        ),
    ]);
    if w_inner >= 6 && lot.y1 - south_start >= 4 {
        cands.extend([
            make_prop(PropKind::LabBench, lot.x0 + 2, lot.y1 - 2, 0, None, s + 30),
            make_prop(PropKind::FilingCabinet, lot.x0, lot.y1 - 3, 0, None, s + 31),
            make_prop(
                PropKind::WoodCrate,
                split_x - 3,
                lot.y1 - 2,
                0,
                None,
                s + 32,
            ),
            make_prop(
                PropKind::LinenCart,
                lot.x0 + 1,
                south_start + 1,
                0,
                None,
                s + 33,
            ),
            make_prop(
                PropKind::FireExtinguisher,
                split_x - 1,
                south_start,
                0,
                None,
                s + 34,
            ),
        ]);
    }
    if w_inner >= 9 && lot.y1 - south_start >= 5 {
        cands.extend([
            make_prop(
                PropKind::AirGappedTerminal,
                lot.x0 + 4,
                south_start,
                0,
                None,
                s + 35,
            ),
            make_prop(
                PropKind::PalletRack,
                lot.x0 + 5,
                lot.y1 - 3,
                0,
                None,
                s + 36,
            ),
            make_prop(
                PropKind::SteelShelving,
                lot.x0 + 1,
                lot.y1 - 3,
                0,
                None,
                s + 37,
            ),
            make_prop(
                PropKind::TrashCan,
                split_x - 2,
                south_start + 1,
                0,
                None,
                s + 38,
            ),
        ]);
    }

    push_cands(b, cands);
}

fn furnish_bunker_east_qpu_vault(
    b: &mut OutdoorBuilder,
    lot: LotBox,
    split_x: i32,
    breaker_y: i32,
    s: u32,
) {
    let mut cands = Vec::new();
    let east_w = lot.x1 - split_x;
    let north_h = breaker_y - lot.y0;

    // Cryo-compute & Bio-server array rows spaced with 1+ cell service aisles
    let mut col = split_x + 1;
    let mut idx = 0u32;
    while col + 1 < lot.x1 {
        cands.push(make_prop(
            PropKind::CryoComputeCluster,
            col,
            lot.y0 + 1,
            0,
            None,
            s + 40 + idx,
        ));
        if north_h >= 6 {
            cands.push(make_prop(
                if idx.is_multiple_of(2) {
                    PropKind::BioServerVat
                } else {
                    PropKind::CryoComputeCluster
                },
                col,
                lot.y0 + 4,
                0,
                None,
                s + 50 + idx,
            ));
        } else if north_h >= 4 {
            cands.push(make_prop(
                PropKind::ServerRack,
                col,
                lot.y0,
                0,
                None,
                s + 50 + idx,
            ));
        }
        if north_h >= 9 {
            cands.push(make_prop(
                PropKind::CryoComputeCluster,
                col,
                breaker_y - 3,
                0,
                None,
                s + 60 + idx,
            ));
        }
        col += 3;
        idx += 1;
    }

    // Perimeter racks, cryo consoles, and safety equipment in north hall
    for x in (split_x + 1..lot.x1 - 1).step_by(3) {
        cands.push(make_prop(
            PropKind::ServerRack,
            x,
            lot.y0,
            0,
            None,
            s + 70 + x as u32,
        ));
    }
    cands.extend([
        make_prop(
            PropKind::FireExtinguisher,
            split_x + 1,
            breaker_y - 1,
            0,
            None,
            s + 78,
        ),
        make_prop(
            PropKind::AirGappedTerminal,
            (lot.x1 - 2).max(split_x + 1),
            lot.y0,
            0,
            None,
            s + 79,
        ),
    ]);

    // South Breaker / Chiller SCADA & Power Bay
    cands.extend([
        make_prop(
            PropKind::AirGappedTerminal,
            split_x + 1,
            lot.y1 - 1,
            0,
            None,
            s + 80,
        ),
        make_prop(
            PropKind::BatteryBankWall,
            lot.x1 - 2,
            breaker_y + 1,
            0,
            None,
            s + 81,
        ),
        make_prop(
            PropKind::ServerRack,
            lot.x1 - 1,
            lot.y1 - 1,
            0,
            None,
            s + 82,
        ),
        make_prop(
            PropKind::TelemetryMonitor,
            (lot.x1 - 2).max(split_x + 2),
            breaker_y + 1,
            0,
            None,
            s + 83,
        ),
        make_prop(
            PropKind::FilingCabinet,
            split_x + 1,
            breaker_y + 1,
            0,
            None,
            s + 84,
        ),
        make_prop(
            PropKind::IndoorTrashCan,
            split_x + 2,
            lot.y1 - 1,
            0,
            None,
            s + 85,
        ),
    ]);
    if east_w >= 8 && lot.y1 - breaker_y >= 4 {
        cands.extend([
            make_prop(
                PropKind::BatteryBankWall,
                lot.x1 - 4,
                breaker_y + 1,
                0,
                None,
                s + 86,
            ),
            make_prop(
                PropKind::DieselGenerator,
                lot.x1 - 3,
                lot.y1 - 2,
                0,
                None,
                s + 87,
            ),
            make_prop(
                PropKind::SteelShelving,
                split_x + 3,
                lot.y1 - 1,
                0,
                None,
                s + 88,
            ),
            make_prop(PropKind::Desk, split_x + 3, breaker_y + 2, 0, None, s + 89),
            make_prop(
                PropKind::FireExtinguisher,
                lot.x1 - 1,
                breaker_y + 2,
                0,
                None,
                s + 90,
            ),
            make_prop(PropKind::WoodCrate, lot.x1 - 5, lot.y1 - 2, 0, None, s + 91),
            make_prop(
                PropKind::DrumCluster,
                split_x + 2,
                breaker_y + 2,
                0,
                None,
                s + 92,
            ),
        ]);
    }
    if east_w >= 11 && lot.y1 - breaker_y >= 6 {
        cands.extend([
            make_prop(
                PropKind::ServerRack,
                lot.x1 - 5,
                breaker_y + 1,
                0,
                None,
                s + 93,
            ),
            make_prop(
                PropKind::ServerRack,
                lot.x1 - 7,
                breaker_y + 1,
                0,
                None,
                s + 94,
            ),
            make_prop(PropKind::LabBench, split_x + 5, lot.y1 - 2, 0, None, s + 95),
            make_prop(
                PropKind::PalletRack,
                lot.x1 - 6,
                lot.y1 - 2,
                0,
                None,
                s + 96,
            ),
        ]);
    }

    push_cands(b, cands);
}

fn furnish_bunker_exterior(b: &mut OutdoorBuilder, lot: LotBox, has_apron: bool) {
    let w = b.w;
    let h = b.h;
    if w >= 12 && lot.x0 >= 3 {
        let _ = b.try_place_cm(PropKind::Dumpster, 120, (lot.y0 + 1) * 100, 90, None, true);
        let _ = b.try_place_cm(
            PropKind::AcUnit,
            lot.x0 * 100 - 55,
            (lot.y0 + 2) * 100,
            90,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::AcUnit,
            lot.x0 * 100 - 55,
            (lot.y1 - 2) * 100,
            90,
            None,
            true,
        );
        let _ = b.try_place_cm(PropKind::WoodCrate, 120, (lot.y1 - 1) * 100, 0, None, true);
    }
    if w >= 16 && lot.x1 + 3 <= w {
        let _ = b.try_place_cm(
            PropKind::DroneDockPad,
            lot.x1 * 100 + 150,
            lot.y0 * 100 + 200,
            0,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::AcUnit,
            lot.x1 * 100 + 55,
            (lot.y0 + 1) * 100,
            90,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::DieselGenerator,
            (lot.x1 + 1) * 100 + 60,
            (lot.y1 - 2) * 100,
            0,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::DrumCluster,
            lot.x1 * 100 + 120,
            (lot.y1 - 1) * 100,
            0,
            None,
            true,
        );
    }
    if has_apron {
        let _ = b.try_place_cm(
            PropKind::JerseyBarrier,
            (lot.x0 * 100 + 150).min(w * 100 - 150),
            lot.y1 * 100 + 50,
            0,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::JerseyBarrier,
            ((lot.x1 - 2) * 100 + 50).max(lot.x0 * 100 + 350),
            lot.y1 * 100 + 50,
            0,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::SecurityCameraMast,
            (lot.x0 + 1) * 100,
            lot.y1 * 100 + 50,
            0,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::TrashCan,
            (lot.x1 - 1) * 100,
            lot.y1 * 100 + 50,
            0,
            None,
            true,
        );
        if lot.y1 + 2 <= h {
            let _ = b.try_place_cm(
                PropKind::Car,
                (lot.x1 - 2).max(4) * 100,
                (lot.y1 + 2).min(h - 1) * 100,
                90,
                None,
                true,
            );
            let _ = b.try_place_cm(
                PropKind::UtilityVan,
                (lot.x0 + 2).min(w - 5) * 100,
                (lot.y1 + 2).min(h - 1) * 100,
                90,
                None,
                true,
            );
        }
    }
}

fn generate_corporate_server_bunker(w: i32, h: i32, seed: i64) -> ProceduralSector {
    let mut b = OutdoorBuilder::new(w, h, seed);
    let has_apron = h >= 14;
    let lot = safe_interior_lot(w, h, has_apron);
    let s = (b.rng.next() & 0xffff_ffff) as u32;
    emit_awakened_lot_surroundings(
        &mut b,
        lot,
        has_apron,
        SurfaceFeatureKind::ConcreteWalk,
        SurfaceFeatureKind::ConcreteWalk,
        false,
        s,
    );

    let split_x = lot.x0 + (lot.w() * 2 / 5).max(2);
    let breaker_y = lot.y0 + (lot.h() / 2).max(2);
    let has_wings = lot.w() >= 10 && lot.h() >= 7;
    let sec_y = if has_wings && (split_x - lot.x0) >= 8 && lot.h() >= 12 {
        Some(lot.y0 + (lot.h() * 2 / 5).max(3))
    } else {
        None
    };

    if has_wings {
        if let Some(sy) = sec_y {
            b.surfaces
                .push(LotBox::new(lot.x0, lot.y0, split_x, sy).polygon_feature(
                    SurfaceFeatureKind::CarpetFloor,
                    0,
                    s + 4,
                ));
            b.surfaces
                .push(LotBox::new(lot.x0, sy, split_x, lot.y1).polygon_feature(
                    SurfaceFeatureKind::AntiStaticCleanroomFloor,
                    0,
                    s + 5,
                ));
        } else {
            b.surfaces.push(
                LotBox::new(lot.x0, lot.y0, split_x, lot.y1).polygon_feature(
                    SurfaceFeatureKind::AntiStaticCleanroomFloor,
                    0,
                    s + 5,
                ),
            );
        }

        let sub_x = if lot.x1 - split_x >= 8 && lot.y1 - breaker_y >= 3 {
            lot.x1 - 3
        } else if lot.x1 - split_x >= 5 && lot.y1 - breaker_y >= 3 {
            lot.x1 - 2
        } else {
            lot.x1
        };
        if sub_x < lot.x1 {
            b.surfaces.push(
                LotBox::new(split_x, lot.y0, lot.x1, breaker_y).polygon_feature(
                    SurfaceFeatureKind::FaradayCopperFloor,
                    0,
                    s + 6,
                ),
            );
            b.surfaces.push(
                LotBox::new(split_x, breaker_y, sub_x, lot.y1).polygon_feature(
                    SurfaceFeatureKind::FaradayCopperFloor,
                    0,
                    s + 7,
                ),
            );
            b.surfaces.push(
                LotBox::new(sub_x, breaker_y, lot.x1, lot.y1).polygon_feature(
                    SurfaceFeatureKind::SubstationGrating,
                    0,
                    s + 8,
                ),
            );
        } else {
            b.surfaces.push(
                LotBox::new(split_x, lot.y0, lot.x1, lot.y1).polygon_feature(
                    SurfaceFeatureKind::FaradayCopperFloor,
                    0,
                    s + 6,
                ),
            );
        }
    } else {
        b.surfaces
            .push(lot.polygon_feature(SurfaceFeatureKind::FaradayCopperFloor, 0, s + 6));
    }

    {
        let mut d = b.as_floor_draft();
        d.enclose_rect(lot, MaterialClass::ReinforcedConcrete, 0, None);
        d.upsert(
            lot.x0,
            lot.y0 + lot.h() / 2,
            EdgeSide::West,
            WallEdgeKind::DoorClosed,
            MaterialClass::ArmorSteel,
        );
        d.upsert(
            lot.x1,
            lot.y0 + lot.h() / 2,
            EdgeSide::West,
            WallEdgeKind::DoorClosed,
            MaterialClass::ArmorSteel,
        );
        d.upsert(
            lot.x0 + lot.w() / 2,
            lot.y1,
            EdgeSide::North,
            WallEdgeKind::DoorOpen,
            MaterialClass::SheetSteel,
        );
        if has_wings {
            d.v_partition(
                split_x,
                lot.y0,
                lot.y1,
                &[breaker_y],
                PartitionStyle::glass(false, MaterialClass::ArmorSteel),
            );
            if let Some(sy) = sec_y {
                d.h_partition(
                    sy,
                    lot.x0,
                    split_x,
                    &[lot.x0 + (split_x - lot.x0) / 2],
                    PartitionStyle::solid(
                        MaterialClass::ReinforcedConcrete,
                        false,
                        MaterialClass::SheetSteel,
                    ),
                );
            }
            d.h_partition(
                breaker_y,
                split_x + 2,
                lot.x1,
                &[(split_x + 2).min(lot.x1 - 1)],
                PartitionStyle::solid(MaterialClass::ArmorSteel, true, MaterialClass::SheetSteel),
            );
        }
    }

    if has_wings {
        furnish_bunker_west_secops(&mut b, lot, split_x, sec_y, s);
        furnish_bunker_east_qpu_vault(&mut b, lot, split_x, breaker_y, s);
    } else {
        b.as_floor_draft().place_batch(
            s + 10,
            &[
                PlaceSpec::at(PropKind::AirGappedTerminal, lot.x0 + 1, lot.y0 + 1),
                PlaceSpec::at(PropKind::CryoComputeCluster, lot.x1 - 2, lot.y0 + 1),
                PlaceSpec::at(PropKind::BioServerVat, lot.x0 + 1, lot.y1 - 2),
            ],
        );
    }
    furnish_bunker_exterior(&mut b, lot, has_apron);

    trim_floor_props_to_connected(
        w,
        h,
        LotBox::new(0, 0, w, h),
        &b.canvas.edges,
        &mut b.canvas.props,
    );
    prune_occluded_surfaces(&mut b.surfaces, w, h);

    let fz = MapFaradayZone {
        zone_id: "faraday-qpu-hall".to_string(),
        label: "Cryogenic QPU Faraday Vault".to_string(),
        floor_index: 0,
        x0_cm: (if has_wings { split_x } else { lot.x0 }) * 100,
        y0_cm: lot.y0 * 100,
        x1_cm: lot.x1 * 100,
        y1_cm: lot.y1 * 100,
        attenuation_db: 95,
        forces_severed_faraday_reflex: true,
    };

    let surveillance_nodes = vec![
        make_surveillance_node(
            "node-bunker-biometric",
            "Mantrap Biometric Gait Scanner",
            SurveillanceNodeKind::BiometricFacialGaitCheckpoint,
            0,
            (
                (lot.x0 + 1).min(w - 2) * 100 + 50,
                (lot.y0 + lot.h() / 2) * 100 + 50,
            ),
            (270, 100, 800),
            MessageVisibility::Public,
        ),
        make_surveillance_node(
            "node-bunker-scada",
            "Air-Gapped Chiller SCADA Terminal",
            SurveillanceNodeKind::AirGappedScadaEnclave,
            0,
            (
                (lot.x1 - 1).max(lot.x0) * 100 + 50,
                (lot.y1 - 1).max(lot.y0) * 100 + 50,
            ),
            (0, 360, 500),
            MessageVisibility::Public,
        ),
        make_surveillance_node(
            "node-bunker-turret",
            "Concealed Apron Thermal Sentry",
            SurveillanceNodeKind::ThermalMotionPerimeterTurret,
            0,
            ((lot.x0 + lot.w() / 2) * 100 + 50, lot.y1 * 100 + 30),
            (180, 90, 1400),
            MessageVisibility::GmOnly,
        ),
    ];

    ProceduralSector {
        ground: b.canvas.into_floor_content(),
        floors: Vec::new(),
        active_floor: 0,
        faraday_zones: vec![fz],
        surveillance_nodes,
    }
}

fn furnish_safehouse_1f_shop(b: &mut OutdoorBuilder, lot: LotBox, split_x: i32, s: u32) {
    let shop_w = split_x - lot.x0;
    let mut cands = vec![
        make_prop(PropKind::Rug, lot.x0 + 1, lot.y0 + 2, 0, None, s + 11),
        make_prop(PropKind::Desk, lot.x0, lot.y0 + 3, 0, None, s + 12),
        make_prop(PropKind::Bookshelf, lot.x0 + 1, lot.y0, 0, None, s + 13),
        make_prop(PropKind::Sofa, lot.x0 + 1, lot.y1 - 3, 0, None, s + 14),
        make_prop(
            PropKind::CoffeeTable,
            lot.x0 + 1,
            lot.y1 - 4,
            0,
            None,
            s + 15,
        ),
        make_prop(
            PropKind::SteelShelving,
            split_x - 2,
            lot.y0,
            0,
            None,
            s + 16,
        ),
        make_prop(PropKind::Planter, lot.x0 + 2, lot.y1 - 1, 0, None, s + 17),
        make_prop(
            PropKind::FireExtinguisher,
            split_x - 1,
            lot.y1 - 1,
            0,
            None,
            s + 18,
        ),
        make_prop(
            PropKind::IndoorTrashCan,
            lot.x0,
            lot.y1 - 2,
            0,
            None,
            s + 19,
        ),
    ];
    if shop_w >= 6 && lot.h() >= 8 {
        cands.extend([
            make_prop(
                PropKind::Bookshelf,
                (lot.x0 + 3).min(split_x - 2),
                lot.y0,
                0,
                None,
                s + 20,
            ),
            make_prop(
                PropKind::CheckoutCounter,
                lot.x0 + 2,
                lot.y0 + 4,
                0,
                None,
                s + 21,
            ),
            make_prop(
                PropKind::SolderingStation,
                split_x - 2,
                lot.y0 + 2,
                0,
                None,
                s + 22,
            ),
            make_prop(PropKind::Armchair, lot.x0 + 3, lot.y1 - 3, 0, None, s + 23),
            make_prop(
                PropKind::FilingCabinet,
                split_x - 1,
                lot.y0 + 1,
                0,
                None,
                s + 24,
            ),
            make_prop(
                PropKind::WoodCrate,
                split_x - 2,
                lot.y1 - 2,
                0,
                None,
                s + 25,
            ),
            make_prop(
                PropKind::DeskClutter,
                lot.x0 + 1,
                lot.y0 + 1,
                0,
                None,
                s + 26,
            ),
        ]);
    }
    if shop_w >= 8 && lot.h() >= 11 {
        cands.extend([
            make_prop(
                PropKind::TelemetryMonitor,
                split_x - 3,
                lot.y0 + 2,
                0,
                None,
                s + 27,
            ),
            make_prop(PropKind::LabBench, lot.x0 + 1, lot.y0 + 6, 0, None, s + 28),
            make_prop(
                PropKind::Printer3dStation,
                lot.x0 + 4,
                lot.y0 + 6,
                0,
                None,
                s + 29,
            ),
            make_prop(
                PropKind::DrumCluster,
                split_x - 3,
                lot.y1 - 3,
                0,
                None,
                s + 30,
            ),
            make_prop(
                PropKind::DisplayRack,
                lot.x0 + 4,
                lot.y1 - 5,
                0,
                None,
                s + 31,
            ),
            make_prop(
                PropKind::WaterCooler,
                split_x - 1,
                lot.y0 + 5,
                0,
                None,
                s + 32,
            ),
            make_prop(PropKind::TvStand, lot.x0 + 3, lot.y1 - 1, 0, None, s + 33),
        ]);
    }
    if shop_w >= 11 && lot.h() >= 15 {
        cands.extend([
            make_prop(
                PropKind::Bookshelf,
                (lot.x0 + 6).min(split_x - 2),
                lot.y0,
                0,
                None,
                s + 34,
            ),
            make_prop(
                PropKind::SteelShelving,
                lot.x0 + 6,
                lot.y0 + 4,
                0,
                None,
                s + 35,
            ),
            make_prop(
                PropKind::ServerRack,
                split_x - 2,
                lot.y0 + 7,
                0,
                None,
                s + 36,
            ),
            make_prop(
                PropKind::PalletRack,
                lot.x0 + 6,
                lot.y1 - 4,
                0,
                None,
                s + 37,
            ),
            make_prop(PropKind::Planter, lot.x0 + 5, lot.y1 - 1, 0, None, s + 38),
        ]);
    }
    push_cands(b, cands);
}

fn furnish_safehouse_1f_living(
    b: &mut OutdoorBuilder,
    lot: LotBox,
    split_x: i32,
    mid_y: i32,
    bath: Option<LotBox>,
    s: u32,
) {
    let portal_x = (lot.x1 - 2).max(split_x + 1);
    let portal_y = lot.y0;
    let east_w = lot.x1 - split_x;
    let south_x1 = bath.map_or(lot.x1, |bl| bl.x0);
    let mut cands = vec![
        make_prop(PropKind::Stairwell, portal_x, portal_y, 0, None, s + 40),
        make_prop(PropKind::Fridge, split_x + 1, lot.y0, 0, None, s + 41),
        make_prop(
            PropKind::KitchenCounter,
            split_x + 2,
            lot.y0,
            0,
            None,
            s + 42,
        ),
        make_prop(
            PropKind::DiningTable,
            split_x + 2,
            (mid_y - 2).max(lot.y0 + 2),
            0,
            None,
            s + 43,
        ),
        make_prop(PropKind::WaterCooler, split_x + 3, lot.y0, 0, None, s + 44),
        make_prop(
            PropKind::IndoorTrashCan,
            split_x + 1,
            (mid_y - 1).max(lot.y0 + 2),
            0,
            None,
            s + 45,
        ),
        make_prop(PropKind::Cot, split_x + 1, lot.y1 - 2, 0, None, s + 46),
    ];

    if east_w >= 7 {
        cands.extend([
            make_prop(PropKind::Stove, split_x + 4, lot.y0, 0, None, s + 47),
            make_prop(
                PropKind::KitchenCounter,
                split_x + 5,
                lot.y0,
                0,
                None,
                s + 48,
            ),
            make_prop(
                PropKind::BarStool,
                split_x + 1,
                (mid_y - 2).max(lot.y0 + 2),
                0,
                None,
                s + 49,
            ),
            make_prop(
                PropKind::BarStool,
                split_x + 4,
                (mid_y - 2).max(lot.y0 + 2),
                0,
                None,
                s + 50,
            ),
        ]);
    }

    if let Some(bl) = bath {
        cands.extend([
            make_prop(PropKind::Toilet, bl.x1 - 1, bl.y1 - 1, 0, None, s + 51),
            make_prop(PropKind::BathroomSink, bl.x1 - 1, bl.y0, 0, None, s + 52),
            make_prop(
                PropKind::BathroomTrashCan,
                bl.x0,
                bl.y1 - 1,
                0,
                None,
                s + 53,
            ),
        ]);
    }

    if south_x1 - split_x >= 4 && lot.y1 - mid_y >= 4 {
        cands.extend([
            make_prop(
                PropKind::SingleBed,
                (south_x1 - 2).max(split_x + 1),
                lot.y1 - 2,
                0,
                None,
                s + 54,
            ),
            make_prop(
                PropKind::Nightstand,
                split_x + 2,
                lot.y1 - 1,
                0,
                None,
                s + 55,
            ),
            make_prop(
                PropKind::LinenCloset,
                split_x + 1,
                mid_y + 1,
                0,
                None,
                s + 56,
            ),
            make_prop(
                PropKind::Wardrobe,
                (south_x1 - 2).max(split_x + 2),
                mid_y + 1,
                0,
                None,
                s + 57,
            ),
            make_prop(PropKind::Rug, split_x + 2, mid_y + 2, 0, None, s + 58),
            make_prop(PropKind::Planter, split_x + 3, lot.y1 - 1, 0, None, s + 59),
        ]);
    }
    if east_w >= 10 && lot.y1 - mid_y >= 6 {
        cands.extend([
            make_prop(PropKind::Sofa, split_x + 3, mid_y + 2, 0, None, s + 60),
            make_prop(PropKind::TvStand, split_x + 3, mid_y + 4, 0, None, s + 61),
            make_prop(
                PropKind::SingleBed,
                split_x + 5,
                lot.y1 - 2,
                0,
                None,
                s + 62,
            ),
            make_prop(PropKind::Dresser, split_x + 7, mid_y + 1, 0, None, s + 63),
            make_prop(PropKind::Desk, split_x + 8, mid_y + 1, 0, None, s + 64),
            make_prop(
                PropKind::KitchenCounter,
                split_x + 6,
                lot.y0 + 1,
                0,
                None,
                s + 65,
            ),
        ]);
    }

    push_cands(b, cands);
}

fn furnish_safehouse_exterior(
    b: &mut OutdoorBuilder,
    lot: LotBox,
    front_door_x: i32,
    has_street: bool,
) {
    let w = b.w;
    let h = b.h;
    if w >= 12 && lot.x0 >= 3 {
        let _ = b.try_place_cm(PropKind::Dumpster, 120, lot.y0 * 100 + 100, 90, None, true);
        let _ = b.try_place_cm(
            PropKind::AcUnit,
            lot.x0 * 100 - 55,
            (lot.y0 + 2) * 100,
            90,
            None,
            true,
        );
        let _ = b.try_place_cm(PropKind::WoodCrate, 120, (lot.y1 - 1) * 100, 0, None, true);
    }
    if w >= 16 && lot.x1 + 3 <= w {
        let _ = b.try_place_cm(
            PropKind::AcUnit,
            lot.x1 * 100 + 55,
            (lot.y0 + 1) * 100,
            90,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::DieselGenerator,
            (lot.x1 + 1) * 100 + 50,
            lot.y0 * 100 + 160,
            0,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::DrumCluster,
            (lot.x1 + 1) * 100,
            (lot.y1 - 2) * 100,
            0,
            None,
            true,
        );
    }
    if has_street {
        let _ = b.try_place_cm(
            PropKind::AwningCanopy,
            front_door_x * 100 + 100,
            lot.y1 * 100 + 40,
            0,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::TrashCan,
            (front_door_x + 3).min(lot.x1 - 1) * 100,
            lot.y1 * 100 + 50,
            0,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::SecurityCameraMast,
            (lot.x1 - 2).max(front_door_x + 2) * 100,
            lot.y1 * 100 + 50,
            0,
            None,
            true,
        );
        if lot.y1 + 2 <= h {
            let _ = b.try_place_cm(
                PropKind::Car,
                (lot.x1 - 2).max(4) * 100,
                (lot.y1 + 2).min(h - 1) * 100,
                90,
                None,
                true,
            );
            let _ = b.try_place_cm(
                PropKind::UtilityVan,
                (lot.x0 + 1).min(w - 5) * 100,
                (lot.y1 + 2).min(h - 1) * 100,
                90,
                None,
                true,
            );
        }
    }
}

fn build_safehouse_b1_cellar(
    b: &OutdoorBuilder,
    lot: LotBox,
    split_x: i32,
    s: u32,
) -> (MapFloorLevel, MapFaradayZone) {
    let portal_x = (lot.x1 - 2).max(split_x + 1);
    let portal_y = lot.y0;
    let mut b1_edges = Vec::new();
    let mut b1_props = Vec::new();
    let mut dummy_surf = Vec::new();
    {
        let mut d = FloorDraft::new(
            &mut b1_edges,
            &mut b1_props,
            &mut dummy_surf,
            &b.spawn_pads_m,
            b.w,
            b.h,
        );
        d.enclose_rect(lot, MaterialClass::ReinforcedConcrete, 0, None);
        d.v_partition(
            split_x,
            lot.y0,
            lot.y1,
            &[lot.y0 + lot.h() / 2],
            PartitionStyle::solid(
                MaterialClass::ReinforcedConcrete,
                false,
                MaterialClass::SheetSteel,
            ),
        );
        if lot.h() >= 10 {
            d.upsert(
                split_x,
                lot.y0 + 2,
                EdgeSide::West,
                WallEdgeKind::DoorClosed,
                MaterialClass::ArmorSteel,
            );
        }
    }

    let mut cands = vec![
        // East B1 stairwell & backup power/armory bay
        make_prop(PropKind::Stairwell, portal_x, portal_y, 0, None, s + 70),
        make_prop(
            PropKind::DieselGenerator,
            (lot.x1 - 3).max(split_x + 1),
            lot.y1 - 2,
            0,
            None,
            s + 71,
        ),
        make_prop(PropKind::LabBench, split_x + 1, lot.y0 + 1, 0, None, s + 72),
        make_prop(
            PropKind::FilingCabinet,
            split_x + 1,
            lot.y0 + 3,
            0,
            None,
            s + 73,
        ),
        make_prop(
            PropKind::SteelShelving,
            split_x + 1,
            lot.y1 - 1,
            0,
            None,
            s + 74,
        ),
        make_prop(
            PropKind::WoodCrate,
            split_x + 3,
            lot.y1 - 2,
            0,
            None,
            s + 75,
        ),
        make_prop(
            PropKind::LinenCloset,
            split_x + 1,
            lot.y0 + 5,
            0,
            None,
            s + 76,
        ),
        make_prop(
            PropKind::FireExtinguisher,
            lot.x1 - 1,
            lot.y0 + 2,
            0,
            None,
            s + 77,
        ),
        // West B1 Copper-Mesh SIGINT Sanctuary
        make_prop(PropKind::Rug, lot.x0 + 1, lot.y0 + 2, 0, None, s + 78),
        make_prop(
            PropKind::AirGappedTerminal,
            lot.x0,
            lot.y0 + 1,
            0,
            None,
            s + 79,
        ),
        make_prop(
            PropKind::TelemetryMonitor,
            lot.x0 + 1,
            lot.y0,
            0,
            None,
            s + 80,
        ),
        make_prop(
            PropKind::SolderingStation,
            lot.x0,
            lot.y1 - 2,
            0,
            None,
            s + 81,
        ),
        make_prop(PropKind::TestBench, lot.x0 + 2, lot.y0 + 4, 0, None, s + 82),
        make_prop(
            PropKind::BatteryBankWall,
            split_x - 2,
            lot.y1 - 1,
            0,
            None,
            s + 83,
        ),
        make_prop(
            PropKind::ServerRack,
            split_x - 1,
            lot.y0 + 1,
            0,
            None,
            s + 84,
        ),
        make_prop(PropKind::DeskClutter, lot.x0, lot.y0, 0, None, s + 85),
        make_prop(
            PropKind::Printer3dStation,
            lot.x0 + 2,
            lot.y1 - 2,
            0,
            None,
            s + 86,
        ),
        make_prop(PropKind::Cot, lot.x0 + 1, lot.y0 + 6, 0, None, s + 87),
        make_prop(
            PropKind::FilingCabinet,
            split_x - 2,
            lot.y0,
            0,
            None,
            s + 88,
        ),
        make_prop(
            PropKind::IndoorTrashCan,
            lot.x0,
            lot.y0 + 3,
            0,
            None,
            s + 89,
        ),
    ];

    if split_x - lot.x0 >= 10 && lot.h() >= 14 {
        cands.extend([
            make_prop(PropKind::DeskL, lot.x0 + 3, lot.y0 + 1, 0, None, s + 90),
            make_prop(
                PropKind::ServerRack,
                split_x - 1,
                lot.y0 + 4,
                0,
                None,
                s + 91,
            ),
            make_prop(
                PropKind::BatteryBankWall,
                split_x - 4,
                lot.y1 - 1,
                0,
                None,
                s + 92,
            ),
            make_prop(
                PropKind::AirGappedTerminal,
                lot.x0 + 5,
                lot.y0 + 5,
                0,
                None,
                s + 93,
            ),
            make_prop(
                PropKind::WaterCooler,
                lot.x0 + 1,
                lot.y0 + 8,
                0,
                None,
                s + 94,
            ),
            make_prop(
                PropKind::DrumCluster,
                lot.x0 + 4,
                lot.y1 - 3,
                0,
                None,
                s + 95,
            ),
            make_prop(
                PropKind::SteelShelving,
                split_x + 3,
                lot.y0 + 1,
                0,
                None,
                s + 96,
            ),
            make_prop(
                PropKind::PalletRack,
                lot.x1 - 4,
                lot.y0 + 4,
                0,
                None,
                s + 97,
            ),
            make_prop(
                PropKind::LinenCart,
                split_x + 2,
                lot.y1 - 3,
                0,
                None,
                s + 98,
            ),
            make_prop(
                PropKind::FilingCabinet,
                lot.x1 - 1,
                lot.y0 + 4,
                0,
                None,
                s + 99,
            ),
        ]);
    }

    let mut b1_props = Vec::new();
    push_floor_cands(
        &mut b1_edges,
        &mut b1_props,
        &b.spawn_pads_m,
        b.w,
        b.h,
        cands,
    );
    trim_floor_props_to_connected(b.w, b.h, lot, &b1_edges, &mut b1_props);

    let mut b1_surfaces = vec![
        LotBox::new(lot.x0, lot.y0, split_x, lot.y1).polygon_feature(
            SurfaceFeatureKind::FaradayCopperFloor,
            0,
            s + 100,
        ),
        LotBox::new(split_x, lot.y0, lot.x1, lot.y1).polygon_feature(
            SurfaceFeatureKind::StainedConcreteFloor,
            0,
            s + 101,
        ),
    ];
    prune_occluded_surfaces(&mut b1_surfaces, b.w, b.h);

    let level = MapFloorLevel {
        floor_index: -1,
        label: "B1 · Copper-Mesh Cellar".to_string(),
        elevation_cm: -300,
        wall_edges: b1_edges,
        props: b1_props,
        surfaces: b1_surfaces,
        ground_floor_override: Some("faraday_copper_mesh".to_string()),
        ground_tint_rgb: None,
    };
    let zone = MapFaradayZone {
        zone_id: "faraday-safehouse-cellar".to_string(),
        label: "B1 Copper-Mesh SIGINT Sanctuary".to_string(),
        floor_index: -1,
        x0_cm: lot.x0 * 100,
        y0_cm: lot.y0 * 100,
        x1_cm: split_x * 100,
        y1_cm: lot.y1 * 100,
        attenuation_db: 85,
        forces_severed_faraday_reflex: true,
    };
    (level, zone)
}

fn generate_satyang_safehouse(w: i32, h: i32, seed: i64) -> ProceduralSector {
    let mut b = OutdoorBuilder::new(w, h, seed);
    let has_street = h >= 14;
    let lot = safe_interior_lot(w, h, has_street);
    let s = (b.rng.next() & 0xffff_ffff) as u32;
    emit_awakened_lot_surroundings(
        &mut b,
        lot,
        has_street,
        SurfaceFeatureKind::BrickPaverWalk,
        SurfaceFeatureKind::BrickPaverWalk,
        true,
        s,
    );

    let split_x = lot.x0 + lot.w() / 2;
    let mid_y = lot.y0 + lot.h() / 2;
    let has_wings = lot.w() >= 10 && lot.h() >= 7;
    let has_multi_floor = w >= 20 && h >= 14 && has_wings;
    let bath = if has_wings && (lot.x1 - split_x) >= 6 && lot.h() >= 10 {
        let bw = if lot.x1 - split_x >= 10 { 4 } else { 3 };
        let bh = if lot.y1 - mid_y >= 6 { 3 } else { 2 };
        Some(LotBox::new(lot.x1 - bw, lot.y1 - bh, lot.x1, lot.y1))
    } else {
        None
    };

    if has_wings {
        b.surfaces.push(
            LotBox::new(lot.x0, lot.y0, split_x, lot.y1).polygon_feature(
                SurfaceFeatureKind::InteriorFloor,
                0,
                s + 4,
            ),
        );
        b.surfaces
            .push(LotBox::new(split_x, lot.y0, lot.x1, mid_y).polygon_feature(
                SurfaceFeatureKind::CeramicTileFloor,
                0,
                s + 5,
            ));
        if let Some(bl) = bath {
            b.surfaces
                .push(LotBox::new(split_x, mid_y, bl.x0, lot.y1).polygon_feature(
                    SurfaceFeatureKind::CarpetFloor,
                    0,
                    s + 6,
                ));
            b.surfaces
                .push(LotBox::new(bl.x0, mid_y, lot.x1, bl.y0).polygon_feature(
                    SurfaceFeatureKind::CarpetFloor,
                    0,
                    s + 7,
                ));
            b.surfaces
                .push(bl.polygon_feature(SurfaceFeatureKind::CeramicTileFloor, 0, s + 8));
        } else {
            b.surfaces
                .push(LotBox::new(split_x, mid_y, lot.x1, lot.y1).polygon_feature(
                    SurfaceFeatureKind::CarpetFloor,
                    0,
                    s + 6,
                ));
        }
    } else {
        b.surfaces
            .push(lot.polygon_feature(SurfaceFeatureKind::InteriorFloor, 0, s + 4));
    }

    let front_door_x = lot.x0 + 1;
    {
        let mut d = b.as_floor_draft();
        let wood_closed =
            PartitionStyle::solid(MaterialClass::Drywall, false, MaterialClass::SolidWood);
        d.enclose_rect(lot, MaterialClass::Brick, 3, None);
        d.upsert(
            front_door_x,
            lot.y1,
            EdgeSide::North,
            WallEdgeKind::DoorOpen,
            MaterialClass::SolidWood,
        );
        d.upsert(
            lot.x0,
            lot.y0 + 1,
            EdgeSide::West,
            WallEdgeKind::DoorClosed,
            MaterialClass::SolidWood,
        );
        if has_wings {
            d.v_partition(split_x, lot.y0, lot.y1, &[mid_y], wood_closed);
            if lot.h() >= 12 {
                d.upsert(
                    split_x,
                    lot.y0 + 2,
                    EdgeSide::West,
                    WallEdgeKind::DoorClosed,
                    MaterialClass::SolidWood,
                );
            }
            d.h_partition(mid_y, split_x, lot.x1, &[split_x + 2], wood_closed);
            if let Some(bl) = bath {
                d.v_partition(bl.x0, bl.y0, bl.y1, &[bl.y0 + 1], wood_closed);
                d.h_partition(bl.y0, bl.x0, bl.x1, &[], wood_closed);
            }
        }
    }

    if has_wings {
        furnish_safehouse_1f_shop(&mut b, lot, split_x, s);
        furnish_safehouse_1f_living(&mut b, lot, split_x, mid_y, bath, s);
    } else {
        b.as_floor_draft().place_batch(
            s + 12,
            &[
                PlaceSpec::at(PropKind::Desk, lot.x0 + 1, lot.y0 + 1),
                PlaceSpec::at(PropKind::Sofa, lot.x1 - 3, lot.y1 - 2),
            ],
        );
    }
    furnish_safehouse_exterior(&mut b, lot, front_door_x, has_street);

    trim_floor_props_to_connected(
        w,
        h,
        LotBox::new(0, 0, w, h),
        &b.canvas.edges,
        &mut b.canvas.props,
    );
    prune_occluded_surfaces(&mut b.surfaces, w, h);

    let mut floors = Vec::new();
    let faraday_zone = if has_multi_floor {
        let (b1_level, zone) = build_safehouse_b1_cellar(&b, lot, split_x, s);
        floors.push(b1_level);
        floors.push(MapFloorLevel {
            floor_index: 0,
            label: "1F · Cover Shophouse".to_string(),
            elevation_cm: 0,
            wall_edges: b.edges.clone(),
            props: b.props.clone(),
            surfaces: b.surfaces.clone(),
            ground_floor_override: None,
            ground_tint_rgb: None,
        });
        zone
    } else {
        MapFaradayZone {
            zone_id: "faraday-safehouse-backroom".to_string(),
            label: "Copper-Mesh Shielded Backroom".to_string(),
            floor_index: 0,
            x0_cm: lot.x0 * 100,
            y0_cm: lot.y0 * 100,
            x1_cm: lot.x1 * 100,
            y1_cm: lot.y1 * 100,
            attenuation_db: 85,
            forces_severed_faraday_reflex: true,
        }
    };

    ProceduralSector {
        ground: b.canvas.into_floor_content(),
        floors,
        active_floor: 0,
        faraday_zones: vec![faraday_zone],
        surveillance_nodes: Vec::new(),
    }
}

fn furnish_depot_warehouse(
    b: &mut OutdoorBuilder,
    lot: LotBox,
    split_x: i32,
    office: Option<LotBox>,
    s: u32,
) {
    let mut cands = Vec::new();
    let hall_w = split_x - lot.x0;
    let floor_x0 = office.map_or(lot.x0 + 1, |o| o.x1 + 1);
    let south_top = office.map_or(lot.y0 + 1, |o| o.y1 + 1);

    if let Some(off) = office {
        cands.extend([
            make_prop(PropKind::DeskL, off.x0 + 1, off.y0 + 1, 0, None, s + 10),
            make_prop(PropKind::FilingCabinet, off.x1 - 1, off.y0, 0, None, s + 11),
            make_prop(PropKind::CopyMachine, off.x0, off.y0, 0, None, s + 12),
            make_prop(
                PropKind::WaterCooler,
                off.x1 - 1,
                off.y1 - 1,
                0,
                None,
                s + 13,
            ),
            make_prop(
                PropKind::VendingMachine,
                off.x1 + 1,
                off.y0,
                0,
                None,
                s + 14,
            ),
            make_prop(
                PropKind::FireExtinguisher,
                off.x0,
                off.y1 - 1,
                0,
                None,
                s + 15,
            ),
        ]);
    } else {
        cands.extend([
            make_prop(PropKind::Desk, lot.x0 + 1, lot.y0 + 3, 0, None, s + 10),
            make_prop(PropKind::FilingCabinet, lot.x0, lot.y1 - 1, 0, None, s + 11),
        ]);
    }

    // Multi-row PalletRack aisles + CargoPallet staging in east half of warehouse
    let mut ry = lot.y0 + 1;
    let mut idx = 0u32;
    while ry + 2 <= lot.y1 - 4 {
        let row_x0 = if ry < south_top { floor_x0 } else { lot.x0 + 2 };
        let mut rx = row_x0;
        while rx + 3 <= split_x - 2 {
            cands.push(make_prop(
                PropKind::PalletRack,
                rx,
                ry,
                0,
                None,
                s + 20 + idx,
            ));
            if idx.is_multiple_of(2) && rx + 4 < split_x - 1 {
                cands.push(make_prop(
                    PropKind::CargoPallet,
                    rx + 3,
                    ry,
                    0,
                    None,
                    s + 30 + idx,
                ));
            }
            rx += 5;
            idx += 1;
        }
        ry += 4;
    }

    // Sorting ConveyorBelt lines, Forklifts & maintenance bay in south half
    cands.extend([
        make_prop(
            PropKind::ConveyorBelt,
            lot.x0 + 2,
            lot.y1 - 2,
            0,
            Some((hall_w / 3).clamp(3, 5)),
            s + 40,
        ),
        make_prop(
            PropKind::Forklift,
            split_x - 3,
            lot.y0 + 1,
            90,
            None,
            s + 41,
        ),
        make_prop(
            PropKind::ToolChestWorkbench,
            lot.x0 + 1,
            (south_top + 1).min(lot.y1 - 4),
            0,
            None,
            s + 42,
        ),
        make_prop(
            PropKind::WoodCrate,
            split_x - 2,
            lot.y1 - 2,
            0,
            None,
            s + 43,
        ),
        make_prop(
            PropKind::DrumCluster,
            split_x - 3,
            lot.y1 - 3,
            0,
            None,
            s + 44,
        ),
        make_prop(
            PropKind::CargoPallet,
            lot.x0 + 1,
            lot.y1 - 3,
            0,
            None,
            s + 45,
        ),
        make_prop(
            PropKind::SteelShelving,
            lot.x0 + 1,
            lot.y1 - 1,
            0,
            None,
            s + 46,
        ),
        make_prop(
            PropKind::FireExtinguisher,
            split_x - 1,
            lot.y0 + 1,
            0,
            None,
            s + 47,
        ),
    ]);
    if hall_w >= 14 && lot.h() >= 14 {
        let mid_c = lot.x0 + hall_w / 2;
        cands.extend([
            make_prop(
                PropKind::ConveyorBelt,
                mid_c,
                lot.y1 - 3,
                0,
                Some(4),
                s + 48,
            ),
            make_prop(PropKind::Forklift, mid_c - 2, lot.y1 - 5, 180, None, s + 49),
            make_prop(
                PropKind::CargoPallet,
                mid_c + 4,
                lot.y1 - 2,
                0,
                None,
                s + 50,
            ),
            make_prop(
                PropKind::CargoPallet,
                lot.x0 + 6,
                lot.y1 - 4,
                0,
                None,
                s + 51,
            ),
            make_prop(
                PropKind::DrumCluster,
                split_x - 2,
                lot.y0 + 3,
                0,
                None,
                s + 52,
            ),
            make_prop(PropKind::WoodCrate, mid_c - 3, lot.y1 - 2, 0, None, s + 53),
        ]);
    }

    push_cands(b, cands);
}

fn furnish_depot_substation(b: &mut OutdoorBuilder, lot: LotBox, split_x: i32, s: u32) {
    let sub_w = lot.x1 - split_x;
    let mut cands = vec![
        make_prop(
            PropKind::HvTransformer,
            split_x + 1,
            lot.y0,
            0,
            None,
            s + 60,
        ),
        make_prop(
            PropKind::DieselGenerator,
            (lot.x1 - 2).max(split_x + 3),
            lot.y0 + 1,
            0,
            None,
            s + 61,
        ),
        make_prop(
            PropKind::ElectricalSwitchgear,
            split_x + 1,
            lot.y0 + 3,
            0,
            None,
            s + 62,
        ),
        make_prop(
            PropKind::BatteryBankWall,
            (lot.x1 - 2).max(split_x + 2),
            lot.y1 - 1,
            0,
            None,
            s + 63,
        ),
        make_prop(
            PropKind::SecurityCameraMast,
            split_x,
            lot.y1 - 1,
            0,
            None,
            s + 64,
        ),
        make_prop(
            PropKind::JerseyBarrier,
            split_x + 2,
            lot.y1 - 1,
            0,
            None,
            s + 65,
        ),
        make_prop(
            PropKind::HazardSpill,
            split_x + 2,
            lot.y0 + 2,
            0,
            None,
            s + 66,
        ),
        make_prop(
            PropKind::DrumCluster,
            lot.x1 - 1,
            lot.y1 - 2,
            0,
            None,
            s + 67,
        ),
    ];
    if sub_w >= 8 && lot.h() >= 10 {
        cands.extend([
            make_prop(
                PropKind::HvTransformer,
                (split_x + 4).min(lot.x1 - 2),
                lot.y0,
                0,
                None,
                s + 68,
            ),
            make_prop(
                PropKind::ElectricalSwitchgear,
                split_x + 4,
                lot.y0 + 3,
                0,
                None,
                s + 69,
            ),
            make_prop(
                PropKind::DieselGenerator,
                split_x + 1,
                lot.y1 - 4,
                0,
                None,
                s + 70,
            ),
            make_prop(
                PropKind::BatteryBankWall,
                split_x + 4,
                lot.y1 - 1,
                0,
                None,
                s + 71,
            ),
            make_prop(
                PropKind::ToolChestWorkbench,
                lot.x1 - 3,
                lot.y0 + 5,
                0,
                None,
                s + 72,
            ),
            make_prop(
                PropKind::CargoPallet,
                lot.x1 - 2,
                lot.y0 + 7,
                0,
                None,
                s + 73,
            ),
            make_prop(
                PropKind::JerseyBarrier,
                lot.x1 - 4,
                lot.y1 - 2,
                0,
                None,
                s + 74,
            ),
        ]);
    }
    if sub_w >= 11 && lot.h() >= 14 {
        cands.extend([
            make_prop(
                PropKind::HvTransformer,
                lot.x1 - 3,
                lot.y0 + 4,
                0,
                None,
                s + 75,
            ),
            make_prop(
                PropKind::ElectricalSwitchgear,
                lot.x1 - 3,
                lot.y0 + 7,
                0,
                None,
                s + 76,
            ),
            make_prop(
                PropKind::DieselGenerator,
                split_x + 2,
                lot.y0 + 6,
                0,
                None,
                s + 77,
            ),
            make_prop(
                PropKind::WoodCrate,
                split_x + 5,
                lot.y0 + 8,
                0,
                None,
                s + 78,
            ),
        ]);
    }
    push_cands(b, cands);
}

fn furnish_depot_exterior(b: &mut OutdoorBuilder, lot: LotBox, has_street: bool) {
    let (w, h) = (b.w, b.h);
    if w >= 12 && lot.x0 >= 3 {
        let _ = b.try_place_cm(PropKind::Dumpster, 120, (lot.y0 + 1) * 100, 90, None, true);
        let _ = b.try_place_cm(
            PropKind::CargoPallet,
            120,
            (lot.y0 + 3) * 100,
            0,
            None,
            true,
        );
        let _ = b.try_place_cm(PropKind::StreetLamp, 120, (lot.y1 - 2) * 100, 0, None, true);
    }
    if w >= 16 && h >= 14 {
        let _ = b.try_place_cm(
            PropKind::ShippingContainer,
            (w - 3) * 100 + 50,
            lot.y0 * 100 + 200,
            90,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::DroneDockPad,
            (w - 3) * 100 + 50,
            (lot.y0 + 5).min(lot.y1 - 2) * 100,
            0,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::ShippingContainer,
            (w - 3) * 100 + 50,
            (lot.y1 - 4).max(lot.y0 + 7) * 100,
            90,
            None,
            true,
        );
    }
    if has_street {
        let can_x = (lot.x0 + 2).min(w - 3) * 100;
        let _ = b.try_place_cm(
            PropKind::AwningCanopy,
            can_x,
            lot.y1 * 100 + 40,
            0,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::ParkBench,
            can_x + 200,
            lot.y1 * 100 + 45,
            0,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::WaterPurifierKiosk,
            can_x - 100,
            lot.y1 * 100 + 45,
            0,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::BusShelter,
            (lot.x0 + 7).min(w - 6) * 100,
            lot.y1 * 100 + 50,
            0,
            None,
            true,
        );
        let _ = b.try_place_cm(
            PropKind::StreetLamp,
            (lot.x1 - 5).max(lot.x0 + 4) * 100,
            lot.y1 * 100 + 45,
            0,
            None,
            true,
        );
        if lot.y1 + 2 <= h {
            let _ = b.try_place_cm(
                PropKind::UtilityVan,
                (lot.x1 - 3).max(5) * 100,
                (lot.y1 + 2).min(h - 1) * 100,
                90,
                None,
                true,
            );
            let _ = b.try_place_cm(
                PropKind::Car,
                (lot.x0 + 3).min(w - 6) * 100,
                (lot.y1 + 2).min(h - 1) * 100,
                90,
                None,
                true,
            );
        }
    }
}

fn generate_brownout_logistics_depot(w: i32, h: i32, seed: i64) -> ProceduralSector {
    let mut b = OutdoorBuilder::new(w, h, seed);
    let has_street = h >= 14;
    let lot = safe_interior_lot(w, h, has_street);
    let s = (b.rng.next() & 0xffff_ffff) as u32;
    emit_awakened_lot_surroundings(
        &mut b,
        lot,
        has_street,
        SurfaceFeatureKind::ConcreteWalk,
        SurfaceFeatureKind::ConcreteWalk,
        true,
        s,
    );

    let split_x = lot.x0 + (lot.w() * 3 / 5).max(2);
    let has_substation = lot.w() >= 10 && lot.h() >= 7;
    let office = if has_substation && (split_x - lot.x0) >= 12 && lot.h() >= 12 {
        Some(LotBox::new(lot.x0, lot.y0, lot.x0 + 6, lot.y0 + 4))
    } else {
        None
    };

    if has_substation {
        if let Some(off) = office {
            b.surfaces
                .push(off.polygon_feature(SurfaceFeatureKind::LinoleumCheckFloor, 0, s + 12));
            b.surfaces.push(
                LotBox::new(off.x1, lot.y0, split_x, off.y1).polygon_feature(
                    SurfaceFeatureKind::StainedConcreteFloor,
                    0,
                    s + 13,
                ),
            );
            b.surfaces.push(
                LotBox::new(lot.x0, off.y1, split_x, lot.y1).polygon_feature(
                    SurfaceFeatureKind::StainedConcreteFloor,
                    0,
                    s + 14,
                ),
            );
        } else {
            b.surfaces.push(
                LotBox::new(lot.x0, lot.y0, split_x, lot.y1).polygon_feature(
                    SurfaceFeatureKind::StainedConcreteFloor,
                    0,
                    s + 3,
                ),
            );
        }
        let pad_y1 = lot.y0 + (lot.h() / 2).max(2);
        b.surfaces.push(
            LotBox::new(split_x, lot.y0, lot.x1, pad_y1).polygon_feature(
                SurfaceFeatureKind::SubstationGrating,
                0,
                s + 5,
            ),
        );
        b.surfaces.push(
            LotBox::new(split_x, pad_y1, lot.x1, lot.y1).polygon_feature(
                SurfaceFeatureKind::GravelRoad,
                0,
                s + 4,
            ),
        );

        let door_y = lot.y0 + lot.h() / 2;
        let mut d = b.as_floor_draft();
        d.enclose_rect(
            LotBox::new(lot.x0, lot.y0, split_x, lot.y1),
            MaterialClass::ConcreteBlock,
            4,
            None,
        );
        for x in split_x..lot.x1 {
            d.upsert(
                x,
                lot.y0,
                EdgeSide::North,
                WallEdgeKind::FenceWire,
                MaterialClass::SheetSteel,
            );
            d.upsert(
                x,
                lot.y1,
                EdgeSide::North,
                WallEdgeKind::FenceWire,
                MaterialClass::SheetSteel,
            );
        }
        for y in lot.y0..lot.y1 {
            d.upsert(
                lot.x1,
                y,
                EdgeSide::West,
                WallEdgeKind::FenceWire,
                MaterialClass::SheetSteel,
            );
        }
        for &(px, py, side) in &[
            (lot.x0, door_y, EdgeSide::West),
            (split_x, door_y, EdgeSide::West),
            (lot.x1, door_y, EdgeSide::West),
            (lot.x0 + 2, lot.y1, EdgeSide::North),
        ] {
            d.upsert(
                px,
                py,
                side,
                WallEdgeKind::DoorOpen,
                MaterialClass::SheetSteel,
            );
        }
        if let Some(off) = office {
            let drywall =
                PartitionStyle::solid(MaterialClass::Drywall, true, MaterialClass::SheetSteel);
            d.h_partition(off.y1, off.x0, off.x1, &[off.x0 + 3], drywall);
            d.v_partition(off.x1, off.y0, off.y1, &[off.y0 + 2], drywall);
        }
    } else {
        b.surfaces
            .push(lot.polygon_feature(SurfaceFeatureKind::StainedConcreteFloor, 0, s + 3));
        let mut d = b.as_floor_draft();
        d.enclose_rect(lot, MaterialClass::ConcreteBlock, 4, None);
        d.upsert(
            lot.x0 + lot.w() / 2,
            lot.y1,
            EdgeSide::North,
            WallEdgeKind::DoorOpen,
            MaterialClass::SheetSteel,
        );
    }

    if has_substation {
        furnish_depot_warehouse(&mut b, lot, split_x, office, s);
        furnish_depot_substation(&mut b, lot, split_x, s);
    } else {
        b.as_floor_draft().place_batch(
            s + 10,
            &[
                PlaceSpec::at(PropKind::PalletRack, lot.x0 + 1, lot.y0 + 1),
                PlaceSpec::at(PropKind::DieselGenerator, lot.x1 - 2, lot.y1 - 2),
                PlaceSpec::at(PropKind::WoodCrate, lot.x0 + 1, lot.y1 - 2),
            ],
        );
    }
    furnish_depot_exterior(&mut b, lot, has_street);

    trim_floor_props_to_connected(
        w,
        h,
        LotBox::new(0, 0, w, h),
        &b.canvas.edges,
        &mut b.canvas.props,
    );
    prune_occluded_surfaces(&mut b.surfaces, w, h);

    let ac_x = if has_substation {
        split_x + 1
    } else {
        lot.x0 + 1
    };
    let surveillance_nodes = vec![
        make_surveillance_node(
            "cam-depot-alpr",
            "Depot Gatehouse ALPR Camera",
            SurveillanceNodeKind::AlprTrafficCamera,
            0,
            (lot.x0 * 100 + 50, (lot.y1 * 100 + 50).min(h * 100 - 100)),
            (180, 120, 1800),
            MessageVisibility::Public,
        ),
        make_surveillance_node(
            "arr-depot-acoustic",
            "500 kV Substation Acoustic Array",
            SurveillanceNodeKind::PassiveAcousticGunshotArray,
            0,
            (ac_x * 100 + 50, (lot.y0 + 1) * 100 + 50),
            (0, 360, 1800),
            MessageVisibility::Public,
        ),
    ];

    ProceduralSector {
        ground: b.canvas.into_floor_content(),
        floors: Vec::new(),
        active_floor: 0,
        faraday_zones: Vec::new(),
        surveillance_nodes,
    }
}

/// Generates one of the 4 canonical *Awakened* 2035 procedural tactical battlemaps.
#[must_use]
pub(crate) fn generate_awakened_sector(
    preset: SectorPreset,
    w: i32,
    h: i32,
    seed: i64,
) -> ProceduralSector {
    let (w, h) = clamp_sector_dims(w, h);
    match preset {
        SectorPreset::CommunityClinicAnnex => generate_community_clinic_annex(w, h, seed),
        SectorPreset::CorporateServerBunker => generate_corporate_server_bunker(w, h, seed),
        SectorPreset::SatyangSafehouse => generate_satyang_safehouse(w, h, seed),
        SectorPreset::BrownoutLogisticsDepot => generate_brownout_logistics_depot(w, h, seed),
        _ => ProceduralSector::default(),
    }
}
