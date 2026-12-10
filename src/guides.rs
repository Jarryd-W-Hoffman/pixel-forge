//! Rulers, guides, the custom grid's settings and the pixel shape.

use crate::i18n::tr;
use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, RichText, Stroke, Vec2};

use crate::aids::{Grid, Guide};
use crate::app::App;
use crate::dialogs::Choice;

/// How thick the rulers are, in points.
pub const RULER: f32 = 18.0;

const GUIDE: Color32 = Color32::from_rgb(60, 200, 230);

/// A guide being dragged out of a ruler, or moved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GuideDrag {
    /// The guide being moved, or `None` for a new one.
    pub index: Option<usize>,
    pub vertical: bool,
    /// Where it is now, in canvas pixels.
    pub at: i32,
    /// Over a ruler or off the canvas: letting go removes it.
    pub away: bool,
}

fn bands(viewport: Rect) -> (Rect, Rect) {
    let top = Rect::from_min_size(viewport.min, Vec2::new(viewport.width(), RULER));
    let left = Rect::from_min_size(viewport.min, Vec2::new(RULER, viewport.height()));
    (top, left)
}

impl App {
    pub fn set_guides(&mut self, guides: Vec<Guide>) {
        if guides != self.doc.aids.guides {
            self.structural(|d| d.aids.guides = guides);
        }
    }

    pub fn set_grid(&mut self, grid: Grid) {
        if grid != self.doc.aids.grid {
            self.structural(|d| d.aids.grid = grid);
        }
        self.show_custom_grid = true;
    }

    pub fn set_pixel_ratio(&mut self, ratio: (u8, u8)) {
        if ratio != self.doc.aids.pixel_ratio {
            self.structural(|d| d.aids.pixel_ratio = ratio);
            self.view.fit_pending = true;
        }
    }
}

/// Ruler and guide dragging. Returns whether the pointer is busy with
/// them, so the tools leave it alone.
pub fn guide_input(
    app: &mut App,
    ui: &egui::Ui,
    response: &egui::Response,
    viewport: Rect,
    canvas: Rect,
) -> bool {
    if !app.show_rulers {
        app.guide_drag = None;
        return false;
    }
    let (top, left) = bands(viewport);
    let cell = app.view.cell();
    let pos = response.interact_pointer_pos().or(response.hover_pos());
    let down = response.is_pointer_button_down_on();
    let to_line = |p: Pos2, vertical: bool| {
        let v = (p - canvas.min) / cell;
        (if vertical { v.x } else { v.y }).round() as i32
    };
    let (w, h) = (app.doc.width as i32, app.doc.height as i32);
    match (app.guide_drag, pos) {
        (None, Some(p)) if down && app.gesture.is_none() => {
            let in_top = top.contains(p);
            if !(in_top || left.contains(p)) {
                return false;
            }
            // grab a guide's mark on the ruler, or pull out a new one:
            // the top ruler holds vertical guides' marks and makes
            // horizontal guides, and the other way round
            let mark = |g: &Guide| {
                if g.vertical {
                    canvas.min.x + g.at as f32 * cell.x
                } else {
                    canvas.min.y + g.at as f32 * cell.y
                }
            };
            let grabbed = app.doc.aids.guides.iter().position(|g| {
                g.vertical == in_top && (mark(g) - if in_top { p.x } else { p.y }).abs() <= 5.0
            });
            app.guide_drag = Some(match grabbed {
                Some(i) => GuideDrag {
                    index: Some(i),
                    vertical: in_top,
                    at: app.doc.aids.guides[i].at,
                    away: false,
                },
                None => GuideDrag {
                    index: None,
                    vertical: !in_top,
                    at: to_line(p, !in_top),
                    away: true,
                },
            });
            true
        }
        (Some(mut d), Some(p)) if down => {
            d.at = to_line(p, d.vertical);
            let max = if d.vertical { w } else { h };
            d.away = top.contains(p) || left.contains(p) || d.at < 0 || d.at > max;
            app.guide_drag = Some(d);
            true
        }
        (Some(d), _) => {
            // let go
            app.guide_drag = None;
            let mut guides = app.doc.aids.guides.clone();
            if let Some(i) = d.index {
                guides.remove(i);
            }
            if !d.away {
                let g = Guide {
                    vertical: d.vertical,
                    at: d.at,
                };
                if !guides.contains(&g) {
                    guides.push(g);
                }
            }
            app.set_guides(guides);
            let _ = ui;
            true
        }
        _ => false,
    }
}

/// Pick a tick spacing (in canvas pixels) so labels are at least `min`
/// points apart.
fn tick_step(cell: f32, min: f32) -> i32 {
    for step in [1, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 2000] {
        if step as f32 * cell >= min {
            return step;
        }
    }
    5000
}

