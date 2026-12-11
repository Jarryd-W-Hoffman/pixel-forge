//! Frame timing curves: give a run of frames durations that speed up or
//! slow down smoothly, like a ball slowing as it rises or a character
//! easing into a pose, instead of setting each frame by hand.

use crate::i18n::tr;
use eframe::egui::{self, Color32, RichText, Sense, Vec2};

use crate::app::App;
use crate::dialogs::Choice;
use crate::tween::Easing;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimingOptions {
    /// The first and last frame to time (counted from 0).
    pub from: usize,
    pub to: usize,
    /// Durations at the first and last frame, in ms.
    pub start_ms: u32,
    pub end_ms: u32,
    pub easing: Easing,
}

/// Each frame's duration from `from` to `to`, going from `start_ms` to
/// `end_ms` along the easing curve.
pub fn durations(o: &TimingOptions) -> Vec<u32> {
    let n = o.to.saturating_sub(o.from) + 1;
    (0..n)
        .map(|k| {
            let t = if n == 1 {
                0.0
            } else {
                k as f32 / (n - 1) as f32
            };
            let e = o.easing.apply(t);
            let ms = o.start_ms as f32 + (o.end_ms as f32 - o.start_ms as f32) * e;
            (ms.round() as u32).clamp(10, 10_000)
        })
        .collect()
}

impl App {
    /// Open the Timing dialog for the selected frames, else the loop's,
    /// else every frame.
    pub fn open_timing(&mut self) {
        let n = self.doc.frames.len();
        let (from, to) = match (self.range, self.loop_tag()) {
            (Some((a, b)), _) if a != b => (a.min(b), a.max(b)),
            (_, Some(t)) => (self.doc.tags[t].from, self.doc.tags[t].to),
            _ => (0, n - 1),
        };
        let to = to.min(n - 1);
        self.dialog = Some(crate::files::Dialog::Timing(TimingOptions {
            from,
            to,
            start_ms: self.doc.frames[from].delay_ms,
            end_ms: self.doc.frames[to].delay_ms,
            easing: Easing::EaseIn,
        }));
    }

    /// Set the durations, as one undo step.
    pub fn apply_timing(&mut self, o: &TimingOptions) {
        let ms = durations(o);
        let from = o.from;
        self.structural_named(Some(tr("Frame timing")), |d| {
            for (k, ms) in ms.into_iter().enumerate() {
                if let Some(f) = d.frames.get_mut(from + k) {
                    f.delay_ms = ms;
                }
            }
        });
    }
}

