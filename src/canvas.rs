//! The central canvas: view transform, rendering and pointer interaction.

use eframe::egui::{
    self, Color32, Painter, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, TextureOptions,
    TextureWrapMode, Ui, Vec2,
};

use crate::app::App;
use crate::raster::Point;
use crate::selection::Sel;
use crate::tools::{Mirror, Tool};

pub const ZOOM_LEVELS: [f32; 14] = [
    1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0, 16.0, 24.0, 32.0, 48.0, 64.0, 96.0, 128.0,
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
        match self {
            Tiled::Off => "Off",
            Tiled::X => "Horizontal",
            Tiled::Y => "Vertical",
            Tiled::Both => "Both",
        }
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

pub struct View {
    pub zoom: f32,
    pub pan: Vec2,
    pub fit_pending: bool,
    /// Unapplied wheel delta, in points.
    pub wheel: f32,
}

const WHEEL_NOTCH: f32 = 40.0;

impl Default for View {
    fn default() -> Self {
        Self {
            zoom: 8.0,
            pan: Vec2::ZERO,
            fit_pending: true,
            wheel: 0.0,
        }
    }
}

impl View {
    fn canvas_rect(&self, viewport: Rect, w: u32, h: u32) -> Rect {
        let size = Vec2::new(w as f32, h as f32) * self.zoom;
        Rect::from_center_size(viewport.center() + self.pan, size)
    }

    fn fit(&mut self, viewport: Rect, w: u32, h: u32) {
        let z = (viewport.width() / w as f32).min(viewport.height() / h as f32) * 0.85;
        self.zoom = ZOOM_LEVELS
            .iter()
            .copied()
            .rfind(|l| *l <= z)
            .unwrap_or(1.0);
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
    let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
    let viewport = response.rect;
    let (w, h) = (app.doc.width, app.doc.height);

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
                        egui::MouseWheelUnit::Point => delta.y,
                        egui::MouseWheelUnit::Line => delta.y * WHEEL_NOTCH,
                        egui::MouseWheelUnit::Page => delta.y * WHEEL_NOTCH * 4.0,
                    },
                    _ => 0.0,
                })
                .sum::<f32>(),
            i.key_down(egui::Key::Space),
            i.pointer.secondary_down(),
            i.modifiers,
        )
    });
    let hover = response.hover_pos();
    if let Some(pos) = hover {
        // accumulate so touchpads (many tiny deltas) don't zoom too fast
        app.view.wheel += scroll;
        while app.view.wheel.abs() >= WHEEL_NOTCH {
            let dir = app.view.wheel.signum();
            app.view.step(viewport, pos, dir as i32);
            app.view.wheel -= dir * WHEEL_NOTCH;
        }
    }
    let panning = response.dragged_by(PointerButton::Middle)
        || (response.dragged_by(PointerButton::Primary) && (space || app.tool == Tool::Pan));
    if panning {
        app.view.pan += response.drag_delta();
    }

    let canvas = app.view.canvas_rect(viewport, w, h);
    let to_px = |p: Pos2| -> Point {
        let v = (p - canvas.min) / app.view.zoom;
        (v.x.floor() as i32, v.y.floor() as i32)
    };
    // where the pointer really is (tiled copies included), and the canvas
    // pixel that means
    let raw_hover = hover.map(to_px);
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
    match (pressing, response.interact_pointer_pos()) {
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

    // --- rendering ------------------------------------------------------
    let ctx = ui.ctx().clone();
    if app.dirty || app.texture.is_none() {
        let onion = app.onion && !app.playback.playing;
        let px = crate::anim::onion_composite(&app.doc, app.frame, onion, true);
        app.image_filled.clear();
        let bytes: Vec<u8> = px.iter().flatten().copied().collect();
        let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &bytes);
        match &mut app.texture {
            Some(t) => t.set(img, TextureOptions::NEAREST),
            None => app.texture = Some(ctx.load_texture("canvas", img, TextureOptions::NEAREST)),
        }
        app.dirty = false;
    }
    let checker = app.checker.get_or_insert_with(|| {
        let a = [58, 58, 66, 255];
        let b = [74, 74, 84, 255];
        let bytes: Vec<u8> = [a, b, b, a].concat();
        ctx.load_texture(
            "checker",
            egui::ColorImage::from_rgba_unmultiplied([2, 2], &bytes),
            TextureOptions {
                wrap_mode: TextureWrapMode::Repeat,
                ..TextureOptions::NEAREST
            },
        )
    });

    painter.rect_filled(viewport, 0.0, Color32::from_gray(28));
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
        painter.image(t.id(), canvas, uv, Color32::WHITE);
    }
    if app.show_grid && app.view.zoom >= 6.0 {
        draw_grid(&painter, viewport, canvas, app.view.zoom, w, h);
    }
    painter.rect_stroke(
        canvas,
        0.0,
        Stroke::new(1.0, Color32::from_gray(90)),
        StrokeKind::Outside,
    );

    // mirror axes
    if app.opts.mirror != Mirror::Off && app.tool.uses_brush() {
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
    }

    // selection marquee
    if let Some(sel) = &app.selection {
        draw_marquee(&painter, canvas, app.view.zoom, sel, ui.input(|i| i.time));
        ctx.request_repaint_after(std::time::Duration::from_millis(80));
    }
    // the lasso being drawn
    if let Some(crate::edit::Gesture::Lasso { points, .. }) = &app.gesture {
        let at = |p: &Point| {
            canvas.min + (Vec2::new(p.0 as f32, p.1 as f32) + Vec2::splat(0.5)) * app.view.zoom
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
    if let (Some(p), true) = (brush_at, app.tool.uses_brush() && !space) {
        let s = app.opts.brush.max(1) as i32;
        let off = (s - 1) / 2;
        let min = canvas.min + Vec2::new((p.0 - off) as f32, (p.1 - off) as f32) * app.view.zoom;
        let r = Rect::from_min_size(min, Vec2::splat(s as f32 * app.view.zoom));
        painter.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::WHITE), StrokeKind::Inside);
        painter.rect_stroke(
            r.expand(1.0),
            0.0,
            Stroke::new(1.0, Color32::BLACK),
            StrokeKind::Inside,
        );
    }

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
fn draw_marquee(painter: &Painter, canvas: Rect, zoom: f32, sel: &Sel, time: f64) {
    if sel.mask.is_some() {
        // any shape: each pixel edge, alternating black and white in
        // steps that march along with time
        let phase = (time * 6.0) as i32;
        let at = |p: Point| canvas.min + Vec2::new(p.0 as f32, p.1 as f32) * zoom;
        for (a, b) in sel.outline() {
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

fn draw_grid(painter: &Painter, viewport: Rect, canvas: Rect, zoom: f32, w: u32, h: u32) {
    let stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 0, 0, 60));
    let clip = viewport.intersect(canvas);
    let x0 = ((clip.left() - canvas.left()) / zoom).floor().max(1.0) as u32;
    let x1 = (((clip.right() - canvas.left()) / zoom).ceil() as u32).min(w);
    for x in x0..x1 {
        let sx = canvas.left() + x as f32 * zoom;
        painter.line_segment(
            [Pos2::new(sx, clip.top()), Pos2::new(sx, clip.bottom())],
            stroke,
        );
    }
    let y0 = ((clip.top() - canvas.top()) / zoom).floor().max(1.0) as u32;
    let y1 = (((clip.bottom() - canvas.top()) / zoom).ceil() as u32).min(h);
    for y in y0..y1 {
        let sy = canvas.top() + y as f32 * zoom;
        painter.line_segment(
            [Pos2::new(clip.left(), sy), Pos2::new(clip.right(), sy)],
            stroke,
        );
    }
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
