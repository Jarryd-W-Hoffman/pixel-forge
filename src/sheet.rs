//! Sprite sheets: frames laid out in one PNG, with data in Aseprite's JSON
//! format.
//!
//! Frames go in a grid, or **packed** tightly (identical frames then share
//! one place). Each can be **trimmed** to the pixels it uses; the JSON says
//! where the trimmed part sat in the frame, so engines put it back. A
//! **border** goes round the sheet, **spacing** between frames, and
//! **extrude** repeats each frame's edge pixels one pixel outwards, so
//! texture filtering never picks up a neighbour's colours.

use std::path::Path;

use crate::document::{Document, Rgba};

/// How to lay out a sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SheetOptions {
    pub scale: u32,
    /// Frames per row in a grid (0: all in one row). Ignored when packing.
    pub columns: usize,
    pub trim: bool,
    /// Clear pixels round the whole sheet.
    pub border: u32,
    /// Clear pixels between frames.
    pub spacing: u32,
    /// Repeat each frame's edge pixels one pixel outwards.
    pub extrude: bool,
    /// Pack frames tightly instead of a grid; identical frames share a place.
    pub pack: bool,
}

impl Default for SheetOptions {
    fn default() -> Self {
        Self {
            scale: 1,
            columns: 0,
            trim: false,
            border: 0,
            spacing: 0,
            extrude: false,
            pack: false,
        }
    }
}

impl SheetOptions {
    /// A plain grid at `scale`, `columns` across.
    pub fn grid(scale: u32, columns: usize) -> Self {
        Self {
            scale,
            columns,
            ..Self::default()
        }
    }
}

/// Where one frame goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// The part of the (scaled) frame that's kept: x, y, w, h.
    pub src: (u32, u32, u32, u32),
    /// Its top-left corner in the sheet.
    pub at: (u32, u32),
}

/// A sheet laid out: its size and every frame's place, in frame order.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub width: u32,
    pub height: u32,
    pub places: Vec<Place>,
    /// The frames' scaled pixels, in the same order.
    pixels: Vec<Vec<Rgba>>,
    /// Scaled frame size.
    frame: (u32, u32),
}

/// Columns and rows for `n` frames laid out with up to `columns` per row
/// (0 = all in one row).
pub fn sheet_layout(n: usize, columns: usize) -> (usize, usize) {
    let cols = if columns == 0 { n } else { columns.min(n) }.max(1);
    (cols, n.div_ceil(cols))
}

fn scaled(px: &[Rgba], w: u32, h: u32, s: u32) -> Vec<Rgba> {
    if s == 1 {
        return px.to_vec();
    }
    let mut out = Vec::with_capacity((w * h * s * s) as usize);
    for y in 0..h * s {
        for x in 0..w * s {
            out.push(px[((y / s) * w + x / s) as usize]);
        }
    }
    out
}

/// The smallest rectangle holding every pixel that isn't clear; an empty
/// frame keeps one clear pixel, so it still has a place.
fn trimmed(px: &[Rgba], w: u32, h: u32) -> (u32, u32, u32, u32) {
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if px[(y * w + x) as usize][3] != 0 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    if x0 == u32::MAX {
        (0, 0, 1, 1)
    } else {
        (x0, y0, x1 - x0 + 1, y1 - y0 + 1)
    }
}

