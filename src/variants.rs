//! Recolouring the whole sprite: reducing it to the best N colours, and
//! colour variants (named swaps like "red team → blue team") saved with it
//! and exported beside it.
//!
//! Both change only the art: normal-map and reference layers keep their
//! pixels. A tilemap layer's tiles change with its cells, so the cells
//! still match their tiles.

use std::collections::{BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use crate::colour::Dither;
use crate::document::{Document, Rgba, TRANSPARENT};
use crate::palette;

/// The images that hold art: what recolouring changes.
pub fn art_images(doc: &Document) -> BTreeSet<usize> {
    let mut out = BTreeSet::new();
    for (l, layer) in doc.layers.iter().enumerate() {
        if layer.group || layer.normal || layer.reference {
            continue;
        }
        for f in 0..doc.frames.len() {
            out.insert(doc.cel(f, l).image);
        }
    }
    out
}

/// Change every art pixel with `f(pixel, x, y)` (positions within its
/// image or tile), and the tiles of the art's tilemap layers to match.
pub fn recolour(doc: &mut Document, mut f: impl FnMut(Rgba, u32, u32) -> Rgba) {
    let w = doc.width;
    for i in art_images(doc) {
        for (k, p) in crate::document::Image::make_mut(&mut doc.images[i])
            .iter_mut()
            .enumerate()
        {
            *p = f(*p, k as u32 % w, k as u32 / w);
        }
    }
    for layer in &mut doc.layers {
        if layer.normal || layer.reference {
            continue;
        }
        if let Some(ts) = &mut layer.tileset {
            let tw = ts.tile_w.max(1);
            for tile in &mut ts.tiles {
                for (k, p) in tile.iter_mut().enumerate() {
                    *p = f(*p, k as u32 % tw, k as u32 / tw);
                }
            }
        }
    }
}

/// How many pixels of each colour the art uses (alpha left out; clear
/// pixels not counted).
pub fn colour_counts(doc: &Document) -> HashMap<[u8; 3], u32> {
    let mut counts = HashMap::new();
    for i in art_images(doc) {
        for p in doc.images[i].iter() {
            if p[3] > 0 {
                *counts.entry([p[0], p[1], p[2]]).or_insert(0) += 1;
            }
        }
    }
    counts
}

/// Map every art pixel to its nearest colour in `pal`. `indexed` stores
/// pixels the indexed way (clear, or an opaque palette colour); otherwise
/// each keeps its own alpha. With dithering, colours between palette
/// entries become a pattern of the nearest ones.
pub fn map_to_palette(doc: &mut Document, pal: &[Rgba], dither: Dither, indexed: bool) {
    if pal.is_empty() {
        return;
    }
    let mut cache: HashMap<[u8; 3], Rgba> = HashMap::new();
    recolour(doc, |p, x, y| {
        if p[3] == 0 || (indexed && p[3] < 128) {
            return TRANSPARENT;
        }
        let c = match dither.threshold(x as i32, y as i32) {
            // nudge by up to ±24 per channel before picking the nearest
            Some(th) => {
                let d = (th - 0.5) * 48.0;
                let nudge = |v: u8| (v as f32 + d).clamp(0.0, 255.0) as u8;
                [nudge(p[0]), nudge(p[1]), nudge(p[2])]
            }
            None => [p[0], p[1], p[2]],
        };
        let near = *cache
            .entry(c)
            .or_insert_with(|| palette::snap(pal, [c[0], c[1], c[2], 255]));
        [near[0], near[1], near[2], if indexed { 255 } else { p[3] }]
    });
}

/// The `n` colours that best keep the art's look: median cut over the
/// colours it uses (weighted by how many pixels use each), refined by a
/// few rounds of k-means. Sorted dark to light within hues.
pub fn best_colours(counts: &HashMap<[u8; 3], u32>, n: usize) -> Vec<Rgba> {
    let n = n.clamp(1, 256);
    let mut colours: Vec<([u8; 3], u32)> = counts.iter().map(|(c, k)| (*c, *k)).collect();
    if colours.is_empty() {
        return Vec::new();
    }
    if colours.len() <= n {
        return sorted(
            colours
                .iter()
                .map(|(c, _)| [c[0], c[1], c[2], 255])
                .collect(),
        );
    }
    // a lot of colours (a photo, say): group near-identical ones first
    if colours.len() > 32_768 {
        let mut coarse: HashMap<[u8; 3], (u64, u64, u64, u32)> = HashMap::new();
        for (c, k) in &colours {
            let e = coarse.entry(c.map(|v| v >> 3)).or_insert((0, 0, 0, 0));
            let k64 = u64::from(*k);
            e.0 += u64::from(c[0]) * k64;
            e.1 += u64::from(c[1]) * k64;
            e.2 += u64::from(c[2]) * k64;
            e.3 += k;
        }
        colours = coarse
            .values()
            .map(|&(r, g, b, k)| {
                let k64 = u64::from(k);
                ([(r / k64) as u8, (g / k64) as u8, (b / k64) as u8], k)
            })
            .collect();
    }
    colours.sort_unstable();

    // median cut: split the box with the most spread × pixels, at the
    // weighted middle of its widest channel
    let mut boxes: Vec<Vec<([u8; 3], u32)>> = vec![colours.clone()];
    while boxes.len() < n {
        let score = |b: &Vec<([u8; 3], u32)>| {
            if b.len() < 2 {
                return 0u64;
            }
            let (ch, range) = widest(b);
            let _ = ch;
            let pixels: u64 = b.iter().map(|(_, k)| u64::from(*k)).sum();
            u64::from(range) * pixels
        };
        let Some((at, _)) = boxes
            .iter()
            .enumerate()
            .map(|(i, b)| (i, score(b)))
            .filter(|(_, s)| *s > 0)
            .max_by_key(|(_, s)| *s)
        else {
            break;
        };
        let mut b = boxes.swap_remove(at);
        let (ch, _) = widest(&b);
        b.sort_unstable_by_key(|(c, _)| c[ch]);
        let total: u64 = b.iter().map(|(_, k)| u64::from(*k)).sum();
        let mut run = 0;
        let mut cut = 1;
        for (i, (_, k)) in b.iter().enumerate() {
            run += u64::from(*k);
            if run * 2 >= total {
                cut = (i + 1).clamp(1, b.len() - 1);
                break;
            }
        }
        let rest = b.split_off(cut);
        boxes.push(b);
        boxes.push(rest);
    }
    let mut centres: Vec<[f32; 3]> = boxes.iter().map(|b| mean(b.iter())).collect();

    // k-means: move each centre to the middle of the colours nearest it
    let rounds = if n > 64 { 3 } else { 6 };
    for _ in 0..rounds {
        let pal: Vec<Rgba> = centres.iter().map(|c| to_rgba(*c)).collect();
        let mut groups: Vec<Vec<&([u8; 3], u32)>> = vec![Vec::new(); pal.len()];
        for c in &colours {
            let i = palette::nearest(&pal, [c.0[0], c.0[1], c.0[2], 255]).unwrap_or(0);
            groups[i].push(c);
        }
        for (centre, g) in centres.iter_mut().zip(&groups) {
            if !g.is_empty() {
                *centre = mean(g.iter().copied());
            }
        }
    }
    let mut out: Vec<Rgba> = centres.into_iter().map(to_rgba).collect();
    out.sort_unstable();
    out.dedup();
    sorted(out)
}

fn widest(b: &[([u8; 3], u32)]) -> (usize, u8) {
    (0..3)
        .map(|ch| {
            let (lo, hi) = b.iter().fold((255u8, 0u8), |(lo, hi), (c, _)| {
                (lo.min(c[ch]), hi.max(c[ch]))
            });
            (ch, hi.saturating_sub(lo))
        })
        .max_by_key(|(_, r)| *r)
        .unwrap_or((0, 0))
}

fn mean<'a>(colours: impl Iterator<Item = &'a ([u8; 3], u32)>) -> [f32; 3] {
    let (mut sum, mut total) = ([0f64; 3], 0f64);
    for (c, k) in colours {
        let k = f64::from(*k);
        for ch in 0..3 {
            sum[ch] += f64::from(c[ch]) * k;
        }
        total += k;
    }
    sum.map(|s| (s / total.max(1.0)) as f32)
}

