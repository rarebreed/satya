//! Procedural Sector Generator Dispatch & Map Request Builder (`satya-maps-gen`).
//!
//! Companion to [`satya_maps_core::tactical_map`] routing all 32 [`SectorPreset`]s to their
//! interior, outdoor, facility, zoning, or specialized procedural generators.

use satya_schema::{
    EconomicTier, GmMapUpdateRequest, MessageVisibility, TokenPlacement, TokenVisualSpec,
    ZoningContext,
};

use crate::map_interior_gen::{InteriorStyle, generate_furnished_interior};
use crate::map_outdoor_gen::{OutdoorStyle, generate_outdoor_sector};
use crate::map_sector_gen::{FacilitySectorStyle, generate_facility_sector};
use crate::tactical_map::{
    FloorContent, MAX_SECTOR_DIM, MIN_SECTOR_DIM, ProceduralSector, SectorGenOptions, SectorPreset,
    TacticalSceneView,
};
use crate::tactical_map_geom::{find_clear_walkable_point, migrate_legacy_tiles_to_vector};

#[derive(Debug, Clone, Copy)]
enum PresetGeneratorKind {
    Interior(InteriorStyle),
    Outdoor(OutdoorStyle),
    Facility(FacilitySectorStyle),
    Zoning,
    Awakened,
    Restaurant,
    UrbanCqb,
    CivicRetail,
    AgroIndustrial,
}

const fn sector_generator_kind(preset: SectorPreset) -> PresetGeneratorKind {
    use FacilitySectorStyle as F;
    use InteriorStyle as I;
    use OutdoorStyle as O;
    use PresetGeneratorKind as G;
    match preset {
        SectorPreset::ResidentialApartment => G::Interior(I::Apartment),
        SectorPreset::OfficeFloor => G::Interior(I::Office),
        SectorPreset::CornerBar => G::Interior(I::Bar),
        SectorPreset::UrbanCrossroads => G::Facility(F::UrbanCrossroads),
        SectorPreset::WoodedPark => G::Outdoor(O::WoodedPark),
        SectorPreset::GardenEstate => G::Outdoor(O::GardenEstate),
        SectorPreset::WoodlandCreek => G::Outdoor(O::WoodlandCreek),
        SectorPreset::RoadsideDitch => G::Outdoor(O::RoadsideDitch),
        SectorPreset::DockingBay => G::Facility(F::DockingBay),
        SectorPreset::MedLabSector => G::Facility(F::MedLab),
        SectorPreset::DerelictCorridor => G::Facility(F::DerelictCorridor),
        SectorPreset::OrbitalAirlock => G::Facility(F::OrbitalAirlock),
        SectorPreset::UrbanResidential
        | SectorPreset::ProjectsHighDensity
        | SectorPreset::SuburbanNeighborhood
        | SectorPreset::RuralCountryside
        | SectorPreset::LuxuryMansion
        | SectorPreset::DowntownCommercial => G::Zoning,
        SectorPreset::Hospital | SectorPreset::ShoppingPlaza | SectorPreset::ShoppingMall => {
            G::CivicRetail
        }
        SectorPreset::FastFoodRestaurant
        | SectorPreset::BistroDiner
        | SectorPreset::FineDiningRestaurant => G::Restaurant,
        SectorPreset::Farms
        | SectorPreset::BotanicalGarden
        | SectorPreset::ManufacturingPlant
        | SectorPreset::Warehouse => G::AgroIndustrial,
        SectorPreset::CommunityClinicAnnex
        | SectorPreset::CorporateServerBunker
        | SectorPreset::SatyangSafehouse
        | SectorPreset::BrownoutLogisticsDepot => G::Awakened,
        SectorPreset::UrbanBackAlley | SectorPreset::ParkingGarage => G::UrbanCqb,
    }
}

/// Extension trait providing generator style queries on [`SectorPreset`] inside `satya-maps-gen`.
pub trait SectorPresetGenExt {
    fn interior_style(self) -> Option<InteriorStyle>;
    fn outdoor_style(self) -> Option<OutdoorStyle>;
    fn facility_style(self) -> Option<FacilitySectorStyle>;
}

impl SectorPresetGenExt for SectorPreset {
    fn interior_style(self) -> Option<InteriorStyle> {
        match sector_generator_kind(self) {
            PresetGeneratorKind::Interior(s) => Some(s),
            _ => None,
        }
    }

    fn outdoor_style(self) -> Option<OutdoorStyle> {
        match sector_generator_kind(self) {
            PresetGeneratorKind::Outdoor(s) => Some(s),
            _ => None,
        }
    }

