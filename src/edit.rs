//! Editing operations: pointer gestures for every tool, selection,
//! clipboard and flips. All pixel changes end in a single history patch.

use eframe::egui::Modifiers;

use crate::app::App;
use crate::colour;
use crate::document::{Rgba, TRANSPARENT};
use crate::history::{Edit, Patch};
use crate::palette;
use crate::raster::{self, Point};
use crate::selection::{self, Clip, Floating, Sel};
use crate::tools::{Ink, Tool};

/// An in-progress pointer interaction.
pub enum Gesture {
    Brush {
        before: Vec<Rgba>,
        last: Point,
        colour: Rgba,
        /// Shading ink: the step along the ramp (+1 or -1) and the ramp.
        shade: Option<(i32, Vec<Rgba>)>,
        /// Distinct points painted so far, for pixel-perfect corner removal.
        path: Vec<Point>,
    },
    Gradient {
        before: Vec<Rgba>,
        start: Point,
        /// The pixels being filled: the selection, or the region under
        /// the press.
        area: Vec<usize>,
        stops: Vec<Rgba>,
    },
    Shape {
        before: Vec<Rgba>,
        start: Point,
        colour: Rgba,
    },
    Marquee {
        start: Point,
        end: Point,
    },
    Move {
        last: Point,
    },
    /// Eyedropper drag, or a press that was refused (locked layer).
    Idle,
}

/// Snap `b` relative to `a` to horizontal, vertical or 45°.
pub fn constrain_line(a: Point, b: Point) -> Point {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    if dx.abs() > 2 * dy.abs() {
        (b.0, a.1)
    } else if dy.abs() > 2 * dx.abs() {
        (a.0, b.1)
    } else {
        raster::constrain_square(a, b)
    }
}

impl App {
    // --- low-level helpers ---------------------------------------------

    fn layer_buf(&self) -> &[Rgba] {
        self.doc.buffer(self.frame, self.layer)
    }

    /// Selection mask for painting: `None` means the whole canvas.
    fn mask(&self) -> Option<Sel> {
        if self.floating.is_some() {
            None
        } else {
            self.selection
        }
    }

    /// Paint `colour` at `p` with the current brush, mirror and mask.
    /// `brush` = false paints exactly one pixel (filled shapes).
    fn plot(&mut self, p: Point, colour: Rgba, brush: bool) {
        let size = if brush { self.opts.brush } else { 1 };
        let mask = self.mask();
        let (w, h) = (self.doc.width, self.doc.height);
        let (frame, layer) = (self.frame, self.layer);
        for m in self.opts.mirror.points(p, w, h) {
            for q in raster::stamp(m, size) {
                if mask.is_some_and(|s| !s.contains(q)) {
                    continue;
                }
                if let Some(i) = self.doc.index(q.0, q.1) {
                    let buf = self.doc.buffer_mut(frame, layer);
                    if buf[i] != colour {
                        buf[i] = colour;
                        self.dirty = true;
                    }
                }
            }
        }
    }

    /// Shade at `p` with the brush, mirror and mask: each pixel steps
    /// along `ramp` from its colour before the stroke, so going over it
    /// again in the same stroke doesn't step twice.
    fn plot_shade(&mut self, p: Point, step: i32, ramp: &[Rgba], before: &[Rgba]) {
        let mask = self.mask();
        let (w, h) = (self.doc.width, self.doc.height);
        let (frame, layer, size) = (self.frame, self.layer, self.opts.brush);
        for m in self.opts.mirror.points(p, w, h) {
            for q in raster::stamp(m, size) {
                if mask.is_some_and(|s| !s.contains(q)) {
                    continue;
                }
                let Some(i) = self.doc.index(q.0, q.1) else {
                    continue;
                };
                if let Some(c) = palette::shade(ramp, before[i], step) {
                    let buf = self.doc.buffer_mut(frame, layer);
                    if buf[i] != c {
                        buf[i] = c;
                        self.dirty = true;
                    }
                }
            }
        }
    }

    fn brush_at(
        &mut self,
        p: Point,
        colour: Rgba,
        shade: &Option<(i32, Vec<Rgba>)>,
        before: &[Rgba],
    ) {
        match shade {
            Some((step, ramp)) => self.plot_shade(p, *step, ramp, before),
            None => self.plot(p, colour, true),
        }
    }

