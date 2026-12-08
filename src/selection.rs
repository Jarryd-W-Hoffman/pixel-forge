//! Rectangular selections and floating (lifted) pixel blocks.

use crate::document::{Document, Rgba, TRANSPARENT};
use crate::raster::Point;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sel {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Sel {
    /// Selection spanning two corner pixels (inclusive), clipped to the doc.
    pub fn from_corners(a: Point, b: Point, doc_w: u32, doc_h: u32) -> Option<Self> {
        let x0 = a.0.min(b.0).max(0);
        let y0 = a.1.min(b.1).max(0);
        let x1 = a.0.max(b.0).min(doc_w as i32 - 1);
        let y1 = a.1.max(b.1).min(doc_h as i32 - 1);
        (x1 >= x0 && y1 >= y0).then_some(Self {
            x: x0,
            y: y0,
            w: x1 - x0 + 1,
            h: y1 - y0 + 1,
        })
    }

    pub fn all(doc: &Document) -> Self {
        Self {
            x: 0,
            y: 0,
            w: doc.width as i32,
            h: doc.height as i32,
        }
    }

    pub fn contains(&self, p: Point) -> bool {
        p.0 >= self.x && p.1 >= self.y && p.0 < self.x + self.w && p.1 < self.y + self.h
    }
}

/// A block of pixels detached from its layer while it is being moved.
#[derive(Clone, Debug)]
pub struct Floating {
    pub pixels: Vec<Rgba>,
    pub w: i32,
    pub h: i32,
    /// Current top-left position in document pixels (may be off-canvas).
    pub x: i32,
    pub y: i32,
    pub frame: usize,
    pub layer: usize,
    /// Layer contents before the lift (for the undo patch).
    pub before: Vec<Rgba>,
    /// Layer contents with the lifted area cleared; re-stamped every move.
    pub base: Vec<Rgba>,
}

impl Floating {
    pub fn sel(&self) -> Sel {
        Sel {
            x: self.x,
            y: self.y,
            w: self.w,
            h: self.h,
        }
    }

    /// Lift `sel` out of the layer, leaving transparency behind.
    pub fn lift(doc: &mut Document, frame: usize, layer: usize, sel: Sel) -> Self {
        let pixels = copy(doc, frame, layer, sel);
        let before = doc.buffer(frame, layer).to_vec();
        let mut base = before.clone();
        for y in sel.y..sel.y + sel.h {
            for x in sel.x..sel.x + sel.w {
                if let Some(i) = doc.index(x, y) {
                    base[i] = TRANSPARENT;
                }
            }
        }
        let f = Self {
            pixels,
            w: sel.w,
            h: sel.h,
            x: sel.x,
            y: sel.y,
            frame,
            layer,
            before,
            base,
        };
        f.apply(doc);
        f
    }

    /// A pasted block: nothing is cleared underneath.
    pub fn paste(doc: &mut Document, frame: usize, layer: usize, clip: &Clip, at: Point) -> Self {
        let before = doc.buffer(frame, layer).to_vec();
        let f = Self {
            pixels: clip.pixels.clone(),
            w: clip.w,
            h: clip.h,
            x: at.0,
            y: at.1,
            frame,
            layer,
            base: before.clone(),
            before,
        };
        f.apply(doc);
        f
    }

    /// Write `base` plus the floating block into the layer. Transparent
    /// floating pixels don't overwrite what is underneath.
    pub fn apply(&self, doc: &mut Document) {
        let (fx, fy, fw) = (self.x, self.y, self.w);
        let idx: Vec<(usize, Rgba)> = (0..self.h)
            .flat_map(|y| (0..fw).map(move |x| (x, y)))
            .filter_map(|(x, y)| {
                let p = self.pixels[(y * fw + x) as usize];
                (p[3] > 0)
                    .then(|| doc.index(fx + x, fy + y).map(|i| (i, p)))
                    .flatten()
            })
            .collect();
        let buf = doc.buffer_mut(self.frame, self.layer);
        buf.copy_from_slice(&self.base);
        for (i, p) in idx {
            buf[i] = p;
        }
    }

    pub fn flip(&mut self, horizontal: bool) {
        self.pixels = flip(&self.pixels, self.w, self.h, horizontal);
    }
}

/// A copied block of pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub pixels: Vec<Rgba>,
    pub w: i32,
    pub h: i32,
}

