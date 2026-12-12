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

/// The ramps already in a palette: runs of neighbouring swatches whose
/// lightness keeps stepping the same way, with a close hue (ramps are
/// laid out in a row, dark to light or light to dark). Each comes back
/// dark to light, as palette indices; runs shorter than 3 don't count.
///
/// ```text
/// for each swatch, start a run (if it isn't in one already):
///     extend it while the next swatch is
///         opaque, a step of 2 to 40% lightness the same way as the run,
///         and within 45° of hue (or both nearly grey)
///     keep it if it's 3 or more long
/// ```
pub fn find_ramps(pal: &[Rgba]) -> Vec<Vec<usize>> {
    let hsl: Vec<(f32, f32, f32)> = pal.iter().map(|&c| rgb_to_hsl(c)).collect();
    let close = |a: usize, b: usize, dir: f32| -> bool {
        let ((h0, s0, l0), (h1, s1, l1)) = (hsl[a], hsl[b]);
        let dl = l1 - l0;
        let grey = s0 < 0.12 && s1 < 0.12;
        let hue_ok = grey || (s0 >= 0.12 && s1 >= 0.12 && turn(h0, h1).abs() <= 45.0);
        pal[a][3] == 255
            && pal[b][3] == 255
            && (0.02..=0.4).contains(&dl.abs())
            && (dir == 0.0 || dl.signum() == dir)
            && hue_ok
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < pal.len() {
        let mut j = i;
        let mut dir = 0.0;
        while j + 1 < pal.len() && close(j, j + 1, dir) {
            dir = (hsl[j + 1].2 - hsl[j].2).signum();
            j += 1;
        }
        if j + 1 - i >= 3 {
            let mut run: Vec<usize> = (i..=j).collect();
            if dir < 0.0 {
                run.reverse();
            }
            out.push(run);
            i = j + 1;
        } else {
            i += 1;
        }
    }
    out
}

impl App {
    /// The ramps the Shading ink steps along: the Shift+clicked range if
    /// there is one, else every ramp found in the palette (else the whole
    /// palette as one).
    pub fn shading_ramps(&self) -> Vec<Vec<Rgba>> {
        if self.palette_range.is_some() {
            return vec![self.ramp()];
        }
        let found = find_ramps(&self.doc.palette);
        if found.is_empty() {
            return vec![self.doc.palette.clone()];
        }
        found
            .into_iter()
            .map(|r| r.into_iter().map(|i| self.doc.palette[i]).collect())
            .collect()
    }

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

impl App {
    /// The Shading ink's options: which ramps it steps along.
    pub fn shading_options(&mut self, ui: &mut egui::Ui) {
        ui.weak(tr(
            "Left: the ramp's next colour (usually lighter), right: the one before (usually darker). Pixels in no ramp are left alone.",
        ));
        if self.palette_range.is_some() {
            ui.label(tr("Ramp: the Shift+clicked range"));
            if ui
                .button(tr("Use every ramp"))
                .on_hover_text(tr(
                    "Shade each pixel along its own ramp, found in the palette",
                ))
                .clicked()
            {
                self.palette_range = None;
            }
        } else {
            let ramps = self.shading_ramps();
            let found = !find_ramps(&self.doc.palette).is_empty();
            ui.label(if found {
                crate::i18n::trf(
                    "Every ramp in the palette: {n} found",
                    &[("n", &ramps.len())],
                )
            } else {
                tr("No ramps found: the whole palette is one ramp").to_string()
            })
            .on_hover_text(tr(
                "Shift+click two swatches to shade along one range instead",
            ));
            for r in ramps.iter().filter(|_| found).take(10) {
                strip(ui, r, 14.0);
            }
        }
    }
}

// --- hue-shifting art that's already drawn -----------------------------------

/// Hue-shift the shading of art that's already drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HueShift {
    /// Degrees the hue turns at the darkest and lightest, 0…90.
    pub strength: i32,
    /// Snap the new colours to the nearest palette colour.
    pub keep_palette: bool,
    pub frames: crate::anim_helpers::FrameScope,
}

impl Default for HueShift {
    fn default() -> Self {
        Self {
            strength: 30,
            keep_palette: false,
            frames: Default::default(),
        }
    }
}

/// The middle lightness of the art's coloured pixels: shading darker
/// than this cools, lighter warms.
pub fn mid_lightness(px: &[Rgba]) -> f32 {
    let (mut sum, mut n) = (0.0, 0.0);
    for &c in px {
        let (_, s, l) = rgb_to_hsl(c);
        if c[3] > 0 && s >= 0.08 {
            sum += l;
            n += 1.0;
        }
    }
    if n > 0.0 {
        sum / n
    } else {
        0.5
    }
}

/// `c` with its hue turned by how far its lightness is from `mid`:
/// shadows toward blue (240°), highlights toward yellow (60°), each by up
/// to half of `strength` degrees. Greys and clear pixels stay as they are.
///
/// ```text
/// t = clamp((l − mid) / 0.5, −1, 1)
/// h = h + |t| × strength/2 toward (t > 0 ? yellow : blue), never past it
/// ```
pub fn hue_shift(c: Rgba, mid: f32, strength: f32) -> Rgba {
    let (h, s, l) = rgb_to_hsl(c);
    if c[3] == 0 || s < 0.08 {
        return c;
    }
    let t = ((l - mid) / 0.5).clamp(-1.0, 1.0);
    let toward = if t >= 0.0 { 60.0 } else { 240.0 };
    let d = turn(h, toward);
    let h = h + d.signum() * (t.abs() * strength / 2.0).min(d.abs());
    let [r, g, b] = hsl_to_rgb(h, s, l);
    [r, g, b, c[3]]
}

/// Every colour of `px` and what it becomes.
fn shift_table(
    px: &[Rgba],
    mid: f32,
    o: &HueShift,
    palette: &[Rgba],
) -> std::collections::HashMap<Rgba, Rgba> {
    let mut table = std::collections::HashMap::new();
    for &c in px {
        table.entry(c).or_insert_with(|| {
            let n = hue_shift(c, mid, o.strength as f32);
            if o.keep_palette && n != c && !palette.is_empty() {
                crate::palette::snap(palette, n)
            } else {
                n
            }
        });
    }
    table
}

impl App {
    /// Hue-shift the current layer on the frames `o.frames` covers, as one
    /// undo step. The middle lightness comes from the current frame, so
    /// every frame shifts alike.
    pub fn apply_hue_shift(&mut self, o: &HueShift) {
        if let Some(why) = self.layer_blocked() {
            return self.notify(why);
        }
        let frames = self.scope_frames(o.frames);
        let layer = self.layer;
        let mid = mid_lightness(self.doc.buffer(self.frame, layer));
        let mask = self.selection.clone();
        let o = *o;
        let palette = self.doc.palette.clone();
        self.structural_named(Some(tr("Hue-shift shading")), |d| {
            let w = d.width;
            let mut done = Vec::new();
            for f in frames {
                let image = d.cel(f, layer).image;
                if done.contains(&image) {
                    continue;
                }
                done.push(image);
                let table = shift_table(d.buffer(f, layer), mid, &o, &palette);
                let buf = d.buffer_mut(f, layer);
                for (i, p) in buf.iter_mut().enumerate() {
                    let q = ((i as u32 % w) as i32, (i as u32 / w) as i32);
                    if mask.as_ref().is_none_or(|s| s.contains(q)) {
                        *p = table[p];
                    }
                }
            }
        });
    }
}

pub(crate) fn hue_shift_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    o: &mut HueShift,
    enter: bool,
    esc: bool,
) -> Choice {
    ui.heading(tr("Hue-shift shading"));
    ui.weak(tr(
        "Turn the shadows toward blue and the highlights toward yellow, the way pixel artists shade by hand: flat ramps come alive.",
    ));
    ui.add_space(6.0);
    egui::Grid::new("hue-shift-fields")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            ui.label(tr("Strength"));
            ui.add(egui::Slider::new(&mut o.strength, 0..=90).suffix("°"))
                .on_hover_text(tr(
                    "How far the hue turns at the darkest and lightest colours",
                ));
            ui.end_row();
            ui.label(tr("Palette"));
            ui.checkbox(&mut o.keep_palette, tr("Keep to the palette"))
                .on_hover_text(tr("Use the nearest palette colour for each new one"));
            ui.end_row();
            if app.doc.frames.len() > 1 {
                use crate::anim_helpers::FrameScope;
                ui.label(tr("Frames"));
                ui.horizontal(|ui| {
                    for s in [FrameScope::This, FrameScope::Selected, FrameScope::All] {
                        ui.selectable_value(&mut o.frames, s, s.label());
                    }
                });
                ui.end_row();
            }
        });
    if app.selection.is_some() {
        ui.weak(tr("Only inside the selection."));
    }
    // before and after, side by side
    let (w, h) = (app.doc.width, app.doc.height);
    let px = app.doc.buffer(app.frame, app.layer);
    let table = shift_table(px, mid_lightness(px), o, &app.doc.palette);
    let scale = (180.0 / w.max(h) as f32).clamp(1.0, 8.0);
    let size = Vec2::new(w as f32, h as f32) * scale;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        for after in [false, true] {
            ui.vertical(|ui| {
                ui.weak(if after { tr("After") } else { tr("Before") });
                let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                let p = ui.painter();
                p.rect_filled(rect, 0.0, Color32::from_gray(45));
                for (i, c) in px.iter().enumerate() {
                    let c = if after { table[c] } else { *c };
                    if c[3] > 0 {
                        let at = rect.min
                            + Vec2::new((i as u32 % w) as f32, (i as u32 / w) as f32) * scale;
                        p.rect_filled(
                            egui::Rect::from_min_size(at, Vec2::splat(scale)),
                            0.0,
                            Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]),
                        );
                    }
                }
            });
        }
    });
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui.button(RichText::new(tr("Apply")).strong()).clicked() || enter {
            app.apply_hue_shift(o);
            choice = Choice::Close;
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            choice = Choice::Close;
        }
    });
    choice
}

