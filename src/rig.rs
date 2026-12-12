//! Rigging: turn and move the parts of a character between frames
//! instead of redrawing them.
//!
//! A layer or group with a **pivot** is a bone. Bones nest the way the
//! layers do: a group's bone carries everything inside it, so an arm group
//! with a forearm group inside swings the forearm along. Each cel keeps its
//! pose (angle and offset) and the art it was drawn from (its rest art),
//! and its pixels are always that art drawn posed, so exports, onion skin,
//! the live link and everything else see ordinary pixels.

use std::collections::HashMap;
use std::sync::Arc;

use eframe::egui::{self, Color32, Modifiers, Pos2, Rect, Stroke};

use crate::app::App;
use crate::document::{Document, Pose, Rgba, TRANSPARENT};
use crate::edit::Gesture;
use crate::i18n::{tr, trf};
use crate::raster::Point;
use crate::transform::Resample;

/// A 2D affine map: (x, y) → (a x + b y + tx, c x + d y + ty).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub tx: f32,
    pub ty: f32,
}

impl Affine {
    pub const IDENTITY: Affine = Affine {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        tx: 0.0,
        ty: 0.0,
    };

    pub fn apply(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (
            self.a * x + self.b * y + self.tx,
            self.c * x + self.d * y + self.ty,
        )
    }

    /// `self` after `inner`: apply `inner` first.
    pub fn then(&self, inner: &Affine) -> Affine {
        Affine {
            a: self.a * inner.a + self.b * inner.c,
            b: self.a * inner.b + self.b * inner.d,
            c: self.c * inner.a + self.d * inner.c,
            d: self.c * inner.b + self.d * inner.d,
            tx: self.a * inner.tx + self.b * inner.ty + self.tx,
            ty: self.c * inner.tx + self.d * inner.ty + self.ty,
        }
    }

    pub fn inverse(&self) -> Affine {
        let det = self.a * self.d - self.b * self.c;
        let det = if det.abs() < 1e-9 { 1e-9 } else { det };
        let (a, b, c, d) = (self.d / det, -self.b / det, -self.c / det, self.a / det);
        Affine {
            a,
            b,
            c,
            d,
            tx: -(a * self.tx + b * self.ty),
            ty: -(c * self.tx + d * self.ty),
        }
    }

    /// Turn clockwise by `degrees` around `centre`, then move by `(dx, dy)`.
    pub fn turn_about(centre: (f32, f32), degrees: f32, dx: f32, dy: f32) -> Affine {
        let (s, c) = degrees.to_radians().sin_cos();
        let (px, py) = centre;
        Affine {
            a: c,
            b: -s,
            c: s,
            d: c,
            tx: px - c * px + s * py + dx,
            ty: py - s * px - c * py + dy,
        }
    }

    /// A whole-pixel move and nothing else (no resampling needed).
    fn shift(&self) -> Option<(i32, i32)> {
        let whole = |v: f32| (v - v.round()).abs() < 1e-4;
        ((self.a - 1.0).abs() < 1e-5
            && self.b.abs() < 1e-5
            && self.c.abs() < 1e-5
            && (self.d - 1.0).abs() < 1e-5
            && whole(self.tx)
            && whole(self.ty))
        .then(|| (self.tx.round() as i32, self.ty.round() as i32))
    }
}

/// A part's rest art, cut to the box around its solid pixels (so a
/// small part on a big canvas costs only its own size), with the 8×
/// Scale2x copy RotSprite samples from, made when first needed.
pub struct Part {
    pub x0: i32,
    pub y0: i32,
    pub w: i32,
    pub h: i32,
    pub px: Vec<Rgba>,
    up: std::sync::OnceLock<Vec<Rgba>>,
}

