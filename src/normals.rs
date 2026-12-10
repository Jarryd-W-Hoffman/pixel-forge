//! Normal maps and the lighting preview.
//!
//! A **normal layer** holds a normal map for the art: each pixel's colour
//! says which way the surface there faces (red: right, green: up, blue:
//! toward you), the "green up" convention Godot and Unity use. Normal
//! layers aren't part of the art: they don't show in the canvas (unless
//! you're on one) or in exports of the art, and sync writes them to their
//! own `_n.png` beside each sheet.
//!
//! The **lighting preview** lights the art on the canvas with a point
//! light, using the normal layers, so you can see the shading a game
//! engine will give it.

use crate::i18n::tr;
use eframe::egui::{self, Color32, Pos2, RichText, Sense, Stroke, Vec2};

use crate::app::App;
use crate::dialogs::Choice;
use crate::document::{blend, mul, Document, LayerInfo, Rgba, TRANSPARENT};

/// The colour of a surface facing straight out: (0, 0, 1).
pub const FLAT: Rgba = [128, 128, 255, 255];

/// A unit normal (x right, y up, z out) as a colour.
pub fn encode(n: [f32; 3]) -> Rgba {
    let c = |v: f32| ((v.clamp(-1.0, 1.0) * 0.5 + 0.5) * 255.0).round() as u8;
    [c(n[0]), c(n[1]), c(n[2]), 255]
}

/// A normal colour back to a unit normal (x right, y up, z out).
pub fn decode(c: Rgba) -> [f32; 3] {
    let v = |b: u8| b as f32 / 127.5 - 1.0;
    normalise([v(c[0]), v(c[1]), v(c[2]).max(0.0)])
}

fn normalise(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len < 1e-6 {
        [0.0, 0.0, 1.0]
    } else {
        [v[0] / len, v[1] / len, v[2] / len]
    }
}

/// How to make a normal map from art.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NormalOptions {
    /// How many pixels in from the edge the surface rises over (0: flat
    /// edges).
    pub bevel: u32,
    /// How much lighter colours stand out from darker ones, 0–100%.
    pub detail: u32,
    /// Darker colours stand out instead.
    pub invert_detail: bool,
    /// How steep the slopes are.
    pub strength: f32,
}

impl Default for NormalOptions {
    fn default() -> Self {
        Self {
            bevel: 3,
            detail: 30,
            invert_detail: false,
            strength: 1.0,
        }
    }
}

/// How far each pixel is from the nearest clear one (or the canvas edge),
/// in steps of 1 (8 neighbours).
fn distance_in(art: &[Rgba], w: usize, h: usize) -> Vec<u32> {
    let far = u32::MAX / 2;
    let mut d: Vec<u32> = art
        .iter()
        .map(|c| if c[3] == 0 { 0 } else { far })
        .collect();
    let at = |d: &Vec<u32>, x: isize, y: isize| -> u32 {
        if x < 0 || y < 0 || x >= w as isize || y >= h as isize {
            0
        } else {
            d[y as usize * w + x as usize]
        }
    };
    // two passes of a chessboard distance transform
    for y in 0..h as isize {
        for x in 0..w as isize {
            let i = y as usize * w + x as usize;
            let m = [(-1, 0), (-1, -1), (0, -1), (1, -1)]
                .iter()
                .map(|(dx, dy)| at(&d, x + dx, y + dy))
                .min()
                .unwrap_or(0);
            d[i] = d[i].min(m + 1);
        }
    }
    for y in (0..h as isize).rev() {
        for x in (0..w as isize).rev() {
            let i = y as usize * w + x as usize;
            let m = [(1, 0), (1, 1), (0, 1), (-1, 1)]
                .iter()
                .map(|(dx, dy)| at(&d, x + dx, y + dy))
                .min()
                .unwrap_or(0);
            d[i] = d[i].min(m + 1);
        }
    }
    d
}

