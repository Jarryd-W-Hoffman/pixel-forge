//! Colour adjustments: hue/saturation/lightness, brightness/contrast,
//! curves and invert, on a cel, a layer, everything, or the palette.
//! The dialog previews on the canvas as you drag.

use crate::i18n::tr;
use std::collections::BTreeSet;

use eframe::egui::{self, Color32, Pos2, RichText, Sense, Stroke, Vec2};

use crate::app::App;
use crate::colour::Scope;
use crate::dialogs::Choice;
use crate::document::{Document, Rgba};
use crate::files::Dialog;
use crate::palette;

/// Which channels a curve changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Rgb,
    Red,
    Green,
    Blue,
    Alpha,
}

impl Channel {
    pub const ALL: [Channel; 5] = [
        Channel::Rgb,
        Channel::Red,
        Channel::Green,
        Channel::Blue,
        Channel::Alpha,
    ];

    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            Channel::Rgb => "RGB",
            Channel::Red => "Red",
            Channel::Green => "Green",
            Channel::Blue => "Blue",
            Channel::Alpha => "Alpha",
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Adjustment {
    /// Degrees, and −100…100 for saturation and lightness.
    HueSat {
        hue: i32,
        saturation: i32,
        lightness: i32,
    },
    /// −100…100 each.
    BrightContrast {
        brightness: i32,
        contrast: i32,
    },
    /// Points (input, output), sorted by input, the first at 0 and the
    /// last at 255.
    Curves {
        channel: Channel,
        points: Vec<(u8, u8)>,
    },
    Invert,
}

impl Adjustment {
    pub fn title(&self) -> &'static str {
        crate::i18n::tr(match self {
            Adjustment::HueSat { .. } => "Hue / saturation",
            Adjustment::BrightContrast { .. } => "Brightness / contrast",
            Adjustment::Curves { .. } => "Curves",
            Adjustment::Invert => "Invert colours",
        })
    }

    pub fn hue_sat() -> Self {
        Adjustment::HueSat {
            hue: 0,
            saturation: 0,
            lightness: 0,
        }
    }

    pub fn bright_contrast() -> Self {
        Adjustment::BrightContrast {
            brightness: 0,
            contrast: 0,
        }
    }

    pub fn curves() -> Self {
        Adjustment::Curves {
            channel: Channel::Rgb,
            points: vec![(0, 0), (255, 255)],
        }
    }

    /// Changes nothing (the dialog's starting point).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn is_identity(&self) -> bool {
        match self {
            Adjustment::HueSat {
                hue,
                saturation,
                lightness,
            } => hue % 360 == 0 && *saturation == 0 && *lightness == 0,
            Adjustment::BrightContrast {
                brightness,
                contrast,
            } => *brightness == 0 && *contrast == 0,
            Adjustment::Curves { points, .. } => points.iter().all(|(x, y)| x == y),
            Adjustment::Invert => false,
        }
    }

    /// A function from colour to colour, with any table built once.
    pub fn compile(&self) -> impl Fn(Rgba) -> Rgba + '_ {
        let lut = match self {
            Adjustment::Curves { points, .. } => curve_table(points),
            _ => [0u8; 256],
        };
        move |c: Rgba| {
            if c[3] == 0 {
                return c;
            }
            match self {
                Adjustment::HueSat {
                    hue,
                    saturation,
                    lightness,
                } => {
                    let (h, s, l) = rgb_to_hsl(c);
                    let s = towards(s, *saturation as f32 / 100.0);
                    let l = towards(l, *lightness as f32 / 100.0);
                    let rgb = hsl_to_rgb((h + *hue as f32).rem_euclid(360.0), s, l);
                    [rgb[0], rgb[1], rgb[2], c[3]]
                }
                Adjustment::BrightContrast {
                    brightness,
                    contrast,
                } => {
                    let k = *contrast as f32 / 100.0;
                    let factor = if k >= 0.0 {
                        1.0 / (1.0 - k * 0.99)
                    } else {
                        1.0 + k
                    };
                    let b = *brightness as f32 / 200.0;
                    let f = |v: u8| {
                        let v = (v as f32 / 255.0 - 0.5) * factor + 0.5 + b;
                        (v.clamp(0.0, 1.0) * 255.0).round() as u8
                    };
                    [f(c[0]), f(c[1]), f(c[2]), c[3]]
                }
                Adjustment::Curves { channel, .. } => {
                    let m = |v: u8| lut[v as usize];
                    match channel {
                        Channel::Rgb => [m(c[0]), m(c[1]), m(c[2]), c[3]],
                        Channel::Red => [m(c[0]), c[1], c[2], c[3]],
                        Channel::Green => [c[0], m(c[1]), c[2], c[3]],
                        Channel::Blue => [c[0], c[1], m(c[2]), c[3]],
                        Channel::Alpha => [c[0], c[1], c[2], m(c[3]).max(1)],
                    }
                }
                Adjustment::Invert => [255 - c[0], 255 - c[1], 255 - c[2], c[3]],
            }
        }
    }
}

