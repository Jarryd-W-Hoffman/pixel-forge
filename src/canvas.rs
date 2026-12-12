//! The central canvas: view transform, rendering and pointer interaction.

use eframe::egui::{
    self, Color32, Painter, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, TextureOptions,
    TextureWrapMode, Ui, Vec2,
};

use crate::app::App;
use crate::raster::Point;
use crate::selection::Sel;
use crate::tools::{Mirror, Tool};

pub const ZOOM_LEVELS: [f32; 18] = [
    0.0625, 0.125, 0.25, 0.5, 1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0, 16.0, 24.0, 32.0, 48.0, 64.0,
    96.0, 128.0,
];

/// Pan/zoom state. `pan` is the offset of the canvas centre from the
/// viewport centre, in screen points.
/// Tiled preview: the canvas repeated around itself, with painting
/// wrapping across the edges (for seamless textures and tiles).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tiled {
    #[default]
    Off,
    /// Repeat left and right.
    X,
    /// Repeat up and down.
    Y,
    Both,
}

impl Tiled {
    pub const ALL: [Tiled; 4] = [Tiled::Off, Tiled::X, Tiled::Y, Tiled::Both];

    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            Tiled::Off => "Off",
            Tiled::X => "Horizontal",
            Tiled::Y => "Vertical",
            Tiled::Both => "Both",
        })
    }

    /// Bring `p` back onto a `w`×`h` canvas along the tiled axes.
    pub fn wrap(self, p: Point, w: u32, h: u32) -> Point {
        let (w, h) = (w as i32, h as i32);
        match self {
            Tiled::Off => p,
            Tiled::X => (p.0.rem_euclid(w), p.1),
            Tiled::Y => (p.0, p.1.rem_euclid(h)),
            Tiled::Both => (p.0.rem_euclid(w), p.1.rem_euclid(h)),
        }
    }

    /// Offsets (in canvas widths and heights) of the copies drawn around
    /// the canvas.
    fn copies(self) -> Vec<(i32, i32)> {
        let xs: &[i32] = if matches!(self, Tiled::X | Tiled::Both) {
            &[-1, 0, 1]
        } else {
            &[0]
        };
        let ys: &[i32] = if matches!(self, Tiled::Y | Tiled::Both) {
            &[-1, 0, 1]
        } else {
            &[0]
        };
        ys.iter()
            .flat_map(|y| xs.iter().map(move |x| (*x, *y)))
            .filter(|c| *c != (0, 0))
            .collect()
    }
}

/// "1600%", or "12.5%" when zoomed out.
pub fn zoom_label(zoom: f32) -> String {
    let pc = zoom * 100.0;
    if pc.fract() == 0.0 {
        format!("{pc:.0}%")
    } else {
        format!("{pc:.2}%").trim_end_matches('0').to_string()
    }
}

/// Nearest-neighbour when zoomed in (crisp pixels), smoothed when zoomed
/// out past 100% so big canvases don't shimmer.
const CANVAS_TEXTURE: TextureOptions = TextureOptions {
    magnification: egui::TextureFilter::Nearest,
    minification: egui::TextureFilter::Linear,
    ..TextureOptions::NEAREST
};

pub struct View {
    pub zoom: f32,
    pub pan: Vec2,
    pub fit_pending: bool,
    /// Unapplied wheel delta, in points.
    pub wheel: f32,
    /// The document's pixel shape: (2, 1) shows pixels twice as wide.
    pub ratio: Vec2,
}

const WHEEL_NOTCH: f32 = 40.0;

impl Default for View {
    fn default() -> Self {
        Self {
            zoom: 8.0,
            pan: Vec2::ZERO,
            fit_pending: true,
            wheel: 0.0,
            ratio: Vec2::splat(1.0),
        }
    }
}

impl View {
    /// One document pixel on screen.
    pub fn cell(&self) -> Vec2 {
        self.ratio * self.zoom
    }

