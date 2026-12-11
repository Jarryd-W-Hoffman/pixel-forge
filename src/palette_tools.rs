//! Palette tools: a palette taken from any picture, seeing the art as
//! people with colour blindness do, and checking a palette for colours
//! too close to tell apart.

use std::collections::HashMap;
use std::sync::Arc;

use crate::i18n::{tr, trf};
use eframe::egui::{self, Color32, RichText, Sense, Vec2};

use crate::app::App;
use crate::dialogs::Choice;
use crate::document::Rgba;

// --- colour maths -----------------------------------------------------------

fn to_linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn to_srgb(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

/// A colour in OKLab: lightness and two colour axes, where distance
/// matches how different colours look.
pub fn oklab(c: Rgba) -> [f32; 3] {
    let (r, g, b) = (to_linear(c[0]), to_linear(c[1]), to_linear(c[2]));
    let l = 0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b;
    let m = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
    let s = 0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b;
    let (l, m, s) = (l.cbrt(), m.cbrt(), s.cbrt());
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

/// The distance between two OKLab colours: about 0.02 is just
/// noticeable side by side; under 0.05 is easily mistaken.
fn distance(x: &[f32; 3], y: &[f32; 3]) -> f32 {
    ((x[0] - y[0]).powi(2) + (x[1] - y[1]).powi(2) + (x[2] - y[2]).powi(2)).sqrt()
}

/// How different two colours look.
#[cfg(test)]
fn difference(a: Rgba, b: Rgba) -> f32 {
    distance(&oklab(a), &oklab(b))
}

/// Ways of seeing colour, for previewing the art as others see it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Vision {
    #[default]
    Normal,
    /// No red cones (about 1% of men).
    Protanopia,
    /// No green cones (the most common, about 1% of men; many more have
    /// a milder form).
    Deuteranopia,
    /// No blue cones (rare).
    Tritanopia,
    /// No colour at all: lightness only (also how a value check looks).
    Greyscale,
}

impl Vision {
    pub const ALL: [Vision; 5] = [
        Vision::Normal,
        Vision::Protanopia,
        Vision::Deuteranopia,
        Vision::Tritanopia,
        Vision::Greyscale,
    ];
    pub const DEFICIENT: [Vision; 4] = [
        Vision::Protanopia,
        Vision::Deuteranopia,
        Vision::Tritanopia,
        Vision::Greyscale,
    ];

    pub fn label(self) -> &'static str {
        tr(match self {
            Vision::Normal => "Normal",
            Vision::Protanopia => "Protanopia (no red)",
            Vision::Deuteranopia => "Deuteranopia (no green)",
            Vision::Tritanopia => "Tritanopia (no blue)",
            Vision::Greyscale => "Greyscale",
        })
    }

    pub fn short(self) -> &'static str {
        tr(match self {
            Vision::Normal => "normal",
            Vision::Protanopia => "protan",
            Vision::Deuteranopia => "deutan",
            Vision::Tritanopia => "tritan",
            Vision::Greyscale => "grey",
        })
    }

    /// The colour as seen this way (alpha kept). Machado, Oliveira and
    /// Fernandes (2009) at full severity, applied in linear light.
    pub fn see(self, c: Rgba) -> Rgba {
        let m: [[f32; 3]; 3] = match self {
            Vision::Normal => return c,
            Vision::Protanopia => [
                [0.152_286, 1.052_583, -0.204_868],
                [0.114_503, 0.786_281, 0.099_216],
                [-0.003_882, -0.048_116, 1.051_998],
            ],
            Vision::Deuteranopia => [
                [0.367_322, 0.860_646, -0.227_968],
                [0.280_085, 0.672_501, 0.047_413],
                [-0.011_820, 0.042_940, 0.968_881],
            ],
            Vision::Tritanopia => [
                [1.255_528, -0.076_749, -0.178_779],
                [-0.078_411, 0.930_809, 0.147_602],
                [0.004_733, 0.691_367, 0.303_900],
            ],
            Vision::Greyscale => {
                let y =
                    0.2126 * to_linear(c[0]) + 0.7152 * to_linear(c[1]) + 0.0722 * to_linear(c[2]);
                let g = to_srgb(y);
                return [g, g, g, c[3]];
            }
        };
        let v = [to_linear(c[0]), to_linear(c[1]), to_linear(c[2])];
        let row = |r: [f32; 3]| to_srgb(r[0] * v[0] + r[1] * v[1] + r[2] * v[2]);
        [row(m[0]), row(m[1]), row(m[2]), c[3]]
    }

    /// A whole image seen this way. Each distinct colour is worked out
    /// once (pixel art reuses few).
    pub fn see_all(self, px: &mut [Rgba]) {
        if self == Vision::Normal {
            return;
        }
        let mut memo: HashMap<Rgba, Rgba> = HashMap::new();
        for p in px {
            if p[3] > 0 {
                *p = *memo.entry(*p).or_insert_with(|| self.see(*p));
            }
        }
    }
}

