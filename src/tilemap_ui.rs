//! Working with tilemap layers in the editor: placing and picking tiles,
//! the tileset panel, and the tilemap menu commands.

use crate::i18n::tr;
use eframe::egui::{self, Color32, RichText, TextureOptions, Ui, Vec2};

use crate::app::App;
use crate::document::Rgba;
use crate::history::Edit;
use crate::raster::Point;
use crate::tilemap::{TileEdit, Tileset};

impl App {
    /// The current layer's tileset, if it's a tilemap layer.
    pub fn tileset(&self) -> Option<&Tileset> {
        self.doc.layers[self.layer].tileset.as_ref()
    }

    /// Drawing places whole tiles (rather than pixels) right now.
    pub fn tile_mode(&self) -> bool {
        self.opts.tile_mode && self.tileset().is_some()
    }

    /// Put tile `tile` in the cell under `p`.
    pub fn place_tile(&mut self, p: Point, tile: usize) {
        if let Some(t) = self.active_terrain() {
            return self.paint_terrain(p, t, tile == 0);
        }
        let (w, h) = (self.doc.width, self.doc.height);
        let p = self.tiled.wrap(p, w, h);
        let Some(ts) = self.tileset() else {
            return;
        };
        if !self.doc.in_bounds(p.0, p.1) {
            return;
        }
        let Some(px) = ts.tiles.get(tile).map(|t| ts.orient(t, self.tile_orient)) else {
            return;
        };
        let geo = Tileset::new(ts.tile_w, ts.tile_h);
        let cell = geo.cell_at(p.0, p.1);
        let (frame, layer) = (self.frame, self.layer);
        let buf = self.doc.buffer_mut(frame, layer);
        if geo.read_cell(buf, w, h, cell) == px {
            return;
        }
        geo.write_cell(buf, w, h, cell, &px);
        let (x0, y0) = (cell.0 * geo.tile_w, cell.1 * geo.tile_h);
        let x1 = (x0 + geo.tile_w).min(w) - 1;
        let y1 = (y0 + geo.tile_h).min(h) - 1;
        self.damage_px((x0 as i32, y0 as i32));
        self.damage_px((x1 as i32, y1 as i32));
    }

    /// The eyedropper in tile mode: pick the tile under `p`, and how it's
    /// turned.
    pub fn pick_tile(&mut self, p: Point) {
        let (w, h) = (self.doc.width, self.doc.height);
        let p = self.tiled.wrap(p, w, h);
        let Some(ts) = self.tileset() else {
            return;
        };
        if !self.doc.in_bounds(p.0, p.1) {
            return;
        }
        if let Some((k, o)) = ts.cell_tile(self.layer_buf(), w, h, ts.cell_at(p.0, p.1)) {
            self.tile = k;
            self.tile_orient = o;
        }
    }

    /// Record a finished change to a tilemap layer (from `before`): fix up
    /// the tiles, then store it as one undo step.
    pub fn push_tile_change(&mut self, before: &[Rgba]) {
        let (frame, layer) = (self.frame, self.layer);
        if self.layer_buf() == before {
            return;
        }
        let mut prior = self.doc.clone();
        prior.buffer_mut(frame, layer).copy_from_slice(before);
        if !self.tile_mode() && self.opts.tile_edit == TileEdit::Everywhere {
            let image = self.doc.cel(frame, layer).image;
            self.doc.edit_tiles_everywhere(layer, image, before);
        }
        self.doc.absorb_tiles(layer);
        self.history
            .name_next(format!("{} (tiles)", self.tool.label()));
        self.history.push(
            Edit::Document {
                before: Box::new(prior),
                after: Box::new(self.doc.clone()),
            },
            &self.doc,
        );
        self.mark_modified();
        self.dirty = true; // other cells (and frames) may have changed too
    }

    /// A new, empty tilemap layer above the current one.
    pub fn new_tilemap_layer(&mut self, tile_w: u32, tile_h: u32) {
        let (at, depth) = self.above_current();
        let n = self.doc.layers.len() + 1;
        self.structural(|d| {
            d.add_layer(at, format!("Tilemap {n}"));
            d.layers[at].depth = depth;
            d.make_tilemap(at, tile_w, tile_h);
        });
        self.layer = at;
        self.tile = 1;
        self.opts.tile_mode = false;
    }

    /// Turn the current layer into a tilemap layer, its tiles cut from
    /// its pixels.
    pub fn convert_to_tilemap(&mut self, tile_w: u32, tile_h: u32) {
        let layer = self.layer;
        if self.doc.layers[layer].group {
            return;
        }
        let mut found = 0;
        self.structural(|d| found = d.make_tilemap(layer, tile_w, tile_h));
        self.tile = 1;
        self.notify(crate::i18n::plural(
            found,
            "Converted to {w}×{h} tiles: {n} different tile",
            "Converted to {w}×{h} tiles: {n} different tiles",
            &[("w", &tile_w), ("h", &tile_h)],
        ));
    }