    fn canvas_rect(&self, viewport: Rect, w: u32, h: u32) -> Rect {
        let size = Vec2::new(w as f32, h as f32) * self.cell();
        Rect::from_center_size(viewport.center() + self.pan, size)
    }

    fn fit(&mut self, viewport: Rect, w: u32, h: u32) {
        let z = (viewport.width() / (w as f32 * self.ratio.x))
            .min(viewport.height() / (h as f32 * self.ratio.y))
            * 0.85;
        self.zoom = ZOOM_LEVELS
            .iter()
            .copied()
            .rfind(|l| *l <= z)
            .unwrap_or(ZOOM_LEVELS[0]);
        self.pan = Vec2::ZERO;
    }

    /// Step to the next/previous zoom level, keeping `anchor` fixed on screen.
    fn step(&mut self, viewport: Rect, anchor: Pos2, dir: i32) {
        let i = ZOOM_LEVELS
            .iter()
            .position(|l| *l >= self.zoom)
            .unwrap_or(ZOOM_LEVELS.len() - 1) as i32;
        let next = ZOOM_LEVELS[(i + dir).clamp(0, ZOOM_LEVELS.len() as i32 - 1) as usize];
        // canvas-space point under the anchor stays put
        let centre = viewport.center() + self.pan;
        let local = (anchor - centre) / self.zoom;
        self.zoom = next;
        self.pan = anchor - local * next - viewport.center();
    }
}

