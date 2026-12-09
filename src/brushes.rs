//! Brush options: the shape, size and angle, and custom brushes cut from
//! the canvas.

use crate::app::App;
use crate::i18n::tr;
use crate::tools::{BrushShape, CustomBrush};
use eframe::egui::{self, Color32, Ui, Vec2};

/// The biggest custom brush, in pixels across.
pub const MAX_CUSTOM: u32 = 256;

impl App {
    /// Make the selection (or the floating pixels) the brush, and pick
    /// the pencil to paint with it.
    pub fn brush_from_selection(&mut self) {
        let (pixels, w, h) = match (&self.floating, &self.selection) {
            (Some(f), _) => (f.pixels.clone(), f.w, f.h),
            (None, Some(sel)) => {
                let px = if self.doc.layers[self.layer].group {
                    // a group has no pixels: take what's seen
                    let mut d = self.doc.clone();
                    let flat = d.composite(self.frame);
                    let l = 0;
                    d.buffer_mut(self.frame, l).copy_from_slice(&flat);
                    crate::selection::copy(&d, self.frame, l, sel)
                } else {
                    crate::selection::copy(&self.doc, self.frame, self.layer, sel)
                };
                (px, sel.w, sel.h)
            }
            (None, None) => return self.notify(tr("Select some pixels to make a brush from")),
        };
        let (w, h) = (w as u32, h as u32);
        if w > MAX_CUSTOM || h > MAX_CUSTOM {
            return self.notify(crate::i18n::trf(
                "A brush can be at most {max}×{max}",
                &[("max", &MAX_CUSTOM)],
            ));
        }
        if pixels.iter().all(|p| p[3] == 0) {
            return self.notify(tr(
                "The selection is empty: there's nothing to make a brush from",
            ));
        }
        self.commit_floating();
        self.opts.custom_brush = Some(CustomBrush { w, h, pixels });
        self.deselect();
        self.set_tool(crate::tools::Tool::Pencil);
        self.notify(crate::i18n::trf("New {w}×{h} brush: left click paints its colours, right click its shape in the secondary colour", &[("w", &w), ("h", &h)]));
    }

    /// Size, shape and angle; or the custom brush, with a way back.
    pub fn brush_options(&mut self, ui: &mut Ui) {
        if let Some(b) = &self.opts.custom_brush {
            let (w, h) = (b.w, b.h);
            ui.horizontal(|ui| {
                // a little picture of it
                let scale = (40.0 / w.max(h) as f32).clamp(1.0, 8.0);
                let (rect, _) = ui.allocate_exact_size(
                    Vec2::new(w as f32, h as f32) * scale,
                    egui::Sense::hover(),
                );
                ui.painter().rect_filled(rect, 0.0, Color32::from_gray(60));
                for y in 0..h {
                    for x in 0..w {
                        let c = b.pixels[(y * w + x) as usize];
                        if c[3] != 0 {
                            let r = egui::Rect::from_min_size(
                                rect.min + Vec2::new(x as f32, y as f32) * scale,
                                Vec2::splat(scale),
                            );
                            ui.painter().rect_filled(
                                r,
                                0.0,
                                Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]),
                            );
                        }
                    }
                }
                ui.label(crate::i18n::trf(
                    "Custom brush {w}×{h}",
                    &[("w", &w), ("h", &h)],
                ));
            });
            if ui
                .button(tr("Back to a shape brush"))
                .on_hover_text(tr("Forget the custom brush"))
                .clicked()
            {
                self.opts.custom_brush = None;
            }
            return;
        }
        ui.add(
            egui::Slider::new(&mut self.opts.brush, 1..=crate::tools::MAX_BRUSH)
                .text(tr("size  [ ]")),
        );
        ui.horizontal(|ui| {
            ui.label(tr("Shape"));
            for s in BrushShape::ALL {
                ui.selectable_value(&mut self.opts.brush_shape, s, s.label());
            }
        });
        if self.opts.brush_shape == BrushShape::Line {
            ui.add(
                egui::Slider::new(&mut self.opts.brush_angle, 0..=179)
                    .text("angle")
                    .suffix("°"),
            );
        }
        ui.weak(tr("Ctrl+B: a brush from the selection"));
    }
}

#[cfg(test)]
mod tests {
    use crate::app::App;
    use crate::document::Document;
    use crate::raster::brush_offsets;
    use crate::tools::{BrushShape, Ink, Tool};
    use eframe::egui::Modifiers;