/// A normal map for `art`: clear where the art is clear.
pub fn generate(art: &[Rgba], w: u32, h: u32, o: &NormalOptions) -> Vec<Rgba> {
    let (w, h) = (w as usize, h as usize);
    let dist = distance_in(art, w, h);
    let height: Vec<f32> = art
        .iter()
        .zip(&dist)
        .map(|(c, &d)| {
            if c[3] == 0 {
                return 0.0;
            }
            let bevel = if o.bevel == 0 {
                1.0
            } else {
                d.min(o.bevel) as f32 / o.bevel as f32
            };
            let lum = (0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32) / 255.0;
            let lum = if o.invert_detail { 1.0 - lum } else { lum };
            // the bevel is worth a few pixels of rise; detail adds to it
            bevel * o.bevel.max(1) as f32 * 0.5 + lum * o.detail as f32 / 100.0 * 2.0
        })
        .collect();
    let hgt = |x: isize, y: isize| -> f32 {
        if x < 0 || y < 0 || x >= w as isize || y >= h as isize {
            0.0
        } else {
            height[y as usize * w + x as usize]
        }
    };
    let mut out = vec![TRANSPARENT; w * h];
    for y in 0..h as isize {
        for x in 0..w as isize {
            let i = y as usize * w + x as usize;
            if art[i][3] == 0 {
                continue;
            }
            let dx = (hgt(x + 1, y) - hgt(x - 1, y)) * 0.5;
            let dy = (hgt(x, y + 1) - hgt(x, y - 1)) * 0.5; // screen y, down
                                                            // rising to the right faces left; rising downward faces up
            let n = normalise([-dx * o.strength, dy * o.strength, 1.0]);
            out[i] = encode(n);
        }
    }
    out
}

/// The point light of the lighting preview.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub on: bool,
    /// The light moves with the pointer over the canvas.
    pub follow: bool,
    /// Where it is, in canvas pixels.
    pub x: f32,
    pub y: f32,
    /// How high above the canvas, in pixels.
    pub height: f32,
    /// How far it reaches, in pixels: it's half as bright this far away.
    pub reach: f32,
    /// Light that reaches everywhere, 0–100%.
    pub ambient: u32,
    pub colour: Rgba,
}

impl Default for Light {
    fn default() -> Self {
        Self {
            on: false,
            follow: true,
            x: 0.0,
            y: 0.0,
            height: 12.0,
            reach: 48.0,
            ambient: 25,
            colour: [255, 240, 210, 255],
        }
    }
}

/// `art` lit by `light`, using `normals` (flat where they're clear).
pub fn light(art: &[Rgba], normals: Option<&[Rgba]>, w: u32, light: &Light) -> Vec<Rgba> {
    let ambient = light.ambient as f32 / 100.0;
    let colour = [
        light.colour[0] as f32 / 255.0,
        light.colour[1] as f32 / 255.0,
        light.colour[2] as f32 / 255.0,
    ];
    art.iter()
        .enumerate()
        .map(|(i, c)| {
            if c[3] == 0 {
                return *c;
            }
            let n = match normals.map(|n| n[i]) {
                Some(nc) if nc[3] > 0 => decode(nc),
                _ => [0.0, 0.0, 1.0],
            };
            let (x, y) = ((i as u32 % w) as f32 + 0.5, (i as u32 / w) as f32 + 0.5);
            // to the light, with y up to match the normals
            let l = [light.x - x, y - light.y, light.height];
            let dist = (l[0] * l[0] + l[1] * l[1]).sqrt();
            let l = normalise(l);
            let diffuse = (n[0] * l[0] + n[1] * l[1] + n[2] * l[2]).max(0.0);
            let falloff = 1.0 / (1.0 + (dist / light.reach.max(1.0)).powi(2));
            let k = diffuse * falloff;
            let ch = |j: usize| {
                let v = c[j] as f32 * (ambient + k * colour[j] * (1.0 - ambient) * 1.6);
                v.round().clamp(0.0, 255.0) as u8
            };
            [ch(0), ch(1), ch(2), c[3]]
        })
        .collect()
}

impl Document {
    /// A copy whose art is the normal maps: the normal layers become
    /// ordinary and everything else is hidden. Exported with the same
    /// options, it lines up with the art's sheet.
    pub fn normals_as_art(&self) -> Document {
        let mut d = self.clone();
        for l in &mut d.layers {
            if l.normal {
                l.normal = false;
            } else if !l.group {
                l.visible = false;
            }
        }
        d
    }

    /// Does any layer hold a normal map?
    pub fn has_normals(&self) -> bool {
        self.layers.iter().any(|l| l.normal)
    }

