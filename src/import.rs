//! Bringing work in from elsewhere: Aseprite files, animated GIFs and
//! sprite sheets (cut by a grid, or by an Aseprite-format JSON file), plus
//! `open_any`, which picks the right reader for a path.

use std::path::{Path, PathBuf};

use image::{AnimationDecoder, RgbaImage};
use serde_json::Value;

use crate::document::{Direction, Document, Rgba, Tag, TAG_COLOURS};
use crate::io::{self, MAX_SIZE};

/// A file opened as a document.
pub struct Loaded {
    pub doc: Document,
    /// The file brought its own palette (otherwise keep the current one).
    pub own_palette: bool,
    /// Things that didn't come across exactly.
    pub warnings: Vec<String>,
    /// A Pixel Forge project (saving writes back to it); anything else is
    /// imported, and Save asks where to keep it.
    pub project: bool,
}

impl Loaded {
    fn imported(doc: Document) -> Self {
        Self {
            doc,
            own_palette: false,
            warnings: Vec::new(),
            project: false,
        }
    }
}

fn extension(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// Open any file Pixel Forge reads, choosing by its extension.
pub fn open_any(path: &Path) -> Result<Loaded, String> {
    if extension(path) == "json" {
        return import_sheet_json(path).map(Loaded::imported);
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_default();
    open_bytes(&name, &bytes)
}

/// Open a file's contents, by its name's extension. (A sheet's JSON needs
/// its image, so it opens only from a path.)
pub fn open_bytes(name: &str, bytes: &[u8]) -> Result<Loaded, String> {
    let path = Path::new(name);
    match extension(path).as_str() {
        "pxf" => Ok(Loaded {
            doc: io::from_pxf(bytes)?,
            own_palette: true,
            warnings: Vec::new(),
            project: true,
        }),
        "aseprite" | "ase" => {
            let f = crate::ase::from_ase(bytes)?;
            Ok(Loaded {
                doc: f.doc,
                own_palette: f.has_palette,
                // saving writes it back, unless something didn't come across
                project: f.warnings.is_empty(),
                warnings: f.warnings,
            })
        }
        "gif" => gif_from_bytes(path, bytes).map(Loaded::imported),
        "json" => Err(
            "a sprite sheet's JSON needs its image: open the image and use Import sprite sheet"
                .into(),
        ),
        _ => io::png_from_bytes(path, bytes).map(Loaded::imported),
    }
}

/// Every frame of an animated GIF, with its timing. (A still GIF gives one
/// frame.)
#[cfg(test)]
pub fn import_gif(path: &Path) -> Result<Document, String> {
    gif_from_bytes(path, &std::fs::read(path).map_err(|e| e.to_string())?)
}

/// [`import_gif`] for a GIF's bytes; `path` names the layer.
pub fn gif_from_bytes(path: &Path, bytes: &[u8]) -> Result<Document, String> {
    let decoder = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes))
        .map_err(|e| e.to_string())?;
    let frames = decoder
        .into_frames()
        .collect_frames()
        .map_err(|e| e.to_string())?;
    let first = frames.first().ok_or("the GIF has no frames")?;
    let (w, h) = first.buffer().dimensions();
    check_size(w, h)?;
    let mut doc = Document::new(w, h);
    name_after(&mut doc, path);
    for (i, f) in frames.iter().enumerate() {
        if i > 0 {
            doc.add_frame(i);
        }
        copy_into(doc.buffer_mut(i, 0), f.buffer());
        let (num, den) = f.delay().numer_denom_ms();
        let ms = num / den.max(1);
        // browsers show a 0 delay as about 100 ms
        doc.frames[i].delay_ms = if ms == 0 { 100 } else { ms.max(10) };
    }
    Ok(doc)
}

fn check_size(w: u32, h: u32) -> Result<(), String> {
    if w == 0 || h == 0 || w > MAX_SIZE || h > MAX_SIZE {
        Err(format!(
            "frames are {w}×{h}; Pixel Forge edits up to {MAX_SIZE}×{MAX_SIZE}"
        ))
    } else {
        Ok(())
    }
}

