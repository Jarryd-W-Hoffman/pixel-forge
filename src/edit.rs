//! Editing operations: pointer gestures for every tool, selection,
//! clipboard and flips. All pixel changes end in a single history patch.

use crate::i18n::tr;
use eframe::egui::Modifiers;

use crate::app::App;
use crate::colour;
use crate::document::{Rgba, TRANSPARENT};
use crate::history::{Edit, Patch};
use crate::palette;
use crate::raster::{self, Point};
use crate::selection::{self, Clip, Floating, Op, Sel};
use crate::tools::{Ink, Tool};

/// An in-progress pointer interaction.
pub enum Gesture {
    Brush {
        before: Vec<Rgba>,
        last: Point,
        colour: Rgba,
        /// Shading ink: the step along the ramps (+1 or -1) and the ramps.
        shade: Option<(i32, Vec<Vec<Rgba>>)>,
        /// Distinct points painted so far, for pixel-perfect corner removal.
        path: Vec<Point>,
        /// Brush dynamics: how far the stroke has gone since the last stamp.
        travel: f32,
    },
    /// Posing a rigged part with the Pose tool.
    Pose(Box<crate::rig::PoseDrag>),
    /// Dragging out the curve mirror's axis.
    Axis {
        pts: Vec<Point>,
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
        /// The selection before this gesture, and how the new one joins it.
        base: Option<Sel>,
        op: Op,
    },
    Lasso {
        points: Vec<Point>,
        base: Option<Sel>,
        op: Op,
    },
    Move {
        last: Point,
    },
    /// Placing (or, with the eraser, clearing) tiles on a tilemap layer.
    Tiles {
        before: Vec<Rgba>,
        last: Point,
        tile: usize,
    },
    /// The slice tool: drawing a new slice (`index` none), or moving or
    /// resizing one.
    Slice {
        index: Option<usize>,
        start: Point,
        end: Point,
        orig: crate::slices::Rect,
        resize: bool,
        before: Vec<crate::slices::Slice>,
    },
    Spray {
        before: Vec<Rgba>,
        colour: Rgba,
    },
    /// Blur or jumble.
    Smudge {
        before: Vec<Rgba>,
        last: Point,
        jumble: bool,
    },
    Contour {
        before: Vec<Rgba>,
        points: Vec<Point>,
        colour: Rgba,
    },
    /// Placing a point of a polygon or curve.
    Path(Box<crate::paths::PathDraft>),
    /// Eyedropper drag, or a press that was refused (locked layer).
    Idle,
}