fn to_rgba(c: [f32; 3]) -> Rgba {
    [
        c[0].round() as u8,
        c[1].round() as u8,
        c[2].round() as u8,
        255,
    ]
}

/// Greys first (dark to light), then by hue, dark to light within each.
fn sorted(mut colours: Vec<Rgba>) -> Vec<Rgba> {
    colours.sort_by(|a, b| {
        let key = |c: &Rgba| {
            let (h, s, l) = crate::adjust::rgb_to_hsl(*c);
            let hue = if s < 0.12 { -1 } else { (h / 30.0) as i32 };
            (hue, (l * 1000.0) as i32)
        };
        key(a).cmp(&key(b))
    });
    colours
}

/// Reduce the art to `n` colours: they become the palette, and every
/// pixel takes the nearest. Returns the palette.
pub fn reduce(doc: &mut Document, n: usize, dither: Dither) -> Vec<Rgba> {
    let pal = best_colours(&colour_counts(doc), n);
    if pal.is_empty() {
        return pal;
    }
    let indexed = doc.indexed;
    map_to_palette(doc, &pal, dither, indexed);
    doc.palette = pal.clone();
    pal
}

/// A named set of colour swaps: the same sprite in other colours.
#[derive(Clone, Debug, PartialEq)]
pub struct Variant {
    pub name: String,
    /// Each `(from, to)`: pixels of colour `from` become `to`. Colours not
    /// listed stay as they are.
    pub swaps: Vec<(Rgba, Rgba)>,
}

