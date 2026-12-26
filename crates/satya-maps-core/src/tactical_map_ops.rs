//! Pure tactical battlemap mutation, validation, portal traversal, and spawn placement helpers
//! shared across `satya-maps`, `satya-signaling`, and offline tools.

use satya_schema::{
    CombatTrackerState, CoverGrade, EdgeSide, GmMapUpdateRequest, MapWallEdge, MessageVisibility,
    PropKind, SurfaceFeatureKind, TokenPlacement, WallEdgeKind, sanitize_portrait_url,
    validate_map_dimensions,
};

use crate::map_surface_queries::topmost_surface_at_m;
use crate::tactical_map::{SectorPreset, TacticalSceneView, evaluate_los_continuous};
use crate::tactical_map_geom::{
    TOKEN_RADIUS_M, circle_collides_obstacles, migrate_legacy_tiles_to_vector, prop_contains_point,
};

/// Maximum character length preserved for a saved or uploaded battlemap title.
pub const MAX_MAP_TITLE_CHARS: usize = 120;

/// Maximum character length preserved for battlemap GM notes.
pub const MAX_MAP_NOTES_CHARS: usize = 16_384;

/// Validates and normalizes an uploaded or imported [`GmMapUpdateRequest`] in place:
/// clamps scale/dimensions, sanitizes titles/notes/portrait URLs, migrates legacy `tiles`,
/// validates wall/surface bounds, and syncs the active floor snapshot.
pub fn sanitize_and_validate_map(map: &mut GmMapUpdateRequest) -> Result<(), String> {
    validate_map_dimensions(map.grid_width, map.grid_height)?;
    map.cell_size_cm = if map.cell_size_cm <= 0 {
        100
    } else {
        map.cell_size_cm.clamp(25, 250)
    };

    let trimmed_title = map.title.trim();
    map.title = if trimmed_title.is_empty() {
        "Untitled Battlemap".to_string()
    } else {
        trimmed_title.chars().take(MAX_MAP_TITLE_CHARS).collect()
    };

    if let Some(notes) = map.notes.as_mut()
        && notes.chars().count() > MAX_MAP_NOTES_CHARS
    {
        *notes = notes.chars().take(MAX_MAP_NOTES_CHARS).collect();
    }

    if !map.image_url.trim().is_empty() {
        map.image_url = sanitize_portrait_url(&map.image_url).unwrap_or_default();
    } else {
        map.image_url.clear();
    }
    for tv in &mut map.token_visuals {
        tv.portrait_url = tv.portrait_url.as_deref().and_then(sanitize_portrait_url);
    }

    if !map.tiles.is_empty() {
        migrate_legacy_tiles_to_vector(
            &map.tiles,
            map.grid_width,
            map.grid_height,
            &mut map.wall_edges,
            &mut map.props,
        );
        map.tiles.clear();
    }

    for edge in &map.wall_edges {
        if !edge.in_bounds(map.grid_width, map.grid_height) {
            return Err("Wall edge out of grid bounds".to_string());
        }
    }
    for sf in &map.surfaces {
        sf.validate_points()?;
    }
    for fl in &map.floors {
        for edge in &fl.wall_edges {
            if !edge.in_bounds(map.grid_width, map.grid_height) {
                return Err(format!(
                    "Wall edge on floor '{}' out of grid bounds",
                    fl.label
                ));
            }
        }
        for sf in &fl.surfaces {
            sf.validate_points()?;
        }
    }

    map.sync_active_floor_snapshot();
    Ok(())
}

/// Inserts or replaces a [`MapWallEdge`] matching `(x, y, side)` in `edges`.
pub fn upsert_wall_edge_in_list(edges: &mut Vec<MapWallEdge>, edge: MapWallEdge) {
    if let Some(slot) = edges
        .iter_mut()
        .find(|e| e.x == edge.x && e.y == edge.y && e.side == edge.side)
    {
        *slot = edge;
    } else {
        edges.push(edge);
    }
}

