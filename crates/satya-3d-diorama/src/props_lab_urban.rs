//! # Medical, Laboratory, Bath, Elevator & Streetscape 3D Prop Meshes (`map_3d_props_lab_urban`)
//!
//! Companion to [`crate::dressing_geom`] and [`crate::props_extra`]
//! building multi-part 3D geometry for the 28 medical, lab/fabrication, vertical access,
//! bathroom/laundry, office, and urban streetscape [`PropKind`] variants, plus overhanging
//! striped [`PropKind::AwningCanopy`] translucent canopies.

use crate::dressing_geom::{PropBuildCtx, PropObbBuilder, lighten, push_obb};
use satya_3d_core::glb_model::GlbVertex;
use satya_3d_core::math::TRANSLUCENT_CANOPY_ZONE;
use satya_maps_core::map_dressing::prop_spec;
use satya_maps_core::tactical_map_geom::prop_contains_point;
use satya_schema::{MapPropPlacement, PropKind};

/// Blends an optional `#RRGGBB` prop tint into a base linear RGB albedo.
#[must_use]
pub(crate) fn apply_prop_tint(rgb: [f32; 3], tint: Option<[u8; 3]>) -> [f32; 3] {
    if let Some([tr, tg, tb]) = tint {
        let t = [tr as f32 / 255.0, tg as f32 / 255.0, tb as f32 / 255.0];
        [
            rgb[0] * 0.55 + t[0] * 0.45,
            rgb[1] * 0.55 + t[1] * 0.45,
            rgb[2] * 0.55 + t[2] * 0.45,
        ]
    } else {
        rgb
    }
}

fn is_work_surface_prop(kind: PropKind) -> bool {
    matches!(
        kind,
        PropKind::Desk
            | PropKind::DeskL
            | PropKind::DeskT
            | PropKind::LabBench
            | PropKind::DiningTable
            | PropKind::RoundTable
            | PropKind::CoffeeTable
            | PropKind::BarCounter
            | PropKind::NurseStation
            | PropKind::MedicalCounter
            | PropKind::KitchenCounter
            | PropKind::CheckoutCounter
            | PropKind::SolderingStation
            | PropKind::TestBench
            | PropKind::PlanterTable
    )
}

fn clutter_base_y_m(p: &MapPropPlacement, all_props: &[MapPropPlacement]) -> f32 {
    let (cx_m, cy_m) = p.center_m();
    if all_props.iter().any(|other| {
        is_work_surface_prop(other.kind) && prop_contains_point(other, cx_m, cy_m, false)
    }) {
        0.76
    } else {
        0.0
    }
}

