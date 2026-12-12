//! File input/output: the `.pxf` project format, PNG import and export.
//!
//! A `.pxf` file is gzip-compressed JSON. Images are base64 of raw RGBA
//! bytes, row by row; each frame lists one cel per layer, pointing at an
//! image (cels that share an image are linked):
//!
//! ```json
//! { "format": "pixel-forge", "version": 2, "width": 32, "height": 32,
//!   "layers": [{ "name": "Layer 1", "visible": true, "opacity": 255, "locked": false }],
//!   "frames": [{ "delay_ms": 100, "cels": [{ "image": 0, "opacity": 255 }] }],
//!   "images": ["AAAA…"],
//!   "tags": [{ "name": "walk", "from": 0, "to": 3, "direction": "forward", "colour": "#e0543a" }],
//!   "palette": ["#000000", "#ffffff"], "indexed": false }
//! ```
//!
//! Layers may also carry `blend`, `group`, `depth` and `collapsed` (groups
//! and blend modes), and the file `slices` and `exports`; each is left out
//! when it has its default value.
//!
//! Version 1 files (no cels: each frame has `"layers": [base64…]`) still open.
//!
//! **Text layout** (version 3, for version control): plain, indented JSON
//! where each image is an array of rows, one character code per pixel,
//! with a colour `key`. Changing a pixel changes one line of a diff:
//!
//! ```json
//! "key": { "0": "#000000ff", "1": "#ffffffff" },
//! "images": [[
//!   "..00..",
//!   ".0110.",
//!   "..00.."
//! ]]
//! ```
//!
//! `.` is fully clear. Palette colours get codes in palette order, and
//! other colours follow, so codes stay put from save to save. With more
//! than 91 colours each code is two characters (then three, four).

use std::io::{Read, Write};
use std::path::Path;

use base64::Engine;
use image::ImageEncoder;
use serde::{Deserialize, Serialize};

use crate::document::{Cel, Direction, Document, Frame, LayerInfo, Rgba, Tag};

/// Largest canvas side Pixel Forge creates, opens or imports.
pub const MAX_SIZE: u32 = 4096;
const FORMAT: &str = "pixel-forge";
/// The newest version this build reads, and writes in the text layout.
const VERSION: u32 = 3;
/// Packed files are written as version 2, which older builds still open.
const PACKED_VERSION: u32 = 2;

/// How a `.pxf` is laid out on disk. Both hold exactly the same project.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PxfLayout {
    /// Gzipped JSON with base64 images: small.
    Packed,
    /// Plain JSON with images as rows of characters: readable diffs.
    Text,
}

#[derive(Serialize, Deserialize)]
struct PxfFile {
    format: String,
    version: u32,
    width: u32,
    height: u32,
    layers: Vec<PxfLayer>,
    frames: Vec<PxfFrame>,
    /// Text layout: pixel code → `#rrggbbaa`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<serde_json::Map<String, serde_json::Value>>,
    #[serde(default)]
    images: Vec<PxfImage>,
    #[serde(default)]
    tags: Vec<PxfTag>,
    #[serde(default)]
    palette: Vec<String>,
    #[serde(default)]
    indexed: bool,
    /// Game-engine sync targets.
    #[serde(default, skip_serializing_if = "crate::sync::Exports::is_empty")]
    exports: crate::sync::Exports,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    slices: Vec<crate::slices::Slice>,
    /// Custom grid, guides, pixel ratio.
    #[serde(default, skip_serializing_if = "crate::aids::Aids::is_default")]
    aids: crate::aids::Aids,
    /// Colour variants: named swaps.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    variants: Vec<crate::variants::SavedVariant>,
}

#[derive(Serialize, Deserialize)]
struct PxfCel {
    image: usize,
    opacity: u8,
    /// A rigged part's pose: [tenths of a degree, dx, dy, rest image].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pose: Option<[i64; 4]>,
}

#[derive(Serialize, Deserialize)]
struct PxfTag {
    name: String,
    from: usize,
    to: usize,
    direction: String,
    colour: String,
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    repeat: u32,
}

fn is_zero_u32(n: &u32) -> bool {
    *n == 0
}

#[derive(Serialize, Deserialize)]
struct PxfLayer {
    name: String,
    visible: bool,
    opacity: u8,
    locked: bool,
    /// Tilemap layers only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tileset: Option<PxfTileset>,
    /// Blend mode key; normal when missing.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    blend: String,
    /// A layer group (its layers follow it, one level deeper).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    group: bool,
    #[serde(default, skip_serializing_if = "is_zero")]
    depth: u8,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    collapsed: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    reference: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    normal: bool,
    /// A bone's joint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pivot: Option<(i32, i32)>,
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

#[derive(Serialize, Deserialize)]
struct PxfTileset {
    tile_w: u32,
    tile_h: u32,
    /// Tiles 1, 2, 3 …, each base64 RGBA (tile 0, the empty tile, is implied).
    tiles: Vec<PxfImage>,
    /// Cells may show tiles flipped or turned.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    flips: bool,
    /// Auto-tiling sets: a name and 16 tile numbers (by neighbour mask).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    terrains: Vec<PxfTerrain>,
}

#[derive(Serialize, Deserialize)]
struct PxfTerrain {
    name: String,
    tiles: Vec<usize>,
}

/// One image: base64 RGBA (packed) or rows of pixel codes (text).
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum PxfImage {
    Packed(String),
    Rows(Vec<String>),
}

/// The characters pixel codes are made of: printable ASCII that needs no
/// escaping in JSON, without `.` (clear).
const CODE_CHARS: &[u8; 91] =
    b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ!#$%&'()*+,-/:;<=>?@[]^_`{|}~";

/// Codes for every colour in a document, for the text layout.
struct ColourKey {
    width: usize,
    codes: std::collections::HashMap<Rgba, Vec<u8>>,
}

impl ColourKey {
    fn build<'a>(palette: &[Rgba], images: impl Iterator<Item = &'a [Rgba]>) -> Self {
        let mut index = std::collections::HashMap::new();
        for (i, &c) in palette.iter().enumerate() {
            index.entry(c).or_insert(i);
        }
        let mut extra = std::collections::BTreeSet::new();
        let mut used = std::collections::HashSet::new();
        for img in images {
            for &c in img {
                if used.insert(c) && c != [0; 4] && !index.contains_key(&c) {
                    extra.insert(c);
                }
            }
        }
        let n = palette.len();
        for (i, c) in extra.into_iter().enumerate() {
            index.insert(c, n + i);
        }
        let total = index.len().max(palette.len());
        let mut width = 1;
        while CODE_CHARS.len().pow(width as u32) < total {
            width += 1;
        }
        let mut codes = std::collections::HashMap::new();
        codes.insert([0; 4], vec![b'.'; width]);
        for (c, i) in index {
            if c != [0; 4] && used.contains(&c) {
                codes.insert(c, code(i, width));
            }
        }
        Self { width, codes }
    }