pub fn show(app: &mut App, ui: &mut Ui) {
    app.check_path_draft();
    let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
    let viewport = response.rect;
    let (w, h) = (app.doc.width, app.doc.height);
    let (rx, ry) = app.doc.aids.pixel_ratio;
    app.view.ratio = Vec2::new(rx.max(1) as f32, ry.max(1) as f32);

    if app.view.fit_pending {
        app.view.fit(viewport, w, h);
        app.view.fit_pending = false;
    }

    // --- view navigation -------------------------------------------------
    let (scroll, space, secondary_down, mods) = ui.input(|i| {
        (
            i.events
                .iter()
                .map(|e| match e {
                    egui::Event::MouseWheel { unit, delta, .. } => match unit {
                        egui::MouseWheelUnit::Point => *delta,
                        egui::MouseWheelUnit::Line => *delta * WHEEL_NOTCH,
                        egui::MouseWheelUnit::Page => *delta * WHEEL_NOTCH * 4.0,
                    },
                    _ => Vec2::ZERO,
                })
                .fold(Vec2::ZERO, |a, b| a + b),
            i.key_down(egui::Key::Space),
            i.pointer.secondary_down(),
            i.modifiers,
        )
    });
    // pen pressure arrives with touch events, from pens and screens that
    // report it
    ui.input(|i| {
        for e in &i.events {
            if let egui::Event::Touch { phase, force, .. } = e {
                app.pressure = match phase {
                    egui::TouchPhase::End | egui::TouchPhase::Cancel => None,
                    _ => *force,
                };
            }
        }
    });
    let hover = response.hover_pos();
    let zooms = app.settings.prefs.wheel_zooms || mods.command;
    if let (Some(pos), true) = (hover, zooms) {
        // accumulate so touchpads (many tiny deltas) don't zoom too fast
        app.view.wheel += scroll.y;
        while app.view.wheel.abs() >= WHEEL_NOTCH {
            let dir = app.view.wheel.signum();
            app.view.step(viewport, pos, dir as i32);
            app.view.wheel -= dir * WHEEL_NOTCH;
        }
    }
    if hover.is_some() && !zooms {
        app.view.pan += scroll;
    }
    let panning = response.dragged_by(PointerButton::Middle)
        || (response.dragged_by(PointerButton::Primary) && (space || app.tool == Tool::Pan));
    if panning {
        app.view.pan += response.drag_delta();
    }

    let canvas = app.view.canvas_rect(viewport, w, h);
    let cell = app.view.cell();
    let to_px = move |p: Pos2| -> Point {
        let v = (p - canvas.min) / cell;
        (v.x.floor() as i32, v.y.floor() as i32)
    };
    // where the pointer really is (tiled copies included), and the canvas
    // pixel that means
    let raw_hover = crate::devshot::pointer().or(hover.map(to_px));
    app.hover_px = raw_hover
        .map(|p| app.tiled.wrap(p, w, h))
        .filter(|p| app.doc.in_bounds(p.0, p.1));

    // --- tool gestures ---------------------------------------------------
    let pressing = response.is_pointer_button_down_on()
        && !panning
        && !space
        && app.tool != Tool::Pan
        && !response.dragged_by(PointerButton::Middle);
    if !pressing {
        app.wait_for_release = false;
    }
    let pressing = pressing && !app.wait_for_release;
    let rulers = crate::guides::guide_input(app, ui, &response, viewport, canvas);
    match (pressing && !rulers, response.interact_pointer_pos()) {
        (true, Some(pos)) => {
            let p = to_px(pos);
            if app.gesture.is_none() {
                app.stop_playback();
                app.picking_secondary = secondary_down;
                app.press(p, secondary_down, mods);
            } else {
                app.drag(p, mods);
            }
        }
        _ if app.gesture.is_some() => app.release(),
        _ => {}
    }
    if matches!(app.gesture, Some(crate::edit::Gesture::Spray { .. })) {
        // the spray keeps spraying while held still
        ui.ctx().request_repaint();
    }

    // --- rendering ------------------------------------------------------
    let ctx = ui.ctx().clone();
    let onion = if app.onion && !app.playback.playing {
        app.onion_depth
    } else {
        (0, 0)
    };
    app.move_light(app.hover_px.map(|p| (p.0 as f32 + 0.5, p.1 as f32 + 0.5)));
    if std::mem::take(&mut app.recheck) && !app.dirty {
        // a structural step or another frame: redraw only what looks different
        let now = crate::redraw::Drawn::of(app.shown_doc(), app.frame, onion, app.vision);
        let change = match &app.drawn {
            Some(d) if app.texture.is_some() && !app.view_needs_full_redraw() => d.changes(&now),
            _ => None,
        };
        match change {
            Some(None) => {}
            Some(Some(r)) => {
                app.damage = Some(match app.damage {
                    Some([x0, y0, x1, y1]) => {
                        [x0.min(r[0]), y0.min(r[1]), x1.max(r[2]), y1.max(r[3])]
                    }
                    None => r,
                })
            }
            None => app.dirty = true,
        }
    }
    if app.damage.is_some() && app.view_needs_full_redraw() {
        app.dirty = true;
    }
    // most of the canvas changed (a fill, say): drawing it all is quicker
    if let Some([x0, y0, x1, y1]) = app.damage {
        let area = (x1 - x0 + 1) as u64 * (y1 - y0 + 1) as u64;
        if area * 2 > w as u64 * h as u64 {
            app.dirty = true;
        }
    }
    if app.dirty || app.texture.is_none() {
        app.ref_texture = app.doc.reference_image(app.frame).map(|px| {
            let bytes: Vec<u8> = px.iter().flatten().copied().collect();
            let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &bytes);
            let opts = if app.view.zoom >= 1.0 {
                CANVAS_TEXTURE
            } else {
                TextureOptions::LINEAR
            };
            ctx.load_texture("reference", img, opts)
        });
        let mut px = app.view_image(crate::anim::onion_composite(
            app.shown_doc(),
            app.frame,
            onion,
            true,
        ));
        app.vision.see_all(&mut px);
        app.image_filled.clear();
        let img = crate::redraw::texture_image(&px, w as usize, h as usize);
        match &mut app.texture {
            Some(t) => t.set(img, CANVAS_TEXTURE),
            None => app.texture = Some(ctx.load_texture("canvas", img, CANVAS_TEXTURE)),
        }
        app.dirty = false;
        app.damage = None;
        app.drawn = Some(crate::redraw::Drawn::of(
            app.shown_doc(),
            app.frame,
            onion,
            app.vision,
        ));
    } else if let (Some([x0, y0, x1, y1]), Some(t)) = (app.damage.take(), &mut app.texture) {
        // only what the brush touched since the last frame
        let (rw, rh) = (x1 - x0 + 1, y1 - y0 + 1);
        let mut px = crate::anim::onion_region(&app.doc, app.frame, onion, true, [x0, y0, rw, rh]);
        app.vision.see_all(&mut px);
        let img = crate::redraw::texture_image(&px, rw as usize, rh as usize);
        t.set_partial([x0 as usize, y0 as usize], img, CANVAS_TEXTURE);
        app.drawn = Some(crate::redraw::Drawn::of(
            &app.doc, app.frame, onion, app.vision,
        ));
    }
    let style = app.settings.prefs.checker;
    if app.checker.as_ref().is_some_and(|(c, _)| *c != style) {
        app.checker = None;
    }
    let (_, checker) = app.checker.get_or_insert_with(|| {
        let [a, b] = style.colours();
        let bytes: Vec<u8> = [a, b, b, a].concat();
        let tex = ctx.load_texture(
            "checker",
            egui::ColorImage::from_rgba_unmultiplied([2, 2], &bytes),
            TextureOptions {
                wrap_mode: TextureWrapMode::Repeat,
                ..TextureOptions::NEAREST
            },
        );
        (style, tex)
    });

    let p = &app.settings.prefs;
    painter.rect_filled(
        viewport,
        0.0,
        crate::look::backdrop(p.theme, &p.custom_theme),
    );
    // checker cells are 8 screen points regardless of zoom
    let cells = canvas.size() / 16.0;
    painter.image(
        checker.id(),
        canvas,
        Rect::from_min_size(Pos2::ZERO, cells),
        Color32::WHITE,
    );
    if let Some(t) = &app.texture {
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        // tiled copies, a little dimmer than the canvas itself
        for (dx, dy) in app.tiled.copies() {
            let r = canvas.translate(Vec2::new(
                dx as f32 * canvas.width(),
                dy as f32 * canvas.height(),
            ));
            painter.image(
                checker.id(),
                r,
                Rect::from_min_size(Pos2::ZERO, cells),
                Color32::from_gray(170),
            );
            painter.image(t.id(), r, uv, Color32::from_gray(170));
        }
        if let Some(r) = &app.ref_texture {
            painter.image(r.id(), canvas, uv, Color32::WHITE);
        }
        painter.image(t.id(), canvas, uv, Color32::WHITE);
    }
    if app.show_grid && app.view.zoom >= app.settings.prefs.grid_from {
        draw_grid(
            &painter,
            viewport,
            canvas,
            app.view.cell(),
            (w, h),
            (1, 1),
            (0, 0),
        );
    }
    painter.rect_stroke(
        canvas,
        0.0,
        Stroke::new(1.0, Color32::from_gray(90)),
        StrokeKind::Outside,
    );

    // a tilemap layer's cells
    if let Some((tw, th)) = app.tileset().map(|t| (t.tile_w, t.tile_h)) {
        let z = app.view.cell();
        if tw as f32 * z.x >= 6.0 && th as f32 * z.y >= 6.0 {
            let line = Stroke::new(1.0, Color32::from_rgba_unmultiplied(90, 170, 255, 120));
            for x in (tw..w).step_by(tw as usize) {
                let sx = canvas.left() + x as f32 * z.x;
                painter.line_segment(
                    [Pos2::new(sx, canvas.top()), Pos2::new(sx, canvas.bottom())],
                    line,
                );
            }
            for y in (th..h).step_by(th as usize) {
                let sy = canvas.top() + y as f32 * z.y;
                painter.line_segment(
                    [Pos2::new(canvas.left(), sy), Pos2::new(canvas.right(), sy)],
                    line,
                );
            }
        }
        if let (true, Some(p)) = (app.tile_mode(), app.hover_px) {
            let (cx, cy) = ((p.0 as u32 / tw) as f32, (p.1 as u32 / th) as f32);
            let min = canvas.min + Vec2::new(cx * tw as f32, cy * th as f32) * z;
            let r = Rect::from_min_size(min, Vec2::new(tw as f32, th as f32) * z);
            painter.rect_stroke(
                r,
                0.0,
                Stroke::new(2.0, Color32::from_rgb(240, 200, 120)),
                StrokeKind::Inside,
            );
        }
    }

    crate::guides::draw_custom_grid(app, &painter, viewport, canvas);
    crate::slices_ui::draw_slices(app, &painter, canvas);
    if app.tool == crate::tools::Tool::Pose {
        crate::rig::draw_bones(app, &painter, canvas, cell);
    }
    crate::collab_ui::draw_cursors(app, &painter, canvas);

    // mirror axes
    if app.opts.mirror != Mirror::Off && (app.tool.uses_brush() || app.drawing_axis) {
        let guide = Stroke::new(1.0, Color32::from_rgb(80, 200, 230));
        let c = canvas.center();
        if matches!(app.opts.mirror, Mirror::X | Mirror::Both) {
            painter.extend(egui::Shape::dashed_line(
                &[
                    Pos2::new(c.x, canvas.top()),
                    Pos2::new(c.x, canvas.bottom()),
                ],
                guide,
                6.0,
                4.0,
            ));
        }
        if matches!(app.opts.mirror, Mirror::Y | Mirror::Both) {
            painter.extend(egui::Shape::dashed_line(
                &[
                    Pos2::new(canvas.left(), c.y),
                    Pos2::new(canvas.right(), c.y),
                ],
                guide,
                6.0,
                4.0,
            ));
        }
        if app.opts.mirror == Mirror::Curve {
            // the axis, or the one being dragged out
            let to_screen = |(x, y): (f32, f32)| canvas.min + egui::vec2(x, y) * cell;
            let line: Vec<Pos2> = match &app.gesture {
                Some(crate::edit::Gesture::Axis { pts }) => pts
                    .iter()
                    .map(|p| to_screen((p.0 as f32 + 0.5, p.1 as f32 + 0.5)))
                    .collect(),
                _ => app
                    .opts
                    .axis
                    .as_ref()
                    .map(|a| a.pts.iter().map(|&p| to_screen(p)).collect())
                    .unwrap_or_default(),
            };
            if line.len() > 1 {
                painter.extend(egui::Shape::dashed_line(&line, guide, 6.0, 4.0));
            }
        }
        if app.opts.mirror == Mirror::Radial {
            // a spoke for each copy, out to the canvas edge
            let n = app.opts.spokes.max(1) as usize;
            let reach = canvas.width().hypot(canvas.height()) / 2.0;
            for k in 0..n {
                let a = std::f32::consts::TAU * k as f32 / n as f32 - std::f32::consts::FRAC_PI_2;
                let end = c + egui::vec2(a.cos(), a.sin()) * reach;
                let end = Pos2::new(
                    end.x.clamp(canvas.left(), canvas.right()),
                    end.y.clamp(canvas.top(), canvas.bottom()),
                );
                painter.extend(egui::Shape::dashed_line(&[c, end], guide, 6.0, 4.0));
            }
        }
    }

    // selection marquee
    if let Some(sel) = &app.selection {
        let outline = sel.mask.is_some().then(|| {
            let key = sel.key();
            if app.outline_cache.as_ref().is_none_or(|(k, _)| *k != key) {
                app.outline_cache = Some((key, sel.outline()));
            }
            &app.outline_cache.as_ref().expect("just filled").1
        });
        let time = ui.input(|i| i.time);
        draw_marquee(
            &painter,
            viewport,
            canvas,
            app.view.cell(),
            sel,
            outline,
            time,
        );
        ctx.request_repaint_after(std::time::Duration::from_millis(80));
    }
    // the lasso being drawn
    if let Some(crate::edit::Gesture::Lasso { points, .. }) = &app.gesture {
        let at = |p: &Point| {
            canvas.min + (Vec2::new(p.0 as f32, p.1 as f32) + Vec2::splat(0.5)) * app.view.cell()
        };
        let mut line: Vec<Pos2> = points.iter().map(at).collect();
        line.extend(points.first().map(at)); // closes back to the start
        painter.add(egui::Shape::line(
            line.clone(),
            Stroke::new(2.0, Color32::BLACK),
        ));
        painter.add(egui::Shape::line(line, Stroke::new(1.0, Color32::WHITE)));
    }

    // brush outline preview
    let brush_at = raw_hover.filter(|_| app.hover_px.is_some());
    if let (Some(p), true) = (
        brush_at,
        app.tool.uses_brush() && !space && !app.tile_mode(),
    ) {
        // outline the brush's own shape: every pixel edge with no brush
        // pixel on its other side
        let z = app.view.cell();
        let pts: std::collections::HashSet<Point> =
            app.brush_points().into_iter().map(|(o, _)| o).collect();
        let corner =
            |x: i32, y: i32| canvas.min + Vec2::new((p.0 + x) as f32, (p.1 + y) as f32) * z;
        let mut edges = Vec::new();
        for &(x, y) in &pts {
            if !pts.contains(&(x, y - 1)) {
                edges.push([corner(x, y), corner(x + 1, y)]);
            }
            if !pts.contains(&(x, y + 1)) {
                edges.push([corner(x, y + 1), corner(x + 1, y + 1)]);
            }
            if !pts.contains(&(x - 1, y)) {
                edges.push([corner(x, y), corner(x, y + 1)]);
            }
            if !pts.contains(&(x + 1, y)) {
                edges.push([corner(x + 1, y), corner(x + 1, y + 1)]);
            }
        }
        for stroke in [
            Stroke::new(3.0, Color32::BLACK),
            Stroke::new(1.0, Color32::WHITE),
        ] {
            for e in &edges {
                painter.line_segment(*e, stroke);
            }
        }
    }

    crate::guides::draw_guides(app, &painter, viewport, canvas);

    let over_selection = app
        .hover_px
        .zip(app.selection.as_ref())
        .is_some_and(|(p, s)| s.contains(p));
    let cursor = if panning || space || app.tool == Tool::Pan {
        egui::CursorIcon::Grab
    } else if matches!(app.tool, Tool::Select | Tool::Lasso) && over_selection {
        egui::CursorIcon::Move
    } else if app.hover_px.is_some() {
        egui::CursorIcon::Crosshair
    } else {
        egui::CursorIcon::Default
    };
    if response.hovered() {
        ctx.set_cursor_icon(cursor);
    }
}

