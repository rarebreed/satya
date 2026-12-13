//! # Illustrated 2D Battlemap Renderer (`map_2d_art`)
//!
//! Draws the tactical map as a modern, hand-inked top-down battlemap: floor materials, hatched walls,
//! door swings, raised grating, hazard spills and theme-appropriate props, topped by a crisp tactical
//! overlay (`1.0m` grid, gait reach envelope, LoS ray, top-down tokens).
//!
//! `#tabletop-map-svg-fallback` holds two `<svg>` layers that share one `viewBox` (`64` units per cell):
//! - `#battlemap-art` is the static layer with filters. It is rebuilt only when its `data-art-key`
//!   (a hash of the tiles, size, seed and theme) changes.
//! - `#battlemap-overlay` is the dynamic layer. It is cheap to redraw on hover, selection and movement,
//!   and uses one pointer handler that maps clicks to `window.satyaClickMapCell(x, y)`.
//!
//! Phase 1+ renders continuous vector `wall_edges`, 360°-rotatable `props`, `theme_preset`, and `seed`.
//! [`BATTLEMAP_ART_THEMES`] is a `const` table, so other settings can add themes without touching the
//! composer. Prop glyphs live in [`crate::props`].

use crate::furniture::{push_furniture_glyph_with_mode, push_tree_canopy_glyph_with_mode};
use crate::props_awakened::push_spatial_overlays_svg;
use crate::surfaces::{push_ground_dressing_and_lanes_svg, push_landscaping_surfaces_svg};
use crate::textures::{BattlemapTextureMode, push_battlemap_material_defs_with_ground};
use crate::tokens::{BattlemapInkStyle, push_ink_style_filters, push_ink_style_finish};
use crate::walls::push_edge_walls_svg_with_mode;
use satya_maps::map_dressing::prop_spec;
use satya_schema::GmMapUpdateRequest;
use satya_schema::PropKind;
use std::fmt::Write as _;