    /// The `key` object, in code order.
    fn json(&self) -> serde_json::Map<String, serde_json::Value> {
        let mut entries: Vec<_> = self
            .codes
            .iter()
            .filter(|(c, _)| **c != [0; 4])
            .map(|(c, k)| (k.clone(), *c))
            .collect();
        entries.sort_by_key(|(k, _)| {
            k.iter().fold(0usize, |n, b| {
                n * 91 + CODE_CHARS.iter().position(|x| x == b).unwrap_or(0)
            })
        });
        entries
            .into_iter()
            .map(|(k, c)| (String::from_utf8(k).unwrap_or_default(), hex_rgba(c).into()))
            .collect()
    }

    fn rows(&self, pixels: &[Rgba], w: u32) -> PxfImage {
        PxfImage::Rows(
            pixels
                .chunks(w as usize)
                .map(|row| {
                    let mut s = Vec::with_capacity(row.len() * self.width);
                    for c in row {
                        s.extend_from_slice(&self.codes[c]);
                    }
                    String::from_utf8(s).unwrap_or_default()
                })
                .collect(),
        )
    }
}

fn code(mut i: usize, width: usize) -> Vec<u8> {
    let mut out = vec![0; width];
    for slot in out.iter_mut().rev() {
        *slot = CODE_CHARS[i % CODE_CHARS.len()];
        i /= CODE_CHARS.len();
    }
    out
}

/// Read a text-layout `key`: code → colour, and the code width.
fn parse_key(
    key: &serde_json::Map<String, serde_json::Value>,
) -> Result<(std::collections::HashMap<Vec<u8>, Rgba>, usize), String> {
    let width = key.keys().next().map_or(1, |k| k.len());
    let mut map = std::collections::HashMap::new();
    map.insert(vec![b'.'; width], [0; 4]);
    for (k, v) in key {
        let colour = v
            .as_str()
            .and_then(|s| s.strip_prefix('#'))
            .filter(|s| s.len() == 8)
            .and_then(|s| u32::from_str_radix(s, 16).ok())
            .map(u32::to_be_bytes)
            .ok_or_else(|| format!("key \"{k}\": not a #rrggbbaa colour"))?;
        if k.len() != width || !k.bytes().all(|b| CODE_CHARS.contains(&b)) {
            return Err(format!(
                "key \"{k}\": codes must be {width} of 0-9, a-z, A-Z or symbols"
            ));
        }
        map.insert(k.as_bytes().to_vec(), colour);
    }
    Ok((map, width))
}

/// Decode one image of `w`×`h` pixels.
fn decode_image(
    img: &PxfImage,
    w: u32,
    h: u32,
    key: Option<&(std::collections::HashMap<Vec<u8>, Rgba>, usize)>,
    what: &str,
) -> Result<Vec<Rgba>, String> {
    match img {
        PxfImage::Packed(data) => {
            let raw = b64()
                .decode(data)
                .map_err(|_| format!("{what}: bad pixel data"))?;
            if raw.len() != (w * h * 4) as usize {
                return Err(format!("{what}: wrong amount of pixel data"));
            }
            Ok(raw.as_chunks::<4>().0.to_vec())
        }
        PxfImage::Rows(rows) => {
            let (map, width) = key.ok_or_else(|| format!("{what}: rows of pixels but no key"))?;
            if rows.len() != h as usize {
                return Err(format!("{what}: has {} rows, not {h}", rows.len()));
            }
            let mut out = Vec::with_capacity((w * h) as usize);
            for (y, row) in rows.iter().enumerate() {
                let bytes = row.as_bytes();
                if bytes.len() != w as usize * width {
                    return Err(format!(
                        "{what}, row {}: {} characters, not {}",
                        y + 1,
                        bytes.len(),
                        w as usize * width
                    ));
                }
                for (x, c) in bytes.chunks(*width).enumerate() {
                    out.push(*map.get(c).ok_or_else(|| {
                        format!(
                            "{what}, row {}, column {}: \"{}\" isn't in the key",
                            y + 1,
                            x + 1,
                            String::from_utf8_lossy(c)
                        )
                    })?);
                }
            }
            Ok(out)
        }
    }
}

#[derive(Serialize, Deserialize)]
struct PxfFrame {
    delay_ms: u32,
    /// Version 2: one cel per layer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    cels: Vec<PxfCel>,
    /// Version 1: one base64 image per layer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    layers: Vec<PxfImage>,
}

fn b64() -> base64::engine::GeneralPurpose {
    base64::engine::general_purpose::STANDARD
}

fn hex(c: Rgba) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

pub fn parse_hex_colour(s: &str) -> Option<Rgba> {
    let v = u32::from_str_radix(s.trim_start_matches('#'), 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8, 255])
}

