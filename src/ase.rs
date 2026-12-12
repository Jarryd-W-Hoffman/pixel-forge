//! Reading Aseprite files (`.aseprite` / `.ase`), following the published
//! file format spec: <https://github.com/aseprite/aseprite/blob/main/docs/ase-file-specs.md>
//!
//! What comes across: canvas size, layers (name, visibility, opacity,
//! lock, blend mode) and layer groups, every cel with its opacity and
//! position, linked cels (still linked), frame durations, tags (range,
//! direction, colour), slices (with 9-slice centres and pivots) and the
//! palette. RGBA, grayscale and indexed files
//! all open as RGBA.
//!
//! Tilemap layers come across as Pixel Forge tilemap layers: their tiles
//! are drawn into the layer's pixels and the tileset goes with them.
//!
//! What Pixel Forge can't represent is reported as warnings rather than
//! refusing the file: a tileset kept in another file, a tilemap moved off
//! the tile grid, or a slice that changes between frames.

use std::io::Read;

use crate::document::{
    Cel, Direction, Document, Frame, LayerInfo, Rgba, Tag, TAG_COLOURS, TRANSPARENT,
};
use crate::io::MAX_SIZE;
use crate::slices::{Rect as SliceRect, Slice};

/// A file read from disk: the document, its palette, and anything that
/// didn't come across exactly.
pub struct AseFile {
    pub doc: Document,
    /// The file had a palette (now `doc.palette`).
    pub has_palette: bool,
    pub warnings: Vec<String>,
}

const HEADER_MAGIC: u16 = 0xA5E0;
const FRAME_MAGIC: u16 = 0xF1FA;

const CHUNK_OLD_PALETTE_256: u16 = 0x0004;
const CHUNK_OLD_PALETTE_64: u16 = 0x0011;
const CHUNK_LAYER: u16 = 0x2004;
const CHUNK_CEL: u16 = 0x2005;
const CHUNK_TAGS: u16 = 0x2018;
const CHUNK_PALETTE: u16 = 0x2019;
const CHUNK_USER_DATA: u16 = 0x2020;

/// The user-data text that marks a layer as a normal map.
pub const NORMAL_MARK: &str = "pixel-forge:normal";
const CHUNK_SLICE: u16 = 0x2022;
const CHUNK_TILESET: u16 = 0x2023;

