//! # Continuous Metric Tactical Map, Procedural Sectors, Analytical LoS/Cover & Gait Reach
//!
//! Deterministic spatial geometry engine shared across `satya-engine`, `satya-signaling`, and `satya-web`:
//! - **Procedural Metric Sector Templates**: [`SectorPreset`] (`ResidentialApartment`, `OfficeFloor`,
//!   `CornerBar`, `UrbanCrossroads`, `WoodedPark`, `GardenEstate`, `WoodlandCreek`, `RoadsideDitch`,
//!   `DockingBay`, `MedLabSector`, `DerelictCorridor`, `OrbitalAirlock`) — all emitting thin
//!   [`MapWallEdge`]s and `360°` oriented multi-cell props (no tile matrix).
//! - **Analytical Raycast & Corner-Peek Cover**: [`evaluate_los_continuous`] computing metric range
//!   (`distance_m`), [`CoverGrade`] (`Clear`, `Concealment`, `LowCover`, `HighCover`, `Blocked`), and
//!   recommended $\Delta_{\text{ext}}$.
//! - **Continuous `0.25m` Any-Angle Gait Reachability**: [`compute_reachable_continuous`] coupling
//!   [`CombatMovementGait`] and [`compute_stride_and_sprint_velocity`] to `16`-directional `0.25m`
//!   Dijkstra pathing merged into smooth [`ReachableStrip`] contours.

use satya_schema::tactical_map_dto::MapScalePreset;
use satya_schema::{
    CoverGrade, EconomicTier, GmMapUpdateRequest, MapFaradayZone, MapFloorLevel, MapPropPlacement,
    MapSurfaceFeature, MapSurveillanceNode, MapWallEdge, MessageVisibility, SurfaceFeatureKind,
    TokenPlacement, TokenVisualSpec, ZoningContext,
};
use serde::{Deserialize, Serialize};

pub use crate::map_continuation::*;
use crate::map_dressing::{PropObstruction, effective_obstruction};
use crate::map_interior_gen::{InteriorStyle, generate_furnished_interior};
use crate::map_outdoor_gen::{OutdoorStyle, generate_outdoor_sector};
use crate::map_sector_gen::{FacilitySectorStyle, generate_facility_sector};
use crate::map_surface_geom::topmost_surface_at_m;
pub use crate::map_world_graph::{
    NeighborSectorSpec, compute_sector_boundary_profile, preview_continuation_tooltip,
    select_neighbor_sector_transition,
};
pub use crate::tactical_map_edges::WallEdgeIndex;
use crate::tactical_map_geom::{
    circle_collides_obstacles, edge_endpoints_m, edge_is_braced_skip, find_clear_walkable_point,
    intersect_segment_edge, intersect_segment_prop, prop_is_braced_skip, round_cm_m,
};
pub use crate::tactical_map_reach::*;
use satya_engine_core::define_coded_enum;

/// Borrowed view of everything continuous spatial rules need: board extents in meters,
/// thin wall/door/window edges, `360°` oriented props, and vector ground surfaces.
#[derive(Debug, Clone, Copy)]
pub struct TacticalSceneView<'a> {
    pub width_m: f32,
    pub height_m: f32,
    pub edges: &'a [MapWallEdge],
    pub props: &'a [MapPropPlacement],
    pub surfaces: &'a [MapSurfaceFeature],
}

impl<'a> TacticalSceneView<'a> {
    /// Constructs a [`TacticalSceneView`] from a wire [`GmMapUpdateRequest`] on its active floor.
    #[must_use]
    pub fn from_map(map: &'a GmMapUpdateRequest) -> Self {
        let (width_m, height_m) = map.board_size_m();
        Self {
            width_m,
            height_m,
            edges: &map.wall_edges,
            props: &map.props,
            surfaces: &map.surfaces,
        }
    }

    /// Zero-copy [`TacticalSceneView`] targeting `floor_index` across active or stored [`MapFloorLevel`]s.
    #[must_use]
    pub fn from_map_floor(map: &'a GmMapUpdateRequest, floor_index: i32) -> Option<Self> {
        if floor_index == map.active_floor {
            return Some(Self::from_map(map));
        }
        let fl = map.floors.iter().find(|f| f.floor_index == floor_index)?;
        let (width_m, height_m) = map.board_size_m();
        Some(Self {
            width_m,
            height_m,
            edges: &fl.wall_edges,
            props: &fl.props,
            surfaces: &fl.surfaces,
        })
    }
}

