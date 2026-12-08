//! The central canvas: view transform, rendering and pointer interaction.

use eframe::egui::{
    self, Color32, Painter, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, TextureOptions,
    TextureWrapMode, Ui, Vec2,
};

use crate::app::App;
use crate::document::{Rgba, TRANSPARENT};
use crate::history::{Edit, Patch};
use crate::raster::{self, Point};
use crate::tools::Tool;

pub const ZOOM_LEVELS: [f32; 14] = [
    1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0, 16.0, 24.0, 32.0, 48.0, 64.0, 96.0, 128.0,
];

/// Pan/zoom state. `pan` is the offset of the canvas centre from the
/// viewport centre, in screen points.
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

/// An in-progress brush stroke.
pub struct BrushStroke {
    before: Vec<Rgba>,
    last: Point,
    colour: Rgba,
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
    let (scroll, space, primary_down) = ui.input(|i| {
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
            i.pointer.primary_down(),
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
    app.hover_px = hover.map(to_px).filter(|p| app.doc.in_bounds(p.0, p.1));

    // --- drawing --------------------------------------------------------
    let pressing = response.is_pointer_button_down_on() && !panning && !space;
    if pressing && app.tool.uses_brush() {
        if let Some(pos) = response.interact_pointer_pos() {
            let p = to_px(pos);
            if app.stroke.is_none() && app.doc.layers[app.layer].locked {
                app.notify("Layer is locked");
            } else {
                let stroke = app.stroke.get_or_insert_with(|| BrushStroke {
                    before: app.doc.buffer(app.frame, app.layer).to_vec(),
                    last: p,
                    colour: match app.tool {
                        Tool::Eraser => TRANSPARENT,
                        _ if primary_down => app.primary,
                        _ => app.secondary,
                    },
                });
                let (from, colour) = (stroke.last, stroke.colour);
                stroke.last = p;
                let size = app.brush;
                let (frame, layer) = (app.frame, app.layer);
                let doc = &mut app.doc;
                let mut changed = false;
                for q in raster::line(from, p) {
                    for (x, y) in raster::stamp(q, size) {
                        if let Some(i) = doc.index(x, y) {
                            let buf = doc.buffer_mut(frame, layer);
                            changed |= buf[i] != colour;
                            buf[i] = colour;
                        }
                    }
                }
                app.dirty |= changed;
            }
        }
    } else if let Some(stroke) = app.stroke.take() {
        let after = app.doc.buffer(app.frame, app.layer);
        if let Some(patch) = Patch::diff(w, app.frame, app.layer, &stroke.before, after) {
            app.history.push(Edit::Pixels(patch));
            app.modified = true;
        }
    }

    // --- rendering ------------------------------------------------------
    let ctx = ui.ctx().clone();
    if app.dirty || app.texture.is_none() {
        let px = app.doc.composite(app.frame);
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
        painter.image(
            t.id(),
            canvas,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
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

    // brush outline preview
    if let (Some(p), true) = (app.hover_px, app.tool.uses_brush() && !space) {
        let s = app.brush.max(1) as i32;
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

    let cursor = if panning || space || app.tool == Tool::Pan {
        egui::CursorIcon::Grab
    } else if app.hover_px.is_some() {
        egui::CursorIcon::Crosshair
    } else {
        egui::CursorIcon::Default
    };
    if response.hovered() {
        ctx.set_cursor_icon(cursor);
    }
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
