//! The slice tool, its panel, and slices drawn over the canvas.

use crate::app::App;
use crate::edit::Gesture;
use crate::history::Edit;
use crate::i18n::tr;
use crate::raster::Point;
use crate::slices::{Point as Pivot, Rect, Slice};
use crate::tools::Tool;
use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Stroke, StrokeKind, Ui, Vec2};

impl App {
    /// The picked slice, if it still exists.
    pub fn current_slice(&self) -> Option<usize> {
        self.slice.filter(|i| *i < self.doc.slices.len())
    }

    /// Press with the slice tool: on a slice, pick it and start moving it
    /// (or resizing, from its bottom-right corner pixel); elsewhere, start
    /// drawing a new one.
    pub fn press_slice(&mut self, p: Point) {
        let before = self.doc.slices.clone();
        let hit = self
            .current_slice()
            .filter(|i| self.doc.slices[*i].bounds.contains(p))
            .or_else(|| self.doc.slice_at(p));
        self.slice = hit;
        let (orig, resize) = match hit {
            Some(i) => {
                let b = self.doc.slices[i].bounds;
                let corner = (b.x + b.w as i32 - 1, b.y + b.h as i32 - 1);
                (b, p == corner && b.w * b.h > 1)
            }
            None => (Rect::default(), false),
        };
        self.gesture = Some(Gesture::Slice {
            index: hit,
            start: p,
            end: p,
            orig,
            resize,
            before,
        });
    }

    pub fn drag_slice(&mut self, g: Gesture, p: Point) -> Gesture {
        let Gesture::Slice {
            index,
            start,
            orig,
            resize,
            before,
            ..
        } = g
        else {
            return g;
        };
        if let Some(i) = index {
            let (dx, dy) = (p.0 - start.0, p.1 - start.1);
            let s = &mut self.doc.slices[i];
            if resize {
                s.bounds.w = (orig.w as i32 + dx).max(1) as u32;
                s.bounds.h = (orig.h as i32 + dy).max(1) as u32;
                s.clamp();
            } else {
                s.bounds.x = orig.x + dx;
                s.bounds.y = orig.y + dy;
            }
        }
        Gesture::Slice {
            index,
            start,
            end: p,
            orig,
            resize,
            before,
        }
    }

    pub fn release_slice(&mut self, g: Gesture) {
        let Gesture::Slice {
            index,
            start,
            end,
            before,
            ..
        } = g
        else {
            return;
        };
        if index.is_none() && start != end {
            let name = self.doc.fresh_slice_name();
            let colour = self.doc.next_slice_colour();
            self.doc
                .slices
                .push(Slice::new(name, Rect::spanning(start, end), colour));
            self.slice = Some(self.doc.slices.len() - 1);
        }
        self.record_slices(before, None);
    }

    /// Put a slice change on the undo history (if anything changed).
    fn record_slices(&mut self, before: Vec<Slice>, merge: Option<usize>) {
        if before != self.doc.slices {
            self.history.push(
                Edit::Slices {
                    before,
                    after: self.doc.slices.clone(),
                    merge,
                },
                &self.doc,
            );
            self.mark_modified();
        }
    }

    /// Write every slice of the current frame as its own PNG: into a
    /// folder (named after the document and the slice), or as downloads.
    pub fn export_slices(&mut self, scale: u32) {
        self.commit_floating();
        if self.doc.slices.is_empty() {
            return self.notify(tr("There are no slices: draw some with the slice tool"));
        }
        let dir = if crate::platform::WEB {
            None
        } else {
            match crate::platform::FileDialog::new()
                .set_title("Export slices into…")
                .pick_folder()
            {
                Some(d) => Some(d),
                None => return,
            }
        };
        let mut done = 0;
        let (doc, scale) = crate::upscale::prepare(&self.doc, scale, self.export_smooth);
        let doc = doc.into_owned();
        for s in &doc.slices {
            let name = format!("{}-{}.png", self.name, crate::cli::slug(&s.name));
            let result =
                crate::io::slice_png_bytes(&doc, self.frame, s, scale).and_then(|b| match &dir {
                    Some(d) => std::fs::write(d.join(&name), b).map_err(|e| e.to_string()),
                    None => crate::platform::download(&name, &b),
                });
            if let Err(e) = result {
                return self.notify(crate::i18n::trf(
                    "Export failed: {name}: {error}",
                    &[("name", &name), ("error", &e)],
                ));
            }
            done += 1;
        }
        self.notify(match dir {
            Some(d) => format!(
                "Exported {done} slice{} to {}",
                if done == 1 { "" } else { "s" },
                d.display()
            ),
            None => format!(
                "Downloaded {done} slice{}",
                if done == 1 { "" } else { "s" }
            ),
        });
    }

    pub fn delete_slice(&mut self, i: usize) {
        if i < self.doc.slices.len() {
            let before = self.doc.slices.clone();
            self.doc.slices.remove(i);
            self.slice = None;
            self.record_slices(before, None);
        }
    }

