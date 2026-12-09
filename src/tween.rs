//! Tweening: fill the frames between two key cels with the art moving
//! from one to the other (following its bounding box) and fading between
//! their opacities, eased.

use crate::i18n::tr;
use eframe::egui::{self, Color32, RichText, Sense, Stroke, Vec2};

use crate::app::App;
use crate::dialogs::Choice;
use crate::document::{Document, Rgba, TRANSPARENT};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Easing {
    #[default]
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
}

impl Easing {
    pub const ALL: [Easing; 4] = [
        Easing::Linear,
        Easing::EaseIn,
        Easing::EaseOut,
        Easing::EaseInOut,
    ];

    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            Easing::Linear => "Linear",
            Easing::EaseIn => "Ease in",
            Easing::EaseOut => "Ease out",
            Easing::EaseInOut => "Ease in-out",
        })
    }

    /// How far along (0–1) at time `t` (0–1).
    pub fn apply(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Easing::Linear => t,
            Easing::EaseIn => t * t,
            Easing::EaseOut => 1.0 - (1.0 - t) * (1.0 - t),
            Easing::EaseInOut if t < 0.5 => 2.0 * t * t,
            Easing::EaseInOut => 1.0 - (2.0 - 2.0 * t).powi(2) / 2.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TweenOptions {
    /// The key frames: the cels between them are replaced.
    pub from: usize,
    pub to: usize,
    /// Blank frames to add between the keys first.
    pub insert: usize,
    pub easing: Easing,
    /// Move the art from where it is in `from` to where it is in `to`.
    pub position: bool,
    /// Fade the cel opacity from `from`'s to `to`'s.
    pub opacity: bool,
    /// Show `to`'s art (moving back from its place) for the second half,
    /// so the art can change shape on the way.
    pub swap_halfway: bool,
}

impl TweenOptions {
    pub fn new(from: usize, to: usize) -> Self {
        Self {
            from,
            to,
            insert: if to == from + 1 { 3 } else { 0 },
            easing: Easing::default(),
            position: true,
            opacity: true,
            swap_halfway: false,
        }
    }
}

/// The middle of the art's bounding box, or `None` if the image is empty.
pub fn centre(buf: &[Rgba], w: u32) -> Option<(f32, f32)> {
    let mut b: Option<(u32, u32, u32, u32)> = None;
    for (i, c) in buf.iter().enumerate() {
        if c[3] > 0 {
            let (x, y) = (i as u32 % w, i as u32 / w);
            b = Some(match b {
                None => (x, y, x, y),
                Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
            });
        }
    }
    b.map(|(x0, y0, x1, y1)| ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0))
}

/// The image moved by (`dx`, `dy`); what moves off the edge is lost.
pub fn shifted(buf: &[Rgba], w: u32, h: u32, dx: i32, dy: i32) -> Vec<Rgba> {
    let mut out = vec![TRANSPARENT; buf.len()];
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let (sx, sy) = (x - dx, y - dy);
            if sx >= 0 && sy >= 0 && sx < w as i32 && sy < h as i32 {
                out[(y * w as i32 + x) as usize] = buf[(sy * w as i32 + sx) as usize];
            }
        }
    }
    out
}

impl Document {
    /// Tween `layers` between the key frames (see [`TweenOptions`]).
    pub fn tween(&mut self, layers: &[usize], o: &TweenOptions) {
        for _ in 0..o.insert {
            self.add_frame(o.from + 1);
            // layers not being tweened carry on showing the first key
            for l in 0..self.layers.len() {
                if !layers.contains(&l) {
                    self.frames[o.from + 1].cels[l] = self.cel(o.from, l);
                }
            }
        }
        let (from, to) = (o.from, o.to + o.insert);
        if to <= from + 1 {
            return;
        }
        let (w, h) = (self.width, self.height);
        for &l in layers {
            let (a, b) = (self.cel(from, l), self.cel(to, l));
            let d = match (
                centre(self.buffer(from, l), w),
                centre(self.buffer(to, l), w),
            ) {
                (Some(p), Some(q)) if o.position => (q.0 - p.0, q.1 - p.1),
                _ => (0.0, 0.0),
            };
            for k in from + 1..to {
                let t = o.easing.apply((k - from) as f32 / (to - from) as f32);
                // the art shown, and how far it is from where it was drawn
                let (key, s) = if o.swap_halfway && t >= 0.5 {
                    (b, t - 1.0)
                } else {
                    (a, t)
                };
                let (dx, dy) = ((d.0 * s).round() as i32, (d.1 * s).round() as i32);
                let img = shifted(&self.images[key.image], w, h, dx, dy);
                let mut cel = self.new_image(img);
                cel.opacity = if o.opacity {
                    (a.opacity as f32 + (b.opacity as f32 - a.opacity as f32) * t).round() as u8
                } else {
                    key.opacity
                };
                self.frames[k].cels[l] = cel;
            }
        }
        self.compact();
    }
}

