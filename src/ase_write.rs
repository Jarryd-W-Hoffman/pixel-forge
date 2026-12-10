//! Writing Aseprite files (`.aseprite` / `.ase`), following the published
//! file format spec: <https://github.com/aseprite/aseprite/blob/main/docs/ase-file-specs.md>
//!
//! Everything Pixel Forge has goes across: layers and groups (with blend
//! modes, opacity, visibility, lock and folding), frames and durations,
//! cels with their opacity, linked cels (still linked), tags, slices and
//! the palette. Each cel is cropped to the pixels it uses and compressed,
//! as Aseprite does. Tilemap layers are written as Aseprite tilemap
//! layers, each with its own tileset.

use std::io::Write;

use crate::document::{Direction, Document, Rgba};

const HEADER_MAGIC: u16 = 0xA5E0;
const FRAME_MAGIC: u16 = 0xF1FA;
const CHUNK_LAYER: u16 = 0x2004;
const CHUNK_CEL: u16 = 0x2005;
const CHUNK_COLOUR_PROFILE: u16 = 0x2007;
const CHUNK_TAGS: u16 = 0x2018;
const CHUNK_PALETTE: u16 = 0x2019;
const CHUNK_USER_DATA: u16 = 0x2020;
const CHUNK_SLICE: u16 = 0x2022;
const CHUNK_TILESET: u16 = 0x2023;

/// Little-endian writing helpers.
#[derive(Default)]
struct Out(Vec<u8>);

impl Out {
    fn byte(&mut self, v: u8) -> &mut Self {
        self.0.push(v);
        self
    }
    fn word(&mut self, v: u16) -> &mut Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn short(&mut self, v: i16) -> &mut Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn dword(&mut self, v: u32) -> &mut Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn long(&mut self, v: i32) -> &mut Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn zeros(&mut self, n: usize) -> &mut Self {
        self.0.extend(std::iter::repeat_n(0, n));
        self
    }
    fn string(&mut self, s: &str) -> &mut Self {
        // the format's strings are at most 65535 bytes
        let mut end = s.len().min(u16::MAX as usize);
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        self.word(end as u16);
        self.0.extend(&s.as_bytes()[..end]);
        self
    }
}

/// A user-data chunk carrying just a colour (tags and slices use these).
fn colour_chunk(c: Rgba) -> (u16, Vec<u8>) {
    let mut d = Out::default();
    d.dword(2);
    d.0.extend(c);
    (CHUNK_USER_DATA, d.0)
}

/// The smallest rectangle holding every pixel that isn't fully clear.
fn used_bounds(px: &[Rgba], w: u32, h: u32) -> Option<(u32, u32, u32, u32)> {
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
    (x0 != u32::MAX).then(|| (x0, y0, x1 - x0 + 1, y1 - y0 + 1))
}

