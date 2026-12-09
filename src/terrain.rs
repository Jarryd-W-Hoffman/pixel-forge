//! Auto-tiling. A terrain is a set of up to 16 tiles, one for each way a
//! cell can join its four neighbours. Painting a terrain in tile mode
//! marks cells as that terrain, and each marked cell (and its neighbours)
//! takes the tile that fits.

use crate::i18n::tr;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Ui, Vec2};

use crate::app::App;
use crate::document::Rgba;
use crate::raster::Point;
use crate::tilemap::{self, Terrain, Tileset, E, N, S, W};

/// The neighbours that join a cell, from which ones are the terrain.
pub fn mask_of(above: bool, right: bool, below: bool, left: bool) -> u8 {
    (above as u8 * N) | (right as u8 * E) | (below as u8 * S) | (left as u8 * W)
}

/// Make 16 tiles from `base`: one per mask, each with an `edge` coloured
/// border on the sides that don't join a neighbour. A starting point to
/// draw over.
pub fn generate(ts: &Tileset, base: &[Rgba], edge: Rgba) -> Vec<Vec<Rgba>> {
    let (w, h) = (ts.tile_w as usize, ts.tile_h as usize);
    (0..16u8)
        .map(|m| {
            let mut t = base.to_vec();
            for y in 0..h {
                for x in 0..w {
                    let open = (y == 0 && m & N == 0)
                        || (x == w - 1 && m & E == 0)
                        || (y == h - 1 && m & S == 0)
                        || (x == 0 && m & W == 0);
                    if open && t[y * w + x][3] != 0 {
                        t[y * w + x] = edge;
                    }
                }
            }
            t
        })
        .collect()
}

impl App {
    /// The terrain tile mode paints with, if one is chosen and still there.
    pub fn active_terrain(&self) -> Option<usize> {
        let t = self.terrain?;
        (self.opts.tile_mode && self.tileset().is_some_and(|ts| t < ts.terrains.len())).then_some(t)
    }

    /// Paint terrain `t` into the cell at `p` (or, `erase`, clear it), and
    /// fix up its neighbours so the edges join.
    pub fn paint_terrain(&mut self, p: Point, t: usize, erase: bool) {
        let (w, h) = (self.doc.width, self.doc.height);
        let p = self.tiled.wrap(p, w, h);
        let Some(ts) = self.tileset().cloned() else {
            return;
        };
        if !self.doc.in_bounds(p.0, p.1) {
            return;
        }
        let terrain = ts.terrains[t].clone();
        let Some(any) = terrain.pick(15) else {
            return self.notify(tr(
                "This terrain has no tiles yet: assign some in the Tiles panel",
            ));
        };
        let (cols, rows) = ts.grid(w, h);
        let (frame, layer) = (self.frame, self.layer);
        let c = ts.cell_at(p.0, p.1);
        let is_terrain = |buf: &[Rgba], (x, y): (i64, i64)| {
            x >= 0
                && y >= 0
                && x < cols as i64
                && y < rows as i64
                && ts
                    .cell_tile(buf, w, h, (x as u32, y as u32))
                    .is_some_and(|(k, _)| terrain.contains(k))
        };
        let buf = self.doc.buffer_mut(frame, layer);
        let was = is_terrain(buf, (c.0 as i64, c.1 as i64));
        if was != erase {
            return; // already as wanted
        }
        let first = if erase {
            ts.tiles[0].clone()
        } else {
            ts.tiles[any].clone()
        };
        ts.write_cell(buf, w, h, c, &first);
        let (cx, cy) = (c.0 as i64, c.1 as i64);
        for (x, y) in [
            (cx, cy),
            (cx, cy - 1),
            (cx + 1, cy),
            (cx, cy + 1),
            (cx - 1, cy),
        ] {
            if !is_terrain(buf, (x, y)) {
                continue;
            }
            let m = mask_of(
                is_terrain(buf, (x, y - 1)),
                is_terrain(buf, (x + 1, y)),
                is_terrain(buf, (x, y + 1)),
                is_terrain(buf, (x - 1, y)),
            );
            let k = terrain.pick(m).unwrap_or(any);
            ts.write_cell(buf, w, h, (x as u32, y as u32), &ts.tiles[k]);
        }
        self.dirty = true;
    }

    fn edit_tileset(&mut self, change: impl FnOnce(&mut Tileset)) {
        let l = self.layer;
        self.structural_named(Some("Tileset"), |d| {
            if let Some(ts) = d.layers[l].tileset.as_mut() {
                change(ts);
            }
        });
    }