fn name_after(doc: &mut Document, path: &Path) {
    if let Some(stem) = path.file_stem() {
        doc.layers[0].name = stem.to_string_lossy().into_owned();
    }
}

fn copy_into(dst: &mut [Rgba], img: &RgbaImage) {
    for (d, p) in dst.iter_mut().zip(img.pixels()) {
        *d = p.0;
    }
}

/// Copy a `w`×`h` block from `img` at (`sx`, `sy`) into `dst` (a canvas
/// `cw` wide) at (`dx`, `dy`), skipping anything outside either.
#[allow(clippy::too_many_arguments)]
fn blit(
    img: &RgbaImage,
    sx: u32,
    sy: u32,
    w: u32,
    h: u32,
    dst: &mut [Rgba],
    cw: u32,
    dx: i64,
    dy: i64,
) {
    let ch = dst.len() as u32 / cw.max(1);
    for y in 0..h {
        for x in 0..w {
            let (ix, iy) = (sx + x, sy + y);
            let (ox, oy) = (dx + x as i64, dy + y as i64);
            if ix < img.width()
                && iy < img.height()
                && ox >= 0
                && oy >= 0
                && (ox as u32) < cw
                && (oy as u32) < ch
            {
                dst[(oy as u32 * cw + ox as u32) as usize] = img.get_pixel(ix, iy).0;
            }
        }
    }
}

/// How a sprite sheet is cut into frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub frame_w: u32,
    pub frame_h: u32,
    /// Drop fully transparent frames at the end (unused grid cells).
    pub skip_empty_tail: bool,
}

impl Grid {
    /// A first guess for a sheet: square frames as tall as the image when
    /// it's one row of them, otherwise the whole image.
    pub fn guess(w: u32, h: u32) -> Self {
        let (frame_w, frame_h) = if w > h && w.is_multiple_of(h) {
            (h, h)
        } else {
            (w, h)
        };
        Self {
            frame_w,
            frame_h,
            skip_empty_tail: true,
        }
    }

    /// Columns and rows of whole frames in a `w`×`h` image.
    pub fn cells(&self, w: u32, h: u32) -> (u32, u32) {
        (w / self.frame_w.max(1), h / self.frame_h.max(1))
    }
}

/// Cut a sheet image into frames, left to right, then top to bottom.
pub fn sheet_from_grid(img: &RgbaImage, grid: Grid, name: &str) -> Result<Document, String> {
    let (cols, rows) = grid.cells(img.width(), img.height());
    if cols == 0 || rows == 0 {
        return Err("the frame size is bigger than the image".into());
    }
    check_size(grid.frame_w, grid.frame_h)?;
    let mut doc = Document::new(grid.frame_w, grid.frame_h);
    doc.layers[0].name = name.to_string();
    let mut n = (cols * rows) as usize;
    let cell = |i: usize| {
        (
            (i as u32 % cols) * grid.frame_w,
            (i as u32 / cols) * grid.frame_h,
        )
    };
    if grid.skip_empty_tail {
        while n > 1 {
            let (x, y) = cell(n - 1);
            let empty = (0..grid.frame_h)
                .all(|dy| (0..grid.frame_w).all(|dx| img.get_pixel(x + dx, y + dy).0[3] == 0));
            if !empty {
                break;
            }
            n -= 1;
        }
    }
    for i in 0..n {
        if i > 0 {
            doc.add_frame(i);
        }
        let (x, y) = cell(i);
        let w = doc.width;
        blit(
            img,
            x,
            y,
            grid.frame_w,
            grid.frame_h,
            doc.buffer_mut(i, 0),
            w,
            0,
            0,
        );
    }
    Ok(doc)
}

fn num(v: &Value, key: &str) -> Result<i64, String> {
    v.get(key)
        .and_then(Value::as_i64)
        .ok_or_else(|| format!("the JSON is missing \"{key}\""))
}