/// A document as `.aseprite` bytes, and notes on anything that changed.
pub fn to_ase(doc: &Document) -> Result<(Vec<u8>, Vec<String>), String> {
    if doc.width > u16::MAX as u32 || doc.height > u16::MAX as u32 {
        return Err("the canvas is too big for an Aseprite file".into());
    }
    if doc.frames.len() > u16::MAX as usize {
        return Err("too many frames for an Aseprite file".into());
    }
    let notes = Vec::new();
    // each tilemap layer's tileset, with any cell drawn outside tile mode
    // added, so that every cell is one of its tiles
    let tilesets: Vec<Option<crate::tilemap::Tileset>> = (0..doc.layers.len())
        .map(|l| {
            let mut set = doc.layers[l].tileset.clone()?;
            for i in doc.layer_images(l) {
                set.absorb(&doc.images[i], doc.width, doc.height);
            }
            Some(set)
        })
        .collect();
    let mut frames: Vec<Vec<(u16, Vec<u8>)>> = Vec::with_capacity(doc.frames.len());
    for (f, frame) in doc.frames.iter().enumerate() {
        let mut chunks: Vec<(u16, Vec<u8>)> = Vec::new();
        if f == 0 {
            let mut d = Out::default();
            d.word(1).word(0).dword(0).zeros(8); // sRGB
            chunks.push((CHUNK_COLOUR_PROFILE, d.0));
            chunks.push(palette_chunk(&doc.palette));
            let mut next_tileset = 0u32;
            for (li, l) in doc.layers.iter().enumerate() {
                let tileset = tilesets[li].as_ref().map(|set| {
                    chunks.push(tileset_chunk(next_tileset, &l.name, set));
                    next_tileset += 1;
                    next_tileset - 1
                });
                let mut flags = 0u16;
                if l.visible {
                    flags |= 1;
                }
                if !l.locked {
                    flags |= 2;
                }
                if l.group && l.collapsed {
                    flags |= 32;
                }
                if l.reference {
                    flags |= 64;
                }
                let mut d = Out::default();
                d.word(flags)
                    .word(if l.group {
                        1
                    } else if tileset.is_some() {
                        2
                    } else {
                        0
                    })
                    .word(l.depth as u16)
                    .word(0)
                    .word(0)
                    .word(l.blend.ase_id())
                    .byte(l.opacity)
                    .zeros(3)
                    .string(&l.name);
                if let Some(id) = tileset {
                    d.dword(id);
                }
                chunks.push((CHUNK_LAYER, d.0));
                if l.normal {
                    // Aseprite has no normal maps: say so in the layer's
                    // user data, which it keeps
                    let mut u = Out::default();
                    u.dword(1).string(crate::ase::NORMAL_MARK);
                    chunks.push((CHUNK_USER_DATA, u.0));
                }
            }
            if !doc.tags.is_empty() {
                chunks.push(tags_chunk(doc));
                for t in &doc.tags {
                    chunks.push(colour_chunk(t.colour));
                }
            }
            for s in &doc.slices {
                chunks.push(slice_chunk(s));
                chunks.push(colour_chunk(s.colour));
            }
        }
        for (l, cel) in frame.cels.iter().enumerate() {
            if doc.layers[l].group {
                continue;
            }
            let pixels = &doc.images[cel.image];
            let Some((x, y, w, h)) = used_bounds(pixels, doc.width, doc.height) else {
                continue; // an empty cel is no cel
            };
            let mut d = Out::default();
            d.word(l as u16)
                .short(x as i16)
                .short(y as i16)
                .byte(cel.opacity);
            // the same image on this layer in an earlier frame: a link
            let earlier = (0..f).find(|&g| doc.frames[g].cels[l].image == cel.image);
            match earlier {
                Some(g) => {
                    d.word(1).short(0).zeros(5).word(g as u16);
                }
                None if tilesets[l].is_some() => {
                    let set = tilesets[l].as_ref().expect("checked");
                    // a tilemap cel covers the whole grid from the top left
                    d.0.truncate(2);
                    d.short(0).short(0).byte(cel.opacity);
                    tilemap_cel(&mut d, set, pixels, doc.width, doc.height)?;
                }
                None => {
                    d.word(2).short(0).zeros(5).word(w as u16).word(h as u16);
                    let mut z =
                        flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
                    for row in y..y + h {
                        let start = (row * doc.width + x) as usize;
                        for p in &pixels[start..start + w as usize] {
                            z.write_all(p).map_err(|e| e.to_string())?;
                        }
                    }
                    d.0.extend(z.finish().map_err(|e| e.to_string())?);
                }
            }
            chunks.push((CHUNK_CEL, d.0));
        }
        frames.push(chunks);
    }

    let mut out = Out::default();
    out.dword(0) // file size, filled in below
        .word(HEADER_MAGIC)
        .word(doc.frames.len() as u16)
        .word(doc.width as u16)
        .word(doc.height as u16)
        .word(32) // RGBA
        .dword(1 | 2) // layer opacity valid; groups have opacity and blend
        .word(100)
        .dword(0)
        .dword(0)
        .byte(0) // transparent index (indexed files only)
        .zeros(3)
        .word(doc.palette.len().min(256) as u16)
        .byte(doc.aids.pixel_ratio.0)
        .byte(doc.aids.pixel_ratio.1)
        .short(doc.aids.grid.x as i16)
        .short(doc.aids.grid.y as i16)
        .word(doc.aids.grid.w as u16)
        .word(doc.aids.grid.h as u16)
        .zeros(84);
    debug_assert_eq!(out.0.len(), 128);
    for (f, chunks) in frames.iter().enumerate() {
        let size: usize = 16 + chunks.iter().map(|(_, d)| d.len() + 6).sum::<usize>();
        let delay = doc.frames[f].delay_ms.min(u16::MAX as u32) as u16;
        out.dword(size as u32)
            .word(FRAME_MAGIC)
            .word(chunks.len().min(0xFFFF) as u16)
            .word(delay)
            .zeros(2)
            .dword(chunks.len() as u32);
        for (kind, data) in chunks {
            out.dword((data.len() + 6) as u32).word(*kind);
            out.0.extend(data);
        }
    }
    let size = out.0.len() as u32;
    out.0[0..4].copy_from_slice(&size.to_le_bytes());
    Ok((out.0, notes))
}