/// Move `v` (0…1) toward 1 by `k` (0…1), or toward 0 by −k.
fn towards(v: f32, k: f32) -> f32 {
    if k >= 0.0 {
        v + (1.0 - v) * k
    } else {
        v * (1.0 + k)
    }
}

/// Hue in degrees, saturation and lightness 0…1.
pub fn rgb_to_hsl(c: Rgba) -> (f32, f32, f32) {
    let [r, g, b] = [c[0], c[1], c[2]].map(|v| v as f32 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    let d = max - min;
    if d == 0.0 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, s.min(1.0), l)
}

pub fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [u8; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (hp.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    [r, g, b].map(|v| ((v + m).clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// The curve through `points` as a table, smooth but never overshooting
/// (a monotone cubic, Fritsch–Carlson), so a rising curve keeps rising.
pub fn curve_table(points: &[(u8, u8)]) -> [u8; 256] {
    let mut pts: Vec<(f32, f32)> = points.iter().map(|&(x, y)| (x as f32, y as f32)).collect();
    pts.sort_by(|a, b| a.0.total_cmp(&b.0));
    pts.dedup_by(|a, b| a.0 == b.0);
    let mut out = [0u8; 256];
    if pts.len() < 2 {
        let y = pts.first().map_or(0.0, |p| p.1);
        return out.map(|_| y as u8);
    }
    let n = pts.len();
    let slopes: Vec<f32> = pts
        .windows(2)
        .map(|w| (w[1].1 - w[0].1) / (w[1].0 - w[0].0))
        .collect();
    let mut m = vec![0.0f32; n];
    m[0] = slopes[0];
    m[n - 1] = slopes[n - 2];
    for i in 1..n - 1 {
        m[i] = if slopes[i - 1] * slopes[i] <= 0.0 {
            0.0
        } else {
            (slopes[i - 1] + slopes[i]) / 2.0
        };
    }
    for i in 0..n - 1 {
        if slopes[i] == 0.0 {
            m[i] = 0.0;
            m[i + 1] = 0.0;
            continue;
        }
        let (a, b) = (m[i] / slopes[i], m[i + 1] / slopes[i]);
        let s = a * a + b * b;
        if s > 9.0 {
            let t = 3.0 / s.sqrt();
            m[i] = t * a * slopes[i];
            m[i + 1] = t * b * slopes[i];
        }
    }
    for (x, o) in out.iter_mut().enumerate() {
        let x = x as f32;
        let y = if x <= pts[0].0 {
            pts[0].1
        } else if x >= pts[n - 1].0 {
            pts[n - 1].1
        } else {
            let i = pts.windows(2).position(|w| x <= w[1].0).unwrap_or(n - 2);
            let (p0, p1) = (pts[i], pts[i + 1]);
            let h = p1.0 - p0.0;
            let t = (x - p0.0) / h;
            let (t2, t3) = (t * t, t * t * t);
            (2.0 * t3 - 3.0 * t2 + 1.0) * p0.1
                + (t3 - 2.0 * t2 + t) * h * m[i]
                + (-2.0 * t3 + 3.0 * t2) * p1.1
                + (t3 - t2) * h * m[i + 1]
        };
        *o = y.round().clamp(0.0, 255.0) as u8;
    }
    out
}

/// What an adjustment changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Pixels(Scope),
    /// The palette, and every pixel painted with one of its colours.
    Palette,
}

/// Apply `adj` to `doc`. `inside` limits a cel to the selection.
pub fn adjust_document(
    doc: &mut Document,
    adj: &Adjustment,
    target: Target,
    (frame, layer): (usize, usize),
    inside: Option<&dyn Fn(usize) -> bool>,
) {
    let f = adj.compile();
    match target {
        Target::Palette => {
            let old = doc.palette.clone();
            let new: Vec<Rgba> = old.iter().map(|&c| f(c)).collect();
            // only pixels painted with a palette colour change (remap
            // would snap the rest)
            for img in doc
                .images
                .iter_mut()
                .filter(|i| i.iter().any(|p| old.contains(p)))
            {
                for px in crate::document::Image::make_mut(img).iter_mut() {
                    if let Some(i) = old.iter().position(|c| c == px) {
                        *px = new[i];
                    }
                }
            }
            doc.palette = new;
        }
        Target::Pixels(scope) => {
            let images: BTreeSet<usize> = match scope {
                Scope::Cel => [doc.cel(frame, layer).image].into(),
                Scope::Layer => (0..doc.frames.len())
                    .map(|fr| doc.cel(fr, layer).image)
                    .collect(),
                Scope::All => (0..doc.images.len()).collect(),
            };
            let snap = doc.indexed.then(|| doc.palette.clone());
            for i in images {
                for (p, px) in crate::document::Image::make_mut(&mut doc.images[i])
                    .iter_mut()
                    .enumerate()
                {
                    if inside.is_some_and(|ok| !ok(p)) {
                        continue;
                    }
                    let c = f(*px);
                    *px = match &snap {
                        Some(pal) if c[3] != 0 => palette::snap(pal, c),
                        _ => c,
                    };
                }
            }
        }
    }
}

impl App {
    fn adjusted(&self, base: &Document, adj: &Adjustment, target: Target) -> Document {
        let mut doc = base.clone();
        let sel = self
            .selection
            .clone()
            .filter(|_| target == Target::Pixels(Scope::Cel));
        let w = doc.width;
        let inside = move |i: usize| {
            sel.as_ref()
                .is_none_or(|s| s.contains(((i as u32 % w) as i32, (i as u32 / w) as i32)))
        };
        adjust_document(
            &mut doc,
            adj,
            target,
            (self.frame, self.layer),
            Some(&inside),
        );
        doc
    }

    /// Apply an adjustment as one undoable step.
    pub fn adjust(&mut self, adj: &Adjustment, target: Target) {
        let doc = self.adjusted(&self.doc, adj, target);
        if doc.images != self.doc.images || doc.palette != self.doc.palette {
            self.structural_named(Some(adj.title()), move |d| *d = doc);
        }
    }

    /// Open the dialog for `adj` (Invert has none: it just happens).
    pub fn open_adjust(&mut self, adj: Adjustment) {
        self.commit_floating();
        self.cancel_gesture();
        let target = if self.doc.layers[self.layer].group {
            Target::Pixels(Scope::All)
        } else {
            Target::Pixels(Scope::Cel)
        };
        if adj == Adjustment::Invert {
            return self.adjust(&adj, target);
        }
        self.dialog = Some(Dialog::Adjust {
            adj,
            target,
            original: Box::new(self.doc.clone()),
            shown: None,
        });
    }
}

/// Draw the curve editor; returns whether it changed.
fn curve_editor(ui: &mut egui::Ui, points: &mut Vec<(u8, u8)>, channel: Channel) -> bool {
    let size = 220.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click_and_drag());
    let painter = ui.painter_at(rect.expand(4.0));
    painter.rect_filled(rect, 2.0, Color32::from_gray(28));
    for i in 1..4 {
        let t = i as f32 / 4.0;
        let g = Stroke::new(1.0, Color32::from_gray(50));
        painter.line_segment(
            [
                rect.lerp_inside(Vec2::new(t, 0.0)),
                rect.lerp_inside(Vec2::new(t, 1.0)),
            ],
            g,
        );
        painter.line_segment(
            [
                rect.lerp_inside(Vec2::new(0.0, t)),
                rect.lerp_inside(Vec2::new(1.0, t)),
            ],
            g,
        );
    }
    let to_screen =
        |(x, y): (u8, u8)| rect.lerp_inside(Vec2::new(x as f32 / 255.0, 1.0 - y as f32 / 255.0));
    let to_value = |p: Pos2| {
        let v = (p - rect.min) / size;
        (
            (v.x.clamp(0.0, 1.0) * 255.0).round() as u8,
            ((1.0 - v.y).clamp(0.0, 1.0) * 255.0).round() as u8,
        )
    };
    let colour = match channel {
        Channel::Rgb | Channel::Alpha => Color32::from_gray(220),
        Channel::Red => Color32::from_rgb(230, 80, 70),
        Channel::Green => Color32::from_rgb(90, 200, 90),
        Channel::Blue => Color32::from_rgb(80, 140, 240),
    };
    let lut = curve_table(points);
    let line: Vec<Pos2> = (0..=255u8)
        .map(|x| to_screen((x, lut[x as usize])))
        .collect();
    painter.add(egui::Shape::line(line, Stroke::new(2.0, colour)));

    let mut changed = false;
    let id = resp.id.with("dragging");
    let nearest = |p: Pos2, pts: &[(u8, u8)]| {
        pts.iter()
            .enumerate()
            .map(|(i, &q)| (i, to_screen(q).distance(p)))
            .filter(|(_, d)| *d < 10.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    };
    if let Some(p) = resp.interact_pointer_pos() {
        if resp.drag_started() || resp.clicked() {
            let i = nearest(p, points).unwrap_or_else(|| {
                points.push(to_value(p));
                points.sort();
                changed = true;
                let v = to_value(p);
                points.iter().position(|&q| q == v).unwrap_or(0)
            });
            ui.data_mut(|d| d.insert_temp(id, i));
        }
        if resp.dragged() {
            if let Some(i) = ui.data(|d| d.get_temp::<usize>(id)) {
                if i < points.len() {
                    let last = points.len() - 1;
                    let (mut x, y) = to_value(p);
                    // the ends stay at the ends; others stay between their
                    // neighbours
                    if i == 0 {
                        x = 0;
                    } else if i == last {
                        x = 255;
                    } else {
                        x = x.clamp(
                            points[i - 1].0.saturating_add(1),
                            points[i + 1].0.saturating_sub(1),
                        );
                    }
                    if points[i] != (x, y) {
                        points[i] = (x, y);
                        changed = true;
                    }
                }
            }
        }
    }
    if resp.secondary_clicked() {
        if let Some(i) = resp
            .interact_pointer_pos()
            .or(resp.hover_pos())
            .and_then(|p| nearest(p, points))
        {
            if i != 0 && i != points.len() - 1 {
                points.remove(i);
                changed = true;
            }
        }
    }
    for &q in points.iter() {
        painter.circle(
            to_screen(q),
            4.0,
            Color32::from_gray(30),
            Stroke::new(1.5, colour),
        );
    }
    resp.on_hover_text(tr(
        "Drag a point; click to add one, right-click to remove it",
    ));
    changed
}

pub(crate) fn adjust_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    (adj, target, original, shown): (
        &mut Adjustment,
        &mut Target,
        &Document,
        &mut Option<(Adjustment, Target)>,
    ),
    enter: bool,
    esc: bool,
) -> Choice {
    ui.heading(adj.title());
    ui.add_space(6.0);
    match adj {
        Adjustment::HueSat {
            hue,
            saturation,
            lightness,
        } => {
            ui.add(egui::Slider::new(hue, -180..=180).text("hue").suffix("°"));
            ui.add(egui::Slider::new(saturation, -100..=100).text("saturation"));
            ui.add(egui::Slider::new(lightness, -100..=100).text("lightness"));
        }
        Adjustment::BrightContrast {
            brightness,
            contrast,
        } => {
            ui.add(egui::Slider::new(brightness, -100..=100).text("brightness"));
            ui.add(egui::Slider::new(contrast, -100..=100).text("contrast"));
        }
        Adjustment::Curves { channel, points } => {
            ui.horizontal(|ui| {
                for c in Channel::ALL {
                    ui.selectable_value(channel, c, c.label());
                }
            });
            curve_editor(ui, points, *channel);
            ui.add_space(8.0);
            if ui.small_button(tr("Reset curve")).clicked() {
                *points = vec![(0, 0), (255, 255)];
            }
        }
        Adjustment::Invert => {}
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(tr("Apply to"));
        egui::ComboBox::from_id_salt("adjust-target")
            .selected_text(match target {
                Target::Pixels(s) => s.label(),
                Target::Palette => "The palette",
            })
            .show_ui(ui, |ui| {
                for s in Scope::ALL {
                    ui.selectable_value(target, Target::Pixels(s), s.label());
                }
                ui.selectable_value(target, Target::Palette, tr("The palette"))
                    .on_hover_text(tr(
                        "Changes the palette, and every pixel painted with its colours",
                    ));
            });
    });
    if *target == Target::Pixels(Scope::Cel) && app.selection.is_some() {
        ui.weak(tr("Only inside the selection."));
    }
    if app.doc.indexed && matches!(target, Target::Pixels(_)) {
        ui.weak(tr("Indexed mode: colours snap to the palette. Choose “The palette” to change the colours themselves."));
    }
    // live preview, redone only when something changed
    let now = (adj.clone(), *target);
    if shown.as_ref() != Some(&now) {
        app.doc = app.adjusted(original, adj, *target);
        app.dirty = true;
        *shown = Some(now);
    }
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui.button(RichText::new(tr("Apply")).strong()).clicked() || enter {
            app.doc = original.clone();
            app.dirty = true;
            app.adjust(adj, *target);
            choice = Choice::Close;
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            app.doc = original.clone();
            app.dirty = true;
            choice = Choice::Close;
        }
    });
    choice
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsl_round_trips() {
        for c in [
            [255, 0, 0, 255],
            [12, 200, 99, 255],
            [128, 128, 128, 255],
            [250, 240, 3, 255],
        ] {
            let (h, s, l) = rgb_to_hsl(c);
            let back = hsl_to_rgb(h, s, l);
            for k in 0..3 {
                assert!(
                    (back[k] as i32 - c[k] as i32).abs() <= 1,
                    "{c:?} → {back:?}"
                );
            }
        }
    }

    #[test]
    fn adjustments() {
        let red = [255, 0, 0, 200];
        let hue = Adjustment::HueSat {
            hue: 120,
            saturation: 0,
            lightness: 0,
        };
        assert_eq!(hue.compile()(red), [0, 255, 0, 200], "alpha kept");
        let grey = Adjustment::HueSat {
            hue: 0,
            saturation: -100,
            lightness: 0,
        };
        let g = grey.compile()(red);
        assert!(g[0] == g[1] && g[1] == g[2]);
        assert_eq!(
            Adjustment::Invert.compile()([10, 20, 30, 255]),
            [245, 235, 225, 255]
        );
        let flat = Adjustment::BrightContrast {
            brightness: 0,
            contrast: -100,
        };
        assert_eq!(flat.compile()([0, 100, 255, 255]), [128, 128, 128, 255]);
        let clear = [9, 9, 9, 0];
        assert_eq!(
            Adjustment::Invert.compile()(clear),
            clear,
            "clear pixels left alone"
        );
        assert!(Adjustment::curves().is_identity() && Adjustment::hue_sat().is_identity());
    }

    #[test]
    fn curves_are_smooth_and_monotone() {
        let id = curve_table(&[(0, 0), (255, 255)]);
        assert!(id.iter().enumerate().all(|(i, &v)| v as usize == i));
        let lift = curve_table(&[(0, 0), (64, 128), (255, 255)]);
        assert_eq!(lift[64], 128);
        assert!(lift.windows(2).all(|w| w[0] <= w[1]), "never dips");
        assert!(lift[32] > 32 && lift[200] > 200);
        let inverse = curve_table(&[(0, 255), (255, 0)]);
        assert_eq!((inverse[0], inverse[255]), (255, 0));
    }

    #[test]
    fn palette_target_recolours_matching_pixels_and_undoes() {
        let mut app = App::with_document(Document::new(2, 1));
        let first = app.doc.palette[5];
        app.doc.buffer_mut(0, 0)[0] = first;
        app.doc.buffer_mut(0, 0)[1] = [1, 2, 3, 255];
        app.adjust(&Adjustment::Invert, Target::Palette);
        let inv = [255 - first[0], 255 - first[1], 255 - first[2], first[3]];
        assert_eq!(app.doc.palette[5], inv);
        assert_eq!(app.doc.buffer(0, 0)[0], inv);
        assert_eq!(
            app.doc.buffer(0, 0)[1],
            [1, 2, 3, 255],
            "not a palette colour"
        );
        app.undo();
        assert_eq!(app.doc.palette[5], first);
    }

    #[test]
    fn cel_target_keeps_to_the_selection() {
        let mut app = App::with_document(Document::new(2, 1));
        app.doc
            .buffer_mut(0, 0)
            .copy_from_slice(&[[0, 0, 0, 255]; 2]);
        app.selection = Some(crate::selection::Sel::rect(1, 0, 1, 1));
        app.adjust(&Adjustment::Invert, Target::Pixels(Scope::Cel));
        assert_eq!(
            app.doc.buffer(0, 0),
            &[[0, 0, 0, 255], [255, 255, 255, 255]]
        );
    }

    #[test]
    fn dialog_previews_and_cancel_restores() {
        let mut app = App::with_document(Document::new(1, 1));
        app.doc.buffer_mut(0, 0)[0] = [255, 0, 0, 255];
        app.open_adjust(Adjustment::hue_sat());
        let Some(Dialog::Adjust { original, .. }) = &app.dialog else {
            panic!("opened");
        };
        let original = original.clone();
        let mut adj = Adjustment::HueSat {
            hue: 120,
            saturation: 0,
            lightness: 0,
        };
        app.doc = app.adjusted(&original, &adj, Target::Pixels(Scope::Cel));
        assert_eq!(app.doc.buffer(0, 0)[0], [0, 255, 0, 255]);
        app.doc = (*original).clone();
        assert!(!app.history.can_undo());
        app.adjust(&adj, Target::Pixels(Scope::Cel));
        assert!(app.history.can_undo());
        adj = Adjustment::Invert;
        let _ = adj;
    }
}