    /// Add 16 generated edge tiles from the chosen tile, as a new terrain.
    pub fn generate_terrain(&mut self) {
        let Some(ts) = self.tileset() else {
            return;
        };
        if self.tile == 0 {
            return self.notify(tr("Pick a tile to build the terrain from"));
        }
        // a clear border would just cut the tile's edge off
        let edge = if self.secondary[3] == 0 {
            self.primary
        } else {
            self.secondary
        };
        let tiles = generate(ts, &ts.tiles[self.tile], edge);
        let n = ts.terrains.len();
        self.edit_tileset(|ts| {
            let mut terrain = Terrain::new(format!("Terrain {}", n + 1));
            for (m, t) in tiles.into_iter().enumerate() {
                let k = match ts.tiles.iter().position(|x| *x == t) {
                    Some(k) => k,
                    None => {
                        ts.tiles.push(t);
                        ts.tiles.len() - 1
                    }
                };
                terrain.tiles[m] = k;
            }
            ts.terrains.push(terrain);
        });
        self.terrain = Some(n);
        self.opts.tile_mode = true;
        self.notify(tr("Made 16 edge tiles from the chosen tile, bordered where they don't join: draw over them to finish"));
    }

    /// Flip or turn the way tile mode places tiles.
    pub fn turn_tile(&mut self, step: tilemap::Orient) {
        let square = self.tileset().is_some_and(|t| t.tile_w == t.tile_h);
        if step & tilemap::FLIP_D != 0 && !square {
            return self.notify(tr("Only square tiles can be turned a quarter"));
        }
        self.tile_orient = tilemap::then(self.tile_orient, step);
    }

    /// Placement orientation and terrains, in the Tiles panel.
    pub fn terrain_panel(
        &mut self,
        ui: &mut Ui,
        tex: egui::TextureId,
        atlas_cols: u32,
        rows: usize,
    ) {
        let Some(ts) = self.tileset() else {
            return;
        };
        let (flips, square) = (ts.flips, ts.tile_w == ts.tile_h);
        let names: Vec<String> = ts.terrains.iter().map(|t| t.name.clone()).collect();
        let slots = self
            .terrain
            .and_then(|t| ts.terrains.get(t))
            .map(|t| t.tiles);
        ui.horizontal(|ui| {
            ui.label(tr("Place"));
            if ui
                .small_button(tr("Flip H"))
                .on_hover_text(tr("Flip left-right  (Shift+H)"))
                .clicked()
            {
                self.turn_tile(tilemap::FLIP_H);
            }
            if ui
                .small_button(tr("Flip V"))
                .on_hover_text(tr("Flip top-bottom  (Shift+V)"))
                .clicked()
            {
                self.turn_tile(tilemap::FLIP_V);
            }
            if ui
                .add_enabled(square, egui::Button::new(tr("Turn")).small())
                .on_hover_text(tr("Turn a quarter clockwise  (Shift+T)"))
                .clicked()
            {
                self.turn_tile(tilemap::ROTATE);
            }
            if self.tile_orient != 0 && ui.small_button(tr("reset")).clicked() {
                self.tile_orient = 0;
            }
        });
        let mut f = flips;
        if ui
            .checkbox(&mut f, tr("Match flipped tiles"))
            .on_hover_text(tr(
                "A cell showing a tile flipped or turned counts as that tile",
            ))
            .changed()
        {
            self.edit_tileset(|ts| ts.flips = f);
        }

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(tr("Terrain"));
            let shown = self
                .terrain
                .and_then(|t| names.get(t))
                .cloned()
                .unwrap_or("None".into());
            egui::ComboBox::from_id_salt("terrain")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.terrain, None, tr("None: place tiles"));
                    for (i, n) in names.iter().enumerate() {
                        ui.selectable_value(&mut self.terrain, Some(i), n);
                    }
                });
            if ui
                .small_button("+")
                .on_hover_text(tr("New empty terrain"))
                .clicked()
            {
                let n = names.len();
                self.edit_tileset(|ts| {
                    ts.terrains.push(Terrain::new(format!("Terrain {}", n + 1)))
                });
                self.terrain = Some(n);
            }
            if let Some(t) = self.terrain {
                if ui
                    .small_button("−")
                    .on_hover_text(tr("Delete this terrain (its tiles stay)"))
                    .clicked()
                {
                    self.edit_tileset(|ts| {
                        ts.terrains.remove(t);
                    });
                    self.terrain = None;
                }
            }
        });
        if ui
            .button(tr("Make terrain from tile"))
            .on_hover_text(tr("16 copies of the chosen tile, bordered in the secondary colour (or primary, if that's clear) where they don't join"))
            .clicked()
        {
            self.generate_terrain();
        }
        let Some(slots) = slots else {
            return;
        };
        let t = self.terrain.expect("slots come from it");
        ui.weak(tr("Click a slot to give it the chosen tile; right-click to clear it. In tile mode the pencil paints the terrain."));
        let cell = 30.0;
        let mut assign: Option<(usize, usize)> = None;
        for r in 0..4 {
            ui.horizontal(|ui| {
                for c in 0..4 {
                    let m = r * 4 + c;
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::splat(cell), egui::Sense::click());
                    ui.painter().rect_filled(rect, 2.0, Color32::from_gray(45));
                    let k = slots[m];
                    if k != 0 {
                        let cols = atlas_cols as f32;
                        let (ac, ar) = (
                            (k as u32 % atlas_cols) as f32,
                            (k as u32 / atlas_cols) as f32,
                        );
                        let uv = Rect::from_min_size(
                            Pos2::new(ac / cols, ar / rows as f32),
                            Vec2::new(1.0 / cols, 1.0 / rows as f32),
                        );
                        ui.painter()
                            .image(tex, rect.shrink(2.0), uv, Color32::WHITE);
                    }
                    // which sides join: little arms from the centre
                    let ctr = rect.center();
                    let arm = Stroke::new(2.0, Color32::from_rgb(120, 200, 255));
                    ui.painter().circle_filled(ctr, 2.0, arm.color);
                    for (bit, d) in [
                        (N, Vec2::new(0.0, -1.0)),
                        (tilemap::E, Vec2::new(1.0, 0.0)),
                        (S, Vec2::new(0.0, 1.0)),
                        (W, Vec2::new(-1.0, 0.0)),
                    ] {
                        if m as u8 & bit != 0 {
                            ui.painter().line_segment([ctr, ctr + d * cell * 0.5], arm);
                        }
                    }
                    let resp = resp.on_hover_text(crate::i18n::trf(
                        "Joins: {joins}",
                        &[("joins", &(joins(m as u8)))],
                    ));
                    if resp.clicked() && self.tile != 0 {
                        assign = Some((m, self.tile));
                    }
                    if resp.secondary_clicked() {
                        assign = Some((m, 0));
                    }
                }
            });
        }
        if let Some((m, k)) = assign {
            self.edit_tileset(|ts| ts.terrains[t].tiles[m] = k);
        }
    }
}

