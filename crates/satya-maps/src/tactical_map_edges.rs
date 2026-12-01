//! # Thin Edge Walls: `O(1)` Index (`tactical_map_edges`)
//!
//! Walls, doors, and windows in [`satya_schema::MapWallEdge`] sit on **cell boundaries** rather than
//! filling whole cells. [`WallEdgeIndex`] provides `O(1)` lookup of North/West edges built from
//! the wire list for [`crate::tactical_map_spatial::SpatialObstacleIndex`] and indoor furnishing.

use satya_schema::{EdgeSide, MapWallEdge, MaterialClass, WallEdgeKind};

/// Dense North/West edge lookup for a `width × height` board, preserving both [`WallEdgeKind`] and [`MaterialClass`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WallEdgeIndex {
    width: i32,
    height: i32,
    /// `width × (height + 1)` North edges, row-major by `y`.
    north: Vec<Option<(WallEdgeKind, MaterialClass)>>,
    /// `(width + 1) × height` West edges, row-major by `y`.
    west: Vec<Option<(WallEdgeKind, MaterialClass)>>,
}

impl WallEdgeIndex {
    /// Builds the index from wire edges. Records outside the board are ignored, and later records override earlier ones.
    #[must_use]
    pub fn from_edges(width: i32, height: i32, edges: &[MapWallEdge]) -> Self {
        let (w, h) = (width.max(0), height.max(0));
        let mut idx = Self {
            width: w,
            height: h,
            north: vec![None; (w * (h + 1)) as usize],
            west: vec![None; ((w + 1) * h) as usize],
        };
        for e in edges {
            idx.set_with_material(e.x, e.y, e.side, Some((e.kind, e.material)));
        }
        idx
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.north
            .iter()
            .chain(self.west.iter())
            .all(Option::is_none)
    }

    fn slot(&self, x: i32, y: i32, side: EdgeSide) -> Option<usize> {
        match side {
            EdgeSide::North if x >= 0 && x < self.width && y >= 0 && y <= self.height => {
                Some((y * self.width + x) as usize)
            }
            EdgeSide::West if x >= 0 && x <= self.width && y >= 0 && y < self.height => {
                Some((y * (self.width + 1) + x) as usize)
            }
            _ => None,
        }
    }

    /// Sets or clears one edge with an explicit [`MaterialClass`] (out-of-board addresses are ignored).
    pub fn set_with_material(
        &mut self,
        x: i32,
        y: i32,
        side: EdgeSide,
        entry: Option<(WallEdgeKind, MaterialClass)>,
    ) {
        if let Some(i) = self.slot(x, y, side) {
            match side {
                EdgeSide::North => self.north[i] = entry,
                EdgeSide::West => self.west[i] = entry,
            }
        }
    }

    /// Sets or clears one edge, preserving any existing [`MaterialClass`] on that slot (defaulting windows
    /// to [`MaterialClass::Glass`] and walls/doors to [`MaterialClass::Drywall`]).
    pub fn set(&mut self, x: i32, y: i32, side: EdgeSide, kind: Option<WallEdgeKind>) {
        let entry = kind.map(|k| {
            let mat = self
                .get_with_material(x, y, side)
                .map(|(_, m)| m)
                .unwrap_or_else(|| k.default_material());
            (k, mat)
        });
        self.set_with_material(x, y, side, entry);
    }

    /// Edge and material occupying `(x, y, side)`, if any.
    #[must_use]
    pub fn get_with_material(
        &self,
        x: i32,
        y: i32,
        side: EdgeSide,
    ) -> Option<(WallEdgeKind, MaterialClass)> {
        let i = self.slot(x, y, side)?;
        match side {
            EdgeSide::North => self.north[i],
            EdgeSide::West => self.west[i],
        }
    }

    /// Edge occupying `(x, y, side)`, if any.
    #[must_use]
    pub fn get(&self, x: i32, y: i32, side: EdgeSide) -> Option<WallEdgeKind> {
        self.get_with_material(x, y, side).map(|(k, _)| k)
    }

    /// Edge and material separating two orthogonally adjacent cells `a` and `b` (`None` if not adjacent or open).
    #[must_use]
    pub fn slot_between(
        &self,
        a: (i32, i32),
        b: (i32, i32),
    ) -> Option<(WallEdgeKind, MaterialClass)> {
        if a.1 == b.1 && (a.0 - b.0).abs() == 1 {
            self.get_with_material(a.0.max(b.0), a.1, EdgeSide::West)
        } else if a.0 == b.0 && (a.1 - b.1).abs() == 1 {
            self.get_with_material(a.0, a.1.max(b.1), EdgeSide::North)
        } else {
            None
        }
    }

    /// Edge separating two orthogonally adjacent cells `a` and `b` (`None` if not adjacent or open).
    #[must_use]
    pub fn between(&self, a: (i32, i32), b: (i32, i32)) -> Option<WallEdgeKind> {
        self.slot_between(a, b).map(|(k, _)| k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use satya_schema::MaterialClass;

    #[test]
    fn wall_edge_index_lookup_and_mutation() {
        let edges = vec![MapWallEdge {
            x: 3,
            y: 1,
            side: EdgeSide::West,
            kind: WallEdgeKind::Wall,
            material: MaterialClass::Drywall,
        }];
        let mut idx = WallEdgeIndex::from_edges(6, 5, &edges);
        assert_eq!(idx.between((2, 1), (3, 1)), Some(WallEdgeKind::Wall));
        assert_eq!(idx.between((3, 1), (4, 1)), None);
        idx.set(3, 1, EdgeSide::West, Some(WallEdgeKind::DoorOpen));
        assert_eq!(idx.between((2, 1), (3, 1)), Some(WallEdgeKind::DoorOpen));
    }
}