/// SVG user units per `1.0m` grid cell.
pub const BATTLEMAP_CELL_PX: i32 = 64;
/// Exterior margin around the board so perimeter edge walls are not clipped.
pub const BATTLEMAP_PAD_PX: i32 = 12;
pub const CELL_F: f32 = BATTLEMAP_CELL_PX as f32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattlemapFloorPattern {
    Hardwood,
    PolishedConcrete,
    VinylTile,
    Asphalt,
    StainedConcrete,
    Grass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattlemapWallStyle {
    /// Architectural floorplan poché (solid hatched wall mass).
    Poche,
    /// Building blocks seen from above (roof slab, parapet, HVAC units).
    Rooftop,
}

/// One visual theme: palette, materials and prop vocabulary for a setting or location type.
#[derive(Debug, Clone, Copy)]
pub struct BattlemapArtTheme {
    pub id: &'static str,
    pub label: &'static str,
    pub floor: BattlemapFloorPattern,
    pub floor_base: &'static str,
    pub floor_line: &'static str,
    pub wall_style: BattlemapWallStyle,
    pub wall_fill: &'static str,
    pub wall_hatch: &'static str,
    pub door_fill: &'static str,
    pub platform_fill: &'static str,
    pub is_indoor: bool,
    pub lane_markings: bool,
    pub floor_stains: bool,
    /// Grid-overlay ink (dark on light floors, light on asphalt).
    pub grid_ink: &'static str,
}

/// Canonical battlemap themes (modern-day defaults). Add rows here to support other settings.
pub const BATTLEMAP_ART_THEMES: &[BattlemapArtTheme] = &[
    BattlemapArtTheme {
        id: "modern_interior",
        label: "Modern Interior (Apartment / Condo)",
        floor: BattlemapFloorPattern::Hardwood,
        floor_base: "#c8a57e",
        floor_line: "#8a6a4a",
        wall_style: BattlemapWallStyle::Poche,
        wall_fill: "#3b3835",
        wall_hatch: "#5a5550",
        door_fill: "#9a6b43",
        platform_fill: "#8e969c",
        is_indoor: true,
        lane_markings: false,
        floor_stains: false,
        grid_ink: "#1f1b16",
    },
    BattlemapArtTheme {
        id: "office_interior",
        label: "Corporate Office Suite",
        floor: BattlemapFloorPattern::VinylTile,
        floor_base: "#d4d8dc",
        floor_line: "#aeb5bc",
        wall_style: BattlemapWallStyle::Poche,
        wall_fill: "#363b42",
        wall_hatch: "#525963",
        door_fill: "#7c8b99",
        platform_fill: "#8e969c",
        is_indoor: true,
        lane_markings: false,
        floor_stains: false,
        grid_ink: "#1c2026",
    },
    BattlemapArtTheme {
        id: "industrial",
        label: "Industrial / Warehouse",
        floor: BattlemapFloorPattern::PolishedConcrete,
        floor_base: "#bdb9b0",
        floor_line: "#8f8a80",
        wall_style: BattlemapWallStyle::Poche,
        wall_fill: "#45474a",
        wall_hatch: "#606368",
        door_fill: "#6f7d88",
        platform_fill: "#7a8288",
        is_indoor: true,
        lane_markings: false,
        floor_stains: false,
        grid_ink: "#1f1b16",
    },
    BattlemapArtTheme {
        id: "clinic",
        label: "Clinic / Hospital Ward",
        floor: BattlemapFloorPattern::VinylTile,
        floor_base: "#e2e5e1",
        floor_line: "#b9bfbb",
        wall_style: BattlemapWallStyle::Poche,
        wall_fill: "#4a4f55",
        wall_hatch: "#676d73",
        door_fill: "#7b8f9e",
        platform_fill: "#9aa3a8",
        is_indoor: true,
        lane_markings: false,
        floor_stains: false,
        grid_ink: "#1f1b16",
    },
    BattlemapArtTheme {
        id: "urban_street",
        label: "Urban Street",
        floor: BattlemapFloorPattern::Asphalt,
        floor_base: "#55585c",
        floor_line: "#3f4246",
        wall_style: BattlemapWallStyle::Rooftop,
        wall_fill: "#6a6661",
        wall_hatch: "#837e77",
        door_fill: "#8a6a4a",
        platform_fill: "#7c8389",
        is_indoor: false,
        lane_markings: true,
        floor_stains: false,
        grid_ink: "#f4f1ea",
    },
    BattlemapArtTheme {
        id: "derelict_industrial",
        label: "Derelict Industrial",
        floor: BattlemapFloorPattern::StainedConcrete,
        floor_base: "#a8a397",
        floor_line: "#7d786d",
        wall_style: BattlemapWallStyle::Poche,
        wall_fill: "#3e3c39",
        wall_hatch: "#5b5853",
        door_fill: "#6b5b4a",
        platform_fill: "#6e6a63",
        is_indoor: true,
        lane_markings: false,
        floor_stains: true,
        grid_ink: "#1f1b16",
    },
    BattlemapArtTheme {
        id: "bar_interior",
        label: "Bar / Tavern Interior",
        floor: BattlemapFloorPattern::Hardwood,
        floor_base: "#8a6646",
        floor_line: "#5a3f29",
        wall_style: BattlemapWallStyle::Poche,
        wall_fill: "#33302c",
        wall_hatch: "#4f4a44",
        door_fill: "#7a4f2f",
        platform_fill: "#6e6a63",
        is_indoor: true,
        lane_markings: false,
        floor_stains: true,
        grid_ink: "#1f1b16",
    },
    BattlemapArtTheme {
        id: "park_grounds",
        label: "Park / Estate Grounds",
        floor: BattlemapFloorPattern::Grass,
        floor_base: "#7d9a5a",
        floor_line: "#5c7840",
        wall_style: BattlemapWallStyle::Poche,
        wall_fill: "#5b554e",
        wall_hatch: "#787168",
        door_fill: "#4a4e52",
        platform_fill: "#8f897e",
        is_indoor: false,
        lane_markings: false,
        floor_stains: false,
        grid_ink: "#1c2214",
    },
];

/// Maps engine `SectorPreset` codes onto modern-day art themes until presets carry an explicit theme.
const PRESET_ART_THEME_MAP: &[(&str, &str)] = &[
    ("orbital_airlock", "industrial"),
    ("docking_bay", "industrial"),
    ("med_lab", "clinic"),
    ("urban_crossroads", "urban_street"),
    ("derelict_corridor", "derelict_industrial"),
    ("residential_apartment", "modern_interior"),
    ("office_floor", "office_interior"),
    ("corner_bar", "bar_interior"),
    ("fast_food_restaurant", "urban_street"),
    ("bistro_diner", "bar_interior"),
    ("fine_dining_restaurant", "bar_interior"),
    ("wooded_park", "park_grounds"),
    ("garden_estate", "park_grounds"),
    ("woodland_creek", "park_grounds"),
    ("roadside_ditch", "park_grounds"),
    ("urban_residential", "urban_street"),
    ("projects_high_density", "urban_street"),
    ("suburban_neighborhood", "park_grounds"),
    ("rural_countryside", "park_grounds"),
    ("luxury_mansion", "park_grounds"),
    ("downtown_commercial", "urban_street"),
    ("hospital", "clinic"),
    ("shopping_plaza", "urban_street"),
    ("shopping_mall", "office_interior"),
    ("farms", "park_grounds"),
    ("botanical_garden", "park_grounds"),
    ("manufacturing_plant", "industrial"),
    ("warehouse", "industrial"),
    ("community_clinic_annex", "clinic"),
    ("corporate_server_bunker", "industrial"),
    ("satyang_safehouse", "modern_interior"),
    ("brownout_logistics_depot", "industrial"),
    ("urban_back_alley", "urban_street"),
    ("parking_garage", "industrial"),
];

pub fn battlemap_theme_for_map(
    map: &satya_schema::GmMapUpdateRequest,
) -> &'static BattlemapArtTheme {
    if map.active_floor < 0 {
        return battlemap_theme_for_preset(Some("industrial"));
    } else if map.active_floor > 0 {
        return battlemap_theme_for_preset(Some("modern_interior"));
    }
    battlemap_theme_for_preset(map.theme_preset.as_deref())
}