/// Marching-ants outline around a selection.
fn draw_marquee(
    painter: &Painter,
    viewport: Rect,
    canvas: Rect,
    zoom: Vec2,
    sel: &Sel,
    outline: Option<&Vec<(Point, Point)>>,
    time: f64,
) {
    if let Some(edges) = outline {
        // any shape: each pixel edge, alternating black and white in
        // steps that march along with time
        let phase = (time * 6.0) as i32;
        let at = |p: Point| canvas.min + Vec2::new(p.0 as f32, p.1 as f32) * zoom;
        let view = viewport.expand(2.0);
        for &(a, b) in edges {
            if !view.intersects(Rect::from_two_pos(at(a), at(b))) {
                continue;
            }
            let white = (a.0 + a.1 + phase).rem_euclid(2) == 0;
            let colour = if white {
                Color32::WHITE
            } else {
                Color32::BLACK
            };
            painter.line_segment([at(a), at(b)], Stroke::new(1.0, colour));
        }
        return;
    }
    let min = canvas.min + Vec2::new(sel.x as f32, sel.y as f32) * zoom;
    let r = Rect::from_min_size(min, Vec2::new(sel.w as f32, sel.h as f32) * zoom);
    let pts = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        r.left_top(),
    ];
    painter.add(egui::Shape::line(
        pts.to_vec(),
        Stroke::new(1.0, Color32::BLACK),
    ));
    let offset = (time * 12.0 % 8.0) as f32;
    painter.extend(egui::Shape::dashed_line_with_offset(
        &pts,
        Stroke::new(1.0, Color32::WHITE),
        &[4.0],
        &[4.0],
        offset,
    ));
}