    /// Back to an ordinary pixel layer (the pixels stay as they are).
    pub fn convert_to_pixels(&mut self) {
        let layer = self.layer;
        self.structural(|d| d.layers[layer].tileset = None);
    }

    /// Drop tiles no cell of the current layer shows.
    pub fn remove_unused_tiles(&mut self) {
        let layer = self.layer;
        let mut removed = 0;
        self.structural(|d| {
            let (w, h) = (d.width, d.height);
            let images = d.layer_images(layer);
            let Some(ts) = d.layers[layer].tileset.as_ref() else {
                return;
            };
            let mut used = vec![false; ts.tiles.len()];
            used[0] = true;
            // terrain tiles are kept for painting with
            for t in &ts.terrains {
                for &k in &t.tiles {
                    used[k] = true;
                }
            }
            for i in images {
                for k in ts.map(&d.images[i], w, h).into_iter().flatten() {
                    used[k] = true;
                }
            }
            let ts = d.layers[layer].tileset.as_mut().expect("checked");
            let before = ts.tiles.len();
            // where each kept tile ends up
            let mut new_index = vec![0; used.len()];
            let mut next = 0;
            for (k, &u) in used.iter().enumerate() {
                if u {
                    new_index[k] = next;
                    next += 1;
                }
            }
            for t in &mut ts.terrains {
                for k in &mut t.tiles {
                    *k = new_index[*k];
                }
            }
            let mut k = 0;
            ts.tiles.retain(|_| {
                k += 1;
                used[k - 1]
            });
            removed = before - ts.tiles.len();
        });
        let n = self.tileset().map_or(1, |t| t.tiles.len());
        self.tile = self.tile.min(n - 1);
        self.notify(crate::i18n::trf(
            "Removed {removed} unused tiles",
            &[("removed", &removed)],
        ));
    }

    /// Write the current frame's tilemaps as a Tiled map plus tileset PNGs.
    pub fn export_tilemap(&mut self) {
        self.commit_floating();
        let Some(path) = crate::platform::FileDialog::new()
            .add_filter("Tiled map (JSON)", &["tmj", "json"])
            .set_file_name(format!("{}.tmj", self.name))
            .save_file()
        else {
            return;
        };
        match export_tiled(&self.doc, self.frame, &path) {
            Ok(n) => self.notify(crate::i18n::trf(
                "Exported {file} and {n} tileset image(s)",
                &[("file", &path.display()), ("n", &n)],
            )),
            Err(e) => self.notify(crate::i18n::trf("Export failed: {error}", &[("error", &e)])),
        }
    }