/// Serialise a project to `.pxf` bytes in either layout.
pub fn to_pxf_as(doc: &Document, layout: PxfLayout) -> Result<Vec<u8>, String> {
    let key = (layout == PxfLayout::Text).then(|| {
        let tiles = doc
            .layers
            .iter()
            .filter_map(|l| l.tileset.as_ref())
            .flat_map(|t| t.tiles.iter().skip(1));
        ColourKey::build(
            &doc.palette,
            doc.images
                .iter()
                .map(|i| i.as_slice())
                .chain(tiles.map(|t| t.as_slice())),
        )
    });
    let image = |pixels: &[Rgba], w: u32| match &key {
        Some(k) => k.rows(pixels, w),
        None => PxfImage::Packed(b64().encode(pixels.as_flattened())),
    };
    let file = PxfFile {
        format: FORMAT.into(),
        version: if key.is_some() {
            VERSION
        } else {
            PACKED_VERSION
        },
        key: key.as_ref().map(ColourKey::json),
        width: doc.width,
        height: doc.height,
        layers: doc
            .layers
            .iter()
            .map(|l| PxfLayer {
                name: l.name.clone(),
                visible: l.visible,
                opacity: l.opacity,
                locked: l.locked,
                tileset: l.tileset.as_ref().map(|t| PxfTileset {
                    tile_w: t.tile_w,
                    tile_h: t.tile_h,
                    tiles: t.tiles.iter().skip(1).map(|p| image(p, t.tile_w)).collect(),
                    flips: t.flips,
                    terrains: t
                        .terrains
                        .iter()
                        .map(|tr| PxfTerrain {
                            name: tr.name.clone(),
                            tiles: tr.tiles.to_vec(),
                        })
                        .collect(),
                }),
                blend: match l.blend {
                    crate::blend::BlendMode::Normal => String::new(),
                    b => b.key().into(),
                },
                group: l.group,
                depth: l.depth,
                collapsed: l.collapsed,
                reference: l.reference,
                normal: l.normal,
                pivot: l.pivot,
            })
            .collect(),
        frames: doc
            .frames
            .iter()
            .map(|f| PxfFrame {
                delay_ms: f.delay_ms,
                cels: f
                    .cels
                    .iter()
                    .map(|c| PxfCel {
                        image: c.image,
                        opacity: c.opacity,
                        pose: c
                            .pose
                            .map(|p| [p.angle as i64, p.dx as i64, p.dy as i64, p.rest as i64]),
                    })
                    .collect(),
                layers: Vec::new(),
            })
            .collect(),
        images: doc.images.iter().map(|buf| image(buf, doc.width)).collect(),
        tags: doc
            .tags
            .iter()
            .map(|t| PxfTag {
                name: t.name.clone(),
                from: t.from,
                to: t.to,
                direction: t.direction.key().into(),
                colour: hex(t.colour),
                repeat: t.repeat,
            })
            .collect(),
        palette: doc.palette.iter().copied().map(hex).collect(),
        indexed: doc.indexed,
        exports: doc.exports.clone(),
        slices: doc.slices.clone(),
        aids: doc.aids.clone(),
        variants: doc.variants.iter().map(Into::into).collect(),
    };
    if layout == PxfLayout::Text {
        let mut json = serde_json::to_vec_pretty(&file).map_err(|e| e.to_string())?;
        json.push(b'\n');
        return Ok(json);
    }
    let json = serde_json::to_vec(&file).map_err(|e| e.to_string())?;
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(&json).map_err(|e| e.to_string())?;
    gz.finish().map_err(|e| e.to_string())
}