impl Variant {
    pub fn to(&self, from: Rgba) -> Option<Rgba> {
        self.swaps
            .iter()
            .find(|(f, _)| f[..3] == from[..3])
            .map(|(_, t)| *t)
    }

    /// Set what `from` becomes; back to itself removes the swap.
    pub fn set(&mut self, from: Rgba, to: Rgba) {
        self.swaps.retain(|(f, _)| f[..3] != from[..3]);
        if to[..3] != from[..3] {
            self.swaps.push((from, to));
        }
    }

    /// The name as a file name part: `Blue team` → `blue-team`.
    pub fn slug(&self) -> String {
        let mut out = String::new();
        for c in self.name.trim().chars() {
            if c.is_alphanumeric() {
                out.extend(c.to_lowercase());
            } else if !out.ends_with('-') && !out.is_empty() {
                out.push('-');
            }
        }
        let out = out.trim_end_matches('-').to_string();
        if out.is_empty() {
            "variant".into()
        } else {
            out
        }
    }

    /// Apply the swaps to the art and the palette.
    pub fn apply(&self, doc: &mut Document) {
        let map: HashMap<[u8; 3], [u8; 3]> = self
            .swaps
            .iter()
            .map(|(f, t)| ([f[0], f[1], f[2]], [t[0], t[1], t[2]]))
            .collect();
        if map.is_empty() {
            return;
        }
        let swap = |p: Rgba| match map.get(&[p[0], p[1], p[2]]) {
            Some(t) if p[3] > 0 => [t[0], t[1], t[2], p[3]],
            _ => p,
        };
        recolour(doc, |p, _, _| swap(p));
        for c in &mut doc.palette {
            *c = swap(*c);
        }
    }
}