    /// The slice tool's options: every slice, and the picked one's details.
    pub fn slice_panel(&mut self, ui: &mut Ui) {
        ui.weak(tr("Drag to make a slice. Drag one to\n\
             move it, from its bottom-right\n\
             pixel to resize it. Del removes it."));
        if self.doc.slices.is_empty() {
            return;
        }
        ui.add_space(4.0);
        let mut pick = None;
        egui::ScrollArea::vertical()
            .id_salt("slices")
            .max_height(110.0)
            .show(ui, |ui| {
                for (i, s) in self.doc.slices.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let [r, g, b, _] = s.colour;
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(rect, 2.0, Color32::from_rgb(r, g, b));
                        if ui
                            .selectable_label(self.slice == Some(i), &s.name)
                            .clicked()
                        {
                            pick = Some(i);
                        }
                    });
                }
            });
        if pick.is_some() {
            self.slice = pick;
        }
        let Some(i) = self.current_slice() else {
            return;
        };
        ui.separator();
        let mut s = self.doc.slices[i].clone();
        ui.horizontal(|ui| {
            ui.label(tr("Name"));
            ui.add(egui::TextEdit::singleline(&mut s.name).desired_width(110.0));
            let mut c = Color32::from_rgba_unmultiplied(s.colour[0], s.colour[1], s.colour[2], 255);
            if ui.color_edit_button_srgba(&mut c).changed() {
                s.colour = [c.r(), c.g(), c.b(), 255];
            }
        });
        let rect_fields = |ui: &mut Ui, r: &mut Rect, min_xy: i32| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::DragValue::new(&mut r.x)
                        .prefix("x ")
                        .range(min_xy..=i32::MAX),
                );
                ui.add(
                    egui::DragValue::new(&mut r.y)
                        .prefix("y ")
                        .range(min_xy..=i32::MAX),
                );
            });
            ui.horizontal(|ui| {
                ui.add(
                    egui::DragValue::new(&mut r.w)
                        .prefix("w ")
                        .range(1..=u32::MAX),
                );
                ui.add(
                    egui::DragValue::new(&mut r.h)
                        .prefix("h ")
                        .range(1..=u32::MAX),
                );
            });
        };
        rect_fields(ui, &mut s.bounds, i32::MIN);
        let mut nine = s.centre.is_some();
        if ui
            .checkbox(&mut nine, tr("9-slice centre"))
            .on_hover_text(tr("The part that stretches; the corners keep their size"))
            .changed()
        {
            s.centre = nine.then(|| s.default_centre());
        }
        if let Some(c) = &mut s.centre {
            rect_fields(ui, c, 0);
        }
        let mut pivot = s.pivot.is_some();
        if ui
            .checkbox(&mut pivot, tr("Pivot"))
            .on_hover_text(tr(
                "The point the sprite is placed and turned by, from the slice's corner",
            ))
            .changed()
        {
            s.pivot = pivot.then_some(Pivot {
                x: s.bounds.w as i32 / 2,
                y: s.bounds.h as i32 / 2,
            });
        }
        if let Some(p) = &mut s.pivot {
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut p.x).prefix("x "));
                ui.add(egui::DragValue::new(&mut p.y).prefix("y "));
            });
        }
        s.clamp();
        if s.name.trim().is_empty() {
            s.name = self.doc.slices[i].name.clone();
        }
        if s != self.doc.slices[i] {
            let before = self.doc.slices.clone();
            self.doc.slices[i] = s;
            self.record_slices(before, Some(i));
        }
        if ui.button(tr("Delete slice")).clicked() {
            self.delete_slice(i);
        }
    }
}