/// Parse `.pxf` bytes (gzipped, or plain JSON for hand-edited files).
pub fn from_pxf(bytes: &[u8]) -> Result<Document, String> {
    let json = if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(bytes)
            .read_to_end(&mut out)
            .map_err(|e| format!("not a valid Pixel Forge file ({e})"))?;
        out
    } else {
        bytes.to_vec()
    };
    let file: PxfFile =
        serde_json::from_slice(&json).map_err(|e| format!("not a valid Pixel Forge file ({e})"))?;
    if file.format != FORMAT {
        return Err("not a Pixel Forge file".into());
    }
    if file.version > VERSION {
        return Err(format!(
            "made by a newer Pixel Forge (format version {})",
            file.version
        ));
    }
    if file.width == 0 || file.height == 0 || file.width > MAX_SIZE || file.height > MAX_SIZE {
        return Err(format!(
            "canvas size {}×{} is outside 1–{MAX_SIZE}",
            file.width, file.height
        ));
    }
    if file.layers.is_empty() || file.frames.is_empty() {
        return Err("file has no layers or frames".into());
    }
    let key = file.key.as_ref().map(parse_key).transpose()?;
    let (w, h) = (file.width, file.height);
    let decode = |img: &PxfImage, what: &str| decode_image(img, w, h, key.as_ref(), what);
    // decoding a big document's images is real work: all at once
    let indices: Vec<usize> = (0..file.images.len()).collect();
    let mut images: Vec<crate::document::Image> = crate::parallel::map(&indices, |i| {
        decode(&file.images[i], &format!("image {}", i + 1))
    })
    .into_iter()
    .map(|r| r.map(Into::into))
    .collect::<Result<_, _>>()?;
    let mut frames = Vec::with_capacity(file.frames.len());
    for (fi, f) in file.frames.into_iter().enumerate() {
        let cels = if file.version < 2 {
            if f.layers.len() != file.layers.len() {
                return Err(format!("frame {} has the wrong number of layers", fi + 1));
            }
            let mut cels = Vec::new();
            for (li, data) in f.layers.iter().enumerate() {
                images.push(decode(data, &format!("frame {}, layer {}", fi + 1, li + 1))?.into());
                cels.push(Cel {
                    image: images.len() - 1,
                    opacity: 255,
                    pose: None,
                });
            }
            cels
        } else {
            if f.cels.len() != file.layers.len() {
                return Err(format!("frame {} has the wrong number of layers", fi + 1));
            }
            let mut cels = Vec::new();
            for c in &f.cels {
                if c.image >= images.len() {
                    return Err(format!("frame {} uses a missing image", fi + 1));
                }
                let pose = match c.pose {
                    Some([a, dx, dy, rest]) => {
                        if rest < 0 || rest as usize >= images.len() {
                            return Err(format!("frame {} poses a missing image", fi + 1));
                        }
                        let i16_of = |v: i64| v.clamp(i16::MIN as i64, i16::MAX as i64) as i16;
                        Some(crate::document::Pose {
                            angle: i16_of(a),
                            dx: i16_of(dx),
                            dy: i16_of(dy),
                            rest: rest as usize,
                        })
                    }
                    None => None,
                };
                cels.push(Cel {
                    image: c.image,
                    opacity: c.opacity,
                    pose,
                });
            }
            cels
        };
        frames.push(Frame {
            cels,
            delay_ms: f.delay_ms.max(10),
        });
    }
    let n = frames.len();
    let tags = file
        .tags
        .into_iter()
        .filter(|t| t.from <= t.to && t.to < n)
        .map(|t| Tag {
            repeat: t.repeat,
            name: t.name,
            from: t.from,
            to: t.to,
            direction: Direction::from_key(&t.direction).unwrap_or_default(),
            colour: parse_hex_colour(&t.colour).unwrap_or(crate::document::TAG_COLOURS[0]),
        })
        .collect();
    let mut layers = Vec::new();
    for (li, l) in file.layers.into_iter().enumerate() {
        let tileset = match l.tileset {
            None => None,
            Some(t) => {
                if t.tile_w == 0 || t.tile_h == 0 || t.tile_w > MAX_SIZE || t.tile_h > MAX_SIZE {
                    return Err(format!("layer {}: bad tile size", li + 1));
                }
                let mut set = crate::tilemap::Tileset::new(t.tile_w, t.tile_h);
                for (k, img) in t.tiles.iter().enumerate() {
                    set.tiles.push(decode_image(
                        img,
                        t.tile_w,
                        t.tile_h,
                        key.as_ref(),
                        &format!("layer {}, tile {}", li + 1, k + 1),
                    )?);
                }
                set.flips = t.flips;
                for tr in t.terrains {
                    let mut tiles = [0; 16];
                    for (m, &k) in tr.tiles.iter().take(16).enumerate() {
                        // a tile number past the end means "not assigned"
                        tiles[m] = if k < set.tiles.len() { k } else { 0 };
                    }
                    set.terrains.push(crate::tilemap::Terrain {
                        name: tr.name,
                        tiles,
                    });
                }
                Some(set)
            }
        };
        let blend = if l.blend.is_empty() {
            Default::default()
        } else {
            crate::blend::BlendMode::from_key(&l.blend)
                .ok_or_else(|| format!("layer {}: unknown blend mode \"{}\"", li + 1, l.blend))?
        };
        // a layer can be at most one level deeper than the one before it
        let max_depth = layers
            .last()
            .map_or(0, |p: &LayerInfo| p.depth + u8::from(p.group));
        if l.depth > max_depth {
            return Err(format!("layer {}: nested deeper than its group", li + 1));
        }
        layers.push(LayerInfo {
            visible: l.visible,
            opacity: l.opacity,
            locked: l.locked,
            tileset,
            blend,
            group: l.group,
            depth: l.depth,
            collapsed: l.collapsed,
            reference: l.reference,
            normal: l.normal,
            pivot: l.pivot,
            ..LayerInfo::new(l.name)
        });
    }
    let mut doc = Document {
        width: file.width,
        height: file.height,
        layers,
        frames,
        images,
        tags,
        palette: file
            .palette
            .iter()
            .filter_map(|s| parse_hex_colour(s))
            .collect(),
        indexed: file.indexed,
        exports: file.exports,
        slices: file.slices,
        aids: file.aids,
        variants: file.variants.iter().map(|v| v.load()).collect(),
    };
    for s in &mut doc.slices {
        s.clamp();
    }
    if doc.palette.is_empty() {
        doc.palette = crate::palette::default_palette();
        doc.indexed = false;
    }
    doc.compact();
    // a hand-edited file may have cells its tileset lacks
    for l in 0..doc.layers.len() {
        doc.absorb_tiles(l);
    }
    Ok(doc)
}

/// Write bytes next to `path` and rename over it, so a crash mid-write
/// never leaves a half-written file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// Save a project, keeping the layout of the file already at `path`
/// (packed for a new file).
pub fn save_pxf(path: &Path, doc: &Document) -> Result<(), String> {
    save_pxf_as(path, doc, layout_of(path).unwrap_or(PxfLayout::Packed))
}

pub fn save_pxf_as(path: &Path, doc: &Document, layout: PxfLayout) -> Result<(), String> {
    write_atomic(path, &to_pxf_as(doc, layout)?)
}

/// The layout of the `.pxf` at `path`, if there is one.
/// Is this an Aseprite file's name (`.aseprite` or `.ase`)?
pub fn is_ase(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("aseprite") || e.eq_ignore_ascii_case("ase"))
}

pub fn layout_of(path: &Path) -> Option<PxfLayout> {
    let mut head = [0u8; 2];
    let mut f = std::fs::File::open(path).ok()?;
    f.read_exact(&mut head).ok()?;
    Some(if head == [0x1f, 0x8b] {
        PxfLayout::Packed
    } else {
        PxfLayout::Text
    })
}

pub fn load_pxf(path: &Path) -> Result<Document, String> {
    from_pxf(&std::fs::read(path).map_err(|e| e.to_string())?)
}

/// Open a PNG (or any image the `image` crate reads) as a new document.
#[cfg(test)]
pub fn import_png(path: &Path) -> Result<Document, String> {
    png_from_bytes(path, &std::fs::read(path).map_err(|e| e.to_string())?)
}