impl Part {
    /// The solid pixels of `rest` (on a `cw`×`ch` canvas), with a clear
    /// pixel of margin so Scale2x sees the edges. None if it's all clear.
    pub fn cut(rest: &[Rgba], cw: u32, ch: u32) -> Option<Part> {
        let (cw, ch) = (cw as i32, ch as i32);
        let (mut x0, mut y0, mut x1, mut y1) = (cw, ch, -1, -1);
        for (i, c) in rest.iter().enumerate() {
            if c[3] > 0 {
                let (x, y) = (i as i32 % cw, i as i32 / cw);
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
        if x1 < 0 {
            return None;
        }
        let (x0, y0) = (x0 - 1, y0 - 1);
        let (w, h) = (x1 - x0 + 2, y1 - y0 + 2);
        let mut px = vec![TRANSPARENT; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let (sx, sy) = (x0 + x, y0 + y);
                if sx >= 0 && sy >= 0 && sx < cw && sy < ch {
                    px[(y * w + x) as usize] = rest[(sy * cw + sx) as usize];
                }
            }
        }
        Some(Part {
            x0,
            y0,
            w,
            h,
            px,
            up: Default::default(),
        })
    }

    fn up(&self) -> &[Rgba] {
        self.up.get_or_init(|| {
            let mut b = (self.px.clone(), self.w, self.h);
            for _ in 0..3 {
                b = crate::transform::scale2x(&b.0, b.1, b.2);
            }
            b.0
        })
    }
}

/// `part` drawn through `m` on a clear `cw`×`ch` canvas; RotSprite
/// samples its 8× copy. Only the box the part lands in is visited.
pub fn render(part: &Part, cw: u32, ch: u32, m: &Affine, rotsprite: bool) -> Vec<Rgba> {
    let (wi, hi) = (cw as i32, ch as i32);
    let mut out = vec![TRANSPARENT; (cw * ch) as usize];
    if let Some((ox, oy)) = m.shift() {
        for y in 0..part.h {
            for x in 0..part.w {
                let (tx, ty) = (part.x0 + x + ox, part.y0 + y + oy);
                let c = part.px[(y * part.w + x) as usize];
                if c[3] > 0 && tx >= 0 && ty >= 0 && tx < wi && ty < hi {
                    out[(ty * wi + tx) as usize] = c;
                }
            }
        }
        return out;
    }
    // where the part's box lands
    let corners = [(0, 0), (part.w, 0), (0, part.h), (part.w, part.h)]
        .map(|(x, y)| m.apply(((part.x0 + x) as f32, (part.y0 + y) as f32)));
    let lo_x = corners
        .iter()
        .map(|c| c.0)
        .fold(f32::MAX, f32::min)
        .floor()
        .max(0.0) as i32;
    let lo_y = corners
        .iter()
        .map(|c| c.1)
        .fold(f32::MAX, f32::min)
        .floor()
        .max(0.0) as i32;
    let hi_x = (corners.iter().map(|c| c.0).fold(f32::MIN, f32::max).ceil() as i32).min(wi);
    let hi_y = (corners.iter().map(|c| c.1).fold(f32::MIN, f32::max).ceil() as i32).min(hi);
    let inv = m.inverse();
    let (k, src) = if rotsprite {
        (8, part.up())
    } else {
        (1, &part.px[..])
    };
    let (sw, sh) = (part.w * k, part.h * k);
    for y in lo_y..hi_y {
        for x in lo_x..hi_x {
            let (sx, sy) = inv.apply((x as f32 + 0.5, y as f32 + 0.5));
            let bx = ((sx - part.x0 as f32) * k as f32).floor() as i32;
            let by = ((sy - part.y0 as f32) * k as f32).floor() as i32;
            if bx >= 0 && by >= 0 && bx < sw && by < sh {
                out[(y * wi + x) as usize] = src[(by * sw + bx) as usize];
            }
        }
    }
    out
}

/// A pixel's centre.
fn centre(p: (i32, i32)) -> (f32, f32) {
    (p.0 as f32 + 0.5, p.1 as f32 + 0.5)
}

impl Document {
    /// The bone `l` moves with: itself if it has a pivot, or the nearest
    /// group around it that does.
    pub fn bone_of(&self, l: usize) -> Option<usize> {
        std::iter::successors(Some(l), |&i| self.parent(i))
            .find(|&i| self.layers[i].pivot.is_some())
    }

