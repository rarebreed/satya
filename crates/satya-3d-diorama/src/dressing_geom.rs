//! # 3D Diorama Geometry for Edge Walls & Multi-Cell Props (`map_3d_dressing_geom`)
//!
//! Companion to [`crate::wasm_client::map_3d_wgpu::build_tactical_diorama_vertices`]. It emits:
//! - **Thin edge walls** (`0.14m` thick) colored by [`MaterialClass`], with closed door slabs, open door
//!   leaves swung into the cell, and windows as waist-high sills (plus lintels in full-height mode).
//! - **Multi-cell props**: one body box per footprint, sized from the
//!   `satya_maps::map_dressing::PROP_CATALOG` height and albedo, with a lighter top cap. Trees get a
//!   canopy and cars a cabin. Tall props clamp to cutaway height when wall cutaway is on.

use crate::diorama_mesh::{push_box, push_quad};
use satya_3d_core::glb_model::GlbVertex;
use satya_3d_core::math::metric_to_world_xz;
use satya_maps_core::map_dressing::prop_spec;
use satya_schema::{EdgeSide, MaterialClass, PropKind, WallEdgeKind};

const WALL_HALF_THICK_M: f32 = 0.07;

#[allow(clippy::too_many_arguments)]
pub(crate) fn push_obb(
    verts: &mut Vec<GlbVertex>,
    cx: f32,
    cz: f32,
    y0: f32,
    y1: f32,
    hl: f32,
    hw: f32,
    rot_deg: i32,
    rgb: [f32; 3],
    zone_id: f32,
) {
    let rad = (rot_deg as f32).to_radians();
    let (ux, uz) = (rad.cos(), rad.sin());
    let (vx, vz) = (-uz, ux);
    let col = [rgb[0], rgb[1], rgb[2], 0.0];
    let pt = |lx: f32, y: f32, lz: f32| [cx + lx * ux + lz * vx, y, cz + lx * uz + lz * vz];
    let b0 = pt(-hl, y0, -hw);
    let b1 = pt(hl, y0, -hw);
    let b2 = pt(hl, y0, hw);
    let b3 = pt(-hl, y0, hw);
    let t0 = pt(-hl, y1, -hw);
    let t1 = pt(hl, y1, -hw);
    let t2 = pt(hl, y1, hw);
    let t3 = pt(-hl, y1, hw);
    push_quad(verts, [b3, b2, t2, t3], col, zone_id);
    push_quad(verts, [b1, b0, t0, t1], col, zone_id);
    push_quad(verts, [b2, b1, t1, t2], col, zone_id);
    push_quad(verts, [b0, b3, t3, t0], col, zone_id);
    push_quad(verts, [t3, t2, t1, t0], col, zone_id);
}

const fn material_rgb(m: MaterialClass) -> [f32; 3] {
    match m {
        MaterialClass::Brick => [0.55, 0.30, 0.24],
        MaterialClass::ConcreteBlock | MaterialClass::ReinforcedConcrete => [0.52, 0.53, 0.54],
        MaterialClass::SolidWood | MaterialClass::WoodFurniture => [0.50, 0.34, 0.20],
        MaterialClass::SheetSteel | MaterialClass::ArmorSteel | MaterialClass::Appliance => {
            [0.45, 0.50, 0.55]
        }
        MaterialClass::Drywall
        | MaterialClass::Glass
        | MaterialClass::Upholstery
        | MaterialClass::Ceramic
        | MaterialClass::Earth
        | MaterialClass::Foliage
        | MaterialClass::LiveWood
        | MaterialClass::VehicleBody => [0.80, 0.78, 0.72],
    }
}

/// Local-space OBB builder wrapping [`push_obb`] around one prop's world pivot and yaw.
pub(crate) struct PropObbBuilder<'a> {
    pub(crate) verts: &'a mut Vec<GlbVertex>,
    pub(crate) cx: f32,
    pub(crate) cz: f32,
    pub(crate) sn: f32,
    pub(crate) cs: f32,
    pub(crate) rot: i32,
}

impl PropObbBuilder<'_> {
    #[inline]
    pub(crate) fn pt(&self, lx: f32, lz: f32) -> (f32, f32) {
        (
            self.cx + lx * self.cs - lz * self.sn,
            self.cz + lx * self.sn + lz * self.cs,
        )
    }

    #[inline]
    pub(crate) fn obb(
        &mut self,
        local_xz: [f32; 2],
        y_span: [f32; 2],
        half_xz: [f32; 2],
        rgb: [f32; 3],
    ) {
        self.obb_zone(local_xz, y_span, half_xz, 0, rgb, 0.0);
    }

    #[inline]
    pub(crate) fn obb_min02(
        &mut self,
        local_xz: [f32; 2],
        y_span: [f32; 2],
        half_xz: [f32; 2],
        rgb: [f32; 3],
    ) {
        self.obb_zone(
            local_xz,
            y_span,
            [half_xz[0].max(0.02), half_xz[1].max(0.02)],
            0,
            rgb,
            0.0,
        );
    }

    #[inline]
    pub(crate) fn obb_zone(
        &mut self,
        local_xz: [f32; 2],
        y_span: [f32; 2],
        half_xz: [f32; 2],
        rot_offset_deg: i32,
        rgb: [f32; 3],
        zone_id: f32,
    ) {
        let (wx, wz) = self.pt(local_xz[0], local_xz[1]);
        push_obb(
            self.verts,
            wx,
            wz,
            y_span[0],
            y_span[1],
            half_xz[0],
            half_xz[1],
            self.rot + rot_offset_deg,
            rgb,
            zone_id,
        );
    }
}