/// [`import_png`] for an image's bytes; `path` names the layer.
pub fn png_from_bytes(path: &Path, bytes: &[u8]) -> Result<Document, String> {
    let img = image::load_from_memory(bytes)
        .map_err(|e| e.to_string())?
        .to_rgba8();
    let (w, h) = img.dimensions();
    if w > MAX_SIZE || h > MAX_SIZE {
        return Err(format!(
            "image is {w}×{h}; Pixel Forge edits up to {MAX_SIZE}×{MAX_SIZE}"
        ));
    }
    let mut doc = Document::new(w, h);
    if let Some(stem) = path.file_stem() {
        doc.layers[0].name = stem.to_string_lossy().into_owned();
    }
    for (dst, px) in doc.buffer_mut(0, 0).iter_mut().zip(img.pixels()) {
        *dst = px.0;
    }
    Ok(doc)
}

/// Nearest-neighbour upscale of an RGBA buffer.
pub fn upscale(pixels: &[Rgba], w: u32, h: u32, scale: u32) -> Vec<u8> {
    let s = scale.max(1);
    let mut out = Vec::with_capacity((w * s * h * s * 4) as usize);
    for y in 0..h * s {
        let row = (y / s) * w;
        for x in 0..w * s {
            out.extend_from_slice(&pixels[(row + x / s) as usize]);
        }
    }
    out
}

pub fn export_png(doc: &Document, frame: usize, scale: u32, path: &Path) -> Result<(), String> {
    let px = doc.composite(frame);
    let s = scale.max(1);
    let bytes = upscale(&px, doc.width, doc.height, s);
    image::save_buffer(
        path,
        &bytes,
        doc.width * s,
        doc.height * s,
        image::ExtendedColorType::Rgba8,
    )
    .map_err(|e| e.to_string())
}

/// RGBA bytes as a PNG file's bytes.
pub fn encode_png(rgba: &[u8], w: u32, h: u32) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(rgba, w, h, image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

/// One frame as PNG bytes, scaled.
pub fn png_bytes(doc: &Document, frame: usize, scale: u32) -> Result<Vec<u8>, String> {
    let s = scale.max(1);
    let px = upscale(&doc.composite(frame), doc.width, doc.height, s);
    encode_png(&px, doc.width * s, doc.height * s)
}

/// One slice of a frame as PNG bytes, scaled.
pub fn slice_png_bytes(
    doc: &Document,
    frame: usize,
    slice: &crate::slices::Slice,
    scale: u32,
) -> Result<Vec<u8>, String> {
    let s = scale.max(1);
    let (w, h) = (slice.bounds.w, slice.bounds.h);
    let px = upscale(&doc.slice_pixels(frame, slice), w, h, s);
    encode_png(&px, w * s, h * s)
}

fn hex_rgba(c: Rgba) -> String {
    format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3])
}

/// Encode `frames` (in playing order; frames may repeat, as in
/// ping-pong) as a looping animated GIF. GIF has 1-bit transparency, so
/// pixels under 50% alpha become transparent and the rest opaque; frames
/// with over 256 colours are quantised.
pub fn to_gif(doc: &Document, frames: &[usize], scale: u32) -> Result<Vec<u8>, String> {
    let s = scale.max(1);
    let (w, h) = (doc.width * s, doc.height * s);
    let (w16, h16) = (
        u16::try_from(w).map_err(|_| "GIF is too wide")?,
        u16::try_from(h).map_err(|_| "GIF is too tall")?,
    );
    let mut out = Vec::new();
    {
        let mut enc = gif::Encoder::new(&mut out, w16, h16, &[]).map_err(|e| e.to_string())?;
        enc.set_repeat(gif::Repeat::Infinite)
            .map_err(|e| e.to_string())?;
        // choosing each frame's colours is the slow part: many frames at once
        let quantised = |i: usize| {
            let mut rgba = upscale(&doc.composite(i), doc.width, doc.height, s);
            for px in rgba.as_chunks_mut::<4>().0 {
                px[3] = if px[3] >= 128 { 255 } else { 0 };
            }
            let mut frame = gif::Frame::from_rgba_speed(w16, h16, &mut rgba, 10);
            frame.make_lzw_pre_encoded(); // and compressing it
            frame
        };
        crate::parallel::each(frames, quantised, |i, mut frame| {
            // GIF delays are in hundredths of a second
            frame.delay = (doc.frames[i].delay_ms / 10).clamp(1, u16::MAX as u32) as u16;
            frame.dispose = gif::DisposalMethod::Background;
            enc.write_lzw_pre_encoded_frame(&frame)
                .map_err(|e| e.to_string())
        })?;
    }
    Ok(out)
}

/// What Export animation writes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExportKind {
    #[default]
    Gif,
    Apng,
    Webp,
    /// Every frame in one PNG (with JSON, if asked).
    Sheet,
}

impl ExportKind {
    pub const ALL: [ExportKind; 4] = [
        ExportKind::Gif,
        ExportKind::Apng,
        ExportKind::Webp,
        ExportKind::Sheet,
    ];

    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            ExportKind::Gif => "GIF",
            ExportKind::Apng => "Animated PNG",
            ExportKind::Webp => "Animated WebP",
            ExportKind::Sheet => "Sprite sheet",
        })
    }

    pub fn ext(self) -> &'static str {
        match self {
            ExportKind::Gif => "gif",
            ExportKind::Webp => "webp",
            ExportKind::Apng | ExportKind::Sheet => "png",
        }
    }

    /// An animation that plays (rather than a sheet).
    pub fn plays(self) -> bool {
        self != ExportKind::Sheet
    }

    /// Encode an animation of `frames`, in playing order.
    pub fn encode(self, doc: &Document, frames: &[usize], scale: u32) -> Result<Vec<u8>, String> {
        match self {
            ExportKind::Gif => to_gif(doc, frames, scale),
            ExportKind::Apng => to_apng(doc, frames, scale),
            ExportKind::Webp => to_webp(doc, frames, scale),
            ExportKind::Sheet => Err("a sheet isn't an animation".into()),
        }
    }
}