define_coded_enum! {
    /// Canonical procedural sector layout presets for `1.0m` tactical battlemaps.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "snake_case")]
    pub enum SectorPreset [count = 34] {
        #[default]
        ResidentialApartment => {
            code: "residential_apartment",
            label: "Residential Apartment",
            subtitle: "Furnished multi-room apartment with drywall partitions, doors & windows",
            aliases: ["apartment", "flat", "house", "residential"],
        },
        OfficeFloor => {
            code: "office_floor",
            label: "Corporate Office Suite",
            subtitle: "Open-plan office bullpen with glass conference room, reception lounge & server closet",
            aliases: ["office", "corporate", "agency", "commercial", "suite"],
        },
        CornerBar => {
            code: "corner_bar",
            label: "Neighborhood Corner Bar",
            subtitle: "Neighborhood bar with a long counter, booths, pool table & back rooms",
            aliases: ["bar", "pub", "tavern", "saloon"],
        },
        FastFoodRestaurant => {
            code: "fast_food_restaurant",
            label: "Fast Food Drive-Thru",
            subtitle: "Single-story quick-service restaurant with wrapping drive-thru lane, menu board, soda fountain & restrooms",
            aliases: ["fast_food", "drive_thru", "burger", "quick_service"],
        },
        BistroDiner => {
            code: "bistro_diner",
            label: "Streetfront Bistro & Diner",
            subtitle: "Casual cafe & diner (1F + 2F mezzanine loft) with booth rows, diner counter & stone patio seating",
            aliases: ["bistro", "diner", "cafe", "eatery", "deli"],
        },
        FineDiningRestaurant => {
            code: "fine_dining_restaurant",
            label: "Fine Dining & Banquet Hall",
            subtitle: "Upscale restaurant (1F grand hall + 2F private dining rooms) with cocktail bar, buffet, piano & stone patio",
            aliases: ["fine_dining", "restaurant", "banquet", "steakhouse", "upscale_dining"],
        },
        UrbanCrossroads => {
            code: "urban_crossroads",
            label: "Urban Street Crossroads",
            subtitle: "Four-way city intersection with furnished corner storefronts, sidewalks & vehicle cover",
            aliases: ["urban", "street", "city", "crossroads"],
        },
        WoodedPark => {
            code: "wooded_park",
            label: "Wooded Park & Trail",
            subtitle: "Tree-lined municipal park with flagstone plaza, hedges, boulders & roadside pullout",
            aliases: ["park", "woods", "forest", "trail", "clearing"],
        },
        GardenEstate => {
            code: "garden_estate",
            label: "Walled Estate & Courtyard",
            subtitle: "Gated compound with driveway vehicles, landscaped courtyard, hedges & furnished pavilion",
            aliases: ["estate", "compound", "courtyard", "garden", "yard", "villa"],
        },
        WoodlandCreek => {
            code: "woodland_creek",
            label: "Woodland Creek & Ravine",
            subtitle: "Meandering forest creek with gravel shoals, fallen-log & stone crossings, boulders & dense canopy",
            aliases: ["creek", "stream", "brook", "river", "ravine"],
        },
        RoadsideDitch => {
            code: "roadside_ditch",
            label: "Country Lane & Drainage Ditch",
            subtitle: "Gravel country lane bordered by a sunken drainage ditch, culvert bridge, garden beds & timber cover",
            aliases: ["ditch", "trench", "lane", "country_road", "culvert"],
        },
        DockingBay => {
            code: "docking_bay",
            label: "Industrial Logistics & Loading Bay",
            subtitle: "Warehouse cargo deck with elevated catwalk, shipping office, utility van & hazmat spill",
            aliases: ["cargo", "hangar", "bay", "spaceport", "freight_bay"],
        },
        MedLabSector => {
            code: "med_lab",
            label: "Trauma Clinic & Bio-Containment Lab",
            subtitle: "Partitioned triage ward, surgical bay & quarantine containment lab with bio-spill",
            aliases: ["medlab", "medical", "medical_lab", "lab", "clinic", "biolab"],
        },
        DerelictCorridor => {
            code: "derelict_corridor",
            label: "Breached Utility Tunnel & Sub-Level",
            subtitle: "Segmented concrete service spine with flanking conduit bays, blast doors & chemical rupture",
            aliases: ["corridor", "derelict", "breach", "tunnel", "bunker"],
        },
        OrbitalAirlock => {
            code: "orbital_airlock",
            label: "Pressurized Transfer Airlock",
            subtitle: "Armored transfer chamber with dual airlock vestibules, security booths & vent hazard",
            aliases: ["airlock", "sector4_airlock", "station"],
        },
        UrbanResidential => {
            code: "urban_residential",
            label: "Urban Residential Block",
            subtitle: "Multi-story rowhomes and walkups on a paved city street with concrete sidewalk & alleys",
            aliases: ["urban_residential", "townhouse", "brownstone", "condo", "penthouse", "apartment_block"],
        },
        ProjectsHighDensity => {
            code: "projects_high_density",
            label: "High-Density Projects Courtyard",
            subtitle: "Tightly spaced urban tenement slabs around a paved courtyard, alley & service bins",
            aliases: ["projects", "tenement", "housing_block", "projects_high_density"],
        },
        SuburbanNeighborhood => {
            code: "suburban_neighborhood",
            label: "Suburban Neighborhood Street",
            subtitle: "Curving residential street with detached multi-floor homes, driveways, lawns & mature trees",
            aliases: ["suburb", "suburban", "culdesac", "neighborhood", "suburban_neighborhood"],
        },
        RuralCountryside => {
            code: "rural_countryside",
            label: "Rural Countryside Homestead",
            subtitle: "Winding gravel country lane with recessed farmhouse, dirt tracks, trees & stream crossing",
            aliases: ["rural", "countryside", "farmhouse", "homestead", "country"],
        },
        LuxuryMansion => {
            code: "luxury_mansion",
            label: "Luxury Multi-Level Mansion",
            subtitle: "Walled motor-court estate with sprawling manor (`B1`/`1F`/`2F`), formal beds & gatehouse",
            aliases: ["mansion", "luxury_mansion", "luxury_estate", "manor_house"],
        },
        DowntownCommercial => {
            code: "downtown_commercial",
            label: "Downtown Commercial Retail Strip",
            subtitle: "Glazed sidewalk storefronts with grocery, boutique, pharmacy & cafe bays plus upper lofts",
            aliases: ["downtown_commercial", "retail", "stores", "downtown", "strip_mall", "shopping"],
        },
        Hospital => {
            code: "hospital",
            label: "Hospital & Trauma Wing",
            subtitle: "Multi-floor medical center with ambulance bay, ER triage, patient wards, surgical & imaging suites",
            aliases: ["trauma", "emergency_room", "er", "medical_center", "infirmary"],
        },
        ShoppingPlaza => {
            code: "shopping_plaza",
            label: "Outdoor Shopping Plaza",
            subtitle: "Curving landscaped parking lot, shaded canopy promenade, patio cafes & varied retail storefronts",
            aliases: ["plaza", "retail_plaza", "outdoor_plaza", "power_center"],
        },
        ShoppingMall => {
            code: "shopping_mall",
            label: "Indoor Shopping Mall",
            subtitle: "Multi-floor enclosed galleria with concourse kiosks, department anchors, boutiques, food court & skybridge",
            aliases: ["mall", "galleria", "arcade_mall", "concourse"],
        },
        Farms => {
            code: "farms",
            label: "Agricultural Farmstead",
            subtitle: "Contoured crop fields, irrigation ditch & culvert bridge, tractor lane, farmhouse, barn & equipment yard",
            aliases: ["farm", "farmland", "crops", "orchard", "barn"],
        },
        BotanicalGarden => {
            code: "botanical_garden",
            label: "Botanical Garden & Conservatory",
            subtitle: "Glazed glass conservatory with planter benches, winding stone trails, ornamental flora beds & stream bridges",
            aliases: ["botanical", "conservatory", "arboretum", "greenhouse"],
        },
        ManufacturingPlant => {
            code: "manufacturing_plant",
            label: "Manufacturing & Assembly Plant",
            subtitle: "Conveyor assembly runs, hydraulic presses, catwalk supervisor office & exterior freight loading apron",
            aliases: ["manufacturing", "factory", "plant", "assembly_line", "industrial", "foundry"],
        },
        Warehouse => {
            code: "warehouse",
            label: "Logistics & High-Bay Warehouse",
            subtitle: "High-bay pallet rack aisles, forklifts, shipping containers, dispatch office & loading dock apron",
            aliases: ["depot", "distribution_center", "storage_warehouse", "fulfillment"],
        },
        CommunityClinicAnnex => {
            code: "community_clinic_annex",
            label: "Community Clinic Annex (2035)",
            subtitle: "2035 mutual-aid clinic (1F triage & B1 cold-storage Faraday vault) with service alley and transformer pad",
            aliases: ["st_jude", "st_jude_annex", "clinic_annex", "mutual_aid_clinic"],
        },
        CorporateServerBunker => {
            code: "corporate_server_bunker",
            label: "Corporate AI 2.0 Server Bunker",
            subtitle: "Hardened ReinforcedConcrete QPU compute bunker with biometric mantrap, Faraday vault & air-gapped SCADA",
            aliases: ["server_bunker", "datacenter", "data_center", "qpu_bunker", "compute_bunker"],
        },
        SatyangSafehouse => {
            code: "satyang_safehouse",
            label: "Satyang Copper-Mesh Safehouse",
            subtitle: "Clandestine cover shophouse (1F) over copper-mesh Faraday cellar (B1) with SIGINT bench and rear alley egress",
            aliases: ["safehouse", "copper_mesh", "sanctuary"],
        },
        BrownoutLogisticsDepot => {
            code: "brownout_logistics_depot",
            label: "Brownout Logistics Depot & Substation",
            subtitle: "Automated courier logistics warehouse adjoining a fenced 500 kV electrical substation yard and cooling shelter",
            aliases: ["logistics_depot", "substation", "wet_bulb", "wet_bulb_block", "brownout_depot"],
        },
        UrbanBackAlley => {
            code: "urban_back_alley",
            label: "Urban Back Alley & Service Corridor",
            subtitle: "Tight urban service alley between brick tenements with dumpsters, trash piles, fire escapes, pad transformers & wiring junction boxes",
            aliases: ["alley", "back_alley", "alleyway", "service_alley", "urban_alley"],
        },
        ParkingGarage => {
            code: "parking_garage",
            label: "Multi-Level Parking Garage",
            subtitle: "Reinforced concrete parking deck (1F + 2F) with structural pillars, parked vehicles, concrete ramps, booth & compact switchback stairwell core",
            aliases: ["parking_deck", "parking_structure", "garage", "car_park", "parkade"],
        },
    }
}

