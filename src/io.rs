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
//! Version 1 files (no cels: each frame has `"layers": [base64…]`) still open.

use std::io::{Read, Write};
use std::path::Path;

use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::document::{Cel, Direction, Document, Frame, LayerInfo, Rgba, Tag};

/// Largest canvas side Pixel Forge creates, opens or imports.
pub const MAX_SIZE: u32 = 4096;
const FORMAT: &str = "pixel-forge";
const VERSION: u32 = 2;

#[derive(Serialize, Deserialize)]
struct PxfFile {
    format: String,
    version: u32,
    width: u32,
    height: u32,
    layers: Vec<PxfLayer>,
    frames: Vec<PxfFrame>,
    #[serde(default)]
    images: Vec<String>,
    #[serde(default)]
    tags: Vec<PxfTag>,
    #[serde(default)]
    palette: Vec<String>,
    #[serde(default)]
    indexed: bool,
}

#[derive(Serialize, Deserialize)]
struct PxfCel {
    image: usize,
    opacity: u8,
}

#[derive(Serialize, Deserialize)]
struct PxfTag {
    name: String,
    from: usize,
    to: usize,
    direction: String,
    colour: String,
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
}

#[derive(Serialize, Deserialize)]
struct PxfTileset {
    tile_w: u32,
    tile_h: u32,
    /// Tiles 1, 2, 3 …, each base64 RGBA (tile 0, the empty tile, is implied).
    tiles: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct PxfFrame {
    delay_ms: u32,
    /// Version 2: one cel per layer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    cels: Vec<PxfCel>,
    /// Version 1: one base64 image per layer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    layers: Vec<String>,
}

fn b64() -> base64::engine::GeneralPurpose {
    base64::engine::general_purpose::STANDARD
}

fn hex(c: Rgba) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn parse_hex_colour(s: &str) -> Option<Rgba> {
    let v = u32::from_str_radix(s.trim_start_matches('#'), 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8, 255])
}