    #[test]
    fn shapes() {
        let mut sq = brush_offsets(BrushShape::Square, 3, 0);
        sq.sort();
        assert_eq!(sq.len(), 9);
        let circle = brush_offsets(BrushShape::Circle, 5, 0);
        assert_eq!(circle.len(), 21, "a 5-pixel circle has its corners cut");
        assert!(!circle.contains(&(-2, -2)) && circle.contains(&(0, -2)));
        assert_eq!(brush_offsets(BrushShape::Circle, 1, 0), vec![(0, 0)]);
        let flat = brush_offsets(BrushShape::Line, 5, 0);
        assert_eq!(flat.len(), 5);
        assert!(flat.iter().all(|p| p.1 == 0));
        let diagonal = brush_offsets(BrushShape::Line, 5, 45);
        assert!(diagonal.contains(&(2, -2)) && diagonal.contains(&(-2, 2)));
        let upright = brush_offsets(BrushShape::Line, 3, 90);
        assert!(upright.iter().all(|p| p.0 == 0));
    }

    #[test]
    fn inks() {
        let (red, half_blue, clear) = ([255, 0, 0, 255], [0, 0, 255, 128], [0, 0, 0, 0]);
        assert_eq!(Ink::Simple.apply(red, half_blue), half_blue);
        let mixed = Ink::Blend.apply(red, half_blue);
        assert_eq!(mixed[3], 255);
        assert!(mixed[0] > 100 && mixed[2] > 100, "{mixed:?}");
        assert_eq!(
            Ink::LockAlpha.apply(clear, red),
            clear,
            "nothing there: nothing painted"
        );
        assert_eq!(Ink::LockAlpha.apply([9, 9, 9, 100], red), [255, 0, 0, 100]);
        assert_eq!(
            Ink::Behind.apply(red, half_blue),
            red,
            "solid art stays in front"
        );
        assert_eq!(Ink::Behind.apply(clear, red), red);
    }

    #[test]
    fn custom_brush_paints_its_colours() {
        let mut a = App::with_document(Document::new(8, 8));
        a.doc.buffer_mut(0, 0)[0] = [1, 2, 3, 255];
        a.doc.buffer_mut(0, 0)[1] = [4, 5, 6, 255];
        a.selection = Some(crate::selection::Sel::rect(0, 0, 2, 1));
        a.brush_from_selection();
        let b = a.opts.custom_brush.clone().expect("made");
        assert_eq!((b.w, b.h, a.tool), (2, 1, Tool::Pencil));
        a.press((4, 4), false, Modifiers::NONE);
        a.release();
        // a 2-wide brush is centred on its left pixel
        assert_eq!(a.doc.buffer(0, 0)[4 * 8 + 4], [1, 2, 3, 255]);
        assert_eq!(a.doc.buffer(0, 0)[4 * 8 + 5], [4, 5, 6, 255]);
        a.secondary = [7, 7, 7, 255];
        a.press((4, 6), true, Modifiers::NONE);
        a.release();
        assert_eq!(
            a.doc.buffer(0, 0)[6 * 8 + 5],
            [7, 7, 7, 255],
            "right click: its shape"
        );
    }

    #[test]
    fn a_nib_leaves_no_gaps() {
        let mut a = App::with_document(Document::new(20, 20));
        a.opts.brush = 5;
        a.opts.brush_shape = BrushShape::Line;
        a.opts.brush_angle = 45;
        a.press((5, 5), false, Modifiers::NONE);
        a.drag((14, 14), Modifiers::NONE);
        a.release();
        // across the band, every pixel between its edges is painted
        let buf = a.doc.buffer(0, 0);
        for y in 7..13 {
            let row: Vec<bool> = (0..20).map(|x| buf[y * 20 + x][3] != 0).collect();
            let first = row.iter().position(|&b| b).unwrap();
            let last = row.iter().rposition(|&b| b).unwrap();
            assert!(
                row[first..=last].iter().all(|&b| b),
                "gap in row {y}: {row:?}"
            );
        }
    }

    #[test]
    fn lock_alpha_pencil_stays_inside_the_art() {
        let mut a = App::with_document(Document::new(4, 1));
        a.doc.buffer_mut(0, 0)[1] = [9, 9, 9, 255];
        a.opts.ink = Ink::LockAlpha;
        a.primary = [200, 0, 0, 255];
        a.press((0, 0), false, Modifiers::NONE);
        a.drag((3, 0), Modifiers::NONE);
        a.release();
        let row = a.doc.buffer(0, 0);
        assert_eq!(row[1], [200, 0, 0, 255]);
        assert_eq!(row[0][3] + row[2][3] + row[3][3], 0);
    }
}
