//! Drawing aids saved with a document: the custom grid, guides and the
//! pixel aspect ratio. (Reference layers are a flag on the layer.)

use serde::{Deserialize, Serialize};

/// A grid of cells, `w`×`h` pixels, lined up so a line passes through
/// (`x`, `y`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grid {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

impl Default for Grid {
    fn default() -> Self {
        Self { x: 0, y: 0, w: 16, h: 16 }
    }
}

/// A guide: a vertical line at x = `at` (between pixels `at − 1` and
/// `at`), or a horizontal one at y = `at`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Guide {
    pub vertical: bool,
    pub at: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Aids {
    #[serde(default)]
    pub grid: Grid,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guides: Vec<Guide>,
    /// How wide and tall each pixel shows: (1, 1) square, (2, 1) wide.
    #[serde(default = "square")]
    pub pixel_ratio: (u8, u8),
}

fn square() -> (u8, u8) {
    (1, 1)
}

impl Default for Aids {
    fn default() -> Self {
        Self {
            grid: Grid::default(),
            guides: Vec::new(),
            pixel_ratio: (1, 1),
        }
    }
}

impl Aids {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The lines on one axis a point may snap to: the grid's and the
    /// guides'. Returns the nearest to `v`, if within `reach`.
    pub fn snap_axis(&self, v: i32, vertical: bool, reach: i32) -> Option<i32> {
        let (origin, size) = if vertical {
            (self.grid.x, self.grid.w.max(1) as i32)
        } else {
            (self.grid.y, self.grid.h.max(1) as i32)
        };
        let below = origin + (v - origin).div_euclid(size) * size;
        let mut best: Option<i32> = None;
        let mut consider = |line: i32| {
            if (line - v).abs() <= reach && best.is_none_or(|b| (line - v).abs() < (b - v).abs()) {
                best = Some(line);
            }
        };
        consider(below);
        consider(below + size);
        for g in self.guides.iter().filter(|g| g.vertical == vertical) {
            consider(g.at);
        }
        best
    }

    /// Snap a corner point to the nearest grid or guide line on each axis.
    pub fn snap(&self, p: (i32, i32)) -> (i32, i32) {
        let reach = i32::MAX / 4;
        (
            self.snap_axis(p.0, true, reach).unwrap_or(p.0),
            self.snap_axis(p.1, false, reach).unwrap_or(p.1),
        )
    }

    /// Snap the far corner of a rectangle from `start` (whose lines are
    /// between pixels): the last pixel before the nearest line beyond.
    pub fn snap_end(&self, start: (i32, i32), p: (i32, i32)) -> (i32, i32) {
        let line = self.snap((p.0 + 1, p.1 + 1));
        let fix = |s: i32, l: i32, raw: i32| {
            if raw >= s {
                (l - 1).max(s)
            } else {
                l.min(s)
            }
        };
        (fix(start.0, line.0, p.0), fix(start.1, line.1, p.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapping() {
        let mut a = Aids::default();
        a.grid = Grid { x: 2, y: 0, w: 8, h: 8 };
        assert_eq!(a.snap((5, 3)), (2, 0));
        assert_eq!(a.snap((7, 5)), (10, 8));
        a.guides.push(Guide { vertical: true, at: 6 });
        assert_eq!(a.snap((5, 3)), (6, 0), "a guide is a line too");
        // a marquee from (2, 0) dragged to (8, 9) covers whole cells
        let b = Aids { grid: Grid { x: 2, y: 0, w: 8, h: 8 }, ..Aids::default() };
        assert_eq!(b.snap_end((2, 0), (8, 9)), (9, 7));
        assert_eq!(b.snap_end((2, 0), (13, 13)), (9, 15));
        assert_eq!(b.snap_axis(30, true, 1), None, "out of reach");
    }
}