/// A ramp as a row of small swatches.
fn strip(ui: &mut egui::Ui, colours: &[Rgba], size: f32) {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(size * colours.len() as f32, size),
        egui::Sense::hover(),
    );
    for (k, c) in colours.iter().enumerate() {
        let r = egui::Rect::from_min_size(
            rect.min + Vec2::new(k as f32 * size, 0.0),
            Vec2::splat(size),
        );
        ui.painter()
            .rect_filled(r, 0.0, Color32::from_rgb(c[0], c[1], c[2]));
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
    fn ramps_are_found_in_palette_order() {
        let a = ramp(&RampOptions::new([60, 160, 80, 255])); // dark → light
        let mut b = ramp(&RampOptions::new([200, 60, 40, 255]));
        b.reverse(); // light → dark
        let mut pal = a.clone();
        pal.push([255, 0, 255, 255]); // a stray
        pal.extend(b.iter().copied());
        pal.extend([
            [40, 40, 40, 255],
            [110, 110, 110, 255],
            [180, 180, 180, 255],
        ]); // greys
        let found = find_ramps(&pal);
        assert_eq!(found.len(), 3, "{found:?}");
        assert_eq!(found[0], (0..6).collect::<Vec<_>>());
        assert_eq!(
            found[1],
            (7..13).rev().collect::<Vec<_>>(),
            "turned dark to light"
        );
        assert_eq!(found[2], vec![13, 14, 15]);
    }

    #[test]
    fn shading_steps_each_pixel_along_its_own_ramp() {
        use crate::tools::{Ink, Tool};
        let greens = ramp(&RampOptions::new([60, 160, 80, 255]));
        let reds = ramp(&RampOptions::new([200, 60, 40, 255]));
        let mut app = App::with_document(Document::new(4, 1));
        app.set_palette(greens.iter().chain(&reds).copied().collect());
        let row = app.doc.buffer_mut(0, 0);
        row[0] = greens[2];
        row[1] = reds[2];
        row[2] = [255, 0, 255, 255]; // in no ramp
        app.tool = Tool::Pencil;
        app.opts.ink = Ink::Shading;
        app.palette_range = None;
        app.press((0, 0), false, eframe::egui::Modifiers::NONE);
        app.drag((3, 0), eframe::egui::Modifiers::NONE);
        app.release();
        let row = app.doc.buffer(0, 0);
        assert_eq!(row[0], greens[3]);
        assert_eq!(
            row[1], reds[3],
            "its own ramp, not the next colour in the palette"
        );
        assert_eq!(row[2], [255, 0, 255, 255]);
        assert_eq!(row[3], [0, 0, 0, 0]);
    }

    #[test]
    fn hue_shift_cools_shadows_and_warms_highlights() {
        let base = [60, 160, 80, 255]; // green, hue ~130°
        let flat = ramp(&RampOptions {
            hue_shift: 0,
            ..RampOptions::new(base)
        });
        let mut app = App::with_document(Document::new(6, 1));
        app.doc.buffer_mut(0, 0).copy_from_slice(&flat);
        let mid = mid_lightness(app.doc.buffer(0, 0));
        let o = HueShift::default();
        app.apply_hue_shift(&o);
        let after = app.doc.buffer(0, 0).to_vec();
        let h = |c: Rgba| rgb_to_hsl(c).0;
        assert!(
            h(after[0]) > h(flat[0]) + 5.0,
            "the darkest turns toward blue"
        );
        assert!(h(after[5]) < h(flat[5]) - 5.0, "the lightest toward yellow");
        for (a, b) in after.iter().zip(&flat) {
            assert!(
                (rgb_to_hsl(*a).2 - rgb_to_hsl(*b).2).abs() < 0.02,
                "lightness kept"
            );
        }
        assert!(mid > 0.2 && mid < 0.8);
        app.undo();
        assert_eq!(app.doc.buffer(0, 0), &flat[..]);
        // kept to the palette: every colour is a palette colour
        app.apply_hue_shift(&HueShift {
            keep_palette: true,
            ..o
        });
        assert!(app
            .doc
            .buffer(0, 0)
            .iter()
            .all(|c| app.doc.palette.contains(c)));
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