    /// The visible normal layers of `frame`, combined (`None`: there are
    /// none showing).
    pub fn normal_image(&self, frame: usize) -> Option<Vec<Rgba>> {
        let shown: Vec<usize> = (0..self.layers.len())
            .filter(|&l| self.layers[l].normal && self.shown(l))
            .collect();
        if shown.is_empty() {
            return None;
        }
        let mut out = vec![TRANSPARENT; self.len()];
        for l in shown {
            let cel = self.cel(frame, l);
            let a = mul(self.layers[l].opacity, cel.opacity);
            for (dst, src) in out.iter_mut().zip(self.images[cel.image].iter()) {
                *dst = blend(*dst, *src, a);
            }
        }
        Some(out)
    }
}

impl App {
    /// Make a normal map of the art (every frame) on a new normal layer
    /// above the current one, as one undo step.
    pub fn generate_normals(&mut self, o: &NormalOptions) {
        let (w, h) = (self.doc.width, self.doc.height);
        let maps: Vec<Vec<Rgba>> = (0..self.doc.frames.len())
            .map(|f| generate(&self.doc.composite(f), w, h, o))
            .collect();
        let at = self.layer + 1;
        let depth = self.doc.layers[self.layer].depth;
        self.structural_named(Some("Normal map"), |d| {
            d.add_layer(at, "Normals");
            d.layers[at].normal = true;
            d.layers[at].depth = depth;
            for (f, map) in maps.into_iter().enumerate() {
                *d.buffer_mut(f, at) = map;
            }
        });
        self.layer = at;
        if !self.light.on {
            self.light.on = true;
            self.notify(tr("Made a normal map layer, and turned on the lighting preview: move the pointer over the canvas"));
        }
    }

    /// Turn the current layer into a normal layer, or back.
    pub fn toggle_normal_layer(&mut self) {
        let l = self.layer;
        if self.doc.layers[l].group || self.doc.layers[l].reference {
            return self.notify(tr("Only an ordinary layer can hold a normal map"));
        }
        let on = !self.doc.layers[l].normal;
        self.structural(|d| d.layers[l].normal = on);
    }

    /// The canvas image: the art, the normal map you're working on, or
    /// the art lit.
    pub fn view_image(&self, art: Vec<Rgba>) -> Vec<Rgba> {
        let w = self.doc.width;
        if self.doc.layers[self.layer].normal {
            // on a normal layer: see the normals, over the art
            if let Some(n) = self.doc.normal_image(self.frame) {
                let mut out = art;
                for (dst, src) in out.iter_mut().zip(&n) {
                    *dst = blend(*dst, *src, 255);
                }
                return out;
            }
        }
        if self.light.on {
            let n = self.doc.normal_image(self.frame);
            return light(&art, n.as_deref(), w, &self.light);
        }
        art
    }

    /// Drawing on a normal layer or lighting: the whole canvas is redrawn
    /// for each change, not just what changed.
    pub fn view_needs_full_redraw(&self) -> bool {
        self.light.on || self.doc.layers[self.layer].normal || self.previewing()
    }

    /// The side panel's normal map section: a sphere to pick normals from,
    /// on a normal layer, and the lighting controls.
    pub fn normals_panel(&mut self, ui: &mut egui::Ui) {
        let on_normal = self.doc.layers[self.layer].normal;
        if !on_normal && !self.doc.has_normals() && !self.light.on {
            return;
        }
        ui.add_space(10.0);
        ui.heading(tr("Lighting"));
        if on_normal {
            ui.horizontal(|ui| {
                if let Some(c) = sphere(ui, self.primary) {
                    self.primary = c;
                }
                ui.vertical(|ui| {
                    ui.weak(tr(
                        "Click the ball for the colour of a surface facing that way",
                    ));
                    if ui.small_button(tr("Flat")).clicked() {
                        self.primary = FLAT;
                    }
                });
            });
        }
        let before = self.light;
        ui.checkbox(&mut self.light.on, tr("Lighting preview"))
            .on_hover_text(tr("Light the art on the canvas, using its normal layers"));
        ui.add_enabled_ui(self.light.on, |ui| {
            egui::Grid::new("light")
                .num_columns(2)
                .spacing([8.0, 4.0])
                .show(ui, |ui| {
                    ui.label(tr("Light"));
                    ui.horizontal(|ui| {
                        ui.color_edit_button_srgba_unmultiplied(&mut self.light.colour);
                        ui.checkbox(&mut self.light.follow, tr("follows pointer"));
                    });
                    ui.end_row();
                    ui.label(tr("Height"));
                    ui.add(egui::Slider::new(&mut self.light.height, 1.0..=128.0).suffix(" px"));
                    ui.end_row();
                    ui.label(tr("Reach"));
                    ui.add(egui::Slider::new(&mut self.light.reach, 4.0..=512.0).suffix(" px"));
                    ui.end_row();
                    ui.label(tr("Ambient"));
                    ui.add(egui::Slider::new(&mut self.light.ambient, 0..=100).suffix("%"));
                    ui.end_row();
                });
            if !self.light.follow {
                ui.weak(tr(
                    "Middle of the canvas; turn on follows pointer to move it",
                ));
            }
        });
        if self.light != before {
            self.dirty = true;
        }
    }