    /// The bones that move `l`, outermost first (including `l` itself if
    /// it's a bone).
    fn chain(&self, l: usize) -> Vec<usize> {
        let mut c: Vec<usize> = std::iter::successors(Some(l), |&i| self.parent(i))
            .filter(|&i| self.layers[i].pivot.is_some())
            .collect();
        c.reverse();
        c
    }

    /// The bone's pose in `frame` (unposed: all zero).
    pub fn pose(&self, frame: usize, l: usize) -> Pose {
        self.cel(frame, l).pose.unwrap_or_default()
    }

    fn local(&self, frame: usize, bone: usize) -> Affine {
        let p = self.pose(frame, bone);
        let pivot = self.layers[bone].pivot.unwrap_or_default();
        Affine::turn_about(
            centre(pivot),
            p.angle as f32 / 10.0,
            p.dx as f32,
            p.dy as f32,
        )
    }

    /// Where `l`'s rest art ends up in `frame`: its bones' poses, outermost
    /// first.
    pub fn world(&self, frame: usize, l: usize) -> Affine {
        self.chain(l)
            .into_iter()
            .fold(Affine::IDENTITY, |m, b| m.then(&self.local(frame, b)))
    }

    /// The transform of the bones around `l`, not counting `l` itself.
    pub fn parent_world(&self, frame: usize, l: usize) -> Affine {
        self.parent(l)
            .map_or(Affine::IDENTITY, |p| self.world(frame, p))
    }

    /// The art `l` is posed from in `frame`: its own rest, else the rest any
    /// other frame of the layer uses (so a blank in-between frame gets the
    /// part too), else what's there now.
    pub fn rest_of(&self, frame: usize, l: usize) -> usize {
        self.cel(frame, l)
            .pose
            .or_else(|| self.frames.iter().find_map(|f| f.cels[l].pose))
            .map_or(self.cel(frame, l).image, |p| p.rest)
    }

    /// Is `l` in a rig at all (a bone, or inside one)?
    pub fn rigged(&self, l: usize) -> bool {
        self.bone_of(l).is_some()
    }

    /// Redraw the layers `bone` moves (or, with `None`, every rigged layer)
    /// in `frame` from their rest art.
    pub fn repose(
        &mut self,
        frame: usize,
        bone: Option<usize>,
        how: Resample,
        cache: &mut UpCache,
    ) {
        let layers: Vec<usize> = match bone {
            Some(b) => (b..self.block_end(b)).collect(),
            None => (0..self.layers.len()).collect(),
        };
        let (w, h) = (self.width, self.height);
        for l in layers {
            if self.layers[l].group || !self.rigged(l) {
                continue;
            }
            let m = self.world(frame, l);
            let cel = self.cel(frame, l);
            if cel.pose.is_none() && m.shift() == Some((0, 0)) {
                continue; // never posed, and still at rest
            }
            let rest = self.rest_of(frame, l);
            let part = cache
                .entry(rest)
                .or_insert_with(|| Part::cut(&self.images[rest], w, h).map(Arc::new))
                .clone();
            let px = match part {
                Some(p) => render(&p, w, h, &m, how == Resample::RotSprite),
                None => vec![TRANSPARENT; (w * h) as usize],
            };
            let pose = Pose {
                rest,
                ..cel.pose.unwrap_or_default()
            };
            if cel.image != rest && self.link_count(frame, l) == 1 {
                self.buffer_mut(frame, l).copy_from_slice(&px);
            } else {
                let mut c = self.new_image(px);
                c.opacity = cel.opacity;
                self.frames[frame].cels[l] = c;
            }
            self.frames[frame].cels[l].pose = Some(pose);
        }
    }

