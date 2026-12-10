//! Tilemap layers. A tilemap layer is a pixel layer cut into a grid of
//! cells, plus a **tileset**: every different tile its cells use, each
//! stored once. Tile 0 is always the empty (clear) tile.
//!
//! The pixels stay the truth: which tile a cell shows is found by looking
//! its pixels up in the tileset. So everything that works on pixels (undo,
//! export, linked cels, the `.pxf` file) works on tilemaps unchanged, and
//! editing a tile means changing it in the tileset and in every cell that
//! shows it.

use std::collections::HashMap;

use crate::document::{Document, Rgba, TRANSPARENT};

#[derive(Clone, Debug, PartialEq)]
pub struct Tileset {
    pub tile_w: u32,
    pub tile_h: u32,
    /// `tiles[0]` is the empty tile; the rest are all different.
    pub tiles: Vec<Vec<Rgba>>,
    /// A cell showing a tile flipped or rotated counts as that tile (and
    /// editing the tile changes those cells too, flipped to match).
    pub flips: bool,
    /// Auto-tiling sets.
    pub terrains: Vec<Terrain>,
}

/// How a cell shows its tile, as Tiled's flags: `FLIP_D` (swap x and y)
/// first, then `FLIP_H`, then `FLIP_V`. `0` is as drawn.
pub type Orient = u8;
pub const FLIP_H: Orient = 1;
pub const FLIP_V: Orient = 2;
pub const FLIP_D: Orient = 4;

/// An auto-tiling set: a tile for each way a cell can join its four
/// neighbours. `tiles[mask]`, where the mask has 1 for a neighbour above,
/// 2 right, 4 below and 8 left that's the same terrain. 0: not assigned.
#[derive(Clone, Debug, PartialEq)]
pub struct Terrain {
    pub name: String,
    pub tiles: [usize; 16],
}

pub const N: u8 = 1;
pub const E: u8 = 2;
pub const S: u8 = 4;
pub const W: u8 = 8;

impl Terrain {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            tiles: [0; 16],
        }
    }

    pub fn contains(&self, tile: usize) -> bool {
        tile != 0 && self.tiles.contains(&tile)
    }

    /// The tile for `mask`, or the assigned one sharing the most sides
    /// with it; `None` when nothing is assigned.
    pub fn pick(&self, mask: u8) -> Option<usize> {
        if self.tiles[mask as usize] != 0 {
            return Some(self.tiles[mask as usize]);
        }
        (0..16u8)
            .filter(|&m| self.tiles[m as usize] != 0)
            .max_by_key(|&m| {
                (
                    (!(m ^ mask) & 15).count_ones(),
                    (m & mask).count_ones(),
                    15 - m,
                )
            })
            .map(|m| self.tiles[m as usize])
    }
}

impl Tileset {
    pub fn new(tile_w: u32, tile_h: u32) -> Self {
        let tile_w = tile_w.max(1);
        let tile_h = tile_h.max(1);
        Self {
            tile_w,
            tile_h,
            tiles: vec![vec![TRANSPARENT; (tile_w * tile_h) as usize]],
            flips: false,
            terrains: Vec::new(),
        }
    }

    /// Columns and rows of cells on a `w`×`h` canvas (partial cells at the
    /// right and bottom edges count).
    pub fn grid(&self, w: u32, h: u32) -> (u32, u32) {
        (w.div_ceil(self.tile_w), h.div_ceil(self.tile_h))
    }

    /// The cell containing pixel `(x, y)`.
    pub fn cell_at(&self, x: i32, y: i32) -> (u32, u32) {
        (x.max(0) as u32 / self.tile_w, y.max(0) as u32 / self.tile_h)
    }

    /// The pixels of cell `(cx, cy)`, padded with clear where the cell
    /// hangs off the canvas.
    pub fn read_cell(&self, img: &[Rgba], w: u32, h: u32, (cx, cy): (u32, u32)) -> Vec<Rgba> {
        let mut out = vec![TRANSPARENT; (self.tile_w * self.tile_h) as usize];
        for ty in 0..self.tile_h {
            for tx in 0..self.tile_w {
                let (x, y) = (cx * self.tile_w + tx, cy * self.tile_h + ty);
                if x < w && y < h {
                    out[(ty * self.tile_w + tx) as usize] = img[(y * w + x) as usize];
                }
            }
        }
        out
    }