/// Variant `i` of `doc`, ready to export: recoloured, with its sync
/// targets renamed `stem_<variant>`, and no variants of its own.
pub fn variant_doc(doc: &Document, i: usize) -> Document {
    let v = &doc.variants[i];
    let mut out = doc.clone();
    out.variants.clear();
    v.apply(&mut out);
    for t in &mut out.exports.targets {
        t.path = suffixed(&t.path, &v.slug());
    }
    out
}

/// `art/hero.png` → `art/hero_blue.png`.
pub fn suffixed(path: &str, slug: &str) -> String {
    let (dir, file) = path.rsplit_once('/').map_or(("", path), |(d, f)| (d, f));
    let file = match file.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => format!("{stem}_{slug}.{ext}"),
        _ => format!("{file}_{slug}"),
    };
    if dir.is_empty() && !path.starts_with('/') {
        file
    } else {
        format!("{dir}/{file}")
    }
}

/// Saved form: `["#e0543a", "#3a8ce0"]` pairs.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedVariant {
    pub name: String,
    #[serde(default)]
    pub swaps: Vec<[String; 2]>,
}

fn hex(c: Rgba) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

impl From<&Variant> for SavedVariant {
    fn from(v: &Variant) -> Self {
        SavedVariant {
            name: v.name.clone(),
            swaps: v.swaps.iter().map(|(f, t)| [hex(*f), hex(*t)]).collect(),
        }
    }
}