/// Aseprite's tile bits: the tile's number, then x, y and diagonal flips.
const TILE_ID: u32 = 0x1fff_ffff;
const TILE_X: u32 = 0x8000_0000;
const TILE_Y: u32 = 0x4000_0000;
const TILE_D: u32 = 0x2000_0000;

fn compress(bytes: impl IntoIterator<Item = u8>) -> Result<Vec<u8>, String> {
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    let bytes: Vec<u8> = bytes.into_iter().collect();
    z.write_all(&bytes).map_err(|e| e.to_string())?;
    z.finish().map_err(|e| e.to_string())
}

/// A tileset kept in the file: its tiles stacked in one column, tile 0
/// the empty one (as in Pixel Forge).
fn tileset_chunk(id: u32, name: &str, set: &crate::tilemap::Tileset) -> (u16, Vec<u8>) {
    let mut flags = 2 | 4; // tiles in this file; tile 0 is empty
    if set.flips {
        flags |= 8 | 16; // cells may show tiles flipped
        if set.tile_w == set.tile_h {
            flags |= 32;
        }
    }
    let data = compress(set.tiles.iter().flatten().flatten().copied()).unwrap_or_default();
    let mut d = Out::default();
    d.dword(id)
        .dword(flags)
        .dword(set.tiles.len() as u32)
        .word(set.tile_w as u16)
        .word(set.tile_h as u16)
        .short(1)
        .zeros(14)
        .string(name)
        .dword(data.len() as u32);
    d.0.extend(data);
    (CHUNK_TILESET, d.0)
}

/// The rest of a tilemap cel: which tile (and flips) each cell shows.
fn tilemap_cel(
    d: &mut Out,
    set: &crate::tilemap::Tileset,
    pixels: &[Rgba],
    w: u32,
    h: u32,
) -> Result<(), String> {
    use crate::tilemap::{FLIP_D, FLIP_H, FLIP_V};
    let (cols, rows) = set.grid(w, h);
    let tiles = set.map_oriented(pixels, w, h).into_iter().map(|c| {
        let (k, o) = c.unwrap_or((0, 0));
        let mut v = k as u32 & TILE_ID;
        for (flag, bit) in [(FLIP_H, TILE_X), (FLIP_V, TILE_Y), (FLIP_D, TILE_D)] {
            if o & flag != 0 {
                v |= bit;
            }
        }
        v
    });
    let data = compress(tiles.flat_map(u32::to_le_bytes))?;
    d.word(3)
        .short(0)
        .zeros(5)
        .word(cols as u16)
        .word(rows as u16)
        .word(32)
        .dword(TILE_ID)
        .dword(TILE_X)
        .dword(TILE_Y)
        .dword(TILE_D)
        .zeros(10);
    d.0.extend(data);
    Ok(())
}

