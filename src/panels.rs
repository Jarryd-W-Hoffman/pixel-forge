//! The timeline (bottom panel): a grid with layers as rows and frames as
//! columns, tags above and playback controls on top. Plus the floating
//! preview window.

use eframe::egui::{
    self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Ui, Vec2,
};

use crate::anim::Playback;
use crate::app::App;
use crate::document::Direction;
use crate::files::Dialog;
use crate::i18n::tr;
use crate::icons;

/// Width of one frame column and height of one row.
const CELL: f32 = 22.0;
/// The sound track row under the cels.
const SOUND: f32 = 30.0;
const TAG_ROW: f32 = 16.0;
const HEADER: f32 = 18.0;
/// Width of the layer column (eye, lock, name).
const NAMES: f32 = 200.0;

fn rgb(c: [u8; 4]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn arrow(d: Direction) -> &'static str {
    match d {
        Direction::Forward => "»",
        Direction::Reverse => "«",
        Direction::PingPong => "«»",
    }
}

/// What a right-click in the timeline was on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MenuTarget {
    Cel(usize, usize),
    Frame(usize),
    Layer(usize),
}

impl App {
    /// Keep `image_filled` in step: rebuild it after structural changes,
    /// and refresh the current cel (the only one strokes touch).
    fn refresh_filled(&mut self) {
        let filled = |img: &crate::document::Image| img.iter().any(|p| p[3] > 0);
        if self.image_filled.len() != self.doc.images.len() {
            // remembered per image: a shared blank, or one that didn't change,
            // isn't read again
            let w = self.doc.width;
            self.image_filled = self
                .doc
                .images
                .iter()
                .map(|img| crate::redraw::bounds(img, w).is_some())
                .collect();
        } else {
            let i = self.doc.cel(self.frame, self.layer).image;
            self.image_filled[i] = filled(&self.doc.images[i]);
        }
    }