    /// Paint `tile` into cell `(cx, cy)`, clipped to the canvas.
    pub fn write_cell(
        &self,
        img: &mut [Rgba],
        w: u32,
        h: u32,
        (cx, cy): (u32, u32),
        tile: &[Rgba],
    ) {
        for ty in 0..self.tile_h {
            for tx in 0..self.tile_w {
                let (x, y) = (cx * self.tile_w + tx, cy * self.tile_h + ty);
                if x < w && y < h {
                    img[(y * w + x) as usize] = tile[(ty * self.tile_w + tx) as usize];
                }
            }
        }
    }

    /// The orientations cells may show tiles in.
    pub fn orients(&self) -> Vec<Orient> {
        match (self.flips, self.tile_w == self.tile_h) {
            (false, _) => vec![0],
            (true, true) => (0..8).collect(),
            // swapping x and y needs square tiles
            (true, false) => vec![0, FLIP_H, FLIP_V, FLIP_H | FLIP_V],
        }
    }

    /// `px` (a tile) as a cell showing it with orientation `o` looks.
    pub fn orient(&self, px: &[Rgba], o: Orient) -> Vec<Rgba> {
        orient(px, self.tile_w, self.tile_h, o)
    }

    /// The tile a cell showing `px` with orientation `o` is showing.
    pub fn unorient(&self, px: &[Rgba], o: Orient) -> Vec<Rgba> {
        // each flip undoes itself: undo them in reverse order
        let (w, h) = (self.tile_w, self.tile_h);
        let mut out = px.to_vec();
        if o & FLIP_V != 0 {
            out = orient(&out, w, h, FLIP_V);
        }
        if o & FLIP_H != 0 {
            out = orient(&out, w, h, FLIP_H);
        }
        if o & FLIP_D != 0 {
            out = orient(&out, w, h, FLIP_D);
        }
        out
    }

    /// Every tile in every orientation it may show in → (tile, orientation).
    /// The lowest tile, then the plainest orientation, wins.
    fn lookup(&self) -> HashMap<Vec<Rgba>, (usize, Orient)> {
        let mut map = HashMap::new();
        for o in self.orients() {
            for (i, t) in self.tiles.iter().enumerate() {
                map.entry(self.orient(t, o)).or_insert((i, o));
            }
        }
        // a plain match beats a flipped one of a lower tile
        for (i, t) in self.tiles.iter().enumerate().rev() {
            let e = map.get(t).copied();
            if e.is_none_or(|(_, o)| o != 0) {
                map.insert(t.clone(), (i, 0));
            }
        }
        map
    }

    /// Which tile each cell of `img` shows, and how, row by row (`None`
    /// for a cell that isn't in the tileset yet).
    pub fn map_oriented(&self, img: &[Rgba], w: u32, h: u32) -> Vec<Option<(usize, Orient)>> {
        let lookup = self.lookup();
        let (cols, rows) = self.grid(w, h);
        (0..rows)
            .flat_map(|cy| (0..cols).map(move |cx| (cx, cy)))
            .map(|c| {
                lookup
                    .get(&self.read_cell(img, w, h, c))
                    .copied()
                    .or_else(|| self.clipped_match(img, w, h, c))
            })
            .collect()
    }

    /// For a cell cut off by the right or bottom edge of the canvas: the
    /// tile (and orientation) whose part on the canvas matches the cell.
    fn clipped_match(
        &self,
        img: &[Rgba],
        w: u32,
        h: u32,
        c: (u32, u32),
    ) -> Option<(usize, Orient)> {
        let (vw, vh) = (
            w.saturating_sub(c.0 * self.tile_w).min(self.tile_w),
            h.saturating_sub(c.1 * self.tile_h).min(self.tile_h),
        );
        if vw == self.tile_w && vh == self.tile_h {
            return None;
        }
        let px = self.read_cell(img, w, h, c);
        let same = |t: &[Rgba]| {
            (0..vh).all(|y| {
                (0..vw).all(|x| {
                    t[(y * self.tile_w + x) as usize] == px[(y * self.tile_w + x) as usize]
                })
            })
        };
        self.orients().into_iter().find_map(|o| {
            self.tiles
                .iter()
                .position(|t| same(&self.orient(t, o)))
                .map(|k| (k, o))
        })
    }

