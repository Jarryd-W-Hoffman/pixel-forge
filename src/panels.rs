//! The layers panel (side panel) and the frames timeline (bottom panel).

use eframe::egui::{self, Color32, RichText, Sense, Stroke, StrokeKind, TextureOptions, Ui, Vec2};

use crate::app::App;
use crate::icons;

const THUMB: f32 = 52.0;

/// A small square icon button; returns true when clicked.
fn icon_toggle(ui: &mut Ui, on: bool, bitmap: &[&str; 12], tip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
    let visuals = ui.style().interact(&resp);
    if resp.hovered() {
        ui.painter().rect_filled(rect, 3.0, visuals.weak_bg_fill);
    }
    let fg = if on {
        Color32::from_gray(230)
    } else {
        Color32::from_gray(80)
    };
    icons::paint_bitmap(ui.painter(), rect.shrink(4.0), bitmap, fg);
    resp.on_hover_text(tip).clicked()
}

impl App {
    pub fn layers_panel(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.heading("Layers");
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if ui
                .small_button("New")
                .on_hover_text("Add a layer above this one")
                .clicked()
            {
                self.add_layer();
            }
            if ui.small_button("Duplicate").clicked() {
                self.duplicate_layer();
            }
            let many = self.doc.layers.len() > 1;
            if ui
                .add_enabled(many, egui::Button::new("Delete").small())
                .clicked()
            {
                self.delete_layer();
            }
            let top = self.layer + 1 >= self.doc.layers.len();
            if ui
                .add_enabled(!top, egui::Button::new("Up").small())
                .clicked()
            {
                self.move_layer(true);
            }
            if ui
                .add_enabled(self.layer > 0, egui::Button::new("Down").small())
                .clicked()
            {
                self.move_layer(false);
            }
            if ui
                .add_enabled(self.layer > 0, egui::Button::new("Merge down").small())
                .clicked()
            {
                self.merge_down();
            }
        });
        ui.add_space(4.0);

        egui::ScrollArea::vertical()
            .max_height(220.0)
            .id_salt("layers")
            .show(ui, |ui| {
                // top of the stack first, like a pile of sheets
                for i in (0..self.doc.layers.len()).rev() {
                    self.layer_row(ui, i);
                }
            });

        let i = self.layer;
        let mut pct = (self.doc.layers[i].opacity as f32 / 2.55).round() as u8;
        ui.add_space(4.0);
        if ui
            .add(
                egui::Slider::new(&mut pct, 0..=100)
                    .suffix("%")
                    .text("opacity"),
            )
            .changed()
        {
            self.set_opacity(i, (pct as f32 * 2.55).round() as u8);
        }
    }

    fn layer_row(&mut self, ui: &mut Ui, i: usize) {
        let selected = i == self.layer;
        let frame = egui::Frame::new()
            .fill(if selected {
                ui.visuals().selection.bg_fill.gamma_multiply(0.6)
            } else {
                Color32::TRANSPARENT
            })
            .corner_radius(4.0)
            .inner_margin(2.0);
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let l = self.doc.layers[i].clone();
                if icon_toggle(ui, l.visible, &icons::EYE, "Show or hide") {
                    self.toggle_visible(i);
                }
                if icon_toggle(ui, l.locked, &icons::LOCK, "Lock or unlock") {
                    self.toggle_locked(i);
                }
                match &mut self.renaming {
                    Some((r, text)) if *r == i => {
                        let resp = ui.add(egui::TextEdit::singleline(text).desired_width(120.0));
                        resp.request_focus();
                        let enter = ui.input(|inp| inp.key_pressed(egui::Key::Enter));
                        let esc = ui.input(|inp| inp.key_pressed(egui::Key::Escape));
                        if enter || resp.lost_focus() || esc {
                            let text = text.clone();
                            self.renaming = None;
                            if !esc {
                                self.rename_layer(i, &text);
                            }
                        }
                    }
                    _ => {
                        let mut name = RichText::new(&l.name);
                        if !l.visible {
                            name = name.weak().italics();
                        }
                        if l.opacity < 255 {
                            name = RichText::new(format!(
                                "{}  {:.0}%",
                                l.name,
                                l.opacity as f32 / 2.55
                            ));
                        }
                        let resp = ui.add(
                            egui::Label::new(name)
                                .selectable(false)
                                .sense(Sense::click()),
                        );
                        if resp.clicked() {
                            self.set_layer(i);
                        }
                        if resp.double_clicked() {
                            self.renaming = Some((i, l.name.clone()));
                        }
                        resp.on_hover_text("Click to select, double-click to rename");
                    }
                }
            });
        });
    }

    pub fn timeline(&mut self, ui: &mut Ui) {
        let now = ui.input(|i| i.time);
        let n = self.doc.frames.len();
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui
                .button("<")
                .on_hover_text("Previous frame  (,)")
                .clicked()
            {
                self.step_frame(-1);
            }
            let label = if self.playback.playing {
                "Pause"
            } else {
                "Play"
            };
            if ui
                .add_enabled(n > 1, egui::Button::new(label))
                .on_hover_text("Play or pause  (P)")
                .clicked()
            {
                self.toggle_playback(now);
            }
            if ui.button(">").on_hover_text("Next frame  (.)").clicked() {
                self.step_frame(1);
            }
            ui.monospace(format!("frame {}/{}", self.frame + 1, n));
            ui.separator();
            let mut ms = self.doc.frames[self.frame].delay_ms;
            ui.label("Duration");
            if ui
                .add(
                    egui::DragValue::new(&mut ms)
                        .range(10..=10_000)
                        .suffix(" ms"),
                )
                .on_hover_text("How long this frame shows")
                .changed()
            {
                self.set_delay(ms, false);
            }
            ui.weak(format!("{:.1} fps", 1000.0 / ms as f32));
            if ui
                .small_button("All frames")
                .on_hover_text("Give every frame this duration")
                .clicked()
            {
                self.set_delay(ms, true);
            }
            ui.separator();
            if ui
                .checkbox(&mut self.onion, "Onion skin")
                .on_hover_text("Show the previous and next frames faintly")
                .changed()
            {
                self.dirty = true;
            }
            ui.separator();
            if ui
                .small_button("New")
                .on_hover_text("Add a blank frame after this one")
                .clicked()
            {
                self.add_frame();
            }
            if ui.small_button("Duplicate").clicked() {
                self.duplicate_frame();
            }
            if ui
                .add_enabled(n > 1, egui::Button::new("Delete").small())
                .clicked()
            {
                self.delete_frame();
            }
            if ui
                .add_enabled(self.frame > 0, egui::Button::new("Move left").small())
                .clicked()
            {
                self.move_frame(false);
            }
            if ui
                .add_enabled(self.frame + 1 < n, egui::Button::new("Move right").small())
                .clicked()
            {
                self.move_frame(true);
            }
        });
        ui.add_space(4.0);
        self.refresh_thumbs(ui.ctx());
        egui::ScrollArea::horizontal()
            .id_salt("frames")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for i in 0..self.doc.frames.len() {
                        self.thumb(ui, i);
                    }
                });
            });
        ui.add_space(2.0);
    }

    /// Rebuild missing frame thumbnails, and the current one after edits.
    fn refresh_thumbs(&mut self, ctx: &egui::Context) {
        let n = self.doc.frames.len();
        if self.thumbs.len() != n {
            self.thumbs = vec![None; n];
        }
        if self.thumb_stale && self.gesture.is_none() {
            self.thumbs[self.frame] = None;
            self.thumb_stale = false;
        }
        for i in 0..n {
            if self.thumbs[i].is_none() {
                let px = self.doc.composite(i);
                let bytes: Vec<u8> = px.iter().flatten().copied().collect();
                let img = egui::ColorImage::from_rgba_unmultiplied(
                    [self.doc.width as usize, self.doc.height as usize],
                    &bytes,
                );
                self.thumbs[i] =
                    Some(ctx.load_texture(format!("thumb{i}"), img, TextureOptions::NEAREST));
            }
        }
    }

    fn thumb(&mut self, ui: &mut Ui, i: usize) {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(THUMB, THUMB + 14.0), Sense::click());
        let selected = i == self.frame;
        let painter = ui.painter();
        let box_rect = egui::Rect::from_min_size(rect.min, Vec2::splat(THUMB));
        painter.rect_filled(box_rect, 3.0, Color32::from_gray(48));
        // fit the frame inside the box, keeping its aspect ratio
        let (w, h) = (self.doc.width as f32, self.doc.height as f32);
        let k = (THUMB - 6.0) / w.max(h);
        let img = egui::Rect::from_center_size(box_rect.center(), Vec2::new(w * k, h * k));
        if let Some(Some(t)) = self.thumbs.get(i) {
            painter.image(
                t.id(),
                img,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        let stroke = if selected {
            Stroke::new(2.0, ui.visuals().selection.stroke.color)
        } else if resp.hovered() {
            Stroke::new(1.0, Color32::from_gray(140))
        } else {
            Stroke::new(1.0, Color32::from_gray(70))
        };
        painter.rect_stroke(box_rect, 3.0, stroke, StrokeKind::Inside);
        painter.text(
            egui::pos2(rect.center().x, rect.bottom() - 6.0),
            egui::Align2::CENTER_CENTER,
            format!("{}", i + 1),
            egui::FontId::monospace(11.0),
            if selected {
                Color32::WHITE
            } else {
                Color32::from_gray(150)
            },
        );
        if resp.clicked() {
            self.stop_playback();
            self.set_frame(i);
        }
        resp.on_hover_text(format!(
            "Frame {} · {} ms",
            i + 1,
            self.doc.frames[i].delay_ms
        ));
    }
}