impl App {
    /// Open the tween dialog for the selected frames (or this frame and
    /// the next).
    pub fn open_tween(&mut self) {
        let (mut a, mut b) = self.selected_frames();
        let n = self.doc.frames.len();
        if a == b {
            if a + 1 < n {
                b = a + 1;
            } else if a > 0 {
                a -= 1;
            } else {
                self.notify(tr("Tweening needs two frames: add a frame for the end"));
                return;
            }
        }
        self.dialog = Some(crate::files::Dialog::Tween(TweenOptions::new(a, b)));
    }

    /// Tween the selected layers, as one undo step; the tweened frames
    /// end up selected.
    pub fn tween(&mut self, o: TweenOptions) {
        let layers = self.selected_layers();
        let n = self.doc.frames.len();
        if layers.is_empty() || o.from >= o.to || o.to >= n {
            return;
        }
        let layer_range = self.layer_range;
        self.structural_named(Some("Tween"), |d| d.tween(&layers, &o));
        self.range = Some((o.from, o.to + o.insert));
        self.layer_range = layer_range;
        self.notify(crate::i18n::trf(
            "Tweened {frames} on {layers}",
            &[
                (
                    "frames",
                    &crate::i18n::plural(
                        o.to + o.insert - o.from - 1,
                        "{n} frame",
                        "{n} frames",
                        &[],
                    ),
                ),
                (
                    "layers",
                    &crate::i18n::plural(layers.len(), "{n} layer", "{n} layers", &[]),
                ),
            ],
        ));
    }
}

/// A small plot of an easing curve.
fn curve(ui: &mut egui::Ui, e: Easing) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(64.0, 40.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 3.0, Color32::from_gray(30));
    let r = rect.shrink(5.0);
    let pts: Vec<egui::Pos2> = (0..=24)
        .map(|i| {
            let t = i as f32 / 24.0;
            egui::pos2(
                r.left() + t * r.width(),
                r.bottom() - e.apply(t) * r.height(),
            )
        })
        .collect();
    p.add(egui::Shape::line(
        pts,
        Stroke::new(1.5, ui.visuals().selection.stroke.color),
    ));
}

