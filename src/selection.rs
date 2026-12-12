//! Selections of any shape (rectangle, lasso, magic wand, and
//! combinations of them) and floating (lifted) pixel blocks.

use std::sync::Arc;

use crate::document::{Document, Rgba, TRANSPARENT};
use crate::raster::{self, Point};

/// A selection: its bounding box, and which pixels inside it are
/// selected (`None` means all of them: a plain rectangle).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sel {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// Row-major, `w × h`, relative to (x, y). Shared, so copies are cheap.
    pub mask: Option<Arc<[bool]>>,
}

/// How a new selection combines with the one already there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Replace,
    /// Shift: add to the selection.
    Add,
    /// Alt: take away from it.
    Subtract,
}

impl Op {
    pub fn from_modifiers(shift: bool, alt: bool) -> Self {
        if alt {
            Op::Subtract
        } else if shift {
            Op::Add
        } else {
            Op::Replace
        }
    }
}

/// Identifies a selection cheaply (its box and which mask it shares), to
/// tell when a cached outline is stale.
pub type SelKey = (i32, i32, i32, i32, usize);

impl Sel {
    pub fn key(&self) -> SelKey {
        let mask = self.mask.as_ref().map_or(0, |m| m.as_ptr() as usize);
        (self.x, self.y, self.w, self.h, mask)
    }

    pub fn rect(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self {
            x,
            y,
            w,
            h,
            mask: None,
        }
    }

    /// Selection spanning two corner pixels (inclusive), clipped to the doc.
    pub fn from_corners(a: Point, b: Point, doc_w: u32, doc_h: u32) -> Option<Self> {
        let x0 = a.0.min(b.0).max(0);
        let y0 = a.1.min(b.1).max(0);
        let x1 = a.0.max(b.0).min(doc_w as i32 - 1);
        let y1 = a.1.max(b.1).min(doc_h as i32 - 1);
        (x1 >= x0 && y1 >= y0).then(|| Self::rect(x0, y0, x1 - x0 + 1, y1 - y0 + 1))
    }

    pub fn all(doc: &Document) -> Self {
        Self::rect(0, 0, doc.width as i32, doc.height as i32)
    }

    pub fn contains(&self, p: Point) -> bool {
        let (dx, dy) = (p.0 - self.x, p.1 - self.y);
        if dx < 0 || dy < 0 || dx >= self.w || dy >= self.h {
            return false;
        }
        self.mask
            .as_ref()
            .is_none_or(|m| m[(dy * self.w + dx) as usize])
    }