/// Appends detailed opaque 3D geometry for medical, lab, elevator, bath, office, and urban props.
/// Returns `false` if `p.kind` belongs to another renderer module.
pub(crate) fn push_lab_urban_prop_3d(b: &mut PropObbBuilder<'_>, ctx: &PropBuildCtx<'_>) -> bool {
    let PropBuildCtx {
        p,
        all_props,
        hx,
        hz,
        top,
        cutaway,
        rgb,
        ..
    } = *ctx;
    let rot = b.rot;

    match p.kind {
        PropKind::Cot => {
            for lx in [-hx * 0.80, hx * 0.80] {
                for lz in [-hz * 0.72, hz * 0.72] {
                    b.obb([lx, lz], [0.0, 0.30], [0.03, 0.03], [0.34, 0.38, 0.42]);
                }
            }
            b.obb([0.0, 0.0], [0.28, 0.38], [hx * 0.96, hz * 0.92], rgb);
            b.obb(
                [-hx * 0.62, 0.0],
                [0.38, 0.46],
                [hx * 0.20, hz * 0.65],
                [0.88, 0.90, 0.92],
            );
        }
        PropKind::Gurney => {
            for lx in [-hx * 0.75, hx * 0.75] {
                for lz in [-hz * 0.68, hz * 0.68] {
                    b.obb([lx, lz], [0.0, 0.20], [0.04, 0.04], [0.22, 0.25, 0.28]);
                }
            }
            b.obb(
                [0.0, 0.0],
                [0.20, 0.56],
                [hx * 0.54, hz * 0.52],
                [0.58, 0.64, 0.70],
            );
            b.obb([0.0, 0.0], [0.56, 0.74], [hx * 0.96, hz * 0.90], rgb);
            b.obb(
                [-hx * 0.64, 0.0],
                [0.74, 0.84],
                [hx * 0.18, hz * 0.68],
                [0.96, 0.98, 1.0],
            );
            for sz in [-hz * 0.88, hz * 0.88] {
                b.obb(
                    [0.0, sz],
                    [0.66, 0.88],
                    [hx * 0.74, 0.025],
                    [0.12, 0.56, 0.84],
                );
            }
        }
        PropKind::ReclinerChair => {
            b.obb([0.0, 0.0], [0.0, 0.44], [hx * 0.88, hz * 0.86], rgb);
            b.obb(
                [0.0, -hz * 0.54],
                [0.44, top],
                [hx * 0.88, (hz * 0.28).max(0.10)],
                lighten(rgb, 0.88),
            );
            for sx in [-hx * 0.78, hx * 0.78] {
                b.obb(
                    [sx, 0.05],
                    [0.44, 0.62],
                    [0.10, hz * 0.72],
                    lighten(rgb, 0.82),
                );
            }
        }
        PropKind::MedicalCounter => {
            b.obb([0.0, 0.0], [0.0, 0.78], [hx, hz], [0.76, 0.80, 0.85]);
            b.obb(
                [0.0, 0.0],
                [0.78, top.min(0.88)],
                [hx * 1.02, hz * 1.02],
                rgb,
            );
            let (sx, sz) = b.pt(hx * 0.45, -hz * 0.15);
            push_obb(
                b.verts,
                sx,
                sz,
                0.86,
                0.90,
                0.22,
                0.18,
                rot,
                [0.58, 0.64, 0.70],
                0.0,
            );
            push_obb(
                b.verts,
                sx,
                sz,
                0.88,
                (top + 0.16).min(1.06),
                0.03,
                0.03,
                rot,
                [0.78, 0.84, 0.88],
                0.0,
            );
        }
        PropKind::NurseStation => {
            b.obb([0.0, 0.0], [0.0, 0.76], [hx, hz], rgb);
            b.obb(
                [0.0, -hz * 0.72],
                [0.76, top.min(1.12)],
                [hx * 0.96, 0.12],
                lighten(rgb, 1.10),
            );
            for mx in [-hx * 0.48, 0.0, hx * 0.48] {
                let (px, pz) = b.pt(mx, -hz * 0.26);
                push_obb(
                    b.verts,
                    px,
                    pz,
                    0.76,
                    (top + 0.18).min(1.14),
                    0.18,
                    0.03,
                    rot,
                    [0.16, 0.20, 0.26],
                    0.0,
                );
                push_obb(
                    b.verts,
                    px,
                    pz,
                    0.82,
                    (top + 0.14).min(1.10),
                    0.15,
                    0.035,
                    rot,
                    [0.22, 0.75, 0.96],
                    0.0,
                );
            }
        }
        PropKind::TelemetryMonitor => {
            b.obb(
                [0.0, 0.0],
                [0.0, 0.08],
                [hx * 0.64, hz * 0.64],
                [0.24, 0.28, 0.34],
            );
            b.obb(
                [0.0, 0.0],
                [0.08, (top * 0.72).max(0.65)],
                [0.04, 0.04],
                [0.68, 0.72, 0.78],
            );
            let (sx, sz) = b.pt(-0.08, -0.04);
            push_obb(
                b.verts,
                sx,
                sz,
                (top * 0.62).max(0.55),
                top.min(1.38),
                0.18,
                0.08,
                rot,
                [0.12, 0.16, 0.22],
                0.0,
            );
            push_obb(
                b.verts,
                sx,
                sz,
                (top * 0.66).max(0.60),
                (top - 0.04).max(0.66),
                0.14,
                0.09,
                rot,
                [0.16, 0.78, 0.36],
                0.0,
            );
        }
        PropKind::BiohazardBin => {
            let (bx, bz) = b.pt(-hx * 0.46, 0.0);
            push_obb(
                b.verts,
                bx,
                bz,
                0.0,
                top * 0.88,
                hx * 0.42,
                hz * 0.78,
                rot,
                rgb,
                0.0,
            );
            push_obb(
                b.verts,
                bx,
                bz,
                top * 0.88,
                top,
                hx * 0.44,
                hz * 0.80,
                rot,
                [0.95, 0.84, 0.18],
                0.0,
            );
            b.obb(
                [hx * 0.46, 0.0],
                [0.0, top * 0.92],
                [hx * 0.42, hz * 0.78],
                [0.18, 0.42, 0.78],
            );
        }
        PropKind::LinenCart => {
            b.obb([0.0, 0.0], [0.08, 0.16], [hx, hz], [0.60, 0.66, 0.72]);
            b.obb([0.0, 0.0], [0.16, top * 0.62], [hx * 0.90, hz * 0.86], rgb);
            b.obb(
                [0.0, 0.0],
                [top * 0.62, top],
                [hx * 0.86, hz * 0.82],
                [0.68, 0.84, 0.95],
            );
        }
        PropKind::ElevatorCar | PropKind::ServiceElevator => {
            let wall_top = if cutaway { top.min(0.95) } else { 2.35 };
            for sx in [-hx * 0.92, hx * 0.92] {
                b.obb([sx, 0.0], [0.0, wall_top], [0.07, hz], [0.42, 0.46, 0.52]);
            }
            b.obb(
                [0.0, -hz * 0.92],
                [0.0, wall_top],
                [hx, 0.07],
                [0.40, 0.44, 0.50],
            );
            b.obb_zone(
                [0.0, 0.0],
                [0.0, 0.04],
                [hx * 0.94, hz * 0.94],
                0,
                rgb,
                -1.0,
            );
            b.obb(
                [0.0, hz * 0.88],
                [0.04, wall_top * 0.92],
                [hx * 0.72, 0.03],
                [0.68, 0.73, 0.79],
            );
            let indicator_col = if p.kind == PropKind::ServiceElevator {
                [0.95, 0.76, 0.16]
            } else {
                [0.24, 0.80, 0.96]
            };
            b.obb(
                [0.0, hz * 0.88],
                [wall_top * 0.78, wall_top * 0.90],
                [0.22, 0.05],
                indicator_col,
            );
        }
        PropKind::LabBench => {
            for lx in [-hx * 0.82, hx * 0.82] {
                for lz in [-hz * 0.74, hz * 0.74] {
                    b.obb([lx, lz], [0.0, 0.76], [0.04, 0.04], [0.22, 0.26, 0.30]);
                }
            }
            b.obb([0.0, 0.0], [0.76, top.min(0.86)], [hx, hz], rgb);
            b.obb(
                [0.0, -hz * 0.55],
                [0.84, (top + 0.28).min(1.14)],
                [hx * 0.82, 0.12],
                [0.30, 0.36, 0.44],
            );
            b.obb(
                [hx * 0.42, 0.06],
                [0.86, 1.02],
                [0.06, 0.06],
                [0.24, 0.78, 0.95],
            );
        }
        PropKind::DeskClutter => {
            let y0 = clutter_base_y_m(p, all_props);
            b.obb_zone(
                [-hx * 0.36, -hz * 0.18],
                [y0, y0 + 0.03],
                [0.12, 0.16],
                -12,
                [0.94, 0.94, 0.92],
                0.0,
            );
            b.obb_zone(
                [0.02, hz * 0.20],
                [y0, y0 + 0.04],
                [0.16, 0.09],
                6,
                [0.24, 0.28, 0.34],
                0.0,
            );
            b.obb([hx * 0.46, hz * 0.18], [y0, y0 + 0.09], [0.045, 0.045], rgb);
        }
        PropKind::SolderingStation => {
            b.obb(
                [0.0, 0.0],
                [0.0, 0.74],
                [hx * 0.92, hz * 0.86],
                [0.20, 0.24, 0.28],
            );
            b.obb([0.0, 0.0], [0.74, 0.78], [hx, hz], [0.16, 0.52, 0.30]);
            b.obb(
                [-hx * 0.52, -hz * 0.35],
                [0.78, top.min(0.98)],
                [0.16, 0.14],
                rgb,
            );
            b.obb(
                [-hx * 0.52, -hz * 0.20],
                [0.84, 0.93],
                [0.08, 0.02],
                [0.24, 0.82, 0.98],
            );
        }
        PropKind::TestBench => {
            b.obb([0.0, 0.0], [0.0, 0.76], [hx, hz], rgb);
            let (ox, oz) = b.pt(-hx * 0.45, -hz * 0.22);
            push_obb(
                b.verts,
                ox,
                oz,
                0.76,
                (top + 0.20).min(1.12),
                0.28,
                0.20,
                rot,
                [0.14, 0.18, 0.24],
                0.0,
            );
            push_obb(
                b.verts,
                ox,
                oz,
                0.80,
                (top + 0.14).min(1.06),
                0.20,
                0.21,
                rot,
                [0.18, 0.86, 0.42],
                0.0,
            );
            b.obb(
                [hx * 0.40, -hz * 0.24],
                [0.76, (top + 0.14).min(1.04)],
                [0.24, 0.18],
                [0.22, 0.28, 0.36],
            );
        }
        PropKind::Printer3dStation => {
            b.obb([0.0, 0.0], [0.0, 0.74], [hx, hz], [0.28, 0.32, 0.38]);
            b.obb(
                [0.0, 0.0],
                [0.74, top.min(1.26)],
                [hx * 0.66, hz * 0.66],
                rgb,
            );
            b.obb(
                [0.0, 0.0],
                [0.76, 0.84],
                [hx * 0.48, hz * 0.48],
                [0.16, 0.68, 0.92],
            );
            b.obb(
                [hx * 0.56, 0.0],
                [0.94, top.min(1.18)],
                [0.08, 0.16],
                [0.52, 0.28, 0.82],
            );
        }
        PropKind::AirCompressor => {
            b.obb(
                [0.0, 0.0],
                [0.0, 0.14],
                [hx * 0.75, hz * 0.70],
                [0.18, 0.20, 0.24],
            );
            b.obb([0.0, 0.0], [0.14, top * 0.68], [hx * 0.90, hz * 0.64], rgb);
            b.obb(
                [0.0, 0.0],
                [top * 0.68, top],
                [hx * 0.42, hz * 0.46],
                [0.28, 0.32, 0.36],
            );
        }
        PropKind::CncMill => {
            b.obb([0.0, 0.0], [0.0, top], [hx * 0.88, hz * 0.92], rgb);
            b.obb(
                [0.0, 0.0],
                [0.56, (top * 0.82).max(0.64)],
                [hx * 0.66, hz * 0.95],
                [0.14, 0.20, 0.28],
            );
            let (px, pz) = b.pt(hx * 0.84, hz * 0.58);
            push_obb(
                b.verts,
                px,
                pz,
                0.72,
                top.min(1.24),
                0.12,
                0.14,
                rot,
                [0.14, 0.18, 0.24],
                0.0,
            );
            push_obb(
                b.verts,
                px,
                pz,
                0.84,
                top.min(1.12),
                0.09,
                0.15,
                rot,
                [0.22, 0.78, 0.96],
                0.0,
            );
        }
        PropKind::ServerRack => {
            b.obb([0.0, 0.0], [0.0, top], [hx, hz], rgb);
            b.obb(
                [0.0, 0.0],
                [0.08, top * 0.92],
                [hx * 0.86, hz * 1.03],
                [0.14, 0.19, 0.26],
            );
            b.obb(
                [0.0, hz * 1.04],
                [top * 0.72, top * 0.82],
                [hx * 0.55, 0.02],
                [0.20, 0.86, 0.98],
            );
        }
        PropKind::FumeHood => {
            b.obb([0.0, 0.0], [0.0, 0.78], [hx, hz], [0.68, 0.72, 0.78]);
            b.obb([0.0, 0.0], [0.78, top], [hx, hz * 0.94], rgb);
            b.obb(
                [0.0, hz * 0.94],
                [0.82, (top * 0.88).max(0.86)],
                [hx * 0.84, 0.03],
                [0.58, 0.84, 0.96],
            );
            b.obb(
                [0.0, 0.0],
                [top, (top + 0.18).min(if cutaway { 0.95 } else { 2.30 })],
                [0.18, 0.18],
                [0.54, 0.60, 0.66],
            );
        }
        PropKind::ShowerStall => {
            b.obb([0.0, 0.0], [0.0, 0.08], [hx, hz], rgb);
            b.obb_zone(
                [0.0, 0.0],
                [0.02, 0.09],
                [hx * 0.86, hz * 0.86],
                0,
                [0.62, 0.82, 0.92],
                -6.0,
            );
            let wall_h = if cutaway { top.min(0.82) } else { top };
            for (ox, oz, w, d) in [
                (-hx * 0.94, 0.0, 0.03, hz),
                (0.0, -hz * 0.94, hx, 0.03),
                (hx * 0.94, 0.0, 0.03, hz),
            ] {
                b.obb([ox, oz], [0.08, wall_h], [w, d], [0.76, 0.90, 0.98]);
            }
        }
        PropKind::SpaBath => {
            b.obb([0.0, 0.0], [0.0, top], [hx, hz], rgb);
            b.obb_zone(
                [0.0, 0.0],
                [top * 0.62, top + 0.015],
                [hx * 0.76, hz * 0.76],
                0,
                [0.20, 0.70, 0.86],
                -6.0,
            );
        }
        PropKind::LinenCloset => {
            b.obb([0.0, 0.0], [0.0, top], [hx, hz], rgb);
            b.obb(
                [0.0, 0.0],
                [0.06, top * 0.94],
                [hx * 0.92, hz * 1.03],
                lighten(rgb, 0.90),
            );
        }
        PropKind::WasherDryer => {
            let cap = 0.06;
            b.obb([0.0, 0.0], [0.0, top - cap], [hx, hz], rgb);
            b.obb(
                [0.0, 0.0],
                [top - cap, top],
                [hx * 1.01, hz * 1.01],
                lighten(rgb, 1.08),
            );
            for sx in [-hx * 0.48, hx * 0.48] {
                b.obb(
                    [sx, hz * 0.98],
                    [0.24, top * 0.74],
                    [(hx * 0.28).max(0.14), 0.03],
                    [0.18, 0.22, 0.28],
                );
            }
        }
        PropKind::SingleBed => {
            b.obb([0.0, 0.0], [0.0, 0.22], [hx, hz], [0.46, 0.30, 0.18]);
            b.obb([0.0, 0.0], [0.22, 0.48], [hx * 0.94, hz * 0.94], rgb);
            b.obb(
                [0.0, -hz * 0.90],
                [0.0, top.min(0.76)],
                [hx, 0.05],
                [0.40, 0.26, 0.15],
            );
            b.obb(
                [0.0, -hz * 0.62],
                [0.48, 0.58],
                [hx * 0.64, 0.16],
                [0.96, 0.97, 0.99],
            );
        }
        PropKind::FilingCabinet => {
            b.obb([0.0, 0.0], [0.0, top], [hx, hz], rgb);
            b.obb(
                [0.0, hz * 0.98],
                [0.12, top * 0.90],
                [hx * 0.84, 0.03],
                lighten(rgb, 1.15),
            );
        }
        PropKind::WaterCooler => {
            b.obb(
                [0.0, 0.0],
                [0.0, 0.76],
                [hx * 0.82, hz * 0.82],
                [0.88, 0.91, 0.94],
            );
            b.obb_zone(
                [0.0, 0.0],
                [0.76, top],
                [hx * 0.56, hz * 0.56],
                0,
                rgb,
                -6.0,
            );
        }
        PropKind::BrownstoneStoop => {
            let steps = 4;
            for i in 0..steps {
                let frac = (i as f32 + 0.5) / steps as f32 - 0.5;
                let h = 0.16 + (i as f32 + 1.0) * 0.14;
                let (sx, sz) = b.pt(0.0, -frac * (hz * 1.8));
                push_obb(
                    b.verts,
                    sx,
                    sz,
                    0.0,
                    h,
                    hx * 0.84,
                    (hz * 0.24).max(0.14),
                    rot,
                    if i % 2 == 0 { rgb } else { lighten(rgb, 1.10) },
                    -3.0,
                );
            }
            for side in [-hx * 0.90, hx * 0.90] {
                b.obb(
                    [side, 0.0],
                    [0.0, 0.84],
                    [0.06, hz * 0.95],
                    [0.22, 0.20, 0.22],
                );
            }
        }
        PropKind::AwningCanopy => {
            // Subtle sidewalk curb bar; full overhead striped canopy renders in push_awning_canopy_3d.
            b.obb(
                [0.0, -hz * 0.88],
                [0.0, 0.06],
                [hx, 0.04],
                [0.22, 0.24, 0.28],
            );
        }
        _ => return false,
    }
    true
}

