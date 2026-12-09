//! Colour operations on the open document: palette edits (undoable; in
//! indexed mode they recolour the art), replace colour, switching colour
//! mode, the shading brush's ramp, and dithered gradients.

use crate::i18n::tr;
use std::collections::BTreeSet;

use crate::app::App;
use crate::document::{Document, Rgba, TRANSPARENT};
use crate::palette;
use crate::raster;

/// Which pixels Replace colour changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scope {
    /// The current cel (inside the selection, if there is one).
    Cel,
    /// Every frame of the current layer.
    Layer,
    /// Every layer and frame.
    All,
}

impl Scope {
    pub const ALL: [Scope; 3] = [Scope::Cel, Scope::Layer, Scope::All];

    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            Scope::Cel => "This cel",
            Scope::Layer => "This layer, every frame",
            Scope::All => "Everything",
        })
    }
}

/// How gradients and indexed conversion spread colours between two steps.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Dither {
    /// Blend smoothly (in indexed mode, each blend snaps to the palette).
    None,
    Bayer2,
    #[default]
    Bayer4,
    Bayer8,
}

impl Dither {
    pub const ALL: [Dither; 4] = [Dither::None, Dither::Bayer2, Dither::Bayer4, Dither::Bayer8];

    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            Dither::None => "Smooth",
            Dither::Bayer2 => "Ordered 2×2",
            Dither::Bayer4 => "Ordered 4×4",
            Dither::Bayer8 => "Ordered 8×8",
        })
    }

    /// The ordered-dither threshold at (x, y), or `None` for smooth.
    pub fn threshold(self, x: i32, y: i32) -> Option<f32> {
        let n = match self {
            Dither::None => return None,
            Dither::Bayer2 => 2,
            Dither::Bayer4 => 4,
            Dither::Bayer8 => 8,
        };
        Some(palette::bayer(n, x, y))
    }
}

/// Linear blend of two colours.
pub fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let mut out = [0; 4];
    for i in 0..4 {
        out[i] = (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8;
    }
    out
}

/// The colour at position `t` (0..1) along `stops`, dithered or smooth.
pub fn gradient_colour(stops: &[Rgba], t: f32, dither: Dither, x: i32, y: i32) -> Rgba {
    match stops.len() {
        0 => return TRANSPARENT,
        1 => return stops[0],
        _ => {}
    }
    let s = t.clamp(0.0, 1.0) * (stops.len() - 1) as f32;
    let seg = (s.floor() as usize).min(stops.len() - 2);
    let frac = s - seg as f32;
    match dither.threshold(x, y) {
        Some(th) => stops[if frac > th { seg + 1 } else { seg }],
        None => mix(stops[seg], stops[seg + 1], frac),
    }
}

/// Position of pixel `p` along the line from `a` to `b`, 0 at `a`, 1 at
/// `b`, measured through pixel centres. A zero-length line gives 0.
pub fn gradient_t(a: raster::Point, b: raster::Point, p: raster::Point) -> f32 {
    let (dx, dy) = ((b.0 - a.0) as f32, (b.1 - a.1) as f32);
    let len2 = dx * dx + dy * dy;
    if len2 == 0.0 {
        return 0.0;
    }
    (((p.0 - a.0) as f32 * dx + (p.1 - a.1) as f32 * dy) / len2).clamp(0.0, 1.0)
}

/// Change pixels close to `from` (within `tolerance` per channel) to `to`
/// in the given images; `mask` limits it to some pixel indices. Returns
/// how many pixels changed.
pub fn replace_in(
    doc: &mut Document,
    images: &BTreeSet<usize>,
    from: Rgba,
    to: Rgba,
    tolerance: u8,
    mask: Option<&dyn Fn(usize) -> bool>,
) -> usize {
    let mut n = 0;
    for &img in images {
        for (i, p) in doc.images[img].iter_mut().enumerate() {
            // fully clear pixels all count as the same colour
            let matches = if from[3] == 0 {
                p[3] == 0
            } else {
                raster::close(*p, from, tolerance)
            };
            if matches && *p != to && mask.is_none_or(|m| m(i)) {
                *p = to;
                n += 1;
            }
        }
    }
    n
}