/// Snap `b` relative to `a` to the nearest of horizontal, vertical, 45°
/// and the 2:1 isometric angles (≈26.6° and ≈63.4°), on the exact
/// slope so the line comes out in even steps.
pub fn constrain_iso(a: Point, b: Point) -> Point {
    let (dx, dy) = ((b.0 - a.0) as f64, (b.1 - a.1) as f64);
    let dirs = [(1, 0), (2, 1), (1, 1), (1, 2), (0, 1)];
    let mut best = (f64::MIN, (0, 0), 0);
    for (ux, uy) in dirs {
        for (sx, sy) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (vx, vy) = ((ux * sx) as f64, (uy * sy) as f64);
            let len = vx.hypot(vy);
            // how far along this direction b is, and how close to it
            let along = (dx * vx + dy * vy) / len;
            let cos = along / dx.hypot(dy).max(1e-9);
            if cos > best.0 {
                let k = (along / len).round() as i32;
                best = (cos, (ux * sx, uy * sy), k.max(0));
            }
        }
    }
    let ((vx, vy), k) = (best.1, best.2);
    (a.0 + vx * k, a.1 + vy * k)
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
    /// Shift held while drawing a line: snap it, to 2:1 angles too when
    /// isometric lines are on.
    pub fn constrain(&self, a: Point, b: Point) -> Point {
        if self.opts.iso_lines {
            constrain_iso(a, b)
        } else {
            constrain_line(a, b)
        }
    }

    // --- low-level helpers ---------------------------------------------

    pub fn layer_buf(&self) -> &[Rgba] {
        self.doc.buffer(self.frame, self.layer)
    }

    /// Selection mask for painting: `None` means the whole canvas.
    pub(crate) fn mask(&self) -> Option<Sel> {
        if self.floating.is_some() {
            None
        } else {
            self.selection.clone()
        }
    }

    /// The brush's pixels as offsets from the pointer, each with its own
    /// colour when it's a custom brush.
    pub fn brush_points(&self) -> Vec<(Point, Option<Rgba>)> {
        match &self.opts.custom_brush {
            Some(b) => b.offsets().into_iter().map(|(o, c)| (o, Some(c))).collect(),
            None => raster::brush_offsets(
                self.opts.brush_shape,
                self.brush_size(),
                self.opts.brush_angle,
            )
            .into_iter()
            .map(|o| (o, None))
            .collect(),
        }
    }

    /// Paint `colour` at `p` with the current brush, ink, mirror and mask.
    /// `brush` = false paints exactly one pixel (filled shapes). A custom
    /// brush paints its own colours when `own_colours` is set.
    pub(crate) fn plot(&mut self, p: Point, colour: Rgba, brush: bool) {
        let stamp = if brush {
            self.brush_points()
        } else {
            vec![((0, 0), None)]
        };
        self.plot_stamp(p, colour, &stamp);
    }

    /// Where painting at `p` paints, by the mirror setting. Across a
    /// curve, it fills the gaps a stretching reflection would leave.
    fn mirror_targets(&mut self, p: Point) -> Vec<Point> {
        if self.curve_stroke {
            vec![p] // the stroke's mirror image is drawn as a stroke of its own
        } else if self.opts.mirror == crate::tools::Mirror::Curve {
            self.curve_targets(p)
        } else {
            self.opts.mirror_points(p, self.doc.width, self.doc.height)
        }
    }

    /// Paint `stamp` at `p` with the ink, mirror and mask.
    pub(crate) fn plot_stamp(&mut self, p: Point, colour: Rgba, stamp: &[(Point, Option<Rgba>)]) {
        let own = self.stroke_own_colours;
        let ink = self.stroke_ink;
        let (pattern, other) = (self.opts.pattern, self.stroke_other);
        let mask = self.mask();
        let (w, h) = (self.doc.width, self.doc.height);
        let (frame, layer) = (self.frame, self.layer);
        let p = self.tiled.wrap(p, w, h);
        for m in self.mirror_targets(p) {
            for &(o, c) in stamp {
                let q = self.tiled.wrap((m.0 + o.0, m.1 + o.1), w, h);
                if mask.as_ref().is_some_and(|s| !s.contains(q)) {
                    continue;
                }
                if let Some(i) = self.doc.index(q.0, q.1) {
                    let mut paint = if own { c.unwrap_or(colour) } else { colour };
                    if ink == Ink::Dither && !pattern.on(q.0, q.1) {
                        if other[3] == 0 {
                            continue; // the art shows through
                        }
                        paint = other;
                    }
                    let buf = self.doc.buffer_mut(frame, layer);
                    let new = ink.apply(buf[i], paint);
                    if buf[i] != new {
                        buf[i] = new;
                        self.damage_px(q);
                    }
                }
            }
        }
    }

    /// Shade at `p` with the brush, mirror and mask: each pixel steps
    /// along `ramp` from its colour before the stroke, so going over it
    /// again in the same stroke doesn't step twice.
    fn plot_shade(
        &mut self,
        p: Point,
        step: i32,
        ramps: &[Vec<Rgba>],
        before: &[Rgba],
        stamp: &[(Point, Option<Rgba>)],
    ) {
        let mask = self.mask();
        let (w, h) = (self.doc.width, self.doc.height);
        let (frame, layer) = (self.frame, self.layer);
        let p = self.tiled.wrap(p, w, h);
        for m in self.mirror_targets(p) {
            for &(o, _) in stamp {
                let q = self.tiled.wrap((m.0 + o.0, m.1 + o.1), w, h);
                if mask.as_ref().is_some_and(|s| !s.contains(q)) {
                    continue;
                }
                let Some(i) = self.doc.index(q.0, q.1) else {
                    continue;
                };
                if let Some(c) = palette::shade_any(ramps, before[i], step) {
                    let buf = self.doc.buffer_mut(frame, layer);
                    if buf[i] != c {
                        buf[i] = c;
                        self.damage_px(q);
                    }
                }
            }
        }
    }

    fn brush_at(
        &mut self,
        p: Point,
        colour: Rgba,
        shade: &Option<(i32, Vec<Vec<Rgba>>)>,
        before: &[Rgba],
    ) {
        match shade {
            Some((step, ramp)) => {
                let stamp = self.brush_points();
                self.plot_shade(p, *step, ramp, before, &stamp)
            }
            None => self.plot(p, colour, true),
        }
    }

    /// Brush strokes mirrored across a curve: the image is a second
    /// stroke following the reflected pointer, joined up and pixel
    /// perfect like the first.
    fn start_curve_stroke(&mut self) {
        self.curve_stroke = self.opts.mirror == crate::tools::Mirror::Curve
            && self.opts.axis.is_some()
            && !self.opts.dynamics.active();
        self.curve_path.clear();
    }

    /// The mirror stroke follows the pointer's reflection to `q`'s.
    pub(crate) fn mirror_stroke_to(
        &mut self,
        q: Point,
        colour: Rgba,
        shade: &Option<(i32, Vec<Vec<Rgba>>)>,
        before: &[Rgba],
    ) {
        let Some(axis) = self.opts.axis.clone().filter(|_| self.curve_stroke) else {
            return;
        };
        let m = axis.reflect_px(q);
        let pts = match self.curve_path.last() {
            Some(&s) if s == m => return,
            Some(&s) => raster::line(s, m).into_iter().skip(1).collect(),
            None => vec![m],
        };
        let perfect =
            self.opts.pixel_perfect && self.opts.brush == 1 && self.opts.custom_brush.is_none();
        for r in pts {
            self.brush_at(r, colour, shade, before);
            self.curve_path.push(r);
            let n = self.curve_path.len();
            if perfect && n >= 3 {
                let (a, b, c) = (
                    self.curve_path[n - 3],
                    self.curve_path[n - 2],
                    self.curve_path[n - 1],
                );
                let diagonal = (a.0 - c.0).abs() == 1 && (a.1 - c.1).abs() == 1;
                if diagonal && b != a && b != c {
                    self.unplot(b, before);
                    self.curve_path.remove(n - 2);
                }
            }
        }
    }

    /// One stamp of a stroke with brush dynamics, at `p` going `dir`.
    fn dynamic_at(
        &mut self,
        p: Point,
        dir: Point,
        colour: Rgba,
        shade: &Option<(i32, Vec<Vec<Rgba>>)>,
        before: &[Rgba],
    ) {
        let (at, stamp, colour) = self.dynamic_stamp(p, dir, colour);
        match shade {
            Some((step, ramp)) => self.plot_shade(at, *step, ramp, before, &stamp),
            None => self.plot_stamp(at, colour, &stamp),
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
    /// (A curve-mirrored stroke cleans up its mirror image itself.)
    pub(crate) fn unplot(&mut self, p: Point, before: &[Rgba]) {
        let (w, h) = (self.doc.width, self.doc.height);
        let (frame, layer) = (self.frame, self.layer);
        let p = self.tiled.wrap(p, w, h);
        let targets = if self.curve_stroke {
            vec![p]
        } else {
            self.opts.mirror_points(p, w, h)
        };
        for m in targets {
            if let Some(i) = self.doc.index(m.0, m.1) {
                self.doc.buffer_mut(frame, layer)[i] = before[i];
                self.damage_px(m);
            }
        }
    }

    /// The brush size right now: the set size, scaled by pen pressure
    /// when the pen reports it.
    pub fn brush_size(&self) -> u32 {
        let p = &self.settings.prefs;
        match self.pressure.filter(|_| p.pressure) {
            Some(force) => pressure_size(self.opts.brush, p.pressure_min, force),
            None => self.opts.brush,
        }
    }

    /// Note that pixel `p` (on the canvas) changed, for a partial redraw.
    pub fn damage_px(&mut self, p: Point) {
        let (x, y) = (p.0 as u32, p.1 as u32);
        self.damage = Some(match self.damage {
            Some([x0, y0, x1, y1]) => [x0.min(x), y0.min(y), x1.max(x), y1.max(y)],
            None => [x, y, x, y],
        });
    }

    /// Diff the current layer against `before` and record it.
    /// Record the change from `before` as an undo step. False if nothing
    /// changed (or it went in as a tile edit).
    pub fn push_patch(&mut self, before: &[Rgba]) -> bool {
        self.queue_event("draw");
        if self.tileset().is_some() {
            self.push_tile_change(before);
            return false;
        }
        let w = self.doc.width;
        if let Some(p) = Patch::diff(w, self.frame, self.layer, before, self.layer_buf()) {
            self.history.name_next(self.tool.label());
            self.history.push(Edit::Pixels(p), &self.doc);
            self.mark_modified();
            return true;
        }
        false
    }

    fn sample(&self, p: Point) -> Option<Rgba> {
        let p = self.tiled.wrap(p, self.doc.width, self.doc.height);
        let i = self.doc.index(p.0, p.1)?;
        Some(self.doc.composite_at(self.frame, i))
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
    pub fn layer_blocked(&self) -> Option<&'static str> {
        let l = self.layer;
        if self.doc.layers[l].group {
            Some("That's a group: pick a layer in it to draw on")
        } else if self.doc.layers[l].reference {
            Some("That's a reference layer: it's for looking at, not drawing on")
        } else if self.doc.locked(l) {
            Some("Layer is locked")
        } else if !self.doc.shown(l) {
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

        self.curve_prev = None;
        if self.drawing_axis {
            self.gesture = Some(Gesture::Axis { pts: vec![p] });
            return;
        }
        // Alt turns any drawing tool into a temporary eyedropper.
        if tool == Tool::Slice {
            self.press_slice(p);
            return;
        }
        if tool == Tool::Pose {
            self.press_pose(p, mods);
            return;
        }
        if tool == Tool::Text {
            self.press_text(p);
            self.gesture = Some(Gesture::Idle);
            return;
        }
        if tool == Tool::Eyedropper || (mods.alt && !(tool.selects() || tool == Tool::Pan)) {
            self.picking_secondary = secondary;
            if self.tile_mode() {
                self.pick_tile(p);
            } else {
                self.pick(p, secondary);
            }
            self.gesture = Some(Gesture::Idle);
            return;
        }
        if tool.selects() {
            self.press_select(p, mods);
            return;
        }
        self.commit_floating();
        if let Some(why) = self.layer_blocked() {
            self.notify(why);
            self.gesture = Some(Gesture::Idle);
            return;
        }
        let before = self.layer_buf().to_vec();
        // the eraser always clears; other tools paint with the chosen ink
        self.stroke_ink = if tool == Tool::Eraser {
            Ink::Simple
        } else {
            self.opts.ink
        };
        self.stroke_own_colours = false;
        self.stroke_other = self.paint_colour(other);
        if self.tile_mode() {
            if matches!(tool, Tool::Pencil | Tool::Eraser) {
                let tile = if tool == Tool::Eraser { 0 } else { self.tile };
                self.place_tile(p, tile);
                self.gesture = Some(Gesture::Tiles {
                    before,
                    last: p,
                    tile,
                });
            } else {
                self.notify(tr(
                    "In tile mode, the pencil places tiles and the eraser clears them",
                ));
                self.gesture = Some(Gesture::Idle);
            }
            return;
        }
        match tool {
            Tool::Pencil | Tool::Eraser => {
                let colour = if tool == Tool::Eraser {
                    TRANSPARENT
                } else {
                    colour
                };
                let shade = (tool == Tool::Pencil && self.opts.ink == Ink::Shading)
                    .then(|| (if secondary { -1 } else { 1 }, self.shading_ramps()));
                // a custom brush paints its own colours with the left button
                self.stroke_own_colours = tool == Tool::Pencil && !secondary;
                let mut travel = 0.0;
                self.start_curve_stroke();
                if !self.opts.dynamics.active() {
                    self.brush_at(p, colour, &shade, &before);
                    self.mirror_stroke_to(p, colour, &shade, &before);
                } else if self.opts.dynamics.follow {
                    // which way to face isn't known yet: stamp at the first step
                    travel = self.stamp_spacing();
                } else {
                    self.stamp_cache.clear();
                    self.dynamic_at(p, (1, 0), colour, &shade, &before);
                }
                self.stamp_cache.clear();
                self.gesture = Some(Gesture::Brush {
                    before,
                    last: p,
                    colour,
                    shade,
                    path: vec![p],
                    travel,
                });
            }
            Tool::Fill => {
                let p = self.tiled.wrap(p, self.doc.width, self.doc.height);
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
                    None => {
                        let q = self.tiled.wrap(p, w, h);
                        raster::flood_fill(&before, w, h, q, self.opts.fill_tolerance, true)
                    }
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
            Tool::Spray | Tool::Contour | Tool::Blur | Tool::Jumble => {
                self.press_freehand(p, colour, before);
            }
            Tool::Polygon | Tool::Curve => self.press_path(p, colour, before, mods),
            Tool::Line | Tool::Rect | Tool::Ellipse => {
                self.gesture = Some(Gesture::Shape {
                    before,
                    start: p,
                    colour,
                });
                self.drag(p, mods);
            }
            Tool::Eyedropper
            | Tool::Select
            | Tool::Lasso
            | Tool::Wand
            | Tool::Slice
            | Tool::Text
            | Tool::Pose
            | Tool::Pan => {
                unreachable!()
            }
        }
    }

    pub fn drag(&mut self, p: Point, mods: Modifiers) {
        let Some(g) = self.gesture.take() else {
            return;
        };
        let g = match g {
            Gesture::Axis { mut pts } => {
                if pts.last() != Some(&p) {
                    pts.push(p);
                }
                Gesture::Axis { pts }
            }
            Gesture::Tiles { before, last, tile } => {
                for q in raster::line(last, p).into_iter().skip(1) {
                    self.place_tile(q, tile);
                }
                Gesture::Tiles {
                    before,
                    last: p,
                    tile,
                }
            }
            Gesture::Brush {
                before,
                last,
                colour,
                shade,
                mut path,
                mut travel,
            } if self.opts.dynamics.active() => {
                // stamps every `spacing` pixels along the stroke, however
                // the pointer's moves happen to be split up
                let spacing = self.stamp_spacing().max(1.0);
                let mut prev = last;
                for q in raster::line(last, p).into_iter().skip(1) {
                    let (dx, dy) = (q.0 - prev.0, q.1 - prev.1);
                    travel += ((dx * dx + dy * dy) as f32).sqrt();
                    prev = q;
                    path.push(q);
                    if travel + 1e-3 >= spacing {
                        travel -= spacing;
                        // which way: from a few steps back, to smooth out stairs
                        let back = path[path.len().saturating_sub(6)];
                        let dir = (q.0 - back.0, q.1 - back.1);
                        self.dynamic_at(q, dir, colour, &shade, &before);
                    }
                }
                Gesture::Brush {
                    before,
                    last: p,
                    colour,
                    shade,
                    path,
                    travel,
                }
            }
            Gesture::Brush {
                before,
                last,
                colour,
                shade,
                mut path,
                travel,
            } => {
                let perfect = self.opts.pixel_perfect
                    && self.opts.brush == 1
                    && self.opts.custom_brush.is_none();
                // a thin nib stepping diagonally would skip a diagonal of
                // pixels: stamp the corner between too
                let nib = self.opts.brush_shape == crate::tools::BrushShape::Line
                    && self.opts.custom_brush.is_none()
                    && self.brush_size() > 1;
                let mut prev = last;
                for q in raster::line(last, p).into_iter().skip(1) {
                    if nib && q.0 != prev.0 && q.1 != prev.1 {
                        self.brush_at((q.0, prev.1), colour, &shade, &before);
                    }
                    prev = q;
                    self.brush_at(q, colour, &shade, &before);
                    self.mirror_stroke_to(q, colour, &shade, &before);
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
                    travel,
                }
            }
            Gesture::Gradient {
                before,
                start,
                area,
                stops,
            } => {
                let end = if mods.shift {
                    self.constrain(start, p)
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
                        let (start, p) = (self.snapped_point(start), self.snapped_point(p));
                        let end = if mods.shift {
                            self.constrain(start, p)
                        } else {
                            p
                        };
                        (raster::line(start, end), true)
                    }
                    t => {
                        let (start, p) = self.snapped_box(start, p);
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
            Gesture::Marquee {
                start, base, op, ..
            } => {
                let (w, h) = (self.doc.width, self.doc.height);
                let (a, b) = self.snapped_box(start, p);
                let new = Sel::from_corners(a, b, w, h);
                self.selection = Sel::combine(base.as_ref(), new, op, w, h);
                Gesture::Marquee {
                    start,
                    end: p,
                    base,
                    op,
                }
            }
            Gesture::Lasso {
                mut points,
                base,
                op,
            } => {
                if points.last() != Some(&p) {
                    points.push(p);
                }
                Gesture::Lasso { points, base, op }
            }
            Gesture::Move { last } => {
                self.move_floating(p.0 - last.0, p.1 - last.1);
                Gesture::Move { last: p }
            }
            g @ Gesture::Slice { .. } => self.drag_slice(g, p),
            Gesture::Pose(d) => self.drag_pose(d, p),
            Gesture::Spray { before, colour } => {
                self.spray_at(p, colour);
                Gesture::Spray { before, colour }
            }
            Gesture::Smudge {
                before,
                last,
                jumble,
            } => {
                if p != last {
                    self.smudge(Some(last), p, jumble);
                }
                Gesture::Smudge {
                    before,
                    last: p,
                    jumble,
                }
            }
            Gesture::Contour {
                before,
                mut points,
                colour,
            } => {
                let last = *points.last().expect("starts with one");
                if p != last {
                    for q in raster::line(last, p).into_iter().skip(1) {
                        self.plot(q, colour, false);
                    }
                    points.push(p);
                }
                Gesture::Contour {
                    before,
                    points,
                    colour,
                }
            }
            Gesture::Path(mut d) => {
                self.place_path_point(&mut d, p, mods);
                Gesture::Path(d)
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
        self.curve_stroke = false;
        match self.gesture.take() {
            Some(Gesture::Brush { before, .. })
            | Some(Gesture::Shape { before, .. })
            | Some(Gesture::Tiles { before, .. })
            | Some(Gesture::Spray { before, .. })
            | Some(Gesture::Smudge { before, .. })
            | Some(Gesture::Gradient { before, .. }) => {
                self.push_patch(&before);
            }
            Some(Gesture::Contour {
                before,
                points,
                colour,
            }) => {
                self.fill_contour(&before, &points, colour);
                self.push_patch(&before);
            }
            Some(Gesture::Path(d)) => self.release_path(*d),
            Some(Gesture::Axis { pts }) => self.finish_axis(&pts),
            Some(Gesture::Marquee {
                start,
                end,
                op: Op::Replace,
                ..
            }) if start == end => {
                self.selection = None;
            }
            Some(g @ Gesture::Slice { .. }) => self.release_slice(g),
            Some(Gesture::Pose(d)) => self.release_pose(d),
            Some(Gesture::Lasso { points, base, op }) => {
                let (w, h) = (self.doc.width, self.doc.height);
                self.selection = if points.len() == 1 && op == Op::Replace {
                    None // a click deselects
                } else {
                    Sel::combine(base.as_ref(), selection::lasso(&points, w, h), op, w, h)
                };
            }
            _ => {}
        }
    }

    /// Abandon an in-progress gesture, restoring the layer.
    pub fn cancel_gesture(&mut self) {
        self.curve_stroke = false;
        self.wait_for_release |= self.gesture.is_some();
        match self.gesture.take() {
            Some(Gesture::Brush { before, .. })
            | Some(Gesture::Shape { before, .. })
            | Some(Gesture::Tiles { before, .. })
            | Some(Gesture::Spray { before, .. })
            | Some(Gesture::Smudge { before, .. })
            | Some(Gesture::Contour { before, .. })
            | Some(Gesture::Gradient { before, .. }) => {
                let (frame, layer) = (self.frame, self.layer);
                self.doc.buffer_mut(frame, layer).copy_from_slice(&before);
                self.dirty = true;
            }
            Some(Gesture::Marquee { base, .. }) | Some(Gesture::Lasso { base, .. }) => {
                self.selection = base;
            }
            Some(Gesture::Slice { before, .. }) => self.doc.slices = before,
            Some(Gesture::Pose(d)) => self.cancel_pose(d),
            Some(Gesture::Path(d)) => {
                let (frame, layer) = (self.frame, self.layer);
                self.doc.buffer_mut(frame, layer).copy_from_slice(&d.before);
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
        let ink = self.stroke_ink;
        let (pattern, other) = (self.opts.pattern, self.stroke_other);
        let buf = self.doc.buffer_mut(frame, layer);
        for i in idx {
            let q = ((i as u32 % w) as i32, (i as u32 / w) as i32);
            if mask.as_ref().is_none_or(|s| s.contains(q)) {
                let paint = if ink == Ink::Dither && !pattern.on(q.0, q.1) {
                    if other[3] == 0 {
                        continue;
                    }
                    other
                } else {
                    colour
                };
                buf[i] = ink.apply(buf[i], paint);
            }
        }
        self.dirty = true;
    }

    // --- selection -------------------------------------------------------

    /// Press with a selection tool: drag inside the selection to move it,
    /// otherwise start a new selection (Shift adds, Alt subtracts).
    fn press_select(&mut self, p: Point, mods: Modifiers) {
        let op = Op::from_modifiers(mods.shift, mods.alt);
        let tool = self.tool;
        if op == Op::Replace && tool != Tool::Wand {
            if let Some(f) = &self.floating {
                if f.sel().contains(p) {
                    self.gesture = Some(Gesture::Move { last: p });
                    return;
                }
            } else if self.selection.as_ref().is_some_and(|s| s.contains(p)) && self.lift() {
                self.gesture = Some(Gesture::Move { last: p });
                return;
            }
        }
        self.commit_floating();
        let base = self.selection.clone();
        if op == Op::Replace {
            self.selection = None;
        }
        let (w, h) = (self.doc.width, self.doc.height);
        self.gesture = Some(match tool {
            Tool::Wand => {
                let (tol, contiguous) = (self.opts.fill_tolerance, self.opts.fill_contiguous);
                let new = selection::wand(self.layer_buf(), w, h, p, tol, contiguous);
                self.selection = Sel::combine(base.as_ref(), new, op, w, h);
                Gesture::Idle
            }
            Tool::Lasso => Gesture::Lasso {
                points: vec![p],
                base,
                op,
            },
            _ => Gesture::Marquee {
                start: p,
                end: p,
                base,
                op,
            },
        });
        if tool == Tool::Select {
            self.drag(p, mods);
        }
    }

    /// Lift the current selection into a floating block. Returns false if
    /// there is nothing to lift or the layer is locked.
    pub fn lift(&mut self) -> bool {
        if self.floating.is_some() {
            return true;
        }
        let Some(sel) = self.selection.clone() else {
            return false;
        };
        if let Some(why) = self.layer_blocked() {
            self.notify(why);
            return false;
        }
        self.floating = Some(Floating::lift(&mut self.doc, self.frame, self.layer, &sel));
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
        self.selection = f.sel().clipped(w, h);
        let (frame, layer) = (self.frame, self.layer);
        (self.frame, self.layer) = (f.frame, f.layer);
        let pushed = self.push_patch(&f.before);
        (self.frame, self.layer) = (frame, layer);
        if pushed {
            // undo puts the outline back where the pixels came from
            let before = f.origin.clone().or_else(|| self.selection.clone());
            self.history.set_selection(before, self.selection.clone());
        }
    }

    /// Put a floating block back where it came from, as if it had never
    /// moved (a paste goes away). False if nothing was floating.
    pub fn cancel_floating(&mut self) -> bool {
        let Some(f) = self.floating.take() else {
            return false;
        };
        *self.doc.buffer_mut(f.frame, f.layer) = f.before;
        self.selection = f.origin;
        self.dirty = true;
        true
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
        let Some(sel) = self.selection.clone() else {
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
                if let Some(i) = self.doc.index(x, y).filter(|_| sel.contains((x, y))) {
                    self.doc.buffer_mut(frame, layer)[i] = TRANSPARENT;
                }
            }
        }
        self.dirty = true;
        self.push_patch(&before);
    }

    pub fn copy(&mut self) -> bool {
        let Some(sel) = self
            .floating
            .as_ref()
            .map(|f| f.sel())
            .or(self.selection.clone())
        else {
            return false;
        };
        if self.floating.is_none() && self.doc.layers[self.layer].group {
            self.notify(tr("That's a group: pick a layer in it to copy from"));
            return false;
        }
        let pixels = match &self.floating {
            Some(f) => f.pixels.clone(),
            None => selection::copy(&self.doc, self.frame, self.layer, &sel),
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

    /// Transform the selection (lifting it), or the whole layer when
    /// nothing is selected. The result floats, centred where it was, ready
    /// to move; Enter (or any other tool) puts it down.
    pub fn transform(&mut self, f: impl FnOnce(&[Rgba], i32, i32) -> crate::transform::Block) {
        let selected_all = self.selection.is_none() && self.floating.is_none();
        if selected_all {
            self.select_all();
        }
        if !self.lift() {
            if selected_all {
                self.selection = None;
            }
            return;
        }
        if let Some(fl) = &mut self.floating {
            let (px, w, h) = f(&fl.pixels, fl.w, fl.h);
            fl.replace(px, w, h);
            fl.apply(&mut self.doc);
            self.selection = Some(fl.sel());
            self.tool = Tool::Select;
            self.dirty = true;
        }
    }

    /// Outline the art on the current cel (inside the selection, if any).
    pub fn outline(
        &mut self,
        colour: Rgba,
        place: crate::transform::OutlinePlace,
        shape: crate::transform::OutlineShape,
    ) {
        self.commit_floating();
        if let Some(why) = self.layer_blocked() {
            self.notify(why);
            return;
        }
        let colour = self.paint_colour(colour);
        let (w, h) = (self.doc.width, self.doc.height);
        let before = self.layer_buf().to_vec();
        let out = crate::transform::outline(&before, w as i32, h as i32, colour, place, shape);
        let mask = self.selection.clone();
        let (frame, layer) = (self.frame, self.layer);
        let buf = self.doc.buffer_mut(frame, layer);
        for (i, p) in out.into_iter().enumerate() {
            let q = ((i as u32 % w) as i32, (i as u32 / w) as i32);
            if mask.as_ref().is_none_or(|s| s.contains(q)) {
                buf[i] = p;
            }
        }
        self.dirty = true;
        self.push_patch(&before);
    }

    /// Flip the floating block, the selection, or the whole layer.
    pub fn flip(&mut self, horizontal: bool) {
        if self.selection.is_some() && self.lift() {
            if let Some(f) = &mut self.floating {
                f.flip(horizontal);
                f.apply(&mut self.doc);
                self.selection = Some(f.sel());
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

/// Brush size for a pen pressing with `force` (0–1): from `min_percent`
/// of `size` at the lightest touch up to `size` at full pressure.
pub fn pressure_size(size: u32, min_percent: u32, force: f32) -> u32 {
    let lightest = size as f32 * min_percent.min(100) as f32 / 100.0;
    let s = lightest + (size as f32 - lightest) * force.clamp(0.0, 1.0);
    (s.round() as u32).clamp(1, size.max(1))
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
        // isometric: 2:1 and 1:2 as well, on the exact slope
        assert_eq!(constrain_iso((0, 0), (9, 4)), (8, 4));
        assert_eq!(constrain_iso((0, 0), (-4, 9)), (-4, 8));
        assert_eq!(constrain_iso((0, 0), (9, 1)), (9, 0));
        assert_eq!(constrain_iso((0, 0), (5, -5)), (5, -5));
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
        a.selection = Some(Sel::rect(0, 0, 3, 1));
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

    fn with(mods: Modifiers) -> impl Fn(&mut App, &[Point]) {
        move |a: &mut App, pts: &[Point]| {
            a.press(pts[0], false, mods);
            for p in &pts[1..] {
                a.drag(*p, mods);
            }
            a.release();
        }
    }

    #[test]
    fn lasso_wand_add_and_subtract() {
        let mut a = app(6, 6);
        a.tool = Tool::Lasso;
        stroke(&mut a, &[(0, 0), (3, 0), (3, 3), (0, 3)]);
        let sel = a.selection.clone().unwrap();
        assert_eq!((sel.x, sel.y, sel.w, sel.h), (0, 0, 4, 4));
        // Alt+lasso takes a corner away
        with(Modifiers::ALT)(&mut a, &[(2, 2), (5, 2), (5, 5), (2, 5)]);
        let sel = a.selection.clone().unwrap();
        assert!(sel.contains((0, 0)) && !sel.contains((3, 3)));
        // the wand picks a colour region; Shift adds it
        a.doc.buffer_mut(0, 0)[5 * 6 + 5] = RED;
        a.tool = Tool::Wand;
        with(Modifiers::SHIFT)(&mut a, &[(5, 5)]);
        let sel = a.selection.clone().unwrap();
        assert!(sel.contains((5, 5)) && sel.contains((0, 0)));
        // a plain lasso click deselects
        a.tool = Tool::Lasso;
        stroke(&mut a, &[(5, 0)]);
        assert!(a.selection.is_none());
    }

    #[test]
    fn moving_a_lasso_selection_moves_only_its_pixels() {
        let mut a = app(4, 1);
        a.doc
            .buffer_mut(0, 0)
            .copy_from_slice(&[RED, RED, RED, TRANSPARENT]);
        a.tool = Tool::Wand;
        stroke(&mut a, &[(0, 0)]);
        // keep only the middle pixel: subtract the ends with the lasso
        a.tool = Tool::Lasso;
        with(Modifiers::ALT)(&mut a, &[(0, 0)]);
        with(Modifiers::ALT)(&mut a, &[(2, 0)]);
        assert!(a.selection.as_ref().unwrap().contains((1, 0)));
        assert!(!a.selection.as_ref().unwrap().contains((0, 0)));
        stroke(&mut a, &[(1, 0), (3, 0)]); // drag inside: move it 2 right
        a.commit_floating();
        assert_eq!(a.doc.buffer(0, 0), &[RED, TRANSPARENT, RED, RED]);
        a.history.undo(&mut a.doc);
        assert_eq!(a.doc.buffer(0, 0), &[RED, RED, RED, TRANSPARENT]);
    }

    #[test]
    fn transforms_float_and_undo() {
        let mut a = app(3, 3);
        a.doc.buffer_mut(0, 0)[1] = RED; // top middle
        a.transform(|px, w, h| crate::transform::rotate90(px, w, h, true));
        assert!(a.floating.is_some(), "the result floats");
        assert_eq!(a.doc.buffer(0, 0)[5], RED, "now right middle");
        a.commit_floating();
        assert_eq!(a.doc.buffer(0, 0).iter().filter(|p| p[3] > 0).count(), 1);
        a.history.undo(&mut a.doc);
        assert_eq!(a.doc.buffer(0, 0)[1], RED);
        // with a selection, only it turns
        a.doc.buffer_mut(0, 0)[8] = RED;
        a.doc.buffer_mut(0, 0)[1] = TRANSPARENT;
        a.doc.buffer_mut(0, 0)[2] = RED; // the right end of the top row
        a.selection = Some(Sel::rect(0, 0, 3, 1));
        a.transform(|px, w, h| crate::transform::rotate90(px, w, h, true));
        a.commit_floating();
        assert_eq!(
            a.doc.buffer(0, 0)[8],
            RED,
            "outside the selection: untouched"
        );
        // the row stood up about its centre (1, 0): its right end is now
        // the bottom, (1, 1); its top end fell off the canvas
        assert_eq!(a.doc.buffer(0, 0)[4], RED);
        assert_eq!(a.doc.buffer(0, 0)[2][3], 0);
    }

    #[test]
    fn outline_respects_the_selection() {
        use crate::transform::{OutlinePlace, OutlineShape};
        let mut a = app(3, 3);
        a.doc.buffer_mut(0, 0)[4] = RED;
        let blue = [0, 0, 255, 255];
        a.selection = Some(Sel::rect(0, 0, 3, 1));
        a.outline(blue, OutlinePlace::Outside, OutlineShape::Round);
        assert_eq!(a.doc.buffer(0, 0)[1], blue);
        assert_eq!(a.doc.buffer(0, 0)[7][3], 0, "below: outside the selection");
        a.selection = None;
        a.history.undo(&mut a.doc);
        a.outline(blue, OutlinePlace::Outside, OutlineShape::Square);
        assert_eq!(a.doc.buffer(0, 0).iter().filter(|p| **p == blue).count(), 8);
    }

    #[test]
    fn tiled_painting_wraps() {
        let mut a = app(4, 4);
        a.tiled = crate::canvas::Tiled::Both;
        // a line from inside to past the right edge continues on the left
        stroke(&mut a, &[(2, 1), (5, 1)]);
        let row: Vec<bool> = a.doc.buffer(0, 0)[4..8].iter().map(|p| p[3] > 0).collect();
        assert_eq!(row, [true, true, true, true]);
        // a brush on the corner wraps to all four corners
        a.history.undo(&mut a.doc);
        a.opts.brush = 3; // reaches one pixel up and left, off the canvas
        stroke(&mut a, &[(0, 0), (0, 0)]);
        for i in [0, 3, 12, 15] {
            assert_eq!(a.doc.buffer(0, 0)[i], RED, "pixel {i}");
        }
        assert_eq!(crate::canvas::Tiled::X.wrap((-1, -1), 4, 4), (3, -1));
    }

    #[test]
    fn pressure_scales_the_brush() {
        assert_eq!(pressure_size(8, 25, 1.0), 8);
        assert_eq!(pressure_size(8, 25, 0.0), 2);
        assert_eq!(pressure_size(8, 25, 0.5), 5);
        assert_eq!(pressure_size(1, 25, 0.0), 1, "never below one pixel");
        assert_eq!(pressure_size(8, 100, 0.1), 8, "100%: pressure does nothing");
        let mut a = app(9, 9);
        a.opts.brush = 8;
        assert_eq!(a.brush_size(), 8, "a mouse: full size");
        a.pressure = Some(0.0);
        assert_eq!(a.brush_size(), 2);
        a.settings.prefs.pressure = false;
        assert_eq!(a.brush_size(), 8);
    }
}