/// Resolves a theme from a `theme_preset` that is either a theme `id` or a mapped `SectorPreset` code.
/// Falls back to `modern_interior`.
#[must_use]
pub fn battlemap_theme_for_preset(code: Option<&str>) -> &'static BattlemapArtTheme {
    let code = code.unwrap_or_default().trim();
    let theme_id = PRESET_ART_THEME_MAP
        .iter()
        .find(|(p, _)| *p == code)
        .map_or(code, |(_, t)| *t);
    BATTLEMAP_ART_THEMES
        .iter()
        .find(|t| t.id == theme_id)
        .unwrap_or(&BATTLEMAP_ART_THEMES[0])
}

#[must_use]
pub fn map_grid_dims(map: &GmMapUpdateRequest) -> (i32, i32) {
    (map.grid_width.max(1), map.grid_height.max(1))
}

/// Merged boundary-edge path (`d`) around every cell where `inside(x, y)` is true. Out-of-bounds counts
/// as outside. Collinear unit edges are merged into long `H`/`V` runs for clean, inkable strokes.
#[must_use]
pub fn battlemap_boundary_path(w: i32, h: i32, inside: impl Fn(i32, i32) -> bool) -> String {
    let at = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && inside(x, y);
    let c = BATTLEMAP_CELL_PX;
    let mut d = String::new();
    for y in 0..=h {
        let mut run: Option<i32> = None;
        for x in 0..=w {
            let edge = x < w && at(x, y - 1) != at(x, y);
            match (edge, run) {
                (true, None) => run = Some(x),
                (false, Some(x0)) => {
                    let _ = write!(d, "M{} {}H{}", x0 * c, y * c, x * c);
                    run = None;
                }
                _ => {}
            }
        }
    }
    for x in 0..=w {
        let mut run: Option<i32> = None;
        for y in 0..=h {
            let edge = y < h && at(x - 1, y) != at(x, y);
            match (edge, run) {
                (true, None) => run = Some(y),
                (false, Some(y0)) => {
                    let _ = write!(d, "M{} {}V{}", x * c, y0 * c, y * c);
                    run = None;
                }
                _ => {}
            }
        }
    }
    d
}

