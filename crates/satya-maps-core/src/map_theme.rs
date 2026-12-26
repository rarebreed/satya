//! Pure battlemap visual theme definitions, `SectorPreset -> Theme` mapping,
//! and 50-tile WebP texture / 3D diorama floor class catalog (`satya-maps-core`).

use crate::tactical_map::SectorPreset;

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

/// Maps every engine [`SectorPreset`] exhaustively onto its modern-day battlemap art theme.
#[must_use]
pub const fn art_theme_id_for_preset(preset: SectorPreset) -> &'static str {
    match preset {
        SectorPreset::OrbitalAirlock
        | SectorPreset::DockingBay
        | SectorPreset::ManufacturingPlant
        | SectorPreset::Warehouse
        | SectorPreset::CorporateServerBunker
        | SectorPreset::BrownoutLogisticsDepot
        | SectorPreset::ParkingGarage => "industrial",
        SectorPreset::MedLabSector
        | SectorPreset::Hospital
        | SectorPreset::CommunityClinicAnnex => "clinic",
        SectorPreset::UrbanCrossroads
        | SectorPreset::FastFoodRestaurant
        | SectorPreset::UrbanResidential
        | SectorPreset::ProjectsHighDensity
        | SectorPreset::DowntownCommercial
        | SectorPreset::ShoppingPlaza
        | SectorPreset::UrbanBackAlley => "urban_street",
        SectorPreset::DerelictCorridor => "derelict_industrial",
        SectorPreset::ResidentialApartment | SectorPreset::SatyangSafehouse => "modern_interior",
        SectorPreset::OfficeFloor | SectorPreset::ShoppingMall => "office_interior",
        SectorPreset::CornerBar
        | SectorPreset::BistroDiner
        | SectorPreset::FineDiningRestaurant => "bar_interior",
        SectorPreset::WoodedPark
        | SectorPreset::GardenEstate
        | SectorPreset::WoodlandCreek
        | SectorPreset::RoadsideDitch
        | SectorPreset::SuburbanNeighborhood
        | SectorPreset::RuralCountryside
        | SectorPreset::LuxuryMansion
        | SectorPreset::Farms
        | SectorPreset::BotanicalGarden => "park_grounds",
    }
}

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
    let theme_id = match SectorPreset::from_code_str(code) {
        Some(p) => art_theme_id_for_preset(p),
        None => code,
    };
    BATTLEMAP_ART_THEMES
        .iter()
        .find(|t| t.id == theme_id)
        .unwrap_or(&BATTLEMAP_ART_THEMES[0])
}

/// 3D diorama PBR/procedural floor class paired with each 2D [`BattlemapTextureSpec`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DioramaFloorClass {
    DefaultDeck,
    GrassVeg,
    StoneDeckBrick,
    DirtCarpetFabric,
    BarkShingle,
    Water,
    TarmacConcreteSteel,
    CeramicMarbleVinyl,
}

impl DioramaFloorClass {
    /// Negative WGSL `zone_id` identifying this ground surface shader class.
    #[must_use]
    pub const fn zone_id(self) -> f32 {
        match self {
            Self::DefaultDeck => -1.0,
            Self::GrassVeg => -2.0,
            Self::StoneDeckBrick => -3.0,
            Self::DirtCarpetFabric => -4.0,
            Self::BarkShingle => -5.0,
            Self::Water => -6.0,
            Self::TarmacConcreteSteel => -7.0,
            Self::CeramicMarbleVinyl => -8.0,
        }
    }
}

/// Static catalog entry pairing one SVG `<pattern>` ID with a seamless WebP tile under
/// `/assets/textures/map2d/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattlemapTextureSpec {
    pub pattern_id: &'static str,
    pub asset_file: &'static str,
    pub span_px: i32,
    pub fallback_hex: &'static str,
    pub diorama_floor: DioramaFloorClass,
}

macro_rules! texture_specs {
    ($(($pattern_id:expr, asset_file: $asset_file:expr, span_px: $span_px:expr, fallback_hex: $fallback_hex:expr, floor: $floor:ident)),* $(,)?) => {
        &[
            $(
                BattlemapTextureSpec {
                    pattern_id: $pattern_id,
                    asset_file: $asset_file,
                    span_px: $span_px,
                    fallback_hex: $fallback_hex,
                    diorama_floor: DioramaFloorClass::$floor,
                },
            )*
        ]
    };
}