/// Lines every `step` pixels (lined up with `origin`) across the visible
/// part of the canvas.
#[allow(clippy::too_many_arguments)]
pub fn draw_grid_lines(
    painter: &Painter,
    viewport: Rect,
    canvas: Rect,
    cell: Vec2,
    (w, h): (u32, u32),
    (sx, sy): (u32, u32),
    (ox, oy): (i32, i32),
    stroke: Stroke,
) {
    let clip = viewport.intersect(canvas);
    let lines = |lo: f32, hi: f32, z: f32, step: u32, origin: i32, max: u32| {
        let step = step.max(1) as i32;
        let first = ((lo / z).floor() as i32).max(1);
        let last = ((hi / z).ceil() as i32).min(max as i32 - 1);
        let start = first + (origin - first).rem_euclid(step);
        (start..=last).step_by(step as usize)
    };
    for x in lines(
        clip.left() - canvas.left(),
        clip.right() - canvas.left(),
        cell.x,
        sx,
        ox,
        w,
    ) {
        let px = canvas.left() + x as f32 * cell.x;
        painter.line_segment(
            [Pos2::new(px, clip.top()), Pos2::new(px, clip.bottom())],
            stroke,
        );
    }
    for y in lines(
        clip.top() - canvas.top(),
        clip.bottom() - canvas.top(),
        cell.y,
        sy,
        oy,
        h,
    ) {
        let py = canvas.top() + y as f32 * cell.y;
        painter.line_segment(
            [Pos2::new(clip.left(), py), Pos2::new(clip.right(), py)],
            stroke,
        );
    }
}