    /// Draw the gradient from `start` to `end` over `area`.
    fn render_gradient(
        &mut self,
        before: &[Rgba],
        start: Point,
        end: Point,
        area: &[usize],
        stops: &[Rgba],
    ) {
        let (frame, layer) = (self.frame, self.layer);
        let w = self.doc.width;
        let dither = self.opts.dither;
        let snap = self.doc.indexed.then(|| self.doc.palette.clone());
        let buf = self.doc.buffer_mut(frame, layer);
        buf.copy_from_slice(before);
        for &i in area {
            let (x, y) = ((i as u32 % w) as i32, (i as u32 / w) as i32);
            let t = colour::gradient_t(start, end, (x, y));
            let c = colour::gradient_colour(stops, t, dither, x, y);
            buf[i] = match &snap {
                Some(pal) => palette::snap(pal, c),
                None => c,
            };
        }
        self.dirty = true;
    }

    /// Restore `p` (and its mirrors) from `before` — pixel-perfect undo of
    /// an L-corner.
    fn unplot(&mut self, p: Point, before: &[Rgba]) {
        let (w, h) = (self.doc.width, self.doc.height);
        let (frame, layer) = (self.frame, self.layer);
        for m in self.opts.mirror.points(p, w, h) {
            if let Some(i) = self.doc.index(m.0, m.1) {
                self.doc.buffer_mut(frame, layer)[i] = before[i];
                self.dirty = true;
            }
        }
    }

    /// Diff the current layer against `before` and record it.
    pub fn push_patch(&mut self, before: &[Rgba]) {
        let w = self.doc.width;
        if let Some(p) = Patch::diff(w, self.frame, self.layer, before, self.layer_buf()) {
            self.history.push(Edit::Pixels(p));
            self.mark_modified();
        }
    }

    fn sample(&self, p: Point) -> Option<Rgba> {
        let i = self.doc.index(p.0, p.1)?;
        Some(self.doc.composite(self.frame)[i])
    }

    fn pick(&mut self, p: Point, secondary: bool) {
        if let Some(c) = self.sample(p) {
            if secondary {
                self.secondary = c;
            } else {
                self.primary = c;
            }
        }
    }

