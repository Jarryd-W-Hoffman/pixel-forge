//! File input/output: the `.pxf` project format, PNG import and export.
//!
//! A `.pxf` file is gzip-compressed JSON. Pixel buffers are stored per
//! frame and layer as base64 of raw RGBA bytes, row by row:
//!
//! ```json
//! { "format": "pixel-forge", "version": 1, "width": 32, "height": 32,
//!   "layers": [{ "name": "Layer 1", "visible": true, "opacity": 255, "locked": false }],
//!   "frames": [{ "delay_ms": 100, "layers": ["AAAA…"] }],
//!   "palette": ["#000000", "#ffffff"] }
//! ```

use std::io::{Read, Write};
use std::path::Path;

use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::document::{Document, Frame, LayerInfo, Rgba};

/// Largest canvas side Pixel Forge creates, opens or imports.
pub const MAX_SIZE: u32 = 1024;
const FORMAT: &str = "pixel-forge";
const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct PxfFile {
    format: String,
    version: u32,
    width: u32,
    height: u32,
    layers: Vec<PxfLayer>,
    frames: Vec<PxfFrame>,
    #[serde(default)]
    palette: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct PxfLayer {
    name: String,
    visible: bool,
    opacity: u8,
    locked: bool,
}

#[derive(Serialize, Deserialize)]
struct PxfFrame {
    delay_ms: u32,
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
pub fn to_pxf(doc: &Document, palette: &[Rgba]) -> Result<Vec<u8>, String> {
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
            })
            .collect(),
        frames: doc
            .frames
            .iter()
            .map(|f| PxfFrame {
                delay_ms: f.delay_ms,
                layers: f
                    .layers
                    .iter()
                    .map(|buf| b64().encode(buf.as_flattened()))
                    .collect(),
            })
            .collect(),
        palette: palette.iter().copied().map(hex).collect(),
    };
    let json = serde_json::to_vec(&file).map_err(|e| e.to_string())?;
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(&json).map_err(|e| e.to_string())?;
    gz.finish().map_err(|e| e.to_string())
}

/// Parse `.pxf` bytes (gzipped, or plain JSON for hand-edited files).
pub fn from_pxf(bytes: &[u8]) -> Result<(Document, Vec<Rgba>), String> {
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
    let mut frames = Vec::with_capacity(file.frames.len());
    for (fi, f) in file.frames.into_iter().enumerate() {
        if f.layers.len() != file.layers.len() {
            return Err(format!("frame {} has the wrong number of layers", fi + 1));
        }
        let mut layers = Vec::with_capacity(f.layers.len());
        for (li, data) in f.layers.iter().enumerate() {
            let raw = b64()
                .decode(data)
                .map_err(|_| format!("frame {}, layer {}: bad pixel data", fi + 1, li + 1))?;
            if raw.len() != len * 4 {
                return Err(format!(
                    "frame {}, layer {}: wrong amount of pixel data",
                    fi + 1,
                    li + 1
                ));
            }
            layers.push(raw.as_chunks::<4>().0.to_vec());
        }
        frames.push(Frame {
            layers,
            delay_ms: f.delay_ms.max(10),
        });
    }
    let doc = Document {
        width: file.width,
        height: file.height,
        layers: file
            .layers
            .into_iter()
            .map(|l| LayerInfo {
                name: l.name,
                visible: l.visible,
                opacity: l.opacity,
                locked: l.locked,
            })
            .collect(),
        frames,
    };
    let palette = file
        .palette
        .iter()
        .filter_map(|s| parse_hex_colour(s))
        .collect();
    Ok((doc, palette))
}

/// Write bytes next to `path` and rename over it, so a crash mid-write
/// never leaves a half-written file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

pub fn save_pxf(path: &Path, doc: &Document, palette: &[Rgba]) -> Result<(), String> {
    write_atomic(path, &to_pxf(doc, palette)?)
}

pub fn load_pxf(path: &Path) -> Result<(Document, Vec<Rgba>), String> {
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
        let doc = sample();
        let palette = vec![[0x12, 0x34, 0x56, 255], [255, 255, 255, 255]];
        let bytes = to_pxf(&doc, &palette).unwrap();
        assert_eq!(&bytes[..2], &[0x1f, 0x8b], "gzipped");
        let (back, pal) = from_pxf(&bytes).unwrap();
        assert_eq!(back, doc);
        assert_eq!(pal, palette);
    }

    #[test]
    fn pxf_save_load_on_disk() {
        let path = temp("doc.pxf");
        save_pxf(&path, &sample(), &[]).unwrap();
        let (back, _) = load_pxf(&path).unwrap();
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
        let (doc, palette) = from_pxf(json.as_bytes()).unwrap();
        assert_eq!(doc.buffer(0, 0), &[[9, 8, 7, 255]]);
        assert!(palette.is_empty());
    }

    #[test]
    fn pxf_rejects_bad_files() {
        assert!(from_pxf(b"hello").is_err());
        let doc = sample();
        let mut bytes = to_pxf(&doc, &[]).unwrap();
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