    /// Which tile each cell of `img` shows, row by row (`None` for a cell
    /// that isn't in the tileset yet).
    pub fn map(&self, img: &[Rgba], w: u32, h: u32) -> Vec<Option<usize>> {
        self.map_oriented(img, w, h)
            .into_iter()
            .map(|c| c.map(|(k, _)| k))
            .collect()
    }

    /// The tile (and orientation) cell `c` of `img` shows.
    pub fn cell_tile(
        &self,
        img: &[Rgba],
        w: u32,
        h: u32,
        c: (u32, u32),
    ) -> Option<(usize, Orient)> {
        let px = self.read_cell(img, w, h, c);
        self.orients()
            .into_iter()
            .find_map(|o| {
                let plain = self.unorient(&px, o);
                self.tiles.iter().position(|t| *t == plain).map(|k| (k, o))
            })
            .or_else(|| self.clipped_match(img, w, h, c))
    }

    /// Add every cell of `img` that isn't in the tileset as a new tile.
    /// Returns how many were added.
    pub fn absorb(&mut self, img: &[Rgba], w: u32, h: u32) -> usize {
        let (cols, rows) = self.grid(w, h);
        let mut known = self.lookup();
        let before = self.tiles.len();
        for cy in 0..rows {
            for cx in 0..cols {
                let cell = self.read_cell(img, w, h, (cx, cy));
                if !known.contains_key(&cell) && self.clipped_match(img, w, h, (cx, cy)).is_none() {
                    let k = self.tiles.len();
                    for o in self.orients() {
                        known.entry(self.orient(&cell, o)).or_insert((k, o));
                    }
                    self.tiles.push(cell);
                }
            }
        }
        self.tiles.len() - before
    }

    /// The tiles (not the empty one) laid out `columns` across, for export.
    pub fn sheet(&self, columns: u32) -> (Vec<Rgba>, u32, u32) {
        let n = self.tiles.len().saturating_sub(1) as u32;
        let cols = columns.clamp(1, n.max(1));
        let rows = n.div_ceil(cols).max(1);
        let (w, h) = (cols * self.tile_w, rows * self.tile_h);
        let mut out = vec![TRANSPARENT; (w * h) as usize];
        for (k, tile) in self.tiles.iter().skip(1).enumerate() {
            let c = (k as u32 % cols, k as u32 / cols);
            self.write_cell(&mut out, w, h, c, tile);
        }
        (out, w, h)
    }
}

/// How drawing pixels on a tilemap layer treats the tiles it changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TileEdit {
    /// Change the tile itself: every cell showing it changes too.
    #[default]
    Everywhere,
    /// Leave the tile alone: the changed cell becomes a new tile.
    NewTile,
}

impl Document {
    /// The images (once each) that `layer`'s cels use.
    pub fn layer_images(&self, layer: usize) -> Vec<usize> {
        let mut v: Vec<usize> = self.frames.iter().map(|f| f.cels[layer].image).collect();
        v.sort();
        v.dedup();
        v
    }

    /// Make `layer` a tilemap layer, its tileset made of the tiles its
    /// pixels already have.
    pub fn make_tilemap(&mut self, layer: usize, tile_w: u32, tile_h: u32) -> usize {
        self.layers[layer].tileset = Some(Tileset {
            flips: true,
            ..Tileset::new(tile_w, tile_h)
        });
        self.absorb_tiles(layer)
    }

    /// Add any cell of `layer` that isn't a known tile to its tileset.
    pub fn absorb_tiles(&mut self, layer: usize) -> usize {
        let (w, h) = (self.width, self.height);
        let images = self.layer_images(layer);
        let Some(ts) = self.layers[layer].tileset.as_mut() else {
            return 0;
        };
        images
            .iter()
            .map(|&i| ts.absorb(&self.images[i], w, h))
            .sum()
    }