/// Lay out `frames` of `doc`.
pub fn plan(doc: &Document, frames: &[usize], o: &SheetOptions) -> Plan {
    let s = o.scale.max(1);
    let (fw, fh) = (doc.width * s, doc.height * s);
    let pixels: Vec<Vec<Rgba>> = frames
        .iter()
        .map(|&f| scaled(&doc.composite(f), doc.width, doc.height, s))
        .collect();
    let srcs: Vec<(u32, u32, u32, u32)> = pixels
        .iter()
        .map(|p| {
            if o.trim {
                trimmed(p, fw, fh)
            } else {
                (0, 0, fw, fh)
            }
        })
        .collect();
    let e = u32::from(o.extrude);
    // each frame's box in the sheet, extrusion included
    let boxes: Vec<(u32, u32)> = srcs.iter().map(|r| (r.2 + 2 * e, r.3 + 2 * e)).collect();
    let mut corners = vec![(0u32, 0u32); frames.len()];
    let (mut w, mut h) = (0u32, 0u32);
    if o.pack {
        // identical frames (same kept pixels) share one place
        let mut first_of: Vec<usize> = (0..frames.len()).collect();
        for i in 0..frames.len() {
            first_of[i] = (0..i)
                .find(|&j| first_of[j] == j && same(&pixels[i], srcs[i], &pixels[j], srcs[j], fw))
                .unwrap_or(i);
        }
        let unique: Vec<usize> = (0..frames.len()).filter(|&i| first_of[i] == i).collect();
        // shelves: tallest first, rows about as wide as the sheet is tall
        let area: u64 = unique
            .iter()
            .map(|&i| (boxes[i].0 + o.spacing) as u64 * (boxes[i].1 + o.spacing) as u64)
            .sum();
        let widest = unique.iter().map(|&i| boxes[i].0).max().unwrap_or(1);
        let row_w = widest.max((area as f64).sqrt().ceil() as u32);
        let mut order = unique.clone();
        order.sort_by_key(|&i| {
            (
                std::cmp::Reverse(boxes[i].1),
                std::cmp::Reverse(boxes[i].0),
                i,
            )
        });
        let (mut x, mut y, mut shelf) = (0u32, 0u32, 0u32);
        for i in order {
            let (bw, bh) = boxes[i];
            if x > 0 && x + bw > row_w {
                x = 0;
                y += shelf + o.spacing;
                shelf = 0;
            }
            corners[i] = (x, y);
            w = w.max(x + bw);
            h = h.max(y + bh);
            x += bw + o.spacing;
            shelf = shelf.max(bh);
        }
        for i in 0..frames.len() {
            corners[i] = corners[first_of[i]];
        }
    } else {
        // a grid of equal cells, each as big as the biggest frame
        let (cols, rows) = sheet_layout(frames.len(), o.columns);
        let cw = boxes.iter().map(|b| b.0).max().unwrap_or(1);
        let ch = boxes.iter().map(|b| b.1).max().unwrap_or(1);
        for (i, c) in corners.iter_mut().enumerate() {
            *c = (
                (i % cols) as u32 * (cw + o.spacing),
                (i / cols) as u32 * (ch + o.spacing),
            );
        }
        w = cols as u32 * cw + (cols as u32 - 1) * o.spacing;
        h = rows as u32 * ch + (rows as u32).saturating_sub(1) * o.spacing;
    }
    let places = corners
        .iter()
        .zip(&srcs)
        .map(|(&(x, y), &src)| Place {
            src,
            at: (o.border + x + e, o.border + y + e),
        })
        .collect();
    Plan {
        width: w + 2 * o.border,
        height: h + 2 * o.border,
        places,
        pixels,
        frame: (fw, fh),
    }
}

/// Do two frames keep the same pixels?
fn same(
    a: &[Rgba],
    ra: (u32, u32, u32, u32),
    b: &[Rgba],
    rb: (u32, u32, u32, u32),
    fw: u32,
) -> bool {
    if (ra.2, ra.3) != (rb.2, rb.3) {
        return false;
    }
    (0..ra.3).all(|y| {
        let ia = ((ra.1 + y) * fw + ra.0) as usize;
        let ib = ((rb.1 + y) * fw + rb.0) as usize;
        a[ia..ia + ra.2 as usize] == b[ib..ib + rb.2 as usize]
    })
}

/// Draw the sheet. Returns (width, height, RGBA bytes).
pub fn render(plan: &Plan, o: &SheetOptions) -> (u32, u32, Vec<u8>) {
    let (w, h) = (plan.width, plan.height);
    let fw = plan.frame.0;
    let mut out = vec![0u8; (w * h * 4) as usize];
    let e = i64::from(o.extrude);
    for (place, px) in plan.places.iter().zip(&plan.pixels) {
        let (sx, sy, sw, sh) = place.src;
        // with extrusion, the ring round the frame copies its nearest edge
        for dy in -e..sh as i64 + e {
            for dx in -e..sw as i64 + e {
                let cx = dx.clamp(0, sw as i64 - 1) as u32;
                let cy = dy.clamp(0, sh as i64 - 1) as u32;
                let p = px[((sy + cy) * fw + sx + cx) as usize];
                let (tx, ty) = (place.at.0 as i64 + dx, place.at.1 as i64 + dy);
                let i = ((ty as u32 * w + tx as u32) * 4) as usize;
                out[i..i + 4].copy_from_slice(&p);
            }
        }
    }
    (w, h, out)
}