/// Draw the guides, and the rulers when shown.
pub fn draw_guides(app: &App, painter: &Painter, viewport: Rect, canvas: Rect) {
    let cell = app.view.cell();
    let dragging = app.guide_drag;
    let moved = dragging.and_then(|d| d.index);
    let line = |g: Guide, stroke: Stroke| {
        if g.vertical {
            let x = canvas.min.x + g.at as f32 * cell.x;
            painter.line_segment(
                [
                    Pos2::new(x, viewport.top()),
                    Pos2::new(x, viewport.bottom()),
                ],
                stroke,
            );
        } else {
            let y = canvas.min.y + g.at as f32 * cell.y;
            painter.line_segment(
                [
                    Pos2::new(viewport.left(), y),
                    Pos2::new(viewport.right(), y),
                ],
                stroke,
            );
        }
    };
    for (i, g) in app.doc.aids.guides.iter().enumerate() {
        if Some(i) != moved {
            line(*g, Stroke::new(1.0, GUIDE));
        }
    }
    if let Some(d) = dragging {
        let colour = if d.away {
            GUIDE.gamma_multiply(0.4)
        } else {
            GUIDE
        };
        line(
            Guide {
                vertical: d.vertical,
                at: d.at,
            },
            Stroke::new(1.0, colour),
        );
    }
    if !app.show_rulers {
        return;
    }
    let (top, left) = bands(viewport);
    let bg = Color32::from_gray(38);
    let fg = Color32::from_gray(150);
    painter.rect_filled(top, 0.0, bg);
    painter.rect_filled(left, 0.0, bg);
    let font = FontId::monospace(9.0);
    // top: x
    let step = tick_step(cell.x, 40.0);
    let minor = (step / 5).max(1);
    let first =
        (((top.left() + RULER - canvas.min.x) / cell.x).floor() as i32).div_euclid(minor) * minor;
    let last = ((top.right() - canvas.min.x) / cell.x).ceil() as i32;
    for x in (first..=last).filter(|x| x % minor == 0) {
        let sx = canvas.min.x + x as f32 * cell.x;
        if sx < top.left() + RULER {
            continue;
        }
        let major = x % step == 0;
        let len = if major { RULER } else { RULER * 0.3 };
        painter.line_segment(
            [
                Pos2::new(sx, top.bottom() - len),
                Pos2::new(sx, top.bottom()),
            ],
            Stroke::new(1.0, fg),
        );
        if major {
            painter.text(
                Pos2::new(sx + 2.0, top.top() + 1.0),
                Align2::LEFT_TOP,
                x.to_string(),
                font.clone(),
                fg,
            );
        }
    }
    // left: y
    let step = tick_step(cell.y, 40.0);
    let minor = (step / 5).max(1);
    let first =
        (((left.top() + RULER - canvas.min.y) / cell.y).floor() as i32).div_euclid(minor) * minor;
    let last = ((left.bottom() - canvas.min.y) / cell.y).ceil() as i32;
    for y in (first..=last).filter(|y| y % minor == 0) {
        let sy = canvas.min.y + y as f32 * cell.y;
        if sy < left.top() + RULER {
            continue;
        }
        let major = y % step == 0;
        let len = if major { RULER } else { RULER * 0.3 };
        painter.line_segment(
            [
                Pos2::new(left.right() - len, sy),
                Pos2::new(left.right(), sy),
            ],
            Stroke::new(1.0, fg),
        );
        if major {
            painter.text(
                Pos2::new(left.left() + 1.0, sy + 2.0),
                Align2::LEFT_TOP,
                y.to_string(),
                font.clone(),
                fg,
            );
        }
    }
    // where the pointer is
    if let Some(p) = app.hover_px {
        let hl = Color32::from_rgb(240, 200, 120);
        let sx = canvas.min.x + (p.0 as f32 + 0.5) * cell.x;
        let sy = canvas.min.y + (p.1 as f32 + 0.5) * cell.y;
        painter.line_segment(
            [Pos2::new(sx, top.top()), Pos2::new(sx, top.bottom())],
            Stroke::new(1.0, hl),
        );
        painter.line_segment(
            [Pos2::new(left.left(), sy), Pos2::new(left.right(), sy)],
            Stroke::new(1.0, hl),
        );
    }
    // guide marks
    for g in &app.doc.aids.guides {
        if g.vertical {
            let x = canvas.min.x + g.at as f32 * cell.x;
            if x > top.left() + RULER {
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        Pos2::new(x - 4.0, top.top()),
                        Pos2::new(x + 4.0, top.top()),
                        Pos2::new(x, top.top() + 6.0),
                    ],
                    GUIDE,
                    Stroke::NONE,
                ));
            }
        } else {
            let y = canvas.min.y + g.at as f32 * cell.y;
            if y > left.top() + RULER {
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        Pos2::new(left.left(), y - 4.0),
                        Pos2::new(left.left(), y + 4.0),
                        Pos2::new(left.left() + 6.0, y),
                    ],
                    GUIDE,
                    Stroke::NONE,
                ));
            }
        }
    }
    painter.rect_filled(
        Rect::from_min_size(viewport.min, Vec2::splat(RULER)),
        0.0,
        bg,
    );
}

