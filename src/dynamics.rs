//! Brush dynamics: how the pencil and eraser lay down their brush along a
//! stroke. By default the brush is stamped at every pixel, making a solid
//! line. Dynamics space the stamps out (dotted lines, chains), scatter
//! them around the stroke (foliage, stars), vary their size and colour,
//! flip them at random, and turn a custom brush to face the way the
//! stroke is going (ropes, fences, footprints).

use std::collections::HashMap;

use eframe::egui::{self, Ui};

use crate::app::App;
use crate::document::Rgba;
use crate::i18n::tr;
use crate::raster::{self, Point};
use crate::strokes::next_random;

/// A stamp: each pixel's offset from the pointer, with its own colour for
/// a custom brush.
pub type Stamp = Vec<(Point, Option<Rgba>)>;

/// Colour jitter: each stamp in a slightly different colour, from the
/// shading ramp (Shift+click palette swatches to pick one).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ColourJitter {
    #[default]
    Off,
    /// One step lighter or darker along the ramp, or the same.
    Neighbours,
    /// Any colour of the ramp.
    Ramp,
}

impl ColourJitter {
    pub const ALL: [ColourJitter; 3] = [Self::Off, Self::Neighbours, Self::Ramp];

    pub fn label(self) -> &'static str {
        tr(match self {
            Self::Off => "Off",
            Self::Neighbours => "Next colours on the ramp",
            Self::Ramp => "Any colour on the ramp",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dynamics {
    /// Pixels between stamps: 1 is a solid line; 0 is the brush's own
    /// width, so stamps sit end to end.
    pub spacing: u32,
    /// How far each stamp may land from the stroke, in pixels.
    pub scatter: u32,
    /// How much smaller a stamp may be, in percent (shape brushes).
    pub size_jitter: u8,
    pub colour_jitter: ColourJitter,
    /// Flip each stamp left-right and top-bottom at random (custom brushes).
    pub flip: bool,
    /// Turn a custom brush to face along the stroke.
    pub follow: bool,
}

impl Default for Dynamics {
    fn default() -> Self {
        Dynamics {
            spacing: 1,
            scatter: 0,
            size_jitter: 0,
            colour_jitter: ColourJitter::Off,
            flip: false,
            follow: false,
        }
    }
}

impl Dynamics {
    /// Whether anything differs from a plain, solid stroke.
    pub fn active(&self) -> bool {
        *self != Dynamics::default()
    }

    /// Ready-made settings, by name.
    pub fn presets() -> [(&'static str, Dynamics); 6] {
        let d = Dynamics::default();
        [
            ("Solid", d),
            ("Dotted", Dynamics { spacing: 4, ..d }),
            (
                "Scatter",
                Dynamics {
                    spacing: 4,
                    scatter: 5,
                    size_jitter: 60,
                    ..d
                },
            ),
            (
                "Foliage",
                Dynamics {
                    spacing: 3,
                    scatter: 4,
                    size_jitter: 70,
                    colour_jitter: ColourJitter::Neighbours,
                    ..d
                },
            ),
            (
                "Stars",
                Dynamics {
                    spacing: 14,
                    scatter: 12,
                    size_jitter: 100,
                    colour_jitter: ColourJitter::Ramp,
                    ..d
                },
            ),
            (
                "Along the stroke",
                Dynamics {
                    spacing: 0,
                    follow: true,
                    ..d
                },
            ),
        ]
    }
}

/// The 16 directions a custom brush can face, as a quantised angle in
/// degrees clockwise from pointing right.
pub fn facing(dir: (i32, i32)) -> i32 {
    if dir == (0, 0) {
        return 0;
    }
    let deg = (dir.1 as f32).atan2(dir.0 as f32).to_degrees();
    let step = 22.5;
    (((deg / step).round() * step) as i32).rem_euclid(360)
}

/// A custom brush's pixels, turned by `degrees` (RotSprite) and flipped,
/// as a stamp centred on the pointer.
pub fn turned(b: &crate::tools::CustomBrush, degrees: i32, flip_h: bool, flip_v: bool) -> Stamp {
    let (mut px, w, h) = if degrees == 0 {
        (b.pixels.clone(), b.w as i32, b.h as i32)
    } else {
        crate::transform::rotate_scale(
            &b.pixels,
            b.w as i32,
            b.h as i32,
            degrees as f32,
            1.0,
            crate::transform::Resample::RotSprite,
        )
    };
    if flip_h || flip_v {
        let mut out = px.clone();
        for y in 0..h {
            for x in 0..w {
                let (sx, sy) = (
                    if flip_h { w - 1 - x } else { x },
                    if flip_v { h - 1 - y } else { y },
                );
                out[(y * w + x) as usize] = px[(sy * w + sx) as usize];
            }
        }
        px = out;
    }
    let (ox, oy) = ((w - 1) / 2, (h - 1) / 2);
    let mut stamp = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let c = px[(y * w + x) as usize];
            if c[3] != 0 {
                stamp.push(((x - ox, y - oy), Some(c)));
            }
        }
    }
    stamp
}

/// Turned and flipped custom brushes made during one stroke, so each is
/// worked out once.
#[derive(Default)]
pub struct StampCache {
    map: HashMap<(i32, bool, bool), Stamp>,
}

impl StampCache {
    pub fn clear(&mut self) {
        self.map.clear();
    }
}

impl App {
    fn roll(&mut self, n: u32) -> u32 {
        (next_random(&mut self.rng) % n.max(1) as u64) as u32
    }

    /// Pixels between stamps for this brush.
    pub fn stamp_spacing(&self) -> f32 {
        match self.opts.dynamics.spacing {
            0 => match &self.opts.custom_brush {
                Some(b) => b.w.max(b.h) as f32,
                None => self.brush_size() as f32,
            },
            s => s as f32,
        }
    }

    /// The stamp for one step of a stroke with dynamics: its shape (turned,
    /// flipped or resized), where it lands, and its colour.
    pub fn dynamic_stamp(
        &mut self,
        at: Point,
        dir: (i32, i32),
        colour: Rgba,
    ) -> (Point, Stamp, Rgba) {
        let d = self.opts.dynamics;
        // where: somewhere in a disc around the stroke
        let mut p = at;
        if d.scatter > 0 {
            let r = d.scatter as i32;
            loop {
                let dx = self.roll(2 * r as u32 + 1) as i32 - r;
                let dy = self.roll(2 * r as u32 + 1) as i32 - r;
                if dx * dx + dy * dy <= r * r {
                    p = (at.0 + dx, at.1 + dy);
                    break;
                }
            }
        }
        // what shape
        let stamp = match self.opts.custom_brush.clone() {
            Some(b) => {
                let deg = if d.follow { facing(dir) } else { 0 };
                let (fh, fv) = if d.flip {
                    (self.roll(2) == 1, self.roll(2) == 1)
                } else {
                    (false, false)
                };
                self.stamp_cache
                    .map
                    .entry((deg, fh, fv))
                    .or_insert_with(|| turned(&b, deg, fh, fv))
                    .clone()
            }
            None => {
                let full = self.brush_size();
                let size = if d.size_jitter > 0 && full > 1 {
                    let cut = (full - 1) as f32 * d.size_jitter as f32 / 100.0;
                    let cut = (cut * self.roll(1001) as f32 / 1000.0).round() as u32;
                    full - cut
                } else {
                    full
                };
                let angle = if d.follow {
                    // a line brush turns across the stroke, like a nib
                    (facing(dir) + 90).rem_euclid(180)
                } else {
                    self.opts.brush_angle
                };
                raster::brush_offsets(self.opts.brush_shape, size, angle)
                    .into_iter()
                    .map(|o| (o, None))
                    .collect()
            }
        };
        // what colour
        let colour = match d.colour_jitter {
            _ if colour[3] == 0 => colour, // the eraser
            ColourJitter::Off => colour,
            ColourJitter::Neighbours => {
                let ramp = self.ramp();
                let step = self.roll(3) as i32 - 1;
                crate::palette::shade(&ramp, colour, step).unwrap_or(colour)
            }
            ColourJitter::Ramp => {
                let ramp = self.ramp();
                if ramp.is_empty() {
                    colour
                } else {
                    ramp[self.roll(ramp.len() as u32) as usize]
                }
            }
        };
        (p, stamp, colour)
    }

    /// The Stroke section of the brush options.
    pub fn dynamics_options(&mut self, ui: &mut Ui) {
        let d = &mut self.opts.dynamics;
        let custom = self.opts.custom_brush.is_some();
        egui::CollapsingHeader::new(tr("Stroke"))
            .id_salt("dynamics")
            .default_open(d.active())
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(tr("Preset"));
                    let current = Dynamics::presets()
                        .into_iter()
                        .find(|(_, p)| p == d)
                        .map(|(n, _)| tr(n))
                        .unwrap_or(tr("Custom"));
                    egui::ComboBox::from_id_salt("dynamics-preset")
                        .selected_text(current)
                        .show_ui(ui, |ui| {
                            for (name, p) in Dynamics::presets() {
                                if ui.selectable_label(*d == p, tr(name)).clicked() {
                                    *d = p;
                                }
                            }
                        });
                });
                ui.add(
                    egui::Slider::new(&mut d.spacing, 0..=64)
                        .text(tr("spacing"))
                        .custom_formatter(|v, _| {
                            if v == 0.0 {
                                tr("brush width").to_string()
                            } else {
                                format!("{v} px")
                            }
                        }),
                )
                .on_hover_text(tr(
                    "Pixels from one stamp to the next: 1 is a solid line; 0 puts them end to end",
                ));
                ui.add(
                    egui::Slider::new(&mut d.scatter, 0..=32)
                        .text(tr("scatter"))
                        .suffix(" px"),
                )
                .on_hover_text(tr("How far each stamp may land from the stroke"));
                ui.add_enabled(
                    !custom,
                    egui::Slider::new(&mut d.size_jitter, 0..=100)
                        .text(tr("size jitter"))
                        .suffix("%"),
                )
                .on_hover_text(tr("How much smaller each stamp may be"))
                .on_disabled_hover_text(tr("For shape brushes: a custom brush keeps its size"));
                ui.horizontal(|ui| {
                    ui.label(tr("Colour jitter"));
                    egui::ComboBox::from_id_salt("colour-jitter")
                        .selected_text(d.colour_jitter.label())
                        .show_ui(ui, |ui| {
                            for j in ColourJitter::ALL {
                                ui.selectable_value(&mut d.colour_jitter, j, j.label());
                            }
                        });
                })
                .response
                .on_hover_text(tr(
                    "Each stamp a colour from the ramp: Shift+click two palette swatches to pick one",
                ));
                ui.add_enabled(custom, egui::Checkbox::new(&mut d.flip, tr("Flip at random")))
                    .on_hover_text(tr("Flip each stamp left-right and top-bottom at random"))
                    .on_disabled_hover_text(tr("For custom brushes (Ctrl+B)"));
                ui.checkbox(&mut d.follow, tr("Turn with the stroke"))
                    .on_hover_text(tr(
                        "A custom brush turns to face the way you draw (in 16 directions); \
                         a line brush stays across the stroke",
                    ));
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Document;
    use crate::tools::{CustomBrush, Tool};
    use eframe::egui::Modifiers;

    fn app() -> App {
        let mut a = App::with_document(Document::new(64, 32));
        a.tool = Tool::Pencil;
        a.primary = [200, 50, 50, 255];
        a.rng = 12345;
        a
    }

    fn stroke(a: &mut App, pts: &[Point]) {
        a.press(pts[0], false, Modifiers::NONE);
        for &p in &pts[1..] {
            a.drag(p, Modifiers::NONE);
        }
        a.release();
    }

    fn painted(a: &App) -> Vec<Point> {
        let w = a.doc.width as i32;
        a.layer_buf()
            .iter()
            .enumerate()
            .filter(|(_, c)| c[3] != 0)
            .map(|(i, _)| (i as i32 % w, i as i32 / w))
            .collect()
    }

    #[test]
    fn spacing_makes_a_dotted_line() {
        let mut a = app();
        a.opts.dynamics.spacing = 4;
        stroke(&mut a, &[(2, 10), (30, 10)]);
        let xs: Vec<i32> = painted(&a).iter().map(|p| p.0).collect();
        assert_eq!(xs, vec![2, 6, 10, 14, 18, 22, 26, 30]);
        // and spacing carries on across drag events
        let mut b = app();
        b.opts.dynamics.spacing = 4;
        let pts: Vec<Point> = (2..=30).map(|x| (x, 10)).collect();
        stroke(&mut b, &pts);
        assert_eq!(painted(&b), painted(&a));
    }

    #[test]
    fn diagonal_steps_count_their_length() {
        let mut a = app();
        a.opts.dynamics.spacing = 3;
        stroke(&mut a, &[(0, 0), (20, 20)]);
        // about 28 px of stroke: a stamp every 3 px is 10 stamps
        let n = painted(&a).len();
        assert!((9..=11).contains(&n), "{n}");
    }

    #[test]
    fn scatter_stays_within_its_radius_and_is_one_undo_step() {
        let mut a = app();
        a.opts.dynamics = Dynamics {
            spacing: 2,
            scatter: 5,
            ..Default::default()
        };
        stroke(&mut a, &[(10, 16), (50, 16)]);
        let px = painted(&a);
        assert!(px.iter().all(|p| (p.1 - 16).abs() <= 5));
        assert!(px.iter().any(|p| p.1 != 16), "nothing scattered");
        a.undo();
        assert!(painted(&a).is_empty());
    }

    #[test]
    fn size_jitter_varies_the_stamps() {
        let mut a = app();
        a.opts.brush = 5;
        a.opts.dynamics = Dynamics {
            spacing: 8,
            size_jitter: 100,
            ..Default::default()
        };
        let mut sizes = std::collections::BTreeSet::new();
        for k in 0..20 {
            let (_, s, _) = a.dynamic_stamp((10 + k, 10), (1, 0), a.primary);
            sizes.insert(s.len());
        }
        assert!(sizes.len() >= 3, "{sizes:?}");
        assert!(sizes.iter().all(|&n| (1..=25).contains(&n)));
    }

    #[test]
    fn colour_jitter_keeps_to_the_ramp() {
        let mut a = app();
        let ramp = vec![
            [10, 0, 0, 255],
            [20, 0, 0, 255],
            [30, 0, 0, 255],
            [40, 0, 0, 255],
        ];
        a.doc.palette = ramp.clone();
        a.primary = ramp[1];
        a.opts.dynamics.colour_jitter = ColourJitter::Neighbours;
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..60 {
            let (_, _, c) = a.dynamic_stamp((5, 5), (1, 0), a.primary);
            seen.insert(c);
        }
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), ramp[..3].to_vec());
        // the eraser stays clear
        let (_, _, c) = a.dynamic_stamp((5, 5), (1, 0), [0, 0, 0, 0]);
        assert_eq!(c, [0, 0, 0, 0]);
    }

    #[test]
    fn a_custom_brush_turns_with_the_stroke() {
        assert_eq!(facing((1, 0)), 0);
        assert_eq!(facing((0, 1)), 90);
        assert_eq!(facing((-1, 0)), 180);
        assert_eq!(facing((0, -1)), 270);
        assert_eq!(facing((2, 1)), 22);
        // an arrow pointing right, 3×1: drawn downwards it points down
        let red = [255, 0, 0, 255];
        let tip = [0, 0, 255, 255];
        let b = CustomBrush {
            w: 3,
            h: 1,
            pixels: vec![red, red, tip],
        };
        let flat = turned(&b, 0, false, false);
        assert!(flat.contains(&((1, 0), Some(tip))));
        let down = turned(&b, 90, false, false);
        let tip_at: Vec<Point> = down
            .iter()
            .filter(|(_, c)| *c == Some(tip))
            .map(|(o, _)| *o)
            .collect();
        assert_eq!(tip_at.len(), 1);
        assert!(tip_at[0].1 > 0 && tip_at[0].0 == 0, "{tip_at:?}");
        let back = turned(&b, 0, true, false);
        assert!(back.contains(&((-1, 0), Some(tip))));
    }

    #[test]
    fn along_the_stroke_puts_stamps_end_to_end() {
        let mut a = app();
        let c = [90, 60, 30, 255];
        a.opts.custom_brush = Some(CustomBrush {
            w: 4,
            h: 2,
            pixels: vec![c; 8],
        });
        a.opts.dynamics = Dynamics::presets()[5].1;
        stroke(&mut a, &[(4, 10), (40, 10)]);
        let px = painted(&a);
        // 4 wide, every 4 px: a solid band with no gaps and no overlap
        let row: Vec<i32> = px.iter().filter(|p| p.1 == 10).map(|p| p.0).collect();
        let span = row.iter().max().unwrap() - row.iter().min().unwrap() + 1;
        assert_eq!(span as usize, row.len(), "gaps in {row:?}");
        assert!(row.len() >= 32);
    }

    #[test]
    fn a_plain_brush_is_unchanged() {
        let mut a = app();
        assert!(!a.opts.dynamics.active());
        stroke(&mut a, &[(0, 5), (9, 5)]);
        assert_eq!(painted(&a).len(), 10);
    }
}