/// UI optgroup bucket grouping [`SectorPreset`] entries for the `<select id="map-preset-select">` control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectorPresetGroup {
    pub label: &'static str,
    pub presets: &'static [SectorPreset],
}

/// Canonical grouped `<optgroup>` hierarchy covering all `34` [`SectorPreset`] variants without overlap.
pub const SECTOR_PRESET_GROUPS: &[SectorPresetGroup] = &[
    SectorPresetGroup {
        label: "Awakened 2035 Venues",
        presets: &[
            SectorPreset::CommunityClinicAnnex,
            SectorPreset::CorporateServerBunker,
            SectorPreset::SatyangSafehouse,
            SectorPreset::BrownoutLogisticsDepot,
        ],
    },
    SectorPresetGroup {
        label: "Urban & Commercial",
        presets: &[
            SectorPreset::UrbanCrossroads,
            SectorPreset::UrbanBackAlley,
            SectorPreset::ParkingGarage,
            SectorPreset::DowntownCommercial,
            SectorPreset::ShoppingPlaza,
            SectorPreset::ShoppingMall,
            SectorPreset::FastFoodRestaurant,
            SectorPreset::BistroDiner,
            SectorPreset::FineDiningRestaurant,
            SectorPreset::CornerBar,
            SectorPreset::OfficeFloor,
        ],
    },
    SectorPresetGroup {
        label: "Residential & Estates",
        presets: &[
            SectorPreset::UrbanResidential,
            SectorPreset::ProjectsHighDensity,
            SectorPreset::SuburbanNeighborhood,
            SectorPreset::ResidentialApartment,
            SectorPreset::LuxuryMansion,
            SectorPreset::GardenEstate,
            SectorPreset::RuralCountryside,
        ],
    },
    SectorPresetGroup {
        label: "Civic & Industrial",
        presets: &[
            SectorPreset::Hospital,
            SectorPreset::ManufacturingPlant,
            SectorPreset::Warehouse,
        ],
    },
    SectorPresetGroup {
        label: "Natural & Agricultural",
        presets: &[
            SectorPreset::WoodedPark,
            SectorPreset::WoodlandCreek,
            SectorPreset::BotanicalGarden,
            SectorPreset::Farms,
            SectorPreset::RoadsideDitch,
        ],
    },
    SectorPresetGroup {
        label: "Sci-Fi & Orbital",
        presets: &[
            SectorPreset::DockingBay,
            SectorPreset::DerelictCorridor,
            SectorPreset::MedLabSector,
            SectorPreset::OrbitalAirlock,
        ],
    },
];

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

#[derive(Debug, Clone, Copy)]
struct SectorPresetSpec {
    generator: PresetGeneratorKind,
    default_dims: (i32, i32),
    has_structural_walls: bool,
    perimeter_walled_shell: bool,
}

impl SectorPresetSpec {
    const fn new(
        generator: PresetGeneratorKind,
        default_dims: (i32, i32),
        has_structural_walls: bool,
        perimeter_walled_shell: bool,
    ) -> Self {
        Self {
            generator,
            default_dims,
            has_structural_walls,
            perimeter_walled_shell,
        }
    }
}