/// A little-endian reader over a byte slice that fails instead of panicking.
struct Bytes<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Bytes<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.pos.checked_add(n).filter(|e| *e <= self.data.len());
        let end = end.ok_or("the file ends too soon")?;
        let out = &self.data[self.pos..end];
        self.pos = end;
        Ok(out)
    }

    fn skip(&mut self, n: usize) -> Result<(), String> {
        self.take(n).map(|_| ())
    }

    fn byte(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn word(&mut self) -> Result<u16, String> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn short(&mut self) -> Result<i16, String> {
        Ok(self.word()? as i16)
    }

    fn dword(&mut self) -> Result<u32, String> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn string(&mut self) -> Result<String, String> {
        let n = self.word()? as usize;
        Ok(String::from_utf8_lossy(self.take(n)?).into_owned())
    }

    fn rest(&mut self) -> &'a [u8] {
        let out = &self.data[self.pos..];
        self.pos = self.data.len();
        out
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Depth {
    Rgba,
    Grayscale,
    Indexed,
}

impl Depth {
    fn bytes(self) -> usize {
        match self {
            Depth::Rgba => 4,
            Depth::Grayscale => 2,
            Depth::Indexed => 1,
        }
    }
}

/// One layer chunk, as read.
struct AseLayer {
    info: LayerInfo,
    /// Normal image layer (not a group or tilemap).
    image: bool,
    group: bool,
    background: bool,
    /// A tilemap layer: the id of its tileset.
    tileset: Option<u32>,
}

/// A tileset chunk, as read: `count` tiles stacked in one column, in the
/// file's colour depth (`None` when they live in another file).
struct AseTileset {
    w: u32,
    h: u32,
    count: usize,
    raw: Option<Vec<u8>>,
}

/// Read an Aseprite file from bytes.
pub fn from_ase(bytes: &[u8]) -> Result<AseFile, String> {
    let mut r = Bytes::new(bytes);
    r.skip(4)?; // file size
    if r.word()? != HEADER_MAGIC {
        return Err("not an Aseprite file".into());
    }
    let frames = r.word()? as usize;
    let (width, height) = (r.word()? as u32, r.word()? as u32);
    let depth = match r.word()? {
        32 => Depth::Rgba,
        16 => Depth::Grayscale,
        8 => Depth::Indexed,
        d => return Err(format!("unknown colour depth {d}")),
    };
    let flags = r.dword()?;
    let opacity_valid = flags & 1 != 0;
    // Aseprite 1.3+: groups composite on their own, with their opacity and
    // blend mode. Before that a group just passed its layers through, which
    // is the same as a normal group at full opacity (for normal layers).
    let groups_composite = flags & 2 != 0;
    r.skip(2 + 4 + 4)?; // speed (deprecated), two reserved dwords
    let transparent_index = r.byte()?;
    r.skip(3 + 2)?; // reserved, number of colours
    let (pw, ph) = (r.byte()?, r.byte()?);
    let (gx, gy) = (r.short()? as i32, r.short()? as i32);
    let (gw, gh) = (r.word()? as u32, r.word()? as u32);
    r.skip(128 - r.pos)?;
    let aids = crate::aids::Aids {
        grid: if gw > 0 && gh > 0 {
            crate::aids::Grid {
                x: gx,
                y: gy,
                w: gw,
                h: gh,
            }
        } else {
            Default::default()
        },
        guides: Vec::new(),
        // 0 means square in older files
        pixel_ratio: if pw == 0 || ph == 0 { (1, 1) } else { (pw, ph) },
        iso: false,
    };

    if width == 0 || height == 0 || width > MAX_SIZE || height > MAX_SIZE {
        return Err(format!(
            "canvas size {width}×{height} is outside 1–{MAX_SIZE}"
        ));
    }
    if frames == 0 {
        return Err("the file has no frames".into());
    }

    let len = (width * height) as usize;
    let mut warnings: Vec<String> = Vec::new();
    let mut warn = |w: String| {
        if !warnings.contains(&w) {
            warnings.push(w);
        }
    };
    let mut layers: Vec<AseLayer> = Vec::new();
    let mut palette: Vec<Rgba> = Vec::new();
    let mut tags: Vec<Tag> = Vec::new();
    let mut slices: Vec<Slice> = Vec::new();
    let mut tilesets: std::collections::HashMap<u32, AseTileset> = Default::default();
    // cels by (frame, ase layer): image data or a link to an earlier frame
    let mut cels: Vec<Vec<Option<CelData>>> = Vec::new();
    let mut delays = Vec::with_capacity(frames);

    for f in 0..frames {
        let frame_start = r.pos;
        let frame_size = r.dword()? as usize;
        if r.word()? != FRAME_MAGIC {
            return Err(format!("frame {} is damaged", f + 1));
        }
        let old_chunks = r.word()? as u32;
        delays.push((r.word()? as u32).max(10));
        r.skip(2)?;
        let new_chunks = r.dword()?;
        let chunks = if new_chunks == 0 {
            old_chunks
        } else {
            new_chunks
        };
        cels.push(Vec::new());
        // user data chunks after a tags chunk belong to each tag in turn
        let mut tag_user_data: Option<usize> = None;
        let mut slice_user_data: Option<usize> = None;
        let mut layer_user_data: Option<usize> = None;

        for _ in 0..chunks {
            let start = r.pos;
            let size = r.dword()? as usize;
            if size < 6 {
                return Err(format!("frame {} has a damaged chunk", f + 1));
            }
            let kind = r.word()?;
            let mut c = Bytes::new(r.take(size - 6)?);
            match kind {
                CHUNK_LAYER => {
                    let lflags = c.word()?;
                    let ltype = c.word()?;
                    let child_level = c.word()?;
                    c.skip(4)?; // default size, ignored
                    let blend = c.word()?;
                    let opacity = c.byte()?;
                    c.skip(3)?;
                    let name = c.string()?;
                    let tileset = if ltype == 2 { Some(c.dword()?) } else { None };
                    let group_passes = ltype == 1 && !groups_composite;
                    let blend = if group_passes { 0 } else { blend };
                    let opacity = if group_passes { 255 } else { opacity };
                    let blend = crate::blend::BlendMode::from_ase(blend).unwrap_or_else(|| {
                        warn(format!(
                            "layer \"{name}\" uses blend mode {blend}, which Pixel Forge doesn't know; it draws as normal"
                        ));
                        Default::default()
                    });
                    layers.push(AseLayer {
                        info: LayerInfo {
                            visible: lflags & 1 != 0,
                            opacity: if opacity_valid { opacity } else { 255 },
                            locked: lflags & 2 == 0,
                            blend,
                            group: ltype == 1,
                            depth: child_level.min(u8::MAX as u16) as u8,
                            collapsed: lflags & 32 != 0,
                            reference: lflags & 64 != 0,
                            ..LayerInfo::new(name)
                        },
                        image: ltype == 0 || ltype == 2,
                        group: ltype == 1,
                        background: lflags & 8 != 0,
                        tileset,
                    });
                    layer_user_data = Some(layers.len() - 1);
                }
                CHUNK_CEL => {
                    let layer = c.word()? as usize;
                    let (x, y) = (c.short()? as i32, c.short()? as i32);
                    let opacity = c.byte()?;
                    let ctype = c.word()?;
                    c.skip(2 + 5)?; // z-index, reserved
                    let data = match ctype {
                        0 | 2 => {
                            let (w, h) = (c.word()? as usize, c.word()? as usize);
                            let raw = if ctype == 0 {
                                c.take(w * h * depth.bytes())?.to_vec()
                            } else {
                                let mut out = Vec::with_capacity(w * h * depth.bytes());
                                flate2::read::ZlibDecoder::new(c.rest())
                                    .read_to_end(&mut out)
                                    .map_err(|e| format!("frame {}: bad cel data ({e})", f + 1))?;
                                out
                            };
                            if raw.len() < w * h * depth.bytes() {
                                return Err(format!("frame {}: a cel is missing pixels", f + 1));
                            }
                            Some(CelData::Pixels {
                                x,
                                y,
                                w,
                                h,
                                raw,
                                opacity,
                            })
                        }
                        1 => Some(CelData::Link(c.word()? as usize, opacity)),
                        3 => {
                            let (cols, rows) = (c.word()? as usize, c.word()? as usize);
                            let bits = c.word()?;
                            if bits != 32 {
                                return Err(format!(
                                    "frame {}: tiles of {bits} bits aren't supported",
                                    f + 1
                                ));
                            }
                            let masks = [c.dword()?, c.dword()?, c.dword()?, c.dword()?];
                            c.skip(10)?;
                            let mut out = Vec::with_capacity(cols * rows * 4);
                            flate2::read::ZlibDecoder::new(c.rest())
                                .read_to_end(&mut out)
                                .map_err(|e| format!("frame {}: bad tile data ({e})", f + 1))?;
                            if out.len() < cols * rows * 4 {
                                return Err(format!("frame {}: a tilemap is missing tiles", f + 1));
                            }
                            let tiles = out
                                .as_chunks::<4>()
                                .0
                                .iter()
                                .take(cols * rows)
                                .map(|b| u32::from_le_bytes(*b))
                                .collect();
                            Some(CelData::Tiles {
                                x,
                                y,
                                cols,
                                tiles,
                                masks,
                                opacity,
                            })
                        }
                        t => return Err(format!("frame {}: unknown cel type {t}", f + 1)),
                    };
                    let row = cels.last_mut().expect("pushed above");
                    if row.len() <= layer {
                        row.resize_with(layer + 1, || None);
                    }
                    row[layer] = data;
                }
                CHUNK_TAGS => {
                    let n = c.word()?;
                    c.skip(8)?;
                    let first = tags.len();
                    for _ in 0..n {
                        let from = c.word()? as usize;
                        let to = c.word()? as usize;
                        let direction = match c.byte()? {
                            1 => Direction::Reverse,
                            2 | 3 => Direction::PingPong,
                            _ => Direction::Forward,
                        };
                        let repeat = c.word()? as u32;
                        c.skip(6)?; // reserved
                        let rgb = c.take(3)?;
                        c.skip(1)?;
                        let name = c.string()?;
                        tags.push(Tag {
                            repeat,
                            name,
                            from,
                            to,
                            direction,
                            colour: [rgb[0], rgb[1], rgb[2], 255],
                        });
                    }
                    tag_user_data = Some(first);
                }
                CHUNK_SLICE => {
                    let keys = c.dword()?;
                    let sflags = c.dword()?;
                    c.skip(4)?;
                    let name = c.string()?;
                    // keys change it from a frame on; we keep the first
                    let mut slice = None;
                    for _ in 0..keys {
                        let _frame = c.dword()?;
                        let (x, y) = (c.dword()? as i32, c.dword()? as i32);
                        let (w, h) = (c.dword()?, c.dword()?);
                        let centre = if sflags & 1 != 0 {
                            let (cx, cy) = (c.dword()? as i32, c.dword()? as i32);
                            Some(SliceRect::new(cx, cy, c.dword()?, c.dword()?))
                        } else {
                            None
                        };
                        let pivot = if sflags & 2 != 0 {
                            let (px, py) = (c.dword()? as i32, c.dword()? as i32);
                            Some(crate::slices::Point { x: px, y: py })
                        } else {
                            None
                        };
                        if slice.is_none() && w > 0 && h > 0 {
                            let mut s = Slice::new(
                                name.clone(),
                                SliceRect::new(x, y, w, h),
                                [0, 0, 255, 255],
                            );
                            s.centre = centre;
                            s.pivot = pivot;
                            s.clamp();
                            slice = Some(s);
                        }
                    }
                    if keys > 1 {
                        warn(format!(
                            "Slice \"{name}\" changes between frames; it keeps its first shape"
                        ));
                    }
                    slice_user_data = slice.as_ref().map(|_| slices.len());
                    slices.extend(slice);
                }
                CHUNK_USER_DATA if layer_user_data.is_some() => {
                    let i = layer_user_data.take().expect("checked");
                    if c.dword()? & 1 != 0 && c.string()? == NORMAL_MARK {
                        layers[i].info.normal = true;
                    }
                }
                CHUNK_USER_DATA if slice_user_data.is_some() => {
                    let i = slice_user_data.take().expect("checked");
                    let uflags = c.dword()?;
                    if uflags & 1 != 0 {
                        c.string()?;
                    }
                    if uflags & 2 != 0 {
                        let rgba = c.take(4)?;
                        slices[i].colour = [rgba[0], rgba[1], rgba[2], rgba[3]];
                    }
                }
                CHUNK_USER_DATA => {
                    if let Some(i) = tag_user_data.filter(|i| *i < tags.len()) {
                        let uflags = c.dword()?;
                        if uflags & 1 != 0 {
                            c.string()?;
                        }
                        if uflags & 2 != 0 {
                            let rgba = c.take(4)?;
                            tags[i].colour = [rgba[0], rgba[1], rgba[2], 255];
                        }
                        tag_user_data = Some(i + 1);
                    }
                }
                CHUNK_PALETTE => {
                    let size = c.dword()? as usize;
                    let first = c.dword()? as usize;
                    let last = c.dword()? as usize;
                    c.skip(8)?;
                    if palette.len() < size {
                        palette.resize(size.min(256), [0, 0, 0, 255]);
                    }
                    for i in first..=last {
                        let eflags = c.word()?;
                        let e = c.take(4)?;
                        if eflags & 1 != 0 {
                            c.string()?;
                        }
                        if i < palette.len() {
                            palette[i] = [e[0], e[1], e[2], e[3]];
                        }
                    }
                }
                CHUNK_OLD_PALETTE_256 | CHUNK_OLD_PALETTE_64 => {
                    // only used when there's no new palette chunk
                    let scale = |v: u8| {
                        if kind == CHUNK_OLD_PALETTE_64 {
                            ((v as u32 * 255) / 63) as u8
                        } else {
                            v
                        }
                    };
                    let mut old: Vec<Rgba> = Vec::new();
                    let mut index = 0usize;
                    for _ in 0..c.word()? {
                        index += c.byte()? as usize;
                        let n = match c.byte()? {
                            0 => 256,
                            n => n as usize,
                        };
                        for _ in 0..n {
                            let e = c.take(3)?;
                            if old.len() <= index {
                                old.resize(index + 1, [0, 0, 0, 255]);
                            }
                            old[index] = [scale(e[0]), scale(e[1]), scale(e[2]), 255];
                            index += 1;
                        }
                    }
                    if palette.is_empty() {
                        palette = old;
                    }
                }
                CHUNK_TILESET => {
                    let id = c.dword()?;
                    let tflags = c.dword()?;
                    let count = c.dword()? as usize;
                    let (w, h) = (c.word()? as u32, c.word()? as u32);
                    c.skip(2 + 14)?; // base index, reserved
                    let name = c.string()?;
                    if tflags & 1 != 0 {
                        c.skip(8)?; // external file and tileset ids
                    }
                    let raw = if tflags & 2 != 0 {
                        let _len = c.dword()?;
                        let mut out = Vec::new();
                        flate2::read::ZlibDecoder::new(c.rest())
                            .read_to_end(&mut out)
                            .map_err(|e| format!("tileset \"{name}\": bad data ({e})"))?;
                        if w == 0 || h == 0 || out.len() < (w * h) as usize * count * depth.bytes()
                        {
                            return Err(format!("tileset \"{name}\" is missing pixels"));
                        }
                        Some(out)
                    } else {
                        warn(format!(
                            "tileset \"{name}\" is kept in another file; its tiles are left clear"
                        ));
                        None
                    };
                    tilesets.insert(id, AseTileset { w, h, count, raw });
                }
                _ => {} // colour profile, external files…
            }
            if kind != CHUNK_TAGS && kind != CHUNK_USER_DATA {
                tag_user_data = None;
            }
            if kind != CHUNK_SLICE && kind != CHUNK_USER_DATA {
                slice_user_data = None;
            }
            if kind != CHUNK_LAYER {
                layer_user_data = None;
            }
            r.pos = start + size;
        }
        r.pos = frame_start + frame_size;
        if r.pos > bytes.len() {
            return Err(format!("frame {} is cut short", f + 1));
        }
    }

    // image and tilemap layers and groups, in the same order and nesting
    let mut doc_tilesets = Vec::new();
    let mut keep: Vec<Option<usize>> = Vec::new(); // ase layer -> our layer
    let mut infos: Vec<LayerInfo> = Vec::new();
    for l in &layers {
        if l.image || l.group {
            keep.push(Some(infos.len()));
            infos.push(l.info.clone());
        } else {
            keep.push(None);
        }
    }
    if !layers.iter().any(|l| l.image) {
        return Err("the file has no image layers".into());
    }

    let palette_colour = |i: u8, background: bool| -> Rgba {
        if i == transparent_index && !background {
            return TRANSPARENT;
        }
        palette.get(i as usize).copied().unwrap_or([0, 0, 0, 255])
    };
    let colour = |p: &[u8], background: bool| -> Rgba {
        match depth {
            Depth::Rgba => [p[0], p[1], p[2], p[3]],
            Depth::Grayscale => [p[0], p[0], p[0], p[1]],
            Depth::Indexed => palette_colour(p[0], background),
        }
    };

    // each tileset's tiles as RGBA (tile 0 clear when the file has none)
    let tile_images: std::collections::HashMap<u32, Vec<Vec<Rgba>>> = tilesets
        .iter()
        .map(|(&id, t)| {
            let n = (t.w * t.h) as usize;
            let tiles = (0..t.count)
                .map(|k| match &t.raw {
                    Some(raw) => raw[k * n * depth.bytes()..(k + 1) * n * depth.bytes()]
                        .chunks_exact(depth.bytes())
                        .map(|p| colour(p, false))
                        .collect(),
                    None => vec![TRANSPARENT; n],
                })
                .collect();
            (id, tiles)
        })
        .collect();
    for (ai, l) in layers.iter().enumerate() {
        let Some(id) = l.tileset else { continue };
        let Some(t) = tilesets.get(&id) else {
            return Err(format!(
                "tilemap layer \"{}\" uses a tileset the file doesn't have",
                l.info.name
            ));
        };
        let mut set = crate::tilemap::Tileset::new(t.w, t.h);
        for tile in &tile_images[&id] {
            if !set.tiles.contains(tile) {
                set.tiles.push(tile.clone());
            }
        }
        let offset = cels.iter().any(|row| {
            matches!(row.get(ai), Some(Some(CelData::Tiles { x, y, .. }))
                if x.rem_euclid(t.w as i32) != 0 || y.rem_euclid(t.h as i32) != 0)
        });
        if offset {
            warn(format!(
                "tilemap layer \"{}\" is moved off Pixel Forge's tile grid, which starts at the top left; its cells show as new tiles",
                l.info.name
            ));
        }
        set.flips = cels.iter().any(|row| {
            matches!(row.get(ai), Some(Some(CelData::Tiles { tiles, masks, .. }))
                if tiles.iter().any(|v| v & (masks[1] | masks[2] | masks[3]) != 0))
        });
        let ours = keep[ai].expect("tilemap layers are kept");
        doc_tilesets.push((ours, set));
    }

    let mut doc = Document {
        width,
        height,
        layers: infos,
        frames: Vec::with_capacity(frames),
        images: Vec::new(),
        tags: Vec::new(),
        palette: Vec::new(),
        indexed: false,
        exports: Default::default(),
        slices,
        aids,
        variants: Vec::new(),
    };
    for (f, row) in cels.iter().enumerate() {
        let mut frame_cels: Vec<Cel> = Vec::with_capacity(doc.layers.len());
        for (ai, l) in layers.iter().enumerate() {
            let Some(ours) = keep[ai] else { continue };
            debug_assert_eq!(ours, frame_cels.len());
            let cel = match row.get(ai).and_then(|c| c.as_ref()) {
                Some(CelData::Link(to, opacity)) if *to < f => {
                    let image = doc.frames[*to].cels[ours].image;
                    Cel {
                        image,
                        opacity: *opacity,
                        pose: None,
                    }
                }
                Some(CelData::Pixels {
                    x,
                    y,
                    w,
                    h,
                    raw,
                    opacity,
                }) => {
                    let mut img = vec![TRANSPARENT; len];
                    for cy in 0..*h {
                        let py = y + cy as i32;
                        if py < 0 || py >= height as i32 {
                            continue;
                        }
                        for cx in 0..*w {
                            let px = x + cx as i32;
                            if px < 0 || px >= width as i32 {
                                continue;
                            }
                            let i = (cy * w + cx) * depth.bytes();
                            img[(py as u32 * width + px as u32) as usize] =
                                colour(&raw[i..i + depth.bytes()], l.background);
                        }
                    }
                    doc.images.push(img.into());
                    Cel {
                        image: doc.images.len() - 1,
                        opacity: *opacity,
                        pose: None,
                    }
                }
                Some(CelData::Tiles {
                    x,
                    y,
                    cols,
                    tiles,
                    masks,
                    opacity,
                }) => {
                    let id = l.tileset.expect("tile cels are on tilemap layers");
                    let (tw, th) = (tilesets[&id].w, tilesets[&id].h);
                    let images = &tile_images[&id];
                    let mut img = vec![TRANSPARENT; len];
                    for (k, v) in tiles.iter().enumerate() {
                        let Some(tile) = images.get((v & masks[0]) as usize) else {
                            continue;
                        };
                        let mut o = 0;
                        for (mask, flag) in [
                            (masks[3], crate::tilemap::FLIP_D),
                            (masks[1], crate::tilemap::FLIP_H),
                            (masks[2], crate::tilemap::FLIP_V),
                        ] {
                            if v & mask != 0 {
                                o |= flag;
                            }
                        }
                        let tile = crate::tilemap::orient(tile, tw, th, o);
                        let (cx, cy) = ((k % cols) as i32, (k / cols) as i32);
                        for ty in 0..th as i32 {
                            let py = y + cy * th as i32 + ty;
                            if py < 0 || py >= height as i32 {
                                continue;
                            }
                            for tx in 0..tw as i32 {
                                let px = x + cx * tw as i32 + tx;
                                if px < 0 || px >= width as i32 {
                                    continue;
                                }
                                img[(py as u32 * width + px as u32) as usize] =
                                    tile[(ty * tw as i32 + tx) as usize];
                            }
                        }
                    }
                    doc.images.push(img.into());
                    Cel {
                        image: doc.images.len() - 1,
                        opacity: *opacity,
                        pose: None,
                    }
                }
                _ => {
                    doc.images.push(vec![TRANSPARENT; len].into());
                    Cel {
                        image: doc.images.len() - 1,
                        opacity: 255,
                        pose: None,
                    }
                }
            };
            frame_cels.push(cel);
        }
        doc.frames.push(Frame {
            cels: frame_cels,
            delay_ms: delays[f],
        });
    }
    let n = doc.frames.len();
    doc.tags = tags
        .into_iter()
        .enumerate()
        .filter(|(_, t)| t.from <= t.to && t.to < n)
        .map(|(i, mut t)| {
            if t.colour == [0, 0, 0, 255] {
                t.colour = TAG_COLOURS[i % TAG_COLOURS.len()];
            }
            t
        })
        .collect();
    for (layer, set) in doc_tilesets {
        doc.layers[layer].tileset = Some(set);
        // cells off the tile grid become tiles of their own
        doc.absorb_tiles(layer);
    }
    doc.compact();
    // indexed files carry their palette; RGBA files may too
    let palette: Vec<Rgba> = palette.into_iter().filter(|c| c[3] > 0).take(256).collect();
    let has_palette = !palette.is_empty();
    doc.palette = if has_palette {
        palette
    } else {
        crate::palette::default_palette()
    };
    Ok(AseFile {
        doc,
        has_palette,
        warnings,
    })
}

enum CelData {
    Pixels {
        x: i32,
        y: i32,
        w: usize,
        h: usize,
        raw: Vec<u8>,
        opacity: u8,
    },
    /// Linked to the same layer's cel in an earlier frame.
    Link(usize, u8),
    /// A tilemap cel: tile references (id and flip bits, picked out by
    /// `masks`: id, x flip, y flip, diagonal flip), `cols` across.
    Tiles {
        x: i32,
        y: i32,
        cols: usize,
        tiles: Vec<u32>,
        masks: [u32; 4],
        opacity: u8,
    },
}

#[cfg(test)]
pub fn load_ase(path: &std::path::Path) -> Result<AseFile, String> {
    from_ase(&std::fs::read(path).map_err(|e| e.to_string())?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/aseprite")
            .join(name)
    }

    fn load(name: &str) -> AseFile {
        load_ase(&fixture(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
    }

    /// The PNG Aseprite (via asefile's tests) rendered for this frame.
    fn expected(name: &str) -> Vec<Rgba> {
        let img = image::open(fixture(name)).unwrap().to_rgba8();
        img.pixels().map(|p| p.0).collect()
    }

    /// Compare ignoring the colour of fully transparent pixels, and allow
    /// ±1 per channel for rounding in blending.
    fn assert_same(got: &[Rgba], want: &[Rgba], what: &str) {
        assert_eq!(got.len(), want.len(), "{what}: size");
        for (i, (g, w)) in got.iter().zip(want).enumerate() {
            if g[3] == 0 && w[3] == 0 {
                continue;
            }
            let close = g.iter().zip(w).all(|(a, b)| a.abs_diff(*b) <= 1);
            assert!(close, "{what}: pixel {i} is {g:?}, expected {w:?}");
        }
    }

    #[test]
    fn basic_file_matches_aseprites_render() {
        let f = load("basic-16x16.aseprite");
        assert_eq!((f.doc.width, f.doc.height), (16, 16));
        assert_same(&f.doc.composite(0), &expected("basic-16x16.png"), "basic");
    }

    #[test]
    fn layers_and_tags_come_across() {
        let f = load("layers_and_tags.aseprite");
        let d = &f.doc;
        assert_eq!(d.frames.len(), 4);
        assert!(d.layers.len() >= 2, "layers: {:?}", d.layers);
        assert!(!d.tags.is_empty());
        for t in &d.tags {
            assert!(t.from <= t.to && t.to < d.frames.len());
        }
        for i in 0..4 {
            let want = expected(&format!("layers_and_tags_{:02}.png", i + 1));
            assert_same(&d.composite(i), &want, &format!("frame {}", i + 1));
        }
    }

    #[test]
    fn linked_cels_stay_linked() {
        let f = load("linked_cels.aseprite");
        let d = &f.doc;
        let linked = (1..d.frames.len()).any(|fr| {
            (0..d.layers.len()).any(|l| d.linked_to_previous(fr, l) || d.link_count(fr, l) > 1)
        });
        assert!(linked, "some cel should be linked");
        for i in 0..d.frames.len() {
            let want = expected(&format!("linked_cels_{:02}.png", i + 1));
            assert_same(&d.composite(i), &want, &format!("frame {}", i + 1));
        }
    }

    #[test]
    fn indexed_and_grayscale_open_as_rgba() {
        let f = load("indexed.aseprite");
        assert!(f.has_palette && !f.doc.palette.is_empty());
        assert_same(&f.doc.composite(0), &expected("indexed_01.png"), "indexed");
        let g = load("grayscale.aseprite");
        assert_same(&g.doc.composite(0), &expected("grayscale.png"), "grayscale");
    }

    #[test]
    fn slices_come_across() {
        let mut slice = Vec::new();
        slice.extend(2u32.to_le_bytes()); // keys
        slice.extend(3u32.to_le_bytes()); // 9-slice and pivot
        slice.extend(0u32.to_le_bytes());
        string(&mut slice, "panel");
        for (frame, x) in [(0u32, 1i32), (1, 2)] {
            slice.extend(frame.to_le_bytes());
            slice.extend(x.to_le_bytes());
            slice.extend(0i32.to_le_bytes());
            slice.extend(3u32.to_le_bytes());
            slice.extend(2u32.to_le_bytes());
            for v in [1i32, 0] {
                slice.extend(v.to_le_bytes()); // centre x, y
            }
            for v in [1u32, 2] {
                slice.extend(v.to_le_bytes()); // centre w, h
            }
            for v in [1i32, 1] {
                slice.extend(v.to_le_bytes()); // pivot
            }
        }
        let mut colour = Vec::new();
        colour.extend(2u32.to_le_bytes());
        colour.extend([10, 20, 30, 255]);
        let b = Builder {
            frames: vec![vec![
                layer(1, 0, 0, 255, "Paint"),
                (CHUNK_SLICE, slice),
                (CHUNK_USER_DATA, colour),
            ]],
        };
        let f = from_ase(&b.build(4, 2)).unwrap();
        let s = &f.doc.slices[0];
        assert_eq!(s.name, "panel");
        assert_eq!(s.bounds, SliceRect::new(1, 0, 3, 2), "the first key");
        assert_eq!(s.centre, Some(SliceRect::new(1, 0, 1, 2)));
        assert_eq!(s.pivot, Some(crate::slices::Point { x: 1, y: 1 }));
        assert_eq!(s.colour, [10, 20, 30, 255]);
        assert!(
            f.warnings.iter().any(|w| w.contains("panel")),
            "{:?}",
            f.warnings
        );
    }

    #[test]
    fn other_real_files_open() {
        for (name, png) in [
            ("background.aseprite", Some("background.png")),
            (
                "256_color_old_palette_chunk.aseprite",
                Some("256_color_old_palette_chunk.png"),
            ),
            ("big.aseprite", Some("big.png")),
            ("cel_overflow.aseprite", None),
            ("rawcel.aseprite", None),
        ] {
            let f = load(name);
            if let Some(png) = png {
                assert_same(&f.doc.composite(0), &expected(png), name);
            }
        }
    }

    /// Every real file in the fixtures (from asefile, aseprite-loader,
    /// godot-aseprite-wizard and peachy) opens, and lists what didn't
    /// come across.
    #[test]
    fn every_real_file_opens() {
        let root = fixture("");
        let mut files = Vec::new();
        let mut dirs = vec![root.clone()];
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    if path.file_name().is_some_and(|n| n != "blend") {
                        dirs.push(path);
                    }
                } else if path.extension().is_some_and(|e| e == "aseprite") {
                    files.push(path);
                }
            }
        }
        files.sort();
        assert!(files.len() >= 39, "only {} files", files.len());
        let mut failures = Vec::new();
        for path in &files {
            let name = path.strip_prefix(&root).unwrap().display().to_string();
            match load_ase(path) {
                Ok(f) => {
                    for w in &f.warnings {
                        eprintln!("{name}: {w}");
                    }
                }
                Err(e) => failures.push(format!("{name}: {e}")),
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }

    #[test]
    fn tilemaps_match_aseprites_render() {
        for name in [
            "tilemap",
            "tilemap_indexed",
            "tilemap_grayscale",
            "tilemap_multi",
        ] {
            let f = load(&format!("{name}.aseprite"));
            assert!(f.warnings.is_empty(), "{name}: {:?}", f.warnings);
            assert_same(&f.doc.composite(0), &expected(&format!("{name}.png")), name);
            // the layers are tilemaps, and every cell is one of their tiles
            assert!(f.doc.layers.iter().any(|l| l.tileset.is_some()), "{name}");
            for (l, info) in f.doc.layers.iter().enumerate() {
                let Some(set) = &info.tileset else { continue };
                let img = &f.doc.images[f.doc.frames[0].cels[l].image];
                let cells = set.map(img, f.doc.width, f.doc.height);
                assert!(cells.iter().all(Option::is_some), "{name}: {}", info.name);
            }
        }
        // one tilemap layer on its own
        let f = load("tilemap_multi.aseprite");
        for (layer, png) in [
            ("Tilemap 1", "tilemap_multi_map1.png"),
            ("Tilemap 2", "tilemap_multi_map2.png"),
        ] {
            let l = f.doc.layers.iter().position(|i| i.name == layer).unwrap();
            let img = &f.doc.images[f.doc.frames[0].cels[l].image];
            assert_same(img, &expected(png), layer);
        }
    }

    #[test]
    fn tilesets_keep_aseprites_tiles_in_order() {
        let f = load("tileset.aseprite");
        let set = f.doc.layers[0].tileset.as_ref().unwrap();
        let want = expected("tileset_1.png");
        assert_eq!(set.tiles[1], want, "tile 1");
        let f = load("tilemap_empty_edges.aseprite");
        let set = f.doc.layers[0].tileset.as_ref().unwrap();
        let img = &f.doc.images[f.doc.frames[0].cels[0].image];
        let (w, h) = (f.doc.width, f.doc.height);
        assert_eq!(
            set.read_cell(img, w, h, (0, 0)),
            expected("tilemap_empty_edges_0_0.png")
        );
        assert_eq!(
            set.read_cell(img, w, h, (0, 1)),
            expected("tilemap_empty_edges_0_1.png")
        );
    }

    #[test]
    fn transparency_matches_aseprites_render() {
        let f = load("transparency.aseprite");
        assert_same(&f.doc.composite(0), &expected("transparency_01.png"), "1");
        assert_same(&f.doc.composite(1), &expected("transparency_02.png"), "2");
    }

    /// Builds small Aseprite files for cases the fixtures don't cover.
    struct Builder {
        frames: Vec<Vec<(u16, Vec<u8>)>>,
    }

    fn string(out: &mut Vec<u8>, s: &str) {
        out.extend((s.len() as u16).to_le_bytes());
        out.extend(s.as_bytes());
    }

    fn layer(flags: u16, kind: u16, level: u16, opacity: u8, name: &str) -> (u16, Vec<u8>) {
        let mut d = Vec::new();
        for w in [flags, kind, level, 0, 0, 0] {
            d.extend(w.to_le_bytes());
        }
        d.extend([opacity, 0, 0, 0]);
        string(&mut d, name);
        (CHUNK_LAYER, d)
    }

    fn raw_cel(
        layer: u16,
        x: i16,
        y: i16,
        opacity: u8,
        w: u16,
        h: u16,
        px: &[[u8; 4]],
    ) -> (u16, Vec<u8>) {
        let mut d = Vec::new();
        d.extend(layer.to_le_bytes());
        d.extend(x.to_le_bytes());
        d.extend(y.to_le_bytes());
        d.push(opacity);
        d.extend(0u16.to_le_bytes()); // raw
        d.extend([0; 7]);
        d.extend(w.to_le_bytes());
        d.extend(h.to_le_bytes());
        d.extend(px.iter().flatten());
        (CHUNK_CEL, d)
    }

    fn link_cel(layer: u16, to: u16) -> (u16, Vec<u8>) {
        let mut d = Vec::new();
        d.extend(layer.to_le_bytes());
        d.extend([0; 4]);
        d.push(200);
        d.extend(1u16.to_le_bytes());
        d.extend([0; 7]);
        d.extend(to.to_le_bytes());
        (CHUNK_CEL, d)
    }

    impl Builder {
        fn build(&self, w: u16, h: u16) -> Vec<u8> {
            let mut out = vec![0u8; 128];
            out[4..6].copy_from_slice(&HEADER_MAGIC.to_le_bytes());
            out[6..8].copy_from_slice(&(self.frames.len() as u16).to_le_bytes());
            out[8..10].copy_from_slice(&w.to_le_bytes());
            out[10..12].copy_from_slice(&h.to_le_bytes());
            out[12..14].copy_from_slice(&32u16.to_le_bytes());
            out[14..18].copy_from_slice(&1u32.to_le_bytes()); // layer opacity valid
            for chunks in &self.frames {
                let mut body = Vec::new();
                for (kind, data) in chunks {
                    body.extend(((data.len() + 6) as u32).to_le_bytes());
                    body.extend(kind.to_le_bytes());
                    body.extend(data);
                }
                out.extend(((body.len() + 16) as u32).to_le_bytes());
                out.extend(FRAME_MAGIC.to_le_bytes());
                out.extend((chunks.len() as u16).to_le_bytes());
                out.extend(120u16.to_le_bytes());
                out.extend([0, 0]);
                out.extend((chunks.len() as u32).to_le_bytes());
                out.extend(body);
            }
            let size = out.len() as u32;
            out[0..4].copy_from_slice(&size.to_le_bytes());
            out
        }
    }

    #[test]
    fn groups_links_tags_and_clipping() {
        const RED: [u8; 4] = [255, 0, 0, 255];
        let mut tags = Vec::new();
        tags.extend(1u16.to_le_bytes());
        tags.extend([0; 8]);
        tags.extend(0u16.to_le_bytes()); // from
        tags.extend(1u16.to_le_bytes()); // to
        tags.push(3); // ping-pong reverse
        tags.extend([0; 8]);
        tags.extend([0, 0, 0, 0]); // deprecated colour
        string(&mut tags, "walk");
        let mut colour = Vec::new();
        colour.extend(2u32.to_le_bytes());
        colour.extend([10, 20, 30, 255]);
        let b = Builder {
            frames: vec![
                vec![
                    layer(1 | 2, 0, 0, 255, "Paint"),
                    layer(0, 1, 0, 255, "Hidden group"),
                    layer(1 | 2, 0, 1, 128, "Inside"),
                    layer(1, 0, 0, 255, "Locked"),
                    // a 2x2 cel hanging off the top-left corner
                    raw_cel(0, -1, -1, 255, 2, 2, &[RED; 4]),
                    raw_cel(2, 0, 0, 255, 1, 1, &[RED]),
                    (CHUNK_TAGS, tags),
                    (CHUNK_USER_DATA, colour),
                ],
                vec![link_cel(0, 0)],
            ],
        };
        let f = from_ase(&b.build(3, 2)).unwrap();
        let d = &f.doc;
        let names: Vec<_> = d.layers.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["Paint", "Hidden group", "Inside", "Locked"]);
        assert!(d.layers[1].group && !d.layers[1].visible);
        assert_eq!((d.layers[2].depth, d.parent(2)), (1, Some(1)));
        assert!(d.layers[2].visible && !d.shown(2), "hidden by its group");
        assert_eq!(d.layers[2].opacity, 128);
        assert!(d.layers[3].locked && !d.layers[0].locked);
        assert_eq!(d.buffer(0, 0)[0], RED, "the cel's visible corner");
        assert_eq!(d.buffer(0, 0)[1][3], 0);
        assert!(d.linked_to_previous(1, 0));
        assert_eq!(d.cel(1, 0).opacity, 200);
        assert_eq!(d.frames[0].delay_ms, 120);
        assert_eq!(d.tags[0].name, "walk");
        assert_eq!(d.tags[0].direction, Direction::PingPong);
        assert_eq!(d.tags[0].colour, [10, 20, 30, 255], "colour from user data");
        assert!(f.warnings.is_empty(), "{:?}", f.warnings);
    }

    #[test]
    fn damaged_files_are_refused() {
        assert!(from_ase(b"hello").is_err());
        let bytes = std::fs::read(fixture("basic-16x16.aseprite")).unwrap();
        assert!(from_ase(&bytes[..bytes.len() / 2]).is_err(), "truncated");
        let mut bad = bytes.clone();
        bad[4] = 0;
        assert_eq!(from_ase(&bad).err().unwrap(), "not an Aseprite file");
    }
}

#[cfg(test)]
mod blend_fixtures {
    use super::*;
    use crate::blend::BlendMode;

    /// Every blend mode against Aseprite's own render of the same file.
    /// Needs `./scripts/fetch-blend-fixtures.sh` first (CI runs both).
    #[test]
    #[ignore]
    fn blend_modes_match_aseprite() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/aseprite/blend");
        for m in BlendMode::ALL {
            let name = m.key().replace('-', "").replace("colour", "color");
            let bytes = std::fs::read(dir.join(format!("blend_{name}.aseprite")))
                .expect("run ./scripts/fetch-blend-fixtures.sh first");
            let doc = from_ase(&bytes).unwrap().doc;
            assert_eq!(doc.layers[1].blend, m);
            let want = image::open(dir.join(format!("blend_{name}.png")))
                .unwrap()
                .to_rgba8();
            let off = doc
                .composite(0)
                .iter()
                .zip(want.pixels())
                .filter(|(g, w)| !(g[3] == 0 && w.0[3] == 0) && **g != w.0)
                .count();
            // These renders come from an Aseprite whose saturation step
            // mis-sorted channels that tie; it's fixed in Aseprite now, and
            // here, so hue and saturation differ on those pixels only.
            let allowed = match m {
                BlendMode::Hue | BlendMode::Saturation => want.len() / 4 / 200,
                _ => 0,
            };
            assert!(off <= allowed, "{m:?}: {off} pixels differ from Aseprite");
        }
    }
}
