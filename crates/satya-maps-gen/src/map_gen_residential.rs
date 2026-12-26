//! # Composable Multi-Tier Residential Home Generator (`map_gen_residential`)
//!
//! Decouples residential floorplan architecture ([`EconomicTier`]: `LowIncome`, `MiddleClass`,
//! `UpperMiddleClass`, `LuxuryMansion`) from land-use placement ([`crate::map_gen_zoning`]).
//! Supports multi-level generation (`B1` cellar/vault, `1F` ground floor, `2F` upper suites)
//! with vertically aligned [`PropKind::Stairwell`] shafts and 100% doorway connectivity.

use satya_schema::{EconomicTier, MapFloorLevel, MapPropPlacement, MapWallEdge};
#[cfg(test)]
use satya_schema::{PropKind, SurfaceFeatureKind};

pub use crate::map_gen_common::{CardinalEntry, FloorContent, LotBox};
use crate::map_gen_common::{floor_level_from_content, trim_obstacles_until_connected};
use crate::map_home_floorplan::{
    BlueprintFloorSpec, HomeGenConfig, build_blueprint_floor, plan_home_blueprint,
};
use crate::tactical_map_inspect::walkable_region_connected;

/// Vertical shaft record keeping `B1`, `1F`, and `2F` stairs identically registered in `(x, y)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StairAnchor {
    pub x: i32,
    pub y: i32,
    pub rot_deg: i32,
}

/// Multi-level output emitted by [`generate_home_in_lot`].
#[derive(Debug, Clone)]
pub struct GeneratedHome {
    pub lot: LotBox,
    pub basement: Option<FloorContent>,
    pub ground: FloorContent,
    pub upper: Option<FloorContent>,
    pub stair_anchors: Vec<StairAnchor>,
}

impl GeneratedHome {
    /// Converts upper/basement floor data into wire [`MapFloorLevel`] entries sorted ascending by `floor_index`.
    #[must_use]
    pub fn into_floor_levels(
        self,
        ground_merged: FloorContent,
        has_cellar: bool,
    ) -> Vec<MapFloorLevel> {
        let mut levels = Vec::new();
        if let Some(b1) = self.basement
            && has_cellar
        {
            levels.push(floor_level_from_content(
                -1,
                "B1 · Cellar & Vault",
                -320,
                b1,
                None,
            ));
        }
        levels.push(floor_level_from_content(
            0,
            "1F · Ground",
            0,
            ground_merged,
            None,
        ));
        if let Some(f2) = self.upper {
            levels.push(floor_level_from_content(
                1,
                "2F · Upper Level",
                340,
                f2,
                None,
            ));
        }
        levels.sort_by_key(|f| f.floor_index);
        levels
    }
}

/// Checks that every walkable `1.0m` cell inside `lot` forms one connected component from the first open cell
/// (or stairwell landing), ignoring regions outside `lot` for self-contained `B1`/`2F` levels.
#[must_use]
pub fn floor_lot_connected(
    board_w: i32,
    board_h: i32,
    lot: LotBox,
    edges: &[MapWallEdge],
    props: &[MapPropPlacement],
) -> bool {
    walkable_region_connected(board_w, board_h, Some((lot.x0, lot.y0, lot.x1, lot.y1)), edges, props)
}

/// Trims blocking props until `floor_lot_connected` passes, and verifies no wall edge is orphaned.
pub(crate) fn trim_floor_props_to_connected(
    board_w: i32,
    board_h: i32,
    lot: LotBox,
    edges: &[MapWallEdge],
    props: &mut Vec<MapPropPlacement>,
) {
    let mut dummy_surfaces = Vec::new();
    trim_obstacles_until_connected(
        board_w,
        board_h,
        edges,
        props,
        &mut dummy_surfaces,
        Some(lot),
    );
}

/// Request parameters for generating a primary residence or annex wing inside a board lot.
#[derive(Debug, Clone, Copy)]
pub struct HomeLotRequest<'a> {
    pub board_w: i32,
    pub board_h: i32,
    pub lot: LotBox,
    pub tier: EconomicTier,
    pub entry_side: CardinalEntry,
    pub allow_upper_floor: bool,
    pub allow_basement: bool,
    pub rear_door: bool,
    pub spawn_pads_m: &'a [(f32, f32)],
    pub seed: u64,
}

/// Composes a furnished residential structure scaled to `tier` inside `req.lot`, emitting ground
/// floor `1F` plus optional aligned upper floor (`2F`) and cellar (`B1`) levels.
#[must_use]
pub fn generate_home_in_lot(req: &HomeLotRequest<'_>) -> GeneratedHome {
    generate_home_in_lot_with_config(req, HomeGenConfig::PRIMARY)
}

/// Generates an attached estate guest or pavilion wing sharing the main residence's
/// estate grounds while omitting duplicate kitchens, laundry rooms, and garages.
#[must_use]
pub fn generate_annex_wing_in_lot(req: &HomeLotRequest<'_>) -> GeneratedHome {
    generate_home_in_lot_with_config(req, HomeGenConfig::ANNEX)
}