/// Lay out and draw in one go.
#[cfg(test)]
pub fn render_sheet(doc: &Document, frames: &[usize], o: &SheetOptions) -> (u32, u32, Vec<u8>) {
    render(&plan(doc, frames, o), o)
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
    plan: &Plan,
    o: &SheetOptions,
    name: &str,
    image: &str,
) -> serde_json::Value {
    use serde_json::json;
    let s = o.scale.max(1);
    let (fw, fh) = plan.frame;
    let first = frames.first().copied().unwrap_or(0);
    let last = frames.last().copied().unwrap_or(0);
    let entries: Vec<_> = frames
        .iter()
        .zip(&plan.places)
        .enumerate()
        .map(|(i, (&f, p))| {
            let (sx, sy, sw, sh) = p.src;
            json!({
                "filename": format!("{name} {i}.pxf"),
                "frame": { "x": p.at.0, "y": p.at.1, "w": sw, "h": sh },
                "rotated": false,
                "trimmed": (sw, sh) != (fw, fh),
                "spriteSourceSize": { "x": sx, "y": sy, "w": sw, "h": sh },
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
            let mut j = json!({
                "name": t.name,
                "from": t.from.max(first) - first,
                "to": t.to.min(last) - first,
                "direction": t.direction.key(),
                "color": hex_rgba(t.colour),
            });
            // Aseprite writes the count as a string, only when set
            if t.repeat > 0 {
                j["repeat"] = json!(t.repeat.to_string());
            }
            j
        })
        .collect();
    let layers: Vec<_> = doc
        .layers
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let mut j = json!({ "name": l.name });
            if !l.group {
                j["opacity"] = json!(l.opacity);
                j["blendMode"] = json!(l.blend.json_key());
            }
            if let Some(p) = doc.parent(i) {
                j["group"] = json!(doc.layers[p].name);
            }
            j
        })
        .collect();
    let slices: Vec<_> = doc.slices.iter().map(|sl| sl.to_json(s)).collect();
    json!({
        "frames": entries,
        "meta": {
            "app": "https://github.com/Jarryd-W-Hoffman/pixel-forge",
            "version": env!("CARGO_PKG_VERSION"),
            "image": image,
            "format": "RGBA8888",
            "size": { "w": plan.width, "h": plan.height },
            "scale": s.to_string(),
            "frameTags": tags,
            "layers": layers,
            "slices": slices,
        }
    })
}

/// A sheet's files, as bytes.
pub struct SheetFiles {
    pub png: Vec<u8>,
    /// Its data, when asked for.
    pub json: Option<Vec<u8>>,
    /// The normal maps laid out the same (`name_n.png`), when the art has
    /// any.
    pub normals: Option<Vec<u8>>,
}

/// The sheet PNG's bytes and, with `json`, its data (`stem` names the
/// frames, `image` is the PNG's file name).
pub fn sheet_files(
    doc: &Document,
    frames: &[usize],
    o: &SheetOptions,
    json: bool,
    stem: &str,
    image: &str,
) -> Result<SheetFiles, String> {
    let plan = plan(doc, frames, o);
    let (w, h, rgba) = render(&plan, o);
    let png = crate::io::encode_png(&rgba, w, h)?;
    let data = if json {
        let v = sheet_json(doc, frames, &plan, o, stem, image);
        Some(serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())?)
    } else {
        None
    };
    let normals = if doc.has_normals() {
        // the art's places (trimmed to the art), the normals' pixels
        let n = doc.normals_as_art();
        let s = o.scale.max(1);
        let mut p = plan.clone();
        p.pixels = frames
            .iter()
            .map(|&f| scaled(&n.composite(f), n.width, n.height, s))
            .collect();
        let (w, h, rgba) = render(&p, o);
        Some(crate::io::encode_png(&rgba, w, h)?)
    } else {
        None
    };
    Ok(SheetFiles {
        png,
        json: data,
        normals,
    })
}

/// Where a sheet's normal map goes: `hero.png` → `hero_n.png`.
pub fn normal_path(art: &Path) -> std::path::PathBuf {
    let stem = art
        .file_stem()
        .map(|s| s.to_string_lossy())
        .unwrap_or_default();
    art.with_file_name(format!("{stem}_n.png"))
}