impl SectorPreset {
    const fn spec(self) -> SectorPresetSpec {
        use FacilitySectorStyle as F;
        use InteriorStyle as I;
        use OutdoorStyle as O;
        use PresetGeneratorKind as G;
        match self {
            Self::ResidentialApartment => {
                SectorPresetSpec::new(G::Interior(I::Apartment), (24, 18), true, true)
            }
            Self::OfficeFloor => {
                SectorPresetSpec::new(G::Interior(I::Office), (36, 26), true, true)
            }
            Self::CornerBar => SectorPresetSpec::new(G::Interior(I::Bar), (24, 18), true, true),
            Self::UrbanCrossroads => {
                SectorPresetSpec::new(G::Facility(F::UrbanCrossroads), (36, 26), true, false)
            }
            Self::WoodedPark => {
                SectorPresetSpec::new(G::Outdoor(O::WoodedPark), (36, 26), false, false)
            }
            Self::GardenEstate => {
                SectorPresetSpec::new(G::Outdoor(O::GardenEstate), (48, 36), true, false)
            }
            Self::WoodlandCreek => {
                SectorPresetSpec::new(G::Outdoor(O::WoodlandCreek), (36, 26), false, false)
            }
            Self::RoadsideDitch => {
                SectorPresetSpec::new(G::Outdoor(O::RoadsideDitch), (36, 26), false, false)
            }
            Self::DockingBay => {
                SectorPresetSpec::new(G::Facility(F::DockingBay), (48, 36), true, true)
            }
            Self::MedLabSector => {
                SectorPresetSpec::new(G::Facility(F::MedLab), (36, 26), true, true)
            }
            Self::DerelictCorridor => {
                SectorPresetSpec::new(G::Facility(F::DerelictCorridor), (24, 18), true, true)
            }
            Self::OrbitalAirlock => {
                SectorPresetSpec::new(G::Facility(F::OrbitalAirlock), (24, 18), true, true)
            }
            Self::UrbanResidential => SectorPresetSpec::new(G::Zoning, (36, 26), true, false),
            Self::ProjectsHighDensity => SectorPresetSpec::new(G::Zoning, (36, 26), true, false),
            Self::SuburbanNeighborhood => SectorPresetSpec::new(G::Zoning, (48, 36), true, false),
            Self::RuralCountryside => SectorPresetSpec::new(G::Zoning, (48, 36), true, false),
            Self::LuxuryMansion => SectorPresetSpec::new(G::Zoning, (48, 36), true, false),
            Self::DowntownCommercial => SectorPresetSpec::new(G::Zoning, (48, 36), true, false),
            Self::Hospital => SectorPresetSpec::new(G::CivicRetail, (48, 36), true, false),
            Self::ShoppingPlaza => SectorPresetSpec::new(G::CivicRetail, (48, 36), true, false),
            Self::ShoppingMall => SectorPresetSpec::new(G::CivicRetail, (48, 36), true, true),
            Self::FastFoodRestaurant | Self::BistroDiner => {
                SectorPresetSpec::new(G::Restaurant, (28, 22), true, false)
            }
            Self::FineDiningRestaurant => {
                SectorPresetSpec::new(G::Restaurant, (36, 26), true, false)
            }
            Self::Farms | Self::BotanicalGarden | Self::ManufacturingPlant | Self::Warehouse => {
                SectorPresetSpec::new(G::AgroIndustrial, (48, 36), true, false)
            }
            Self::CommunityClinicAnnex | Self::CorporateServerBunker => {
                SectorPresetSpec::new(G::Awakened, (36, 26), true, false)
            }
            Self::SatyangSafehouse => SectorPresetSpec::new(G::Awakened, (24, 18), true, false),
            Self::BrownoutLogisticsDepot => {
                SectorPresetSpec::new(G::Awakened, (48, 36), true, false)
            }
            Self::UrbanBackAlley => {
                SectorPresetSpec::new(G::UrbanCqb, (24, 18), true, false)
            }
            Self::ParkingGarage => {
                SectorPresetSpec::new(G::UrbanCqb, (24, 18), true, true)
            }
        }
    }

    /// Furnished edge-wall interior style (`None` for outdoor/facility presets).
    #[must_use]
    pub const fn interior_style(self) -> Option<InteriorStyle> {
        match self.spec().generator {
            PresetGeneratorKind::Interior(s) => Some(s),
            _ => None,
        }
    }

    /// Multi-cell outdoor / compound style (`None` for indoor/facility presets).
    #[must_use]
    pub const fn outdoor_style(self) -> Option<OutdoorStyle> {
        match self.spec().generator {
            PresetGeneratorKind::Outdoor(s) => Some(s),
            _ => None,
        }
    }

    /// Whether this preset generates architectural [`MapWallEdge`] boundaries.
    #[must_use]
    pub const fn has_structural_wall_edges(self) -> bool {
        self.spec().has_structural_walls
    }

    /// Whether this preset generates an enclosed perimeter shell of walls around its entire `(0..w, 0..h)` boundary.
    #[must_use]
    pub const fn is_perimeter_walled_shell(self) -> bool {
        self.spec().perimeter_walled_shell
    }

    /// Whether this preset routes through decoupled zoning × economic-tier builders.
    #[must_use]
    pub const fn is_zoned_preset(self) -> bool {
        matches!(self.spec().generator, PresetGeneratorKind::Zoning)
    }

    /// Upgraded facility / clinical / transit / urban sector style (`None` for residential/outdoor presets).
    #[must_use]
    pub const fn facility_style(self) -> Option<FacilitySectorStyle> {
        match self.spec().generator {
            PresetGeneratorKind::Facility(s) => Some(s),
            _ => None,
        }
    }

    /// Natural default battlemap dimensions `(width_m, height_m)` for this sector type when [`MapScalePreset::Auto`] is selected.
    #[must_use]
    pub const fn default_dimensions(self) -> (i32, i32) {
        self.spec().default_dims
    }