fn palette_chunk(palette: &[Rgba]) -> (u16, Vec<u8>) {
    let colours: Vec<Rgba> = if palette.is_empty() {
        vec![[0, 0, 0, 255]]
    } else {
        palette.iter().take(256).copied().collect()
    };
    let mut d = Out::default();
    d.dword(colours.len() as u32)
        .dword(0)
        .dword(colours.len() as u32 - 1)
        .zeros(8);
    for c in colours {
        d.word(0);
        d.0.extend(c);
    }
    (CHUNK_PALETTE, d.0)
}

fn tags_chunk(doc: &Document) -> (u16, Vec<u8>) {
    let mut d = Out::default();
    d.word(doc.tags.len() as u16).zeros(8);
    for t in &doc.tags {
        d.word(t.from as u16)
            .word(t.to as u16)
            .byte(match t.direction {
                Direction::Forward => 0,
                Direction::Reverse => 1,
                Direction::PingPong => 2,
            });
        d.word(t.repeat.min(u16::MAX as u32) as u16).zeros(6); // 0: unspecified
        d.0.extend(&t.colour[..3]);
        d.byte(0).string(&t.name);
    }
    (CHUNK_TAGS, d.0)
}

fn slice_chunk(s: &crate::slices::Slice) -> (u16, Vec<u8>) {
    let flags = u32::from(s.centre.is_some()) | (u32::from(s.pivot.is_some()) << 1);
    let mut d = Out::default();
    d.dword(1).dword(flags).dword(0).string(&s.name);
    let b = s.bounds;
    d.dword(0).long(b.x).long(b.y).dword(b.w).dword(b.h);
    if let Some(c) = s.centre {
        d.long(c.x).long(c.y).dword(c.w).dword(c.h);
    }
    if let Some(p) = s.pivot {
        d.long(p.x).long(p.y);
    }
    (CHUNK_SLICE, d.0)
}