    pub fn timeline(&mut self, ui: &mut Ui) {
        let now = ui.input(|i| i.time);
        ui.add_space(4.0);
        self.timeline_toolbar(ui, now);
        ui.add_space(2.0);
        self.timeline_actions(ui);
        ui.add_space(4.0);
        if self.dirty || self.damage.is_some() || self.image_filled.is_empty() {
            self.refresh_filled();
        }
        egui::ScrollArea::vertical()
            .id_salt("timeline-v")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    self.layer_column(ui);
                    egui::ScrollArea::horizontal()
                        .id_salt("timeline-h")
                        .show(ui, |ui| self.cel_grid(ui));
                });
            });
    }

    fn timeline_toolbar(&mut self, ui: &mut Ui, now: f64) {
        let n = self.doc.frames.len();
        ui.horizontal(|ui| {
            if ui
                .button("<")
                .on_hover_text(tr("Previous frame  (,)"))
                .clicked()
            {
                self.step_frame(-1);
            }
            let label = tr(if self.playback.playing {
                "Pause"
            } else {
                "Play"
            });
            if ui
                .add_enabled(n > 1, egui::Button::new(label))
                .on_hover_text(tr("Play or pause the loop  (P)"))
                .clicked()
            {
                self.toggle_playback(now);
            }
            if ui
                .button(">")
                .on_hover_text(tr("Next frame  (.)"))
                .clicked()
            {
                self.step_frame(1);
            }
            ui.monospace(crate::i18n::trf(
                "frame {frame}/{frames}",
                &[("frame", &(self.frame + 1)), ("frames", &n)],
            ));
            ui.separator();
            ui.label(tr("Loop"));
            let frames_label = |(a, b): (usize, usize)| {
                crate::i18n::trf(
                    "Frames {from}–{to}",
                    &[("from", &(a + 1)), ("to", &(b + 1))],
                )
            };
            let current = match (self.loop_frames, self.loop_tag()) {
                (Some(r), _) => frames_label(r),
                (None, Some(t)) => self.doc.tags[t].name.clone(),
                (None, None) => tr("All frames").to_string(),
            };
            // None: every frame; Some(Ok(tag)); Some(Err(frames))
            type Choice = Option<Result<usize, (usize, usize)>>;
            let was: Choice = match (self.loop_frames, self.loop_tag()) {
                (Some(r), _) => Some(Err(r)),
                (None, t) => t.map(Ok),
            };
            let mut choice = was;
            let selected = self
                .range
                .map(|(a, b)| (a.min(b), a.max(b)))
                .filter(|(a, b)| a != b);
            egui::ComboBox::from_id_salt("loop")
                .selected_text(current)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut choice, None, tr("All frames"));
                    for (i, t) in self.doc.tags.iter().enumerate() {
                        ui.selectable_value(&mut choice, Some(Ok(i)), &t.name);
                    }
                    if let Some(r) = selected.filter(|r| self.loop_frames != Some(*r)) {
                        ui.selectable_value(&mut choice, Some(Err(r)), tr("Selected frames"))
                            .on_hover_text(tr("Play and the preview loop just these (export uses tags)"));
                    }
                    if let Some(r) = self.loop_frames {
                        ui.selectable_value(&mut choice, Some(Err(r)), frames_label(r));
                    }
                })
                .response
                .on_hover_text(tr("What Play, the preview and Export animation use"));
            if choice != was {
                self.stop_playback();
                match choice {
                    Some(Err(r)) => self.loop_frames = Some(r),
                    other => {
                        self.loop_frames = None;
                        self.play_tag = other.and_then(Result::ok);
                    }
                }
            }
            ui.separator();
            let mut ms = self.doc.frames[self.frame].delay_ms;
            ui.label(tr("Duration"));
            // fixed widths: the buttons after these mustn't shift as the
            // number gets longer or shorter
            let h = ui.spacing().interact_size.y;
            if ui
                .add_sized(
                    [72.0, h],
                    egui::DragValue::new(&mut ms)
                        .range(10..=10_000)
                        .suffix(" ms"),
                )
                .on_hover_text(tr("How long this frame shows"))
                .changed()
            {
                self.set_delay(ms, false);
            }
            ui.add_sized(
                [56.0, h],
                egui::Label::new(egui::RichText::new(format!("{:.1} fps", 1000.0 / ms as f32)).weak()),
            );
            if ui
                .small_button(tr("All frames"))
                .on_hover_text(tr("Give every frame this duration"))
                .clicked()
            {
                self.set_delay(ms, true);
            }
            ui.separator();
            if ui
                .checkbox(&mut self.onion, tr("Onion skin"))
                .on_hover_text(tr("Show the previous and next frames faintly"))
                .changed()
            {
                self.dirty = true;
            }
            if self.onion && n > 1 {
                let (mut b, mut a) = self.onion_depth;
                let tip = tr("How many frames to show before (red) and after (blue); further ones are fainter");
                let r1 = ui
                    .add(egui::DragValue::new(&mut b).range(0..=3).prefix("−"))
                    .on_hover_text(tip);
                let r2 = ui
                    .add(egui::DragValue::new(&mut a).range(0..=3).prefix("+"))
                    .on_hover_text(tip);
                if r1.changed() || r2.changed() {
                    self.onion_depth = (b, a);
                    self.dirty = true;
                }
            }
            let mut open = self.preview.is_some();
            if ui
                .toggle_value(&mut open, tr("Preview"))
                .on_hover_text(tr("A window that plays the loop while you draw"))
                .changed()
            {
                self.preview = open.then(|| Preview::new(self, now));
            }
        });
    }

    fn timeline_actions(&mut self, ui: &mut Ui) {
        let n = self.doc.frames.len();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.weak(tr("Frame"));
            if ui
                .small_button(tr("New"))
                .on_hover_text(tr("Add a blank frame after this one"))
                .clicked()
            {
                self.add_frame();
            }
            if ui.small_button(tr("Duplicate")).clicked() {
                self.duplicate_frame();
            }
            if ui
                .small_button(tr("Duplicate linked"))
                .on_hover_text(
                    tr("Copy this frame with its cels linked: drawing on either changes both"),
                )
                .clicked()
            {
                self.duplicate_frame_linked();
            }
            if ui
                .add_enabled(n > 1, egui::Button::new(tr("Delete")).small())
                .clicked()
            {
                self.delete_frame();
            }
            if ui
                .add_enabled(self.frame > 0, egui::Button::new(tr("Move left")).small())
                .clicked()
            {
                self.move_frame(false);
            }
            if ui
                .add_enabled(self.frame + 1 < n, egui::Button::new(tr("Move right")).small())
                .clicked()
            {
                self.move_frame(true);
            }
            if ui
                .add_enabled(n > 1, egui::Button::new(tr("Tween")).small())
                .on_hover_text(tr("Fill the frames between two key cels with the art moving and fading between them"))
                .clicked()
            {
                self.open_tween();
            }
            if ui
                .add_enabled(n > 1, egui::Button::new(tr("Timing")).small())
                .on_hover_text(tr("Speed frames up or slow them down smoothly across a run"))
                .clicked()
            {
                self.open_timing();
            }
            ui.separator();
            ui.weak(tr("Layer"));
            if ui
                .small_button(tr("New"))
                .on_hover_text(tr("Add a layer above this one"))
                .clicked()
            {
                self.add_layer();
            }
            if ui
                .small_button(tr("Group"))
                .on_hover_text(tr("Add an empty group above this layer"))
                .clicked()
            {
                self.new_group();
            }
            if ui.small_button(tr("Duplicate")).clicked() {
                self.duplicate_layer();
            }
            if ui
                .add_enabled(self.can_delete_layer(), egui::Button::new(tr("Delete")).small())
                .clicked()
            {
                self.delete_layer();
            }
            if ui
                .add_enabled(
                    self.doc.can_move(self.layer, true),
                    egui::Button::new(tr("Up")).small(),
                )
                .on_hover_text(tr("Up past the next layer, into a group it meets, or out of its group"))
                .clicked()
            {
                self.move_layer(true);
            }
            if ui
                .add_enabled(
                    self.doc.can_move(self.layer, false),
                    egui::Button::new(tr("Down")).small(),
                )
                .on_hover_text(
                    tr("Down past the next layer, into a group it meets, or out of its group"),
                )
                .clicked()
            {
                self.move_layer(false);
            }
            if ui
                .add_enabled(
                    self.can_merge_down(),
                    egui::Button::new(tr("Merge down")).small(),
                )
                .clicked()
            {
                self.merge_down();
            }
            ui.separator();
            let (a, b) = self.selected_frames();
            let tip = if a == b {
                crate::i18n::trf(
                    "Tag frame {frame} (shift-click frame numbers to tag a range)",
                    &[("frame", &(a + 1))],
                )
            } else {
                crate::i18n::trf("Tag frames {from}–{to}", &[("from", &(a + 1)), ("to", &(b + 1))])
            };
            if ui.small_button(tr("New tag")).on_hover_text(tip).clicked() {
                self.new_tag_dialog();
            }
        });
    }

    /// Tag the selected frames and open the tag for editing.
    pub(crate) fn new_tag_dialog(&mut self) {
        let i = self.add_tag();
        self.dialog = Some(Dialog::EditTag {
            index: i,
            tag: self.doc.tags[i].clone(),
        });
    }

    /// Rows top to bottom: the layer index each one shows.
    fn row_layers(&self) -> Vec<usize> {
        self.doc.display_order()
    }

    fn layer_column(&mut self, ui: &mut Ui) {
        let rows = self.row_layers();
        let h = TAG_ROW + HEADER + CELL * rows.len() as f32 + self.sound_row();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(NAMES, h), Sense::hover());
        if let Some(a) = &self.audio {
            let top = rect.bottom() - SOUND;
            let r = Rect::from_min_size(Pos2::new(rect.left(), top), Vec2::new(NAMES, SOUND));
            let label = ui.put(
                r.shrink2(Vec2::new(6.0, 4.0)),
                egui::Label::new(
                    egui::RichText::new(&a.name)
                        .size(12.0)
                        .color(Color32::from_rgb(110, 170, 230)),
                )
                .truncate()
                .sense(Sense::click()),
            );
            let tip = crate::i18n::trf(
                "Sound: {s} s from frame {n} · right-click to remove",
                &[
                    ("s", &format!("{:.1}", a.seconds())),
                    ("n", &(a.start_frame + 1)),
                ],
            );
            let mut remove = false;
            label.on_hover_text(tip).context_menu(|ui| {
                if ui.button(tr("Start on this frame")).clicked() {
                    ui.close();
                    self.audio_start_here();
                }
                if ui.button(tr("Remove sound")).clicked() {
                    remove = true;
                    ui.close();
                }
            });
            if remove {
                self.clear_audio();
            }
        }
        let painter = ui.painter_at(rect);
        painter.text(
            Pos2::new(rect.left() + 6.0, rect.top() + TAG_ROW + HEADER / 2.0),
            Align2::LEFT_CENTER,
            tr("Layers"),
            FontId::proportional(12.0),
            ui.visuals().weak_text_color(),
        );
        for (row, &layer) in rows.iter().enumerate() {
            let top = rect.top() + TAG_ROW + HEADER + row as f32 * CELL;
            let r = Rect::from_min_size(Pos2::new(rect.left(), top), Vec2::new(NAMES, CELL));
            if layer == self.layer {
                painter.rect_filled(r, 0.0, ui.visuals().selection.bg_fill.gamma_multiply(0.6));
            }
            let info = self.doc.layers[layer].clone();
            let (shown, locked) = (self.doc.shown(layer), self.doc.locked(layer));
            // eye and padlock (dimmer when it's the group around it)
            let toggles = [
                (info.visible, shown, &icons::EYE, "Show or hide"),
                (
                    info.locked,
                    !locked || info.locked,
                    &icons::LOCK,
                    "Lock or unlock",
                ),
            ];
            for (i, (on, own, bitmap, tip)) in toggles.into_iter().enumerate() {
                let b = Rect::from_min_size(
                    Pos2::new(r.left() + 2.0 + i as f32 * CELL, top),
                    Vec2::splat(CELL),
                );
                let resp = ui.interact(b, ui.scope_id().with(("toggle", layer, i)), Sense::click());
                if resp.hovered() {
                    painter.rect_filled(
                        b.shrink(1.0),
                        3.0,
                        ui.visuals().widgets.hovered.weak_bg_fill,
                    );
                }
                let fg = match (on, own) {
                    (true, true) => Color32::from_gray(230),
                    (true, false) => Color32::from_gray(130),
                    // locked by the group around it
                    (false, false) if i == 1 => Color32::from_gray(130),
                    _ => Color32::from_gray(80),
                };
                icons::paint_bitmap(&painter, b, bitmap, fg);
                if resp.on_hover_text(tip).clicked() {
                    if i == 0 {
                        self.toggle_visible(layer);
                    } else {
                        self.toggle_locked(layer);
                    }
                }
            }
            // name, indented by depth, with a fold triangle for groups
            // every row keeps the triangle's slot, so names line up by depth
            let indent = info.depth as f32 * 14.0;
            let name_left = r.left() + 2.0 + 2.0 * CELL + 4.0 + indent;
            if info.group {
                let t = Rect::from_min_size(Pos2::new(name_left - 2.0, top), Vec2::splat(CELL));
                let resp = ui.interact(t, ui.scope_id().with(("fold", layer)), Sense::click());
                let c = t.center();
                let colour = if resp.hovered() {
                    Color32::WHITE
                } else {
                    Color32::from_gray(170)
                };
                let pts = if info.collapsed {
                    vec![
                        c + Vec2::new(-3.0, -5.0),
                        c + Vec2::new(4.0, 0.0),
                        c + Vec2::new(-3.0, 5.0),
                    ]
                } else {
                    vec![
                        c + Vec2::new(-5.0, -3.0),
                        c + Vec2::new(5.0, -3.0),
                        c + Vec2::new(0.0, 4.0),
                    ]
                };
                painter.add(egui::Shape::convex_polygon(pts, colour, Stroke::NONE));
                if resp.on_hover_text(tr("Fold or unfold the group")).clicked() {
                    self.toggle_collapsed(layer);
                }
            }
            let name_rect = Rect::from_min_max(Pos2::new(name_left + CELL, top), r.max);
            if let Some((i, text)) = &mut self.renaming {
                if *i == layer {
                    let edit = ui.put(
                        name_rect.shrink2(Vec2::new(0.0, 1.0)),
                        egui::TextEdit::singleline(text),
                    );
                    // focus (and select the whole name) once, when the rename
                    // starts: grabbing focus every frame would stop Enter or a
                    // click elsewhere from ever finishing it
                    if std::mem::take(&mut self.rename_fresh) {
                        edit.request_focus();
                        if let Some(mut st) =
                            egui::text_edit::TextEditState::load(ui.ctx(), edit.id)
                        {
                            let all = egui::text::CCursorRange::two(
                                egui::text::CCursor::new(0),
                                egui::text::CCursor::new(text.chars().count()),
                            );
                            st.cursor.set_char_range(Some(all));
                            st.store(ui.ctx(), edit.id);
                        }
                    }
                    let esc = ui.input(|inp| inp.key_pressed(egui::Key::Escape));
                    if edit.lost_focus() || esc {
                        let text = text.clone();
                        self.renaming = None;
                        if !esc {
                            self.rename_layer(layer, &text);
                        }
                    }
                    continue;
                }
            }
            let mut label = info.name.clone();
            if info.blend != crate::blend::BlendMode::Normal {
                label += &format!("  {}", info.blend.label());
            }
            if info.opacity < 255 {
                label += &format!("  {:.0}%", info.opacity as f32 / 2.55);
            }
            if info.reference && !info.name.starts_with("Reference") {
                label += "  (reference)";
            }
            if info.normal && !info.name.starts_with("Normal") {
                label += "  (normal map)";
            }
            let colour = if shown {
                ui.visuals().text_color()
            } else {
                ui.visuals().weak_text_color()
            };
            painter.with_clip_rect(name_rect).text(
                Pos2::new(name_rect.left(), name_rect.center().y),
                Align2::LEFT_CENTER,
                label,
                if info.group {
                    FontId::new(13.0, egui::FontFamily::Proportional)
                } else {
                    FontId::proportional(13.0)
                },
                if info.group {
                    colour.gamma_multiply(1.15)
                } else {
                    colour
                },
            );
            // who else is on this layer, in a shared session
            let here = crate::collab_ui::on_layer(self, layer);
            for (k, (c, _)) in here.iter().enumerate() {
                let at = Pos2::new(
                    name_rect.right() - 6.0 - k as f32 * 10.0,
                    name_rect.center().y,
                );
                painter.circle_filled(at, 4.0, *c);
            }
            let resp = ui.interact(
                name_rect,
                ui.scope_id().with(("name", layer)),
                Sense::click(),
            );
            if resp.clicked() {
                self.set_layer(layer);
            }
            if resp.double_clicked() {
                self.renaming = Some((layer, info.name.clone()));
                self.rename_fresh = true;
            }
            if resp.secondary_clicked() {
                self.set_layer(layer);
                self.menu_target = Some(MenuTarget::Layer(layer));
            }
            let mut hint =
                tr("Click to select, double-click to rename, right-click for more").to_string();
            if !here.is_empty() {
                let names: Vec<&str> = here.iter().map(|(_, n)| n.as_str()).collect();
                hint += "\n";
                hint +=
                    &crate::i18n::trf("On this layer: {names}", &[("names", &names.join(", "))]);
            }
            resp.on_hover_text(hint)
                .context_menu(|ui| self.target_menu(ui));
        }
    }

    fn cel_grid(&mut self, ui: &mut Ui) {
        let rows = self.row_layers();
        let n = self.doc.frames.len();
        let size = Vec2::new(
            CELL * n as f32 + 4.0,
            TAG_ROW + HEADER + CELL * rows.len() as f32 + self.sound_row(),
        );
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        let col_x = |f: usize| rect.left() + f as f32 * CELL;
        let grid_top = rect.top() + TAG_ROW + HEADER;
        let (sel_a, sel_b) = self.selected_frames();
        let accent = ui.visuals().selection.stroke.color;

        // current frame column and current layer row
        let col = Rect::from_min_size(
            Pos2::new(col_x(self.frame), rect.top() + TAG_ROW),
            Vec2::new(CELL, size.y - TAG_ROW),
        );
        painter.rect_filled(col, 0.0, Color32::from_white_alpha(10));
        if let Some(row) = rows.iter().position(|l| *l == self.layer) {
            let r = Rect::from_min_size(
                Pos2::new(rect.left(), grid_top + row as f32 * CELL),
                Vec2::new(CELL * n as f32, CELL),
            );
            painter.rect_filled(r, 0.0, ui.visuals().selection.bg_fill.gamma_multiply(0.35));
        }

        // tags
        for t in &self.doc.tags {
            let r = Rect::from_min_max(
                Pos2::new(col_x(t.from) + 1.0, rect.top() + 1.0),
                Pos2::new(col_x(t.to + 1) - 1.0, rect.top() + TAG_ROW - 2.0),
            );
            painter.rect_filled(r, 3.0, rgb(t.colour).gamma_multiply(0.8));
            painter.with_clip_rect(r).text(
                r.left_center() + Vec2::new(4.0, 0.0),
                Align2::LEFT_CENTER,
                if t.repeat > 1 {
                    format!("{} {} ×{}", t.name, arrow(t.direction), t.repeat)
                } else {
                    format!("{} {}", t.name, arrow(t.direction))
                },
                FontId::proportional(10.5),
                Color32::WHITE,
            );
        }

        // frame numbers
        for f in 0..n {
            let r = Rect::from_min_size(
                Pos2::new(col_x(f), rect.top() + TAG_ROW),
                Vec2::new(CELL, HEADER),
            );
            if self.range.is_some() && (sel_a..=sel_b).contains(&f) {
                painter.rect_filled(r.shrink(1.0), 2.0, accent.gamma_multiply(0.35));
            }
            let colour = if f == self.frame {
                Color32::WHITE
            } else {
                Color32::from_gray(140)
            };
            painter.text(
                r.center(),
                Align2::CENTER_CENTER,
                format!("{}", f + 1),
                FontId::monospace(10.5),
                colour,
            );
        }

        // cels
        for (row, &layer) in rows.iter().enumerate() {
            let cy = grid_top + row as f32 * CELL + CELL / 2.0;
            if self.doc.layers[layer].group {
                let bar = Rect::from_min_max(
                    Pos2::new(col_x(0) + 3.0, cy - 2.0),
                    Pos2::new(col_x(n) - 3.0, cy + 2.0),
                );
                painter.rect_filled(bar, 2.0, Color32::from_gray(90));
                continue;
            }
            for f in 0..n {
                let c = Pos2::new(col_x(f) + CELL / 2.0, cy);
                if self.cel_selected(f, layer) {
                    let r = Rect::from_center_size(c, Vec2::splat(CELL - 2.0));
                    painter.rect_filled(r, 3.0, accent.gamma_multiply(0.25));
                }
                let cel = self.doc.cel(f, layer);
                let filled = self.image_filled.get(cel.image).copied().unwrap_or(false);
                let mut colour = Color32::from_gray(if layer == self.layer { 220 } else { 170 });
                if cel.opacity < 255 {
                    colour = colour.gamma_multiply(0.35 + 0.65 * cel.opacity as f32 / 255.0);
                }
                if self.doc.linked_to_previous(f, layer) {
                    painter.line_segment([c - Vec2::new(CELL, 0.0), c], Stroke::new(2.0, colour));
                }
                if filled {
                    painter.circle_filled(c, 4.5, colour);
                } else {
                    painter.circle_stroke(c, 4.0, Stroke::new(1.2, colour.gamma_multiply(0.7)));
                }
                if f == self.frame && layer == self.layer {
                    let r = Rect::from_center_size(c, Vec2::splat(CELL - 2.0));
                    painter.rect_stroke(r, 3.0, Stroke::new(1.5, accent), StrokeKind::Inside);
                }
            }
        }

        // the sound track, each frame's slice of it in its column
        if let Some(a) = &self.audio {
            let top = rect.bottom() - SOUND;
            let mid = top + SOUND / 2.0;
            let blue = Color32::from_rgb(110, 170, 230);
            painter.line_segment(
                [Pos2::new(rect.left(), top), Pos2::new(rect.right(), top)],
                Stroke::new(1.0, Color32::from_white_alpha(18)),
            );
            for f in 0..n {
                let t0 = self.audio_time(f);
                let t1 = self.audio_time(f + 1);
                if t1 <= 0.0 || t0 >= a.seconds() {
                    continue;
                }
                for (k, v) in a.peaks(t0, t1, 7).into_iter().enumerate() {
                    let x = col_x(f) + 2.0 + k as f32 * 3.0;
                    let h = (v * (SOUND / 2.0 - 3.0)).max(0.5);
                    let c = if f == self.frame {
                        Color32::WHITE
                    } else {
                        blue
                    };
                    painter.line_segment(
                        [Pos2::new(x, mid - h), Pos2::new(x, mid + h)],
                        Stroke::new(2.0, c),
                    );
                }
            }
        }

        // pointer: (frame, layer if on a cel, on the tag row)
        let hit = |p: Pos2| -> Option<(usize, Option<usize>, bool)> {
            if !rect.contains(p) {
                return None;
            }
            let f = ((p.x - rect.left()) / CELL) as usize;
            if f >= n {
                return None;
            }
            let y = p.y - rect.top();
            if y < TAG_ROW {
                return Some((f, None, true));
            }
            if y < TAG_ROW + HEADER {
                return Some((f, None, false));
            }
            let row = ((y - TAG_ROW - HEADER) / CELL) as usize;
            Some((f, rows.get(row).copied(), false))
        };
        let pos = resp.interact_pointer_pos().or(resp.hover_pos());
        if let Some((f, layer, on_tags)) = pos.and_then(hit) {
            let shift = ui.input(|i| i.modifiers.shift);
            let tag_here = self.doc.tag_at(f);
            if resp.clicked() {
                if on_tags {
                    if let Some(t) = tag_here {
                        self.dialog = Some(Dialog::EditTag {
                            index: t,
                            tag: self.doc.tags[t].clone(),
                        });
                    }
                } else if shift {
                    self.stop_playback();
                    match layer {
                        Some(l) => self.extend_cel_range(f, l),
                        None => {
                            // whole frames: every layer's cels
                            self.extend_range(f);
                            self.layer_range = Some((0, self.doc.layers.len() - 1));
                        }
                    }
                } else {
                    self.stop_playback();
                    self.range = None;
                    self.layer_range = None;
                    self.set_frame(f);
                    if let Some(l) = layer {
                        self.set_layer(l);
                    }
                }
            }
            if resp.secondary_clicked() && !on_tags {
                self.stop_playback();
                if layer.is_some_and(|l| !self.cel_selected(f, l)) {
                    self.range = None;
                    self.layer_range = None;
                }
                self.set_frame(f);
                self.menu_target = Some(match layer {
                    Some(l) => {
                        self.set_layer(l);
                        MenuTarget::Cel(f, l)
                    }
                    None => MenuTarget::Frame(f),
                });
            }
            let tip = if on_tags {
                tag_here.map(|t| {
                    let t = &self.doc.tags[t];
                    crate::i18n::trf(
                        "{name}: frames {from}–{to}, {direction} · click to edit",
                        &[
                            ("name", &t.name),
                            ("from", &(t.from + 1)),
                            ("to", &(t.to + 1)),
                            ("direction", &t.direction.label()),
                        ],
                    )
                })
            } else if let Some(l) = layer {
                let cel = self.doc.cel(f, l);
                let links = self.doc.link_count(f, l);
                let mut s = crate::i18n::trf(
                    "{name}, frame {frame}",
                    &[("name", &self.doc.layers[l].name), ("frame", &(f + 1))],
                );
                if cel.opacity < 255 {
                    s += &format!(" · {:.0}%", cel.opacity as f32 / 2.55);
                }
                if links > 1 {
                    s += &crate::i18n::trf(" · linked ×{links}", &[("links", &links)]);
                }
                Some(s + tr(" · right-click for more"))
            } else {
                Some(crate::i18n::trf(
                    "Frame {frame} · {ms} ms · shift-click to select a range",
                    &[("frame", &(f + 1)), ("ms", &self.doc.frames[f].delay_ms)],
                ))
            };
            if let Some(tip) = tip {
                resp.clone().on_hover_text_at_pointer(tip);
            }
        }
        self.drag_cels(ui, &resp, rect, &rows, n);
        resp.context_menu(|ui| self.target_menu(ui));
    }

    /// Drag the selected cels (or the cel under the pointer) along the
    /// timeline; they move when dropped.
    fn drag_cels(&mut self, ui: &Ui, resp: &egui::Response, rect: Rect, rows: &[usize], n: usize) {
        let frame_at = |x: f32| (((x - rect.left()) / CELL).max(0.0) as usize).min(n - 1);
        let grid_top = rect.top() + TAG_ROW + HEADER;
        if resp.drag_started_by(egui::PointerButton::Primary) {
            let Some(p) = resp.interact_pointer_pos() else {
                return;
            };
            if p.y < grid_top {
                return;
            }
            let row = ((p.y - grid_top) / CELL) as usize;
            let Some(&layer) = rows.get(row) else {
                return;
            };
            let f = frame_at(p.x);
            if !self.cel_selected(f, layer) {
                self.stop_playback();
                self.range = None;
                self.layer_range = None;
                self.set_frame(f);
                self.set_layer(layer);
            }
            self.cel_drag = Some(f);
        }
        let Some(start) = self.cel_drag else {
            return;
        };
        let now = resp.interact_pointer_pos().map_or(start, |p| frame_at(p.x));
        let d = self.cel_move_limit(now as isize - start as isize);
        if resp.drag_stopped() {
            self.cel_drag = None;
            self.move_cels(d);
            return;
        }
        // a ghost of the block where it would land
        let (a, b) = self.selected_frames();
        let layers = self.selected_layers();
        let accent = ui.visuals().selection.stroke.color;
        let painter = ui.painter_at(rect);
        for (row, l) in rows.iter().enumerate() {
            if !layers.contains(l) {
                continue;
            }
            let y = grid_top + row as f32 * CELL;
            let x = rect.left() + (a as isize + d) as f32 * CELL;
            let r = Rect::from_min_size(
                Pos2::new(x + 1.0, y + 1.0),
                Vec2::new((b - a + 1) as f32 * CELL - 2.0, CELL - 2.0),
            );
            painter.rect_stroke(r, 3.0, Stroke::new(1.5, accent), StrokeKind::Inside);
        }
        if d != 0 {
            resp.clone().on_hover_text_at_pointer(format!(
                "Move {} frame{} {}",
                d.abs(),
                if d.abs() == 1 { "" } else { "s" },
                if d < 0 { "left" } else { "right" }
            ));
        }
    }

    /// The right-click menu for whatever `menu_target` is.
    fn target_menu(&mut self, ui: &mut Ui) {
        match self.menu_target {
            Some(MenuTarget::Cel(f, l))
                if f < self.doc.frames.len() && l < self.doc.layers.len() =>
            {
                ui.weak(crate::i18n::trf(
                    "{name}, frame {frame}",
                    &[("name", &self.doc.layers[l].name), ("frame", &(f + 1))],
                ));
                let mut pct = (self.doc.cel(f, l).opacity as f32 / 2.55).round() as u8;
                if ui
                    .add(
                        egui::Slider::new(&mut pct, 0..=100)
                            .suffix("%")
                            .text("cel opacity"),
                    )
                    .changed()
                {
                    self.set_cel_opacity(f, l, (pct as f32 * 2.55).round() as u8);
                }
                if ui
                    .add_enabled(
                        f > 0 && !self.doc.linked_to_previous(f, l),
                        egui::Button::new(tr("Link to previous frame")),
                    )
                    .on_hover_text(
                        tr("Share the previous frame's pixels on this layer (this cel's own are discarded)"),
                    )
                    .clicked()
                {
                    self.link_cel(f, l);
                    ui.close();
                }
                if ui
                    .add_enabled(
                        self.doc.link_count(f, l) > 1,
                        egui::Button::new(tr("Unlink")),
                    )
                    .on_hover_text(tr("Give this cel its own copy of the pixels"))
                    .clicked()
                {
                    self.unlink_cel(f, l);
                    ui.close();
                }
                ui.separator();
                let cels = if self.cel_selected(f, l) {
                    "selected cels"
                } else {
                    "cel"
                };
                if ui
                    .add_enabled(
                        self.cel_move_limit(-1) != 0,
                        egui::Button::new(format!("Move {cels} left")),
                    )
                    .clicked()
                {
                    self.move_cels(-1);
                    ui.close();
                }
                if ui
                    .add_enabled(
                        self.cel_move_limit(1) != 0,
                        egui::Button::new(format!("Move {cels} right")),
                    )
                    .clicked()
                {
                    self.move_cels(1);
                    ui.close();
                }
                if ui.button(tr("Tween…")).clicked() {
                    self.open_tween();
                    ui.close();
                }
            }
            Some(MenuTarget::Frame(_)) => {
                if ui.button(tr("New frame")).clicked() {
                    self.add_frame();
                    ui.close();
                }
                if ui.button(tr("Duplicate")).clicked() {
                    self.duplicate_frame();
                    ui.close();
                }
                if ui.button(tr("Duplicate linked")).clicked() {
                    self.duplicate_frame_linked();
                    ui.close();
                }
                if ui
                    .add_enabled(self.doc.frames.len() > 1, egui::Button::new(tr("Delete")))
                    .clicked()
                {
                    self.delete_frame();
                    ui.close();
                }
                ui.separator();
                if ui.button(tr("New tag")).clicked() {
                    self.new_tag_dialog();
                    ui.close();
                }
                if ui.button(tr("Tween…")).clicked() {
                    self.open_tween();
                    ui.close();
                }
                ui.separator();
                if ui
                    .add_enabled(
                        self.frame + 1 < self.doc.frames.len(),
                        egui::Button::new(tr("Smear frame…")),
                    )
                    .on_hover_text(tr("A frame between this one and the next, with the moving art stretched along its path"))
                    .clicked()
                {
                    self.open_smear();
                    ui.close();
                }
                if ui
                    .button(tr("Lip sync…"))
                    .on_hover_text(tr("Type a line of dialogue: the mouth layer steps through your mouth shapes in time"))
                    .clicked()
                {
                    self.open_lip_sync();
                    ui.close();
                }
            }
            Some(MenuTarget::Layer(l)) if l < self.doc.layers.len() => {
                let mut pct = (self.doc.layers[l].opacity as f32 / 2.55).round() as u8;
                if ui
                    .add(
                        egui::Slider::new(&mut pct, 0..=100)
                            .suffix("%")
                            .text("layer opacity"),
                    )
                    .changed()
                {
                    self.set_opacity(l, (pct as f32 * 2.55).round() as u8);
                }
                let current = self.doc.layers[l].blend;
                ui.menu_button(format!("Blend: {}", current.label()), |ui| {
                    for m in crate::blend::BlendMode::ALL {
                        if ui.selectable_label(m == current, m.label()).clicked() {
                            self.set_blend(l, m);
                            ui.close();
                        }
                    }
                });
                ui.separator();
                if ui.button(tr("Rename")).clicked() {
                    self.renaming = Some((l, self.doc.layers[l].name.clone()));
                    self.rename_fresh = true;
                    ui.close();
                }
                if ui.button(tr("Duplicate")).clicked() {
                    self.duplicate_layer();
                    ui.close();
                }
                if !self.doc.layers[l].group {
                    let label = if self.doc.layers[l].reference {
                        "Make an ordinary layer"
                    } else {
                        "Make a reference layer"
                    };
                    if ui
                        .button(label)
                        .on_hover_text(tr(
                            "Reference layers show under the art, and aren't exported or drawn on",
                        ))
                        .clicked()
                    {
                        self.layer = l;
                        self.toggle_reference();
                        ui.close();
                    }
                    let label = if self.doc.layers[l].normal {
                        "Make an ordinary layer"
                    } else {
                        "Make a normal map layer"
                    };
                    if !self.doc.layers[l].reference
                        && ui
                            .button(label)
                            .on_hover_text(
                                tr("A normal map lights the art in the lighting preview and in game engines; it isn't part of the art"),
                            )
                            .clicked()
                    {
                        self.layer = l;
                        self.toggle_normal_layer();
                        ui.close();
                    }
                }
                if ui
                    .button(tr("Put in a group"))
                    .on_hover_text(tr("Make a new group around this layer"))
                    .clicked()
                {
                    self.group_layer();
                    ui.close();
                }
                if self.doc.layers[l].group {
                    if ui
                        .button(tr("Ungroup"))
                        .on_hover_text(tr("Remove the group, keeping its layers"))
                        .clicked()
                    {
                        self.ungroup();
                        ui.close();
                    }
                    if ui
                        .button(tr("Flatten group"))
                        .on_hover_text(tr(
                            "Merge everything in it into one layer that looks the same",
                        ))
                        .clicked()
                    {
                        self.flatten_group();
                        ui.close();
                    }
                }
                if ui
                    .add_enabled(self.can_merge_down(), egui::Button::new(tr("Merge down")))
                    .clicked()
                {
                    self.merge_down();
                    ui.close();
                }
                if ui
                    .add_enabled(self.can_delete_layer(), egui::Button::new(tr("Delete")))
                    .clicked()
                {
                    self.delete_layer();
                    ui.close();
                }
            }
            _ => ui.close(),
        }
    }

    /// Show the preview window, if open.
    pub fn preview_window(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if std::mem::take(&mut self.preview_stale) && self.preview.is_some() {
            // another tab: preview its document instead
            self.preview = Some(Preview::new(self, now));
        }
        let Some(mut p) = self.preview.take() else {
            return;
        };
        // follow the loop chosen in the timeline
        let seq = self.play_sequence();
        if seq != p.playback.sequence {
            let playing = p.playback.playing;
            let at = p.playback.frame().unwrap_or(0);
            p.playback.start(seq, at, now);
            p.playback.playing &= playing;
        }
        if p.playback.playing {
            let wait = p.playback.advance(&self.doc, now);
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
        }
        let frame = p
            .playback
            .frame()
            .unwrap_or(0)
            .min(self.doc.frames.len() - 1);
        let key = (frame, self.revision, self.doc.width, self.doc.height);
        if p.texture.is_none() || p.shown != Some(key) || self.gesture.is_some() {
            let px = self.doc.composite(frame);
            let bytes: Vec<u8> = px.iter().flatten().copied().collect();
            let img = egui::ColorImage::from_rgba_unmultiplied(
                [self.doc.width as usize, self.doc.height as usize],
                &bytes,
            );
            match &mut p.texture {
                Some(t) => t.set(img, TextureOptions::NEAREST),
                None => p.texture = Some(ctx.load_texture("preview", img, TextureOptions::NEAREST)),
            }
            p.shown = Some(key);
        }
        let mut open = true;
        egui::Window::new(tr("Preview"))
            .open(&mut open)
            .resizable(false)
            .default_pos(ctx.content_rect().right_top() + Vec2::new(-380.0, 60.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let label = tr(if p.playback.playing { "Pause" } else { "Play" });
                    if ui.small_button(label).clicked() {
                        if p.playback.playing {
                            p.playback.playing = false;
                        } else {
                            let seq = p.playback.sequence.clone();
                            p.playback.start(seq, frame, now);
                        }
                    }
                    for z in [1u32, 2, 4, 8] {
                        ui.selectable_value(&mut p.zoom, z, format!("{z}×"));
                    }
                    ui.weak(crate::i18n::trf(
                        "frame {frame}",
                        &[("frame", &(frame + 1))],
                    ));
                });
                let (rx, ry) = self.doc.aids.pixel_ratio;
                let size = Vec2::new(
                    self.doc.width as f32 * rx.max(1) as f32,
                    self.doc.height as f32 * ry.max(1) as f32,
                ) * p.zoom as f32;
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                if let Some(checker) = &self.checker {
                    let uv =
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(size.x / 16.0, size.y / 16.0));
                    ui.painter().image(checker.1.id(), rect, uv, Color32::WHITE);
                }
                if let Some(t) = &p.texture {
                    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                    ui.painter().image(t.id(), rect, uv, Color32::WHITE);
                }
            });
        if open {
            self.preview = Some(p);
        }
    }
}

/// The floating preview: its own playback of the timeline's loop, at its
/// own zoom, so you can watch the animation while drawing.
pub struct Preview {
    pub playback: Playback,
    pub zoom: u32,
    texture: Option<TextureHandle>,
    /// (frame, revision, width, height) the texture was made from.
    shown: Option<(usize, u64, u32, u32)>,
}

impl Preview {
    pub fn new(app: &App, now: f64) -> Self {
        let mut playback = Playback::default();
        playback.start(app.play_sequence(), app.frame, now);
        let zoom = match app.doc.width.max(app.doc.height) {
            0..=48 => 4,
            49..=96 => 2,
            _ => 1,
        };
        Self {
            playback,
            zoom,
            texture: None,
            shown: None,
        }
    }
}