    /// Set `bone`'s pose in `frame` (keeping its rest art) and redraw what
    /// it moves.
    pub fn set_pose(
        &mut self,
        frame: usize,
        bone: usize,
        (angle, dx, dy): (i16, i16, i16),
        how: Resample,
        cache: &mut UpCache,
    ) {
        let rest = self.rest_of(frame, bone);
        self.frames[frame].cels[bone].pose = Some(Pose {
            angle,
            dx,
            dy,
            rest,
        });
        self.repose(frame, Some(bone), how, cache);
    }
}

/// Rest art cut to size (and its 8× copies), by image index, made once
/// per gesture.
pub type UpCache = HashMap<usize, Option<Arc<Part>>>;

/// What a Pose tool drag does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PoseMode {
    Turn,
    Move,
}

pub struct PoseDrag {
    pub before: Document,
    pub bone: usize,
    pub start: Point,
    pub mode: PoseMode,
    pub base: Pose,
    /// The joint on screen, in pixels.
    pub pivot: (f32, f32),
    pub cache: UpCache,
}

/// Angles in tenths of a degree, kept within half a turn either way.
fn wrap(tenths: f32) -> i16 {
    ((tenths + 1800.0).rem_euclid(3600.0) - 1800.0).round() as i16
}

impl App {
    /// The top visible, unlocked art layer with a pixel at `p` this frame.
    fn part_at(&self, p: Point) -> Option<usize> {
        let i = self.doc.index(p.0, p.1)?;
        (0..self.doc.layers.len()).rev().find(|&l| {
            let info = &self.doc.layers[l];
            !info.group
                && !info.reference
                && self.doc.shown(l)
                && self.doc.buffer(self.frame, l)[i][3] > 0
        })
    }

    pub fn press_pose(&mut self, p: Point, mods: Modifiers) {
        self.gesture = Some(Gesture::Idle);
        if !mods.ctrl && !mods.command {
            if let Some(l) = self.part_at(p) {
                self.set_layer(l);
            }
        }
        let l = self.layer;
        let bone = self.doc.bone_of(l);
        if mods.ctrl || mods.command || bone.is_none() {
            // place the joint, in the bone's own (rest) coordinates
            let target = if mods.ctrl || mods.command {
                bone.unwrap_or(l)
            } else {
                l
            };
            let inv = self.doc.parent_world(self.frame, target).inverse();
            let (x, y) = inv.apply(centre(p));
            let at = (x.floor() as i32, y.floor() as i32);
            let name = self.doc.layers[target].name.clone();
            self.structural_named(Some(tr("Set pivot")), |d| d.layers[target].pivot = Some(at));
            self.notify(trf(
                "{name} turns around ({x}, {y}): drag it to pose",
                &[("name", &name), ("x", &at.0), ("y", &at.1)],
            ));
            self.gesture = Some(Gesture::Idle);
            return;
        }
        let bone = bone.expect("checked");
        if self.doc.layers[bone].locked {
            return self.notify(tr("That part's layer is locked"));
        }
        let pivot = self
            .doc
            .world(self.frame, bone)
            .apply(centre(self.doc.layers[bone].pivot.unwrap_or_default()));
        self.gesture = Some(Gesture::Pose(Box::new(PoseDrag {
            before: self.doc.clone(),
            bone,
            start: p,
            mode: if mods.shift {
                PoseMode::Move
            } else {
                PoseMode::Turn
            },
            base: self.doc.pose(self.frame, bone),
            pivot,
            cache: UpCache::new(),
        })));
    }