/// Toggles a `DoorClosed` <-> `DoorOpen` edge at `(x, y, side)` on `floor_index`,
/// returning the updated [`WallEdgeKind`] or a user-facing error message.
pub fn toggle_door_edge(
    map: &mut GmMapUpdateRequest,
    floor_index: i32,
    x: i32,
    y: i32,
    side: EdgeSide,
) -> Result<WallEdgeKind, String> {
    let is_active = floor_index == map.active_floor;
    let edges = if is_active {
        &mut map.wall_edges
    } else if let Some(fl) = map.floors.iter_mut().find(|f| f.floor_index == floor_index) {
        &mut fl.wall_edges
    } else {
        return Err(format!("Floor {floor_index} not found on tactical map"));
    };

    let Some(edge) = edges.iter_mut().find(|e| {
        e.x == x
            && e.y == y
            && e.side == side
            && matches!(e.kind, WallEdgeKind::DoorClosed | WallEdgeKind::DoorOpen)
    }) else {
        return Err("No door exists at the requested cell edge on this floor".to_string());
    };
    edge.kind = match edge.kind {
        WallEdgeKind::DoorClosed => WallEdgeKind::DoorOpen,
        WallEdgeKind::DoorOpen => WallEdgeKind::DoorClosed,
        other => other,
    };
    let next_kind = edge.kind;
    if is_active {
        map.sync_active_floor_snapshot();
    }
    Ok(next_kind)
}

/// Returns `true` when crossing between `from_floor` and `to_floor` has a vertical portal
/// (`Stairwell`, `ElevatorCar`, `ServiceElevator`, etc.) within `2.5m` (`250cm`) on BOTH
/// `from_floor` (near `from_cm`, when present) AND `to_floor` (near `to_cm`).
#[must_use]
pub fn is_near_vertical_portal(
    map: &GmMapUpdateRequest,
    from_floor: i32,
    to_floor: i32,
    from_cm: Option<(i32, i32)>,
    to_cm: (i32, i32),
) -> bool {
    let near_pt = |pcx: f32, pcy: f32, (qx, qy): (i32, i32)| -> bool {
        (pcx - qx as f32).hypot(pcy - qy as f32) <= 250.0
    };
    let dest_ok = map.props_on_floor(to_floor).iter().any(|p| {
        if !p.kind.is_vertical_portal() {
            return false;
        }
        let (cx, cy) = p.center_cm();
        near_pt(cx as f32, cy as f32, to_cm)
    });
    if !dest_ok {
        return false;
    }
    let Some(fc) = from_cm else {
        return true;
    };
    map.props_on_floor(from_floor).iter().any(|p| {
        if !p.kind.is_vertical_portal() {
            return false;
        }
        let (cx, cy) = p.center_cm();
        near_pt(cx as f32, cy as f32, fc)
    })
}

/// Returns the `(x_cm, y_cm)` center of the closest vertical portal on `to_floor` to `anchor_cm`.
#[must_use]
pub fn find_target_floor_portal_center_cm(
    map: &GmMapUpdateRequest,
    to_floor: i32,
    anchor_cm: (i32, i32),
) -> Option<(i32, i32)> {
    map.props_on_floor(to_floor)
        .iter()
        .filter(|p| p.kind.is_vertical_portal())
        .map(|p| p.center_cm())
        .min_by(|&(ax, ay), &(bx, by)| {
            let da = ((ax - anchor_cm.0) as f32).hypot((ay - anchor_cm.1) as f32);
            let db = ((bx - anchor_cm.0) as f32).hypot((by - anchor_cm.1) as f32);
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        })
}

/// Returns `true` when `(cx_m, cy_m)` on the active floor is clear of board walls, solid props,
/// water/ditch/hazard surfaces, and `occupied_m` tokens.
#[must_use]
pub fn is_spawn_point_free(
    map: &GmMapUpdateRequest,
    cx_m: f32,
    cy_m: f32,
    occupied_m: &[(f32, f32)],
) -> bool {
    let (board_w_m, board_h_m) = map.board_size_m();
    if cx_m < 0.45
        || cy_m < 0.45
        || cx_m > (board_w_m - 0.45).max(0.45)
        || cy_m > (board_h_m - 0.45).max(0.45)
    {
        return false;
    }
    let on_water = matches!(
        topmost_surface_at_m(&map.surfaces, cx_m, cy_m).map(|s| s.kind),
        Some(
            SurfaceFeatureKind::PoolWater
                | SurfaceFeatureKind::CreekChannel
                | SurfaceFeatureKind::DrainageDitch
        )
    );
    let on_hazard_prop = map.props.iter().any(|p| {
        !p.decorative
            && matches!(
                p.kind,
                PropKind::HazardSpill | PropKind::CreekWater | PropKind::DrainageDitch
            )
            && prop_contains_point(p, cx_m, cy_m, true)
    });
    !on_water
        && !on_hazard_prop
        && !circle_collides_obstacles(
            board_w_m,
            board_h_m,
            &map.wall_edges,
            &map.props,
            cx_m,
            cy_m,
            TOKEN_RADIUS_M,
        )
        && occupied_m
            .iter()
            .all(|&(ox, oy)| (cx_m - ox).hypot(cy_m - oy) >= TOKEN_RADIUS_M * 2.1)
}