/// Write the sheet PNG, and with `json` its data file alongside
/// (`sheet.png` → `sheet.json`).
pub fn export_sheet(
    doc: &Document,
    frames: &[usize],
    o: &SheetOptions,
    json: bool,
    path: &Path,
) -> Result<Vec<std::path::PathBuf>, String> {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let image = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let files = sheet_files(doc, frames, o, json, &stem, &image)?;
    crate::io::write_atomic(path, &files.png)?;
    let mut written = vec![path.to_path_buf()];
    if let Some(d) = files.json {
        let p = path.with_extension("json");
        crate::io::write_atomic(&p, &d)?;
        written.push(p);
    }
    if let Some(n) = files.normals {
        let p = normal_path(path);
        crate::io::write_atomic(&p, &n)?;
        written.push(p);
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_maps_follow_the_trimmed_art() {
        let mut d = Document::new(6, 6);
        d.buffer_mut(0, 0)[3 * 6 + 4] = [200, 0, 0, 255];
        d.add_layer(1, "Normals");
        d.layers[1].normal = true;
        // a normal under the art, and a stray one the art trims away
        d.buffer_mut(0, 1)[3 * 6 + 4] = crate::normals::FLAT;
        d.buffer_mut(0, 1)[0] = [255, 128, 128, 255];
        let o = SheetOptions {
            trim: true,
            ..SheetOptions::grid(1, 1)
        };
        let files = sheet_files(&d, &[0], &o, false, "s", "s.png").unwrap();
        let art = image::load_from_memory(&files.png).unwrap().to_rgba8();
        let n = image::load_from_memory(&files.normals.unwrap())
            .unwrap()
            .to_rgba8();
        assert_eq!(art.dimensions(), (1, 1), "trimmed to the art");
        assert_eq!(n.dimensions(), (1, 1));
        assert_eq!(n.get_pixel(0, 0).0, crate::normals::FLAT);
        assert_eq!(art.get_pixel(0, 0).0, [200, 0, 0, 255]);
    }

    /// Three 4×2 frames: a dot at (1, 0), the same dot, and a bar.
    fn frames() -> Document {
        let mut d = Document::new(4, 2);
        d.add_frame(1);
        d.add_frame(2);
        d.buffer_mut(0, 0)[1] = [255, 0, 0, 255];
        d.buffer_mut(1, 0)[1] = [255, 0, 0, 255];
        for i in 4..8 {
            d.buffer_mut(2, 0)[i] = [0, 0, 255, 255];
        }
        d
    }

    fn pixel(sheet: &(u32, u32, Vec<u8>), x: u32, y: u32) -> [u8; 4] {
        let i = ((y * sheet.0 + x) * 4) as usize;
        sheet.2[i..i + 4].try_into().unwrap()
    }

    #[test]
    fn layouts() {
        assert_eq!(sheet_layout(5, 0), (5, 1));
        assert_eq!(sheet_layout(5, 2), (2, 3));
        assert_eq!(sheet_layout(3, 8), (3, 1));
        assert_eq!(sheet_layout(1, 0), (1, 1));
    }

    #[test]
    fn grid_with_border_and_spacing() {
        let d = frames();
        let o = SheetOptions {
            columns: 2,
            border: 1,
            spacing: 2,
            ..SheetOptions::default()
        };
        let p = plan(&d, &[0, 1, 2], &o);
        assert_eq!((p.width, p.height), (1 + 4 + 2 + 4 + 1, 1 + 2 + 2 + 2 + 1));
        assert_eq!(p.places[1].at, (7, 1));
        assert_eq!(p.places[2].at, (1, 5));
        let sheet = render(&p, &o);
        assert_eq!(pixel(&sheet, 2, 1), [255, 0, 0, 255]);
        assert_eq!(pixel(&sheet, 0, 0)[3], 0, "the border is clear");
    }

    #[test]
    fn trim_keeps_the_used_pixels_and_says_where() {
        let d = frames();
        let o = SheetOptions {
            trim: true,
            ..SheetOptions::default()
        };
        let p = plan(&d, &[0, 2], &o);
        assert_eq!(p.places[0].src, (1, 0, 1, 1));
        assert_eq!(p.places[1].src, (0, 1, 4, 1));
        let j = sheet_json(&d, &[0, 2], &p, &o, "x", "x.png");
        assert_eq!(j["frames"][0]["trimmed"], true);
        assert_eq!(
            j["frames"][0]["spriteSourceSize"],
            serde_json::json!({"x":1,"y":0,"w":1,"h":1})
        );
        assert_eq!(
            j["frames"][0]["sourceSize"],
            serde_json::json!({"w":4,"h":2})
        );
        assert_eq!(j["frames"][1]["frame"]["w"], 4);
    }

    #[test]
    fn packing_shares_identical_frames() {
        let d = frames();
        let o = SheetOptions {
            trim: true,
            pack: true,
            spacing: 1,
            ..SheetOptions::default()
        };
        let p = plan(&d, &[0, 1, 2], &o);
        assert_eq!(p.places[0].at, p.places[1].at, "the same dot, stored once");
        assert_ne!(p.places[0].at, p.places[2].at);
        assert!(p.width * p.height <= 4 * 3, "{}×{}", p.width, p.height);
        let sheet = render(&p, &o);
        let a = p.places[0].at;
        assert_eq!(pixel(&sheet, a.0, a.1), [255, 0, 0, 255]);
    }

    #[test]
    fn extrude_repeats_the_edges() {
        let mut d = Document::new(2, 1);
        d.buffer_mut(0, 0)
            .copy_from_slice(&[[1, 1, 1, 255], [2, 2, 2, 255]]);
        let o = SheetOptions {
            extrude: true,
            ..SheetOptions::default()
        };
        let p = plan(&d, &[0], &o);
        assert_eq!((p.width, p.height), (4, 3));
        assert_eq!(p.places[0].at, (1, 1));
        let sheet = render(&p, &o);
        assert_eq!(
            pixel(&sheet, 0, 0),
            [1, 1, 1, 255],
            "corner copies the corner"
        );
        assert_eq!(pixel(&sheet, 3, 2), [2, 2, 2, 255]);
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
    fn json_matches_aseprite_format() {
        use crate::document::{Direction, Tag};
        let mut d = animated();
        d.add_frame(3);
        d.tags.push(Tag {
            repeat: 0,
            name: "walk".into(),
            from: 1,
            to: 3,
            direction: Direction::PingPong,
            colour: [255, 0, 0, 255],
        });
        // export frames 1–3 only, two to a row, at 2×
        let o = SheetOptions::grid(2, 2);
        let p = plan(&d, &[1, 2, 3], &o);
        let j = sheet_json(&d, &[1, 2, 3], &p, &o, "hero", "hero.png");
        let frames = j["frames"].as_array().unwrap();
        assert_eq!(frames.len(), 3);
        assert_eq!(
            frames[2]["frame"],
            serde_json::json!({"x": 0, "y": 2, "w": 4, "h": 2})
        );
        assert_eq!(frames[2]["trimmed"], false);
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
        assert_eq!(j["meta"]["slices"], serde_json::json!([]));
    }

    #[test]
    fn json_has_slices_groups_and_blend_modes() {
        let mut d = animated();
        d.add_group(0, 0, "Body");
        d.layers[1].depth = 1;
        d.layers[1].blend = crate::blend::BlendMode::ColourDodge;
        d.slices.push(crate::slices::Slice::new(
            "hit",
            crate::slices::Rect::new(0, 0, 1, 1),
            [1, 2, 3, 255],
        ));
        let o = SheetOptions::grid(3, 0);
        let j = sheet_json(&d, &[0], &plan(&d, &[0], &o), &o, "x", "x.png");
        let layers = &j["meta"]["layers"];
        assert_eq!(layers[0], serde_json::json!({"name": "Body"}));
        assert_eq!(layers[1]["group"], "Body");
        assert_eq!(layers[1]["blendMode"], "color_dodge");
        let s = &j["meta"]["slices"][0];
        assert_eq!(s["name"], "hit");
        assert_eq!(s["keys"][0]["bounds"]["w"], 3, "scaled with the sheet");
    }

    #[test]
    fn export_writes_png_and_json() {
        let d = animated();
        let path = std::env::temp_dir().join(format!("pf-sheet-{}.png", std::process::id()));
        export_sheet(&d, &[0, 1, 2], &SheetOptions::default(), true, &path).unwrap();
        let img = image::open(&path).unwrap();
        assert_eq!((img.width(), img.height()), (6, 1));
        let json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path.with_extension("json")).unwrap()).unwrap();
        assert_eq!(json["frames"].as_array().unwrap().len(), 3);
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(path.with_extension("json")).unwrap();
    }

    #[test]
    fn scaled_frames() {
        let d = frames();
        let o = SheetOptions::grid(2, 0);
        let sheet = render_sheet(&d, &[0], &o);
        assert_eq!((sheet.0, sheet.1), (8, 4));
        assert_eq!(pixel(&sheet, 3, 1), [255, 0, 0, 255]);
    }
}