// --- palette from a picture ---------------------------------------------------

/// The colours of a picture and how many pixels use each (a big picture
/// is sampled on a grid, which barely changes the result).
pub fn colour_counts(rgba: &[u8], w: u32, h: u32) -> HashMap<[u8; 3], u32> {
    let step = ((w as u64 * h as u64) as f64 / 250_000.0)
        .sqrt()
        .ceil()
        .max(1.0) as u32;
    let mut counts = HashMap::new();
    for y in (0..h).step_by(step as usize) {
        for x in (0..w).step_by(step as usize) {
            let i = ((y * w + x) * 4) as usize;
            if rgba[i + 3] >= 128 {
                *counts
                    .entry([rgba[i], rgba[i + 1], rgba[i + 2]])
                    .or_insert(0) += 1;
            }
        }
    }
    counts
}

/// The Palette from image dialog's state.
#[derive(Clone, Debug)]
pub struct FromImage {
    pub name: String,
    pub counts: Arc<HashMap<[u8; 3], u32>>,
    pub n: usize,
    pub colours: Vec<Rgba>,
}

impl FromImage {
    pub fn new(name: String, counts: HashMap<[u8; 3], u32>) -> Self {
        let n = counts.len().clamp(2, 16);
        let colours = crate::variants::best_colours(&counts, n);
        Self {
            name,
            counts: Arc::new(counts),
            n,
            colours,
        }
    }
}

impl App {
    /// Pick a picture to take a palette from.
    pub fn palette_from_image(&mut self) {
        if crate::platform::WEB {
            crate::platform::pick(
                crate::platform::Purpose::PaletteImage,
                "Image",
                &["png", "jpg", "jpeg", "gif", "bmp", "webp"],
            );
            return;
        }
        let Some(path) = crate::platform::FileDialog::new()
            .add_filter("Image", &["png", "jpg", "jpeg", "gif", "bmp", "webp"])
            .pick_file()
        else {
            return;
        };
        match std::fs::read(&path) {
            Ok(bytes) => {
                let name = path
                    .file_stem()
                    .map_or("image".into(), |s| s.to_string_lossy().into_owned());
                self.palette_from_bytes(&name, &bytes);
            }
            Err(e) => self.notify(trf(
                "Couldn't read {file}: {error}",
                &[("file", &path.display()), ("error", &e)],
            )),
        }
    }

    pub fn palette_from_bytes(&mut self, name: &str, bytes: &[u8]) {
        match image::load_from_memory(bytes) {
            Ok(img) => {
                let img = img.to_rgba8();
                let counts = colour_counts(img.as_raw(), img.width(), img.height());
                if counts.is_empty() {
                    return self.notify(tr("That picture has no solid colours"));
                }
                self.dialog = Some(crate::files::Dialog::PaletteFromImage(Box::new(
                    FromImage::new(name.to_string(), counts),
                )));
            }
            Err(e) => self.notify(trf(
                "Couldn't read {file}: {error}",
                &[("file", &name), ("error", &e)],
            )),
        }
    }
}

pub fn from_image_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    d: &mut FromImage,
    enter: bool,
    esc: bool,
) -> Choice {
    ui.heading(tr("Palette from image"));
    ui.label(RichText::new(&d.name).weak());
    ui.add_space(6.0);
    let most = d.counts.len().clamp(2, 64);
    ui.horizontal(|ui| {
        ui.label(tr("Colours"));
        if ui.add(egui::Slider::new(&mut d.n, 2..=most)).changed() {
            d.colours = crate::variants::best_colours(&d.counts, d.n);
        }
    });
    ui.weak(tr(
        "The colours that best keep the picture's look (median cut, then k-means).",
    ));
    ui.add_space(6.0);
    swatches(ui, &d.colours, app.vision);
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui
            .button(RichText::new(tr("Use as palette")).strong())
            .clicked()
            || enter
        {
            app.use_palette(d.colours.clone(), &d.name);
            choice = Choice::Close;
        }
        if ui.button(tr("Add to palette")).clicked() {
            for c in d.colours.clone() {
                app.add_palette_colour(c);
            }
            choice = Choice::Close;
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            choice = Choice::Close;
        }
    });
    choice
}