/// Finds an unobstructed `(x_cm, y_cm)` spawn position near `(preferred_x_cm, preferred_y_cm)`
/// avoiding walls, solid props, hazard pools/creeks, and `occupied_m` tokens.
#[must_use]
pub fn find_unblocked_spawn_pos_cm(
    map: &GmMapUpdateRequest,
    preferred_x_cm: i32,
    preferred_y_cm: i32,
    occupied_m: &[(f32, f32)],
) -> (i32, i32) {
    let cell_cm = map.cell_size_cm.max(25);
    let (board_w_m, board_h_m) = map.board_size_m();
    let pref_x_m = (preferred_x_cm as f32 / 100.0).clamp(0.45, (board_w_m - 0.45).max(0.45));
    let pref_y_m = (preferred_y_cm as f32 / 100.0).clamp(0.45, (board_h_m - 0.45).max(0.45));
    if is_spawn_point_free(map, pref_x_m, pref_y_m, occupied_m) {
        return (
            (pref_x_m * 100.0).round() as i32,
            (pref_y_m * 100.0).round() as i32,
        );
    }
    for ring in 1..=(map.grid_width.max(map.grid_height) * 2) {
        let r_m = ring as f32 * 0.50;
        for angle_idx in 0..16 {
            let rad = (angle_idx as f32) * (std::f32::consts::TAU / 16.0);
            let cx_m = pref_x_m + r_m * rad.cos();
            let cy_m = pref_y_m + r_m * rad.sin();
            if is_spawn_point_free(map, cx_m, cy_m, occupied_m) {
                return ((cx_m * 100.0).round() as i32, (cy_m * 100.0).round() as i32);
            }
        }
    }
    let gx = (preferred_x_cm / cell_cm).clamp(0, (map.grid_width - 1).max(0));
    let gy = (preferred_y_cm / cell_cm).clamp(0, (map.grid_height - 1).max(0));
    (gx * cell_cm + cell_cm / 2, gy * cell_cm + cell_cm / 2)
}