/// An animated PNG: full colour and partial transparency (unlike GIF),
/// playing `frames` in order, forever. Browsers show it like a GIF.
pub fn to_apng(doc: &Document, frames: &[usize], scale: u32) -> Result<Vec<u8>, String> {
    let s = scale.max(1);
    let (w, h) = (doc.width * s, doc.height * s);
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_animated(frames.len().max(1) as u32, 0)
            .map_err(|e| e.to_string())?;
        let mut writer = enc.write_header().map_err(|e| e.to_string())?;
        let image = |i: usize| upscale(&doc.composite(i), doc.width, doc.height, s);
        crate::parallel::each(frames, image, |i, rgba| {
            let delay = doc.frames[i].delay_ms.clamp(1, u16::MAX as u32) as u16;
            writer
                .set_frame_delay(delay, 1000)
                .map_err(|e| e.to_string())?;
            writer.write_image_data(&rgba).map_err(|e| e.to_string())
        })?;
        writer.finish().map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// A RIFF chunk: tag, little-endian size, data, padded to an even length.
fn riff_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
    out.extend(tag);
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
}

fn u24(out: &mut Vec<u8>, v: u32) {
    out.extend(&v.to_le_bytes()[..3]);
}

/// The image data (`VP8L` chunk, header included) of one lossless WebP.
fn webp_frame(rgba: &[u8], w: u32, h: u32) -> Result<Vec<u8>, String> {
    let mut still = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut still)
        .encode(rgba, w, h, image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    // RIFF header (12 bytes), then chunks: find the VP8L one
    let mut pos = 12;
    while pos + 8 <= still.len() {
        let size =
            u32::from_le_bytes(still[pos + 4..pos + 8].try_into().expect("4 bytes")) as usize;
        let end = (pos + 8 + size + size % 2).min(still.len());
        if &still[pos..pos + 4] == b"VP8L" {
            return Ok(still[pos..end].to_vec());
        }
        pos = end;
    }
    Err("the WebP encoder made no image data".into())
}

/// An animated WebP, lossless, playing `frames` in order, forever. Each
/// frame is a whole lossless WebP image in the animation container.
pub fn to_webp(doc: &Document, frames: &[usize], scale: u32) -> Result<Vec<u8>, String> {
    let s = scale.max(1);
    let (w, h) = (doc.width * s, doc.height * s);
    if w > 1 << 14 || h > 1 << 14 {
        return Err("WebP images are at most 16384 pixels across".into());
    }
    let mut body = b"WEBP".to_vec();
    let mut vp8x = vec![0x12, 0, 0, 0]; // animation + alpha
    u24(&mut vp8x, w - 1);
    u24(&mut vp8x, h - 1);
    riff_chunk(&mut body, b"VP8X", &vp8x);
    riff_chunk(&mut body, b"ANIM", &[0, 0, 0, 0, 0, 0]); // clear background, loop forever
    let encoded =
        |i: usize| webp_frame(&upscale(&doc.composite(i), doc.width, doc.height, s), w, h);
    crate::parallel::each(frames, encoded, |i, data| {
        let mut anmf = Vec::new();
        u24(&mut anmf, 0);
        u24(&mut anmf, 0);
        u24(&mut anmf, w - 1);
        u24(&mut anmf, h - 1);
        u24(&mut anmf, doc.frames[i].delay_ms.min(0xFF_FFFF));
        anmf.push(0b10); // don't blend onto the previous frame: replace it
        anmf.extend(data?);
        riff_chunk(&mut body, b"ANMF", &anmf);
        Ok(())
    })?;
    let mut out = Vec::with_capacity(body.len() + 8);
    riff_chunk(&mut out, b"RIFF", &body);
    Ok(out)
}

