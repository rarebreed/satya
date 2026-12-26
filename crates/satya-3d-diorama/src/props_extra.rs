//! # 3D Diorama Extra Props & Translucent Canopies (`map_3d_props_extra`)
//!
//! Companion to [`crate::dressing_geom`] that builds detailed 3D meshes for
//! the 23 extended residential, outdoor, and clutter [`PropKind`]s (`DeskLamp` .. `StreetDebris`),
//! and emits translucent overhanging canopies (`LargeTree`, `MediumTree`, `Gazebo` roof) in a
//! separate late layer drawn **after** character miniatures so tokens beneath canopies stay visible.

use crate::dressing_geom::{PropBuildCtx, PropObbBuilder, lighten, push_obb};
use satya_3d_core::glb_model::GlbVertex;
use satya_3d_core::math::TRANSLUCENT_CANOPY_ZONE;
use satya_3d_core::math::metric_to_world_xz;
use satya_maps_core::tactical_map_geom::tree_canopy_radius_m;
use satya_schema::PropKind;

/// Appends detailed opaque 3D geometry for `ctx.p` centered at world `(cx, cz)` if `p.kind` is one
/// of the 23 extended residential/outdoor/clutter props. Returns `false` for other kinds.
pub(crate) fn push_extra_prop_3d(b: &mut PropObbBuilder<'_>, ctx: &PropBuildCtx<'_>) -> bool {
    let PropBuildCtx {
        cx,
        cz,
        p,
        hx,
        hz,
        top,
        cutaway,
        cell_m,
        rgb,
        ..
    } = *ctx;
    let rot = b.rot;

    match p.kind {
        PropKind::DeskLamp => {
            b.obb([0.0, 0.0], [0.76, 0.80], [0.12, 0.12], [0.24, 0.24, 0.26]);
            b.obb([0.0, 0.0], [0.80, 1.02], [0.03, 0.03], [0.70, 0.58, 0.28]);
            b.obb(
                [0.0, 0.0],
                [1.00, 1.15_f32.min(top + 0.72)],
                [0.14, 0.14],
                rgb,
            );
        }
        PropKind::StandingLamp => {
            let h = if cutaway { top.min(0.88) } else { top };
            b.obb([0.0, 0.0], [0.0, 0.04], [0.20, 0.20], [0.22, 0.22, 0.24]);
            b.obb(
                [0.0, 0.0],
                [0.04, (h - 0.22).max(0.24)],
                [0.035, 0.035],
                [0.64, 0.54, 0.30],
            );
            b.obb(
                [0.0, 0.0],
                [(h - 0.26).max(0.24), h],
                [0.22, 0.22],
                [0.96, 0.90, 0.70],
            );
        }
        PropKind::Nightstand | PropKind::Dresser => {
            let cap = (top * 0.08).clamp(0.03, 0.06);
            b.obb([0.0, 0.0], [0.0, top - cap], [hx, hz * 0.88], rgb);
            b.obb(
                [0.0, 0.0],
                [top - cap, top],
                [hx * 1.02, hz * 0.90],
                lighten(rgb, 1.18),
            );
            b.obb(
                [0.0, hz * 0.86],
                [top * 0.48, top * 0.62],
                [hx * 0.45, 0.03],
                [0.78, 0.66, 0.34],
            );
        }
        PropKind::BathroomSink => {
            b.obb(
                [0.0, 0.0],
                [0.0, top * 0.86],
                [hx * 0.92, hz * 0.78],
                [0.46, 0.36, 0.28],
            );
            b.obb([0.0, 0.0], [top * 0.86, top], [hx * 0.96, hz * 0.84], rgb);
            b.obb(
                [0.0, 0.0],
                [top, top + 0.02],
                [hx * 0.56, hz * 0.44],
                [0.68, 0.86, 0.94],
            );
        }
        PropKind::FireExtinguisher => {
            b.obb([0.0, 0.0], [0.10, top.min(0.75)], [0.11, 0.11], rgb);
            b.obb(
                [0.0, 0.0],
                [top.min(0.75), top.min(0.84)],
                [0.05, 0.05],
                [0.16, 0.16, 0.18],
            );
        }
        PropKind::TvStand => {
            let cons_h = (top * 0.48).min(0.56);
            b.obb([0.0, 0.0], [0.0, cons_h], [hx * 0.98, hz * 0.72], rgb);
            b.obb(
                [0.0, -hz * 0.18],
                [cons_h, top],
                [hx * 0.86, 0.05],
                [0.09, 0.10, 0.13],
            );
        }
        PropKind::Stereo => {
            b.obb([0.0, 0.0], [0.0, top * 0.82], [hx * 0.44, hz * 0.72], rgb);
            for sx in [-hx * 0.72, hx * 0.72] {
                b.obb(
                    [sx, 0.0],
                    [0.0, top],
                    [hx * 0.22, hz * 0.76],
                    [0.15, 0.15, 0.17],
                );
            }
        }
        PropKind::RunnerRug => {
            b.obb([0.0, 0.0], [0.002, 0.012], [hx, hz * 0.82], rgb);
        }
        PropKind::RoundRug => {
            b.obb([0.0, 0.0], [0.002, 0.012], [hx * 0.86, hz * 0.86], rgb);
            b.obb_zone(
                [0.0, 0.0],
                [0.003, 0.014],
                [hx * 0.86, hz * 0.86],
                45,
                rgb,
                0.0,
            );
        }
        PropKind::SmallFountain | PropKind::MediumFountain | PropKind::LargeFountain => {
            let tiers = match p.kind {
                PropKind::SmallFountain => 1,
                PropKind::MediumFountain => 2,
                _ => 3,
            };
            let br = hx.min(hz) * 0.95;
            b.obb_zone([0.0, 0.0], [0.0, 0.34], [br, br], 0, rgb, -3.0);
            b.obb_zone([0.0, 0.0], [0.0, 0.34], [br, br], 45, rgb, -3.0);
            b.obb_zone(
                [0.0, 0.0],
                [0.02, 0.36],
                [br * 0.84, br * 0.84],
                0,
                [0.16, 0.62, 0.78],
                -6.0,
            );
            b.obb_zone(
                [0.0, 0.0],
                [0.34, top * 0.56],
                [br * 0.28, br * 0.28],
                0,
                lighten(rgb, 1.08),
                -3.0,
            );
            if tiers >= 2 {
                b.obb_zone(
                    [0.0, 0.0],
                    [top * 0.54, top * 0.72],
                    [br * 0.44, br * 0.44],
                    0,
                    rgb,
                    -3.0,
                );
            }
            if tiers >= 3 {
                b.obb_zone(
                    [0.0, 0.0],
                    [top * 0.72, top],
                    [br * 0.22, br * 0.22],
                    0,
                    lighten(rgb, 1.15),
                    -3.0,
                );
            }
        }
        PropKind::Gazebo => {
            let gr = hx.min(hz) * 0.92;
            b.obb_zone([0.0, 0.0], [0.0, 0.10], [gr, gr], 0, rgb, -3.0);
            b.obb_zone([0.0, 0.0], [0.0, 0.10], [gr, gr], 45, rgb, -3.0);
            let post_h = if cutaway { 0.88 } else { 2.28 };
            for i in 0..8 {
                let a = (i as f32 / 8.0) * std::f32::consts::TAU + std::f32::consts::TAU / 16.0;
                let (px, pz) = b.pt(a.cos() * gr * 0.90, a.sin() * gr * 0.90);
                push_obb(
                    b.verts,
                    px,
                    pz,
                    0.10,
                    post_h,
                    0.08,
                    0.08,
                    rot,
                    [0.36, 0.24, 0.14],
                    0.0,
                );
            }
        }
        PropKind::BbqGrill => {
            b.obb(
                [0.0, 0.0],
                [0.0, top * 0.72],
                [hx * 0.76, hz * 0.66],
                [0.16, 0.17, 0.19],
            );
            b.obb(
                [0.0, 0.0],
                [top * 0.72, top],
                [hx * 0.58, hz * 0.54],
                [0.22, 0.23, 0.25],
            );
        }
        PropKind::GardenShed => {
            let sh = if cutaway { top.min(0.86) } else { 2.10 };
            b.obb([0.0, 0.0], [0.0, sh], [hx * 0.94, hz * 0.94], rgb);
            if !cutaway {
                b.obb(
                    [0.0, 0.0],
                    [sh, sh + 0.25],
                    [hx * 0.98, hz * 0.98],
                    [0.32, 0.24, 0.18],
                );
                b.obb(
                    [0.0, 0.0],
                    [sh + 0.25, sh + 0.42],
                    [hx * 0.55, hz * 0.96],
                    [0.28, 0.21, 0.16],
                );
            }
        }
        PropKind::TrashCan => {
            let r = hx.min(hz) * 0.92;
            b.obb([0.0, 0.0], [0.0, top], [r, r], rgb);
            b.obb_zone([0.0, 0.0], [0.0, top], [r, r], 45, lighten(rgb, 1.08), 0.0);
        }
        PropKind::GarbagePile => {
            for (ox, oz, w, h) in [
                (-hx * 0.42, 0.0, 0.28, top),
                (0.05, 0.08, 0.30, top * 0.85),
                (hx * 0.44, -0.06, 0.25, top * 0.65),
            ] {
                b.obb([ox, oz], [0.0, h], [w, 0.26], rgb);
            }
        }
        PropKind::AcUnit => {
            b.obb([0.0, 0.0], [0.0, top], [hx * 0.82, hz * 0.76], rgb);
            b.obb(
                [0.0, 0.0],
                [top, top + 0.03],
                [0.24, 0.24],
                [0.18, 0.20, 0.23],
            );
        }
        PropKind::HotTub => match p.variant_seed & 3 {
            0 => {
                // CedarDeckTub: warm cedar cabinet + timber front step + aerated cyan water.
                b.obb([0.0, 0.0], [0.0, top], [hx * 0.94, hz * 0.94], rgb);
                b.obb(
                    [0.0, hz * 0.96],
                    [0.0, top * 0.34],
                    [hx * 0.52, 0.18],
                    [0.45, 0.30, 0.18],
                );
                b.obb_zone(
                    [0.0, 0.0],
                    [top * 0.82, top + 0.02],
                    [hx * 0.76, hz * 0.76],
                    0,
                    [0.18, 0.74, 0.88],
                    -6.0,
                );
            }
            1 => {
                // OctagonalTravertineSpa: 45-deg dual travertine OBB octagon + octagonal spa water.
                let r = hx.min(hz) * 0.86;
                let wr = r * 0.79;
                for ang in [rot, rot + 45] {
                    push_obb(
                        b.verts,
                        cx,
                        cz,
                        0.0,
                        top,
                        r,
                        r,
                        ang,
                        [0.85, 0.82, 0.76],
                        0.0,
                    );
                    push_obb(
                        b.verts,
                        cx,
                        cz,
                        top * 0.82,
                        top + 0.02,
                        wr,
                        wr,
                        ang,
                        [0.18, 0.74, 0.88],
                        -6.0,
                    );
                }
            }
            2 => {
                // SunkenMosaicGrotto: low travertine grotto slab, perimeter stones & sunken turquoise pool.
                b.obb(
                    [0.0, 0.0],
                    [0.0, top * 0.62],
                    [hx * 0.95, hz * 0.95],
                    [0.82, 0.79, 0.73],
                );
                for (bx, bz, br) in [
                    (-hx * 0.66, -hz * 0.62, 0.22),
                    (hx * 0.64, -hz * 0.54, 0.20),
                    (-hx * 0.56, hz * 0.62, 0.19),
                ] {
                    b.obb_zone(
                        [bx, bz],
                        [0.0, top * 1.04],
                        [br, br * 0.88],
                        24,
                        [0.52, 0.50, 0.47],
                        0.0,
                    );
                }
                b.obb_zone(
                    [0.0, 0.0],
                    [top * 0.42, top * 0.64],
                    [hx * 0.72, hz * 0.70],
                    0,
                    [0.14, 0.70, 0.84],
                    -6.0,
                );
            }
            _ => {
                // ModernArchitecturalSpa: charcoal architectural frame + porcelain bezel + flush water.
                b.obb(
                    [0.0, 0.0],
                    [0.0, top],
                    [hx * 0.96, hz * 0.96],
                    [0.18, 0.21, 0.24],
                );
                b.obb(
                    [0.0, 0.0],
                    [top * 0.80, top + 0.01],
                    [hx * 0.86, hz * 0.86],
                    [0.93, 0.95, 0.97],
                );
                b.obb_zone(
                    [0.0, 0.0],
                    [top * 0.86, top + 0.02],
                    [hx * 0.75, hz * 0.75],
                    0,
                    [0.20, 0.78, 0.90],
                    -6.0,
                );
            }
        },
        PropKind::FloorClothes | PropKind::FloorToys => {
            b.obb_zone(
                [0.0, 0.0],
                [0.004, top.max(0.06)],
                [0.24 * cell_m, 0.18 * cell_m],
                18,
                rgb,
                0.0,
            );
            b.obb_zone(
                [0.16, -0.10],
                [0.004, top.max(0.05)],
                [0.14 * cell_m, 0.14 * cell_m],
                42,
                lighten(rgb, 1.2),
                0.0,
            );
        }
        PropKind::StreetDebris => {
            b.obb_zone(
                [0.0, 0.0],
                [0.003, 0.05],
                [hx * 0.68, hz * 0.36],
                12,
                rgb,
                -4.0,
            );
            b.obb_zone(
                [hx * 0.42, 0.10],
                [0.003, 0.07],
                [0.18, 0.14],
                55,
                [0.58, 0.56, 0.52],
                -4.0,
            );
        }
        _ => return false,
    }
    true
}