    fn facility_style(self) -> Option<FacilitySectorStyle> {
        match sector_generator_kind(self) {
            PresetGeneratorKind::Facility(s) => Some(s),
            _ => None,
        }
    }
}

/// Generates a [`ProceduralSector`] honoring optional decoupled [`EconomicTier`] and [`ZoningContext`] overrides.
#[must_use]
pub fn generate_procedural_sector_with_options(
    preset: SectorPreset,
    width: i32,
    height: i32,
    seed: i64,
    economic_tier: Option<EconomicTier>,
    zoning: Option<ZoningContext>,
) -> ProceduralSector {
    let (w, h) = (
        width.clamp(MIN_SECTOR_DIM, MAX_SECTOR_DIM),
        height.clamp(MIN_SECTOR_DIM, MAX_SECTOR_DIM),
    );
    match sector_generator_kind(preset) {
        PresetGeneratorKind::Awakened => {
            crate::map_gen_awakened::generate_awakened_sector(preset, w, h, seed)
        }
        PresetGeneratorKind::Zoning => {
            crate::map_gen_zoning::generate_zoned_sector(preset, w, h, seed, economic_tier, zoning)
        }
        PresetGeneratorKind::Restaurant => {
            crate::map_gen_restaurants::generate_restaurant_sector(preset, w, h, seed)
        }
        PresetGeneratorKind::UrbanCqb => {
            crate::map_gen_urban_cqb::generate_urban_cqb_sector(preset, w, h, seed)
        }
        PresetGeneratorKind::CivicRetail => {
            crate::map_gen_civic_retail::generate_civic_or_retail_sector(preset, w, h, seed)
        }
        PresetGeneratorKind::AgroIndustrial => {
            crate::map_gen_agro_industrial::generate_agro_or_industrial_sector(preset, w, h, seed)
        }
        PresetGeneratorKind::Interior(style) => generate_furnished_interior(style, w, h, seed),
        PresetGeneratorKind::Outdoor(style) => generate_outdoor_sector(style, w, h, seed),
        PresetGeneratorKind::Facility(style) => generate_facility_sector(style, w, h, seed),
    }
}

/// Generates the complete [`ProceduralSector`] for `preset`, emitting thin edge walls and props.
#[must_use]
pub fn generate_procedural_sector(
    preset: SectorPreset,
    width: i32,
    height: i32,
    seed: i64,
) -> ProceduralSector {
    generate_procedural_sector_with_options(preset, width, height, seed, None, None)
}