/// The custom grid over the canvas.
pub fn draw_custom_grid(app: &App, painter: &Painter, viewport: Rect, canvas: Rect) {
    if !app.show_custom_grid {
        return;
    }
    let g = app.doc.aids.grid;
    let cell = app.view.cell();
    if (g.w as f32 * cell.x) < 4.0 || (g.h as f32 * cell.y) < 4.0 {
        return;
    }
    let stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(120, 150, 255, 150));
    if app.doc.aids.iso {
        draw_iso_grid(app, painter, viewport, canvas, stroke);
        return;
    }
    crate::canvas::draw_grid_lines(
        painter,
        viewport,
        canvas,
        cell,
        (app.doc.width, app.doc.height),
        (g.w, g.h),
        (g.x, g.y),
        stroke,
    );
}

/// The custom grid as isometric diamonds: lines rising and falling at
/// the cell's slope (h/w), through every `w` along the grid's top line.
fn draw_iso_grid(app: &App, painter: &Painter, viewport: Rect, canvas: Rect, stroke: Stroke) {
    let g = app.doc.aids.grid;
    let cell = app.view.cell();
    let (w, h) = (g.w.max(1) as f32, g.h.max(1) as f32);
    let (dw, dh) = (app.doc.width as f32, app.doc.height as f32);
    let painter = painter.with_clip_rect(viewport.intersect(canvas));
    let to_screen = |x: f32, y: f32| canvas.min + Vec2::new(x * cell.x, y * cell.y);
    // y = oy ± (x − ox − k·w)·h/w: the lines cross the top edge (y = 0)
    // anywhere from −dh·w/h to dw + dh·w/h
    let reach = dh * w / h;
    let first = ((-reach - g.x as f32) / w).floor() as i32 - 1;
    let last = ((dw + reach - g.x as f32) / w).ceil() as i32 + 1;
    for k in first..=last {
        let x0 = g.x as f32 + k as f32 * w;
        for slope in [h / w, -h / w] {
            // through (x0, oy): at y = 0 and y = dh
            let at = |y: f32| x0 + (y - g.y as f32) / slope;
            painter.line_segment([to_screen(at(0.0), 0.0), to_screen(at(dh), dh)], stroke);
        }
    }
}

pub(crate) fn grid_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    g: &mut Grid,
    enter: bool,
    esc: bool,
) -> Choice {
    ui.heading(tr("Grid settings"));
    ui.add_space(6.0);
    egui::Grid::new("grid-fields")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            ui.label(tr("Cell size"));
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut g.w).range(1..=1024).suffix(" px"));
                ui.label("×");
                ui.add(egui::DragValue::new(&mut g.h).range(1..=1024).suffix(" px"));
            });
            ui.end_row();
            ui.label(tr("Offset"));
            ui.horizontal(|ui| {
                ui.add(
                    egui::DragValue::new(&mut g.x)
                        .range(-1024..=1024)
                        .prefix("x "),
                );
                ui.add(
                    egui::DragValue::new(&mut g.y)
                        .range(-1024..=1024)
                        .prefix("y "),
                );
            });
            ui.end_row();
        });
    ui.horizontal(|ui| {
        for n in [8, 16, 32] {
            if ui.small_button(format!("{n}×{n}")).clicked() {
                *g = Grid {
                    x: 0,
                    y: 0,
                    w: n,
                    h: n,
                };
            }
        }
        if let Some(t) = app.tileset() {
            let (w, h) = (t.tile_w, t.tile_h);
            if ui.small_button(tr("Tile size")).clicked() {
                *g = Grid { x: 0, y: 0, w, h };
            }
        }
    });
    let mut iso = app.doc.aids.iso;
    if ui
        .checkbox(&mut iso, tr("Isometric"))
        .on_hover_text(tr("Diamonds as wide and tall as a cell (try 32×16)"))
        .changed()
    {
        app.doc.aids.iso = iso;
        app.modified = true;
        if iso && g.w == g.h {
            g.h = (g.w / 2).max(1);
        }
    }
    ui.weak(tr("Saved with the file. Aseprite files keep it too."));
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui.button(RichText::new(tr("OK")).strong()).clicked() || enter {
            app.set_grid(*g);
            choice = Choice::Close;
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            choice = Choice::Close;
        }
    });
    choice
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Document;

    #[test]
    fn ticks_stay_readable() {
        assert_eq!(tick_step(40.0, 40.0), 1);
        assert_eq!(tick_step(8.0, 40.0), 5);
        assert_eq!(tick_step(1.0, 40.0), 50);
    }

    #[test]
    fn guides_and_ratio_undo() {
        let mut app = App::with_document(Document::new(8, 8));
        app.set_guides(vec![Guide {
            vertical: true,
            at: 4,
        }]);
        app.set_pixel_ratio((2, 1));
        app.undo();
        assert_eq!(app.doc.aids.pixel_ratio, (1, 1));
        assert_eq!(app.doc.aids.guides.len(), 1);
        app.undo();
        assert!(app.doc.aids.guides.is_empty());
    }
}