/// Write `doc` to `path` as an Aseprite file. Returns the notes.
pub fn save_ase(path: &std::path::Path, doc: &Document) -> Result<Vec<String>, String> {
    let (bytes, notes) = to_ase(doc)?;
    crate::io::write_atomic(path, &bytes)?;
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ase::from_ase;
    use crate::blend::BlendMode;
    use crate::document::Tag;
    use crate::slices::{Point, Rect, Slice};

    /// Groups, blend modes, links, cel opacity, tags, slices, a palette.
    fn rich() -> Document {
        let mut d = Document::new(5, 4);
        d.layers[0].name = "Back".into();
        d.buffer_mut(0, 0).fill([10, 20, 30, 255]);
        d.add_group(1, 0, "Group");
        d.layers[1].collapsed = true;
        d.layers[1].opacity = 200;
        d.add_layer(2, "Shade");
        d.layers[2].depth = 1;
        d.layers[2].blend = BlendMode::Multiply;
        d.buffer_mut(0, 2)[7] = [200, 100, 50, 180];
        d.add_layer(3, "Top");
        d.layers[3].locked = true;
        d.layers[3].visible = false;
        d.layers[3].normal = true;
        d.add_frame(1);
        d.frames[1].delay_ms = 250;
        d.link_to_previous(1, 0); // the back linked through
        d.buffer_mut(1, 2)[19] = [1, 2, 3, 255];
        d.frames[1].cels[2].opacity = 90;
        d.tags.push(Tag {
            repeat: 3,
            name: "walk".into(),
            from: 0,
            to: 1,
            direction: Direction::PingPong,
            colour: [12, 34, 56, 255],
        });
        let mut s = Slice::new("hit", Rect::new(1, 1, 3, 2), [200, 0, 0, 255]);
        s.pivot = Some(Point { x: 1, y: 1 });
        s.centre = Some(Rect::new(1, 0, 1, 2));
        d.slices.push(s);
        d.palette = vec![[1, 2, 3, 255], [4, 5, 6, 255]];
        d
    }

    #[test]
    fn round_trips_through_our_reader() {
        let doc = rich();
        let (bytes, notes) = to_ase(&doc).unwrap();
        assert!(notes.is_empty());
        let back = from_ase(&bytes).unwrap();
        assert!(back.warnings.is_empty(), "{:?}", back.warnings);
        let b = &back.doc;
        assert_eq!(b.layers, doc.layers);
        assert_eq!(b.tags, doc.tags);
        assert_eq!(b.slices, doc.slices);
        assert_eq!(b.palette, doc.palette);
        assert_eq!(b.frames[1].delay_ms, 250);
        assert_eq!(b.frames[1].cels[2].opacity, 90);
        assert!(b.linked_to_previous(1, 0), "links stay links");
        for f in 0..2 {
            for l in 0..4 {
                assert_eq!(b.buffer(f, l), doc.buffer(f, l), "frame {f} layer {l}");
            }
            assert_eq!(b.composite(f), doc.composite(f));
        }
    }

    #[test]
    fn an_independent_reader_agrees() {
        let doc = rich();
        let (bytes, _) = to_ase(&doc).unwrap();
        let a = asefile::AsepriteFile::read(&bytes[..]).expect("asefile reads it");
        assert_eq!((a.width(), a.height(), a.num_frames()), (5, 4, 2));
        assert_eq!(a.num_layers(), 4);
        assert_eq!(a.layer(1).name(), "Group");
        assert_eq!(
            a.layer(2).parent().map(|p| p.name().to_string()).as_deref(),
            Some("Group")
        );
        assert_eq!(a.frame(1).duration(), 250);
        assert_eq!(a.tag(0).name(), "walk");
        assert_eq!(a.slices()[0].name, "hit");
        // its render matches ours. asefile composites groups the old,
        // pass-through way, so compare a group where that gives the same
        // result: Normal layers in a fully opaque group.
        let mut plain = rich();
        plain.layers[1].opacity = 255;
        plain.layers[2].blend = BlendMode::Normal;
        let (bytes, _) = to_ase(&plain).unwrap();
        let a = asefile::AsepriteFile::read(&bytes[..]).unwrap();
        let img = a.frame(0).image();
        let ours = plain.composite(0);
        for (i, p) in img.pixels().enumerate() {
            let (g, w) = (ours[i], p.0);
            if g[3] == 0 && w[3] == 0 {
                continue;
            }
            assert_eq!(g, w, "pixel {i}");
        }
    }

    /// A 10×7 canvas of 4×4 tiles (so the last column and row are cut
    /// off), with a flipped tile.
    fn tiled() -> Document {
        use crate::tilemap::{Tileset, FLIP_H};
        let mut d = Document::new(10, 7);
        let mut set = Tileset::new(4, 4);
        set.flips = true;
        let tile: Vec<Rgba> = (0..16).map(|i| [i * 10, 0, 255 - i * 10, 255]).collect();
        set.tiles.push(tile.clone());
        let img = d.buffer_mut(0, 0);
        for (cell, o) in [((0, 0), 0), ((1, 0), FLIP_H), ((2, 1), 0)] {
            let t = crate::tilemap::orient(&tile, 4, 4, o);
            set.write_cell(img, 10, 7, cell, &t);
        }
        d.layers[0].tileset = Some(set);
        d.layers[0].name = "Map".into();
        d
    }

    /// Aseprite draws a cell by reading the tile at x (or w-1-x when
    /// x-flipped) and y (or h-1-y), then swapping them when
    /// diagonal-flipped (src/render/render.cpp). Pixel Forge's
    /// orientations must give the same pixels for the same bits.
    #[test]
    fn flips_mean_what_they_mean_in_aseprite() {
        use crate::tilemap::{orient, FLIP_D, FLIP_H, FLIP_V};
        let n = 5usize;
        let tile: Vec<Rgba> = (0..n * n).map(|i| [i as u8, 0, 0, 255]).collect();
        for o in 0..8u8 {
            let ours = orient(&tile, n as u32, n as u32, o);
            for y in 0..n {
                for x in 0..n {
                    let mut sx = if o & FLIP_H != 0 { n - 1 - x } else { x };
                    let mut sy = if o & FLIP_V != 0 { n - 1 - y } else { y };
                    if o & FLIP_D != 0 {
                        std::mem::swap(&mut sx, &mut sy);
                    }
                    assert_eq!(ours[y * n + x], tile[sy * n + sx], "orientation {o}");
                }
            }
        }
    }

    #[test]
    fn tilemaps_round_trip_as_tilemaps() {
        let doc = tiled();
        let (bytes, _) = to_ase(&doc).unwrap();
        let back = from_ase(&bytes).unwrap();
        assert!(back.warnings.is_empty(), "{:?}", back.warnings);
        assert_eq!(back.doc.layers, doc.layers);
        assert_eq!(back.doc.composite(0), doc.composite(0));
        let set = back.doc.layers[0].tileset.as_ref().unwrap();
        let cells = set.map_oriented(back.doc.buffer(0, 0), 10, 7);
        assert_eq!(cells[1], Some((1, crate::tilemap::FLIP_H)));
        assert_eq!(
            cells[3 + 2],
            Some((1, 0)),
            "the cut-off cell is still tile 1"
        );
    }

    #[test]
    fn an_independent_reader_reads_our_tilemaps() {
        // asefile ignores flip bits, so leave the flipped cell out
        let mut doc = tiled();
        let set = doc.layers[0].tileset.clone().unwrap();
        let clear = set.tiles[0].clone();
        set.write_cell(doc.buffer_mut(0, 0), 10, 7, (1, 0), &clear);
        let (bytes, _) = to_ase(&doc).unwrap();
        let a = asefile::AsepriteFile::read(&bytes[..]).expect("asefile reads it");
        assert_eq!(a.tilesets().len(), 1);
        let img = a.frame(0).image();
        let ours = doc.composite(0);
        for (i, p) in img.pixels().enumerate() {
            let (g, w) = (ours[i], p.0);
            if g[3] == 0 && w[3] == 0 {
                continue;
            }
            assert_eq!(g, w, "pixel {i}");
        }
    }

    #[test]
    fn real_files_survive_a_round_trip() {
        let dir =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/aseprite");
        for name in [
            "basic-16x16.aseprite",
            "layers_and_tags.aseprite",
            "linked_cels.aseprite",
            "indexed.aseprite",
            "grayscale.aseprite",
            "background.aseprite",
            "big.aseprite",
            "cel_overflow.aseprite",
            "tilemap.aseprite",
            "tilemap_indexed.aseprite",
            "tilemap_multi.aseprite",
            "tilemap_empty_edges.aseprite",
            "peachy/faces.aseprite",
            "aseprite-loader/combine.aseprite",
            "godot-aseprite-wizard/sample_test_file.aseprite",
        ] {
            let first = from_ase(&std::fs::read(dir.join(name)).unwrap())
                .unwrap()
                .doc;
            let (bytes, _) = to_ase(&first).unwrap();
            let again = from_ase(&bytes).unwrap().doc;
            assert_eq!(again.layers, first.layers, "{name}");
            assert_eq!(again.tags, first.tags, "{name}");
            for f in 0..first.frames.len() {
                assert_eq!(again.composite(f), first.composite(f), "{name} frame {f}");
                for l in 0..first.layers.len() {
                    assert_eq!(
                        again.linked_to_previous(f, l),
                        first.linked_to_previous(f, l),
                        "{name} links"
                    );
                }
            }
        }
    }

    #[test]
    fn empty_cels_are_left_out_and_cels_are_cropped() {
        let mut d = Document::new(64, 64);
        d.buffer_mut(0, 0)[65] = [255, 0, 0, 255]; // (1, 1)
        d.add_layer(1, "Empty");
        let (bytes, _) = to_ase(&d).unwrap();
        let back = from_ase(&bytes).unwrap().doc;
        assert_eq!(back.buffer(0, 0), d.buffer(0, 0));
        assert!(back.buffer(0, 1).iter().all(|p| p[3] == 0));
        // 64×64 RGBA is 16 KB a cel; this one is a pixel, and the other none
        assert!(
            bytes.len() < 700,
            "cropped and compressed: {} bytes",
            bytes.len()
        );
    }
}
