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
        Self {
            x: 0,
            y: 0,
            w: 16,
            h: 16,
        }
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
    /// Show the custom grid as isometric diamonds, `w` wide and `h` tall.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub iso: bool,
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
            iso: false,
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

    /// The nearest grid or guide line after `v` (`up`), or at or before
    /// it.
    fn line_beside(&self, v: i32, vertical: bool, up: bool) -> i32 {
        let (origin, size) = if vertical {
            (self.grid.x, self.grid.w.max(1) as i32)
        } else {
            (self.grid.y, self.grid.h.max(1) as i32)
        };
        let below = origin + (v - origin).div_euclid(size) * size;
        let mut best = if up { below + size } else { below };
        for g in self.guides.iter().filter(|g| g.vertical == vertical) {
            if up && g.at > v && g.at < best || !up && g.at <= v && g.at > best {
                best = g.at;
            }
        }
        best
    }

    /// Snap the far corner of a box from `start` (a line crossing): the
    /// whole cell the pointer `p` is in is included.
    pub fn snap_end(&self, start: (i32, i32), p: (i32, i32)) -> (i32, i32) {
        let fix = |s: i32, raw: i32, vertical: bool| {
            if raw >= s {
                (self.line_beside(raw, vertical, true) - 1).max(s)
            } else {
                self.line_beside(raw, vertical, false)
            }
        };
        (fix(start.0, p.0, true), fix(start.1, p.1, false))
    }
}

impl crate::app::App {
    /// `p` snapped to the nearest grid or guide crossing, when snapping
    /// is on.
    pub fn snapped_point(&self, p: (i32, i32)) -> (i32, i32) {
        if self.snap {
            self.doc.aids.snap(p)
        } else {
            p
        }
    }

    /// A box from `start` to `p` (both pixels inside it), snapped to
    /// whole grid cells when snapping is on.
    pub fn snapped_box(&self, start: (i32, i32), p: (i32, i32)) -> ((i32, i32), (i32, i32)) {
        if !self.snap {
            return (start, p);
        }
        // the corner nearest `start`, on the side `p` is
        let a = &self.doc.aids;
        let s = a.snap(start);
        (s, a.snap_end(s, p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapping() {
        let mut a = Aids {
            grid: Grid {
                x: 2,
                y: 0,
                w: 8,
                h: 8,
            },
            ..Aids::default()
        };
        assert_eq!(a.snap((5, 3)), (2, 0));
        assert_eq!(a.snap((7, 5)), (10, 8));
        a.guides.push(Guide {
            vertical: true,
            at: 6,
        });
        assert_eq!(a.snap((5, 3)), (6, 0), "a guide is a line too");
        // a marquee from (2, 0) dragged to (8, 9) covers whole cells
        let b = Aids {
            grid: Grid {
                x: 2,
                y: 0,
                w: 8,
                h: 8,
            },
            ..Aids::default()
        };
        // a marquee from (2, 0) takes in the whole cell the pointer is in
        assert_eq!(b.snap_end((2, 0), (8, 9)), (9, 15));
        assert_eq!(b.snap_end((2, 0), (13, 13)), (17, 15));
        assert_eq!(b.snap_axis(30, true, 1), None, "out of reach");
    }

    #[test]
    fn snapped_marquee_and_rectangle() {
        use crate::tools::Tool;
        use eframe::egui::Modifiers;
        let mut app = crate::app::App::with_document(crate::document::Document::new(32, 32));
        app.doc.aids.grid = Grid {
            x: 0,
            y: 0,
            w: 8,
            h: 8,
        };
        app.snap = true;
        app.set_tool(Tool::Select);
        app.press((3, 2), false, Modifiers::NONE);
        app.drag((13, 9), Modifiers::NONE);
        app.release();
        let s = app.selection.clone().expect("selected");
        assert_eq!((s.x, s.y, s.w, s.h), (0, 0, 16, 16), "whole cells");
        app.selection = None;
        app.set_tool(Tool::Rect);
        app.press((9, 9), false, Modifiers::NONE);
        app.drag((14, 13), Modifiers::NONE);
        app.release();
        let buf = app.doc.buffer(0, 0);
        assert_ne!(buf[8 * 32 + 8][3], 0);
        assert_ne!(buf[15 * 32 + 15][3], 0);
        assert_eq!(buf[16 * 32 + 16][3], 0);
    }
}