/// The image file an Aseprite-format JSON names, next to the JSON.
pub fn sheet_image_for(json_path: &Path, json: &Value) -> PathBuf {
    let named = json["meta"]["image"].as_str().filter(|s| !s.is_empty());
    let dir = json_path.parent().unwrap_or(Path::new("."));
    match named {
        Some(name) => dir.join(name),
        None => json_path.with_extension("png"),
    }
}

/// Rebuild an animation from a sheet image and its Aseprite-format JSON:
/// frame positions (trimmed frames go back to their place), durations
/// and tags. Both the "array" and "hash" layouts are read.
pub fn sheet_from_json(img: &RgbaImage, json: &Value, name: &str) -> Result<Document, String> {
    let frames: Vec<&Value> = match &json["frames"] {
        Value::Array(a) => a.iter().collect(),
        Value::Object(o) => o.values().collect(),
        _ => return Err("the JSON has no \"frames\"".into()),
    };
    let first = frames.first().ok_or("the JSON lists no frames")?;
    let source = &first["sourceSize"];
    let (w, h) = (num(source, "w")? as u32, num(source, "h")? as u32);
    check_size(w, h)?;
    let mut doc = Document::new(w, h);
    doc.layers[0].name = name.to_string();
    for (i, f) in frames.iter().enumerate() {
        if f["rotated"].as_bool() == Some(true) {
            return Err(format!(
                "frame {} is rotated in the sheet, which isn't supported",
                i + 1
            ));
        }
        if i > 0 {
            doc.add_frame(i);
        }
        let r = &f["frame"];
        let (x, y, fw, fh) = (num(r, "x")?, num(r, "y")?, num(r, "w")?, num(r, "h")?);
        if x < 0 || y < 0 || fw < 0 || fh < 0 {
            return Err(format!("frame {} has a negative position", i + 1));
        }
        // a trimmed frame sits at spriteSourceSize within the full frame
        let offset = &f["spriteSourceSize"];
        let (ox, oy) = (num(offset, "x").unwrap_or(0), num(offset, "y").unwrap_or(0));
        let cw = doc.width;
        blit(
            img,
            x as u32,
            y as u32,
            fw as u32,
            fh as u32,
            doc.buffer_mut(i, 0),
            cw,
            ox,
            oy,
        );
        if let Some(ms) = f["duration"].as_u64() {
            doc.frames[i].delay_ms = (ms as u32).clamp(10, 60_000);
        }
    }
    let n = doc.frames.len();
    if let Some(tags) = json["meta"]["frameTags"].as_array() {
        for (i, t) in tags.iter().enumerate() {
            let (Ok(from), Ok(to)) = (num(t, "from"), num(t, "to")) else {
                continue;
            };
            let (from, to) = (from.max(0) as usize, to.max(0) as usize);
            if from > to || to >= n {
                continue;
            }
            let direction = match t["direction"].as_str() {
                Some("reverse") => Direction::Reverse,
                Some("pingpong") | Some("pingpong_reverse") => Direction::PingPong,
                _ => Direction::Forward,
            };
            let colour = t["color"]
                .as_str()
                .and_then(parse_colour)
                .unwrap_or(TAG_COLOURS[i % TAG_COLOURS.len()]);
            // a string in Aseprite's JSON; accept a number too
            let repeat = t["repeat"]
                .as_str()
                .and_then(|s| s.parse().ok())
                .or(t["repeat"].as_u64())
                .unwrap_or(0) as u32;
            doc.tags.push(Tag {
                repeat,
                name: t["name"].as_str().unwrap_or("Tag").to_string(),
                from,
                to,
                direction,
                colour,
            });
        }
    }
    Ok(doc)
}

/// "#rrggbb" or "#rrggbbaa".
fn parse_colour(s: &str) -> Option<Rgba> {
    let hex = s.strip_prefix('#')?;
    let v = u32::from_str_radix(hex.get(..6)?, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8, 255])
}

pub fn read_json(path: &Path) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| format!("not valid JSON ({e})"))
}