pub(crate) fn tween_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    o: &mut TweenOptions,
    enter: bool,
    esc: bool,
) -> Choice {
    let n = app.doc.frames.len();
    ui.heading(tr("Tween cels"));
    ui.add_space(6.0);
    egui::Grid::new("tween-fields")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            ui.label(tr("Key frames"));
            ui.horizontal(|ui| {
                let (mut a, mut b) = (o.from + 1, o.to + 1);
                ui.add(egui::DragValue::new(&mut a).range(1..=n - 1));
                ui.label(tr("to"));
                ui.add(egui::DragValue::new(&mut b).range(2..=n));
                o.from = a - 1;
                o.to = (b - 1).max(o.from + 1);
            });
            ui.end_row();
            ui.label(tr("Add frames"));
            ui.add(egui::DragValue::new(&mut o.insert).range(0..=60))
                .on_hover_text(tr("Blank frames to add between the key frames before tweening"));
            ui.end_row();
            ui.label(tr("Easing"));
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("tween-easing")
                    .selected_text(o.easing.label())
                    .show_ui(ui, |ui| {
                        for e in Easing::ALL {
                            ui.selectable_value(&mut o.easing, e, e.label());
                        }
                    });
                curve(ui, o.easing);
            });
            ui.end_row();
            ui.label(tr("Tween"));
            ui.vertical(|ui| {
                ui.checkbox(&mut o.position, tr("Position"))
                    .on_hover_text(tr("Move the art from where it is in the first key to where it is in the last (by the middle of its bounding box)"));
                ui.checkbox(&mut o.opacity, tr("Cel opacity"));
                ui.checkbox(&mut o.swap_halfway, tr("Switch to the last key halfway"))
                    .on_hover_text(tr("Show the last key's art for the second half, so the art can change on the way"));
            });
            ui.end_row();
        });
    let between = o.to + o.insert - o.from - 1;
    let layers = app.selected_layers().len();
    ui.add_space(6.0);
    ui.weak(crate::i18n::trf(
        "Replaces {cels} on {layers}",
        &[
            (
                "cels",
                &crate::i18n::plural(between, "{n} in-between cel", "{n} in-between cels", &[]),
            ),
            (
                "layers",
                &crate::i18n::plural(layers, "{n} layer", "{n} layers", &[]),
            ),
        ],
    ));
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui
            .add_enabled(
                between > 0 && layers > 0,
                egui::Button::new(RichText::new(tr("Tween")).strong()),
            )
            .clicked()
            || (enter && between > 0)
        {
            app.tween(*o);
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

    const R: Rgba = [255, 0, 0, 255];

    /// A 9×1 strip, `frames` frames: a dot at x 0 in the first, x 8 in
    /// the last.
    fn strip(frames: usize) -> App {
        let mut d = Document::new(9, 1);
        for _ in 1..frames {
            d.add_frame(1);
        }
        d.buffer_mut(0, 0)[0] = R;
        d.buffer_mut(frames - 1, 0)[8] = R;
        App::with_document(d)
    }

    fn dot(a: &App, f: usize) -> usize {
        a.doc.buffer(f, 0).iter().position(|c| c[3] > 0).unwrap()
    }

    #[test]
    fn easing_curves() {
        for e in Easing::ALL {
            assert_eq!(e.apply(0.0), 0.0);
            assert_eq!(e.apply(1.0), 1.0);
        }
        assert!(Easing::EaseIn.apply(0.5) < 0.5);
        assert!(Easing::EaseOut.apply(0.5) > 0.5);
        assert_eq!(Easing::EaseInOut.apply(0.5), 0.5);
    }

    #[test]
    fn in_betweens_move_the_art() {
        let mut a = strip(5);
        a.tween(TweenOptions::new(0, 4));
        let xs: Vec<usize> = (0..5).map(|f| dot(&a, f)).collect();
        assert_eq!(xs, vec![0, 2, 4, 6, 8]);
        a.undo();
        assert!(a.doc.buffer(2, 0).iter().all(|c| c[3] == 0));

        let mut o = TweenOptions::new(0, 4);
        o.easing = Easing::EaseIn;
        a.tween(o);
        assert!(dot(&a, 1) < 2 && dot(&a, 3) < 6, "slow to start");
    }

    #[test]
    fn frames_can_be_added_between_keys() {
        let mut a = strip(2);
        let o = TweenOptions::new(0, 1);
        assert_eq!(o.insert, 3);
        a.doc.frames[1].cels[0].opacity = 55;
        a.tween(o);
        assert_eq!(a.doc.frames.len(), 5);
        let xs: Vec<usize> = (0..5).map(|f| dot(&a, f)).collect();
        assert_eq!(xs, vec![0, 2, 4, 6, 8]);
        assert_eq!(a.doc.cel(2, 0).opacity, 155, "halfway between 255 and 55");
        assert_eq!(a.selected_frames(), (0, 4));
    }

    #[test]
    fn added_frames_keep_the_other_layers() {
        let mut a = strip(2);
        a.doc.add_layer(0, "back");
        a.doc.buffer_mut(0, 0)[4] = [9, 9, 9, 255];
        a.layer = 1;
        a.tween(TweenOptions::new(0, 1));
        assert_eq!(
            a.doc.buffer(2, 0)[4],
            [9, 9, 9, 255],
            "linked to the first key"
        );
        assert_eq!(a.doc.link_count(0, 0), 4);
    }

    #[test]
    fn switching_halfway_shows_the_last_key() {
        let mut a = strip(5);
        a.doc.buffer_mut(4, 0)[8] = [0, 0, 255, 255];
        let mut o = TweenOptions::new(0, 4);
        o.swap_halfway = true;
        a.tween(o);
        assert_eq!(a.doc.buffer(1, 0)[2], R);
        assert_eq!(a.doc.buffer(3, 0)[6], [0, 0, 255, 255]);
    }
}
