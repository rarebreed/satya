//! # Macro-World Zone Classification & Neighbor Transition Matrix (`map_world_transitions`)
//!
//! Classifies all 32 [`SectorPreset`]s into [`MacroZoneFamily`] buckets and selects
//! realistic road/water-gated neighbor presets (`Hospital`, `ShoppingPlaza`, `ShoppingMall`,
//! `Farms`, `BotanicalGarden`, `ManufacturingPlant`, `Warehouse`, and legacy zones).

use satya_schema::{EconomicTier, MapContinuationDir, WorldSectorCell, ZoningContext};

use crate::map_outdoor_gen::Rng;
use crate::tactical_map::SectorPreset;

/// Broad land-use / structural family used for run-depth decay and neighbor transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroZoneFamily {
    CommercialCore,
    UrbanResidential,
    SuburbanEstate,
    CivicCampus,
    IndustrialDistrict,
    NaturalWoodland,
    RuralFarmland,
    IndoorWing,
    FacilityWing,
}

impl MacroZoneFamily {
    /// Classifies a [`SectorPreset`] (plus optional [`ZoningContext`]) into its macro zone family.
    #[must_use]
    pub const fn for_preset(preset: SectorPreset, zoning: Option<ZoningContext>) -> Self {
        if let Some(z) = zoning {
            return match z {
                ZoningContext::DowntownCommercial => Self::CommercialCore,
                ZoningContext::UrbanResidential | ZoningContext::ProjectsHighDensity => {
                    Self::UrbanResidential
                }
                ZoningContext::SuburbanNeighborhood => Self::SuburbanEstate,
                ZoningContext::RuralCountryside => Self::RuralFarmland,
            };
        }
        match preset {
            SectorPreset::DowntownCommercial
            | SectorPreset::UrbanCrossroads
            | SectorPreset::UrbanBackAlley
            | SectorPreset::ParkingGarage
            | SectorPreset::ShoppingPlaza
            | SectorPreset::ShoppingMall
            | SectorPreset::FastFoodRestaurant
            | SectorPreset::BistroDiner
            | SectorPreset::FineDiningRestaurant => Self::CommercialCore,
            SectorPreset::SuburbanNeighborhood
            | SectorPreset::LuxuryMansion
            | SectorPreset::GardenEstate => Self::SuburbanEstate,
            SectorPreset::Hospital | SectorPreset::CommunityClinicAnnex => Self::CivicCampus,
            SectorPreset::ManufacturingPlant
            | SectorPreset::Warehouse
            | SectorPreset::BrownoutLogisticsDepot => Self::IndustrialDistrict,
            SectorPreset::WoodedPark
            | SectorPreset::WoodlandCreek
            | SectorPreset::BotanicalGarden
            | SectorPreset::RoadsideDitch => Self::NaturalWoodland,
            SectorPreset::RuralCountryside | SectorPreset::Farms => Self::RuralFarmland,
            SectorPreset::UrbanResidential
            | SectorPreset::ProjectsHighDensity
            | SectorPreset::SatyangSafehouse => Self::UrbanResidential,
            SectorPreset::ResidentialApartment
            | SectorPreset::OfficeFloor
            | SectorPreset::CornerBar => Self::IndoorWing,
            SectorPreset::DockingBay
            | SectorPreset::MedLabSector
            | SectorPreset::DerelictCorridor
            | SectorPreset::OrbitalAirlock
            | SectorPreset::CorporateServerBunker => Self::FacilityWing,
        }
    }
}

/// Resolved procedural specification for one newly stitched neighbor sector chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeighborSectorSpec {
    pub preset: SectorPreset,
    pub zoning: Option<ZoningContext>,
    pub economic_tier: Option<EconomicTier>,
    pub zone_depth: u8,
    /// When `Some(side)`, mirrors the generated chunk if needed so its main road faces `side`.
    pub preferred_road_side: Option<MapContinuationDir>,
}

fn urban_tier_shift(base: Option<EconomicTier>, roll: u32) -> EconomicTier {
    match base.unwrap_or(EconomicTier::MiddleClass) {
        EconomicTier::UpperMiddleClass | EconomicTier::LuxuryMansion => {
            if roll < 70 {
                EconomicTier::UpperMiddleClass
            } else {
                EconomicTier::MiddleClass
            }
        }
        EconomicTier::MiddleClass => {
            if roll < 65 {
                EconomicTier::MiddleClass
            } else {
                EconomicTier::UpperMiddleClass
            }
        }
        EconomicTier::LowIncome => {
            if roll < 65 {
                EconomicTier::LowIncome
            } else {
                EconomicTier::MiddleClass
            }
        }
    }
}

