//! The palette ramp generator: a run of shades from one colour, with the
//! hue shifting as it goes (shadows cooler, highlights warmer), as pixel
//! artists build ramps by hand.

use crate::i18n::tr;
use eframe::egui::{self, Color32, RichText, Vec2};

use crate::adjust::{hsl_to_rgb, rgb_to_hsl};
use crate::app::App;
use crate::dialogs::Choice;
use crate::document::Rgba;

/// How to build a ramp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RampOptions {
    pub base: Rgba,
    /// How many colours, 2…16. The base sits in the middle.
    pub steps: u32,
    /// Degrees the hue turns from the darkest to the lightest, 0…90.
    pub hue_shift: i32,
    /// How far lightness spreads either side of the base, 0…100 (%).
    pub spread: i32,
    /// Saturation change at the ends, −100…100 (%): pixel art ramps
    /// usually lose a little toward the ends.
    pub saturation: i32,
}

impl RampOptions {
    pub fn new(base: Rgba) -> Self {
        Self {
            base,
            steps: 6,
            hue_shift: 30,
            spread: 70,
            saturation: -20,
        }
    }
}

/// The signed shortest turn from hue `a` to hue `b`, in degrees.
fn turn(a: f32, b: f32) -> f32 {
    (b - a + 540.0).rem_euclid(360.0) - 180.0
}

/// Dark to light. Lighter shades turn toward yellow (60°), darker ones
/// toward blue (240°), each by up to half of `hue_shift`.
///
/// ```text
/// for i in 0..steps:
///     t = i / (steps − 1) × 2 − 1                  # −1 darkest … +1 lightest
///     l = base l + t × spread × (room above or below)
///     h = base h + |t| × shift/2 toward (t > 0 ? yellow : blue)
///     s = base s × (1 + |t| × saturation)
/// ```
pub fn ramp(o: &RampOptions) -> Vec<Rgba> {
    let (h, s, l) = rgb_to_hsl(o.base);
    let n = o.steps.clamp(2, 16);
    let spread = o.spread.clamp(0, 100) as f32 / 100.0;
    let half_shift = o.hue_shift.clamp(0, 180) as f32 / 2.0;
    (0..n)
        .map(|i| {
            let t = i as f32 / (n - 1) as f32 * 2.0 - 1.0;
            let l = if t >= 0.0 {
                l + t * spread * (1.0 - l)
            } else {
                l + t * spread * l
            };
            let toward = if t >= 0.0 { 60.0 } else { 240.0 };
            let d = turn(h, toward);
            let h = h + d.signum() * (t.abs() * half_shift).min(d.abs());
            let s = (s * (1.0 + t.abs() * o.saturation as f32 / 100.0)).clamp(0.0, 1.0);
            let [r, g, b] = hsl_to_rgb(h, s, l.clamp(0.0, 1.0));
            [r, g, b, 255]
        })
        .collect()
}

impl App {
    /// Add a ramp to the end of the palette (one undo step) and make it
    /// the shading ramp.
    pub fn add_ramp(&mut self, colours: Vec<Rgba>) {
        let start = self.doc.palette.len();
        let mut new = self.doc.palette.clone();
        new.extend(colours.iter().copied());
        let n = colours.len();
        self.set_palette(new);
        self.palette_range = Some((start, start + n - 1));
        self.notify(crate::i18n::trf(
            "Added a {n}-colour ramp; it's the shading ramp now",
            &[("n", &n)],
        ));
    }
}

fn swatches(ui: &mut egui::Ui, colours: &[Rgba]) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let w = (300.0 / colours.len() as f32).min(36.0);
        for c in colours {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 36.0), egui::Sense::hover());
            ui.painter()
                .rect_filled(r, 0.0, Color32::from_rgb(c[0], c[1], c[2]));
            resp.on_hover_text(format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]));
        }
    });
}

pub(crate) fn ramp_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    o: &mut RampOptions,
    enter: bool,
    esc: bool,
) -> Choice {
    ui.heading(tr("New ramp"));
    ui.add_space(6.0);
    egui::Grid::new("ramp-fields")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            ui.label(tr("From"));
            ui.horizontal(|ui| {
                ui.color_edit_button_srgba_unmultiplied(&mut o.base);
                if ui.small_button(tr("primary")).clicked() {
                    o.base = app.primary;
                }
            });
            ui.end_row();
            ui.label(tr("Colours"));
            ui.add(egui::Slider::new(&mut o.steps, 2..=16));
            ui.end_row();
            ui.label(tr("Hue shift"));
            ui.add(egui::Slider::new(&mut o.hue_shift, 0..=90).suffix("°"))
                .on_hover_text(tr("Shadows turn toward blue, highlights toward yellow"));
            ui.end_row();
            ui.label(tr("Light spread"));
            ui.add(egui::Slider::new(&mut o.spread, 0..=100).suffix("%"));
            ui.end_row();
            ui.label(tr("Saturation at ends"));
            ui.add(egui::Slider::new(&mut o.saturation, -100..=100).suffix("%"));
            ui.end_row();
        });
    ui.add_space(8.0);
    let colours = ramp(o);
    swatches(ui, &colours);
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui
            .button(RichText::new(tr("Add to palette")).strong())
            .clicked()
            || enter
        {
            app.add_ramp(colours);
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
    fn ramps_go_dark_to_light_and_shift_hue() {
        let o = RampOptions::new([60, 160, 80, 255]); // a green, hue ~130°
        let r = ramp(&o);
        assert_eq!(r.len(), 6);
        let ls: Vec<f32> = r.iter().map(|&c| rgb_to_hsl(c).2).collect();
        assert!(ls.windows(2).all(|w| w[0] < w[1]), "{ls:?}");
        let (h0, h1) = (rgb_to_hsl(r[0]).0, rgb_to_hsl(r[5]).0);
        assert!(h0 > 130.0, "shadow turns toward blue: {h0}");
        assert!(h1 < 130.0, "highlight turns toward yellow: {h1}");
        let flat = ramp(&RampOptions { hue_shift: 0, ..o });
        for c in &flat {
            assert!((rgb_to_hsl(*c).0 - rgb_to_hsl(o.base).0).abs() < 3.0);
        }
    }

    #[test]
    fn grey_ramps_stay_grey() {
        let r = ramp(&RampOptions::new([128, 128, 128, 255]));
        assert!(r.iter().all(|c| c[0] == c[1] && c[1] == c[2]));
    }

    #[test]
    fn adding_a_ramp_sets_the_shading_range() {
        let mut app = App::with_document(Document::new(4, 4));
        let n = app.doc.palette.len();
        app.add_ramp(ramp(&RampOptions::new([200, 60, 40, 255])));
        assert_eq!(app.doc.palette.len(), n + 6);
        assert_eq!(app.palette_range, Some((n, n + 5)));
        assert_eq!(app.ramp().len(), 6);
        app.undo();
        assert_eq!(app.doc.palette.len(), n);
    }
}