/// Convert every pixel to a palette colour (indexed mode). With dithering,
/// colours between palette entries become a pattern of the nearest ones
/// instead of a hard edge.
pub fn quantise(doc: &mut Document, dither: Dither) {
    let w = doc.width as usize;
    let pal = doc.palette.clone();
    for img in &mut doc.images {
        for (i, p) in img.iter_mut().enumerate() {
            if p[3] < 128 {
                *p = TRANSPARENT;
                continue;
            }
            let c = match dither.threshold((i % w) as i32, (i / w) as i32) {
                // nudge by up to ±24 per channel before picking the nearest
                Some(th) => {
                    let d = (th - 0.5) * 48.0;
                    let nudge = |v: u8| (v as f32 + d).clamp(0.0, 255.0) as u8;
                    [nudge(p[0]), nudge(p[1]), nudge(p[2]), 255]
                }
                None => *p,
            };
            *p = palette::snap(&pal, c);
        }
    }
}

/// How many pixels aren't palette colours yet (what converting changes).
pub fn off_palette(doc: &Document) -> usize {
    doc.images
        .iter()
        .flatten()
        .filter(|p| p[3] > 0 && !doc.palette.contains(&[p[0], p[1], p[2], 255]))
        .count()
}

impl App {
    /// The colours the shading brush and ramp gradients step through: the
    /// palette range picked with Shift+click, or the whole palette.
    pub fn ramp(&self) -> Vec<Rgba> {
        let pal = &self.doc.palette;
        match self.palette_range {
            Some((a, b)) if a.max(b) < pal.len() => pal[a.min(b)..=a.max(b)].to_vec(),
            _ => pal.clone(),
        }
    }

    /// The colour a tool should paint: in indexed mode, the nearest
    /// palette colour.
    pub fn paint_colour(&self, c: Rgba) -> Rgba {
        if self.doc.indexed {
            palette::snap(&self.doc.palette, c)
        } else {
            c
        }
    }

    /// Replace the whole palette as one undoable step. In indexed mode the
    /// art follows: colour `i` becomes new colour `i` (a palette swap).
    pub fn set_palette(&mut self, new: Vec<Rgba>) {
        if new.is_empty() || new == self.doc.palette {
            return;
        }
        let old = self.doc.palette.clone();
        self.structural(|d| {
            if d.indexed {
                for img in &mut d.images {
                    palette::remap(img, &old, &new);
                }
            }
            d.palette = new;
        });
        self.palette_range = None;
        self.follow_palette(&old);
    }

    /// Change one palette colour. In indexed mode every pixel of that
    /// colour changes with it.
    pub fn edit_palette_colour(&mut self, index: usize, colour: Rgba) {
        let Some(&old) = self.doc.palette.get(index) else {
            return;
        };
        let colour = [colour[0], colour[1], colour[2], 255];
        if old == colour {
            return;
        }
        let before = self.doc.palette.clone();
        self.structural(|d| {
            d.palette[index] = colour;
            if d.indexed {
                for img in &mut d.images {
                    for p in img.iter_mut().filter(|p| **p == old) {
                        *p = colour;
                    }
                }
            }
        });
        self.follow_palette(&before);
    }

    pub fn add_palette_colour(&mut self, c: Rgba) {
        let c = [c[0], c[1], c[2], 255];
        if self.doc.palette.contains(&c) || self.doc.palette.len() >= 256 {
            return;
        }
        self.structural(|d| d.palette.push(c));
    }

    /// Remove a colour. In indexed mode its pixels take the nearest
    /// remaining colour.
    pub fn remove_palette_colour(&mut self, index: usize) {
        if index >= self.doc.palette.len() || self.doc.palette.len() <= 1 {
            return;
        }
        let before = self.doc.palette.clone();
        self.structural(|d| {
            let gone = d.palette.remove(index);
            if d.indexed {
                let pal = d.palette.clone();
                for p in d.images.iter_mut().flatten().filter(|p| **p == gone) {
                    *p = palette::snap(&pal, gone);
                }
            }
        });
        self.palette_range = None;
        self.follow_palette(&before);
    }