    pub fn drag_pose(&mut self, mut g: Box<PoseDrag>, p: Point) -> Gesture {
        let (s, q) = (centre(g.start), centre(p));
        let (mut angle, mut dx, mut dy) = (g.base.angle, g.base.dx, g.base.dy);
        match g.mode {
            PoseMode::Turn => {
                let a0 = (s.1 - g.pivot.1).atan2(s.0 - g.pivot.0);
                let a1 = (q.1 - g.pivot.1).atan2(q.0 - g.pivot.0);
                angle = wrap(g.base.angle as f32 + (a1 - a0).to_degrees().round() * 10.0);
            }
            PoseMode::Move => {
                // the move happens in the parent's space: undo its turn
                let m = self.doc.parent_world(self.frame, g.bone);
                let lin = Affine {
                    tx: 0.0,
                    ty: 0.0,
                    ..m
                }
                .inverse();
                let (mx, my) = lin.apply((q.0 - s.0, q.1 - s.1));
                dx = g.base.dx.saturating_add(mx.round() as i16);
                dy = g.base.dy.saturating_add(my.round() as i16);
            }
        }
        let how = self.opts.pose_resample;
        self.doc
            .set_pose(self.frame, g.bone, (angle, dx, dy), how, &mut g.cache);
        self.dirty = true;
        Gesture::Pose(g)
    }

    pub fn release_pose(&mut self, g: Box<PoseDrag>) {
        if self.doc.frames[self.frame].cels == g.before.frames[self.frame].cels {
            self.doc = g.before;
            return;
        }
        let mut after = std::mem::replace(&mut self.doc, g.before);
        after.compact();
        self.structural_named(Some(tr("Pose")), |d| *d = after);
    }

    pub fn cancel_pose(&mut self, g: Box<PoseDrag>) {
        self.doc = g.before;
        self.dirty = true;
    }

    /// Back to rest for the current bone in this frame.
    pub fn reset_pose(&mut self) {
        let Some(bone) = self.doc.bone_of(self.layer) else {
            return;
        };
        let (f, how) = (self.frame, self.opts.pose_resample);
        self.structural_named(Some(tr("Reset pose")), |d| {
            d.set_pose(f, bone, (0, 0, 0), how, &mut UpCache::new());
            d.compact();
        });
    }

    pub fn clear_pivot(&mut self) {
        let Some(bone) = self.doc.bone_of(self.layer) else {
            return;
        };
        let how = self.opts.pose_resample;
        self.structural_named(Some(tr("Remove pivot")), |d| {
            // back to rest everywhere, then forget the joint
            for f in 0..d.frames.len() {
                d.set_pose(f, bone, (0, 0, 0), how, &mut UpCache::new());
            }
            d.layers[bone].pivot = None;
            for f in 0..d.frames.len() {
                for l in bone..d.block_end(bone) {
                    if !d.rigged(l) {
                        d.frames[f].cels[l].pose = None;
                    }
                }
            }
            d.compact();
        });
    }

    /// Fill in the frames between the first and last selected frame,
    /// blending every bone's pose between the two.
    pub fn tween_poses(&mut self, easing: crate::tween::Easing) {
        let (a, b) = self.selected_frames();
        if b < a + 2 {
            return self.notify(tr(
                "Select a run of frames (Shift-click): the first and last are the poses, the ones between are filled in",
            ));
        }
        let how = self.opts.pose_resample;
        let bones: Vec<usize> = (0..self.doc.layers.len())
            .filter(|&l| self.doc.layers[l].pivot.is_some())
            .collect();
        self.structural_named(Some(tr("Tween poses")), |d| {
            let mut cache = UpCache::new();
            for f in a + 1..b {
                let t = easing.apply((f - a) as f32 / (b - a) as f32);
                for &bone in &bones {
                    let (p, q) = (d.pose(a, bone), d.pose(b, bone));
                    let mix =
                        |x: i16, y: i16| (x as f32 + (y as f32 - x as f32) * t).round() as i16;
                    let rest = d.rest_of(f, bone);
                    d.frames[f].cels[bone].pose = Some(Pose {
                        angle: mix(p.angle, q.angle),
                        dx: mix(p.dx, q.dx),
                        dy: mix(p.dy, q.dy),
                        rest,
                    });
                }
                d.repose(f, None, how, &mut cache);
            }
            d.compact();
        });
    }