/// Shared per-prop geometry context passed across 3D prop companions.
#[derive(Clone, Copy)]
pub(crate) struct PropBuildCtx<'a> {
    pub(crate) p: &'a satya_schema::MapPropPlacement,
    pub(crate) all_props: &'a [satya_schema::MapPropPlacement],
    pub(crate) cx: f32,
    pub(crate) cz: f32,
    pub(crate) hx: f32,
    pub(crate) hz: f32,
    pub(crate) top: f32,
    pub(crate) cutaway: bool,
    pub(crate) cell_m: f32,
    pub(crate) rgb: [f32; 3],
}

pub(crate) fn lighten(c: [f32; 3], k: f32) -> [f32; 3] {
    [
        (c[0] * k).min(1.0),
        (c[1] * k).min(1.0),
        (c[2] * k).min(1.0),
    ]
}

/// Appends edge-wall and prop geometry for `ui` (`wall_h_m` / `door_h_m` honor the cutaway toggle).
pub fn push_dressing_geometry(
    verts: &mut Vec<GlbVertex>,
    map: &satya_schema::GmMapUpdateRequest,
    wall_h_m: f32,
    door_h_m: f32,
) {
    crate::surfaces_geom::push_vector_surfaces_3d(verts, map);
    let (w, h) = (map.grid_width.max(1), map.grid_height.max(1));
    let s = map.cell_size_m();
    // Grid lattice point `(gx, gy)` -> world `(wx, wz)`.
    let lattice = |gx: f32, gy: f32| ((gx - w as f32 * 0.5) * s, (gy - h as f32 * 0.5) * s);

    for e in &map.wall_edges {
        let (ax, az) = lattice(e.x as f32, e.y as f32);
        // Edge runs +X for North edges and +Z for West edges.
        let (dir_x, dir_z) = match e.side {
            EdgeSide::North => (1.0, 0.0),
            EdgeSide::West => (0.0, 1.0),
        };
        let (mx, mz) = (ax + dir_x * s * 0.5, az + dir_z * s * 0.5);
        let half_len = s * 0.5 + WALL_HALF_THICK_M;
        let (hx, hz) = (
            dir_x * half_len + dir_z * WALL_HALF_THICK_M,
            dir_z * half_len + dir_x * WALL_HALF_THICK_M,
        );
        let wall_rgb = material_rgb(e.material);
        match e.kind {
            WallEdgeKind::Wall => {
                push_box(verts, mx, mz, 0.0, wall_h_m, hx, hz, wall_rgb, 0.0);
                push_box(
                    verts,
                    mx,
                    mz,
                    wall_h_m,
                    wall_h_m + 0.03,
                    hx,
                    hz,
                    lighten(wall_rgb, 1.25),
                    0.0,
                );
            }
            WallEdgeKind::DoorClosed => {
                let (dhx, dhz) = (
                    dir_x * s * 0.46 + dir_z * 0.03,
                    dir_z * s * 0.46 + dir_x * 0.03,
                );
                push_box(
                    verts,
                    mx,
                    mz,
                    0.0,
                    door_h_m,
                    dhx,
                    dhz,
                    [0.62, 0.40, 0.20],
                    0.0,
                );
            }
            WallEdgeKind::DoorOpen => {
                // Leaf hinged at the edge start, swung 90° into the owning cell (+Z for North, +X for West).
                let leaf = s * 0.46;
                let (lx, lz) = (
                    ax + dir_z * leaf + dir_x * 0.04,
                    az + dir_x * leaf + dir_z * 0.04,
                );
                let (lhx, lhz) = (dir_z * leaf + dir_x * 0.03, dir_x * leaf + dir_z * 0.03);
                push_box(
                    verts,
                    lx,
                    lz,
                    0.0,
                    door_h_m.min(0.9),
                    lhx,
                    lhz,
                    [0.62, 0.40, 0.20],
                    0.0,
                );
            }
            WallEdgeKind::Window => {
                push_box(
                    verts,
                    mx,
                    mz,
                    0.0,
                    0.9_f32.min(wall_h_m),
                    hx,
                    hz,
                    wall_rgb,
                    0.0,
                );
                push_box(
                    verts,
                    mx,
                    mz,
                    0.9_f32.min(wall_h_m),
                    0.94_f32.min(wall_h_m + 0.04),
                    hx,
                    hz,
                    [0.70, 0.86, 0.95],
                    0.0,
                );
                if wall_h_m > 2.0 {
                    push_box(verts, mx, mz, 2.05, wall_h_m, hx, hz, wall_rgb, 0.0);
                }
            }
            WallEdgeKind::FenceWood => {
                let wood_col = [0.58, 0.39, 0.22];
                // Fence posts at both ends + 2 horizontal rails.
                for (px, pz) in [(ax, az), (ax + dir_x * s, az + dir_z * s)] {
                    push_box(
                        verts,
                        px,
                        pz,
                        0.0,
                        1.45,
                        0.055,
                        0.055,
                        lighten(wood_col, 0.8),
                        0.0,
                    );
                }
                let (rhx, rhz) = (
                    dir_x * s * 0.5 + dir_z * 0.03,
                    dir_z * s * 0.5 + dir_x * 0.03,
                );
                push_box(verts, mx, mz, 0.45, 0.62, rhx, rhz, wood_col, 0.0);
                push_box(
                    verts,
                    mx,
                    mz,
                    1.05,
                    1.24,
                    rhx,
                    rhz,
                    lighten(wood_col, 1.08),
                    0.0,
                );
            }
            WallEdgeKind::FenceWire => {
                let post_col = [0.42, 0.46, 0.50];
                for (px, pz) in [(ax, az), (ax + dir_x * s, az + dir_z * s)] {
                    push_box(verts, px, pz, 0.0, 2.05, 0.04, 0.04, post_col, 0.0);
                }
                let (mhx, mhz) = (
                    dir_x * s * 0.5 + dir_z * 0.015,
                    dir_z * s * 0.5 + dir_x * 0.015,
                );
                // Top rail + airy mesh sheet band.
                push_box(verts, mx, mz, 1.98, 2.04, mhx, mhz, post_col, 0.0);
                push_box(verts, mx, mz, 0.15, 1.95, mhx, mhz, [0.58, 0.64, 0.68], 0.0);
            }
            WallEdgeKind::LowWallStone => {
                let stone = [0.55, 0.53, 0.50];
                let (shx, shz) = (
                    dir_x * (s * 0.5 + 0.08) + dir_z * 0.11,
                    dir_z * (s * 0.5 + 0.08) + dir_x * 0.11,
                );
                push_box(verts, mx, mz, 0.0, 1.08, shx, shz, stone, 0.0);
                push_box(
                    verts,
                    mx,
                    mz,
                    1.08,
                    1.15,
                    shx + 0.01,
                    shz + 0.01,
                    lighten(stone, 1.15),
                    0.0,
                );
            }
            WallEdgeKind::StallPartition => {
                let panel = [0.78, 0.81, 0.85];
                let (phx, phz) = (
                    dir_x * s * 0.48 + dir_z * 0.025,
                    dir_z * s * 0.48 + dir_x * 0.025,
                );
                // Raised steel cubicle divider starting 0.28m above ceramic floor.
                push_box(verts, mx, mz, 0.28, 1.98, phx, phz, panel, 0.0);
            }
        }
    }

    let cutaway = wall_h_m < 1.0;
    let (bw_m, bh_m) = map.board_size_m();
    let has_vector_surfaces = !map.surfaces.is_empty();
    for p in &map.props {
        if has_vector_surfaces
            && matches!(
                p.kind,
                PropKind::AsphaltDrive
                    | PropKind::StonePath
                    | PropKind::GravelPath
                    | PropKind::DirtPath
                    | PropKind::MulchBed
                    | PropKind::CreekWater
                    | PropKind::DrainageDitch
                    | PropKind::GardenBed
                    | PropKind::GardenEdging
            )
        {
            continue;
        }
        let spec = prop_spec(p.kind);
        let fp = p.footprint_m();
        let [cx, cz] = metric_to_world_xz(fp.cx_m, fp.cy_m, bw_m, bh_m);
        let (sw_m, sh_m) = (fp.span_w_m, fp.span_h_m);
        let (full_hx, full_hz) = (fp.hx_m, fp.hy_m);
        let inset = 0.06 * s;
        let (hx, hz) = ((full_hx - inset).max(0.05), (full_hz - inset).max(0.05));
        let rot = fp.rot_deg;
        let (sn, cs) = (fp.sin_rot, fp.cos_rot);
        let mut top = spec.height_cm as f32 / 100.0;
        if cutaway {
            top = top.min(0.95);
        }
        let rgb = crate::props_lab_urban::apply_prop_tint(spec.albedo_rgb, p.tint_rgb);
        let mut b = PropObbBuilder {
            verts,
            cx,
            cz,
            sn,
            cs,
            rot,
        };
        let ctx = PropBuildCtx {
            p,
            all_props: &map.props,
            cx,
            cz,
            hx,
            hz,
            top,
            cutaway,
            cell_m: s,
            rgb,
        };
        match p.kind {
            PropKind::Rug => b.obb([0.0, 0.0], [0.002, 0.012], [hx, hz], rgb),
            PropKind::ElevatedCatwalk => {
                // Raised industrial mezzanine stays at 1.48m even in cutaway view so platform height stays clear.
                b.obb_zone(
                    [0.0, 0.0],
                    [0.0, 1.48],
                    [full_hx * 0.98, full_hz * 0.98],
                    0,
                    [0.15, 0.21, 0.31],
                    -1.0,
                );
            }
            PropKind::HazardSpill => {
                b.obb([0.0, 0.0], [0.004, 0.028], [hx, hz], rgb);
            }
            PropKind::StructuralPillar => {
                b.obb([0.0, 0.0], [0.0, wall_h_m], [hx, hz], rgb);
                b.obb(
                    [0.0, 0.0],
                    [wall_h_m, wall_h_m + 0.03],
                    [hx * 0.96, hz * 0.96],
                    lighten(rgb, 1.25),
                );
            }
            PropKind::StonePath | PropKind::AsphaltDrive => {
                b.obb_zone([0.0, 0.0], [0.002, 0.014], [full_hx, full_hz], 0, rgb, -1.0);
            }
            PropKind::GravelPath => {
                b.obb_zone([0.0, 0.0], [0.003, 0.018], [full_hx, full_hz], 0, rgb, -3.0);
            }
            PropKind::DirtPath => {
                b.obb_zone([0.0, 0.0], [0.002, 0.014], [full_hx, full_hz], 0, rgb, -4.0);
            }
            PropKind::MulchBed => {
                b.obb_zone([0.0, 0.0], [0.003, 0.020], [full_hx, full_hz], 0, rgb, -5.0);
            }
            PropKind::CreekWater => {
                b.obb(
                    [0.0, 0.0],
                    [0.002, 0.015],
                    [full_hx, full_hz],
                    [0.46, 0.43, 0.36],
                );
                b.obb_zone(
                    [0.0, 0.0],
                    [0.004, 0.026],
                    [full_hx * 0.96, full_hz * 0.96],
                    0,
                    rgb,
                    -6.0,
                );
            }
            PropKind::DrainageDitch => {
                let (b1x, b1z) = b.pt(0.0, -full_hz + 0.08 * s);
                let (b2x, b2z) = b.pt(0.0, full_hz - 0.08 * s);
                push_obb(
                    b.verts,
                    b1x,
                    b1z,
                    0.0,
                    0.11,
                    full_hx,
                    0.08 * s,
                    rot,
                    [0.34, 0.27, 0.19],
                    -4.0,
                );
                push_obb(
                    b.verts,
                    b2x,
                    b2z,
                    0.0,
                    0.11,
                    full_hx,
                    0.08 * s,
                    rot,
                    [0.34, 0.27, 0.19],
                    -4.0,
                );
                b.obb_zone(
                    [0.0, 0.0],
                    [0.003, 0.022],
                    [full_hx, full_hz * 0.84],
                    0,
                    rgb,
                    -6.0,
                );
            }
            PropKind::FallenLog => {
                let hl = (sw_m.max(sh_m) - 0.12).max(0.4) * 0.5;
                let r = 0.23 * s;
                let log_top = top.min(0.62);
                b.obb([0.0, 0.0], [0.02, log_top * 0.86], [hl, r], rgb);
                b.obb(
                    [0.0, 0.0],
                    [log_top * 0.68, log_top],
                    [hl * 0.99, r * 0.68],
                    lighten(rgb, 1.15),
                );
                b.obb(
                    [0.0, 0.0],
                    [0.06, log_top * 0.72],
                    [hl + 0.015, r * 0.66],
                    [0.76, 0.62, 0.44],
                );
                b.obb_zone(
                    [0.0, 0.0],
                    [log_top - 0.01, log_top + 0.03],
                    [hl * 0.55, r * 0.45],
                    0,
                    [0.34, 0.50, 0.24],
                    -0.25,
                );
            }
            PropKind::DeskL => {
                let (bx, bz) = b.pt(0.0, -0.5);
                let (wx, wz) = b.pt(-0.5, 0.5);
                push_obb(
                    b.verts,
                    bx,
                    bz,
                    0.0,
                    top - 0.06,
                    (1.0 - inset).max(0.2),
                    (0.5 - inset).max(0.2),
                    rot,
                    [0.32, 0.26, 0.22],
                    0.0,
                );
                push_obb(
                    b.verts,
                    bx,
                    bz,
                    top - 0.06,
                    top,
                    (1.0 - inset).max(0.2),
                    (0.5 - inset).max(0.2),
                    rot,
                    rgb,
                    0.0,
                );
                push_obb(
                    b.verts,
                    wx,
                    wz,
                    0.0,
                    top - 0.06,
                    (0.5 - inset).max(0.2),
                    0.5,
                    rot,
                    [0.32, 0.26, 0.22],
                    0.0,
                );
                push_obb(
                    b.verts,
                    wx,
                    wz,
                    top - 0.06,
                    top,
                    (0.5 - inset).max(0.2),
                    0.5,
                    rot,
                    rgb,
                    0.0,
                );
                let (chx, chz) = b.pt(0.45, 0.45);
                push_obb(
                    b.verts,
                    chx,
                    chz,
                    0.0,
                    0.42,
                    0.10 * s,
                    0.10 * s,
                    rot,
                    [0.18, 0.20, 0.23],
                    0.0,
                );
                push_obb(
                    b.verts,
                    chx,
                    chz,
                    0.42,
                    0.48,
                    0.24 * s,
                    0.24 * s,
                    rot,
                    [0.22, 0.24, 0.28],
                    0.0,
                );
                push_obb(
                    b.verts,
                    chx,
                    chz,
                    0.48,
                    (top + 0.14).min(0.92),
                    0.22 * s,
                    0.08 * s,
                    rot,
                    [0.18, 0.20, 0.24],
                    0.0,
                );
            }
            PropKind::DeskT => {
                let (bx, bz) = b.pt(0.0, -0.5);
                let (px, pz) = b.pt(0.0, 0.5);
                push_obb(
                    b.verts,
                    bx,
                    bz,
                    0.0,
                    top - 0.06,
                    (1.5 - inset).max(0.3),
                    (0.5 - inset).max(0.2),
                    rot,
                    [0.32, 0.26, 0.22],
                    0.0,
                );
                push_obb(
                    b.verts,
                    bx,
                    bz,
                    top - 0.06,
                    top,
                    (1.5 - inset).max(0.3),
                    (0.5 - inset).max(0.2),
                    rot,
                    rgb,
                    0.0,
                );
                push_obb(
                    b.verts,
                    px,
                    pz,
                    0.0,
                    top - 0.06,
                    (0.5 - inset).max(0.2),
                    0.5,
                    rot,
                    [0.32, 0.26, 0.22],
                    0.0,
                );
                push_obb(
                    b.verts,
                    px,
                    pz,
                    top - 0.06,
                    top,
                    (0.5 - inset).max(0.2),
                    0.5,
                    rot,
                    rgb,
                    0.0,
                );
                for ox in [-0.95_f32, 0.95] {
                    let (chx, chz) = b.pt(ox, 0.45);
                    push_obb(
                        b.verts,
                        chx,
                        chz,
                        0.0,
                        0.42,
                        0.10 * s,
                        0.10 * s,
                        rot,
                        [0.18, 0.20, 0.23],
                        0.0,
                    );
                    push_obb(
                        b.verts,
                        chx,
                        chz,
                        0.42,
                        0.48,
                        0.24 * s,
                        0.24 * s,
                        rot,
                        [0.22, 0.24, 0.28],
                        0.0,
                    );
                }
            }
            PropKind::GardenBed => {
                b.obb([0.0, 0.0], [0.0, top], [hx, hz], [0.44, 0.29, 0.18]);
                b.obb_zone(
                    [0.0, 0.0],
                    [0.0, top + 0.02],
                    [hx * 0.86, hz * 0.86],
                    0,
                    [0.30, 0.21, 0.14],
                    -5.0,
                );
                for (ox, oz, bloom) in [
                    (-hx * 0.45, -hz * 0.25, [0.88, 0.34, 0.44]),
                    (0.0, hz * 0.20, [0.95, 0.76, 0.28]),
                    (hx * 0.45, -hz * 0.15, [0.64, 0.46, 0.88]),
                ] {
                    let (bx, bz) = b.pt(ox, oz);
                    push_obb(
                        b.verts,
                        bx,
                        bz,
                        top + 0.02,
                        top + 0.18,
                        hx * 0.22,
                        hz * 0.32,
                        rot,
                        [0.24, 0.48, 0.21],
                        -0.25,
                    );
                    push_obb(
                        b.verts,
                        bx,
                        bz,
                        top + 0.16,
                        top + 0.24,
                        0.08 * s,
                        0.08 * s,
                        rot,
                        bloom,
                        0.0,
                    );
                }
            }
            PropKind::GardenEdging => {
                let steps = (sw_m.max(sh_m) * 2.0).round().max(2.0) as i32;
                let span = sw_m;
                for i in 0..steps {
                    let t = (i as f32 + 0.5) / steps as f32 - 0.5;
                    let (sx, sz) = b.pt(t * span, 0.0);
                    let bh = if i % 2 == 0 { top } else { top * 0.88 };
                    push_obb(
                        b.verts,
                        sx,
                        sz,
                        0.0,
                        bh,
                        (span / steps as f32) * 0.44,
                        0.18 * s,
                        rot,
                        rgb,
                        0.0,
                    );
                }
            }
            PropKind::LargeTree => {
                b.obb([0.0, 0.0], [0.0, 0.45], [hx * 0.58, hz * 0.58], rgb);
                b.obb([0.0, 0.0], [0.0, top.min(2.3)], [hx * 0.42, hz * 0.42], rgb);
            }
            PropKind::MediumTree => {
                b.obb([0.0, 0.0], [0.0, 0.38], [hx * 0.52, hz * 0.52], rgb);
                b.obb(
                    [0.0, 0.0],
                    [0.0, top.min(1.95)],
                    [hx * 0.38, hz * 0.38],
                    rgb,
                );
            }
            PropKind::Car => {
                b.obb([0.0, 0.0], [0.15, 0.85], [hx, hz], rgb);
                b.obb(
                    [0.0, 0.0],
                    [0.85, top],
                    [hx * 0.86, hz * 0.55],
                    [0.20, 0.24, 0.30],
                );
            }
            PropKind::UtilityVan => {
                b.obb([0.0, 0.0], [0.16, 0.92], [hx, hz], rgb);
                b.obb(
                    [0.0, 0.0],
                    [0.92, top],
                    [hx * 0.90, hz * 0.78],
                    lighten(rgb, 0.92),
                );
            }
            PropKind::Hedge => {
                b.obb_zone([0.0, 0.0], [0.0, top], [hx, hz], 0, rgb, -0.25);
            }
            PropKind::Bush => {
                b.obb_zone(
                    [0.0, 0.0],
                    [0.0, top * 0.92],
                    [hx * 0.66, hz * 0.66],
                    0,
                    rgb,
                    -0.25,
                );
                b.obb_zone(
                    [0.0, 0.0],
                    [0.05, top],
                    [hx * 0.62, hz * 0.62],
                    45,
                    lighten(rgb, 1.12),
                    -0.25,
                );
            }
            PropKind::BarStool => {
                b.obb([0.0, 0.0], [0.0, top - 0.06], [0.05, 0.05], [0.22, 0.24, 0.27]);
                b.obb(
                    [0.0, 0.0],
                    [top - 0.06, top],
                    [full_hx * 0.82, full_hz * 0.82],
                    rgb,
                );
            }
            PropKind::Planter => {
                b.obb([0.0, 0.0], [0.0, top], [hx * 0.82, hz * 0.82], rgb);
            }
            PropKind::Stairwell => {
                let stair_h = if cutaway {
                    top.min(0.68)
                } else {
                    top.min(0.84)
                };
                b.obb(
                    [0.0, 0.0],
                    [0.0, 0.04],
                    [full_hx * 0.96, full_hz * 0.96],
                    [0.22, 0.24, 0.28],
                );
                let steps = 6;
                let step_d = (full_hz * 1.84) / steps as f32;
                for i in 0..steps {
                    let frac = (i as f32 + 0.5) / steps as f32 - 0.5;
                    let h = 0.08 + ((i + 1) as f32 / steps as f32) * (stair_h - 0.08);
                    let (tx, tz) = b.pt(0.0, frac * (full_hz * 1.84));
                    let col = if i % 2 == 0 { rgb } else { lighten(rgb, 1.12) };
                    push_obb(
                        b.verts,
                        tx,
                        tz,
                        0.04,
                        h,
                        hx * 0.86,
                        (step_d * 0.46).max(0.06),
                        rot,
                        col,
                        0.0,
                    );
                }
                for sx in [-(full_hx * 0.90), full_hx * 0.90] {
                    b.obb(
                        [sx, 0.0],
                        [0.04, stair_h + 0.14],
                        [0.04, full_hz * 0.92],
                        [0.58, 0.62, 0.68],
                    );
                }
            }
            PropKind::DisplayRack => {
                b.obb([0.0, 0.0], [0.0, 0.12], [hx, hz], [0.24, 0.27, 0.32]);
                b.obb(
                    [0.0, 0.0],
                    [0.12, top],
                    [hx * 0.96, (hz * 0.18).max(0.04)],
                    [0.34, 0.38, 0.44],
                );
                for frac in [0.36_f32, 0.68, 0.96] {
                    let y1 = (top * frac).max(0.16);
                    b.obb(
                        [0.0, 0.0],
                        [(y1 - 0.05).max(0.12), y1],
                        [hx, hz * 0.92],
                        rgb,
                    );
                }
            }
            PropKind::CheckoutCounter => {
                let cap = (top * 0.10).clamp(0.03, 0.08);
                b.obb([0.0, 0.0], [0.0, top - cap], [hx, hz], rgb);
                b.obb(
                    [0.0, 0.0],
                    [top - cap, top],
                    [hx * 0.99, hz * 0.99],
                    lighten(rgb, 1.18),
                );
                b.obb(
                    [-hx * 0.48, 0.0],
                    [top, (top + 0.24).min(1.05)],
                    [0.14, 0.10],
                    [0.16, 0.19, 0.24],
                );
            }
            PropKind::HospitalBed => {
                b.obb([0.0, 0.0], [0.14, 0.56], [hx, hz], [0.76, 0.80, 0.85]);
                b.obb(
                    [0.0, 0.0],
                    [0.56, 0.78],
                    [hx * 0.94, hz * 0.88],
                    [0.92, 0.95, 0.98],
                );
                b.obb(
                    [-hx * 0.62, 0.0],
                    [0.78, 0.92],
                    [hx * 0.22, hz * 0.74],
                    [0.97, 0.98, 1.0],
                );
            }
            PropKind::SurgicalTable => {
                b.obb(
                    [0.0, 0.0],
                    [0.0, 0.72],
                    [hx * 0.28, hz * 0.36],
                    [0.58, 0.64, 0.70],
                );
                b.obb(
                    [0.0, 0.0],
                    [0.72, top],
                    [hx * 0.92, hz * 0.82],
                    [0.64, 0.88, 0.84],
                );
            }
            PropKind::ImagingScanner => {
                b.obb(
                    [0.0, 0.0],
                    [0.0, top * 0.38],
                    [hx * 0.85, hz * 0.92],
                    [0.88, 0.91, 0.94],
                );
                for sx in [-hx * 0.58, hx * 0.58] {
                    b.obb(
                        [sx, 0.0],
                        [0.25, top],
                        [hx * 0.30, hz * 0.84],
                        [0.93, 0.95, 0.97],
                    );
                }
                b.obb(
                    [0.0, 0.0],
                    [top * 0.72, top],
                    [hx * 0.86, hz * 0.84],
                    [0.82, 0.88, 0.93],
                );
            }
            PropKind::PrivacyCurtain => {
                let c_top = if cutaway { top.min(0.68) } else { top };
                b.obb(
                    [0.0, 0.0],
                    [0.06, c_top],
                    [hx * 0.98, (hz * 0.22).max(0.05)],
                    rgb,
                );
            }
            PropKind::MallKiosk => {
                b.obb([0.0, 0.0], [0.0, top * 0.88], [hx * 0.96, hz * 0.96], rgb);
                b.obb(
                    [0.0, 0.0],
                    [top * 0.88, top],
                    [hx * 0.98, hz * 0.98],
                    [0.65, 0.82, 0.95],
                );
            }
            PropKind::ConveyorBelt => {
                b.obb(
                    [0.0, 0.0],
                    [0.0, top * 0.78],
                    [hx, hz * 0.92],
                    [0.36, 0.41, 0.47],
                );
                b.obb(
                    [0.0, 0.0],
                    [top * 0.78, top],
                    [hx * 0.98, hz * 0.74],
                    [0.18, 0.19, 0.22],
                );
            }
            PropKind::IndustrialPress => {
                b.obb([0.0, 0.0], [0.0, top * 0.42], [hx, hz], [0.32, 0.35, 0.39]);
                b.obb([0.0, 0.0], [top * 0.42, top], [hx * 0.82, hz * 0.78], rgb);
            }
            PropKind::PalletRack => {
                let rack_h = if cutaway { top.min(0.82) } else { top };
                for sx in [-hx * 0.88, hx * 0.88] {
                    b.obb(
                        [sx, 0.0],
                        [0.0, rack_h],
                        [0.09, hz * 0.90],
                        [0.86, 0.36, 0.12],
                    );
                }
                for frac in [0.36_f32, 0.74] {
                    let y0 = rack_h * frac;
                    b.obb(
                        [0.0, 0.0],
                        [y0, (y0 + 0.22).min(rack_h)],
                        [hx * 0.86, hz * 0.86],
                        [0.74, 0.56, 0.34],
                    );
                }
            }
            PropKind::Forklift => {
                let fork_h = if cutaway { top.min(0.84) } else { top };
                b.obb(
                    [-0.18, 0.0],
                    [0.14, (fork_h * 0.55).min(0.95)],
                    [hx * 0.65, hz * 0.88],
                    rgb,
                );
                b.obb(
                    [0.0, 0.0],
                    [0.55, fork_h],
                    [hx * 0.42, hz * 0.74],
                    [0.20, 0.22, 0.25],
                );
            }
            PropKind::ShippingContainer => {
                let hull_h = if cutaway { top.min(0.85) } else { top };
                b.obb([0.0, 0.0], [0.0, hull_h], [hx, hz], rgb);
                b.obb(
                    [0.0, 0.0],
                    [(hull_h - 0.08).max(0.05), hull_h + 0.02],
                    [hx * 0.96, hz * 0.94],
                    lighten(rgb, 1.14),
                );
            }
            PropKind::CropRow => {
                b.obb(
                    [0.0, 0.0],
                    [0.0, 0.14],
                    [hx * 0.96, hz * 0.82],
                    [0.36, 0.25, 0.16],
                );
                b.obb_zone(
                    [0.0, 0.0],
                    [0.14, top],
                    [hx * 0.90, hz * 0.68],
                    0,
                    rgb,
                    -0.25,
                );
            }
            PropKind::PlanterTable => {
                b.obb([0.0, 0.0], [0.0, top * 0.78], [hx * 0.94, hz * 0.92], rgb);
                b.obb_zone(
                    [0.0, 0.0],
                    [top * 0.78, top],
                    [hx * 0.88, hz * 0.80],
                    0,
                    [0.24, 0.48, 0.22],
                    -0.25,
                );
            }
            other if uses_generic_box_fallback(other) => {
                let cap = (top * 0.08).clamp(0.02, 0.06);
                b.obb([0.0, 0.0], [0.0, top - cap], [hx, hz], rgb);
                b.obb(
                    [0.0, 0.0],
                    [top - cap, top],
                    [hx * 0.98, hz * 0.98],
                    lighten(rgb, 1.22),
                );
            }
            _ => {
                let handled = crate::props_extra::push_extra_prop_3d(&mut b, &ctx)
                    || crate::props_lab_urban::push_lab_urban_prop_3d(&mut b, &ctx)
                    || crate::props_awakened::push_awakened_prop_3d(&mut b, &ctx)
                    || crate::props_packs::push_pack_prop_3d(&mut b, &ctx);
                debug_assert!(handled, "unhandled custom 3D prop {:?}", p.kind);
            }
        }
    }
}