    /// Resolves clamped single-sector `(width_m, height_m)` for `scale` (`Auto` delegates to [`Self::default_dimensions`]).
    #[must_use]
    pub fn resolve_scale_dimensions(self, scale: MapScalePreset) -> (i32, i32) {
        let (w, h) = scale.resolve_dimensions(self.default_dimensions());
        (
            w.clamp(MIN_SECTOR_DIM, MAX_SECTOR_DIM),
            h.clamp(MIN_SECTOR_DIM, MAX_SECTOR_DIM),
        )
    }

    /// Maps legacy sci-fi preset slugs onto grounded *Awakened* 2035 sector presets when requested.
    #[must_use]
    pub const fn remap_scifi(self) -> Self {
        match self {
            Self::OrbitalAirlock => Self::CorporateServerBunker,
            Self::DockingBay => Self::BrownoutLogisticsDepot,
            Self::DerelictCorridor => Self::SatyangSafehouse,
            Self::MedLabSector => Self::CommunityClinicAnnex,
            other => other,
        }
    }
}

struct PresetRule {
    preset: SectorPreset,
    phrases: &'static [&'static str],
    whole_words: &'static [&'static str],
    secondary: &'static [&'static str],
}

const fn rule(
    preset: SectorPreset,
    phrases: &'static [&'static str],
    whole_words: &'static [&'static str],
    secondary: &'static [&'static str],
) -> PresetRule {
    PresetRule {
        preset,
        phrases,
        whole_words,
        secondary,
    }
}