fn swatches(ui: &mut egui::Ui, colours: &[Rgba], vision: Vision) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(2.0);
        for &c in colours {
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
            let s = vision.see(c);
            ui.painter()
                .rect_filled(r, 2.0, Color32::from_rgb(s[0], s[1], s[2]));
            resp.on_hover_text(format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]));
        }
    });
}

// --- palette check --------------------------------------------------------------

/// Two palette colours that look alike: their places in the palette, how
/// alike normally, and which ways of seeing mix them up.
#[derive(Clone, Debug, PartialEq)]
pub struct Clash {
    pub a: usize,
    pub b: usize,
    pub normal: f32,
    pub confused_by: Vec<Vision>,
}

/// Pairs of palette colours closer than `limit` (OKLab), normally or as
/// someone with colour blindness sees them. Closest first. Exact
/// duplicates count too.
pub fn clashes(palette: &[Rgba], limit: f32) -> Vec<Clash> {
    let seen: Vec<Vec<[f32; 3]>> = std::iter::once(Vision::Normal)
        .chain(Vision::DEFICIENT)
        .map(|v| palette.iter().map(|c| oklab(v.see(*c))).collect())
        .collect();
    let dist = distance;
    let mut out = Vec::new();
    for a in 0..palette.len() {
        for b in a + 1..palette.len() {
            let normal = dist(&seen[0][a], &seen[0][b]);
            let confused_by: Vec<Vision> = Vision::DEFICIENT
                .iter()
                .enumerate()
                .filter(|(k, _)| dist(&seen[k + 1][a], &seen[k + 1][b]) < limit)
                .map(|(_, v)| *v)
                .collect();
            if normal < limit || !confused_by.is_empty() {
                out.push(Clash {
                    a,
                    b,
                    normal,
                    confused_by,
                });
            }
        }
    }
    out.sort_by(|x, y| x.normal.total_cmp(&y.normal));
    out
}