    /// After pixels of `image` (on tilemap `layer`) changed from `before`:
    /// change the tiles those cells showed, and every other cell showing
    /// them, to match. Cells that were empty become new tiles.
    pub fn edit_tiles_everywhere(&mut self, layer: usize, image: usize, before: &[Rgba]) {
        let (w, h) = (self.width, self.height);
        let Some(ts) = self.layers[layer].tileset.clone() else {
            return;
        };
        let (cols, rows) = ts.grid(w, h);
        // (tile index, its new pixels) for each tile that was drawn on
        let mut changed: Vec<(usize, Vec<Rgba>)> = Vec::new();
        let old_map = ts.map_oriented(before, w, h);
        for cy in 0..rows {
            for cx in 0..cols {
                let c = (cx, cy);
                let (k, o) = old_map[(cy * cols + cx) as usize].unwrap_or((0, 0));
                // what the tile itself is now, undoing the cell's flips
                let now = ts.unorient(&ts.read_cell(&self.images[image], w, h, c), o);
                if k > 0 && now != ts.tiles[k] && !changed.iter().any(|(j, _)| *j == k) {
                    changed.push((k, now));
                }
            }
        }
        if changed.is_empty() {
            return;
        }
        // repaint every cell (in every image of the layer) that showed them
        let images = self.layer_images(layer);
        for &img in &images {
            let map = if img == image {
                old_map.clone()
            } else {
                ts.map_oriented(&self.images[img], w, h)
            };
            for (n, cell) in map.iter().enumerate() {
                let Some((k, o)) = *cell else { continue };
                if let Some((_, px)) = changed.iter().find(|(j, _)| *j == k) {
                    let c = (n as u32 % cols, n as u32 / cols);
                    ts.write_cell(
                        crate::document::Image::make_mut(&mut self.images[img]),
                        w,
                        h,
                        c,
                        &ts.orient(px, o),
                    );
                }
            }
        }
        let set = self.layers[layer].tileset.as_mut().expect("checked above");
        for (k, px) in changed {
            set.tiles[k] = px;
        }
    }
}

/// `px` (`w`×`h`) shown with orientation `o`: swap x and y (square tiles
/// only), then mirror left-right, then top-bottom.
pub fn orient(px: &[Rgba], w: u32, h: u32, o: Orient) -> Vec<Rgba> {
    let (w, h) = (w as usize, h as usize);
    let mut out = px.to_vec();
    if o & FLIP_D != 0 && w == h {
        for y in 0..h {
            for x in 0..w {
                out[y * w + x] = px[x * w + y];
            }
        }
    }
    if o & FLIP_H != 0 {
        for row in out.chunks_mut(w) {
            row.reverse();
        }
    }
    if o & FLIP_V != 0 {
        let rows: Vec<Vec<Rgba>> = out.chunks(w).rev().map(|r| r.to_vec()).collect();
        out = rows.concat();
    }
    out
}

/// The orientation that shows what `o` shows, then changed by `step`
/// (`FLIP_H`, `FLIP_V`, or `FLIP_D | FLIP_H` for a quarter turn
/// clockwise), found by trying each on a pattern with no symmetry.
pub fn then(o: Orient, step: Orient) -> Orient {
    let pattern: Vec<Rgba> = (0..9u8).map(|i| [i, 0, 0, 255]).collect();
    let want = orient(&orient(&pattern, 3, 3, o), 3, 3, step);
    (0..8)
        .find(|&c| orient(&pattern, 3, 3, c) == want)
        .expect("the 8 orientations are closed")
}

/// A quarter turn clockwise, as a `then` step.
pub const ROTATE: Orient = FLIP_D | FLIP_H;

/// A tileset image to write beside an exported map.
pub struct SheetFile {
    pub name: String,
    pub pixels: Vec<Rgba>,
    pub width: u32,
    pub height: u32,
}

/// Columns in exported tileset images.
const SHEET_COLUMNS: u32 = 16;