const SECTOR_PRESET_RULES: &[PresetRule] = &[
    rule(
        SectorPreset::CommunityClinicAnnex,
        &[
            "community_clinic_annex",
            "community clinic",
            "clinic annex",
            "free clinic",
            "triage annex",
            "street clinic",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::CorporateServerBunker,
        &[
            "corporate_server_bunker",
            "server bunker",
            "corporate bunker",
            "data bunker",
            "data center",
            "black site",
            "server vault",
            "faraday vault",
        ],
        &["scif"],
        &[],
    ),
    rule(
        SectorPreset::SatyangSafehouse,
        &[
            "satyang_safehouse",
            "satyang safehouse",
            "satyang cell",
            "satyang relay",
            "satyang hideout",
            "satyang enclave",
            "awakened safehouse",
            "cell safehouse",
            "dissident safehouse",
            "mesh safehouse",
            "relay safehouse",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::BrownoutLogisticsDepot,
        &[
            "brownout_logistics_depot",
            "brownout",
            "ration depot",
            "microgrid depot",
            "substation",
            "wet bulb",
            "wet_bulb",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::FastFoodRestaurant,
        &[
            "fast_food_restaurant",
            "fast food",
            "drive-thru",
            "drive thru",
            "burger joint",
            "quick service",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::BistroDiner,
        &[
            "bistro_diner",
            "bistro",
            "diner",
            "cafe",
            "coffee shop",
            "eatery",
            "deli",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::FineDiningRestaurant,
        &[
            "fine_dining_restaurant",
            "fine dining",
            "banquet",
            "steakhouse",
            "upscale dining",
            "restaurant",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::WoodlandCreek,
        &[
            "woodland_creek",
            "creek",
            "stream",
            "brook",
            "river",
            "ravine",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::RoadsideDitch,
        &[
            "roadside_ditch",
            "ditch",
            "trench",
            "culvert",
            "country lane",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::MedLabSector,
        &["med_lab", "med-lab", "medlab", "biolab"],
        &[],
        &[],
    ),
    rule(
        SectorPreset::Hospital,
        &[
            "hospital",
            "medical center",
            "emergency room",
            "inpatient",
            "operating room",
            "triage",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::ShoppingMall,
        &[
            "shopping_mall",
            "shopping mall",
            "enclosed mall",
            "galleria",
            "food court",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::ShoppingPlaza,
        &[
            "shopping_plaza",
            "shopping plaza",
            "outdoor plaza",
            "retail plaza",
            "lifestyle center",
            "plaza",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::BotanicalGarden,
        &[
            "botanical_garden",
            "botanical garden",
            "botanical",
            "conservatory",
            "arboretum",
            "greenhouse",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::LuxuryMansion,
        &[
            "luxury mansion",
            "luxury_mansion",
            "manor",
            "penthouse estate",
            "mansion",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::ProjectsHighDensity,
        &[
            "projects_high_density",
            "projects",
            "public housing",
            "tenement",
            "housing block",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::SuburbanNeighborhood,
        &[
            "suburban_neighborhood",
            "suburb",
            "suburban",
            "cul-de-sac",
            "neighborhood",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::RuralCountryside,
        &[
            "rural_countryside",
            "rural",
            "countryside",
            "farmhouse",
            "homestead",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::Farms,
        &[
            "farms", "farmland", "cropland", "orchard", "pasture", "acreage", "barn",
        ],
        &["farm"],
        &[],
    ),
    rule(
        SectorPreset::BrownoutLogisticsDepot,
        &[
            "warehouse",
            "distribution center",
            "logistics",
            "pallet rack",
            "freight depot",
        ],
        &[],
        &[
            "brownout",
            "blackout",
            "microgrid",
            "ration depot",
            "logistics depot",
        ],
    ),
    rule(
        SectorPreset::Warehouse,
        &[
            "warehouse",
            "distribution center",
            "logistics",
            "pallet rack",
            "freight depot",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::ManufacturingPlant,
        &[
            "manufacturing_plant",
            "manufacturing plant",
            "manufacturing",
            "factory",
            "assembly line",
            "foundry",
            "stamping",
            "industrial plant",
        ],
        &["plant"],
        &[],
    ),
    rule(
        SectorPreset::DowntownCommercial,
        &[
            "downtown_commercial",
            "downtown commercial",
            "retail strip",
            "shopping strip",
            "storefront",
            "strip mall",
            "commercial center",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::UrbanResidential,
        &[
            "urban_residential",
            "urban residential",
            "townhouse",
            "brownstone",
            "rowhouse",
            "condo",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::GardenEstate,
        &[
            "garden_estate",
            "estate",
            "compound",
            "courtyard",
            "garden",
            "yard",
            "villa",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::WoodedPark,
        &[
            "wooded_park",
            "park",
            "woods",
            "forest",
            "trail",
            "clearing",
            "grove",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::CornerBar,
        &[
            "corner_bar",
            "bar",
            "pub",
            "tavern",
            "club",
            "lounge",
            "saloon",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::OfficeFloor,
        &[
            "office_floor",
            "office",
            "corporate",
            "agency",
            "cubicle",
            "suite",
            "commercial",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::ResidentialApartment,
        &[
            "residential_apartment",
            "apartment",
            "flat",
            "safehouse",
            "house",
            "home",
            "residential",
            "motel",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::DockingBay,
        &["docking_bay", "dock", "cargo", "hangar", "bay"],
        &[],
        &[],
    ),
    rule(
        SectorPreset::MedLabSector,
        &["med", "trauma", "lab", "clinic", "ward"],
        &[],
        &[],
    ),
    rule(
        SectorPreset::UrbanBackAlley,
        &[
            "urban_back_alley",
            "back alley",
            "alleyway",
            "service alley",
            "fire escape",
            "alley",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::ParkingGarage,
        &[
            "parking_garage",
            "parking garage",
            "parking deck",
            "parking structure",
            "car park",
            "parkade",
            "switchback stairwell",
        ],
        &["garage"],
        &[],
    ),
    rule(
        SectorPreset::UrbanCrossroads,
        &[
            "urban_crossroads",
            "urban",
            "street",
            "road",
            "city",
            "crossroad",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::DerelictCorridor,
        &[
            "derelict_corridor",
            "corridor",
            "derelict",
            "breach",
            "tunnel",
            "bunker",
        ],
        &[],
        &[],
    ),
    rule(
        SectorPreset::OrbitalAirlock,
        &["orbital_airlock", "orbital", "airlock", "station"],
        &[],
        &[],
    ),
];

/// Infers the best matching [`SectorPreset`] from free-text scene descriptions across all `32` presets.
#[must_use]
pub fn infer_sector_preset(text: &str) -> SectorPreset {
    infer_sector_preset_or(text, SectorPreset::UrbanCrossroads)
}

/// Infers the best matching [`SectorPreset`] from free-text scene descriptions, falling back to `fallback`.
#[must_use]
pub fn infer_sector_preset_or(text: &str, fallback: SectorPreset) -> SectorPreset {
    if let Some(exact) = SectorPreset::from_code_str(text) {
        return exact;
    }
    let low = text.to_ascii_lowercase();
    let normalized = low.replace(['-', '_'], " ");
    let words: std::collections::HashSet<&str> = normalized.split_whitespace().collect();
    for r in SECTOR_PRESET_RULES {
        let primary = r.phrases.iter().any(|p| low.contains(p))
            || r.whole_words.iter().any(|w| words.contains(w));
        if primary && (r.secondary.is_empty() || r.secondary.iter().any(|s| low.contains(s))) {
            return r.preset;
        }
    }
    fallback
}

/// Minimum allowed width or height (cells = meters) for a single generated sector.
pub const MIN_SECTOR_DIM: i32 = satya_schema::MAP_MIN_DIM;
/// Maximum allowed width or height (cells = meters) for a single generated sector.
pub const MAX_SECTOR_DIM: i32 = 96;

/// Optional overrides passed to [`build_procedural_map_request_with_options`].
#[derive(Debug, Clone, Copy, Default)]
pub struct SectorGenOptions<'a> {
    pub title_override: Option<&'a str>,
    pub economic_tier: Option<EconomicTier>,
    pub zoning: Option<ZoningContext>,
}

/// Complete procedural sector: thin edge walls, `360°` oriented props, vector ground surfaces, and optional multi-floor stack.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProceduralSector {
    pub wall_edges: Vec<MapWallEdge>,
    pub props: Vec<MapPropPlacement>,
    pub surfaces: Vec<MapSurfaceFeature>,
    pub floors: Vec<MapFloorLevel>,
    pub active_floor: i32,
    pub faraday_zones: Vec<MapFaradayZone>,
    pub surveillance_nodes: Vec<MapSurveillanceNode>,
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
    match preset.spec().generator {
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

/// Complete Line-of-Sight, metric range, and cover evaluation between two continuous points in meters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TacticalLosEvaluation {
    pub attacker_m: (f32, f32),
    pub target_m: (f32, f32),
    /// Euclidean distance in meters.
    pub distance_m: f32,
    pub has_los: bool,
    pub cover_grade: CoverGrade,
    /// Recommended Satya Ranged External Modifier (`+0`, `+3`, `+4`, `+6`, or `+16` when blocked).
    pub recommended_delta_ext: i32,
    /// Sampled sightline segment `(start_m, target_m)` for 2D/3D overlay drawing.
    pub ray_points_m: Vec<(f32, f32)>,
}

#[derive(Debug, Clone, Copy, Default)]
struct RayObstruction {
    blocked: bool,
    half_cover: bool,
    concealment: bool,
}

fn eval_continuous_ray(
    scene: &TacticalSceneView<'_>,
    origin_m: (f32, f32),
    target_m: (f32, f32),
) -> RayObstruction {
    let mut obs = RayObstruction::default();
    let dx = target_m.0 - origin_m.0;
    let dy = target_m.1 - origin_m.1;
    let seg_len = (dx * dx + dy * dy).sqrt();
    if seg_len <= 1e-4 {
        return obs;
    }

    for edge in scene.edges {
        if let Some(t) = intersect_segment_edge(origin_m, target_m, edge) {
            let hit_dist = t * seg_len;
            if edge.kind.blocks_sight() {
                obs.blocked = true;
                return obs;
            }
            if edge.kind.provides_half_cover() && !edge_is_braced_skip(edge.kind, hit_dist) {
                obs.half_cover = true;
            }
        }
    }

    for p in scene.props {
        if let Some(hit) = intersect_segment_prop(p, origin_m, target_m) {
            let enter_dist = hit.t_enter * seg_len;
            if prop_is_braced_skip(hit.obstruction, enter_dist, hit.t_exit) {
                continue;
            }
            match hit.obstruction {
                PropObstruction::FullObstacle => {
                    obs.blocked = true;
                    return obs;
                }
                PropObstruction::HalfCover => obs.half_cover = true,
                PropObstruction::Concealment => obs.concealment = true,
                PropObstruction::FloorLayer => {}
            }
        }
    }

    if !obs.half_cover
        && seg_len > 1.2
        && topmost_surface_at_m(scene.surfaces, target_m.0, target_m.1)
            .is_some_and(|s| s.kind == SurfaceFeatureKind::DefensiveTrench)
        && !topmost_surface_at_m(scene.surfaces, origin_m.0, origin_m.1)
            .is_some_and(|s| s.kind == SurfaceFeatureKind::DefensiveTrench)
    {
        obs.half_cover = true;
    }
    obs
}

/// Analytical continuous Line-of-Sight, corner-peek, and cover evaluation between `attacker_m` and `target_m`.
#[must_use]
pub fn evaluate_los_continuous(
    scene: &TacticalSceneView<'_>,
    attacker_m: (f32, f32),
    target_m: (f32, f32),
) -> TacticalLosEvaluation {
    let dx = target_m.0 - attacker_m.0;
    let dy = target_m.1 - attacker_m.1;
    let raw_dist = (dx * dx + dy * dy).sqrt();
    let distance_m = round_cm_m(raw_dist);

    if raw_dist <= 0.05 {
        return TacticalLosEvaluation {
            attacker_m,
            target_m,
            distance_m: 0.0,
            has_los: true,
            cover_grade: CoverGrade::Clear,
            recommended_delta_ext: 0,
            ray_points_m: Vec::new(),
        };
    }

    let primary_obs = eval_continuous_ray(scene, attacker_m, target_m);
    if !primary_obs.blocked {
        let grade = if primary_obs.half_cover {
            CoverGrade::LowCover
        } else if primary_obs.concealment {
            CoverGrade::Concealment
        } else {
            CoverGrade::Clear
        };
        return TacticalLosEvaluation {
            attacker_m,
            target_m,
            distance_m,
            has_los: true,
            cover_grade: grade,
            recommended_delta_ext: grade.recommended_delta_ext(),
            ray_points_m: vec![attacker_m, target_m],
        };
    }

    // Perpendicular ±0.65m / ±0.85m step-out lean rays (plus fallback orthogonal ±0.65m).
    let ux = dx / raw_dist;
    let uy = dy / raw_dist;
    let leans = [
        (-uy * 0.65, ux * 0.65),
        (uy * 0.65, -ux * 0.65),
        (-uy * 0.85, ux * 0.85),
        (uy * 0.85, -ux * 0.85),
        (-0.65, 0.0),
        (0.65, 0.0),
        (0.0, -0.65),
        (0.0, 0.65),
    ];
    for &(ox, oy) in &leans {
        let peek = (attacker_m.0 + ox, attacker_m.1 + oy);
        if circle_collides_obstacles(
            scene.width_m,
            scene.height_m,
            scene.edges,
            scene.props,
            peek.0,
            peek.1,
            0.18,
        ) {
            continue;
        }
        let lean_clear = !eval_continuous_ray(scene, attacker_m, peek).blocked;
        if !lean_clear {
            continue;
        }
        if !eval_continuous_ray(scene, peek, target_m).blocked {
            return TacticalLosEvaluation {
                attacker_m,
                target_m,
                distance_m,
                has_los: true,
                cover_grade: CoverGrade::HighCover,
                recommended_delta_ext: CoverGrade::HighCover.recommended_delta_ext(),
                ray_points_m: vec![peek, target_m],
            };
        }
    }

    TacticalLosEvaluation {
        attacker_m,
        target_m,
        distance_m,
        has_los: false,
        cover_grade: CoverGrade::Blocked,
        recommended_delta_ext: CoverGrade::Blocked.recommended_delta_ext(),
        ray_points_m: vec![attacker_m, target_m],
    }
}

/// Default miniature focal vision cone span in degrees (`90°` forward arc).
pub const DEFAULT_TOKEN_FOCAL_FOV_DEG: f32 = 90.0;
/// Default miniature focal vision cone range in meters (`12.0m`).
pub const DEFAULT_TOKEN_FOCAL_RANGE_M: f32 = 12.0;
/// Default miniature peripheral awareness arc span in degrees (`180°` hemisphere).
pub const DEFAULT_TOKEN_PERIPHERAL_FOV_DEG: f32 = 180.0;
/// Default miniature peripheral awareness arc range in meters (`8.5m`).
pub const DEFAULT_TOKEN_PERIPHERAL_RANGE_M: f32 = 8.5;

/// Awareness sector of a target relative to an observer's facing direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FacingAwarenessArc {
    FocalFront,
    PeripheralFlank,
    RearBlindspot,
}

impl FacingAwarenessArc {
    /// Human-readable awareness sector badge label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::FocalFront => "Front",
            Self::PeripheralFlank => "Peripheral",
            Self::RearBlindspot => "Blindspot",
        }
    }
}

/// Wall- and obstacle-clipped focal + peripheral Field-of-View fan geometry for a miniature.
#[derive(Debug, Clone, PartialEq)]
pub struct TokenFovOverlay {
    pub entity_id: String,
    pub origin_m: (f32, f32),
    pub facing_deg: f32,
    pub focal_fov_deg: f32,
    pub focal_range_m: f32,
    pub focal_arc_m: Vec<(f32, f32)>,
    pub peripheral_fov_deg: f32,
    pub peripheral_range_m: f32,
    pub peripheral_arc_m: Vec<(f32, f32)>,
}

/// Maps compass degrees (`0° = North`, `90° = East`) to an 8-way compass label (`N..NW`).
#[must_use]
pub fn compass_label_for_deg(deg: i32) -> &'static str {
    const LABELS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let d = deg.rem_euclid(360);
    LABELS[(((d + 22) / 45) % 8) as usize]
}

/// Classifies `target_m` into `Front` (`±45°`), `Peripheral` (`±90°`), or `Blindspot` relative to `facing_deg`.
#[must_use]
pub fn classify_relative_facing_arc(
    observer_m: (f32, f32),
    facing_deg: f32,
    target_m: (f32, f32),
) -> FacingAwarenessArc {
    let dx = target_m.0 - observer_m.0;
    let dy = target_m.1 - observer_m.1;
    if dx.hypot(dy) <= 0.05 {
        return FacingAwarenessArc::FocalFront;
    }
    let bearing_deg = (dx.atan2(-dy).to_degrees() + 360.0).rem_euclid(360.0);
    let diff = ((bearing_deg - facing_deg.rem_euclid(360.0) + 540.0) % 360.0) - 180.0;
    let abs_diff = diff.abs();
    if abs_diff <= DEFAULT_TOKEN_FOCAL_FOV_DEG * 0.5 {
        FacingAwarenessArc::FocalFront
    } else if abs_diff <= DEFAULT_TOKEN_PERIPHERAL_FOV_DEG * 0.5 {
        FacingAwarenessArc::PeripheralFlank
    } else {
        FacingAwarenessArc::RearBlindspot
    }
}

/// Casts `num_rays + 1` sight rays across `[facing_deg - fov_deg/2, facing_deg + fov_deg/2]`
/// clipped against board edges, sight-blocking walls/closed doors, and `FullObstacle` props.
#[must_use]
pub fn compute_fov_fan_points_m(
    scene: &TacticalSceneView<'_>,
    origin_m: (f32, f32),
    facing_deg: f32,
    fov_deg: f32,
    range_m: f32,
    num_rays: usize,
) -> Vec<(f32, f32)> {
    let ray_steps = num_rays.max(4);
    let eff_range = range_m.max(0.25);
    let eff_fov = fov_deg.clamp(5.0, 360.0);
    let (ox, oy) = origin_m;
    let edge_pad = eff_range + 1.5;

    let near_edges: Vec<&MapWallEdge> = scene
        .edges
        .iter()
        .filter(|e| {
            if !e.kind.blocks_sight() {
                return false;
            }
            let (a, b) = edge_endpoints_m(e);
            a.0.min(b.0) <= ox + edge_pad
                && a.0.max(b.0) >= ox - edge_pad
                && a.1.min(b.1) <= oy + edge_pad
                && a.1.max(b.1) >= oy - edge_pad
        })
        .collect();

    let near_props: Vec<&MapPropPlacement> = scene
        .props
        .iter()
        .filter(|p| {
            if effective_obstruction(p) != PropObstruction::FullObstacle {
                return false;
            }
            let fp = p.footprint_m();
            let max_ext = fp.hx_m.max(fp.hy_m) + eff_range + 1.0;
            (fp.cx_m - ox).abs() <= max_ext && (fp.cy_m - oy).abs() <= max_ext
        })
        .collect();

    let start_deg = facing_deg - eff_fov * 0.5;
    let step_deg = eff_fov / ray_steps as f32;
    let mut pts = Vec::with_capacity(ray_steps + 1);

    for i in 0..=ray_steps {
        let angle_deg = start_deg + i as f32 * step_deg;
        let rad = angle_deg.to_radians();
        let dir = (rad.sin(), -rad.cos());
        let dx_r = dir.0 * eff_range;
        let dy_r = dir.1 * eff_range;
        let end_m = (ox + dx_r, oy + dy_r);

        let t_x = if dx_r > 1e-6 {
            ((scene.width_m - ox) / dx_r).max(0.0)
        } else if dx_r < -1e-6 {
            (-ox / dx_r).max(0.0)
        } else {
            1.0
        };
        let t_y = if dy_r > 1e-6 {
            ((scene.height_m - oy) / dy_r).max(0.0)
        } else if dy_r < -1e-6 {
            (-oy / dy_r).max(0.0)
        } else {
            1.0
        };
        let mut best_t = 1.0_f32.min(t_x).min(t_y);

        for &edge in &near_edges {
            if let Some(t) = intersect_segment_edge(origin_m, end_m, edge)
                && t < best_t
            {
                best_t = t;
            }
        }
        for &prop in &near_props {
            if let Some(hit) = intersect_segment_prop(prop, origin_m, end_m)
                && hit.obstruction == PropObstruction::FullObstacle
                && hit.t_enter < best_t
            {
                best_t = hit.t_enter;
            }
        }

        pts.push((ox + dx_r * best_t, oy + dy_r * best_t));
    }
    pts
}

/// Computes wall- and obstacle-clipped focal (`90°`, `12.0m`) and peripheral (`180°`, `8.5m`)
/// Field-of-View cones for `entity_id` at `origin_m` facing `facing_deg`.
#[must_use]
pub fn compute_token_fov_overlay(
    scene: &TacticalSceneView<'_>,
    entity_id: &str,
    origin_m: (f32, f32),
    facing_deg: f32,
) -> TokenFovOverlay {
    let focal_arc_m = compute_fov_fan_points_m(
        scene,
        origin_m,
        facing_deg,
        DEFAULT_TOKEN_FOCAL_FOV_DEG,
        DEFAULT_TOKEN_FOCAL_RANGE_M,
        36,
    );
    let peripheral_arc_m = compute_fov_fan_points_m(
        scene,
        origin_m,
        facing_deg,
        DEFAULT_TOKEN_PERIPHERAL_FOV_DEG,
        DEFAULT_TOKEN_PERIPHERAL_RANGE_M,
        48,
    );
    TokenFovOverlay {
        entity_id: entity_id.to_string(),
        origin_m,
        facing_deg: facing_deg.rem_euclid(360.0),
        focal_fov_deg: DEFAULT_TOKEN_FOCAL_FOV_DEG,
        focal_range_m: DEFAULT_TOKEN_FOCAL_RANGE_M,
        focal_arc_m,
        peripheral_fov_deg: DEFAULT_TOKEN_PERIPHERAL_FOV_DEG,
        peripheral_range_m: DEFAULT_TOKEN_PERIPHERAL_RANGE_M,
        peripheral_arc_m,
    }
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
        wall_edges,
        props,
        surfaces,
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