/// Finds an unobstructed `(x_cm, y_cm)` spawn position for an opponent near `target_dist_m` from
/// `anchor_cm` with verified line of sight (`evaluate_los_continuous(...).has_los == true`).
/// For close-quarters spawns (`target_dist_m <= 3.5`), prefers `CoverGrade::Clear` so melee
/// duels begin face-to-face without walls or props between combatants.
#[must_use]
pub fn find_clear_los_opponent_spawn_cm(
    map: &GmMapUpdateRequest,
    anchor_cm: (i32, i32),
    preferred_cm: (i32, i32),
    target_dist_m: f32,
    occupied_m: &[(f32, f32)],
) -> (i32, i32) {
    let (board_w_m, board_h_m) = map.board_size_m();
    let max_span_m = board_w_m.max(board_h_m).max(2.0);
    let desired_dist_m = target_dist_m.clamp(1.0, max_span_m);
    let prefer_clear = desired_dist_m <= 3.5;

    let anchor_m = (anchor_cm.0 as f32 / 100.0, anchor_cm.1 as f32 / 100.0);
    let pref_m = (preferred_cm.0 as f32 / 100.0, preferred_cm.1 as f32 / 100.0);
    let scene = TacticalSceneView::from_map(map);

    if is_spawn_point_free(map, pref_m.0, pref_m.1, occupied_m) {
        let los = evaluate_los_continuous(&scene, anchor_m, pref_m);
        if los.has_los && (!prefer_clear || los.cover_grade == CoverGrade::Clear) {
            return (
                (pref_m.0 * 100.0).round() as i32,
                (pref_m.1 * 100.0).round() as i32,
            );
        }
    }

    let mut offsets = vec![0.0_f32];
    let max_step = (max_span_m * 2.0).ceil() as i32;
    for step in 1..=max_step {
        let d = step as f32 * 0.5;
        offsets.push(d);
        if desired_dist_m - d >= 0.9 {
            offsets.push(-d);
        }
    }

    let mut best: Option<(bool, f32, f32, f32, f32)> = None;
    for offset in offsets {
        let r_m = (desired_dist_m + offset).max(0.9);
        if r_m > max_span_m + 1.0 {
            continue;
        }
        for angle_idx in 0..24 {
            let rad = (angle_idx as f32) * (std::f32::consts::TAU / 24.0);
            let cx_m = anchor_m.0 + r_m * rad.cos();
            let cy_m = anchor_m.1 + r_m * rad.sin();
            if !is_spawn_point_free(map, cx_m, cy_m, occupied_m) {
                continue;
            }
            let los = evaluate_los_continuous(&scene, anchor_m, (cx_m, cy_m));
            if !los.has_los {
                continue;
            }
            let is_clear = los.cover_grade == CoverGrade::Clear;
            let dist_err = ((cx_m - anchor_m.0).hypot(cy_m - anchor_m.1) - desired_dist_m).abs();
            let pref_err = (cx_m - pref_m.0).hypot(cy_m - pref_m.1);
            let better = match best {
                None => true,
                Some((best_clear, best_dist_err, best_pref_err, _, _)) => {
                    (is_clear && !best_clear)
                        || (is_clear == best_clear
                            && (dist_err < best_dist_err - 0.15
                                || ((dist_err - best_dist_err).abs() <= 0.15
                                    && pref_err < best_pref_err)))
                }
            };
            if better {
                best = Some((is_clear, dist_err, pref_err, cx_m, cy_m));
            }
        }
        if let Some((best_clear, best_dist_err, _, cx_m, cy_m)) = best
            && (!prefer_clear || best_clear)
            && best_dist_err <= 0.75
        {
            return ((cx_m * 100.0).round() as i32, (cy_m * 100.0).round() as i32);
        }
    }

    if let Some((_, _, _, cx_m, cy_m)) = best {
        return ((cx_m * 100.0).round() as i32, (cy_m * 100.0).round() as i32);
    }

    find_unblocked_spawn_pos_cm(map, preferred_cm.0, preferred_cm.1, occupied_m)
}