/// Emits enlarged, translucent overhead canopies (`LargeTree`, `MediumTree`, and `Gazebo` roof)
/// after opaque geometry & miniatures so tokens underneath remain clearly visible.
pub fn push_translucent_canopies_3d(
    verts: &mut Vec<GlbVertex>,
    map: &satya_schema::GmMapUpdateRequest,
    wall_cutaway: bool,
) {
    if wall_cutaway {
        return;
    }
    let (bw_m, bh_m) = map.board_size_m();
    for p in &map.props {
        let fp = p.footprint_m();
        let [cx, cz] = metric_to_world_xz(fp.cx_m, fp.cy_m, bw_m, bh_m);
        match p.kind {
            PropKind::LargeTree => {
                let cr = tree_canopy_radius_m(p.kind);
                push_obb(
                    verts,
                    cx,
                    cz,
                    2.05,
                    3.85,
                    cr,
                    cr,
                    0,
                    [0.22, 0.40, 0.18],
                    TRANSLUCENT_CANOPY_ZONE,
                );
                push_obb(
                    verts,
                    cx,
                    cz,
                    2.20,
                    4.00,
                    cr * 0.94,
                    cr * 0.94,
                    45,
                    [0.26, 0.45, 0.21],
                    TRANSLUCENT_CANOPY_ZONE,
                );
                push_obb(
                    verts,
                    cx,
                    cz,
                    3.45,
                    4.65,
                    cr * 0.66,
                    cr * 0.66,
                    22,
                    [0.30, 0.52, 0.24],
                    TRANSLUCENT_CANOPY_ZONE,
                );
                push_obb(
                    verts,
                    cx + cr * 0.28,
                    cz - cr * 0.22,
                    2.45,
                    4.15,
                    cr * 0.54,
                    cr * 0.54,
                    15,
                    [0.28, 0.48, 0.22],
                    TRANSLUCENT_CANOPY_ZONE,
                );
            }
            PropKind::MediumTree => {
                let cr = tree_canopy_radius_m(p.kind);
                push_obb(
                    verts,
                    cx,
                    cz,
                    1.80,
                    3.35,
                    cr,
                    cr,
                    0,
                    [0.22, 0.43, 0.20],
                    TRANSLUCENT_CANOPY_ZONE,
                );
                push_obb(
                    verts,
                    cx,
                    cz,
                    1.95,
                    3.50,
                    cr * 0.92,
                    cr * 0.92,
                    45,
                    [0.27, 0.50, 0.24],
                    TRANSLUCENT_CANOPY_ZONE,
                );
                push_obb(
                    verts,
                    cx - cr * 0.14,
                    cz - cr * 0.14,
                    3.05,
                    3.95,
                    cr * 0.60,
                    cr * 0.60,
                    22,
                    [0.33, 0.56, 0.27],
                    TRANSLUCENT_CANOPY_ZONE,
                );
            }
            PropKind::Gazebo => {
                let gr = fp.hx_m.min(fp.hy_m) * 1.02;
                let rot = fp.rot_deg;
                push_obb(
                    verts,
                    cx,
                    cz,
                    2.28,
                    2.58,
                    gr,
                    gr,
                    rot,
                    [0.46, 0.34, 0.24],
                    TRANSLUCENT_CANOPY_ZONE,
                );
                push_obb(
                    verts,
                    cx,
                    cz,
                    2.28,
                    2.58,
                    gr,
                    gr,
                    rot + 45,
                    [0.46, 0.34, 0.24],
                    TRANSLUCENT_CANOPY_ZONE,
                );
                push_obb(
                    verts,
                    cx,
                    cz,
                    2.58,
                    2.88,
                    gr * 0.62,
                    gr * 0.62,
                    rot,
                    [0.52, 0.39, 0.28],
                    TRANSLUCENT_CANOPY_ZONE,
                );
                push_obb(
                    verts,
                    cx,
                    cz,
                    2.88,
                    3.10,
                    gr * 0.28,
                    gr * 0.28,
                    rot,
                    [0.58, 0.44, 0.30],
                    TRANSLUCENT_CANOPY_ZONE,
                );
            }
            PropKind::AwningCanopy => {
                crate::props_lab_urban::push_awning_canopy_3d(verts, p, cx, cz);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use satya_maps::map_dressing::make_prop;

    #[test]
    fn hot_tub_3d_emits_distinct_finite_meshes_across_all_four_spa_styles() {
        let mut vert_counts = Vec::new();
        for variant_seed in 0..4_u32 {
            let prop = make_prop(PropKind::HotTub, 4, 4, 0, None, variant_seed);
            let mut verts = Vec::new();
            let fp = prop.footprint_m();
            let mut b = PropObbBuilder {
                verts: &mut verts,
                cx: 5.0,
                cz: 5.0,
                sn: fp.sin_rot,
                cs: fp.cos_rot,
                rot: fp.rot_deg,
            };
            let ctx = PropBuildCtx {
                p: &prop,
                all_props: &[],
                cx: 5.0,
                cz: 5.0,
                hx: 0.9,
                hz: 0.9,
                top: 0.88,
                cutaway: false,
                cell_m: 1.0,
                rgb: [0.3, 0.4, 0.5],
            };
            assert!(push_extra_prop_3d(&mut b, &ctx));
            assert!(
                !verts.is_empty(),
                "HotTub style {variant_seed} emitted 0 verts"
            );
            assert!(verts.iter().all(|v| {
                v.position.iter().all(|c| c.is_finite()) && v.normal.iter().all(|c| c.is_finite())
            }));
            vert_counts.push(verts.len());
        }
        assert!(vert_counts[1] > vert_counts[0]);
        assert!(vert_counts[2] > vert_counts[0]);
    }
}