/// Union of axis-aligned cell squares (`d`) for every cell where `inside(x, y)` is true.
pub(crate) fn battlemap_cell_rects_path(
    w: i32,
    h: i32,
    inside: impl Fn(i32, i32) -> bool,
) -> String {
    let c = BATTLEMAP_CELL_PX;
    let mut d = String::new();
    for y in 0..h {
        for x in 0..w {
            if inside(x, y) {
                let _ = write!(d, "M{} {}h{c}v{c}h-{c}z", x * c, y * c);
            }
        }
    }
    d
}

/// FNV-1a hash over everything the static vector art layer depends on (`wall_edges`, `props`, theme, ink).
#[must_use]
pub fn battlemap_art_cache_key_for_map(
    map: &GmMapUpdateRequest,
    ink_style: BattlemapInkStyle,
    texture_mode: BattlemapTextureMode,
) -> String {
    const fn fnv(h: u64, b: u64) -> u64 {
        (h ^ b).wrapping_mul(0x0100_0000_01B3)
    }
    let (w, h) = map_grid_dims(map);
    let theme = battlemap_theme_for_map(map);
    let mut acc = fnv(0xCBF2_9CE4_8422_2325, w as u64);
    acc = fnv(acc, h as u64);
    acc = fnv(acc, map.seed.unwrap_or(0) as u64);
    acc = fnv(acc, map.active_floor as u64);
    for b in theme.id.bytes() {
        acc = fnv(acc, u64::from(b));
    }
    for b in ink_style.as_str().bytes() {
        acc = fnv(acc, u64::from(b));
    }
    for b in texture_mode.as_str().bytes() {
        acc = fnv(acc, u64::from(b));
    }
    if let Some(ov) = map.ground_floor_override.as_deref() {
        for b in ov.bytes() {
            acc = fnv(acc, u64::from(b) ^ 0x55);
        }
    }
    if let Some(rgb) = map.ground_tint_rgb {
        acc = fnv(
            acc,
            (u64::from(rgb[0]) << 16) | (u64::from(rgb[1]) << 8) | u64::from(rgb[2]) | 0x100_0000,
        );
    }
    for e in &map.wall_edges {
        for v in [
            e.x as u64,
            e.y as u64,
            e.side as u64,
            e.kind as u64,
            e.material as u64,
        ] {
            acc = fnv(acc, v);
        }
    }
    for p in &map.props {
        let (cx_cm, cy_cm) = p.center_cm();
        let (sw_cm, sh_cm) = p.local_span_cm();
        for v in [
            p.kind as u64,
            cx_cm as u64,
            cy_cm as u64,
            sw_cm as u64,
            sh_cm as u64,
            p.rotation_deg as u64,
            u64::from(p.variant_seed),
            u64::from(p.decorative),
            p.tint_rgb.map_or(0, |c| {
                0x100_0000 | (u64::from(c[0]) << 16) | (u64::from(c[1]) << 8) | u64::from(c[2])
            }),
        ] {
            acc = fnv(acc, v);
        }
    }
    for s in &map.surfaces {
        for v in [
            s.kind as u64,
            s.shape as u64,
            s.width_cm as u64,
            s.border_style_cm as u64,
            u64::from(s.variant_seed),
            s.tint_rgb.map_or(0, |c| {
                0x100_0000 | (u64::from(c[0]) << 16) | (u64::from(c[1]) << 8) | u64::from(c[2])
            }),
        ] {
            acc = fnv(acc, v);
        }
        for pt in &s.points_cm {
            acc = fnv(acc, pt.x_cm as u64);
            acc = fnv(acc, pt.y_cm as u64);
        }
    }
    acc = fnv(acc, map.ambient_light_delta_ext as u64);
    for z in &map.faraday_zones {
        for b in z.zone_id.bytes() {
            acc = fnv(acc, u64::from(b));
        }
        for v in [
            z.floor_index,
            z.x0_cm,
            z.y0_cm,
            z.x1_cm,
            z.y1_cm,
            i32::from(z.attenuation_db),
        ] {
            acc = fnv(acc, v as u64);
        }
    }
    for n in &map.surveillance_nodes {
        for b in n.node_id.bytes().chain(n.node_kind_code.as_str().bytes()) {
            acc = fnv(acc, u64::from(b));
        }
        for v in [
            n.floor_index,
            n.x_cm,
            n.y_cm,
            n.facing_deg,
            n.fov_deg,
            n.range_cm,
            i32::from(n.powered),
            match n.visibility {
                satya_schema::MessageVisibility::Public => 0,
                satya_schema::MessageVisibility::Private => 1,
                satya_schema::MessageVisibility::GmOnly => 2,
                satya_schema::MessageVisibility::HostOnly => 3,
            },
        ] {
            acc = fnv(acc, v as u64);
        }
    }
    format!("{acc:016x}")
}