fn open_image(path: &Path) -> Result<RgbaImage, String> {
    Ok(image::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .to_rgba8())
}

/// Open the sheet an Aseprite-format JSON file describes.
pub fn import_sheet_json(json_path: &Path) -> Result<Document, String> {
    let json = read_json(json_path)?;
    let img = open_image(&sheet_image_for(json_path, &json))?;
    let name = stem(json_path);
    sheet_from_json(&img, &json, &name)
}

/// The JSON beside a sheet image (`hero.png` → `hero.json`), if it's in
/// Aseprite's format.
pub fn json_beside(image_path: &Path) -> Option<Value> {
    let json = read_json(&image_path.with_extension("json")).ok()?;
    json.get("frames").is_some().then_some(json)
}

pub fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "sheet".into())
}

/// Import a sheet image cut by `grid`.
pub fn import_sheet_grid(path: &Path, grid: Grid) -> Result<Document, String> {
    sheet_from_grid(&open_image(path)?, grid, &stem(path))
}

/// Import a sheet image using the JSON beside it.
pub fn import_sheet_with_json(path: &Path) -> Result<Document, String> {
    let json = json_beside(path).ok_or("there's no Aseprite-format JSON beside it")?;
    sheet_from_json(&open_image(path)?, &json, &stem(path))
}