    /// The tileset section of the side panel.
    pub fn tileset_panel(&mut self, ui: &mut Ui) {
        let Some(ts) = self.tileset() else {
            return;
        };
        let (tw, th, n) = (ts.tile_w, ts.tile_h, ts.tiles.len());
        ui.add_space(10.0);
        ui.heading(tr("Tiles"));
        ui.weak(crate::i18n::plural(
            n - 1,
            "{w}×{h} · {n} tile",
            "{w}×{h} · {n} tiles",
            &[("w", &tw), ("h", &th)],
        ));
        ui.horizontal(|ui| {
            ui.label(tr("Draw"));
            ui.selectable_value(&mut self.opts.tile_mode, false, tr("Pixels"))
                .on_hover_text(tr("Draw inside tiles"));
            ui.selectable_value(&mut self.opts.tile_mode, true, tr("Tiles"))
                .on_hover_text(tr(
                    "Pencil places the chosen tile, eraser clears cells,\neyedropper picks a tile",
                ));
        });
        if !self.opts.tile_mode {
            ui.horizontal(|ui| {
                ui.label(tr("Edits"));
                ui.selectable_value(
                    &mut self.opts.tile_edit,
                    TileEdit::Everywhere,
                    tr("Change every copy"),
                )
                .on_hover_text(tr("Drawing on a tile changes it everywhere it's used"));
                ui.selectable_value(
                    &mut self.opts.tile_edit,
                    TileEdit::NewTile,
                    tr("Make a new tile"),
                )
                .on_hover_text(tr("Drawing on a tile turns that cell into a new tile"));
            });
        }
        self.tile = self.tile.min(n - 1);
        // the tiles, from one texture rebuilt when the tileset changes
        let key = (self.tab_id, self.layer, self.revision, n);
        if self.tiles_tex.as_ref().is_none_or(|(k, _)| *k != key) {
            let ts = self.tileset().expect("checked");
            let (px, w, h) = atlas(ts);
            let bytes: Vec<u8> = px.iter().flatten().copied().collect();
            let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &bytes);
            let tex = ui
                .ctx()
                .load_texture("tileset", img, TextureOptions::NEAREST);
            self.tiles_tex = Some((key, tex));
        }
        let tex = self.tiles_tex.as_ref().expect("just built").1.id();
        let side = (tw.max(th) as f32 * 2.0).clamp(20.0, 36.0);
        let size = Vec2::new(
            side * tw as f32 / tw.max(th) as f32,
            side * th as f32 / tw.max(th) as f32,
        );
        let rows = n.div_ceil(ATLAS_COLUMNS as usize);
        egui::ScrollArea::vertical()
            .id_salt("tiles")
            .max_height(220.0)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(3.0);
                for r in 0..rows {
                    ui.horizontal(|ui| {
                        for c in 0..ATLAS_COLUMNS as usize {
                            let k = r * ATLAS_COLUMNS as usize + c;
                            if k >= n {
                                break;
                            }
                            let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
                            ui.painter().rect_filled(rect, 2.0, Color32::from_gray(52));
                            let cols = ATLAS_COLUMNS as f32;
                            let u = egui::Rect::from_min_size(
                                egui::pos2(c as f32 / cols, r as f32 / rows as f32),
                                egui::vec2(1.0 / cols, 1.0 / rows as f32),
                            );
                            ui.painter().image(tex, rect, u, Color32::WHITE);
                            if k == 0 {
                                ui.painter().text(
                                    rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "0",
                                    egui::FontId::proportional(11.0),
                                    Color32::from_gray(130),
                                );
                            }
                            if k == self.tile {
                                ui.painter().rect_stroke(
                                    rect.expand(1.0),
                                    2.0,
                                    egui::Stroke::new(2.0, Color32::WHITE),
                                    egui::StrokeKind::Outside,
                                );
                            }
                            let tip = if k == 0 {
                                "Tile 0: empty".to_string()
                            } else {
                                format!("Tile {k}")
                            };
                            if resp.on_hover_text(tip).clicked() {
                                self.tile = k;
                                self.opts.tile_mode = true;
                            }
                        }
                    });
                }
            });
        ui.add_space(6.0);
        self.terrain_panel(ui, tex, ATLAS_COLUMNS, rows);
    }
}

const ATLAS_COLUMNS: u32 = 8;

/// Every tile (the empty one first) in a grid, for the panel.
fn atlas(ts: &Tileset) -> (Vec<Rgba>, u32, u32) {
    let n = ts.tiles.len() as u32;
    let rows = n.div_ceil(ATLAS_COLUMNS);
    let (w, h) = (ATLAS_COLUMNS * ts.tile_w, rows * ts.tile_h);
    let mut out = vec![crate::document::TRANSPARENT; (w * h) as usize];
    for (k, tile) in ts.tiles.iter().enumerate() {
        let c = (k as u32 % ATLAS_COLUMNS, k as u32 / ATLAS_COLUMNS);
        ts.write_cell(&mut out, w, h, c, tile);
    }
    (out, w, h)
}