/// Builds a complete vector [`GmMapUpdateRequest`] with continuous centimeter token coordinates,
/// thin structural [`MapWallEdge`]s, `360°` oriented props, vector ground surfaces, and multi-floor stacks.
#[must_use]
pub fn build_procedural_map_request_with_options(
    map_id: &str,
    preset: SectorPreset,
    width: i32,
    height: i32,
    seed: i64,
    options: SectorGenOptions<'_>,
) -> GmMapUpdateRequest {
    let w = width.clamp(MIN_SECTOR_DIM, MAX_SECTOR_DIM);
    let h = height.clamp(MIN_SECTOR_DIM, MAX_SECTOR_DIM);
    let ProceduralSector {
        ground:
            FloorContent {
                wall_edges,
                props,
                surfaces,
            },
        floors,
        active_floor,
        faraday_zones,
        surveillance_nodes,
    } = generate_procedural_sector_with_options(
        preset,
        w,
        h,
        seed,
        options.economic_tier,
        options.zoning,
    );
    let mid_y = h / 2;
    let title = options
        .title_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| preset.full_name())
        .to_string();

    let scene_view = TacticalSceneView {
        width_m: w.max(1) as f32,
        height_m: h.max(1) as f32,
        edges: &wall_edges,
        props: &props,
        surfaces: &surfaces,
    };
    let pick_starter_cell = |ideal: (i32, i32), placed: &mut Vec<(i32, i32)>| -> (i32, i32) {
        let cell = find_clear_walkable_point(
            &scene_view,
            (ideal.0 as f32 + 0.5, ideal.1 as f32 + 0.5),
            w.max(h),
            placed,
        )
        .map(|(xm, ym)| (xm.floor() as i32, ym.floor() as i32))
        .unwrap_or((
            ideal.0.clamp(1, (w - 2).max(1)),
            ideal.1.clamp(1, (h - 2).max(1)),
        ));
        placed.push(cell);
        cell
    };
    let mut placed_cells: Vec<(i32, i32)> = Vec::new();
    let sara_cell = pick_starter_cell((2, (mid_y - 1).max(1)), &mut placed_cells);
    let marcus_cell = pick_starter_cell((2, mid_y), &mut placed_cells);
    let sentry_cell = pick_starter_cell((w - 3, mid_y), &mut placed_cells);
    let starters = [
        (
            "tok-sara",
            "Sara (Valkyrie)",
            sara_cell.0,
            sara_cell.1,
            "valkyrie_rig",
            "#38bdf8",
            90,
            "aimed",
        ),
        (
            "tok-marcus",
            "Marcus (Recon)",
            marcus_cell.0,
            marcus_cell.1,
            "recon_mk4",
            "#22d3ee",
            90,
            "idle",
        ),
        (
            "tok-secops-1",
            "SecOps Sentry",
            sentry_cell.0,
            sentry_cell.1,
            "secops_sentry",
            "#f87171",
            270,
            "aimed",
        ),
    ];
    let tokens: Vec<TokenPlacement> = starters
        .iter()
        .map(|&(id, label, x, y, _, _, _, _)| TokenPlacement {
            entity_id: id.to_string(),
            label: label.to_string(),
            x,
            y,
            visibility: MessageVisibility::Public,
        })
        .collect();
    let token_visuals: Vec<TokenVisualSpec> = starters
        .iter()
        .map(
            |&(id, _, x, y, rig, hex, facing_deg, pose)| TokenVisualSpec {
                entity_id: id.to_string(),
                model_preset: rig.to_string(),
                color_hex: hex.to_string(),
                facing_deg,
                elevation_cm: 0,
                floor_index: 0,
                stance_pose: satya_schema::TokenStanceKind::from_stance_str(pose),
                portrait_url: None,
                pos_x_cm: Some(x * 100 + 50),
                pos_y_cm: Some(y * 100 + 50),
            },
        )
        .collect();

    let root_cell = crate::map_world_graph::build_root_world_sector_cell(
        &crate::map_world_graph::RootSectorInputs {
            preset,
            width: w,
            height: h,
            seed,
            zoning_opt: options.zoning,
            tier_opt: options.economic_tier,
            wall_edges: &wall_edges,
            surfaces: &surfaces,
            props: &props,
        },
    );

    GmMapUpdateRequest {
        map_id: map_id.to_string(),
        title,
        image_url: String::new(),
        grid_width: w,
        grid_height: h,
        tokens,
        notes: Some(format!(
            "{} · Continuous Metric Arena ({}m x {}m, Seed {})",
            preset.subtitle(),
            w,
            h,
            seed
        )),
        cell_size_cm: 100,
        theme_preset: Some(preset.as_str().to_string()),
        seed: Some(seed),
        tiles: Vec::new(),
        token_visuals,
        wall_edges,
        props,
        surfaces,
        floors,
        active_floor,
        world_sectors: vec![root_cell],
        ground_floor_override: None,
        ground_tint_rgb: None,
        ambient_light_delta_ext: 0,
        faraday_zones,
        surveillance_nodes,
    }
}

/// Builds a complete vector [`GmMapUpdateRequest`] with default zoning and economic tier for `preset`.
#[must_use]
pub fn build_procedural_map_request(
    map_id: &str,
    preset: SectorPreset,
    title_override: Option<&str>,
    width: i32,
    height: i32,
    seed: i64,
) -> GmMapUpdateRequest {
    build_procedural_map_request_with_options(
        map_id,
        preset,
        width,
        height,
        seed,
        SectorGenOptions {
            title_override,
            ..Default::default()
        },
    )
}

/// Ensures `map` is normalized into continuous vector geometry (migrating legacy `tiles`
/// or populating procedural geometry if completely empty).
pub fn ensure_vector_map_ready(map: &mut GmMapUpdateRequest) {
    if map.cell_size_cm <= 0 {
        map.cell_size_cm = 100;
    }
    if !map.tiles.is_empty() {
        migrate_legacy_tiles_to_vector(
            &map.tiles,
            map.grid_width.max(1),
            map.grid_height.max(1),
            &mut map.wall_edges,
            &mut map.props,
        );
        map.tiles.clear();
        return;
    }
    if map.wall_edges.is_empty()
        && map.props.is_empty()
        && map.floors.is_empty()
        && map.surfaces.is_empty()
        && map.tokens.is_empty()
    {
        let p = map
            .theme_preset
            .as_deref()
            .and_then(SectorPreset::from_code_str)
            .unwrap_or_default();
        let sec = generate_procedural_sector(
            p,
            map.grid_width.max(8),
            map.grid_height.max(8),
            map.seed.unwrap_or(42),
        );
        map.wall_edges = sec.ground.wall_edges;
        map.props = sec.ground.props;
        if map.surfaces.is_empty() {
            map.surfaces = sec.ground.surfaces;
        }
        if map.floors.is_empty() && !sec.floors.is_empty() {
            map.floors = sec.floors;
            map.active_floor = sec.active_floor;
        }
    }
}