fn zoned(
    preset: SectorPreset,
    z: ZoningContext,
    t: EconomicTier,
    zd: u8,
    road: Option<MapContinuationDir>,
) -> NeighborSectorSpec {
    NeighborSectorSpec {
        preset,
        zoning: Some(z),
        economic_tier: Some(t),
        zone_depth: zd,
        preferred_road_side: road,
    }
}

fn plain(preset: SectorPreset, zd: u8, road: Option<MapContinuationDir>) -> NeighborSectorSpec {
    NeighborSectorSpec {
        preset,
        zoning: None,
        economic_tier: None,
        zone_depth: zd,
        preferred_road_side: road,
    }
}

fn pick_weighted<T: Copy>(roll: u32, table: &[(u32, T)], fallback: T) -> T {
    table
        .iter()
        .find(|&&(cutoff, _)| roll < cutoff)
        .map_or(fallback, |&(_, item)| item)
}

#[inline]
fn urban_res(tier: EconomicTier, zd: u8, road: Option<MapContinuationDir>) -> NeighborSectorSpec {
    zoned(
        SectorPreset::UrbanResidential,
        ZoningContext::UrbanResidential,
        tier,
        zd,
        road,
    )
}

#[inline]
fn suburb(tier: EconomicTier, zd: u8, road: Option<MapContinuationDir>) -> NeighborSectorSpec {
    zoned(
        SectorPreset::SuburbanNeighborhood,
        ZoningContext::SuburbanNeighborhood,
        tier,
        zd,
        road,
    )
}

#[inline]
fn rural(tier: EconomicTier, zd: u8, road: Option<MapContinuationDir>) -> NeighborSectorSpec {
    zoned(
        SectorPreset::RuralCountryside,
        ZoningContext::RuralCountryside,
        tier,
        zd,
        road,
    )
}

#[inline]
fn downtown(zd: u8, road: Option<MapContinuationDir>) -> NeighborSectorSpec {
    zoned(
        SectorPreset::DowntownCommercial,
        ZoningContext::DowntownCommercial,
        EconomicTier::UpperMiddleClass,
        zd,
        road,
    )
}

fn commercial_or_plain(
    preset: SectorPreset,
    zd: u8,
    road: Option<MapContinuationDir>,
) -> NeighborSectorSpec {
    if preset.is_zoned_preset() {
        downtown(zd, road)
    } else {
        plain(preset, zd, road)
    }
}