    /// Why the current layer can't be painted on, if it can't.
    fn layer_blocked(&self) -> Option<&'static str> {
        let l = &self.doc.layers[self.layer];
        if l.locked {
            Some("Layer is locked")
        } else if !l.visible {
            Some("Layer is hidden")
        } else {
            None
        }
    }

    // --- gestures --------------------------------------------------------

    pub fn press(&mut self, p: Point, secondary: bool, mods: Modifiers) {
        let (colour, other) = if secondary {
            (self.secondary, self.primary)
        } else {
            (self.primary, self.secondary)
        };
        let colour = self.paint_colour(colour);
        let tool = self.tool;

        // Alt turns any drawing tool into a temporary eyedropper.
        if tool == Tool::Eyedropper || (mods.alt && !matches!(tool, Tool::Select | Tool::Pan)) {
            self.picking_secondary = secondary;
            self.pick(p, secondary);
            self.gesture = Some(Gesture::Idle);
            return;
        }
        if tool == Tool::Select {
            self.press_select(p);
            return;
        }
        self.commit_floating();
        if let Some(why) = self.layer_blocked() {
            self.notify(why);
            self.gesture = Some(Gesture::Idle);
            return;
        }
        let before = self.layer_buf().to_vec();
        match tool {
            Tool::Pencil | Tool::Eraser => {
                let colour = if tool == Tool::Eraser {
                    TRANSPARENT
                } else {
                    colour
                };
                let shade = (tool == Tool::Pencil && self.opts.ink == Ink::Shading)
                    .then(|| (if secondary { -1 } else { 1 }, self.ramp()));
                self.brush_at(p, colour, &shade, &before);
                self.gesture = Some(Gesture::Brush {
                    before,
                    last: p,
                    colour,
                    shade,
                    path: vec![p],
                });
            }
            Tool::Fill => {
                self.fill(p, colour);
                self.push_patch(&before);
                self.gesture = Some(Gesture::Idle);
            }
            Tool::Gradient => {
                let (w, h) = (self.doc.width, self.doc.height);
                let area: Vec<usize> = match self.mask() {
                    Some(s) => (0..self.doc.len())
                        .filter(|&i| s.contains(((i as u32 % w) as i32, (i as u32 / w) as i32)))
                        .collect(),
                    None => raster::flood_fill(&before, w, h, p, self.opts.fill_tolerance, true),
                };
                let stops = if self.opts.gradient_ramp {
                    let mut r = self.ramp();
                    if secondary {
                        r.reverse();
                    }
                    r
                } else {
                    vec![colour, self.paint_colour(other)]
                };
                self.gesture = Some(Gesture::Gradient {
                    before,
                    start: p,
                    area,
                    stops,
                });
                self.drag(p, mods);
            }
            Tool::Line | Tool::Rect | Tool::Ellipse => {
                self.gesture = Some(Gesture::Shape {
                    before,
                    start: p,
                    colour,
                });
                self.drag(p, mods);
            }
            Tool::Eyedropper | Tool::Select | Tool::Pan => unreachable!(),
        }
    }

    pub fn drag(&mut self, p: Point, mods: Modifiers) {
        let Some(g) = self.gesture.take() else {
            return;
        };
        let g = match g {
            Gesture::Brush {
                before,
                last,
                colour,
                shade,
                mut path,
            } => {
                let perfect = self.opts.pixel_perfect && self.opts.brush == 1;
                for q in raster::line(last, p).into_iter().skip(1) {
                    self.brush_at(q, colour, &shade, &before);
                    path.push(q);
                    let n = path.len();
                    if perfect && n >= 3 {
                        let (a, b, c) = (path[n - 3], path[n - 2], path[n - 1]);
                        let diagonal = (a.0 - c.0).abs() == 1 && (a.1 - c.1).abs() == 1;
                        if diagonal && b != a && b != c {
                            self.unplot(b, &before);
                            path.remove(n - 2);
                        }
                    }
                }
                Gesture::Brush {
                    before,
                    last: p,
                    colour,
                    shade,
                    path,
                }
            }
            Gesture::Gradient {
                before,
                start,
                area,
                stops,
            } => {
                let end = if mods.shift {
                    constrain_line(start, p)
                } else {
                    p
                };
                self.render_gradient(&before, start, end, &area, &stops);
                Gesture::Gradient {
                    before,
                    start,
                    area,
                    stops,
                }
            }
            Gesture::Shape {
                before,
                start,
                colour,
            } => {
                let (frame, layer) = (self.frame, self.layer);
                self.doc.buffer_mut(frame, layer).copy_from_slice(&before);
                self.dirty = true;
                let filled = self.opts.shape_filled;
                let (pts, brush) = match self.tool {
                    Tool::Line => {
                        let end = if mods.shift {
                            constrain_line(start, p)
                        } else {
                            p
                        };
                        (raster::line(start, end), true)
                    }
                    t => {
                        let end = if mods.shift {
                            raster::constrain_square(start, p)
                        } else {
                            p
                        };
                        let pts = if t == Tool::Rect {
                            raster::rect(start, end, filled)
                        } else {
                            raster::ellipse(start, end, filled)
                        };
                        (pts, !filled)
                    }
                };
                for q in pts {
                    self.plot(q, colour, brush);
                }
                Gesture::Shape {
                    before,
                    start,
                    colour,
                }
            }
            Gesture::Marquee { start, .. } => {
                self.selection = Sel::from_corners(start, p, self.doc.width, self.doc.height);
                Gesture::Marquee { start, end: p }
            }
            Gesture::Move { last } => {
                self.move_floating(p.0 - last.0, p.1 - last.1);
                Gesture::Move { last: p }
            }
            Gesture::Idle => {
                if self.tool == Tool::Eyedropper {
                    let secondary = self.picking_secondary;
                    self.pick(p, secondary);
                }
                Gesture::Idle
            }
        };
        self.gesture = Some(g);
    }

    pub fn release(&mut self) {
        match self.gesture.take() {
            Some(Gesture::Brush { before, .. })
            | Some(Gesture::Shape { before, .. })
            | Some(Gesture::Gradient { before, .. }) => {
                self.push_patch(&before);
            }
            Some(Gesture::Marquee { start, end }) if start == end => {
                self.selection = None;
            }
            _ => {}
        }
    }

    /// Abandon an in-progress gesture, restoring the layer.
    pub fn cancel_gesture(&mut self) {
        self.wait_for_release |= self.gesture.is_some();
        match self.gesture.take() {
            Some(Gesture::Brush { before, .. })
            | Some(Gesture::Shape { before, .. })
            | Some(Gesture::Gradient { before, .. }) => {
                let (frame, layer) = (self.frame, self.layer);
                self.doc.buffer_mut(frame, layer).copy_from_slice(&before);
                self.dirty = true;
            }
            _ => {}
        }
    }

    fn fill(&mut self, p: Point, colour: Rgba) {
        let (w, h) = (self.doc.width, self.doc.height);
        let mask = self.mask();
        let idx = raster::flood_fill(
            self.layer_buf(),
            w,
            h,
            p,
            self.opts.fill_tolerance,
            self.opts.fill_contiguous,
        );
        let (frame, layer) = (self.frame, self.layer);
        let buf = self.doc.buffer_mut(frame, layer);
        for i in idx {
            let q = ((i as u32 % w) as i32, (i as u32 / w) as i32);
            if mask.is_none_or(|s| s.contains(q)) {
                buf[i] = colour;
            }
        }
        self.dirty = true;
    }

    // --- selection -------------------------------------------------------

    fn press_select(&mut self, p: Point) {
        if let Some(f) = &self.floating {
            if f.sel().contains(p) {
                self.gesture = Some(Gesture::Move { last: p });
                return;
            }
            self.commit_floating();
        } else if self.selection.is_some_and(|s| s.contains(p)) && self.lift() {
            self.gesture = Some(Gesture::Move { last: p });
            return;
        }
        self.selection = None;
        self.gesture = Some(Gesture::Marquee { start: p, end: p });
    }

    /// Lift the current selection into a floating block. Returns false if
    /// there is nothing to lift or the layer is locked.
    pub fn lift(&mut self) -> bool {
        if self.floating.is_some() {
            return true;
        }
        let Some(sel) = self.selection else {
            return false;
        };
        if let Some(why) = self.layer_blocked() {
            self.notify(why);
            return false;
        }
        self.floating = Some(Floating::lift(&mut self.doc, self.frame, self.layer, sel));
        true
    }

    fn move_floating(&mut self, dx: i32, dy: i32) {
        if let Some(f) = &mut self.floating {
            f.x += dx;
            f.y += dy;
            f.apply(&mut self.doc);
            self.selection = Some(f.sel());
            self.dirty = true;
        }
    }

    pub fn nudge(&mut self, dx: i32, dy: i32) {
        if self.lift() {
            self.move_floating(dx, dy);
        }
    }

    /// Drop the floating block into its layer and record the change.
    pub fn commit_floating(&mut self) {
        let Some(f) = self.floating.take() else {
            return;
        };
        let (w, h) = (self.doc.width, self.doc.height);
        self.selection = Sel::from_corners((f.x, f.y), (f.x + f.w - 1, f.y + f.h - 1), w, h);
        let (frame, layer) = (self.frame, self.layer);
        (self.frame, self.layer) = (f.frame, f.layer);
        self.push_patch(&f.before);
        (self.frame, self.layer) = (frame, layer);
    }

    pub fn select_all(&mut self) {
        self.commit_floating();
        self.selection = Some(Sel::all(&self.doc));
    }

    pub fn deselect(&mut self) {
        self.commit_floating();
        self.selection = None;
    }

    pub fn delete_selection(&mut self) {
        if let Some(mut f) = self.floating.take() {
            // discard the floating pixels, keep the cleared hole
            f.pixels.fill(TRANSPARENT);
            f.apply(&mut self.doc);
            self.floating = Some(f);
            self.commit_floating();
            self.dirty = true;
            return;
        }
        let Some(sel) = self.selection else {
            return;
        };
        if let Some(why) = self.layer_blocked() {
            self.notify(why);
            return;
        }
        let before = self.layer_buf().to_vec();
        let (frame, layer) = (self.frame, self.layer);
        for y in sel.y..sel.y + sel.h {
            for x in sel.x..sel.x + sel.w {
                if let Some(i) = self.doc.index(x, y) {
                    self.doc.buffer_mut(frame, layer)[i] = TRANSPARENT;
                }
            }
        }
        self.dirty = true;
        self.push_patch(&before);
    }

    pub fn copy(&mut self) -> bool {
        let Some(sel) = self.floating.as_ref().map(|f| f.sel()).or(self.selection) else {
            return false;
        };
        let pixels = match &self.floating {
            Some(f) => f.pixels.clone(),
            None => selection::copy(&self.doc, self.frame, self.layer, sel),
        };
        self.clipboard = Some((
            Clip {
                pixels,
                w: sel.w,
                h: sel.h,
            },
            (sel.x, sel.y),
        ));
        true
    }

    pub fn cut(&mut self) {
        if self.copy() {
            self.delete_selection();
        }
    }

    pub fn paste(&mut self) {
        let Some((clip, at)) = self.clipboard.clone() else {
            return;
        };
        self.commit_floating();
        if let Some(why) = self.layer_blocked() {
            self.notify(why);
            return;
        }
        let fits =
            at.0 + clip.w <= self.doc.width as i32 && at.1 + clip.h <= self.doc.height as i32;
        let at = if fits { at } else { (0, 0) };
        let f = Floating::paste(&mut self.doc, self.frame, self.layer, &clip, at);
        self.selection = Some(f.sel());
        self.floating = Some(f);
        self.tool = Tool::Select;
        self.dirty = true;
    }

    /// Flip the floating block, the selection, or the whole layer.
    pub fn flip(&mut self, horizontal: bool) {
        if self.selection.is_some() && self.lift() {
            if let Some(f) = &mut self.floating {
                f.flip(horizontal);
                f.apply(&mut self.doc);
                self.dirty = true;
            }
            return;
        }
        if let Some(why) = self.layer_blocked() {
            self.notify(why);
            return;
        }
        let before = self.layer_buf().to_vec();
        let (w, h) = (self.doc.width as i32, self.doc.height as i32);
        let flipped = selection::flip(&before, w, h, horizontal);
        let (frame, layer) = (self.frame, self.layer);
        self.doc.buffer_mut(frame, layer).copy_from_slice(&flipped);
        self.dirty = true;
        self.push_patch(&before);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Document;
    use crate::tools::Mirror;

    const RED: Rgba = [255, 0, 0, 255];

    fn app(w: u32, h: u32) -> App {
        let mut a = App::with_document(Document::new(w, h));
        a.primary = RED;
        a
    }

    fn stroke(a: &mut App, pts: &[Point]) {
        a.press(pts[0], false, Modifiers::NONE);
        for p in &pts[1..] {
            a.drag(*p, Modifiers::NONE);
        }
        a.release();
    }

    fn painted(a: &App) -> usize {
        a.doc.buffer(0, 0).iter().filter(|p| p[3] > 0).count()
    }

    #[test]
    fn pencil_stroke_is_one_undo_step() {
        let mut a = app(8, 8);
        stroke(&mut a, &[(0, 0), (7, 0)]);
        assert_eq!(painted(&a), 8);
        a.history.undo(&mut a.doc);
        assert_eq!(painted(&a), 0);
    }

    #[test]
    fn pixel_perfect_removes_l_corners() {
        let mut a = app(8, 8);
        a.opts.pixel_perfect = true;
        // a staircase drawn as orthogonal steps: (0,0)->(1,0)->(1,1)
        stroke(&mut a, &[(0, 0), (1, 0), (1, 1)]);
        assert_eq!(painted(&a), 2);
        let mut b = app(8, 8);
        b.opts.pixel_perfect = false;
        stroke(&mut b, &[(0, 0), (1, 0), (1, 1)]);
        assert_eq!(painted(&b), 3);
    }

    #[test]
    fn mirror_x_paints_both_sides() {
        let mut a = app(8, 8);
        a.opts.mirror = Mirror::X;
        stroke(&mut a, &[(1, 1)]);
        let buf = a.doc.buffer(0, 0);
        assert_eq!(buf[8 + 1], RED);
        assert_eq!(buf[8 + 6], RED);
    }

    #[test]
    fn eraser_and_secondary_colour() {
        let mut a = app(4, 4);
        a.secondary = [0, 0, 255, 255];
        a.press((0, 0), true, Modifiers::NONE);
        a.release();
        assert_eq!(a.doc.buffer(0, 0)[0], [0, 0, 255, 255]);
        a.tool = Tool::Eraser;
        stroke(&mut a, &[(0, 0)]);
        assert_eq!(a.doc.buffer(0, 0)[0], TRANSPARENT);
    }

    #[test]
    fn shapes_preview_then_commit_once() {
        let mut a = app(10, 10);
        a.tool = Tool::Rect;
        a.press((0, 0), false, Modifiers::NONE);
        a.drag((9, 9), Modifiers::NONE);
        a.drag((3, 3), Modifiers::NONE); // shrinking must clear the bigger preview
        a.release();
        assert_eq!(painted(&a), 12);
        assert!(a.history.undo(&mut a.doc));
        assert_eq!(painted(&a), 0);
    }

    #[test]
    fn shift_constrains_line() {
        assert_eq!(constrain_line((0, 0), (9, 1)), (9, 0));
        assert_eq!(constrain_line((0, 0), (1, 9)), (0, 9));
        assert_eq!(constrain_line((0, 0), (5, 4)), (5, 5));
    }

    #[test]
    fn fill_respects_selection_mask() {
        let mut a = app(4, 4);
        a.selection = Sel::from_corners((0, 0), (1, 1), 4, 4);
        a.tool = Tool::Fill;
        stroke(&mut a, &[(0, 0)]);
        assert_eq!(painted(&a), 4);
    }

    #[test]
    fn eyedropper_and_alt_pick() {
        let mut a = app(4, 4);
        a.doc.buffer_mut(0, 0)[5] = [1, 2, 3, 255];
        a.tool = Tool::Eyedropper;
        stroke(&mut a, &[(1, 1)]);
        assert_eq!(a.primary, [1, 2, 3, 255]);
        a.tool = Tool::Pencil;
        a.press((0, 0), true, Modifiers::ALT);
        a.release();
        assert_eq!(a.secondary, TRANSPARENT);
        assert_eq!(painted(&a), 1, "alt-click must not paint");
    }

    #[test]
    fn select_move_commit_undo() {
        let mut a = app(6, 6);
        a.doc.buffer_mut(0, 0)[0] = RED;
        a.tool = Tool::Select;
        stroke(&mut a, &[(0, 0), (1, 1)]); // marquee
        assert_eq!(a.selection, Sel::from_corners((0, 0), (1, 1), 6, 6));
        stroke(&mut a, &[(0, 0), (3, 2)]); // drag inside -> move
        assert!(a.floating.is_some());
        a.commit_floating();
        let buf = a.doc.buffer(0, 0);
        assert_eq!(buf[0], TRANSPARENT);
        assert_eq!(buf[2 * 6 + 3], RED);
        assert!(a.history.undo(&mut a.doc));
        assert_eq!(a.doc.buffer(0, 0)[0], RED);
    }

    #[test]
    fn click_without_drag_deselects() {
        let mut a = app(4, 4);
        a.tool = Tool::Select;
        a.selection = Sel::from_corners((0, 0), (1, 1), 4, 4);
        stroke(&mut a, &[(3, 3)]);
        assert_eq!(a.selection, None);
    }

    #[test]
    fn copy_paste_and_cut() {
        let mut a = app(4, 4);
        a.doc.buffer_mut(0, 0)[0] = RED;
        a.selection = Sel::from_corners((0, 0), (0, 0), 4, 4);
        a.cut();
        assert_eq!(painted(&a), 0);
        a.paste();
        a.nudge(2, 0);
        a.commit_floating();
        assert_eq!(a.doc.buffer(0, 0)[2], RED);
        assert_eq!(painted(&a), 1);
    }

    #[test]
    fn flip_whole_layer() {
        let mut a = app(3, 1);
        a.doc.buffer_mut(0, 0)[0] = RED;
        a.flip(true);
        assert_eq!(a.doc.buffer(0, 0)[2], RED);
    }

    #[test]
    fn cancel_restores_layer_and_waits_for_release() {
        let mut a = app(8, 8);
        a.tool = Tool::Rect;
        a.press((0, 0), false, Modifiers::NONE);
        a.drag((5, 5), Modifiers::NONE);
        assert!(painted(&a) > 0);
        a.cancel_gesture();
        assert_eq!(painted(&a), 0);
        assert!(a.wait_for_release);
        assert!(!a.history.can_undo());
    }

    #[test]
    fn locked_layer_refuses_paint() {
        let mut a = app(2, 2);
        a.doc.layers[0].locked = true;
        stroke(&mut a, &[(0, 0)]);
        assert_eq!(painted(&a), 0);
        assert!(!a.history.can_undo());
    }

    #[test]
    fn shading_steps_each_pixel_once_per_stroke() {
        let mut a = app(4, 1);
        let ramp = vec![[10, 10, 10, 255], [20, 20, 20, 255], [30, 30, 30, 255]];
        a.doc.palette = ramp.clone();
        a.doc
            .buffer_mut(0, 0)
            .copy_from_slice(&[ramp[0], ramp[1], ramp[2], RED]);
        a.opts.ink = Ink::Shading;
        // back and forth over the same pixels: still one step
        stroke(&mut a, &[(0, 0), (3, 0), (0, 0)]);
        assert_eq!(
            a.doc.buffer(0, 0),
            &[ramp[1], ramp[2], ramp[2], RED],
            "off-ramp pixels stay"
        );
        // right click steps back
        a.press((1, 0), true, Modifiers::NONE);
        a.release();
        assert_eq!(a.doc.buffer(0, 0)[1], ramp[1]);
        // a picked range limits the ramp: 20 is now its top
        a.palette_range = Some((0, 1));
        stroke(&mut a, &[(1, 0), (1, 0)]);
        assert_eq!(a.doc.buffer(0, 0)[1], ramp[1]);
        a.history.undo(&mut a.doc);
        a.history.undo(&mut a.doc);
        a.history.undo(&mut a.doc);
        assert_eq!(a.doc.buffer(0, 0)[0], ramp[0]);
    }

    #[test]
    fn gradient_fills_the_region_with_dithered_colours() {
        const BLUE: Rgba = [0, 0, 255, 255];
        let mut a = app(8, 2);
        a.tool = Tool::Gradient;
        a.secondary = BLUE;
        // a wall at x = 6 bounds the region
        for y in 0..2 {
            let i = (y * 8 + 6) as usize;
            a.doc.buffer_mut(0, 0)[i] = [9, 9, 9, 255];
        }
        stroke(&mut a, &[(0, 0), (5, 0)]);
        let buf = a.doc.buffer(0, 0);
        assert_eq!(buf[0], RED, "starts at primary");
        assert_eq!(buf[5], BLUE, "ends at secondary");
        assert!(
            buf[..6].iter().all(|p| *p == RED || *p == BLUE),
            "dithered: two colours only"
        );
        assert_eq!(buf[7][3], 0, "past the wall is untouched");
        assert_eq!(buf[6], [9, 9, 9, 255]);
        a.history.undo(&mut a.doc);
        assert_eq!(a.doc.buffer(0, 0)[0][3], 0, "one undo step");

        // smooth, through a selection
        a.opts.dither = crate::colour::Dither::None;
        a.selection = Some(Sel {
            x: 0,
            y: 0,
            w: 3,
            h: 1,
        });
        stroke(&mut a, &[(0, 0), (2, 0)]);
        assert_eq!(a.doc.buffer(0, 0)[1], [128, 0, 128, 255]);
        assert_eq!(a.doc.buffer(0, 0)[8][3], 0, "outside the selection");
    }

    #[test]
    fn indexed_mode_paints_palette_colours() {
        let mut a = app(2, 1);
        a.doc.palette = vec![[0, 0, 0, 255], [200, 0, 0, 255]];
        a.doc.indexed = true;
        a.primary = RED;
        stroke(&mut a, &[(0, 0), (0, 0)]);
        assert_eq!(a.doc.buffer(0, 0)[0], [200, 0, 0, 255]);
    }
}