    /// Keep the primary and secondary colours on the palette after it
    /// changes (by index, like the pixels), in indexed mode.
    fn follow_palette(&mut self, old: &[Rgba]) {
        if !self.doc.indexed {
            return;
        }
        let new = self.doc.palette.clone();
        for c in [&mut self.primary, &mut self.secondary] {
            if c[3] == 0 {
                continue;
            }
            *c = match old.iter().position(|o| o == c) {
                Some(i) if i < new.len() => new[i],
                _ => palette::snap(&new, *c),
            };
        }
    }

    /// Turn indexed mode on (converting the art to the palette) or off.
    pub fn set_indexed(&mut self, on: bool, dither: Dither) {
        if on == self.doc.indexed {
            return;
        }
        self.structural(|d| {
            if on {
                quantise(d, dither);
            }
            d.indexed = on;
        });
        if on {
            self.primary = self.paint_colour(self.primary);
            self.secondary = self.paint_colour(self.secondary);
            self.notify(tr("Indexed mode: every pixel is now a palette colour"));
        } else {
            self.notify(tr("RGB mode: any colour can be painted"));
        }
    }

    /// Replace colour as one undoable step. Returns pixels changed.
    pub fn replace_colour(&mut self, from: Rgba, to: Rgba, tolerance: u8, scope: Scope) -> usize {
        let to = self.paint_colour(to);
        let (frame, layer) = (self.frame, self.layer);
        let images: BTreeSet<usize> = match scope {
            Scope::Cel => [self.doc.cel(frame, layer).image].into(),
            Scope::Layer => (0..self.doc.frames.len())
                .map(|f| self.doc.cel(f, layer).image)
                .collect(),
            Scope::All => (0..self.doc.images.len()).collect(),
        };
        let sel = self.selection.clone().filter(|_| scope == Scope::Cel);
        let w = self.doc.width;
        let inside = move |i: usize| {
            sel.as_ref()
                .is_none_or(|s| s.contains(((i as u32 % w) as i32, (i as u32 / w) as i32)))
        };
        let mut doc = self.doc.clone();
        let n = replace_in(&mut doc, &images, from, to, tolerance, Some(&inside));
        if n > 0 {
            self.structural(move |d| *d = doc);
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgba = [255, 0, 0, 255];
    const BLUE: Rgba = [0, 0, 255, 255];

    #[test]
    fn gradients_step_through_stops() {
        assert_eq!(gradient_t((0, 0), (4, 0), (2, 3)), 0.5);
        assert_eq!(gradient_t((0, 0), (4, 0), (9, 0)), 1.0);
        assert_eq!(gradient_t((1, 1), (1, 1), (5, 5)), 0.0);
        assert_eq!(
            gradient_colour(&[RED, BLUE], 0.5, Dither::None, 0, 0),
            [128, 0, 128, 255]
        );
        // dithered: only the two colours, and about half of each at t = 0.5
        let blues = (0..4)
            .flat_map(|y| (0..4).map(move |x| (x, y)))
            .filter(|&(x, y)| gradient_colour(&[RED, BLUE], 0.5, Dither::Bayer4, x, y) == BLUE)
            .count();
        assert_eq!(blues, 8);
        let three = [RED, [0, 255, 0, 255], BLUE];
        assert_eq!(gradient_colour(&three, 1.0, Dither::Bayer4, 3, 3), BLUE);
        assert_eq!(gradient_colour(&three, 0.0, Dither::Bayer4, 3, 3), RED);
    }

    #[test]
    fn quantise_maps_to_the_palette() {
        let mut d = Document::new(2, 2);
        d.palette = vec![[0, 0, 0, 255], [255, 255, 255, 255]];
        d.buffer_mut(0, 0).copy_from_slice(&[
            [20, 20, 20, 255],
            [240, 230, 250, 255],
            [9, 9, 9, 50],
            RED,
        ]);
        assert_eq!(off_palette(&d), 4, "the faint pixel changes too: it clears");
        quantise(&mut d, Dither::None);
        assert_eq!(
            d.buffer(0, 0),
            &[
                [0, 0, 0, 255],
                [255, 255, 255, 255],
                TRANSPARENT,
                [0, 0, 0, 255]
            ]
        );
        assert_eq!(off_palette(&d), 0);
        // a mid grey dithers into both colours
        let mut g = Document::new(4, 4);
        g.palette = d.palette.clone();
        g.buffer_mut(0, 0).fill([128, 128, 128, 255]);
        quantise(&mut g, Dither::Bayer4);
        let white = g.buffer(0, 0).iter().filter(|p| p[0] == 255).count();
        assert!((4..=12).contains(&white), "{white} of 16 white");
    }

    fn app() -> App {
        let mut a = App::with_document(Document::new(2, 1));
        a.doc.palette = vec![[0, 0, 0, 255], RED, BLUE];
        a
    }

    #[test]
    fn indexed_palette_edits_recolour_and_undo() {
        let mut a = app();
        a.doc
            .buffer_mut(0, 0)
            .copy_from_slice(&[RED, [250, 10, 10, 255]]);
        a.primary = [240, 0, 0, 255];
        a.set_indexed(true, Dither::None);
        assert_eq!(a.doc.buffer(0, 0), &[RED, RED]);
        assert_eq!(a.primary, RED, "colours snap too");
        a.edit_palette_colour(1, [0, 200, 0, 255]);
        assert_eq!(a.doc.buffer(0, 0), &[[0, 200, 0, 255]; 2]);
        assert_eq!(a.primary, [0, 200, 0, 255]);
        // swap in a whole new palette: by index
        a.set_palette(vec![[1, 1, 1, 255], [9, 9, 99, 255], [2, 2, 2, 255]]);
        assert_eq!(a.doc.buffer(0, 0), &[[9, 9, 99, 255]; 2]);
        a.remove_palette_colour(1);
        assert!(a.doc.palette.iter().all(|c| *c != [9, 9, 99, 255]));
        assert!(a.doc.buffer(0, 0).iter().all(|p| a.doc.palette.contains(p)));
        for _ in 0..4 {
            a.undo();
        }
        assert!(!a.doc.indexed);
        assert_eq!(a.doc.buffer(0, 0), &[RED, [250, 10, 10, 255]], "all undone");
        assert_eq!(a.doc.palette, vec![[0, 0, 0, 255], RED, BLUE]);
    }

    #[test]
    fn rgb_palette_edits_leave_the_art() {
        let mut a = app();
        a.doc.buffer_mut(0, 0)[0] = RED;
        a.edit_palette_colour(1, BLUE);
        a.add_palette_colour([7, 7, 7, 255]);
        a.add_palette_colour([7, 7, 7, 255]);
        assert_eq!(a.doc.palette.len(), 3 + 1, "no duplicates");
        assert_eq!(a.doc.buffer(0, 0)[0], RED);
    }

    #[test]
    fn replace_colour_scopes_and_selection() {
        let mut a = App::with_document(Document::new(2, 1));
        a.doc.buffer_mut(0, 0).copy_from_slice(&[RED, RED]);
        a.doc.add_frame(1);
        a.doc.buffer_mut(1, 0)[0] = [250, 5, 0, 255];
        a.selection = Some(crate::selection::Sel::rect(1, 0, 1, 1));
        assert_eq!(
            a.replace_colour(RED, BLUE, 0, Scope::Cel),
            1,
            "selection only"
        );
        assert_eq!(a.doc.buffer(0, 0), &[RED, BLUE]);
        a.selection = None;
        assert_eq!(
            a.replace_colour(RED, BLUE, 8, Scope::Layer),
            2,
            "both frames, with tolerance"
        );
        assert_eq!(a.doc.buffer(1, 0)[0], BLUE);
        assert_eq!(a.replace_colour(RED, BLUE, 0, Scope::All), 0);
        a.undo();
        assert_eq!(a.doc.buffer(1, 0)[0], [250, 5, 0, 255]);
        // replacing "clear" fills every transparent pixel
        assert_eq!(a.replace_colour(TRANSPARENT, BLUE, 0, Scope::Cel), 0);
        a.set_frame(1);
        assert_eq!(a.replace_colour(TRANSPARENT, BLUE, 0, Scope::Cel), 1);
    }

    #[test]
    fn ramp_is_the_picked_range() {
        let mut a = app();
        assert_eq!(a.ramp().len(), 3);
        a.palette_range = Some((2, 1));
        assert_eq!(a.ramp(), vec![RED, BLUE]);
        a.palette_range = Some((1, 9));
        assert_eq!(a.ramp().len(), 3, "a stale range means the whole palette");
    }
}