    /// A selection from a canvas-sized mask, shrunk to its bounding box;
    /// `None` when nothing is selected.
    pub fn from_mask(mask: &[bool], doc_w: u32, doc_h: u32) -> Option<Self> {
        let (w, h) = (doc_w as i32, doc_h as i32);
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, -1, -1);
        for y in 0..h {
            for x in 0..w {
                if mask[(y * w + x) as usize] {
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                }
            }
        }
        if x1 < 0 {
            return None;
        }
        let (bw, bh) = (x1 - x0 + 1, y1 - y0 + 1);
        let local: Vec<bool> = (0..bh)
            .flat_map(|y| (0..bw).map(move |x| (x, y)))
            .map(|(x, y)| mask[((y0 + y) * w + x0 + x) as usize])
            .collect();
        let full = local.iter().all(|b| *b);
        Some(Self {
            x: x0,
            y: y0,
            w: bw,
            h: bh,
            mask: (!full).then(|| local.into()),
        })
    }

    /// This selection as a canvas-sized mask (clipped to the canvas).
    pub fn to_mask(&self, doc_w: u32, doc_h: u32) -> Vec<bool> {
        let (w, h) = (doc_w as i32, doc_h as i32);
        let mut out = vec![false; (w * h) as usize];
        for y in self.y.max(0)..(self.y + self.h).min(h) {
            for x in self.x.max(0)..(self.x + self.w).min(w) {
                out[(y * w + x) as usize] = self.contains((x, y));
            }
        }
        out
    }

    /// The part of this selection that's on the canvas.
    pub fn clipped(&self, doc_w: u32, doc_h: u32) -> Option<Self> {
        Self::from_mask(&self.to_mask(doc_w, doc_h), doc_w, doc_h)
    }

    /// Combine a new selection with the current one.
    pub fn combine(
        current: Option<&Sel>,
        new: Option<Sel>,
        op: Op,
        doc_w: u32,
        doc_h: u32,
    ) -> Option<Self> {
        let (cur, new) = match (op, current, new) {
            (Op::Replace, _, new) => return new,
            (Op::Add, None, new) => return new,
            (_, None, _) => return None,
            (_, Some(c), None) => return Some(c.clone()),
            (_, Some(c), Some(n)) => (c, n),
        };
        let mut m = cur.to_mask(doc_w, doc_h);
        for (a, b) in m.iter_mut().zip(new.to_mask(doc_w, doc_h)) {
            *a = match op {
                Op::Add => *a || b,
                _ => *a && !b,
            };
        }
        Self::from_mask(&m, doc_w, doc_h)
    }

    /// Mirror the selected shape within its bounding box.
    pub fn flipped(&self, horizontal: bool) -> Self {
        let mut s = self.clone();
        if let Some(m) = &self.mask {
            let px: Vec<Rgba> = m.iter().map(|b| [*b as u8, 0, 0, 0]).collect();
            let out = flip(&px, self.w, self.h, horizontal);
            s.mask = Some(out.iter().map(|p| p[0] == 1).collect());
        }
        s
    }

    /// Edges between selected and unselected pixels, as unit segments in
    /// pixel-corner coordinates (for drawing marching ants).
    pub fn outline(&self) -> Vec<(Point, Point)> {
        let mut out = Vec::new();
        let inside = |x: i32, y: i32| self.contains((x, y));
        for y in self.y..self.y + self.h {
            for x in self.x..self.x + self.w {
                if !inside(x, y) {
                    continue;
                }
                if !inside(x, y - 1) {
                    out.push(((x, y), (x + 1, y)));
                }
                if !inside(x, y + 1) {
                    out.push(((x, y + 1), (x + 1, y + 1)));
                }
                if !inside(x - 1, y) {
                    out.push(((x, y), (x, y + 1)));
                }
                if !inside(x + 1, y) {
                    out.push(((x + 1, y), (x + 1, y + 1)));
                }
            }
        }
        out
    }
}

/// The pixels inside a freehand loop: those whose centres the polygon
/// encloses (even-odd rule), plus every pixel on the path itself, so even
/// a thin stroke selects something. The loop closes back to its start.
pub fn lasso(points: &[Point], doc_w: u32, doc_h: u32) -> Option<Sel> {
    let (w, h) = (doc_w as i32, doc_h as i32);
    let mut mask = vec![false; (w * h) as usize];
    let mut mark = |x: i32, y: i32| {
        if x >= 0 && y >= 0 && x < w && y < h {
            mask[(y * w + x) as usize] = true;
        }
    };
    let n = points.len();
    for i in 0..n {
        for (x, y) in raster::line(points[i], points[(i + 1) % n]) {
            mark(x, y);
        }
    }
    if n >= 3 {
        for y in 0..h {
            let cy = y as f32 + 0.5;
            // where the polygon's edges cross this row of pixel centres
            let mut xs: Vec<f32> = Vec::new();
            for i in 0..n {
                let (a, b) = (points[i], points[(i + 1) % n]);
                let (ay, by) = (a.1 as f32 + 0.5, b.1 as f32 + 0.5);
                if (ay <= cy) != (by <= cy) {
                    let t = (cy - ay) / (by - ay);
                    xs.push(a.0 as f32 + 0.5 + t * (b.0 - a.0) as f32);
                }
            }
            xs.sort_by(f32::total_cmp);
            for pair in xs.as_chunks::<2>().0 {
                let from = (pair[0] - 0.5).ceil().max(0.0) as i32;
                let to = (pair[1] - 0.5).floor().min(w as f32 - 1.0) as i32;
                for x in from..=to {
                    mark(x, y);
                }
            }
        }
    }
    Sel::from_mask(&mask, doc_w, doc_h)
}