/// Exhaustive compile-time classification ensuring every [`PropKind`] is routed either to a
/// dedicated 3D mesh builder or to the explicit 2-box generic fallback list.
const fn uses_generic_box_fallback(kind: PropKind) -> bool {
    match kind {
        PropKind::Sofa
        | PropKind::Loveseat
        | PropKind::Armchair
        | PropKind::CoffeeTable
        | PropKind::DiningTable
        | PropKind::RoundTable
        | PropKind::Booth
        | PropKind::Bed
        | PropKind::Desk
        | PropKind::Bookshelf
        | PropKind::Wardrobe
        | PropKind::KitchenCounter
        | PropKind::Stove
        | PropKind::Fridge
        | PropKind::BarCounter
        | PropKind::BackBarShelf
        | PropKind::PoolTable
        | PropKind::Jukebox
        | PropKind::Bathtub
        | PropKind::Toilet
        | PropKind::WoodCrate
        | PropKind::DrumCluster
        | PropKind::SteelShelving
        | PropKind::Boulder
        | PropKind::ParkBench
        | PropKind::PicnicTable
        | PropKind::Dumpster
        | PropKind::JerseyBarrier => true,

        // Inline or companion-dispatched custom 3D geometry:
        PropKind::AcUnit
        | PropKind::AirCompressor
        | PropKind::AirGappedTerminal
        | PropKind::AsphaltDrive
        | PropKind::AtmKiosk
        | PropKind::AwningCanopy
        | PropKind::BarStool
        | PropKind::BathroomSink
        | PropKind::BathroomTrashCan
        | PropKind::BatteryBankWall
        | PropKind::BbqGrill
        | PropKind::BioServerVat
        | PropKind::BiohazardBin
        | PropKind::BiometricTurnstile
        | PropKind::BrownstoneStoop
        | PropKind::BuffetCounter
        | PropKind::BusShelter
        | PropKind::Bush
        | PropKind::Car
        | PropKind::CargoPallet
        | PropKind::ChangingTable
        | PropKind::CheckoutCounter
        | PropKind::Chicken
        | PropKind::ClothingRack
        | PropKind::CncMill
        | PropKind::CommandConsole
        | PropKind::CommercialGrillHood
        | PropKind::CommercialPrepTable
        | PropKind::ConferenceTable
        | PropKind::ConservatorySpecimenIsland
        | PropKind::ConveyorBelt
        | PropKind::CopyMachine
        | PropKind::Cot
        | PropKind::Cow
        | PropKind::CreekWater
        | PropKind::CropRow
        | PropKind::CryoComputeCluster
        | PropKind::DeepFryerStation
        | PropKind::DeskClutter
        | PropKind::DeskL
        | PropKind::DeskLamp
        | PropKind::DeskT
        | PropKind::DieselGenerator
        | PropKind::DirtPath
        | PropKind::DisplayRack
        | PropKind::Dog
        | PropKind::DrainageDitch
        | PropKind::Dresser
        | PropKind::DriveThruMenuBoard
        | PropKind::DroneDockPad
        | PropKind::ElectricalSwitchgear
        | PropKind::ElevatedCatwalk
        | PropKind::ElevatorCar
        | PropKind::EspressoCounter
        | PropKind::EvaSuitLocker
        | PropKind::FallenLog
        | PropKind::FastFoodCounter
        | PropKind::FilingCabinet
        | PropKind::FireEscapeStairs
        | PropKind::FireExtinguisher
        | PropKind::FloorClothes
        | PropKind::FloorToys
        | PropKind::Forklift
        | PropKind::FumeHood
        | PropKind::GarbagePile
        | PropKind::GardenBed
        | PropKind::GardenEdging
        | PropKind::GardenShed
        | PropKind::Gazebo
        | PropKind::Goat
        | PropKind::GravelPath
        | PropKind::Gurney
        | PropKind::HayBaleStack
        | PropKind::HazardSpill
        | PropKind::Hedge
        | PropKind::Horse
        | PropKind::HospitalBed
        | PropKind::HostStand
        | PropKind::HotTub
        | PropKind::HullDebris
        | PropKind::HvTransformer
        | PropKind::ImagingScanner
        | PropKind::IndoorTrashCan
        | PropKind::IndustrialPress
        | PropKind::LabBench
        | PropKind::LargeFountain
        | PropKind::LargeTree
        | PropKind::LinenCart
        | PropKind::LinenCloset
        | PropKind::LivestockTrough
        | PropKind::MallKiosk
        | PropKind::MedicalCounter
        | PropKind::MediumFountain
        | PropKind::MediumTree
        | PropKind::MulchBed
        | PropKind::Nightstand
        | PropKind::NurseStation
        | PropKind::PadTransformer
        | PropKind::PalletRack
        | PropKind::PatioUmbrellaTable
        | PropKind::PharmacyCounter
        | PropKind::PickupTruck
        | PropKind::Pig
        | PropKind::Planter
        | PropKind::PlanterTable
        | PropKind::Printer3dStation
        | PropKind::PrivacyCurtain
        | PropKind::ReclinerChair
        | PropKind::RefrigeratedDisplayCase
        | PropKind::RoboticAssemblyArm
        | PropKind::RoundRug
        | PropKind::Rug
        | PropKind::RunnerRug
        | PropKind::SciFiCargoPod
        | PropKind::SecurityCameraMast
        | PropKind::ServerRack
        | PropKind::ServiceElevator
        | PropKind::ShippingContainer
        | PropKind::ShowerStall
        | PropKind::Silo
        | PropKind::SingleBed
        | PropKind::SmallFountain
        | PropKind::SnackVendingMachine
        | PropKind::SodaFountain
        | PropKind::SolderingStation
        | PropKind::SpaBath
        | PropKind::Stairwell
        | PropKind::StandingLamp
        | PropKind::Stereo
        | PropKind::StonePath
        | PropKind::StreetDebris
        | PropKind::StreetLamp
        | PropKind::StructuralPillar
        | PropKind::SurgicalTable
        | PropKind::SwitchbackStairwell
        | PropKind::TelemetryMonitor
        | PropKind::TestBench
        | PropKind::ToolChestWorkbench
        | PropKind::Tractor
        | PropKind::TrashCan
        | PropKind::TvStand
        | PropKind::Urinal
        | PropKind::UtilityVan
        | PropKind::VendingMachine
        | PropKind::WasherDryer
        | PropKind::WaterCooler
        | PropKind::WaterPurifierKiosk
        | PropKind::Wheelbarrow
        | PropKind::WiringJunctionBox => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use satya_maps::map_dressing::make_prop;
    use satya_maps::tactical_map::{SectorPreset, build_procedural_map_request};

    #[test]
    fn pack_props_beyond_legacy_dispatch_list_emit_detailed_geometry() {
        let mut map = build_procedural_map_request(
            "pack-3d-check",
            SectorPreset::ResidentialApartment,
            None,
            16,
            12,
            7,
        );
        map.props.clear();
        map.wall_edges.clear();
        map.surfaces.clear();
        for kind in [
            PropKind::FastFoodCounter,
            PropKind::PickupTruck,
            PropKind::DriveThruMenuBoard,
            PropKind::DeepFryerStation,
            PropKind::IndoorTrashCan,
            PropKind::SwitchbackStairwell,
            PropKind::FireEscapeStairs,
            PropKind::WiringJunctionBox,
            PropKind::PadTransformer,
        ] {
            map.props.clear();
            map.props.push(make_prop(kind, 4, 4, 0, None, 1));
            let mut verts = Vec::new();
            push_dressing_geometry(&mut verts, &map, 2.35, 2.25);
            // Generic fallback emits 2 boxes (2 * 30 = 60 vertices). Detailed pack props emit > 60.
            assert!(
                verts.len() > 60,
                "expected detailed 3D mesh (> 60 verts) for {kind:?}, got {}",
                verts.len()
            );
        }
        // Silo emits a 2-box stepped silo (60 verts) with top tier at 0.72*hx (distinct from 0.98*hx fallback).
        map.props.clear();
        map.props.push(make_prop(PropKind::Silo, 4, 4, 0, None, 1));
        let mut silo_verts = Vec::new();
        push_dressing_geometry(&mut silo_verts, &map, 2.35, 2.25);
        assert_eq!(silo_verts.len(), 60);
        let max_y = silo_verts
            .iter()
            .map(|v| v.position[1])
            .fold(0.0_f32, f32::max);
        assert!(max_y > 1.0, "expected tall Silo mesh, got max_y={max_y}");
    }

    #[test]
    fn all_prop_kinds_emit_geometry_without_panicking() {
        let mut map = build_procedural_map_request(
            "all-props-3d-check",
            SectorPreset::ResidentialApartment,
            None,
            16,
            12,
            1,
        );
        map.wall_edges.clear();
        map.surfaces.clear();
        for kind in PropKind::ALL {
            map.props.clear();
            map.props.push(make_prop(kind, 4, 4, 0, None, 1));
            let mut verts = Vec::new();
            push_dressing_geometry(&mut verts, &map, 2.35, 2.25);
            assert!(
                !verts.is_empty() || kind == PropKind::AwningCanopy,
                "expected 3D geometry for {kind:?}"
            );
        }
    }
}