    /// Move the light to the pointer (in canvas pixels), when it follows.
    pub fn move_light(&mut self, p: Option<(f32, f32)>) {
        if !self.light.on {
            return;
        }
        let (x, y) = match p.filter(|_| self.light.follow) {
            Some(p) => p,
            None if self.light.follow => return,
            None => (self.doc.width as f32 / 2.0, self.doc.height as f32 / 2.0),
        };
        if (x, y) != (self.light.x, self.light.y) {
            self.light.x = x;
            self.light.y = y;
            self.dirty = true;
        }
    }
}

/// A shaded ball: click it for the normal colour facing that way.
fn sphere(ui: &mut egui::Ui, current: Rgba) -> Option<Rgba> {
    let size = 64.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click_and_drag());
    let p = ui.painter_at(rect);
    let r = size / 2.0 - 1.0;
    let c = rect.center();
    let steps = 16;
    let cell = size / steps as f32;
    for j in 0..steps {
        for i in 0..steps {
            let (x, y) = (
                (i as f32 + 0.5) * cell - size / 2.0,
                (j as f32 + 0.5) * cell - size / 2.0,
            );
            if x * x + y * y > r * r {
                continue;
            }
            let n = [
                x / r,
                -y / r,
                (1.0 - (x * x + y * y) / (r * r)).max(0.0).sqrt(),
            ];
            let col = encode(n);
            p.rect_filled(
                egui::Rect::from_min_size(
                    Pos2::new(rect.left() + i as f32 * cell, rect.top() + j as f32 * cell),
                    Vec2::splat(cell + 0.5),
                ),
                0.0,
                Color32::from_rgb(col[0], col[1], col[2]),
            );
        }
    }
    // where the current colour points
    let n = decode(current);
    let dot = c + Vec2::new(n[0] * r, -n[1] * r);
    p.circle_stroke(dot, 3.5, Stroke::new(1.5, Color32::WHITE));
    p.circle_stroke(c, r, Stroke::new(1.0, Color32::from_gray(90)));
    let pos = resp.interact_pointer_pos()?;
    if !(resp.clicked() || resp.dragged()) {
        return None;
    }
    let v = pos - c;
    let (x, y) = (v.x / r, -v.y / r);
    let len = (x * x + y * y).sqrt();
    let (x, y) = if len > 1.0 {
        (x / len, y / len)
    } else {
        (x, y)
    };
    let z = (1.0 - x * x - y * y).max(0.0).sqrt();
    Some(encode([x, y, z]))
}

pub(crate) fn normals_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    o: &mut NormalOptions,
    enter: bool,
    esc: bool,
) -> Choice {
    ui.heading(tr("Generate normal map"));
    ui.weak(tr(
        "A new normal layer above this one, made from the art in every frame",
    ));
    ui.add_space(6.0);
    egui::Grid::new("normal-fields")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            ui.label(tr("Bevel"));
            ui.add(egui::Slider::new(&mut o.bevel, 0..=16).suffix(" px"))
                .on_hover_text(tr("How far in from the edges the surface rounds off"));
            ui.end_row();
            ui.label(tr("Detail"));
            ui.add(egui::Slider::new(&mut o.detail, 0..=100).suffix("%"))
                .on_hover_text(tr("Lighter colours stand out from darker ones"));
            ui.end_row();
            ui.label("");
            ui.checkbox(&mut o.invert_detail, tr("Darker colours stand out"));
            ui.end_row();
            ui.label(tr("Strength"));
            ui.add(egui::Slider::new(&mut o.strength, 0.1..=4.0));
            ui.end_row();
        });
    // a preview of the current frame
    let (w, h) = (app.doc.width, app.doc.height);
    if w * h <= 256 * 256 {
        let map = generate(&app.doc.composite(app.frame), w, h, o);
        let k = (160.0 / w.max(h) as f32).min(8.0);
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(w as f32 * k, h as f32 * k), Sense::hover());
        let p = ui.painter_at(rect);
        for (i, c) in map.iter().enumerate() {
            if c[3] == 0 {
                continue;
            }
            let (x, y) = ((i as u32 % w) as f32, (i as u32 / w) as f32);
            p.rect_filled(
                egui::Rect::from_min_size(
                    rect.min + Vec2::new(x * k, y * k),
                    Vec2::splat(k.max(1.0)),
                ),
                0.0,
                Color32::from_rgb(c[0], c[1], c[2]),
            );
        }
    }
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui.button(RichText::new(tr("Generate")).strong()).clicked() || enter {
            app.generate_normals(o);
            choice = Choice::Close;
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            choice = Choice::Close;
        }
    });
    choice
}