fn generate_home_in_lot_with_config(req: &HomeLotRequest<'_>, cfg: HomeGenConfig) -> GeneratedHome {
    let bp = plan_home_blueprint(
        req.lot,
        req.tier,
        req.entry_side,
        req.allow_upper_floor,
        req.allow_basement,
        cfg,
        req.seed,
    );
    let ground = build_blueprint_floor(&BlueprintFloorSpec {
        board_w: req.board_w,
        board_h: req.board_h,
        bp: &bp,
        tier: req.tier,
        entry_side: req.entry_side,
        floor_idx: 0,
        rear_door: req.rear_door,
        extra_reserves: req.spawn_pads_m,
        cfg,
        seed: req.seed,
    });
    let upper = if req.allow_upper_floor
        && bp.stair.is_some()
        && bp.main_wing.w() >= 5
        && bp.main_wing.h() >= 4
    {
        Some(build_blueprint_floor(&BlueprintFloorSpec {
            board_w: req.board_w,
            board_h: req.board_h,
            bp: &bp,
            tier: req.tier,
            entry_side: req.entry_side,
            floor_idx: 1,
            rear_door: false,
            extra_reserves: &[],
            cfg,
            seed: req.seed.wrapping_add(101),
        }))
    } else {
        None
    };
    let basement = if req.allow_basement
        && bp.stair.is_some()
        && bp.main_wing.w() >= 6
        && bp.main_wing.h() >= 5
    {
        Some(build_blueprint_floor(&BlueprintFloorSpec {
            board_w: req.board_w,
            board_h: req.board_h,
            bp: &bp,
            tier: req.tier,
            entry_side: req.entry_side,
            floor_idx: -1,
            rear_door: false,
            extra_reserves: &[],
            cfg,
            seed: req.seed.wrapping_add(202),
        }))
    } else {
        None
    };

    GeneratedHome {
        lot: req.lot,
        basement,
        ground,
        upper,
        stair_anchors: bp.stair.into_iter().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_wings_connected(board_w: i32, board_h: i32, floor: &FloorContent, label: &str) {
        let wings: Vec<LotBox> = floor
            .surfaces
            .iter()
            .filter(|s| s.kind == SurfaceFeatureKind::InteriorFloor && !s.points_cm.is_empty())
            .map(|s| {
                let x0 = s.points_cm.iter().map(|p| p.x_cm).min().unwrap_or(0) / 100;
                let y0 = s.points_cm.iter().map(|p| p.y_cm).min().unwrap_or(0) / 100;
                let x1 = s.points_cm.iter().map(|p| p.x_cm).max().unwrap_or(0) / 100;
                let y1 = s.points_cm.iter().map(|p| p.y_cm).max().unwrap_or(0) / 100;
                LotBox::new(x0, y0, x1, y1)
            })
            .collect();
        assert!(!wings.is_empty(), "{label} missing InteriorFloor wing");
        for wing in wings {
            assert!(
                floor_lot_connected(board_w, board_h, wing, &floor.wall_edges, &floor.props),
                "{label} wing {wing:?} disconnected"
            );
        }
    }

    #[test]
    fn all_economic_tiers_generate_connected_furnished_levels_and_aligned_stairs() {
        let lot = LotBox::new(4, 3, 24, 19);
        for tier in EconomicTier::ALL {
            for seed in [42_u64, 77, 108] {
                let allow_b1 = tier == EconomicTier::LuxuryMansion;
                let home = generate_home_in_lot(&HomeLotRequest {
                    board_w: 28,
                    board_h: 22,
                    lot,
                    tier,
                    entry_side: CardinalEntry::South,
                    allow_upper_floor: true,
                    allow_basement: allow_b1,
                    rear_door: true,
                    spawn_pads_m: &[],
                    seed,
                });
                assert!(!home.ground.wall_edges.is_empty(), "{tier:?} missing edges");
                assert!(!home.ground.props.is_empty(), "{tier:?} missing props");
                assert_wings_connected(28, 22, &home.ground, &format!("{tier:?}/{seed} 1F"));
                let f2 = home.upper.as_ref().expect("2F level present");
                assert_wings_connected(28, 22, f2, &format!("{tier:?}/{seed} 2F"));
                let st1 = home
                    .ground
                    .props
                    .iter()
                    .find(|p| p.kind == PropKind::Stairwell)
                    .unwrap();
                let st2 = f2
                    .props
                    .iter()
                    .find(|p| p.kind == PropKind::Stairwell)
                    .unwrap();
                assert_eq!(
                    st1.center_cm(),
                    st2.center_cm(),
                    "{tier:?} stairs must align across floors"
                );
                if allow_b1 {
                    let b1 = home.basement.as_ref().expect("B1 cellar present");
                    assert_wings_connected(28, 22, b1, &format!("{tier:?}/{seed} B1"));
                    let stb = b1
                        .props
                        .iter()
                        .find(|p| p.kind == PropKind::Stairwell)
                        .unwrap();
                    assert_eq!(st1.center_cm(), stb.center_cm());
                }
            }
        }
    }
}