fn push_defs(
    out: &mut String,
    t: &BattlemapArtTheme,
    style: BattlemapInkStyle,
    tex_mode: BattlemapTextureMode,
    seed: i64,
    ground_override: Option<&str>,
    ground_tint_rgb: Option<[u8; 3]>,
) {
    out.push_str("<defs>");
    push_battlemap_material_defs_with_ground(
        out,
        t,
        tex_mode,
        seed,
        ground_override,
        ground_tint_rgb,
    );
    push_ink_style_filters(out, style);
    out.push_str("</defs>");
}

/// Static illustrated art layer (inner markup of `#battlemap-art`).
#[must_use]
pub fn format_battlemap_art_layer_for_map(
    map: &GmMapUpdateRequest,
    style: BattlemapInkStyle,
    tex_mode: BattlemapTextureMode,
) -> String {
    let t = battlemap_theme_for_map(map);
    let (w, h) = map_grid_dims(map);
    let (vw, vh) = (w * BATTLEMAP_CELL_PX, h * BATTLEMAP_CELL_PX);
    let seed = map.seed.unwrap_or(42);
    let mut out = String::with_capacity(48 * 1024);
    push_defs(
        &mut out,
        t,
        style,
        tex_mode,
        seed,
        map.ground_floor_override.as_deref(),
        map.ground_tint_rgb,
    );

    // 1. Exterior margin, floor material + large-scale tonal mottling
    let pad = BATTLEMAP_PAD_PX;
    let _ = write!(
        out,
        r##"<rect x="-{pad}" y="-{pad}" width="{}" height="{}" fill="{}"/>"##,
        vw + 2 * pad,
        vh + 2 * pad,
        style.margin_fill(),
    );
    if style.uses_color_tint() {
        out.push_str(r#"<g filter="url(#bm-tint)">"#);
    }
    let _ = write!(
        out,
        r##"<rect width="{vw}" height="{vh}" fill="url(#bm-floor)"/><rect width="{vw}" height="{vh}" filter="url(#bm-mottle)"/>"##,
    );

    // 1b. Merged paved roadways, organic landscaping surfaces, rugs, catwalks, and hazard spills
    let has_vector_surfaces = !map.surfaces.is_empty();
    push_landscaping_surfaces_svg(&mut out, map, w, h, seed, tex_mode);
    for p in map.props.iter().filter(|p| {
        prop_spec(p.kind).floor_layer
            && !p.kind.is_tabletop_clutter()
            && !p.kind.is_overhead_canopy()
            && (if has_vector_surfaces {
                !matches!(
                    p.kind,
                    PropKind::StonePath
                        | PropKind::AsphaltDrive
                        | PropKind::GravelPath
                        | PropKind::DirtPath
                        | PropKind::MulchBed
                        | PropKind::CreekWater
                        | PropKind::DrainageDitch
                        | PropKind::GardenBed
                        | PropKind::GardenEdging
                )
            } else {
                p.rotation_deg.rem_euclid(90) != 0
                    || !matches!(
                        p.kind,
                        PropKind::StonePath
                            | PropKind::AsphaltDrive
                            | PropKind::GravelPath
                            | PropKind::DirtPath
                            | PropKind::MulchBed
                            | PropKind::CreekWater
                            | PropKind::DrainageDitch
                    )
            })
    }) {
        push_furniture_glyph_with_mode(&mut out, p, CELL_F, tex_mode);
    }

    // 2. Ground dressing: stains and roadway centerlines (roads, sidewalks & channels protected from dirt stains)
    push_ground_dressing_and_lanes_svg(&mut out, map, t, w, h, seed);

    // 3. Solid 360°-rotated furniture, vehicles, pillars & tree trunks + tabletop clutter above them
    out.push_str(r#"<g filter="url(#bm-prop)">"#);
    for p in map.props.iter().filter(|p| !prop_spec(p.kind).floor_layer) {
        push_furniture_glyph_with_mode(&mut out, p, CELL_F, tex_mode);
    }
    for p in map.props.iter().filter(|p| p.kind.is_tabletop_clutter()) {
        push_furniture_glyph_with_mode(&mut out, p, CELL_F, tex_mode);
    }
    out.push_str("</g>");

    // 4. Architectural vector walls, doors & windows
    push_edge_walls_svg_with_mode(&mut out, &map.wall_edges, (w, h), t, tex_mode, CELL_F);

    // 5. Overhanging tree, gazebo & awning canopies (drawn above ground props/walls cleanly)
    if map.props.iter().any(|p| p.kind.is_overhead_canopy()) {
        out.push_str(r#"<g filter="url(#bm-prop)">"#);
        for p in &map.props {
            push_tree_canopy_glyph_with_mode(&mut out, p, CELL_F, tex_mode);
        }
        out.push_str("</g>");
    }

    // 5b. Active-floor Faraday shielding enclosures, surveillance FOV cones, and blackout wash
    push_spatial_overlays_svg(&mut out, map, CELL_F);

    // 6. Paper grain / ink finish + optional color-matrix group close
    if style.uses_color_tint() {
        out.push_str("</g>");
    }
    push_ink_style_finish(&mut out, style, vw, vh);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_lookup_maps_presets_and_falls_back_to_modern_interior() {
        assert_eq!(battlemap_theme_for_preset(Some("med_lab")).id, "clinic");
        assert_eq!(
            battlemap_theme_for_preset(Some("urban_crossroads")).id,
            "urban_street"
        );
        assert_eq!(
            battlemap_theme_for_preset(Some("industrial")).id,
            "industrial"
        );
        assert_eq!(battlemap_theme_for_preset(None).id, "modern_interior");
        assert_eq!(
            battlemap_theme_for_preset(Some("unknown_setting")).id,
            "modern_interior"
        );
    }

    #[test]
    fn boundary_path_merges_collinear_edges() {
        // 3x1 solid strip inside a 5x3 grid -> 2 horizontal runs + 2 vertical end caps
        let d = battlemap_boundary_path(5, 3, |x, y| y == 1 && (1..=3).contains(&x));
        assert_eq!(d.matches('M').count(), 4, "{d}");
        assert!(d.contains("M64 64H256"));
        assert!(d.contains("M64 128H256"));
    }
}