/// `frame`'s tilemap layers as a [Tiled](https://www.mapeditor.org) map
/// (`.tmj` JSON), plus the tileset images it refers to, named after
/// `stem`. Tiled numbers tiles from 1 with 0 for "no tile", like our
/// tile 0, and each tileset's numbers start after the previous one's.
pub fn tiled_map(doc: &Document, frame: usize, stem: &str) -> (serde_json::Value, Vec<SheetFile>) {
    use serde_json::json;
    let tilemaps: Vec<usize> = (0..doc.layers.len())
        .filter(|&l| doc.layers[l].tileset.is_some())
        .collect();
    // the map's grid is the first tilemap layer's
    let first = tilemaps
        .first()
        .and_then(|&l| doc.layers[l].tileset.as_ref())
        .cloned()
        .unwrap_or_else(|| Tileset::new(16, 16));
    let (cols, rows) = first.grid(doc.width, doc.height);
    let (mut layers, mut tilesets, mut sheets) = (Vec::new(), Vec::new(), Vec::new());
    let mut firstgid = 1;
    for (n, &l) in tilemaps.iter().enumerate() {
        let info = &doc.layers[l];
        let ts = info.tileset.as_ref().expect("filtered");
        let (lc, lr) = ts.grid(doc.width, doc.height);
        // Tiled keeps a cell's flips in the top bits of its tile number
        let data: Vec<u64> = ts
            .map_oriented(doc.buffer(frame, l), doc.width, doc.height)
            .into_iter()
            .map(|k| match k {
                Some((k, o)) if k > 0 => {
                    let mut gid = (firstgid + k - 1) as u64;
                    if o & FLIP_H != 0 {
                        gid |= 0x8000_0000;
                    }
                    if o & FLIP_V != 0 {
                        gid |= 0x4000_0000;
                    }
                    if o & FLIP_D != 0 {
                        gid |= 0x2000_0000;
                    }
                    gid
                }
                _ => 0,
            })
            .collect();
        layers.push(json!({
            "type": "tilelayer",
            "id": n + 1,
            "name": info.name,
            "x": 0, "y": 0,
            "width": lc, "height": lr,
            "opacity": info.opacity as f64 / 255.0,
            "visible": info.visible,
            "data": data,
        }));
        let (pixels, width, height) = ts.sheet(SHEET_COLUMNS);
        let name = format!("{stem}-{}.png", slug(&info.name, n));
        let count = ts.tiles.len() - 1;
        tilesets.push(json!({
            "firstgid": firstgid,
            "name": info.name,
            "image": name,
            "imagewidth": width, "imageheight": height,
            "tilewidth": ts.tile_w, "tileheight": ts.tile_h,
            "tilecount": count,
            "columns": width / ts.tile_w,
            "margin": 0, "spacing": 0,
            "wangsets": ts.terrains.iter().map(|t| json!({
                "name": t.name,
                "type": "edge",
                "tile": -1,
                "colors": [{"name": t.name, "color": "#3c9ee6", "tile": -1, "probability": 1}],
                // edges clockwise from the top, corners between: 1 where
                // the edge joins the terrain
                "wangtiles": (0..16u8).filter(|&m| t.tiles[m as usize] != 0).map(|m| {
                    let e = |b: u8| u8::from(m & b != 0);
                    json!({
                        "tileid": t.tiles[m as usize] - 1,
                        "wangid": [e(N), 0, e(E), 0, e(S), 0, e(W), 0],
                    })
                }).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        }));
        sheets.push(SheetFile {
            name,
            pixels,
            width,
            height,
        });
        firstgid += count;
    }
    let map = json!({
        "type": "map",
        "version": "1.10",
        "tiledversion": "1.10.2",
        "orientation": "orthogonal",
        "renderorder": "right-down",
        "infinite": false,
        "width": cols, "height": rows,
        "tilewidth": first.tile_w, "tileheight": first.tile_h,
        "nextlayerid": layers.len() + 1,
        "nextobjectid": 1,
        "layers": layers,
        "tilesets": tilesets,
    });
    (map, sheets)
}

/// A file-name-safe version of a layer name.
fn slug(name: &str, n: usize) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let s = s.trim_matches('-').to_string();
    if s.is_empty() {
        format!("tiles{}", n + 1)
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: Rgba = [255, 0, 0, 255];
    const G: Rgba = [0, 255, 0, 255];
    const O: Rgba = TRANSPARENT;

    /// A 4×2 canvas: two 2×2 cells, both red-on-the-left.
    fn two_cells() -> Document {
        let mut d = Document::new(4, 2);
        d.buffer_mut(0, 0)
            .copy_from_slice(&[R, O, R, O, R, O, R, O]);
        d
    }

    #[test]
    fn converting_finds_unique_tiles() {
        let mut d = two_cells();
        assert_eq!(d.make_tilemap(0, 2, 2), 1, "two cells, one tile");
        let ts = d.layers[0].tileset.as_ref().unwrap();
        assert_eq!(ts.tiles.len(), 2);
        assert_eq!(ts.map(d.buffer(0, 0), 4, 2), vec![Some(1), Some(1)]);
        // an odd-sized canvas: partial cells are padded with clear
        let mut odd = Document::new(3, 3);
        odd.buffer_mut(0, 0)[8] = G;
        odd.make_tilemap(0, 2, 2);
        let ts = odd.layers[0].tileset.as_ref().unwrap();
        assert_eq!(ts.grid(3, 3), (2, 2));
        assert_eq!(ts.tiles.len(), 2, "the empty tile and the one with green");
    }

    #[test]
    fn editing_a_tile_changes_every_copy() {
        let mut d = two_cells();
        d.make_tilemap(0, 2, 2);
        let image = d.cel(0, 0).image;
        let before = d.buffer(0, 0).to_vec();
        d.buffer_mut(0, 0)[1] = G; // top-right of the first cell
        d.edit_tiles_everywhere(0, image, &before);
        assert_eq!(d.buffer(0, 0)[3], G, "the second cell follows");
        let ts = d.layers[0].tileset.as_ref().unwrap();
        assert_eq!(ts.tiles[1], vec![R, G, R, O]);
        assert_eq!(ts.tiles.len(), 2);
    }

    #[test]
    fn copies_in_other_frames_follow_too() {
        let mut d = two_cells();
        d.duplicate_frame(0);
        d.make_tilemap(0, 2, 2);
        let before = d.buffer(0, 0).to_vec();
        d.buffer_mut(0, 0)[2] = G; // the second cell's top-left
        d.edit_tiles_everywhere(0, d.cel(0, 0).image, &before);
        assert_eq!(d.buffer(0, 0)[0], G, "the first cell shows the same tile");
        assert_eq!(d.buffer(1, 0)[0], G, "frame 2's own image changed too");
        assert_eq!(d.buffer(1, 0)[6], R, "the rest of the tile is unchanged");
    }

    #[test]
    fn drawing_on_an_empty_cell_makes_a_new_tile() {
        let mut d = Document::new(4, 2);
        d.make_tilemap(0, 2, 2);
        let image = d.cel(0, 0).image;
        let before = d.buffer(0, 0).to_vec();
        d.buffer_mut(0, 0)[0] = R;
        d.edit_tiles_everywhere(0, image, &before);
        assert_eq!(d.buffer(0, 0)[2], O, "the other empty cell stays empty");
        assert_eq!(d.absorb_tiles(0), 1);
        let ts = d.layers[0].tileset.as_ref().unwrap();
        assert_eq!(ts.map(d.buffer(0, 0), 4, 2), vec![Some(1), Some(0)]);
    }

    #[test]
    fn tileset_sheet_skips_the_empty_tile() {
        let mut ts = Tileset::new(1, 1);
        ts.tiles.extend([vec![R], vec![G], vec![R]]);
        let (px, w, h) = ts.sheet(2);
        assert_eq!((w, h), (2, 2));
        assert_eq!(px, vec![R, G, R, O]);
    }

    #[test]
    fn tiled_export_numbers_tiles_across_tilesets() {
        let mut d = two_cells();
        d.layers[0].name = "Ground Layer".into();
        d.make_tilemap(0, 2, 2);
        d.add_layer(1, "Props");
        d.buffer_mut(0, 1)[2] = G; // second cell
        d.make_tilemap(1, 2, 2);
        let (map, sheets) = tiled_map(&d, 0, "level");
        assert_eq!(map["width"], 2);
        assert_eq!(map["layers"][0]["data"], serde_json::json!([1, 1]));
        // the props tileset's numbers start after the ground's one tile
        assert_eq!(map["tilesets"][1]["firstgid"], 2);
        assert_eq!(map["layers"][1]["data"], serde_json::json!([0, 2]));
        assert_eq!(sheets[0].name, "level-ground-layer.png");
        assert_eq!((sheets[1].width, sheets[1].height), (2, 2));
        assert_eq!(map["tilesets"][0]["image"], "level-ground-layer.png");
    }
}