/// Synchronizes [`CombatTrackerState`] combatants onto `active_map` (initializing a procedural
/// `16x12` Action Mode grid when `tracker.combat_active && active_map.is_none()`).
pub fn sync_combatants_onto_tactical_map(
    session_id: &str,
    tracker: &CombatTrackerState,
    active_map: &mut Option<GmMapUpdateRequest>,
) -> Option<GmMapUpdateRequest> {
    if !tracker.combat_active && active_map.is_none() {
        return None;
    }
    let map = active_map.get_or_insert_with(|| {
        let preset = SectorPreset::default();
        GmMapUpdateRequest {
            map_id: format!("map-action-stub-{session_id}"),
            title: format!("Action Mode Tactical Grid ({session_id})"),
            image_url: String::new(),
            grid_width: 16,
            grid_height: 12,
            tokens: Vec::new(),
            notes: Some(format!(
                "{} · Continuous Metric Arena (16m x 12m, Seed 42)",
                preset.subtitle()
            )),
            cell_size_cm: 100,
            theme_preset: Some(preset.as_str().to_string()),
            seed: Some(42),
            tiles: Vec::new(),
            token_visuals: Vec::new(),
            wall_edges: Vec::new(),
            props: Vec::new(),
            surfaces: Vec::new(),
            floors: Vec::new(),
            active_floor: 0,
            world_sectors: Vec::new(),
            ground_floor_override: None,
            ground_tint_rgb: None,
            ambient_light_delta_ext: 0,
            faraday_zones: Vec::new(),
            surveillance_nodes: Vec::new(),
        }
    });

    let cell_cm = map.cell_size_cm.max(25);
    let mut occupied_m: Vec<(f32, f32)> = map
        .tokens
        .iter()
        .filter(|t| map.token_floor(&t.entity_id) == map.active_floor)
        .map(|t| map.token_pos_m(t))
        .collect();
    for (idx, c) in tracker.combatants.iter().enumerate() {
        let x = c
            .grid_x
            .unwrap_or(4 + ((idx as i32) % 4) * 2)
            .clamp(0, map.grid_width - 1);
        let y = c
            .grid_y
            .unwrap_or(5 + ((idx as i32) / 4) * 2)
            .clamp(0, map.grid_height - 1);
        let label = match c.zone_label.as_deref() {
            Some(z) if !z.is_empty() => format!("{} [{}]", c.display_name, z),
            _ => c.display_name.clone(),
        };
        let existing_id = map
            .tokens
            .iter()
            .find(|t| t.entity_id == c.entity_id)
            .or_else(|| {
                map.tokens
                    .iter()
                    .find(|t| t.label == c.display_name || t.label == label)
            })
            .map(|t| t.entity_id.clone());
        if let Some(eid) = existing_id {
            if let Some(tok) = map.tokens.iter_mut().find(|t| t.entity_id == eid) {
                tok.label = label;
                if c.visibility == MessageVisibility::GmOnly {
                    tok.visibility = MessageVisibility::GmOnly;
                }
            }
        } else {
            let (px_cm, py_cm) = find_unblocked_spawn_pos_cm(
                map,
                x * cell_cm + cell_cm / 2,
                y * cell_cm + cell_cm / 2,
                &occupied_m,
            );
            occupied_m.push((px_cm as f32 / 100.0, py_cm as f32 / 100.0));
            let final_gx = (px_cm / cell_cm).clamp(0, (map.grid_width - 1).max(0));
            let final_gy = (py_cm / cell_cm).clamp(0, (map.grid_height - 1).max(0));
            map.tokens.push(TokenPlacement {
                entity_id: c.entity_id.clone(),
                label,
                x: final_gx,
                y: final_gy,
                visibility: c.visibility,
            });
            map.set_token_pos_cm(&c.entity_id, px_cm, py_cm);
        }
    }
    Some(map.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use satya_schema::MaterialClass;

    #[test]
    fn test_find_clear_los_opponent_spawn_avoids_walled_room() {
        let mut wall_edges = Vec::new();
        // Enclose a south room (y >= 8) with a brick wall along y=8
        for gx in 0..16 {
            wall_edges.push(MapWallEdge {
                x: gx,
                y: 8,
                side: EdgeSide::North,
                kind: WallEdgeKind::Wall,
                material: MaterialClass::Brick,
            });
        }
        let map = GmMapUpdateRequest {
            map_id: "map-los-spawn".to_string(),
            title: "LoS Spawn Test".to_string(),
            image_url: String::new(),
            grid_width: 16,
            grid_height: 12,
            tokens: Vec::new(),
            notes: None,
            cell_size_cm: 100,
            theme_preset: None,
            seed: None,
            tiles: Vec::new(),
            token_visuals: Vec::new(),
            wall_edges,
            props: Vec::new(),
            surfaces: Vec::new(),
            floors: Vec::new(),
            active_floor: 0,
            world_sectors: Vec::new(),
            ground_floor_override: None,
            ground_tint_rgb: None,
            ambient_light_delta_ext: 0,
            faraday_zones: Vec::new(),
            surveillance_nodes: Vec::new(),
        };
        let anchor_cm = (250, 750); // In open alley right north of the brick wall
        // Preferred coordinate lies inside the enclosed room behind the brick wall
        let preferred_behind_wall = (450, 950);
        let (ox_cm, oy_cm) = find_clear_los_opponent_spawn_cm(
            &map,
            anchor_cm,
            preferred_behind_wall,
            2.0,
            &[(2.5, 7.5)],
        );
        let scene = TacticalSceneView::from_map(&map);
        let los = evaluate_los_continuous(
            &scene,
            (2.5, 7.5),
            (ox_cm as f32 / 100.0, oy_cm as f32 / 100.0),
        );
        assert!(los.has_los, "opponent spawn must have unobstructed LoS");
        assert_eq!(los.cover_grade, CoverGrade::Clear);
        assert!(
            oy_cm < 800,
            "opponent must spawn in open alley north of brick wall, got y={oy_cm}cm"
        );
    }
}