/// Complete 50-tile battlemap texture catalog synchronized with `src/satya_ml/texture_gen/catalog.py`.
pub const BATTLEMAP_TEXTURE_SPECS: &[BattlemapTextureSpec] = texture_specs![
    ("bm-grass", asset_file: "grass_meadow.webp", span_px: 256, fallback_hex: "#638045", floor: GrassVeg),
    ("bm-gravel", asset_file: "gravel_shoal.webp", span_px: 128, fallback_hex: "#b7afa2", floor: StoneDeckBrick),
    ("bm-tarmac", asset_file: "asphalt_road.webp", span_px: 256, fallback_hex: "#55585c", floor: TarmacConcreteSteel),
    ("bm-oak", asset_file: "wood_oak.webp", span_px: 128, fallback_hex: "#a47b55", floor: StoneDeckBrick),
    ("bm-dirt", asset_file: "packed_dirt.webp", span_px: 192, fallback_hex: "#9e8260", floor: DirtCarpetFabric),
    ("bm-mulch", asset_file: "bark_mulch.webp", span_px: 128, fallback_hex: "#5c402c", floor: DirtCarpetFabric),
    ("bm-creek", asset_file: "creek_water.webp", span_px: 192, fallback_hex: "#4689a3", floor: Water),
    ("bm-ditch", asset_file: "drainage_ditch.webp", span_px: 128, fallback_hex: "#546854", floor: GrassVeg),
    ("bm-paver", asset_file: "flagstone_paver.webp", span_px: 128, fallback_hex: "#cfc7b8", floor: StoneDeckBrick),
    ("bm-concrete", asset_file: "concrete_slab.webp", span_px: 256, fallback_hex: "#bdb9b0", floor: TarmacConcreteSteel),
    ("bm-stained-conc", asset_file: "stained_concrete.webp", span_px: 256, fallback_hex: "#a8a397", floor: TarmacConcreteSteel),
    ("bm-hardwood", asset_file: "hardwood_plank.webp", span_px: 128, fallback_hex: "#c8a57e", floor: StoneDeckBrick),
    ("bm-vinyl", asset_file: "vinyl_tile.webp", span_px: 128, fallback_hex: "#d4d8dc", floor: CeramicMarbleVinyl),
    ("bm-leaf-tex", asset_file: "foliage_canopy.webp", span_px: 128, fallback_hex: "#4b7b37", floor: GrassVeg),
    ("bm-rock", asset_file: "granite_boulder.webp", span_px: 128, fallback_hex: "#7b7972", floor: StoneDeckBrick),
    ("bm-fabric", asset_file: "woven_fabric.webp", span_px: 96, fallback_hex: "#d6d3cd", floor: DirtCarpetFabric),
    ("bm-steel", asset_file: "brushed_steel.webp", span_px: 128, fallback_hex: "#9aa2a9", floor: TarmacConcreteSteel),
    ("bm-roof-gravel", asset_file: "rooftop_gravel.webp", span_px: 128, fallback_hex: "#736f68", floor: StoneDeckBrick),
    ("bm-ceramic", asset_file: "ceramic_tile.webp", span_px: 96, fallback_hex: "#dfe5e8", floor: CeramicMarbleVinyl),
    ("bm-brick", asset_file: "brick_masonry.webp", span_px: 96, fallback_hex: "#9c5a49", floor: StoneDeckBrick),
    ("bm-spill", asset_file: "hazard_spill.webp", span_px: 128, fallback_hex: "#9db82c", floor: DefaultDeck),
    ("bm-marble", asset_file: "marble_floor.webp", span_px: 128, fallback_hex: "#eceae6", floor: CeramicMarbleVinyl),
    ("bm-terracotta", asset_file: "terracotta_tile.webp", span_px: 112, fallback_hex: "#c67856", floor: StoneDeckBrick),
    ("bm-carpet", asset_file: "carpet_plush.webp", span_px: 96, fallback_hex: "#c5bdb1", floor: DirtCarpetFabric),
    ("bm-pool-water", asset_file: "pool_water.webp", span_px: 160, fallback_hex: "#38b6d6", floor: Water),
    ("bm-wood-deck", asset_file: "wood_deck.webp", span_px: 128, fallback_hex: "#9c6a47", floor: StoneDeckBrick),
    ("bm-hardwood-walnut", asset_file: "hardwood_walnut.webp", span_px: 128, fallback_hex: "#5d3f2c", floor: StoneDeckBrick),
    ("bm-hardwood-ash", asset_file: "hardwood_ash.webp", span_px: 128, fallback_hex: "#d9c6a3", floor: StoneDeckBrick),
    ("bm-gravel-pea", asset_file: "gravel_pea.webp", span_px: 128, fallback_hex: "#c8b38d", floor: StoneDeckBrick),
    ("bm-gravel-slate", asset_file: "gravel_slate.webp", span_px: 128, fallback_hex: "#5b6169", floor: StoneDeckBrick),
    ("bm-grass-lush", asset_file: "grass_lush.webp", span_px: 192, fallback_hex: "#4e8442", floor: GrassVeg),
    ("bm-grass-dry", asset_file: "grass_dry.webp", span_px: 192, fallback_hex: "#9e9555", floor: GrassVeg),
    ("bm-wood-veneer", asset_file: "wood_veneer.webp", span_px: 128, fallback_hex: "#d4cfc7", floor: StoneDeckBrick),
    ("bm-clinical-vinyl", asset_file: "clinical_vinyl.webp", span_px: 128, fallback_hex: "#d2dce0", floor: CeramicMarbleVinyl),
    ("bm-linoleum-check", asset_file: "linoleum_check.webp", span_px: 128, fallback_hex: "#cbd2d6", floor: CeramicMarbleVinyl),
    ("bm-terrazzo", asset_file: "terrazzo_stone.webp", span_px: 128, fallback_hex: "#d8d4cb", floor: CeramicMarbleVinyl),
    ("bm-herringbone-brick", asset_file: "herringbone_brick.webp", span_px: 128, fallback_hex: "#a2614c", floor: StoneDeckBrick),
    ("bm-server-tile", asset_file: "server_raised_tile.webp", span_px: 128, fallback_hex: "#2d353e", floor: TarmacConcreteSteel),
    ("bm-spa-water", asset_file: "spa_jacuzzi_water.webp", span_px: 128, fallback_hex: "#3ec6dc", floor: Water),
    ("bm-travertine", asset_file: "travertine_stone.webp", span_px: 128, fallback_hex: "#ddd5c7", floor: StoneDeckBrick),
    ("bm-porcelain", asset_file: "glazed_porcelain.webp", span_px: 96, fallback_hex: "#eef2f5", floor: CeramicMarbleVinyl),
    ("bm-rug-weave", asset_file: "persian_rug.webp", span_px: 128, fallback_hex: "#d4cdc3", floor: DirtCarpetFabric),
    ("bm-leather", asset_file: "tufted_leather.webp", span_px: 96, fallback_hex: "#d2ccc4", floor: DefaultDeck),
    ("bm-shingle", asset_file: "cedar_shingle.webp", span_px: 96, fallback_hex: "#825e42", floor: BarkShingle),
    ("bm-bark", asset_file: "tree_bark.webp", span_px: 96, fallback_hex: "#6b4c33", floor: BarkShingle),
    ("bm-car-coat", asset_file: "metallic_coat.webp", span_px: 128, fallback_hex: "#cfd4da", floor: DefaultDeck),
    ("bm-faraday-copper", asset_file: "faraday_copper_mesh.webp", span_px: 128, fallback_hex: "#8a5634", floor: TarmacConcreteSteel),
    ("bm-esd-cleanroom", asset_file: "esd_cleanroom_tile.webp", span_px: 128, fallback_hex: "#cfdbe0", floor: CeramicMarbleVinyl),
    ("bm-substation-grate", asset_file: "substation_grating.webp", span_px: 128, fallback_hex: "#3b444e", floor: TarmacConcreteSteel),
    ("bm-flooded-asphalt", asset_file: "flooded_asphalt.webp", span_px: 192, fallback_hex: "#2d3942", floor: Water),
];

/// Resolves a base ground floor pattern override key (e.g. `"grass_lush"`, `"clinical_vinyl"`)
/// onto `(pattern_id, asset_file, span_px, fallback_hex)`.
#[must_use]
pub fn ground_override_texture_spec(key: &str) -> Option<&'static BattlemapTextureSpec> {
    let needle = key.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return None;
    }
    BATTLEMAP_TEXTURE_SPECS.iter().find(|spec| {
        spec.asset_file.strip_suffix(".webp") == Some(needle.as_str())
            || spec.pattern_id == needle.as_str()
    })
}