/// Renders an overhead striped storefront [`PropKind::AwningCanopy`] inside the translucent canopy pass.
pub(crate) fn push_awning_canopy_3d(
    verts: &mut Vec<GlbVertex>,
    p: &MapPropPlacement,
    cx: f32,
    cz: f32,
) {
    if p.kind != PropKind::AwningCanopy {
        return;
    }
    let fp = p.footprint_m();
    let rot = fp.rot_deg;
    let rgb = apply_prop_tint(prop_spec(p.kind).albedo_rgb, p.tint_rgb);
    let stripes = ((fp.span_w_m / 0.35).round() as i32).max(4);
    let step_x = (fp.hx_m * 1.92) / stripes as f32;
    let (sn, cs) = (fp.sin_rot, fp.cos_rot);
    for i in 0..stripes {
        let ox = -fp.hx_m * 0.96 + (i as f32 + 0.5) * step_x;
        let px = cx + ox * cs;
        let pz = cz + ox * sn;
        let col = if i % 2 == 0 { rgb } else { [0.96, 0.93, 0.86] };
        push_obb(
            verts,
            px,
            pz,
            2.35,
            2.60,
            (step_x * 0.50).max(0.08),
            fp.hy_m * 0.96,
            rot,
            col,
            TRANSLUCENT_CANOPY_ZONE,
        );
    }
}