    /// Make this frame's art the rest art of the current part in every
    /// frame, and redraw its poses: draw a change once, on the frame where
    /// it's at rest.
    pub fn use_rest_art(&mut self) {
        let l = self.layer;
        let f = self.frame;
        if self.doc.world(f, l).shift() != Some((0, 0)) {
            return self.notify(tr(
                "Go to a frame where this part is at rest (not turned or moved) first",
            ));
        }
        let how = self.opts.pose_resample;
        self.structural_named(Some(tr("Use this frame's art")), |d| {
            let img = d.cel(f, l).image;
            for g in 0..d.frames.len() {
                if let Some(p) = &mut d.frames[g].cels[l].pose {
                    p.rest = img;
                }
            }
            let mut cache = UpCache::new();
            for g in 0..d.frames.len() {
                if g != f {
                    d.repose(g, Some(l), how, &mut cache);
                }
            }
            d.compact();
        });
    }

    /// Tool options for the Pose tool.
    pub fn pose_panel(&mut self, ui: &mut egui::Ui) {
        ui.weak(tr(
            "Click a part to pick it. Drag to turn it around its pivot, Shift+drag to move it, Ctrl+click to move the pivot.",
        ));
        ui.weak(tr(
            "Put parts in groups to make them follow: a group's pivot carries everything inside.",
        ));
        ui.add_space(4.0);
        let bone = self.doc.bone_of(self.layer);
        match bone {
            Some(b) => {
                let p = self.doc.pose(self.frame, b);
                ui.label(trf(
                    "{name}: turned {a}°, moved ({x}, {y})",
                    &[
                        ("name", &self.doc.layers[b].name),
                        ("a", &format!("{:.0}", p.angle as f32 / 10.0)),
                        ("x", &p.dx),
                        ("y", &p.dy),
                    ],
                ));
                ui.horizontal(|ui| {
                    if ui.button(tr("Reset pose")).clicked() {
                        self.reset_pose();
                    }
                    if ui
                        .button(tr("Remove pivot"))
                        .on_hover_text(tr("Put the part back at rest in every frame"))
                        .clicked()
                    {
                        self.clear_pivot();
                    }
                });
                if ui
                    .button(tr("Use this frame's art"))
                    .on_hover_text(tr(
                        "Redraw this part's poses in every frame from its art here: change the drawing once, on a frame where it's at rest",
                    ))
                    .clicked()
                {
                    self.use_rest_art();
                }
            }
            None => {
                ui.label(tr("Click the current part where it should turn (a shoulder, a hip) to give it a pivot."));
            }
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(tr("Smoothing"));
            for r in [Resample::RotSprite, Resample::Nearest] {
                ui.selectable_value(&mut self.opts.pose_resample, r, r.label());
            }
        });
        let (a, b) = self.selected_frames();
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("pose-easing")
                .selected_text(self.pose_easing.label())
                .show_ui(ui, |ui| {
                    for e in crate::tween::Easing::ALL {
                        ui.selectable_value(&mut self.pose_easing, e, e.label());
                    }
                });
            if ui
                .add_enabled(b >= a + 2, egui::Button::new(tr("Tween poses")))
                .on_hover_text(tr(
                    "Fill in the frames between the first and last selected frame (Shift-click frame numbers)",
                ))
                .on_disabled_hover_text(tr(
                    "Select a run of frames first: Shift-click frame numbers",
                ))
                .clicked()
            {
                self.tween_poses(self.pose_easing);
            }
        });
    }
}