/// Serialise a project to `.pxf` bytes.
pub fn to_pxf(doc: &Document) -> Result<Vec<u8>, String> {
    let file = PxfFile {
        format: FORMAT.into(),
        version: VERSION,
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
                    tiles: t
                        .tiles
                        .iter()
                        .skip(1)
                        .map(|p| b64().encode(p.as_flattened()))
                        .collect(),
                }),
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
                    })
                    .collect(),
                layers: Vec::new(),
            })
            .collect(),
        images: doc
            .images
            .iter()
            .map(|buf| b64().encode(buf.as_flattened()))
            .collect(),
        tags: doc
            .tags
            .iter()
            .map(|t| PxfTag {
                name: t.name.clone(),
                from: t.from,
                to: t.to,
                direction: t.direction.key().into(),
                colour: hex(t.colour),
            })
            .collect(),
        palette: doc.palette.iter().copied().map(hex).collect(),
        indexed: doc.indexed,
    };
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
    let len = (file.width * file.height) as usize;
    let decode = |data: &str, what: &str| -> Result<Vec<Rgba>, String> {
        let raw = b64()
            .decode(data)
            .map_err(|_| format!("{what}: bad pixel data"))?;
        if raw.len() != len * 4 {
            return Err(format!("{what}: wrong amount of pixel data"));
        }
        Ok(raw.as_chunks::<4>().0.to_vec())
    };
    let mut images = Vec::new();
    for (i, data) in file.images.iter().enumerate() {
        images.push(decode(data, &format!("image {}", i + 1))?);
    }
    let mut frames = Vec::with_capacity(file.frames.len());
    for (fi, f) in file.frames.into_iter().enumerate() {
        let cels = if file.version < 2 {
            if f.layers.len() != file.layers.len() {
                return Err(format!("frame {} has the wrong number of layers", fi + 1));
            }
            let mut cels = Vec::new();
            for (li, data) in f.layers.iter().enumerate() {
                images.push(decode(
                    data,
                    &format!("frame {}, layer {}", fi + 1, li + 1),
                )?);
                cels.push(Cel {
                    image: images.len() - 1,
                    opacity: 255,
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
                cels.push(Cel {
                    image: c.image,
                    opacity: c.opacity,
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
                let n = (t.tile_w * t.tile_h * 4) as usize;
                for (k, data) in t.tiles.iter().enumerate() {
                    let raw = b64()
                        .decode(data)
                        .ok()
                        .filter(|r| r.len() == n)
                        .ok_or_else(|| {
                            format!("layer {}, tile {}: bad pixel data", li + 1, k + 1)
                        })?;
                    set.tiles.push(raw.as_chunks::<4>().0.to_vec());
                }
                Some(set)
            }
        };
        layers.push(LayerInfo {
            name: l.name,
            visible: l.visible,
            opacity: l.opacity,
            locked: l.locked,
            tileset,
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
    };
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

pub fn save_pxf(path: &Path, doc: &Document) -> Result<(), String> {
    write_atomic(path, &to_pxf(doc)?)
}

pub fn load_pxf(path: &Path) -> Result<Document, String> {
    from_pxf(&std::fs::read(path).map_err(|e| e.to_string())?)
}

/// Open a PNG (or any image the `image` crate reads) as a new document.
pub fn import_png(path: &Path) -> Result<Document, String> {
    let img = image::open(path).map_err(|e| e.to_string())?.to_rgba8();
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

/// Columns and rows for `n` frames laid out with up to `columns` per row
/// (0 = all in one row).
pub fn sheet_layout(n: usize, columns: usize) -> (usize, usize) {
    let cols = if columns == 0 { n } else { columns.min(n) }.max(1);
    (cols, n.div_ceil(cols))
}

/// The given frames side by side (left to right, then top to bottom),
/// scaled. Returns (width, height, RGBA bytes).
pub fn render_sheet(
    doc: &Document,
    frames: &[usize],
    scale: u32,
    columns: usize,
) -> (u32, u32, Vec<u8>) {
    let s = scale.max(1);
    let (fw, fh) = (doc.width * s, doc.height * s);
    let (cols, rows) = sheet_layout(frames.len(), columns);
    let (w, h) = (fw * cols as u32, fh * rows as u32);
    let mut out = vec![0u8; (w * h * 4) as usize];
    for (i, &f) in frames.iter().enumerate() {
        let frame = upscale(&doc.composite(f), doc.width, doc.height, s);
        let (ox, oy) = ((i % cols) as u32 * fw, (i / cols) as u32 * fh);
        for y in 0..fh {
            let src = (y * fw * 4) as usize;
            let dst = (((oy + y) * w + ox) * 4) as usize;
            out[dst..dst + (fw * 4) as usize].copy_from_slice(&frame[src..src + (fw * 4) as usize]);
        }
    }
    (w, h, out)
}

fn hex_rgba(c: Rgba) -> String {
    format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3])
}

/// Sprite-sheet data in Aseprite's JSON format ("array" layout), which
/// Godot, Unity, Phaser and others already import. `frames` must be a
/// run of consecutive frames; tags are renumbered to match the sheet.
pub fn sheet_json(
    doc: &Document,
    frames: &[usize],
    scale: u32,
    columns: usize,
    name: &str,
    image: &str,
) -> serde_json::Value {
    use serde_json::json;
    let s = scale.max(1);
    let (fw, fh) = (doc.width * s, doc.height * s);
    let (cols, rows) = sheet_layout(frames.len(), columns);
    let first = frames.first().copied().unwrap_or(0);
    let last = frames.last().copied().unwrap_or(0);
    let entries: Vec<_> = frames
        .iter()
        .enumerate()
        .map(|(i, &f)| {
            json!({
                "filename": format!("{name} {i}.pxf"),
                "frame": { "x": (i % cols) as u32 * fw, "y": (i / cols) as u32 * fh, "w": fw, "h": fh },
                "rotated": false,
                "trimmed": false,
                "spriteSourceSize": { "x": 0, "y": 0, "w": fw, "h": fh },
                "sourceSize": { "w": fw, "h": fh },
                "duration": doc.frames[f].delay_ms,
            })
        })
        .collect();
    let tags: Vec<_> = doc
        .tags
        .iter()
        .filter(|t| t.to >= first && t.from <= last)
        .map(|t| {
            json!({
                "name": t.name,
                "from": t.from.max(first) - first,
                "to": t.to.min(last) - first,
                "direction": t.direction.key(),
                "color": hex_rgba(t.colour),
            })
        })
        .collect();
    let layers: Vec<_> = doc
        .layers
        .iter()
        .map(|l| json!({ "name": l.name, "opacity": l.opacity, "blendMode": "normal" }))
        .collect();
    json!({
        "frames": entries,
        "meta": {
            "app": "https://github.com/Jarryd-W-Hoffman/pixel-forge",
            "version": env!("CARGO_PKG_VERSION"),
            "image": image,
            "format": "RGBA8888",
            "size": { "w": fw * cols as u32, "h": fh * rows as u32 },
            "scale": s.to_string(),
            "frameTags": tags,
            "layers": layers,
            "slices": [],
        }
    })
}

/// Write the sheet PNG, and with `json` its data file alongside
/// (`sheet.png` → `sheet.json`).
pub fn export_sheet(
    doc: &Document,
    frames: &[usize],
    scale: u32,
    columns: usize,
    json: bool,
    path: &Path,
) -> Result<(), String> {
    let (w, h, bytes) = render_sheet(doc, frames, scale, columns);
    image::save_buffer(path, &bytes, w, h, image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    if json {
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let image = path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let data = sheet_json(doc, frames, scale, columns, &name, &image);
        let text = serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?;
        write_atomic(&path.with_extension("json"), &text)?;
    }
    Ok(())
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
        for &i in frames {
            let mut rgba = upscale(&doc.composite(i), doc.width, doc.height, s);
            for px in rgba.as_chunks_mut::<4>().0 {
                px[3] = if px[3] >= 128 { 255 } else { 0 };
            }
            let mut frame = gif::Frame::from_rgba_speed(w16, h16, &mut rgba, 10);
            // GIF delays are in hundredths of a second
            frame.delay = (doc.frames[i].delay_ms / 10).clamp(1, u16::MAX as u32) as u16;
            frame.dispose = gif::DisposalMethod::Background;
            enc.write_frame(&frame).map_err(|e| e.to_string())?;
        }
    }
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
    fn pxf_round_trip_keeps_everything() {
        let mut doc = sample();
        doc.palette = vec![[0x12, 0x34, 0x56, 255], [255, 255, 255, 255]];
        doc.indexed = true;
        let bytes = to_pxf(&doc).unwrap();
        assert_eq!(&bytes[..2], &[0x1f, 0x8b], "gzipped");
        let back = from_pxf(&bytes).unwrap();
        assert_eq!(back, doc);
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
        let mut bytes = to_pxf(&doc).unwrap();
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
    fn sheet_layouts() {
        assert_eq!(sheet_layout(5, 0), (5, 1));
        assert_eq!(sheet_layout(5, 2), (2, 3));
        assert_eq!(sheet_layout(3, 8), (3, 1));
        assert_eq!(sheet_layout(1, 0), (1, 1));
    }

    #[test]
    fn sheet_places_frames_in_grid() {
        let d = animated();
        let (w, h, px) = render_sheet(&d, &[0, 1, 2], 2, 2); // 2 columns, 2 rows of 4x2
        assert_eq!((w, h), (8, 4));
        let at = |x: u32, y: u32| &px[((y * w + x) * 4) as usize..][..4];
        assert_eq!(at(0, 0), &[255, 0, 0, 255]); // frame 0, left pixel
        assert_eq!(at(6, 1), &[0, 0, 255, 255]); // frame 1, right pixel
        assert_eq!(at(0, 2)[3], 0); // frame 2 is empty
        assert_eq!(at(4, 3)[3], 0); // unused fourth cell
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
    fn sheet_json_matches_aseprite_format() {
        use crate::document::{Direction, Tag};
        let mut d = animated();
        d.add_frame(3);
        d.tags.push(Tag {
            name: "walk".into(),
            from: 1,
            to: 3,
            direction: Direction::PingPong,
            colour: [255, 0, 0, 255],
        });
        // export frames 1–3 only, two to a row, at 2×
        let j = sheet_json(&d, &[1, 2, 3], 2, 2, "hero", "hero.png");
        let frames = j["frames"].as_array().unwrap();
        assert_eq!(frames.len(), 3);
        assert_eq!(
            frames[2]["frame"],
            serde_json::json!({"x": 0, "y": 2, "w": 4, "h": 2})
        );
        assert_eq!(frames[0]["duration"], 250);
        assert_eq!(j["meta"]["size"], serde_json::json!({"w": 8, "h": 4}));
        assert_eq!(j["meta"]["image"], "hero.png");
        let tag = &j["meta"]["frameTags"][0];
        assert_eq!(
            (tag["from"].as_u64(), tag["to"].as_u64()),
            (Some(0), Some(2))
        );
        assert_eq!(tag["direction"], "pingpong");
        assert_eq!(tag["color"], "#ff0000ff");
    }

    #[test]
    fn sheet_export_writes_png_and_json() {
        let d = animated();
        let path = temp("sheet.png");
        export_sheet(&d, &[0, 1, 2], 1, 0, true, &path).unwrap();
        let img = image::open(&path).unwrap();
        assert_eq!((img.width(), img.height()), (6, 1));
        let json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path.with_extension("json")).unwrap()).unwrap();
        assert_eq!(json["frames"].as_array().unwrap().len(), 3);
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(path.with_extension("json")).unwrap();
    }

    #[test]
    fn pxf_keeps_links_tags_and_cel_opacity() {
        use crate::document::{Direction, Tag};
        let mut d = animated();
        d.duplicate_frame_linked(0);
        d.frames[1].cels[0].opacity = 90;
        d.tags.push(Tag {
            name: "run".into(),
            from: 0,
            to: 2,
            direction: Direction::Reverse,
            colour: [1, 2, 3, 255],
        });
        let back = from_pxf(&to_pxf(&d).unwrap()).unwrap();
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