/// Distance-weighted and road/water-gated neighbor transition selector for stitching `dir` from `source`.
#[must_use]
pub fn select_neighbor_sector_transition(
    source: &WorldSectorCell,
    all_sectors: &[WorldSectorCell],
    target_coord: (i32, i32),
    dir: MapContinuationDir,
    seed: i64,
) -> NeighborSectorSpec {
    let src_preset = SectorPreset::from_code_str(&source.preset).unwrap_or_default();
    let src_edge = source.boundary.edge(dir);
    let family = MacroZoneFamily::for_preset(src_preset, source.zoning);
    let depth = source.zone_depth;
    let road_opp = src_edge.road_parallel.then_some(dir.opposite());

    let mut rng = Rng((seed as u64)
        ^ ((target_coord.0 as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
        ^ ((target_coord.1 as i64 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9))
        ^ ((dir as u64) << 40));
    let roll = (rng.next() % 100) as u32;
    let sub_roll = (rng.next() % 100) as u32;

    let orth_has_commercial = all_sectors.iter().any(|c| {
        (c.sector_x - target_coord.0).abs() + (c.sector_y - target_coord.1).abs() == 1
            && SectorPreset::from_code_str(&c.preset).is_some_and(|p| {
                matches!(
                    p,
                    SectorPreset::DowntownCommercial
                        | SectorPreset::UrbanCrossroads
                        | SectorPreset::ShoppingPlaza
                        | SectorPreset::ShoppingMall
                )
            })
    });

    match family {
        MacroZoneFamily::CommercialCore => {
            let is_plaza_or_mall = matches!(
                src_preset,
                SectorPreset::ShoppingPlaza | SectorPreset::ShoppingMall
            );
            if depth == 0 {
                if !is_plaza_or_mall && roll < 82 {
                    let next_p = if src_preset == SectorPreset::UrbanCrossroads && sub_roll < 55 {
                        SectorPreset::UrbanCrossroads
                    } else {
                        pick_weighted(
                            roll,
                            &[
                                (58, SectorPreset::DowntownCommercial),
                                (76, SectorPreset::UrbanCrossroads),
                            ],
                            SectorPreset::ShoppingPlaza,
                        )
                    };
                    commercial_or_plain(next_p, 1, road_opp)
                } else if is_plaza_or_mall && roll < 55 {
                    let next_p = pick_weighted(
                        sub_roll,
                        &[
                            (36, SectorPreset::DowntownCommercial),
                            (64, SectorPreset::ShoppingPlaza),
                            (86, SectorPreset::ShoppingMall),
                        ],
                        SectorPreset::Hospital,
                    );
                    commercial_or_plain(next_p, 1, road_opp)
                } else if !is_plaza_or_mall && roll >= 82 {
                    let p = pick_weighted(
                        roll,
                        &[(90, SectorPreset::Hospital), (96, SectorPreset::Warehouse)],
                        SectorPreset::ShoppingMall,
                    );
                    plain(p, 0, road_opp)
                } else if sub_roll < 70 {
                    urban_res(EconomicTier::UpperMiddleClass, 0, road_opp)
                } else {
                    suburb(EconomicTier::UpperMiddleClass, 0, road_opp)
                }
            } else if depth == 1 {
                if !is_plaza_or_mall && roll < 45 {
                    let next_p = if sub_roll < 60 {
                        SectorPreset::DowntownCommercial
                    } else {
                        SectorPreset::UrbanCrossroads
                    };
                    commercial_or_plain(next_p, 2, road_opp)
                } else if is_plaza_or_mall && roll < 30 {
                    plain(SectorPreset::ShoppingPlaza, 2, road_opp)
                } else if roll < 78 {
                    urban_res(EconomicTier::UpperMiddleClass, 0, road_opp)
                } else {
                    suburb(EconomicTier::UpperMiddleClass, 0, road_opp)
                }
            } else {
                pick_weighted(
                    roll,
                    &[
                        (65, urban_res(EconomicTier::UpperMiddleClass, 0, road_opp)),
                        (92, suburb(EconomicTier::UpperMiddleClass, 0, road_opp)),
                    ],
                    urban_res(EconomicTier::MiddleClass, 0, road_opp),
                )
            }
        }

        MacroZoneFamily::CivicCampus => {
            if src_edge.road_parallel {
                pick_weighted(
                    roll,
                    &[
                        (45, downtown(0, road_opp)),
                        (80, urban_res(EconomicTier::UpperMiddleClass, 0, road_opp)),
                    ],
                    plain(SectorPreset::UrbanCrossroads, 0, road_opp),
                )
            } else {
                let table = [
                    (
                        35,
                        if depth == 0 {
                            plain(SectorPreset::Hospital, 1, None)
                        } else {
                            urban_res(EconomicTier::UpperMiddleClass, 0, None)
                        },
                    ),
                    (68, urban_res(EconomicTier::UpperMiddleClass, 0, None)),
                ];
                pick_weighted(roll, &table, plain(SectorPreset::BotanicalGarden, 0, None))
            }
        }

        MacroZoneFamily::IndustrialDistrict => {
            if depth == 0 && roll < 65 {
                let wh_thresh = if src_preset == SectorPreset::ManufacturingPlant {
                    60
                } else {
                    55
                };
                let next_p = if sub_roll < wh_thresh {
                    SectorPreset::Warehouse
                } else {
                    SectorPreset::ManufacturingPlant
                };
                plain(next_p, 1, road_opp)
            } else {
                pick_weighted(
                    roll,
                    &[
                        (
                            42,
                            zoned(
                                SectorPreset::ProjectsHighDensity,
                                ZoningContext::ProjectsHighDensity,
                                EconomicTier::LowIncome,
                                0,
                                road_opp,
                            ),
                        ),
                        (72, plain(SectorPreset::UrbanCrossroads, 0, road_opp)),
                    ],
                    plain(SectorPreset::RoadsideDitch, 0, None),
                )
            }
        }

        MacroZoneFamily::NaturalWoodland => {
            if src_preset == SectorPreset::BotanicalGarden {
                if src_edge.road_parallel {
                    pick_weighted(
                        roll,
                        &[
                            (50, urban_res(EconomicTier::UpperMiddleClass, 0, road_opp)),
                            (82, suburb(EconomicTier::UpperMiddleClass, 0, road_opp)),
                        ],
                        zoned(
                            SectorPreset::LuxuryMansion,
                            ZoningContext::SuburbanNeighborhood,
                            EconomicTier::LuxuryMansion,
                            0,
                            road_opp,
                        ),
                    )
                } else {
                    pick_weighted(
                        roll,
                        &[
                            (
                                50,
                                plain(SectorPreset::WoodedPark, depth.saturating_add(1), None),
                            ),
                            (
                                82,
                                plain(SectorPreset::WoodlandCreek, depth.saturating_add(1), None),
                            ),
                        ],
                        suburb(EconomicTier::UpperMiddleClass, 0, None),
                    )
                }
            } else if src_edge.road_parallel {
                if src_preset == SectorPreset::WoodedPark {
                    let t1 = if sub_roll < 55 {
                        EconomicTier::UpperMiddleClass
                    } else {
                        EconomicTier::MiddleClass
                    };
                    let t2 = if sub_roll < 60 {
                        EconomicTier::UpperMiddleClass
                    } else {
                        EconomicTier::MiddleClass
                    };
                    pick_weighted(
                        roll,
                        &[
                            (40, urban_res(t1, 0, road_opp)),
                            (75, suburb(t2, 0, road_opp)),
                        ],
                        rural(EconomicTier::MiddleClass, 0, road_opp),
                    )
                } else {
                    pick_weighted(
                        roll,
                        &[
                            (55, rural(EconomicTier::LowIncome, 0, road_opp)),
                            (85, suburb(EconomicTier::MiddleClass, 0, road_opp)),
                        ],
                        plain(SectorPreset::WoodedPark, 0, road_opp),
                    )
                }
            } else if src_edge.has_water() {
                pick_weighted(
                    roll,
                    &[
                        (
                            55,
                            plain(SectorPreset::WoodlandCreek, depth.saturating_add(1), None),
                        ),
                        (85, rural(EconomicTier::MiddleClass, 0, None)),
                    ],
                    plain(SectorPreset::WoodedPark, depth.saturating_add(1), None),
                )
            } else if !src_edge.crossing_roads_cm.is_empty() {
                if depth < 2 {
                    pick_weighted(
                        roll,
                        &[
                            (45, rural(EconomicTier::MiddleClass, 0, None)),
                            (
                                75,
                                plain(SectorPreset::RoadsideDitch, depth.saturating_add(1), None),
                            ),
                        ],
                        plain(SectorPreset::WoodedPark, depth.saturating_add(1), None),
                    )
                } else if roll < 65 {
                    rural(EconomicTier::MiddleClass, 0, None)
                } else {
                    plain(SectorPreset::RoadsideDitch, 0, None)
                }
            } else {
                pick_weighted(
                    roll,
                    &[
                        (45, rural(EconomicTier::LowIncome, 0, None)),
                        (
                            78,
                            plain(SectorPreset::WoodedPark, depth.saturating_add(1), None),
                        ),
                    ],
                    plain(SectorPreset::WoodlandCreek, depth.saturating_add(1), None),
                )
            }
        }

        MacroZoneFamily::UrbanResidential => {
            let tier = urban_tier_shift(source.economic_tier, sub_roll);
            if depth < 2 {
                if src_preset == SectorPreset::ProjectsHighDensity && roll < 55 {
                    zoned(
                        SectorPreset::ProjectsHighDensity,
                        ZoningContext::ProjectsHighDensity,
                        EconomicTier::LowIncome,
                        depth + 1,
                        road_opp,
                    )
                } else if roll < 50 {
                    urban_res(tier, depth + 1, road_opp)
                } else if roll < 72 || (orth_has_commercial && roll < 82) {
                    if sub_roll < 30 {
                        plain(SectorPreset::ShoppingPlaza, 0, road_opp)
                    } else {
                        downtown(0, road_opp)
                    }
                } else if roll < 88 {
                    suburb(tier, 0, road_opp)
                } else {
                    plain(SectorPreset::WoodedPark, 0, road_opp)
                }
            } else {
                pick_weighted(
                    roll,
                    &[
                        (45, suburb(tier, 0, road_opp)),
                        (75, plain(SectorPreset::WoodedPark, 0, road_opp)),
                    ],
                    downtown(0, road_opp),
                )
            }
        }

        MacroZoneFamily::SuburbanEstate => {
            if matches!(
                src_preset,
                SectorPreset::LuxuryMansion | SectorPreset::GardenEstate
            ) {
                if src_edge.road_parallel {
                    pick_weighted(
                        roll,
                        &[
                            (60, suburb(EconomicTier::UpperMiddleClass, 0, road_opp)),
                            (
                                85,
                                zoned(
                                    SectorPreset::LuxuryMansion,
                                    ZoningContext::SuburbanNeighborhood,
                                    EconomicTier::LuxuryMansion,
                                    depth.saturating_add(1),
                                    road_opp,
                                ),
                            ),
                        ],
                        rural(EconomicTier::UpperMiddleClass, 0, road_opp),
                    )
                } else {
                    pick_weighted(
                        roll,
                        &[
                            (45, plain(SectorPreset::WoodedPark, 0, None)),
                            (75, rural(EconomicTier::MiddleClass, 0, None)),
                        ],
                        plain(SectorPreset::WoodlandCreek, 0, None),
                    )
                }
            } else if depth < 2 {
                let tier = urban_tier_shift(source.economic_tier, sub_roll);
                let estate = if sub_roll < 65 {
                    SectorPreset::LuxuryMansion
                } else {
                    SectorPreset::GardenEstate
                };
                pick_weighted(
                    roll,
                    &[
                        (55, suburb(tier, depth + 1, road_opp)),
                        (
                            70,
                            zoned(
                                estate,
                                ZoningContext::SuburbanNeighborhood,
                                EconomicTier::LuxuryMansion,
                                0,
                                road_opp,
                            ),
                        ),
                        (76, plain(SectorPreset::BotanicalGarden, 0, road_opp)),
                        (86, plain(SectorPreset::WoodedPark, 0, road_opp)),
                    ],
                    urban_res(tier, 0, road_opp),
                )
            } else {
                pick_weighted(
                    roll,
                    &[
                        (45, rural(EconomicTier::MiddleClass, 0, None)),
                        (80, plain(SectorPreset::WoodedPark, 0, road_opp)),
                    ],
                    plain(SectorPreset::RoadsideDitch, 0, None),
                )
            }
        }

        MacroZoneFamily::RuralFarmland => {
            if src_edge.has_water() && roll < 45 {
                plain(SectorPreset::WoodlandCreek, depth.saturating_add(1), None)
            } else if src_edge.has_any_road() && (45..75).contains(&roll) {
                plain(SectorPreset::RoadsideDitch, 0, None)
            } else if src_edge.road_parallel && (75..90).contains(&roll) {
                suburb(EconomicTier::MiddleClass, 0, road_opp)
            } else {
                let next_d = (depth + 1).min(4);
                pick_weighted(
                    roll,
                    &[
                        (40, plain(SectorPreset::Farms, next_d, None)),
                        (68, rural(EconomicTier::LowIncome, next_d, None)),
                        (86, plain(SectorPreset::WoodedPark, 0, None)),
                    ],
                    plain(SectorPreset::WoodlandCreek, 0, None),
                )
            }
        }

        MacroZoneFamily::IndoorWing => {
            let next_p = if roll < 72 {
                src_preset
            } else {
                match src_preset {
                    SectorPreset::ResidentialApartment => {
                        if sub_roll < 60 {
                            SectorPreset::OfficeFloor
                        } else {
                            SectorPreset::CornerBar
                        }
                    }
                    SectorPreset::OfficeFloor => {
                        if sub_roll < 65 {
                            SectorPreset::ResidentialApartment
                        } else {
                            SectorPreset::CornerBar
                        }
                    }
                    _ => {
                        if sub_roll < 55 {
                            SectorPreset::ResidentialApartment
                        } else {
                            SectorPreset::OfficeFloor
                        }
                    }
                }
            };
            plain(next_p, depth.saturating_add(1), None)
        }

        MacroZoneFamily::FacilityWing => {
            let wings = [
                SectorPreset::DockingBay,
                SectorPreset::MedLabSector,
                SectorPreset::DerelictCorridor,
                SectorPreset::OrbitalAirlock,
            ];
            let next_p = if roll < 65 {
                src_preset
            } else {
                let candidates: Vec<SectorPreset> =
                    wings.into_iter().filter(|&p| p != src_preset).collect();
                candidates[(sub_roll as usize) % candidates.len()]
            };
            plain(next_p, depth.saturating_add(1), None)
        }
    }
}