fn draw_grid(
    painter: &Painter,
    viewport: Rect,
    canvas: Rect,
    cell: Vec2,
    size: (u32, u32),
    step: (u32, u32),
    origin: (i32, i32),
) {
    // mid-grey: lighter than the dark checkerboard and empty canvas, darker
    // than light pixels, so the grid shows everywhere
    let stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(128, 128, 128, 80));
    draw_grid_lines(painter, viewport, canvas, cell, size, step, origin, stroke);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_step_keeps_anchor_fixed() {
        let vp = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let mut v = View {
            zoom: 8.0,
            pan: Vec2::ZERO,
            fit_pending: false,
            wheel: 0.0,
            ratio: Vec2::splat(1.0),
        };
        let anchor = Pos2::new(500.0, 200.0);
        let before = (anchor - v.canvas_rect(vp, 32, 32).min) / v.zoom;
        v.step(vp, anchor, 1);
        assert_eq!(v.zoom, 12.0);
        let after = (anchor - v.canvas_rect(vp, 32, 32).min) / v.zoom;
        assert!((before - after).length() < 1e-3);
    }

    #[test]
    fn fit_picks_largest_level_that_fits() {
        let vp = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let mut v = View::default();
        v.fit(vp, 32, 32);
        assert_eq!(v.zoom, 12.0); // 600/32*0.85 = 15.9 -> 12
    }
}