pub fn export_gif(doc: &Document, frames: &[usize], scale: u32, path: &Path) -> Result<(), String> {
    write_atomic(path, &to_gif(doc, frames, scale)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("pf-test-{}-{name}", std::process::id()))
    }

    fn sample() -> Document {
        let mut d = Document::new(3, 2);
        d.add_layer(1, "top");
        d.buffer_mut(0, 0)[0] = [255, 0, 0, 255];
        d.buffer_mut(0, 1)[5] = [1, 2, 3, 128];
        d.layers[1].opacity = 200;
        d.layers[1].visible = false;
        d.frames[0].delay_ms = 250;
        d
    }

    #[test]
    fn upscale_repeats_pixels() {
        let px = [[1, 0, 0, 255], [2, 0, 0, 255]];
        let out = upscale(&px, 2, 1, 2);
        assert_eq!(out.len(), 4 * 2 * 4);
        let reds: Vec<u8> = out.chunks(4).map(|c| c[0]).collect();
        assert_eq!(reds, vec![1, 1, 2, 2, 1, 1, 2, 2]);
    }

    #[test]
    fn png_export_writes_scaled_image() {
        let mut doc = Document::new(3, 2);
        doc.buffer_mut(0, 0)[0] = [255, 0, 0, 255];
        let path = temp("export.png");
        export_png(&doc, 0, 4, &path).unwrap();
        let img = image::open(&path).unwrap().to_rgba8();
        std::fs::remove_file(&path).ok();
        assert_eq!(img.dimensions(), (12, 8));
        assert_eq!(img.get_pixel(3, 3).0, [255, 0, 0, 255]);
        assert_eq!(img.get_pixel(4, 0).0[3], 0);
    }

    #[test]
    fn apng_has_every_frame_with_its_delay() {
        let mut d = Document::new(2, 1);
        d.buffer_mut(0, 0)[0] = [255, 0, 0, 128];
        d.add_frame(1);
        d.frames[1].delay_ms = 250;
        let bytes = to_apng(&d, &[0, 1, 0], 2).unwrap();
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .unwrap();
        let info = reader.info();
        assert_eq!((info.width, info.height), (4, 2));
        assert_eq!(info.animation_control.unwrap().num_frames, 3);
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut buf).unwrap();
        assert_eq!(&buf[..4], &[255, 0, 0, 128], "partial alpha survives");
        reader.next_frame(&mut buf).unwrap();
        let fc = reader.info().frame_control.unwrap();
        assert_eq!((fc.delay_num, fc.delay_den), (250, 1000));
    }

    #[test]
    fn webp_animation_decodes() {
        use image::AnimationDecoder;
        let mut d = Document::new(3, 2);
        d.buffer_mut(0, 0)[0] = [255, 0, 0, 128];
        d.add_frame(1);
        d.buffer_mut(1, 0)[5] = [0, 0, 255, 255];
        d.frames[1].delay_ms = 250;
        let bytes = to_webp(&d, &[0, 1], 1).unwrap();
        let dec = image::codecs::webp::WebPDecoder::new(std::io::Cursor::new(bytes)).unwrap();
        let frames: Vec<_> = dec.into_frames().collect_frames().unwrap();
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].buffer().get_pixel(0, 0).0, [255, 0, 0, 128]);
        assert_eq!(frames[1].buffer().get_pixel(2, 1).0, [0, 0, 255, 255]);
        assert_eq!(
            frames[1].buffer().get_pixel(0, 0).0[3],
            0,
            "frames replace, not pile up"
        );
        let (n, dn) = frames[1].delay().numer_denom_ms();
        assert_eq!(n / dn, 250);
    }

    #[test]
    fn pxf_round_trip_keeps_everything() {
        let mut doc = sample();
        doc.palette = vec![[0x12, 0x34, 0x56, 255], [255, 255, 255, 255]];
        doc.indexed = true;
        let mut slice = crate::slices::Slice::new(
            "button",
            crate::slices::Rect::new(-1, 0, 3, 2),
            [0, 0, 255, 255],
        );
        slice.centre = Some(crate::slices::Rect::new(1, 0, 1, 2));
        slice.pivot = Some(crate::slices::Point { x: 1, y: 1 });
        doc.slices.push(slice);
        doc.add_group(0, 0, "Group");
        doc.layers[1].depth = 1;
        doc.layers[1].blend = crate::blend::BlendMode::Overlay;
        doc.layers[0].collapsed = true;
        let bytes = to_pxf_as(&doc, PxfLayout::Packed).unwrap();
        assert_eq!(&bytes[..2], &[0x1f, 0x8b], "gzipped");
        let back = from_pxf(&bytes).unwrap();
        // the same, though images may be numbered in another order
        for f in 0..doc.frames.len() {
            for l in 0..doc.layers.len() {
                assert_eq!(back.buffer(f, l), doc.buffer(f, l));
            }
        }
        let renumbered = Document {
            frames: doc.frames.clone(),
            images: doc.images.clone(),
            ..back.clone()
        };
        assert_eq!(renumbered, doc);
    }

    #[test]
    fn text_layout_round_trips_and_diffs_by_row() {
        let mut doc = sample();
        doc.palette = vec![[0x12, 0x34, 0x56, 255], [255, 255, 255, 255]];
        // an off-palette colour, a see-through one, and clear with colour
        doc.buffer_mut(0, 0)[1] = [1, 2, 3, 128];
        doc.buffer_mut(0, 0)[2] = [9, 9, 9, 0];
        let text = to_pxf_as(&doc, PxfLayout::Text).unwrap();
        assert_eq!(from_pxf(&text).unwrap(), doc);
        let s = String::from_utf8(text.clone()).unwrap();
        assert!(s.contains("\"version\": 3") && s.contains("\"key\""), "{s}");

        // one changed pixel is one changed line
        let mut other = doc.clone();
        let w = other.width as usize;
        other.buffer_mut(0, 0)[w + 1] = [1, 2, 3, 128]; // a colour already in the key
        let t2 = String::from_utf8(to_pxf_as(&other, PxfLayout::Text).unwrap()).unwrap();
        let changed = s.lines().zip(t2.lines()).filter(|(a, b)| a != b).count();
        assert_eq!(changed, 1);
        assert_eq!(s.lines().count(), t2.lines().count());
    }

    #[test]
    fn text_codes_follow_the_palette_and_widen() {
        assert_eq!(code(0, 1), b"0");
        assert_eq!(code(90, 1), b"~");
        assert_eq!(code(91, 2), b"10");
        let mut doc = Document::new(20, 20);
        // 400 different colours need two-character codes
        for (i, px) in doc.buffer_mut(0, 0).iter_mut().enumerate() {
            *px = [i as u8, (i >> 8) as u8, 7, 255];
        }
        doc.palette = vec![[0, 0, 7, 255]];
        let text = to_pxf_as(&doc, PxfLayout::Text).unwrap();
        let s = String::from_utf8(text.clone()).unwrap();
        assert!(s.contains("\"00\": \"#000007ff\""), "palette colour first");
        assert_eq!(from_pxf(&text).unwrap(), doc);
    }

    #[test]
    fn text_layout_reports_bad_rows() {
        let json = r##"{"format":"pixel-forge","version":3,"width":2,"height":1,
            "layers":[{"name":"a","visible":true,"opacity":255,"locked":false}],
            "frames":[{"delay_ms":100,"cels":[{"image":0,"opacity":255}]}],
            "key":{"0":"#ff0000ff"},"images":[["0X"]]}"##;
        let err = from_pxf(json.as_bytes()).unwrap_err();
        assert!(err.contains("\"X\" isn't in the key"), "{err}");
        let ok = json.replace("0X", "0.");
        assert_eq!(
            from_pxf(ok.as_bytes()).unwrap().buffer(0, 0),
            &[[255, 0, 0, 255], [0; 4]]
        );
    }

    #[test]
    fn saving_keeps_the_layout() {
        let path = temp("layout.pxf");
        assert_eq!(layout_of(&path), None);
        save_pxf_as(&path, &sample(), PxfLayout::Text).unwrap();
        save_pxf(&path, &sample()).unwrap();
        assert_eq!(layout_of(&path), Some(PxfLayout::Text));
        save_pxf_as(&path, &sample(), PxfLayout::Packed).unwrap();
        save_pxf(&path, &sample()).unwrap();
        assert_eq!(layout_of(&path), Some(PxfLayout::Packed));
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn pxf_save_load_on_disk() {
        let path = temp("doc.pxf");
        save_pxf(&path, &sample()).unwrap();
        let back = load_pxf(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(back, sample());
        assert!(!path.with_extension("tmp").exists());
    }

    #[test]
    fn pxf_accepts_plain_json() {
        let px = b64().encode([9u8, 8, 7, 255]);
        let json = format!(
            r#"{{"format":"pixel-forge","version":1,"width":1,"height":1,
            "layers":[{{"name":"a","visible":true,"opacity":255,"locked":false}}],
            "frames":[{{"delay_ms":100,"layers":["{px}"]}}]}}"#
        );
        let doc = from_pxf(json.as_bytes()).unwrap();
        assert_eq!(doc.buffer(0, 0), &[[9, 8, 7, 255]]);
        assert_eq!(
            doc.palette,
            crate::palette::default_palette(),
            "no palette: the default"
        );
        assert!(!doc.indexed);
    }

    #[test]
    fn pxf_rejects_bad_files() {
        assert!(from_pxf(b"hello").is_err());
        let doc = sample();
        let mut bytes = to_pxf_as(&doc, PxfLayout::Packed).unwrap();
        bytes.truncate(bytes.len() / 2);
        assert!(from_pxf(&bytes).is_err(), "truncated");
        let wrong =
            r#"{"format":"other","version":1,"width":1,"height":1,"layers":[],"frames":[]}"#;
        assert_eq!(
            from_pxf(wrong.as_bytes()).unwrap_err(),
            "not a Pixel Forge file"
        );
        let newer =
            r#"{"format":"pixel-forge","version":99,"width":1,"height":1,"layers":[],"frames":[]}"#;
        assert!(from_pxf(newer.as_bytes()).unwrap_err().contains("newer"));
        let short = format!(
            r#"{{"format":"pixel-forge","version":1,"width":2,"height":1,
            "layers":[{{"name":"a","visible":true,"opacity":255,"locked":false}}],
            "frames":[{{"delay_ms":100,"layers":["{}"]}}]}}"#,
            b64().encode([0u8; 4])
        );
        assert!(from_pxf(short.as_bytes())
            .unwrap_err()
            .contains("wrong amount"));
    }

    fn animated() -> Document {
        let mut d = Document::new(2, 1);
        d.buffer_mut(0, 0)[0] = [255, 0, 0, 255];
        d.add_frame(1);
        d.buffer_mut(1, 0)[1] = [0, 0, 255, 255];
        d.add_frame(2);
        d.frames[1].delay_ms = 250;
        d
    }

    #[test]
    fn gif_has_every_frame_with_delays() {
        let d = animated();
        let bytes = to_gif(&d, &[0, 1, 2], 3).unwrap();
        assert_eq!(&bytes[..6], b"GIF89a");
        let mut opts = gif::DecodeOptions::new();
        opts.set_color_output(gif::ColorOutput::RGBA);
        let mut dec = opts.read_info(&bytes[..]).unwrap();
        assert_eq!((dec.width(), dec.height()), (6, 3));
        let mut delays = Vec::new();
        let mut first = None;
        while let Some(f) = dec.read_next_frame().unwrap() {
            delays.push(f.delay);
            first.get_or_insert_with(|| f.buffer.to_vec());
        }
        assert_eq!(delays, vec![10, 25, 10]);
        let first = first.unwrap();
        assert_eq!(&first[..4], &[255, 0, 0, 255], "top-left is red");
        assert_eq!(first[3 * 4 + 3], 0, "right half of frame 0 is transparent");
    }

    #[test]
    fn gif_plays_frames_in_the_given_order() {
        let d = animated();
        let bytes = to_gif(&d, &[0, 1, 2, 1], 1).unwrap();
        let mut dec = gif::DecodeOptions::new().read_info(&bytes[..]).unwrap();
        let mut n = 0;
        while dec.read_next_frame().unwrap().is_some() {
            n += 1;
        }
        assert_eq!(n, 4, "ping-pong repeats the middle frame");
    }

    #[test]
    fn pxf_keeps_links_tags_and_cel_opacity() {
        use crate::document::{Direction, Tag};
        let mut d = animated();
        d.duplicate_frame_linked(0);
        d.frames[1].cels[0].opacity = 90;
        d.tags.push(Tag {
            repeat: 0,
            name: "run".into(),
            from: 0,
            to: 2,
            direction: Direction::Reverse,
            colour: [1, 2, 3, 255],
        });
        let back = from_pxf(&to_pxf_as(&d, PxfLayout::Packed).unwrap()).unwrap();
        assert_eq!(back, d);
        assert!(back.linked_to_previous(1, 0));
    }

    #[test]
    fn pxf_rejects_cels_pointing_nowhere() {
        let bad = format!(
            r#"{{"format":"pixel-forge","version":2,"width":1,"height":1,
            "layers":[{{"name":"a","visible":true,"opacity":255,"locked":false}}],
            "frames":[{{"delay_ms":100,"cels":[{{"image":3,"opacity":255}}]}}],
            "images":["{}"]}}"#,
            b64().encode([0u8; 4])
        );
        assert!(from_pxf(bad.as_bytes())
            .unwrap_err()
            .contains("missing image"));
    }

    #[test]
    fn png_import_round_trip() {
        let path = temp("sprite.png");
        let mut doc = Document::new(2, 2);
        doc.buffer_mut(0, 0)[3] = [10, 20, 30, 40];
        export_png(&doc, 0, 1, &path).unwrap();
        let back = import_png(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(back.buffer(0, 0), doc.buffer(0, 0));
        assert!(back.layers[0].name.ends_with("sprite"));
    }
}