fn joins(m: u8) -> String {
    let v: Vec<&str> = [(N, "above"), (E, "right"), (S, "below"), (W, "left")]
        .iter()
        .filter(|(b, _)| m & b != 0)
        .map(|(_, s)| *s)
        .collect();
    if v.is_empty() {
        "nothing (an island)".into()
    } else {
        v.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Document;
    use crate::tilemap::{orient, then, FLIP_H, FLIP_V, ROTATE};
    use crate::tools::Tool;
    use eframe::egui::Modifiers;

    const R: Rgba = [255, 0, 0, 255];
    const B: Rgba = [0, 0, 255, 255];
    const C: Rgba = [0, 0, 0, 0];

    #[test]
    fn orientations() {
        let px = vec![R, B, C, C]; // 2×2: top row red, blue
        assert_eq!(orient(&px, 2, 2, FLIP_H), vec![B, R, C, C]);
        assert_eq!(orient(&px, 2, 2, FLIP_V), vec![C, C, R, B]);
        assert_eq!(
            orient(&px, 2, 2, ROTATE),
            vec![C, R, C, B],
            "a quarter turn clockwise"
        );
        let mut o = 0;
        for _ in 0..4 {
            o = then(o, ROTATE);
        }
        assert_eq!(o, 0, "four turns go all the way round");
        assert_eq!(then(FLIP_H, FLIP_H), 0);
    }

    #[test]
    fn flipped_cells_are_the_same_tile_and_edit_together() {
        let mut a = App::with_document(Document::new(4, 2));
        a.new_tilemap_layer(2, 2);
        // a cell, and the same cell mirrored
        let buf = a.doc.buffer_mut(0, a.layer);
        buf[0] = R; // cell (0,0): R at top-left
        buf[3] = R; // cell (1,0): R at top-right
        a.doc.absorb_tiles(a.layer);
        assert_eq!(
            a.tileset().unwrap().tiles.len(),
            2,
            "one tile, shown two ways"
        );
        // draw on the plain one: the mirrored one follows, mirrored
        a.set_tool(Tool::Pencil);
        a.primary = B;
        a.press((1, 1), false, Modifiers::NONE);
        a.release();
        let buf = a.doc.buffer(0, a.layer);
        assert_eq!(buf[4 + 1], B);
        assert_eq!(buf[4 + 2], B, "mirrored copy changed on its other side");
    }

    #[test]
    fn placing_turned_tiles_and_picking_them_back() {
        let mut a = App::with_document(Document::new(4, 2));
        a.new_tilemap_layer(2, 2);
        a.doc.buffer_mut(0, a.layer)[0] = R;
        a.doc.absorb_tiles(a.layer);
        a.opts.tile_mode = true;
        a.set_tool(Tool::Pencil);
        a.tile = 1;
        a.turn_tile(FLIP_H);
        a.press((2, 0), false, Modifiers::NONE);
        a.release();
        assert_eq!(a.doc.buffer(0, a.layer)[3], R, "placed flipped");
        assert_eq!(a.tileset().unwrap().tiles.len(), 2);
        a.tile_orient = 0;
        a.pick_tile((3, 0));
        assert_eq!((a.tile, a.tile_orient), (1, FLIP_H));
    }

    #[test]
    fn picking_falls_back_to_the_closest_tile() {
        let mut t = Terrain::new("t");
        t.tiles[0] = 5;
        t.tiles[(N | S) as usize] = 6;
        assert_eq!(t.pick(N | S), Some(6));
        assert_eq!(t.pick(N), Some(6), "shares the top side");
        assert_eq!(t.pick(E), Some(5));
        assert_eq!(Terrain::new("empty").pick(0), None);
    }

    #[test]
    fn painting_a_terrain_joins_its_edges() {
        let mut a = App::with_document(Document::new(6, 2));
        a.new_tilemap_layer(2, 2);
        a.doc.buffer_mut(0, a.layer)[0] = R;
        a.doc.absorb_tiles(a.layer);
        a.tile = 1;
        a.secondary = B;
        a.generate_terrain();
        let terrain = a.tileset().unwrap().terrains[0].clone();
        assert!(terrain.tiles.iter().all(|&k| k != 0));
        a.set_tool(Tool::Pencil);
        a.press((0, 0), false, Modifiers::NONE);
        a.drag((5, 0), Modifiers::NONE);
        a.release();
        let ts = a.tileset().unwrap().clone();
        let map = ts.map(a.doc.buffer(0, a.layer), 6, 2);
        assert_eq!(
            map,
            vec![
                Some(terrain.tiles[E as usize]),
                Some(terrain.tiles[(E | W) as usize]),
                Some(terrain.tiles[W as usize])
            ]
        );
        // erase the middle: the ends become islands
        a.set_tool(Tool::Eraser);
        a.press((2, 0), false, Modifiers::NONE);
        a.release();
        let map = ts.map(a.doc.buffer(0, a.layer), 6, 2);
        assert_eq!(
            map,
            vec![Some(terrain.tiles[0]), Some(0), Some(terrain.tiles[0])]
        );
        a.undo();
        a.undo();
        let buf = a.doc.buffer(0, a.layer);
        assert_eq!(buf[0], R, "back to the one drawn tile");
        assert!(buf[1..].iter().all(|c| c[3] == 0));
    }

    #[test]
    fn flips_and_terrains_save_and_export() {
        let mut a = App::with_document(Document::new(4, 2));
        a.new_tilemap_layer(2, 2);
        a.doc.buffer_mut(0, a.layer)[0] = R;
        a.doc.buffer_mut(0, a.layer)[3] = R; // the same tile, mirrored
        a.doc.absorb_tiles(a.layer);
        a.tile = 1;
        a.generate_terrain();
        let bytes = crate::io::to_pxf_as(&a.doc, crate::io::PxfLayout::Text).unwrap();
        let back = crate::io::from_pxf(&bytes).unwrap();
        let (ts, before) = (
            back.layers[a.layer].tileset.as_ref().unwrap(),
            a.tileset().unwrap(),
        );
        assert!(ts.flips);
        assert_eq!(ts.terrains, before.terrains);
        assert_eq!(ts.tiles.len(), before.tiles.len());
        let (map, _) = crate::tilemap::tiled_map(&a.doc, 0, "m");
        let layer = map["layers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["type"] == "tilelayer")
            .unwrap();
        let data: Vec<u64> = layer["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap())
            .collect();
        assert_eq!(
            data,
            vec![1, 1 | 0x8000_0000],
            "the mirrored cell has Tiled's flip bit"
        );
        let wang = &map["tilesets"][0]["wangsets"][0];
        assert_eq!(wang["wangtiles"].as_array().unwrap().len(), 16);
    }

    #[test]
    fn generated_tiles_have_borders_where_open() {
        let ts = Tileset::new(3, 3);
        let base = vec![R; 9];
        let tiles = generate(&ts, &base, B);
        assert_eq!(tiles[15], base, "joins everything: no border");
        assert_eq!(tiles[0][4], R, "the middle stays");
        assert_eq!(tiles[(E | S | W) as usize][1], B, "open above");
        assert_eq!(tiles[(E | S | W) as usize][7], R, "closed below");
    }
}