/// Magic wand: the pixels Fill would fill from `p`.
pub fn wand(
    pixels: &[Rgba],
    doc_w: u32,
    doc_h: u32,
    p: Point,
    tolerance: u8,
    contiguous: bool,
) -> Option<Sel> {
    let mut mask = vec![false; pixels.len()];
    for i in raster::flood_fill(pixels, doc_w, doc_h, p, tolerance, contiguous) {
        mask[i] = true;
    }
    Sel::from_mask(&mask, doc_w, doc_h)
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
    /// Which of the block's pixels are part of the selection (`None`: all).
    pub mask: Option<Arc<[bool]>>,
    pub frame: usize,
    pub layer: usize,
    /// Layer contents before the lift (for the undo patch).
    pub before: Vec<Rgba>,
    /// Layer contents with the lifted area cleared; re-stamped every move.
    pub base: Vec<Rgba>,
    /// The selection it was lifted from (`None` for a paste), to put it back.
    pub origin: Option<Sel>,
}

impl Floating {
    pub fn sel(&self) -> Sel {
        Sel {
            x: self.x,
            y: self.y,
            w: self.w,
            h: self.h,
            mask: self.mask.clone(),
        }
    }

    /// Lift `sel` out of the layer, leaving transparency behind.
    pub fn lift(doc: &mut Document, frame: usize, layer: usize, sel: &Sel) -> Self {
        let pixels = copy(doc, frame, layer, sel);
        let before = doc.buffer(frame, layer).to_vec();
        let mut base = before.clone();
        for y in sel.y..sel.y + sel.h {
            for x in sel.x..sel.x + sel.w {
                if let Some(i) = doc.index(x, y).filter(|_| sel.contains((x, y))) {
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
            mask: sel.mask.clone(),
            frame,
            layer,
            before,
            base,
            origin: Some(sel.clone()),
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
            mask: None,
            frame,
            layer,
            base: before.clone(),
            before,
            origin: None,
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
        self.mask = self.sel().flipped(horizontal).mask;
    }

    /// Replace the block with new pixels (a transform), keeping its centre.
    /// Every non-clear pixel of the result is part of the selection.
    pub fn replace(&mut self, pixels: Vec<Rgba>, w: i32, h: i32) {
        self.x += (self.w - w) / 2;
        self.y += (self.h - h) / 2;
        self.mask = Some(pixels.iter().map(|p| p[3] > 0).collect());
        (self.pixels, self.w, self.h) = (pixels, w, h);
    }
}

/// A copied block of pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub pixels: Vec<Rgba>,
    pub w: i32,
    pub h: i32,
}

/// The selected pixels in `sel`'s bounding box (unselected ones clear).
pub fn copy(doc: &Document, frame: usize, layer: usize, sel: &Sel) -> Vec<Rgba> {
    let buf = doc.buffer(frame, layer);
    let mut out = Vec::with_capacity((sel.w * sel.h) as usize);
    for y in sel.y..sel.y + sel.h {
        for x in sel.x..sel.x + sel.w {
            let i = doc.index(x, y).filter(|_| sel.contains((x, y)));
            out.push(i.map_or(TRANSPARENT, |i| buf[i]));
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

    fn shape(sel: &Sel, w: i32, h: i32) -> String {
        (0..h)
            .map(|y| {
                (0..w)
                    .map(|x| if sel.contains((x, y)) { '#' } else { '.' })
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("/")
    }

    #[test]
    fn from_corners_normalises_and_clips() {
        let s = Sel::from_corners((5, 5), (-3, 2), 4, 4).unwrap();
        assert_eq!(s, Sel::rect(0, 2, 4, 2));
        assert!(Sel::from_corners((9, 9), (10, 10), 4, 4).is_none());
        assert!(s.contains((3, 3)) && !s.contains((4, 3)));
    }

    #[test]
    fn lift_move_keeps_pixels_and_clears_origin() {
        let mut d = Document::new(4, 4);
        d.buffer_mut(0, 0)[0] = R;
        d.buffer_mut(0, 0)[15] = G;
        let mut f = Floating::lift(&mut d, 0, 0, &Sel::rect(0, 0, 1, 1));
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

    #[test]
    fn masks_shrink_to_their_bounds() {
        let mut m = vec![false; 16];
        m[5] = true;
        m[10] = true;
        let s = Sel::from_mask(&m, 4, 4).unwrap();
        assert_eq!((s.x, s.y, s.w, s.h), (1, 1, 2, 2));
        assert_eq!(shape(&s, 4, 4), "..../.#../..#./....");
        assert_eq!(s.to_mask(4, 4), m);
        let full = Sel::from_mask(&[true; 4], 2, 2).unwrap();
        assert!(full.mask.is_none(), "a full rectangle needs no mask");
        assert!(Sel::from_mask(&[false; 4], 2, 2).is_none());
        let off = Sel::rect(-1, -1, 2, 2).clipped(4, 4).unwrap();
        assert_eq!(off, Sel::rect(0, 0, 1, 1));
    }

    #[test]
    fn add_and_subtract() {
        let a = Sel::rect(0, 0, 2, 2);
        let b = Sel::rect(1, 1, 2, 2);
        let add = Sel::combine(Some(&a), Some(b.clone()), Op::Add, 3, 3).unwrap();
        assert_eq!(shape(&add, 3, 3), "##./###/.##");
        let sub = Sel::combine(Some(&a), Some(b.clone()), Op::Subtract, 3, 3).unwrap();
        assert_eq!(shape(&sub, 3, 3), "##./#../...");
        assert_eq!(
            Sel::combine(None, Some(b.clone()), Op::Add, 3, 3),
            Some(b.clone())
        );
        assert_eq!(
            Sel::combine(None, Some(b.clone()), Op::Subtract, 3, 3),
            None
        );
        assert_eq!(
            Sel::combine(Some(&a), Some(b.clone()), Op::Replace, 3, 3),
            Some(b)
        );
        assert_eq!(Op::from_modifiers(true, false), Op::Add);
        assert_eq!(Op::from_modifiers(true, true), Op::Subtract);
    }

    #[test]
    fn lasso_fills_the_loop() {
        let s = lasso(&[(2, 0), (4, 2), (2, 4), (0, 2)], 5, 5).unwrap();
        assert_eq!(shape(&s, 5, 5), "..#../.###./#####/.###./..#..");
        // an open, thin stroke still selects its path
        let line = lasso(&[(0, 0), (3, 0)], 5, 5).unwrap();
        assert_eq!((line.w, line.h), (4, 1));
        // off-canvas points are clipped
        let big = lasso(&[(-5, -5), (10, -5), (10, 10), (-5, 10)], 3, 3).unwrap();
        assert_eq!(big, Sel::rect(0, 0, 3, 3));
    }

    #[test]
    fn wand_selects_like_fill() {
        let px = vec![R, R, G, R];
        let s = wand(&px, 2, 2, (0, 0), 0, true).unwrap();
        assert_eq!(shape(&s, 2, 2), "##/.#", "(1,1) touches (1,0)");
        let px = vec![R, G, G, R];
        let s = wand(&px, 2, 2, (0, 0), 0, true).unwrap();
        assert_eq!(shape(&s, 2, 2), "#./..", "diagonals don't connect");
        let all = wand(&px, 2, 2, (0, 0), 0, false).unwrap();
        assert_eq!(shape(&all, 2, 2), "#./.#");
    }

    #[test]
    fn masked_lift_moves_only_the_shape() {
        let mut d = Document::new(3, 2);
        d.buffer_mut(0, 0)
            .copy_from_slice(&[R, G, TRANSPARENT, G, R, TRANSPARENT]);
        let diagonal = Sel::from_mask(&[true, false, false, false, true, false], 3, 2).unwrap();
        let mut f = Floating::lift(&mut d, 0, 0, &diagonal);
        f.x += 1;
        f.apply(&mut d);
        // the reds moved right; the greens stayed
        assert_eq!(
            d.buffer(0, 0),
            &[TRANSPARENT, R, TRANSPARENT, G, TRANSPARENT, R]
        );
        assert!(f.sel().contains((1, 0)) && !f.sel().contains((2, 0)));
        f.flip(true);
        assert!(f.sel().contains((2, 0)), "the mask flips with the pixels");
        let picked = Sel::from_mask(&[false, true, false, true, false, false], 3, 2).unwrap();
        // its 2×2 bounding box, with the unpicked corners clear
        assert_eq!(
            copy(&d, 0, 0, &picked),
            vec![TRANSPARENT, R, G, TRANSPARENT]
        );
    }

    #[test]
    fn outline_traces_the_edge() {
        assert_eq!(Sel::rect(0, 0, 1, 1).outline().len(), 4);
        assert_eq!(Sel::rect(0, 0, 2, 1).outline().len(), 6);
        let l = Sel::from_mask(&[true, true, true, false], 2, 2).unwrap();
        assert_eq!(l.outline().len(), 8);
    }
}