pub fn copy(doc: &Document, frame: usize, layer: usize, sel: Sel) -> Vec<Rgba> {
    let buf = doc.buffer(frame, layer);
    let mut out = Vec::with_capacity((sel.w * sel.h) as usize);
    for y in sel.y..sel.y + sel.h {
        for x in sel.x..sel.x + sel.w {
            out.push(doc.index(x, y).map_or(TRANSPARENT, |i| buf[i]));
        }
    }
    out
}

pub fn flip(px: &[Rgba], w: i32, h: i32, horizontal: bool) -> Vec<Rgba> {
    let mut out = Vec::with_capacity(px.len());
    for y in 0..h {
        for x in 0..w {
            let (sx, sy) = if horizontal {
                (w - 1 - x, y)
            } else {
                (x, h - 1 - y)
            };
            out.push(px[(sy * w + sx) as usize]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: Rgba = [255, 0, 0, 255];
    const G: Rgba = [0, 255, 0, 255];

    #[test]
    fn from_corners_normalises_and_clips() {
        let s = Sel::from_corners((5, 5), (-3, 2), 4, 4).unwrap();
        assert_eq!(
            s,
            Sel {
                x: 0,
                y: 2,
                w: 4,
                h: 2
            }
        );
        assert!(Sel::from_corners((9, 9), (10, 10), 4, 4).is_none());
        assert!(s.contains((3, 3)) && !s.contains((4, 3)));
    }

    #[test]
    fn lift_move_keeps_pixels_and_clears_origin() {
        let mut d = Document::new(4, 4);
        d.buffer_mut(0, 0)[0] = R;
        d.buffer_mut(0, 0)[15] = G;
        let mut f = Floating::lift(
            &mut d,
            0,
            0,
            Sel {
                x: 0,
                y: 0,
                w: 1,
                h: 1,
            },
        );
        assert_eq!(d.buffer(0, 0)[0], R, "lift alone changes nothing visible");
        f.x = 2;
        f.y = 1;
        f.apply(&mut d);
        assert_eq!(d.buffer(0, 0)[0], TRANSPARENT);
        assert_eq!(d.buffer(0, 0)[6], R);
        assert_eq!(d.buffer(0, 0)[15], G);
        assert_eq!(f.before[0], R);
    }

    #[test]
    fn transparent_floating_pixels_do_not_overwrite() {
        let mut d = Document::new(2, 1);
        d.buffer_mut(0, 0)[1] = G;
        let clip = Clip {
            pixels: vec![R, TRANSPARENT],
            w: 2,
            h: 1,
        };
        Floating::paste(&mut d, 0, 0, &clip, (0, 0));
        assert_eq!(d.buffer(0, 0), &[R, G]);
    }

    #[test]
    fn floating_off_canvas_is_clipped() {
        let mut d = Document::new(2, 2);
        let clip = Clip {
            pixels: vec![R; 4],
            w: 2,
            h: 2,
        };
        Floating::paste(&mut d, 0, 0, &clip, (1, -1));
        assert_eq!(d.buffer(0, 0), &[TRANSPARENT, R, TRANSPARENT, TRANSPARENT]);
    }

    #[test]
    fn flip_both_ways() {
        let px = vec![R, G, G, G];
        assert_eq!(flip(&px, 2, 2, true), vec![G, R, G, G]);
        assert_eq!(flip(&px, 2, 2, false), vec![G, G, R, G]);
    }
}