/// The size of an image file without decoding all of it.
pub fn image_size(path: &Path) -> Result<(u32, u32), String> {
    image::image_dimensions(path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Direction;

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("pf-import-{}-{name}", std::process::id()))
    }

    /// Three 2×1 frames: red left pixel, blue right pixel, empty.
    fn animated() -> Document {
        let mut d = Document::new(2, 1);
        d.buffer_mut(0, 0)[0] = [255, 0, 0, 255];
        d.add_frame(1);
        d.buffer_mut(1, 0)[1] = [0, 0, 255, 255];
        d.add_frame(2);
        d.buffer_mut(2, 0)[0] = [0, 255, 0, 255];
        d.frames[1].delay_ms = 250;
        d.tags.push(Tag {
            repeat: 0,
            name: "walk".into(),
            from: 1,
            to: 2,
            direction: Direction::PingPong,
            colour: [10, 20, 30, 255],
        });
        d
    }

    #[test]
    fn gif_round_trip_keeps_frames_and_timing() {
        let d = animated();
        let path = temp("anim.gif");
        io::export_gif(&d, &[0, 1, 2], 1, &path).unwrap();
        let back = import_gif(&path).unwrap();
        assert_eq!(back.frames.len(), 3);
        assert_eq!(back.frames[1].delay_ms, 250);
        for f in 0..3 {
            assert_eq!(back.composite(f), d.composite(f), "frame {f}");
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn sheet_and_json_round_trip_keeps_tags_and_timing() {
        let d = animated();
        let path = temp("sheet.png");
        crate::sheet::export_sheet(
            &d,
            &[0, 1, 2],
            &crate::sheet::SheetOptions::grid(1, 2),
            true,
            &path,
        )
        .unwrap();
        let back = import_sheet_with_json(&path).unwrap();
        assert_eq!(back.frames.len(), 3);
        for f in 0..3 {
            assert_eq!(back.composite(f), d.composite(f), "frame {f}");
        }
        assert_eq!(back.frames[1].delay_ms, 250);
        assert_eq!(back.tags, d.tags);
        // opening the .json itself does the same
        let via_json = import_sheet_json(&path.with_extension("json")).unwrap();
        assert_eq!(via_json.frames.len(), 3);
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(path.with_extension("json")).unwrap();
    }

    #[test]
    fn packed_trimmed_sheets_come_back_whole() {
        let mut d = animated();
        d.add_frame(2); // a copy of frame 2: packed once
        let o = crate::sheet::SheetOptions {
            trim: true,
            pack: true,
            extrude: true,
            border: 2,
            spacing: 1,
            ..Default::default()
        };
        let path = temp("packed.png");
        crate::sheet::export_sheet(&d, &[0, 1, 2, 3], &o, true, &path).unwrap();
        let back = import_sheet_with_json(&path).unwrap();
        assert_eq!(back.frames.len(), 4);
        for f in 0..4 {
            assert_eq!(back.composite(f), d.composite(f), "frame {f}");
        }
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(path.with_extension("json")).unwrap();
    }

    #[test]
    fn hash_layout_and_trimmed_frames() {
        let mut img = RgbaImage::new(2, 1);
        img.put_pixel(0, 0, image::Rgba([1, 2, 3, 255]));
        img.put_pixel(1, 0, image::Rgba([4, 5, 6, 255]));
        let json = serde_json::json!({
            "frames": {
                "b 1.ase": { "frame": {"x":1,"y":0,"w":1,"h":1}, "spriteSourceSize": {"x":2,"y":1,"w":1,"h":1}, "sourceSize": {"w":3,"h":2}, "duration": 50 },
                "a 0.ase": { "frame": {"x":0,"y":0,"w":1,"h":1}, "spriteSourceSize": {"x":0,"y":0,"w":1,"h":1}, "sourceSize": {"w":3,"h":2}, "duration": 70 }
            },
            "meta": { "frameTags": [ { "name": "x", "from": 0, "to": 5, "direction": "forward" } ] }
        });
        let d = sheet_from_json(&img, &json, "s").unwrap();
        assert_eq!((d.width, d.height), (3, 2));
        assert_eq!(d.frames[0].delay_ms, 50, "file order, not sorted by name");
        assert_eq!(
            d.buffer(0, 0)[5],
            [4, 5, 6, 255],
            "trimmed frame put back in place"
        );
        assert!(d.tags.is_empty(), "out-of-range tags are dropped");
        let rotated = serde_json::json!({"frames": [ { "frame": {"x":0,"y":0,"w":1,"h":1}, "rotated": true, "sourceSize": {"w":1,"h":1} } ]});
        assert!(sheet_from_json(&img, &rotated, "s")
            .unwrap_err()
            .contains("rotated"));
    }

    #[test]
    fn grid_cutting_and_guess() {
        assert_eq!(
            Grid::guess(64, 16),
            Grid {
                frame_w: 16,
                frame_h: 16,
                skip_empty_tail: true
            }
        );
        assert_eq!(Grid::guess(20, 16).frame_w, 20);
        let mut img = RgbaImage::new(6, 4); // 3×2 cells of 2×2
        img.put_pixel(0, 0, image::Rgba([9, 9, 9, 255]));
        img.put_pixel(4, 0, image::Rgba([8, 8, 8, 255])); // cell 3
        let grid = Grid {
            frame_w: 2,
            frame_h: 2,
            skip_empty_tail: true,
        };
        let d = sheet_from_grid(&img, grid, "g").unwrap();
        assert_eq!(
            d.frames.len(),
            3,
            "empty cells after the last drawn one are dropped"
        );
        assert_eq!(d.buffer(2, 0)[0], [8, 8, 8, 255]);
        let all = sheet_from_grid(
            &img,
            Grid {
                skip_empty_tail: false,
                ..grid
            },
            "g",
        )
        .unwrap();
        assert_eq!(all.frames.len(), 6);
        assert!(sheet_from_grid(
            &img,
            Grid {
                frame_w: 8,
                frame_h: 8,
                skip_empty_tail: true
            },
            "g"
        )
        .is_err());
    }

    #[test]
    fn open_any_picks_by_extension() {
        let ase = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/aseprite/layers_and_tags.aseprite");
        let l = open_any(&ase).unwrap();
        assert!(l.project, "it came across whole, so Save writes it back");
        assert!(!l.doc.tags.is_empty());
        let pxf = temp("p.pxf");
        io::save_pxf(&pxf, &animated()).unwrap();
        assert!(open_any(&pxf).unwrap().project);
        std::fs::remove_file(pxf).unwrap();
    }
}