/// Slices over the canvas: outlines with their names, and for the picked
/// one its 9-slice centre and pivot.
pub fn draw_slices(app: &App, painter: &Painter, canvas: egui::Rect) {
    let tool = app.tool == Tool::Slice;
    if !(tool || app.show_slices) {
        return;
    }
    let z = app.view.cell();
    let screen = |r: Rect| {
        egui::Rect::from_min_size(
            canvas.min + Vec2::new(r.x as f32, r.y as f32) * z,
            Vec2::new(r.w as f32, r.h as f32) * z,
        )
    };
    let picked = app.current_slice().filter(|_| tool);
    for (i, s) in app.doc.slices.iter().enumerate() {
        let [r, g, b, _] = s.colour;
        let colour = Color32::from_rgb(r, g, b);
        let area = screen(s.bounds);
        let width = if picked == Some(i) { 2.0 } else { 1.0 };
        painter.rect_stroke(
            area,
            0.0,
            Stroke::new(width + 1.0, Color32::from_black_alpha(140)),
            StrokeKind::Outside,
        );
        painter.rect_stroke(area, 0.0, Stroke::new(width, colour), StrokeKind::Outside);
        if tool || z.min_elem() >= 4.0 {
            let pos = area.left_top() + Vec2::new(0.0, -2.0);
            let font = FontId::proportional(11.0);
            let galley = painter.layout_no_wrap(s.name.clone(), font.clone(), Color32::WHITE);
            let bg =
                egui::Rect::from_min_size(pos - Vec2::new(0.0, galley.size().y), galley.size())
                    .expand2(Vec2::new(3.0, 1.0));
            painter.rect_filled(bg, 2.0, colour.gamma_multiply(0.85));
            painter.text(pos, Align2::LEFT_BOTTOM, &s.name, font, Color32::WHITE);
        }
        if picked != Some(i) {
            continue;
        }
        if let Some(c) = s.centre {
            let inner = screen(Rect::new(s.bounds.x + c.x, s.bounds.y + c.y, c.w, c.h));
            let dash = Stroke::new(1.0, Color32::from_white_alpha(200));
            for x in [inner.left(), inner.right()] {
                painter.extend(egui::Shape::dashed_line(
                    &[Pos2::new(x, area.top()), Pos2::new(x, area.bottom())],
                    dash,
                    4.0,
                    3.0,
                ));
            }
            for y in [inner.top(), inner.bottom()] {
                painter.extend(egui::Shape::dashed_line(
                    &[Pos2::new(area.left(), y), Pos2::new(area.right(), y)],
                    dash,
                    4.0,
                    3.0,
                ));
            }
        }
        if let Some(p) = s.pivot {
            let c = canvas.min
                + (Vec2::new((s.bounds.x + p.x) as f32, (s.bounds.y + p.y) as f32)
                    + Vec2::splat(0.5))
                    * z;
            for (stroke, len) in [
                (Stroke::new(3.0, Color32::BLACK), 7.0),
                (Stroke::new(1.0, Color32::WHITE), 6.0),
            ] {
                painter.line_segment([c - Vec2::new(len, 0.0), c + Vec2::new(len, 0.0)], stroke);
                painter.line_segment([c - Vec2::new(0.0, len), c + Vec2::new(0.0, len)], stroke);
            }
        }
        // the resize handle
        let corner = screen(Rect::new(
            s.bounds.x + s.bounds.w as i32 - 1,
            s.bounds.y + s.bounds.h as i32 - 1,
            1,
            1,
        ));
        painter.rect_filled(
            corner.shrink((corner.width() / 2.0 - 3.0).max(0.0)),
            1.0,
            colour,
        );
    }
    if let Some(Gesture::Slice {
        index: None,
        start,
        end,
        ..
    }) = &app.gesture
    {
        if start != end {
            let r = screen(Rect::spanning(*start, *end));
            painter.rect_stroke(
                r,
                0.0,
                Stroke::new(1.0, Color32::WHITE),
                StrokeKind::Outside,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::app::App;
    use crate::document::Document;
    use crate::slices::Rect;
    use crate::tools::Tool;
    use eframe::egui::Modifiers;

    fn drag(a: &mut App, from: (i32, i32), to: (i32, i32)) {
        a.press(from, false, Modifiers::NONE);
        a.drag(to, Modifiers::NONE);
        a.release();
    }

    #[test]
    fn draw_move_resize_and_undo_slices() {
        let mut a = App::with_document(Document::new(16, 16));
        a.tool = Tool::Slice;
        drag(&mut a, (6, 5), (2, 1));
        assert_eq!(a.doc.slices.len(), 1);
        assert_eq!(a.doc.slices[0].bounds, Rect::new(2, 1, 5, 5));
        assert_eq!(a.slice, Some(0));
        drag(&mut a, (3, 3), (5, 4)); // move
        assert_eq!(a.doc.slices[0].bounds, Rect::new(4, 2, 5, 5));
        drag(&mut a, (8, 6), (10, 6)); // bottom-right pixel: resize
        assert_eq!(a.doc.slices[0].bounds, Rect::new(4, 2, 7, 5));
        a.press((14, 14), false, Modifiers::NONE); // a click on nothing
        a.release();
        assert_eq!((a.doc.slices.len(), a.slice), (1, None));
        assert!(a.history.undo(&mut a.doc));
        assert_eq!(a.doc.slices[0].bounds, Rect::new(4, 2, 5, 5));
        assert!(a.history.undo(&mut a.doc));
        assert!(a.history.undo(&mut a.doc));
        assert!(a.doc.slices.is_empty());
    }

    #[test]
    fn panel_edits_join_into_one_step() {
        use crate::history::Edit;
        let mut a = App::with_document(Document::new(8, 8));
        a.tool = Tool::Slice;
        drag(&mut a, (0, 0), (3, 3));
        for w in 5..8 {
            let before = a.doc.slices.clone();
            a.doc.slices[0].bounds.w = w;
            a.history.push(
                Edit::Slices {
                    before,
                    after: a.doc.slices.clone(),
                    merge: Some(0),
                },
                &a.doc,
            );
        }
        assert!(a.history.undo(&mut a.doc));
        assert_eq!(a.doc.slices[0].bounds.w, 4, "the three edits undo together");
        assert!(a.history.undo(&mut a.doc));
        assert!(a.doc.slices.is_empty());
    }
}