/// A new layer, marked as a normal map (for tests and scenes).
#[allow(dead_code)]
pub fn normal_layer(name: &str) -> LayerInfo {
    LayerInfo {
        normal: true,
        ..LayerInfo::new(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: Rgba = [200, 40, 40, 255];

    /// A 9×9 canvas with a 7×7 red square in the middle.
    fn square() -> Vec<Rgba> {
        let mut px = vec![TRANSPARENT; 81];
        for y in 1..8 {
            for x in 1..8 {
                px[y * 9 + x] = R;
            }
        }
        px
    }

    #[test]
    fn colours_and_normals_round_trip() {
        assert_eq!(encode([0.0, 0.0, 1.0]), FLAT);
        let n = decode(encode([0.6, -0.48, 0.64]));
        assert!((n[0] - 0.6).abs() < 0.02 && (n[1] + 0.48).abs() < 0.02);
    }

    #[test]
    fn bevelled_edges_face_outward() {
        let map = generate(
            &square(),
            9,
            9,
            &NormalOptions {
                detail: 0,
                ..Default::default()
            },
        );
        let n = |x: usize, y: usize| decode(map[y * 9 + x]);
        assert!(n(1, 4)[0] < -0.3, "left edge faces left");
        assert!(n(7, 4)[0] > 0.3, "right edge faces right");
        assert!(n(4, 1)[1] > 0.3, "top edge faces up (green up)");
        assert!(n(4, 7)[1] < -0.3, "bottom edge faces down");
        assert_eq!(map[4 * 9 + 4], FLAT, "the middle is flat");
        assert_eq!(map[0][3], 0, "clear stays clear");
    }

    #[test]
    fn light_brightens_what_faces_it() {
        let art = square();
        let map = generate(&art, 9, 9, &NormalOptions::default());
        let l = Light {
            on: true,
            x: -10.0,
            y: 4.5,
            height: 4.0,
            ambient: 10,
            ..Default::default()
        };
        let lit = light(&art, Some(&map), 9, &l);
        let (left, right) = (lit[4 * 9 + 1], lit[4 * 9 + 7]);
        assert!(left[0] > right[0], "the side facing the light is brighter");
        assert_eq!(lit[0], TRANSPARENT);
        // with no light but ambient, everything is dimmed evenly
        let dark = light(
            &art,
            Some(&map),
            9,
            &Light {
                reach: 1.0,
                x: 1e6,
                ..l
            },
        );
        assert_eq!(dark[4 * 9 + 1], dark[4 * 9 + 4]);
    }

    #[test]
    fn normal_layers_stay_out_of_the_art() {
        let mut a = App::with_document(Document::new(9, 9));
        *a.doc.buffer_mut(0, 0) = square();
        a.generate_normals(&NormalOptions::default());
        assert_eq!(a.layer, 1);
        assert!(a.doc.layers[1].normal);
        assert!(a.light.on);
        assert_eq!(a.doc.composite(0)[4 * 9 + 4], R, "the art is unchanged");
        assert_eq!(a.doc.normal_image(0).unwrap()[4 * 9 + 4], FLAT);
        a.undo();
        assert_eq!(a.doc.layers.len(), 1);
        a.redo();
        a.layer = 1;
        a.toggle_normal_layer();
        assert!(!a.doc.layers[1].normal);
        assert_eq!(
            a.doc.composite(0)[4 * 9 + 4],
            FLAT,
            "an ordinary layer again"
        );
    }
}
