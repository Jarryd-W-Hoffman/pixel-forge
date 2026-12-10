//! Text in pixels: fonts, and laying text out as a block of pixels.
//!
//! Three kinds of font draw the same way:
//!
//! * **Built in:** two pixel fonts drawn for Pixel Forge, *Tiny* (3×5
//!   capitals) and *Plain* (5×7 with lower case), scaled by whole numbers.
//! * **BDF** bitmap fonts, the usual format for pixel fonts.
//! * **TrueType / OpenType** (`.ttf`, `.otf`): outlines filled at a size in
//!   pixels, with no smoothing: a pixel is set when its centre is inside
//!   the letter. Pixel fonts made as outlines come out exactly at their
//!   design size.

use std::collections::HashMap;
use std::sync::Arc;

use crate::document::{Rgba, TRANSPARENT};

/// One letter, ready to place: `w`×`h` pixels, drawn `x` right of the pen
/// and `y` below the top of the line, then the pen moves `advance`.
#[derive(Clone, Debug, PartialEq)]
pub struct Glyph {
    pub w: u32,
    pub h: u32,
    pub bits: Vec<bool>,
    pub x: i32,
    pub y: i32,
    pub advance: i32,
}

/// A bitmap font: built in or read from a BDF file.
#[derive(Clone, Debug)]
pub struct BitmapFont {
    pub height: u32,
    pub glyphs: HashMap<char, Glyph>,
    /// Lower case drawn with the capitals (for fonts without it).
    pub caps_only: bool,
}

/// A font to draw with.
#[derive(Clone)]
pub enum Face {
    Bitmap {
        name: String,
        font: Arc<BitmapFont>,
    },
    Outline {
        name: String,
        font: Arc<skrifa::Font>,
    },
}

impl std::fmt::Debug for Face {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Face({})", self.name())
    }
}

impl Face {
    pub fn name(&self) -> &str {
        match self {
            Face::Bitmap { name, .. } | Face::Outline { name, .. } => name,
        }
    }

    /// Bitmap fonts grow by whole steps; outline fonts by pixels per em.
    pub fn is_outline(&self) -> bool {
        matches!(self, Face::Outline { .. })
    }

    /// A sensible size to start at: 1× for bitmaps, 16 px for outlines.
    pub fn default_size(&self) -> u32 {
        if self.is_outline() {
            16
        } else {
            1
        }
    }

    /// Height of a line at `size`.
    fn line_height(&self, size: u32) -> i32 {
        match self {
            Face::Bitmap { font, .. } => (font.height * size) as i32,
            Face::Outline { font, .. } => {
                let s = skrifa::ScalerFont::unhinted(font.as_ref().clone(), Some(size as f32));
                let m = s.metrics();
                let line = m.hhea_line().or(m.typo_line());
                match line {
                    Some(l) => (l.ascender - l.descender).ceil() as i32,
                    None => size as i32,
                }
            }
        }
    }

    /// The glyphs for `chars` at `size` (missing letters are left out).
    fn glyphs(&self, chars: &[char], size: u32) -> HashMap<char, Glyph> {
        let mut out = HashMap::new();
        match self {
            Face::Bitmap { font, .. } => {
                for &c in chars {
                    let key = if font.caps_only {
                        c.to_ascii_uppercase()
                    } else {
                        c
                    };
                    if let Some(g) = font.glyphs.get(&key) {
                        out.insert(c, scale_glyph(g, size));
                    }
                }
            }
            Face::Outline { font, .. } => {
                let s = skrifa::ScalerFont::unhinted(font.as_ref().clone(), Some(size as f32));
                let m = s.metrics();
                let ascent = m
                    .hhea_line()
                    .or(m.typo_line())
                    .map_or(size as f32, |l| l.ascender);
                let advances = s.linear_glyph_metrics();
                let charmap = font.charmap();
                for &c in chars {
                    let Some(gid) = charmap.map_unicode(c) else {
                        continue;
                    };
                    let advance = advances.h_advance(gid).round() as i32;
                    let mut path = Path::default();
                    if let Some(outline) = s.outline(gid) {
                        outline.draw(skrifa::DrawMemory::Scratch, &mut path).ok();
                    }
                    out.insert(c, fill_outline(&path.edges, ascent, advance));
                }
            }
        }
        out
    }
}