pub fn timing_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    o: &mut TimingOptions,
    enter: bool,
    esc: bool,
) -> Choice {
    let n = app.doc.frames.len();
    ui.heading(tr("Frame timing"));
    ui.add_space(6.0);
    egui::Grid::new("timing-fields")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            ui.label(tr("Frames"));
            ui.horizontal(|ui| {
                let mut a = o.from + 1;
                let mut b = o.to + 1;
                ui.add(egui::DragValue::new(&mut a).range(1..=n));
                ui.label("–");
                ui.add(egui::DragValue::new(&mut b).range(1..=n));
                o.from = a.min(b) - 1;
                o.to = a.max(b) - 1;
            });
            ui.end_row();
            ui.label(tr("First frame"));
            ui.add(
                egui::DragValue::new(&mut o.start_ms)
                    .range(10..=10_000)
                    .suffix(" ms"),
            );
            ui.end_row();
            ui.label(tr("Last frame"));
            ui.add(
                egui::DragValue::new(&mut o.end_ms)
                    .range(10..=10_000)
                    .suffix(" ms"),
            );
            ui.end_row();
            ui.label(tr("Curve"));
            ui.horizontal(|ui| {
                for e in Easing::ALL {
                    ui.selectable_value(&mut o.easing, e, e.label());
                }
            });
            ui.end_row();
        });
    ui.horizontal(|ui| {
        if ui
            .small_button(tr("Slow down"))
            .on_hover_text(tr("Faster at first, longer frames at the end"))
            .clicked()
        {
            let (lo, hi) = (o.start_ms.min(o.end_ms), o.start_ms.max(o.end_ms));
            (o.start_ms, o.end_ms) = (lo, hi.max(lo * 3));
        }
        if ui
            .small_button(tr("Speed up"))
            .on_hover_text(tr("Long frames at first, faster at the end"))
            .clicked()
        {
            let (lo, hi) = (o.start_ms.min(o.end_ms), o.start_ms.max(o.end_ms));
            (o.start_ms, o.end_ms) = (hi.max(lo * 3), lo);
        }
    });
    ui.add_space(6.0);
    // the durations, as bars: taller is longer
    let ms = durations(o);
    let max = ms.iter().copied().max().unwrap_or(1).max(1) as f32;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(300.0, 70.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
    let bw = rect.width() / ms.len().max(1) as f32;
    let accent = ui.visuals().selection.bg_fill;
    for (k, m) in ms.iter().enumerate() {
        let h = (rect.height() - 8.0) * *m as f32 / max;
        let x = rect.left() + k as f32 * bw;
        let bar = egui::Rect::from_min_max(
            egui::pos2(x + 1.0, rect.bottom() - 4.0 - h),
            egui::pos2(x + bw - 1.0, rect.bottom() - 4.0),
        );
        p.rect_filled(bar, 1.0, accent);
    }
    let total: u32 = ms.iter().sum();
    ui.label(
        RichText::new(crate::i18n::trf(
            "{n} frames, {ms} ms in all",
            &[("n", &ms.len()), ("ms", &total)],
        ))
        .color(Color32::GRAY),
    );
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui.button(RichText::new(tr("Apply")).strong()).clicked() || enter {
            app.apply_timing(o);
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

    fn opts(easing: Easing) -> TimingOptions {
        TimingOptions {
            from: 1,
            to: 5,
            start_ms: 50,
            end_ms: 250,
            easing,
        }
    }

    #[test]
    fn durations_follow_the_curve() {
        assert_eq!(
            durations(&opts(Easing::Linear)),
            vec![50, 100, 150, 200, 250]
        );
        let slow = durations(&opts(Easing::EaseIn));
        assert_eq!((slow[0], slow[4]), (50, 250));
        assert!(slow[2] < 150, "ease in stays short for longer: {slow:?}");
        assert!(slow.windows(2).all(|w| w[0] <= w[1]));
        // one frame: just the start
        let one = TimingOptions {
            to: 1,
            ..opts(Easing::Linear)
        };
        assert_eq!(durations(&one), vec![50]);
    }

    #[test]
    fn play_can_loop_just_some_frames() {
        let mut d = Document::new(2, 2);
        for _ in 0..4 {
            d.add_frame(d.frames.len());
        }
        let mut app = App::with_document(d);
        assert_eq!(app.play_sequence(), vec![0, 1, 2, 3, 4]);
        app.loop_frames = Some((1, 3));
        assert_eq!(app.play_sequence(), vec![1, 2, 3]);
        app.toggle_playback(0.0);
        assert_eq!(app.playback.sequence, vec![1, 2, 3]);
        // frames gone: back to everything
        app.stop_playback();
        app.loop_frames = Some((1, 9));
        assert_eq!(app.play_sequence().len(), 5);
    }

    #[test]
    fn applying_is_one_undo_step() {
        let mut d = Document::new(4, 4);
        for _ in 0..6 {
            d.add_frame(d.frames.len());
        }
        let mut app = App::with_document(d);
        app.apply_timing(&opts(Easing::Linear));
        let got: Vec<u32> = app.doc.frames.iter().map(|f| f.delay_ms).collect();
        assert_eq!(got, vec![100, 50, 100, 150, 200, 250, 100]);
        app.undo();
        assert!(app.doc.frames.iter().all(|f| f.delay_ms == 100));
    }
}