/// Write `path` (a Tiled `.tmj` map) and its tileset images beside it.
/// Returns how many images were written.
pub fn export_tiled(
    doc: &crate::document::Document,
    frame: usize,
    path: &std::path::Path,
) -> Result<usize, String> {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "map".into());
    let dir = path.parent().unwrap_or(std::path::Path::new("."));
    let (map, sheets) = crate::tilemap::tiled_map(doc, frame, &stem);
    if sheets.is_empty() {
        return Err("there are no tilemap layers".into());
    }
    for s in &sheets {
        let bytes: Vec<u8> = s.pixels.iter().flatten().copied().collect();
        image::save_buffer(
            dir.join(&s.name),
            &bytes,
            s.width,
            s.height,
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_vec_pretty(&map).map_err(|e| e.to_string())?;
    crate::io::write_atomic(path, &text)?;
    Ok(sheets.len())
}

/// The New tilemap layer / Convert to tilemap dialog.
pub fn tilemap_ui(
    app: &mut App,
    ui: &mut Ui,
    convert: bool,
    tile_w: &mut u32,
    tile_h: &mut u32,
    enter: bool,
    esc: bool,
) -> crate::dialogs::Choice {
    use crate::dialogs::Choice;
    ui.heading(if convert {
        "Convert to tilemap"
    } else {
        "New tilemap layer"
    });
    ui.add_space(4.0);
    ui.weak(if convert {
        "Cuts this layer into tiles. Identical tiles are stored once, \
         so editing one changes all its copies."
    } else {
        "A layer drawn with tiles. Draw tiles in pixel mode, \
         then place them in tile mode."
    });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label(tr("Tile size"));
        for s in [8u32, 16, 24, 32, 48, 64] {
            if ui
                .selectable_label(*tile_w == s && *tile_h == s, format!("{s}"))
                .clicked()
            {
                (*tile_w, *tile_h) = (s, s);
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label(tr("Width"));
        ui.add(egui::DragValue::new(tile_w).range(1..=256).suffix(" px"));
        ui.label(tr("Height"));
        ui.add(egui::DragValue::new(tile_h).range(1..=256).suffix(" px"));
    });
    let (cols, rows) = Tileset::new(*tile_w, *tile_h).grid(app.doc.width, app.doc.height);
    ui.weak(crate::i18n::trf(
        "A {cols}×{rows} grid of cells on this canvas.",
        &[("cols", &cols), ("rows", &rows)],
    ));
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        let label = if convert { "Convert" } else { "Create" };
        if ui.button(RichText::new(label).strong()).clicked() || enter {
            if convert {
                app.convert_to_tilemap(*tile_w, *tile_h);
            } else {
                app.new_tilemap_layer(*tile_w, *tile_h);
            }
            choice = Choice::Close;
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            choice = Choice::Close;
        }
    });
    choice
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Document, TRANSPARENT};
    use crate::tools::Tool;

    const RED: Rgba = [255, 0, 0, 255];

    fn stroke(a: &mut App, pts: &[Point]) {
        a.press(pts[0], false, egui::Modifiers::NONE);
        for p in &pts[1..] {
            a.drag(*p, egui::Modifiers::NONE);
        }
        a.release();
    }

    #[test]
    fn painting_a_tile_changes_its_copies_and_undoes() {
        let mut a = App::with_document(Document::new(4, 2));
        a.new_tilemap_layer(2, 2);
        // place: draw a tile in pixel mode, then stamp it in tile mode
        a.primary = RED;
        stroke(&mut a, &[(0, 0)]);
        assert_eq!(a.tileset().unwrap().tiles.len(), 2, "a new tile");
        a.opts.tile_mode = true;
        a.tile = 1;
        stroke(&mut a, &[(2, 0)]);
        assert_eq!(a.layer_buf()[2], RED, "the tile was placed in cell 2");
        // edit the first copy in pixel mode: both change
        a.opts.tile_mode = false;
        stroke(&mut a, &[(1, 1)]);
        assert_eq!(a.layer_buf()[7], RED, "the copy followed");
        assert_eq!(a.tileset().unwrap().tiles.len(), 2);
        a.undo();
        assert_eq!(a.layer_buf()[7], TRANSPARENT);
        assert_eq!(a.layer_buf()[5], TRANSPARENT);
        // "make a new tile" leaves the copy alone
        a.opts.tile_edit = TileEdit::NewTile;
        stroke(&mut a, &[(1, 1)]);
        assert_eq!(a.layer_buf()[7], TRANSPARENT);
        assert_eq!(a.tileset().unwrap().tiles.len(), 3);
    }

    #[test]
    fn tile_mode_erases_and_picks() {
        let mut a = App::with_document(Document::new(4, 2));
        a.primary = RED;
        stroke(&mut a, &[(0, 0), (3, 0)]);
        a.convert_to_tilemap(2, 2);
        assert_eq!(
            a.tileset().unwrap().tiles.len(),
            2,
            "both cells are the same tile"
        );
        a.opts.tile_mode = true;
        a.tile = 0;
        a.tool = Tool::Eyedropper;
        stroke(&mut a, &[(3, 1)]);
        assert_eq!(a.tile, 1, "the eyedropper picked tile 1");
        a.tool = Tool::Eraser;
        stroke(&mut a, &[(0, 0)]);
        assert_eq!(&a.layer_buf()[0..2], &[TRANSPARENT, TRANSPARENT]);
        assert_eq!(a.layer_buf()[2], RED, "only that cell");
        a.remove_unused_tiles();
        assert_eq!(a.tileset().unwrap().tiles.len(), 2, "tile 1 is still used");
        a.convert_to_pixels();
        assert!(a.tileset().is_none());
    }

    #[test]
    fn export_writes_map_and_tilesets() {
        let mut d = Document::new(4, 2);
        d.buffer_mut(0, 0)[0] = RED;
        d.make_tilemap(0, 2, 2);
        let dir = std::env::temp_dir().join(format!("pf-tiled-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("level.tmj");
        assert_eq!(export_tiled(&d, 0, &path).unwrap(), 1);
        let map: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(map["layers"][0]["data"], serde_json::json!([1, 0]));
        assert!(dir.join("level-layer-1.png").exists());
        assert!(export_tiled(&Document::new(2, 2), 0, &path).is_err());
    }
}