/// The joints and the bones between them, over the canvas.
pub fn draw_bones(app: &App, painter: &egui::Painter, canvas: Rect, cell: egui::Vec2) {
    let d = &app.doc;
    let f = app.frame;
    let to_screen = |(x, y): (f32, f32)| canvas.min + egui::vec2(x, y) * cell;
    let joint = |b: usize| -> Pos2 {
        to_screen(
            d.world(f, b)
                .apply(centre(d.layers[b].pivot.unwrap_or_default())),
        )
    };
    let current = d.bone_of(app.layer);
    for b in 0..d.layers.len() {
        if d.layers[b].pivot.is_none() || !d.shown(b) {
            continue;
        }
        let at = joint(b);
        if let Some(parent) = d.parent(b).and_then(|p| d.bone_of(p)) {
            painter.line_segment(
                [joint(parent), at],
                Stroke::new(2.0, Color32::from_white_alpha(120)),
            );
        }
        let on = current == Some(b);
        let colour = if on {
            Color32::from_rgb(250, 200, 80)
        } else {
            Color32::from_rgb(90, 200, 240)
        };
        painter.circle(
            at,
            if on { 6.0 } else { 4.5 },
            colour.gamma_multiply(0.5),
            Stroke::new(2.0, colour),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::Tool;

    const RED: Rgba = [220, 40, 40, 255];

    /// A 16×16 canvas: a horizontal bar on layer 0 from (8, 8) to (13, 8).
    fn bar() -> App {
        let mut a = App::with_document(Document::new(16, 16));
        for x in 8..=13 {
            let i = a.doc.index(x, 8).unwrap();
            a.doc.buffer_mut(0, 0)[i] = RED;
        }
        a.tool = Tool::Pose;
        a.opts.pose_resample = Resample::Nearest;
        a
    }

    fn solid(a: &App, f: usize, l: usize) -> Vec<(i32, i32)> {
        let w = a.doc.width as usize;
        a.doc
            .buffer(f, l)
            .iter()
            .enumerate()
            .filter(|(_, c)| c[3] > 0)
            .map(|(i, _)| ((i % w) as i32, (i / w) as i32))
            .collect()
    }

    #[test]
    fn a_small_part_on_a_big_canvas_costs_only_its_size() {
        let mut d = Document::new(2048, 2048);
        for x in 1000..1010 {
            let i = d.index(x, 1000).unwrap();
            d.buffer_mut(0, 0)[i] = RED;
        }
        let part = Part::cut(d.buffer(0, 0), 2048, 2048).unwrap();
        assert_eq!((part.x0, part.y0, part.w, part.h), (999, 999, 12, 3));
        d.layers[0].pivot = Some((1000, 1000));
        let mut cache = UpCache::new();
        d.set_pose(0, 0, (900, 0, 0), Resample::RotSprite, &mut cache);
        let n = d.buffer(0, 0).iter().filter(|c| c[3] > 0).count();
        assert_eq!(n, 10, "turned whole, RotSprite and all");
        let i = d.index(1000, 1009).unwrap();
        assert_eq!(d.buffer(0, 0)[i], RED);
    }

    #[test]
    fn quarter_turns_are_exact() {
        let m = Affine::turn_about((8.5, 8.5), 90.0, 0.0, 0.0);
        let (x, y) = m.apply((10.5, 8.5));
        assert!(
            (x - 8.5).abs() < 1e-4 && (y - 10.5).abs() < 1e-4,
            "clockwise, y down"
        );
        let back = m.inverse().apply((x, y));
        assert!((back.0 - 10.5).abs() < 1e-4 && (back.1 - 8.5).abs() < 1e-4);
    }

    #[test]
    fn click_sets_a_pivot_then_dragging_turns_the_part() {
        let mut a = bar();
        a.press((8, 8), false, Modifiers::NONE); // no bone yet: the joint
        a.release();
        assert_eq!(a.doc.layers[0].pivot, Some((8, 8)));
        let steps = a.history.labels().0.len();
        a.press((13, 8), false, Modifiers::NONE);
        a.drag((8, 13), Modifiers::NONE); // swing it down
        a.release();
        assert_eq!(a.doc.pose(0, 0).angle, 900);
        assert_eq!(
            solid(&a, 0, 0),
            (8..=13).map(|y| (8, y)).collect::<Vec<_>>()
        );
        assert_eq!(a.history.labels().0.len(), steps + 1, "one undo step");
        a.undo();
        assert_eq!(
            solid(&a, 0, 0),
            (8..=13).map(|x| (x, 8)).collect::<Vec<_>>()
        );
    }

    #[test]
    fn shift_drag_moves_and_a_group_carries_its_parts() {
        let mut a = bar();
        // put the bar in a group with its joint at the left end, and give
        // the bar its own joint in the middle
        a.doc.group_block(0, "Arm");
        a.doc.layers[0].pivot = Some((8, 8)); // the group
        a.doc.layers[1].pivot = Some((10, 8)); // the bar
        a.set_frame(0);
        a.set_layer(1);
        a.press((13, 8), false, Modifiers::SHIFT);
        a.drag((13, 10), Modifiers::SHIFT);
        a.release();
        assert_eq!((a.doc.pose(0, 1).dx, a.doc.pose(0, 1).dy), (0, 2));
        assert!(solid(&a, 0, 1).iter().all(|p| p.1 == 10));
        // turn the group: the bar comes too, moved and all
        let how = Resample::Nearest;
        a.doc.set_pose(0, 0, (900, 0, 0), how, &mut UpCache::new());
        assert_eq!(
            solid(&a, 0, 1),
            (8..=13).map(|y| (6, y)).collect::<Vec<_>>()
        );
    }

    #[test]
    fn tweening_fills_the_frames_between() {
        let mut a = bar();
        a.doc.layers[0].pivot = Some((8, 8));
        for _ in 0..4 {
            a.duplicate_frame();
        }
        let how = Resample::Nearest;
        a.doc.set_pose(4, 0, (900, 4, 0), how, &mut UpCache::new());
        a.set_frame(0);
        a.range = Some((0, 4));
        a.tween_poses(crate::tween::Easing::Linear);
        let angles: Vec<i16> = (0..5).map(|f| a.doc.pose(f, 0).angle).collect();
        assert_eq!(angles, vec![0, 225, 450, 675, 900]);
        assert_eq!(a.doc.pose(2, 0).dx, 2);
        assert!(solid(&a, 2, 0).len() >= 3, "a diagonal bar");
        // a blank in-between frame still gets the part from its rest art
        let blank = a.doc.blank_cel();
        a.doc.frames[3].cels[0] = blank;
        a.range = Some((0, 4));
        a.tween_poses(crate::tween::Easing::Linear);
        assert_eq!(solid(&a, 3, 0).len(), 6);
    }

    #[test]
    fn rest_art_redraws_every_pose_and_survives_saving() {
        let mut a = bar();
        a.doc.layers[0].pivot = Some((8, 8));
        a.duplicate_frame(); // frame 1
        let how = Resample::Nearest;
        a.doc.set_pose(1, 0, (900, 0, 0), how, &mut UpCache::new());
        // lengthen the bar on frame 0, where it's at rest, and use that
        a.set_frame(0);
        let i = a.doc.index(14, 8).unwrap();
        a.doc.buffer_mut(0, 0)[i] = RED;
        a.use_rest_art();
        assert!(solid(&a, 1, 0).contains(&(8, 14)), "{:?}", solid(&a, 1, 0));
        // round trip through a .pxf
        let bytes = crate::io::to_pxf_as(&a.doc, crate::io::PxfLayout::Packed).unwrap();
        let back = crate::io::from_pxf(&bytes).unwrap();
        assert_eq!(back.layers[0].pivot, Some((8, 8)));
        assert_eq!(back.pose(1, 0).angle, 900);
        assert_eq!(back.buffer(1, 0), a.doc.buffer(1, 0));
        assert_eq!(
            back.images[back.cel(1, 0).pose.unwrap().rest],
            a.doc.images[a.doc.cel(1, 0).pose.unwrap().rest]
        );
    }
}