fn scale_glyph(g: &Glyph, k: u32) -> Glyph {
    if k <= 1 {
        return g.clone();
    }
    let (w, h) = (g.w * k, g.h * k);
    let bits = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| g.bits[((y / k) * g.w + x / k) as usize])
        .collect();
    Glyph {
        w,
        h,
        bits,
        x: g.x * k as i32,
        y: g.y * k as i32,
        advance: g.advance * k as i32,
    }
}

/// A straight edge from one point to another.
type Edge = ((f32, f32), (f32, f32));

/// An outline as straight edges, curves flattened.
#[derive(Default)]
struct Path {
    edges: Vec<Edge>,
    at: (f32, f32),
    start: (f32, f32),
}

impl Path {
    fn line(&mut self, to: (f32, f32)) {
        if to != self.at {
            self.edges.push((self.at, to));
        }
        self.at = to;
    }
}

impl skrifa::PathSink for Path {
    fn move_to(&mut self, x: f32, y: f32) {
        self.close();
        self.at = (x, y);
        self.start = (x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.line((x, y));
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let p0 = self.at;
        const N: usize = 8;
        for i in 1..=N {
            let t = i as f32 / N as f32;
            let u = 1.0 - t;
            self.line((
                u * u * p0.0 + 2.0 * u * t * cx + t * t * x,
                u * u * p0.1 + 2.0 * u * t * cy + t * t * y,
            ));
        }
    }
    fn curve_to(&mut self, c0x: f32, c0y: f32, c1x: f32, c1y: f32, x: f32, y: f32) {
        let p0 = self.at;
        const N: usize = 12;
        for i in 1..=N {
            let t = i as f32 / N as f32;
            let u = 1.0 - t;
            let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            self.line((
                a * p0.0 + b * c0x + c * c1x + d * x,
                a * p0.1 + b * c0y + c * c1y + d * y,
            ));
        }
    }
    fn close(&mut self) {
        let start = self.start;
        self.line(start);
    }
}

/// Fill an outline (font coordinates in pixels, y up from the baseline):
/// a pixel is set when its centre is inside (non-zero winding).
fn fill_outline(edges: &[Edge], ascent: f32, advance: i32) -> Glyph {
    // to pixel space: y down from the top of the line
    let edges: Vec<Edge> = edges
        .iter()
        .map(|&((x0, y0), (x1, y1))| ((x0, ascent - y0), (x1, ascent - y1)))
        .collect();
    if edges.is_empty() {
        return Glyph {
            w: 0,
            h: 0,
            bits: Vec::new(),
            x: 0,
            y: 0,
            advance,
        };
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for &((ax, ay), (bx, by)) in &edges {
        x0 = x0.min(ax).min(bx);
        y0 = y0.min(ay).min(by);
        x1 = x1.max(ax).max(bx);
        y1 = y1.max(ay).max(by);
    }
    let (left, top) = (x0.floor() as i32, y0.floor() as i32);
    let (w, h) = (
        (x1.ceil() as i32 - left).max(0) as u32,
        (y1.ceil() as i32 - top).max(0) as u32,
    );
    let mut bits = vec![false; (w * h) as usize];
    let mut crossings: Vec<(f32, i32)> = Vec::new();
    for row in 0..h {
        let cy = top as f32 + row as f32 + 0.5;
        crossings.clear();
        for &((ax, ay), (bx, by)) in &edges {
            let (dir, lo, hi) = if ay < by {
                (1, (ax, ay), (bx, by))
            } else {
                (-1, (bx, by), (ax, ay))
            };
            // half-open, so a shared end point counts once
            if cy < lo.1 || cy >= hi.1 {
                continue;
            }
            let t = (cy - lo.1) / (hi.1 - lo.1);
            crossings.push((lo.0 + t * (hi.0 - lo.0), dir));
        }
        crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut winding = 0;
        for pair in crossings.windows(2) {
            winding += pair[0].1;
            if winding == 0 {
                continue;
            }
            let (from, to) = (pair[0].0, pair[1].0);
            for col in 0..w {
                let cx = left as f32 + col as f32 + 0.5;
                if cx >= from && cx < to {
                    bits[(row * w + col) as usize] = true;
                }
            }
        }
    }
    Glyph {
        w,
        h,
        bits,
        x: left,
        y: top,
        advance,
    }
}

/// How text is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Centre,
    Right,
}

impl Align {
    pub const ALL: [Align; 3] = [Align::Left, Align::Centre, Align::Right];
    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            Align::Left => "Left",
            Align::Centre => "Centre",
            Align::Right => "Right",
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextOptions {
    /// Bitmap fonts: how many times bigger. Outline fonts: pixels per em.
    pub size: u32,
    /// Extra pixels between letters (may be negative).
    pub spacing: i32,
    /// Extra pixels between lines (may be negative).
    pub line_spacing: i32,
    pub align: Align,
}

impl Default for TextOptions {
    fn default() -> Self {
        Self {
            size: 1,
            spacing: 0,
            line_spacing: 1,
            align: Align::Left,
        }
    }
}

/// Text set in pixels: which pixels of a `w`×`h` block are ink.
#[derive(Clone, Debug, PartialEq)]
pub struct Set {
    pub w: i32,
    pub h: i32,
    pub ink: Vec<bool>,
}

impl Set {
    /// The block in one colour (the rest clear).
    pub fn coloured(&self, colour: Rgba) -> Vec<Rgba> {
        self.ink
            .iter()
            .map(|&b| if b { colour } else { TRANSPARENT })
            .collect()
    }
}

/// Lay `text` out in `face`: each line left to right, lines top to
/// bottom, aligned within the widest. Returns at least a 1×1 block.
pub fn set(face: &Face, text: &str, o: &TextOptions) -> Set {
    let size = o.size.max(1);
    let chars: Vec<char> = {
        let mut c: Vec<char> = text.chars().filter(|c| *c != '\n').collect();
        c.sort_unstable();
        c.dedup();
        c
    };
    let glyphs = face.glyphs(&chars, size);
    let line_h = face.line_height(size);
    // each line: (glyph, pen x) and its width
    let mut lines: Vec<(Vec<(&Glyph, i32)>, i32)> = Vec::new();
    for line in text.split('\n') {
        let mut pen = 0;
        let mut placed = Vec::new();
        let mut right = 0;
        let mut first = true;
        for c in line.chars() {
            let Some(g) = glyphs.get(&c) else { continue };
            if !first {
                pen += o.spacing;
            }
            first = false;
            placed.push((g, pen));
            right = right.max(pen + g.x + g.w as i32);
            pen += g.advance;
        }
        lines.push((placed, right));
    }
    let width = lines.iter().map(|l| l.1).max().unwrap_or(0).max(1);
    // the ink may reach above the line or below the last one
    let mut top = 0;
    let mut bottom = 1;
    for (i, (placed, _)) in lines.iter().enumerate() {
        let y = i as i32 * (line_h + o.line_spacing);
        bottom = bottom.max(y + line_h);
        for (g, _) in placed {
            top = top.min(y + g.y);
            bottom = bottom.max(y + g.y + g.h as i32);
        }
    }
    let mut left = 0;
    for (placed, _) in &lines {
        for (g, pen) in placed {
            left = left.min(pen + g.x);
        }
    }
    let (w, h) = (width - left, bottom - top);
    let mut ink = vec![false; (w * h) as usize];
    for (i, (placed, line_w)) in lines.iter().enumerate() {
        let shift = match o.align {
            Align::Left => 0,
            Align::Centre => (width - line_w) / 2,
            Align::Right => width - line_w,
        };
        let y = i as i32 * (line_h + o.line_spacing) - top;
        for (g, pen) in placed {
            for gy in 0..g.h as i32 {
                for gx in 0..g.w as i32 {
                    if g.bits[(gy * g.w as i32 + gx) as usize] {
                        let (px, py) = (pen + g.x + gx + shift - left, y + g.y + gy);
                        if px >= 0 && px < w && py >= 0 && py < h {
                            ink[(py * w + px) as usize] = true;
                        }
                    }
                }
            }
        }
    }
    Set { w, h, ink }
}

// --- fonts ---------------------------------------------------------------

/// Read a font file: `.bdf`, or TrueType / OpenType.
pub fn load(name: &str, bytes: Vec<u8>) -> Result<Face, String> {
    let stem = std::path::Path::new(name)
        .file_stem()
        .map_or(name.to_string(), |s| s.to_string_lossy().into_owned());
    if bytes.starts_with(b"STARTFONT") {
        let text = String::from_utf8_lossy(&bytes);
        return Ok(Face::Bitmap {
            name: stem,
            font: Arc::new(parse_bdf(&text)?),
        });
    }
    let font = skrifa::Font::new(bytes, 0).ok_or_else(|| {
        crate::i18n::tr("not a font Pixel Forge can read (.ttf, .otf or .bdf)").to_string()
    })?;
    if font.charmap().map_unicode('A').is_none() && font.charmap().map_unicode('a').is_none() {
        return Err(crate::i18n::tr("the font has no letters").into());
    }
    Ok(Face::Outline {
        name: stem,
        font: Arc::new(font),
    })
}

/// A BDF (Glyph Bitmap Distribution Format) font.
pub fn parse_bdf(text: &str) -> Result<BitmapFont, String> {
    let mut ascent = None;
    let mut descent = 0i32;
    let mut glyphs = HashMap::new();
    let mut lines = text.lines();
    let mut bbox_h = 0i32;
    while let Some(line) = lines.next() {
        let mut words = line.split_whitespace();
        match words.next() {
            Some("FONTBOUNDINGBOX") => {
                let v: Vec<i32> = words.filter_map(|w| w.parse().ok()).collect();
                if v.len() == 4 {
                    bbox_h = v[1];
                    ascent.get_or_insert(v[1] + v[3]);
                    descent = -v[3];
                }
            }
            Some("FONT_ASCENT") => ascent = words.next().and_then(|w| w.parse().ok()),
            Some("FONT_DESCENT") => {
                descent = words.next().and_then(|w| w.parse().ok()).unwrap_or(descent)
            }
            Some("STARTCHAR") => {
                let mut code = None;
                let mut advance = 0;
                let mut bbx = (0i32, 0i32, 0i32, 0i32);
                let mut rows: Vec<u64> = Vec::new();
                let mut row_bytes = 0;
                while let Some(line) = lines.next() {
                    let mut w = line.split_whitespace();
                    match w.next() {
                        Some("ENCODING") => code = w.next().and_then(|v| v.parse::<i64>().ok()),
                        Some("DWIDTH") => {
                            advance = w.next().and_then(|v| v.parse().ok()).unwrap_or(0)
                        }
                        Some("BBX") => {
                            let v: Vec<i32> = w.filter_map(|v| v.parse().ok()).collect();
                            if v.len() == 4 {
                                bbx = (v[0], v[1], v[2], v[3]);
                            }
                        }
                        Some("BITMAP") => {
                            for row in lines.by_ref() {
                                let row = row.trim();
                                if row == "ENDCHAR" {
                                    break;
                                }
                                row_bytes = row.len() / 2;
                                rows.push(u64::from_str_radix(row, 16).unwrap_or(0));
                            }
                            break;
                        }
                        _ => {}
                    }
                }
                let ascent = ascent.unwrap_or(bbox_h);
                let (w, h, xoff, yoff) = bbx;
                let Some(c) = code
                    .filter(|&c| c >= 0)
                    .and_then(|c| char::from_u32(c as u32))
                else {
                    continue;
                };
                if w < 0 || h < 0 || w > 64 || row_bytes > 8 {
                    continue;
                }
                let bits = (0..h)
                    .flat_map(|y| (0..w).map(move |x| (x, y)))
                    .map(|(x, y)| {
                        let row = rows.get(y as usize).copied().unwrap_or(0);
                        let shift = row_bytes as i32 * 8 - 1 - x;
                        shift >= 0 && row >> shift & 1 == 1
                    })
                    .collect();
                glyphs.insert(
                    c,
                    Glyph {
                        w: w as u32,
                        h: h as u32,
                        bits,
                        x: xoff,
                        y: ascent - (yoff + h),
                        advance,
                    },
                );
            }
            _ => {}
        }
    }
    if glyphs.is_empty() {
        return Err(crate::i18n::tr("the font has no letters").into());
    }
    let height = (ascent.unwrap_or(bbox_h) + descent).max(1) as u32;
    Ok(BitmapFont {
        height,
        glyphs,
        caps_only: false,
    })
}

/// A built-in font from rows of `#` (ink) and `.`, `/` between rows.
/// Every glyph's rows start at the top of the line; `caps` rows above the
/// baseline, so longer glyphs hang below it.
fn bitmap(defs: &[(char, &str)], height: u32, caps_only: bool) -> BitmapFont {
    let glyphs = defs
        .iter()
        .map(|&(c, rows)| {
            let rows: Vec<&str> = rows.split('/').collect();
            let w = rows.iter().map(|r| r.len()).max().unwrap_or(0) as u32;
            let h = rows.len() as u32;
            let bits = rows
                .iter()
                .flat_map(|r| (0..w as usize).map(move |x| r.as_bytes().get(x) == Some(&b'#')))
                .collect();
            let g = Glyph {
                w,
                h,
                bits,
                x: 0,
                y: 0,
                advance: w as i32 + 1,
            };
            (c, g)
        })
        .collect();
    BitmapFont {
        height,
        glyphs,
        caps_only,
    }
}

/// The fonts that come with Pixel Forge.
pub fn builtin() -> Vec<Face> {
    vec![
        Face::Bitmap {
            name: "Plain 5×7".into(),
            font: Arc::new(bitmap(PLAIN, 9, false)),
        },
        Face::Bitmap {
            name: "Tiny 3×5".into(),
            font: Arc::new(bitmap(TINY, 6, true)),
        },
    ]
}

/// 5×7 capitals and digits; lower case 5 high with ascenders and
/// descenders (two rows below the line).
const PLAIN: &[(char, &str)] = &[
    (' ', ".../.../.../.../.../.../..."),
    ('A', ".###./#...#/#...#/#####/#...#/#...#/#...#"),
    ('B', "####./#...#/#...#/####./#...#/#...#/####."),
    ('C', ".###./#...#/#..../#..../#..../#...#/.###."),
    ('D', "####./#...#/#...#/#...#/#...#/#...#/####."),
    ('E', "#####/#..../#..../####./#..../#..../#####"),
    ('F', "#####/#..../#..../####./#..../#..../#...."),
    ('G', ".###./#...#/#..../#.###/#...#/#...#/.####"),
    ('H', "#...#/#...#/#...#/#####/#...#/#...#/#...#"),
    ('I', "###/.#./.#./.#./.#./.#./###"),
    ('J', "..###/...#./...#./...#./#..#./#..#./.##.."),
    ('K', "#...#/#..#./#.#../##.../#.#../#..#./#...#"),
    ('L', "#..../#..../#..../#..../#..../#..../#####"),
    ('M', "#...#/##.##/#.#.#/#.#.#/#...#/#...#/#...#"),
    ('N', "#...#/#...#/##..#/#.#.#/#..##/#...#/#...#"),
    ('O', ".###./#...#/#...#/#...#/#...#/#...#/.###."),
    ('P', "####./#...#/#...#/####./#..../#..../#...."),
    ('Q', ".###./#...#/#...#/#...#/#.#.#/#..#./.##.#"),
    ('R', "####./#...#/#...#/####./#.#../#..#./#...#"),
    ('S', ".####/#..../#..../.###./....#/....#/####."),
    ('T', "#####/..#../..#../..#../..#../..#../..#.."),
    ('U', "#...#/#...#/#...#/#...#/#...#/#...#/.###."),
    ('V', "#...#/#...#/#...#/#...#/#...#/.#.#./..#.."),
    ('W', "#...#/#...#/#...#/#.#.#/#.#.#/#.#.#/.#.#."),
    ('X', "#...#/#...#/.#.#./..#../.#.#./#...#/#...#"),
    ('Y', "#...#/#...#/.#.#./..#../..#../..#../..#.."),
    ('Z', "#####/....#/...#./..#../.#.../#..../#####"),
    ('a', "...../...../.###./....#/.####/#...#/.####"),
    ('b', "#..../#..../#.##./##..#/#...#/#...#/####."),
    ('c', "...../...../.###./#..../#..../#...#/.###."),
    ('d', "....#/....#/.##.#/#..##/#...#/#...#/.####"),
    ('e', "...../...../.###./#...#/#####/#..../.###."),
    ('f', "..##/.#../.#../###./.#../.#../.#.."),
    ('g', "...../...../.####/#...#/#...#/.####/....#/....#/.###."),
    ('h', "#..../#..../#.##./##..#/#...#/#...#/#...#"),
    ('i', ".#./.../##./.#./.#./.#./###"),
    ('j', "..#/.../.##/..#/..#/..#/..#/#.#/.#."),
    ('k', "#.../#.../#..#/#.#./##../#.#./#..#"),
    ('l', "##./.#./.#./.#./.#./.#./###"),
    ('m', "...../...../##.#./#.#.#/#.#.#/#...#/#...#"),
    ('n', "...../...../#.##./##..#/#...#/#...#/#...#"),
    ('o', "...../...../.###./#...#/#...#/#...#/.###."),
    ('p', "...../...../####./#...#/#...#/####./#..../#..../#...."),
    ('q', "...../...../.####/#...#/#...#/.####/....#/....#/....#"),
    ('r', "...../...../#.##./##..#/#..../#..../#...."),
    ('s', "...../...../.####/#..../.###./....#/####."),
    ('t', ".#.../.#.../###../.#.../.#.../.#..#/..##."),
    ('u', "...../...../#...#/#...#/#...#/#..##/.##.#"),
    ('v', "...../...../#...#/#...#/#...#/.#.#./..#.."),
    ('w', "...../...../#...#/#...#/#.#.#/#.#.#/.#.#."),
    ('x', "...../...../#...#/.#.#./..#../.#.#./#...#"),
    ('y', "...../...../#...#/#...#/#...#/.####/....#/#...#/.###."),
    ('z', "...../...../#####/...#./..#../.#.../#####"),
    ('0', ".###./#...#/#..##/#.#.#/##..#/#...#/.###."),
    ('1', "..#../.##../..#../..#../..#../..#../.###."),
    ('2', ".###./#...#/....#/...#./..#../.#.../#####"),
    ('3', "####./....#/....#/.###./....#/....#/####."),
    ('4', "...#./..##./.#.#./#..#./#####/...#./...#."),
    ('5', "#####/#..../####./....#/....#/#...#/.###."),
    ('6', "..##./.#.../#..../####./#...#/#...#/.###."),
    ('7', "#####/....#/...#./..#../.#.../.#.../.#..."),
    ('8', ".###./#...#/#...#/.###./#...#/#...#/.###."),
    ('9', ".###./#...#/#...#/.####/....#/...#./.##.."),
    ('!', "#/#/#/#/#/./#"),
    ('"', "#.#/#.#/.../.../.../.../..."),
    ('#', ".#.#./.#.#./#####/.#.#./#####/.#.#./.#.#."),
    ('$', "..#../.####/#.#../.###./..#.#/####./..#.."),
    ('%', "##..#/##..#/...#./..#../.#.../#..##/#..##"),
    ('&', ".##../#..#./#.#../.#.../#.#.#/#..#./.##.#"),
    ('\'', "#/#/./././././."),
    ('(', "..#/.#./#../#../#../.#./..#"),
    (')', "#../.#./..#/..#/..#/.#./#.."),
    ('*', "...../..#../#.#.#/.###./#.#.#/..#../....."),
    ('+', "...../..#../..#../#####/..#../..#../....."),
    (',', "../../../../../.#/.#/#."),
    ('-', "...../...../...../#####/...../...../....."),
    ('.', "./././././././#"),
    ('/', "....#/....#/...#./..#../.#.../#..../#...."),
    (':', "./#/./././#/."),
    (';', "../.#/../../../.#/.#/#."),
    ('<', "...#/..#./.#../#.../.#../..#./...#"),
    ('=', "...../...../#####/...../#####/...../....."),
    ('>', "#.../.#../..#./...#/..#./.#../#..."),
    ('?', ".###./#...#/....#/...#./..#../...../..#.."),
    ('@', ".###./#...#/#.###/#.#.#/#.##./#..../.####"),
    ('[', "###/#../#../#../#../#../###"),
    ('\\', "#..../#..../.#.../..#../...#./....#/....#"),
    (']', "###/..#/..#/..#/..#/..#/###"),
    ('^', "..#../.#.#./#...#/...../...../...../....."),
    ('_', "...../...../...../...../...../...../#####"),
    ('`', "#../.#./.../.../.../.../..."),
    ('{', "..#/.#./.#./#../.#./.#./..#"),
    ('|', "#/#/#/#/#/#/#"),
    ('}', "#../.#./.#./..#/.#./.#./#.."),
    ('~', "...../...../.##.#/#..#./...../...../....."),
];

/// 3×5 capitals, digits and punctuation (lower case drawn as capitals).
const TINY: &[(char, &str)] = &[
    (' ', "../../../../.."),
    ('A', ".#./#.#/###/#.#/#.#"),
    ('B', "##./#.#/##./#.#/##."),
    ('C', ".##/#../#../#../.##"),
    ('D', "##./#.#/#.#/#.#/##."),
    ('E', "###/#../##./#../###"),
    ('F', "###/#../##./#../#.."),
    ('G', ".##/#../#.#/#.#/.##"),
    ('H', "#.#/#.#/###/#.#/#.#"),
    ('I', "###/.#./.#./.#./###"),
    ('J', "..#/..#/..#/#.#/.#."),
    ('K', "#.#/#.#/##./#.#/#.#"),
    ('L', "#../#../#../#../###"),
    ('M', "#.#/###/###/#.#/#.#"),
    ('N', "##./#.#/#.#/#.#/#.#"),
    ('O', ".#./#.#/#.#/#.#/.#."),
    ('P', "##./#.#/##./#../#.."),
    ('Q', ".#./#.#/#.#/##./.##"),
    ('R', "##./#.#/##./#.#/#.#"),
    ('S', ".##/#../.#./..#/##."),
    ('T', "###/.#./.#./.#./.#."),
    ('U', "#.#/#.#/#.#/#.#/###"),
    ('V', "#.#/#.#/#.#/#.#/.#."),
    ('W', "#.#/#.#/###/###/#.#"),
    ('X', "#.#/#.#/.#./#.#/#.#"),
    ('Y', "#.#/#.#/.#./.#./.#."),
    ('Z', "###/..#/.#./#../###"),
    ('0', "###/#.#/#.#/#.#/###"),
    ('1', ".#./##./.#./.#./###"),
    ('2', "##./..#/.#./#../###"),
    ('3', "##./..#/.#./..#/##."),
    ('4', "#.#/#.#/###/..#/..#"),
    ('5', "###/#../##./..#/##."),
    ('6', ".##/#../###/#.#/###"),
    ('7', "###/..#/.#./.#./.#."),
    ('8', "###/#.#/###/#.#/###"),
    ('9', "###/#.#/###/..#/##."),
    ('!', "#/#/#/./#"),
    ('"', "#.#/#.#/.../.../..."),
    ('#', "#.#/###/#.#/###/#.#"),
    ('$', ".##/##./.#./.##/##."),
    ('%', "#.#/..#/.#./#../#.#"),
    ('&', ".#./#.#/.#./#.#/.##"),
    ('\'', "#/#/././."),
    ('(', ".#/#./#./#./.#"),
    (')', "#./.#/.#/.#/#."),
    ('*', ".../#.#/.#./#.#/..."),
    ('+', ".../.#./###/.#./..."),
    (',', "././././#/#"),
    ('-', ".../.../###/.../..."),
    ('.', "././././#"),
    ('/', "..#/..#/.#./#../#.."),
    (':', "./#/./#/."),
    (';', "./#/./#/#"),
    ('<', "..#/.#./#../.#./..#"),
    ('=', ".../###/.../###/..."),
    ('>', "#../.#./..#/.#./#.."),
    ('?', "##./..#/.#./.../.#."),
    ('@', "###/#.#/#.#/#../.##"),
    ('[', "##/#./#./#./##"),
    ('\\', "#../#../.#./..#/..#"),
    (']', "##/.#/.#/.#/##"),
    ('^', ".#./#.#/.../.../..."),
    ('_', ".../.../.../.../###"),
    ('`', "#./.#/../../.."),
    ('{', ".##/.#./##./.#./.##"),
    ('|', "#/#/#/#/#"),
    ('}', "##./.#./.##/.#./##."),
    ('~', ".../.##/##./.../..."),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(s: &Set) -> Vec<String> {
        (0..s.h)
            .map(|y| {
                (0..s.w)
                    .map(|x| {
                        if s.ink[(y * s.w + x) as usize] {
                            '#'
                        } else {
                            '.'
                        }
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn every_printable_letter_is_in_both_fonts() {
        for face in builtin() {
            let Face::Bitmap { font, name } = &face else {
                unreachable!()
            };
            for c in ' '..='~' {
                let key = if font.caps_only {
                    c.to_ascii_uppercase()
                } else {
                    c
                };
                let g = font.glyphs.get(&key);
                assert!(g.is_some(), "{name}: {c:?} is missing");
                let g = g.unwrap();
                assert_eq!(g.bits.len(), (g.w * g.h) as usize, "{name}: {c:?}");
            }
        }
    }

    #[test]
    fn plain_text_is_set_letter_by_letter() {
        let face = &builtin()[0];
        let s = set(face, "Hi", &TextOptions::default());
        // H is 5 wide, a gap, i is 3 wide; the line is 9 high
        assert_eq!((s.w, s.h), (5 + 1 + 3, 9));
        assert_eq!(rows(&s)[3], "#####..#.");
        assert_eq!(rows(&s)[6], "#...#.###");
        assert_eq!(rows(&s)[7], ".........", "nothing hangs below");
    }

    #[test]
    fn descenders_hang_below_the_line() {
        let s = set(&builtin()[0], "g", &TextOptions::default());
        assert_eq!(rows(&s)[8], ".###.");
    }

    #[test]
    fn lines_spacing_size_and_alignment() {
        let tiny = &builtin()[1];
        let mut o = TextOptions::default();
        let s = set(tiny, "a\nbb", &o);
        assert_eq!((s.w, s.h), (7, 6 + 1 + 6), "lower case as capitals");
        o.align = Align::Right;
        let s = set(tiny, "a\nbb", &o);
        assert_eq!(&rows(&s)[0][..4], "....", "the short line moves right");
        assert_eq!(&rows(&s)[0][4..], ".#.");
        o = TextOptions {
            size: 2,
            spacing: 2,
            ..Default::default()
        };
        let s = set(tiny, "II", &o);
        assert_eq!(s.w, 2 * 4 + 2 + 2 * 3);
        assert_eq!(s.h, 12);
    }

    #[test]
    fn bdf_fonts_are_read() {
        let bdf = "STARTFONT 2.1\nFONTBOUNDINGBOX 3 4 0 -1\nFONT_ASCENT 3\nFONT_DESCENT 1\n\
                   CHARS 1\nSTARTCHAR T\nENCODING 84\nDWIDTH 4 0\nBBX 3 3 0 0\nBITMAP\nE0\n40\n40\nENDCHAR\nENDFONT\n";
        let face = load("t.bdf", bdf.as_bytes().to_vec()).unwrap();
        let s = set(&face, "TT", &TextOptions::default());
        assert_eq!(rows(&s), vec!["###.###", ".#...#.", ".#...#.", "......."]);
    }

    #[test]
    fn outlines_fill_pixels_whose_centres_are_inside() {
        // a 2.6 × 2.6 square from (0.2, 0.2): centres 0.5, 1.5, 2.5 inside
        let sq = [
            ((0.2, 0.2), (2.8, 0.2)),
            ((2.8, 0.2), (2.8, 2.8)),
            ((2.8, 2.8), (0.2, 2.8)),
            ((0.2, 2.8), (0.2, 0.2)),
        ];
        let g = fill_outline(&sq, 3.0, 4);
        assert_eq!((g.x, g.y, g.w, g.h), (0, 0, 3, 3));
        assert!(g.bits.iter().all(|&b| b));
        // a hole wound the other way stays clear (non-zero rule)
        let mut ring = vec![
            ((0.0, 0.0), (3.0, 0.0)),
            ((3.0, 0.0), (3.0, 3.0)),
            ((3.0, 3.0), (0.0, 3.0)),
            ((0.0, 3.0), (0.0, 0.0)),
        ];
        ring.extend([
            ((1.2, 1.2), (1.2, 1.8)),
            ((1.2, 1.8), (1.8, 1.8)),
            ((1.8, 1.8), (1.8, 1.2)),
            ((1.8, 1.2), (1.2, 1.2)),
        ]);
        let g = fill_outline(&ring, 3.0, 4);
        assert_eq!(g.bits.iter().filter(|&&b| !b).count(), 1, "the middle");
        assert!(!g.bits[4]);
    }

    #[test]
    fn real_outline_fonts_draw() {
        // egui's own font, at 12 pixels per em
        let fonts = eframe::egui::FontDefinitions::default();
        let bytes = (*fonts.font_data["Ubuntu-Light"].font).as_ref().to_vec();
        let face = load("Ubuntu-Light.ttf", bytes).unwrap();
        let s = set(
            &face,
            "Hello",
            &TextOptions {
                size: 12,
                ..Default::default()
            },
        );
        assert!(s.w > 20 && s.w < 40, "{}", s.w);
        assert!(s.h >= 12 && s.h <= 16, "{}", s.h);
        let ink = s.ink.iter().filter(|&&b| b).count();
        assert!(ink > 30, "{ink} pixels of ink");
    }
}