impl SavedVariant {
    pub fn load(&self) -> Variant {
        let parse = |s: &str| crate::io::parse_hex_colour(s);
        Variant {
            name: self.name.clone(),
            swaps: self
                .swaps
                .iter()
                .filter_map(|[f, t]| Some((parse(f)?, parse(t)?)))
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgba = [224, 84, 58, 255];
    const PINK: Rgba = [255, 176, 160, 255];
    const BLUE: Rgba = [58, 140, 224, 255];

    fn sprite() -> Document {
        let mut doc = Document::new(4, 1);
        doc.buffer_mut(0, 0)
            .copy_from_slice(&[RED, RED, PINK, TRANSPARENT]);
        doc
    }

    #[test]
    fn best_colours_finds_the_clusters() {
        // three clusters of near-identical colours, of different sizes
        let mut counts = HashMap::new();
        for d in 0..6u8 {
            counts.insert([200 + d, 20, 20], 50);
            counts.insert([20, 200 + d, 20], 10);
            counts.insert([20, 20, 200 + d], 1);
        }
        let pal = best_colours(&counts, 3);
        assert_eq!(pal.len(), 3);
        for want in [[202, 20, 20], [20, 202, 20], [20, 20, 202]] {
            assert!(
                pal.iter()
                    .any(|c| palette::distance(*c, [want[0], want[1], want[2], 255]) < 200),
                "{want:?} in {pal:?}"
            );
        }
        // fewer colours than asked for: each one, as it is
        let few: HashMap<_, _> = [([1, 2, 3], 5), ([9, 9, 9], 1)].into();
        assert_eq!(best_colours(&few, 16).len(), 2);
    }

    #[test]
    fn reduce_maps_art_but_not_normals_or_references() {
        let mut doc = sprite();
        doc.buffer_mut(0, 0)[1] = [230, 90, 60, 128]; // a half-clear near-red
        doc.add_layer(1, "Normals");
        doc.layers[1].normal = true;
        doc.buffer_mut(0, 1)[0] = crate::normals::FLAT;
        doc.add_layer(2, "Ref");
        doc.layers[2].reference = true;
        doc.buffer_mut(0, 2)[0] = [1, 2, 3, 255];
        let pal = reduce(&mut doc, 2, Dither::None);
        assert_eq!(pal.len(), 2);
        assert_eq!(doc.palette, pal);
        let art = doc.buffer(0, 0);
        assert!(pal.contains(&[art[0][0], art[0][1], art[0][2], 255]));
        assert_eq!(art[1][..3], art[0][..3], "the near-red joined the red");
        assert_eq!(art[1][3], 128, "RGB mode keeps alpha");
        assert_eq!(art[3], TRANSPARENT);
        assert_eq!(
            doc.buffer(0, 1)[0],
            crate::normals::FLAT,
            "normals untouched"
        );
        assert_eq!(doc.buffer(0, 2)[0], [1, 2, 3, 255], "references untouched");
    }

    #[test]
    fn tiles_follow_their_cells() {
        let mut doc = Document::new(4, 2);
        doc.buffer_mut(0, 0).fill(RED);
        doc.make_tilemap(0, 2, 2);
        let v = Variant {
            name: "Blue".into(),
            swaps: vec![(RED, BLUE)],
        };
        v.apply(&mut doc);
        assert!(doc.buffer(0, 0).iter().all(|p| *p == BLUE));
        let ts = doc.layers[0].tileset.as_ref().unwrap();
        assert!(
            ts.tiles[1..].iter().flatten().all(|p| *p == BLUE),
            "tiles too"
        );
        assert_eq!(
            ts.map(doc.buffer(0, 0), 4, 2),
            vec![Some(1), Some(1)],
            "cells still match their tile"
        );
    }

    #[test]
    fn a_variant_swaps_colours_and_renames_its_exports() {
        let mut doc = sprite();
        doc.palette = vec![RED, PINK];
        doc.exports.targets.push(crate::sync::Target {
            kind: crate::sync::Kind::Godot,
            path: "../game/hero.tres".into(),
            scale: 1,
        });
        let mut v = Variant {
            name: "Blue team!".into(),
            swaps: Vec::new(),
        };
        v.set(RED, BLUE);
        v.set(PINK, PINK);
        assert_eq!(
            v.swaps,
            vec![(RED, BLUE)],
            "a colour to itself isn't a swap"
        );
        doc.variants.push(v);
        let blue = variant_doc(&doc, 0);
        assert_eq!(blue.buffer(0, 0), &[BLUE, BLUE, PINK, TRANSPARENT]);
        assert_eq!(blue.palette, vec![BLUE, PINK]);
        assert_eq!(blue.exports.targets[0].path, "../game/hero_blue-team.tres");
        assert!(blue.variants.is_empty());
        assert_eq!(doc.buffer(0, 0)[0], RED, "the original is untouched");

        let saved = SavedVariant::from(&doc.variants[0]);
        assert_eq!(
            saved.swaps,
            vec![["#e0543a".to_string(), "#3a8ce0".to_string()]]
        );
        assert_eq!(saved.load(), doc.variants[0]);
    }

    #[test]
    fn variants_are_saved_in_the_project() {
        let mut doc = sprite();
        doc.variants.push(Variant {
            name: "Blue".into(),
            swaps: vec![(RED, BLUE), (PINK, [200, 220, 255, 255])],
        });
        let path = std::env::temp_dir().join(format!("pf-variants-{}.pxf", std::process::id()));
        for layout in [crate::io::PxfLayout::Packed, crate::io::PxfLayout::Text] {
            crate::io::save_pxf_as(&path, &doc, layout).unwrap();
            assert_eq!(crate::io::load_pxf(&path).unwrap().variants, doc.variants);
        }
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"#e0543a\""), "readable in text projects");
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn file_names_take_the_variant() {
        assert_eq!(suffixed("hero.png", "blue"), "hero_blue.png");
        assert_eq!(suffixed("a/b/hero.tres", "x"), "a/b/hero_x.tres");
        assert_eq!(suffixed("/abs/hero", "x"), "/abs/hero_x");
        let v = |n: &str| Variant {
            name: n.into(),
            swaps: vec![],
        };
        assert_eq!(v("  Fire  Slime ").slug(), "fire-slime");
        assert_eq!(v("???").slug(), "variant");
    }
}