pub fn check_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    limit: &mut f32,
    enter: bool,
    esc: bool,
) -> Choice {
    ui.heading(tr("Check palette"));
    ui.weak(tr("Colours that are hard to tell apart, for anyone or for people with colour blindness. Click a pair to pick both colours."));
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(tr("Closer than"));
        ui.add(egui::Slider::new(limit, 0.02..=0.15).fixed_decimals(2));
    })
    .response
    .on_hover_text(tr(
        "OKLab distance: about 0.02 is just noticeable side by side",
    ));
    let pal = app.doc.palette.clone();
    let found = clashes(&pal, *limit);
    ui.add_space(4.0);
    if found.is_empty() {
        ui.label(
            RichText::new(tr("Every colour is easy to tell from every other."))
                .color(Color32::from_rgb(140, 220, 140)),
        );
    } else {
        ui.label(trf("{n} close pairs", &[("n", &found.len())]));
    }
    egui::ScrollArea::vertical()
        .max_height(260.0)
        .show(ui, |ui| {
            for c in &found {
                let resp = ui
                    .horizontal(|ui| {
                        for i in [c.a, c.b] {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                            let p = pal[i];
                            ui.painter()
                                .rect_filled(r, 2.0, Color32::from_rgb(p[0], p[1], p[2]));
                        }
                        let who = if c.normal < *limit {
                            tr("anyone").to_string()
                        } else {
                            c.confused_by
                                .iter()
                                .map(|v| v.short())
                                .collect::<Vec<_>>()
                                .join(", ")
                        };
                        ui.label(format!(
                            "{}  ·  {} {:.3}  ·  {}",
                            trf("#{a} and #{b}", &[("a", &(c.a + 1)), ("b", &(c.b + 1))]),
                            tr("apart"),
                            c.normal,
                            who
                        ));
                    })
                    .response
                    .interact(Sense::click());
                if resp.clicked() {
                    app.primary = pal[c.a];
                    app.secondary = pal[c.b];
                }
            }
        });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label(tr("See the canvas as"));
        let mut v = app.vision;
        egui::ComboBox::from_id_salt("check-vision")
            .selected_text(v.label())
            .show_ui(ui, |ui| {
                for o in Vision::ALL {
                    ui.selectable_value(&mut v, o, o.label());
                }
            });
        if v != app.vision {
            app.vision = v;
            app.dirty = true;
        }
    });
    ui.add_space(8.0);
    let mut choice = Choice::Keep;
    if ui.button(tr("Close")).clicked() || enter || esc {
        choice = Choice::Close;
    }
    choice
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_vision_changes_nothing() {
        let c = [12, 200, 77, 255];
        assert_eq!(Vision::Normal.see(c), c);
        // black, white and greys look the same to everyone
        for g in [0u8, 128, 255] {
            for v in Vision::DEFICIENT {
                let s = v.see([g, g, g, 255]);
                assert!(
                    s.iter().take(3).all(|x| x.abs_diff(g) <= 2),
                    "{v:?} {g} → {s:?}"
                );
            }
        }
    }

    #[test]
    fn red_and_green_merge_without_red_or_green_cones() {
        let red = [200, 60, 50, 255];
        let green = [90, 140, 40, 255];
        // the colour part (not lightness, which they still see)
        let hue_gap = |a: Rgba, b: Rgba| {
            let (x, y) = (oklab(a), oklab(b));
            ((x[1] - y[1]).powi(2) + (x[2] - y[2]).powi(2)).sqrt()
        };
        let normal = hue_gap(red, green);
        for v in [Vision::Protanopia, Vision::Deuteranopia] {
            let d = hue_gap(v.see(red), v.see(green));
            assert!(d < normal / 3.0, "{v:?}: {d} vs {normal}");
        }
        assert!(difference(red, green) > 0.2);
        // but blue and yellow stay apart for them
        let (blue, yellow) = ([40, 60, 220, 255], [230, 210, 40, 255]);
        assert!(
            difference(
                Vision::Deuteranopia.see(blue),
                Vision::Deuteranopia.see(yellow)
            ) > 0.3
        );
    }

    #[test]
    fn whole_images_keep_alpha_and_clear_pixels() {
        let mut px = vec![[255, 0, 0, 128], [0, 0, 0, 0]];
        Vision::Greyscale.see_all(&mut px);
        assert_eq!(px[0][3], 128);
        assert_eq!(px[0][0], px[0][1]);
        assert_eq!(px[1], [0, 0, 0, 0]);
    }

    #[test]
    fn oklab_is_sane() {
        let w = oklab([255, 255, 255, 255]);
        assert!((w[0] - 1.0).abs() < 0.001 && w[1].abs() < 0.001 && w[2].abs() < 0.001);
        assert!(oklab([0, 0, 0, 255])[0].abs() < 0.001);
        assert!(difference([0, 0, 0, 255], [255, 255, 255, 255]) > 0.99);
    }

    #[test]
    fn checking_finds_lookalikes() {
        let pal = vec![
            [200, 60, 50, 255], // red
            [90, 140, 40, 255], // green: like the red without red/green cones
            [20, 20, 30, 255],  // near black
            [22, 22, 32, 255],  // nearly the same near black
            [240, 240, 240, 255],
        ];
        let found = clashes(&pal, 0.05);
        let near_blacks = found.iter().find(|c| (c.a, c.b) == (2, 3)).unwrap();
        assert!(near_blacks.normal < 0.05);
        let red_green = found.iter().find(|c| (c.a, c.b) == (0, 1)).unwrap();
        assert!(red_green.normal > 0.05);
        assert!(red_green.confused_by.contains(&Vision::Deuteranopia));
        assert_eq!(found[0].a, 2, "closest first");
        assert!(!found
            .iter()
            .any(|c| c.b == 4 && c.a != 4 && c.normal > 0.5 && c.confused_by.is_empty()));
    }

    #[test]
    fn pictures_give_their_main_colours() {
        // a picture: three quarters blue, a quarter orange
        let mut rgba = Vec::new();
        for i in 0..400 {
            rgba.extend(if i % 4 == 0 {
                [250, 140, 30, 255]
            } else {
                [30, 60, 200, 255]
            });
        }
        let counts = colour_counts(&rgba, 20, 20);
        let d = FromImage::new("pic".into(), counts);
        assert_eq!(d.colours.len(), 2);
        assert!(d.colours.contains(&[250, 140, 30, 255]));
        // a big picture is sampled, not read whole
        let big = vec![255u8; 2000 * 2000 * 4];
        let c = colour_counts(&big, 2000, 2000);
        assert!(c[&[255, 255, 255]] <= 250_000);
    }
}
