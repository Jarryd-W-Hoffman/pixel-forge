//! More of what scripts can do: draw shapes, copy cels, work with
//! selections, tags, slices and tilemap cells, and change layers. The
//! basics (pixels, layers, frames, the palette, colours) are in
//! [`crate::script`].

use rhai::{Array, Dynamic, Engine, EvalAltResult, Map, INT};

use crate::document::{Tag, TAG_COLOURS};
use crate::raster::{self, Point};
use crate::script::{from_int, Sprite};
use crate::selection::Sel;
use crate::slices::{Rect, Slice};

type Res<T> = Result<T, Box<EvalAltResult>>;

impl Sprite {
    /// Paint `points` on the current cel (outside the canvas: ignored).
    fn paint(&mut self, points: impl IntoIterator<Item = Point>, c: INT) -> Res<()> {
        let (f, l) = self.here();
        let (f, l) = self.pixels(f, l)?;
        let mut st = self.0.borrow_mut();
        let (w, h) = (st.doc.width as i32, st.doc.height as i32);
        let c = from_int(c);
        let mut changed = false;
        let buf = st.doc.buffer_mut(f, l);
        for (x, y) in points {
            if x >= 0 && y >= 0 && x < w && y < h {
                let i = (y * w + x) as usize;
                if buf[i] != c {
                    buf[i] = c;
                    changed = true;
                }
            }
        }
        st.changed |= changed;
        Ok(())
    }

    /// The current layer's tileset, or why there isn't one.
    fn tileset(&self) -> Res<crate::tilemap::Tileset> {
        let st = self.0.borrow();
        st.doc.layers[st.layer]
            .tileset
            .clone()
            .ok_or_else(|| format!("layer {} isn't a tilemap layer", st.layer).into())
    }

    fn layer_index(&self, l: INT) -> Res<usize> {
        self.cel(0, l).map(|(_, l)| l)
    }
}

/// Corners of a `w`×`h` box at `(x, y)`, or none if it's empty.
fn corners(x: INT, y: INT, w: INT, h: INT) -> Option<(Point, Point)> {
    (w > 0 && h > 0).then(|| {
        let (x, y) = (x as i32, y as i32);
        ((x, y), (x + w as i32 - 1, y + h as i32 - 1))
    })
}

fn map(pairs: &[(&str, Dynamic)]) -> Dynamic {
    let mut m = Map::new();
    for (k, v) in pairs {
        m.insert((*k).into(), v.clone());
    }
    Dynamic::from_map(m)
}

pub(crate) fn register(e: &mut Engine) {
    // --- drawing, on the current layer and frame -----------------------
    e.register_fn(
        "line",
        |s: &mut Sprite, x0: INT, y0: INT, x1: INT, y1: INT, c: INT| {
            s.paint(
                raster::line((x0 as i32, y0 as i32), (x1 as i32, y1 as i32)),
                c,
            )
        },
    );
    for (name, filled) in [("rect", false), ("fill_rect", true)] {
        e.register_fn(
            name,
            move |s: &mut Sprite, x: INT, y: INT, w: INT, h: INT, c: INT| match corners(x, y, w, h)
            {
                Some((a, b)) => s.paint(raster::rect(a, b, filled), c),
                None => Ok(()),
            },
        );
    }
    for (name, filled) in [("ellipse", false), ("fill_ellipse", true)] {
        e.register_fn(
            name,
            move |s: &mut Sprite, x: INT, y: INT, w: INT, h: INT, c: INT| match corners(x, y, w, h)
            {
                Some((a, b)) => s.paint(raster::ellipse(a, b, filled), c),
                None => Ok(()),
            },
        );
    }
    e.register_fn(
        "flood",
        |s: &mut Sprite, x: INT, y: INT, c: INT| -> Res<()> {
            let (f, l) = s.here();
            let (f, l) = s.pixels(f, l)?;
            let points: Vec<Point> = {
                let st = s.0.borrow();
                let w = st.doc.width;
                raster::flood_fill(
                    st.doc.buffer(f, l),
                    w,
                    st.doc.height,
                    (x as i32, y as i32),
                    0,
                    true,
                )
                .into_iter()
                .map(|i| ((i as u32 % w) as i32, (i as u32 / w) as i32))
                .collect()
            };
            s.paint(points, c)
        },
    );

    // --- cels, frames and layers ----------------------------------------
    e.register_fn(
        "copy_cel",
        |s: &mut Sprite, ff: INT, fl: INT, tf: INT, tl: INT| -> Res<()> {
            let (ff, fl) = s.pixels(ff, fl)?;
            let (tf, tl) = s.pixels(tf, tl)?;
            let mut st = s.0.borrow_mut();
            let src = st.doc.buffer(ff, fl).to_vec();
            let dst = st.doc.buffer_mut(tf, tl);
            if *dst != src {
                *dst = src;
                st.changed = true;
            }
            Ok(())
        },
    );
    e.register_fn("delete_frame", |s: &mut Sprite, f: INT| -> Res<()> {
        let (f, _) = s.cel(f, 0)?;
        let mut st = s.0.borrow_mut();
        if st.doc.frames.len() == 1 {
            return Err("the only frame can't be deleted".into());
        }
        st.doc.remove_frame(f);
        st.frame = st.frame.min(st.doc.frames.len() - 1);
        st.changed = true;
        Ok(())
    });
    e.register_fn("visible", |s: &mut Sprite, l: INT| -> Res<bool> {
        let l = s.layer_index(l)?;
        Ok(s.0.borrow().doc.layers[l].visible)
    });
    e.register_fn(
        "set_visible",
        |s: &mut Sprite, l: INT, on: bool| -> Res<()> {
            let l = s.layer_index(l)?;
            let mut st = s.0.borrow_mut();
            if st.doc.layers[l].visible != on {
                st.doc.layers[l].visible = on;
                st.changed = true;
            }
            Ok(())
        },
    );
    e.register_fn("opacity", |s: &mut Sprite, l: INT| -> Res<INT> {
        let l = s.layer_index(l)?;
        Ok(s.0.borrow().doc.layers[l].opacity as INT)
    });
    e.register_fn("set_opacity", |s: &mut Sprite, l: INT, o: INT| -> Res<()> {
        let l = s.layer_index(l)?;
        let mut st = s.0.borrow_mut();
        let o = o.clamp(0, 255) as u8;
        if st.doc.layers[l].opacity != o {
            st.doc.layers[l].opacity = o;
            st.changed = true;
        }
        Ok(())
    });

    // --- the selection ---------------------------------------------------
    e.register_get("selection", |s: &mut Sprite| -> Dynamic {
        match &s.0.borrow().selection {
            Some(sel) => map(&[
                ("x", Dynamic::from_int(sel.x as INT)),
                ("y", Dynamic::from_int(sel.y as INT)),
                ("w", Dynamic::from_int(sel.w as INT)),
                ("h", Dynamic::from_int(sel.h as INT)),
            ]),
            None => Dynamic::UNIT,
        }
    });
    e.register_fn(
        "select",
        |s: &mut Sprite, x: INT, y: INT, w: INT, h: INT| {
            let mut st = s.0.borrow_mut();
            let (dw, dh) = (st.doc.width, st.doc.height);
            st.selection = corners(x, y, w, h).and_then(|(a, b)| Sel::from_corners(a, b, dw, dh));
            st.selection_changed = true;
        },
    );
    e.register_fn("select_all", |s: &mut Sprite| {
        let mut st = s.0.borrow_mut();
        st.selection = Some(Sel::all(&st.doc));
        st.selection_changed = true;
    });
    e.register_fn("deselect", |s: &mut Sprite| {
        let mut st = s.0.borrow_mut();
        st.selection = None;
        st.selection_changed = true;
    });

    // --- tags --------------------------------------------------------------
    e.register_get("tags", |s: &mut Sprite| -> Array {
        s.0.borrow()
            .doc
            .tags
            .iter()
            .map(|t| {
                map(&[
                    ("name", Dynamic::from(t.name.clone())),
                    ("from", Dynamic::from_int(t.from as INT)),
                    ("to", Dynamic::from_int(t.to as INT)),
                ])
            })
            .collect()
    });
    e.register_fn(
        "add_tag",
        |s: &mut Sprite, name: &str, from: INT, to: INT| -> Res<INT> {
            let (from, _) = s.cel(from, 0)?;
            let (to, _) = s.cel(to, 0)?;
            if from > to {
                return Err(
                    format!("a tag can't end (frame {to}) before it starts ({from})").into(),
                );
            }
            let mut st = s.0.borrow_mut();
            let colour = TAG_COLOURS[st.doc.tags.len() % TAG_COLOURS.len()];
            st.doc.tags.push(Tag {
                name: name.to_string(),
                from,
                to,
                direction: Default::default(),
                colour,
                repeat: 0,
            });
            st.changed = true;
            Ok(st.doc.tags.len() as INT - 1)
        },
    );

    // --- slices ------------------------------------------------------------
    e.register_get("slices", |s: &mut Sprite| -> Array {
        s.0.borrow()
            .doc
            .slices
            .iter()
            .map(|sl| {
                let b = sl.bounds;
                map(&[
                    ("name", Dynamic::from(sl.name.clone())),
                    ("x", Dynamic::from_int(b.x as INT)),
                    ("y", Dynamic::from_int(b.y as INT)),
                    ("w", Dynamic::from_int(b.w as INT)),
                    ("h", Dynamic::from_int(b.h as INT)),
                ])
            })
            .collect()
    });
    e.register_fn(
        "add_slice",
        |s: &mut Sprite, name: &str, x: INT, y: INT, w: INT, h: INT| -> Res<INT> {
            if w < 1 || h < 1 {
                return Err("a slice is at least 1×1".into());
            }
            let mut st = s.0.borrow_mut();
            let colour = st.doc.next_slice_colour();
            let bounds = Rect::new(x as i32, y as i32, w as u32, h as u32);
            st.doc.slices.push(Slice::new(name, bounds, colour));
            st.changed = true;
            Ok(st.doc.slices.len() as INT - 1)
        },
    );

    // --- tilemaps ----------------------------------------------------------
    e.register_fn("is_tilemap", |s: &mut Sprite, l: INT| -> Res<bool> {
        let l = s.layer_index(l)?;
        Ok(s.0.borrow().doc.layers[l].tileset.is_some())
    });
    e.register_get("tile_width", |s: &mut Sprite| -> Res<INT> {
        Ok(s.tileset()?.tile_w as INT)
    });
    e.register_get("tile_height", |s: &mut Sprite| -> Res<INT> {
        Ok(s.tileset()?.tile_h as INT)
    });
    e.register_get("tile_count", |s: &mut Sprite| -> Res<INT> {
        Ok(s.tileset()?.tiles.len() as INT)
    });
    e.register_fn("tile", |s: &mut Sprite, col: INT, row: INT| -> Res<INT> {
        let ts = s.tileset()?;
        let st = s.0.borrow();
        let (w, h) = (st.doc.width, st.doc.height);
        let (cols, rows) = ts.grid(w, h);
        if !(0..cols as INT).contains(&col) || !(0..rows as INT).contains(&row) {
            return Ok(-1);
        }
        let img = st.doc.buffer(st.frame, st.layer);
        Ok(ts
            .cell_tile(img, w, h, (col as u32, row as u32))
            .map_or(-1, |(k, _)| k as INT))
    });
    e.register_fn(
        "set_tile",
        |s: &mut Sprite, col: INT, row: INT, tile: INT| -> Res<()> {
            let ts = s.tileset()?;
            let n = ts.tiles.len() as INT;
            if !(0..n).contains(&tile) {
                return Err(format!("there's no tile {tile} (tiles are 0 to {})", n - 1).into());
            }
            let mut st = s.0.borrow_mut();
            let (w, h) = (st.doc.width, st.doc.height);
            let (cols, rows) = ts.grid(w, h);
            if !(0..cols as INT).contains(&col) || !(0..rows as INT).contains(&row) {
                return Ok(());
            }
            let (f, l) = (st.frame, st.layer);
            let buf = st.doc.buffer_mut(f, l);
            let before = buf.clone();
            ts.write_cell(
                buf,
                w,
                h,
                (col as u32, row as u32),
                &ts.tiles[tile as usize],
            );
            if *buf != before {
                st.changed = true;
            }
            Ok(())
        },
    );
}

#[cfg(test)]
mod tests {
    use crate::document::Document;
    use crate::script::{run, run_with, Vars};

    fn ran(src: &str, doc: &Document) -> Document {
        match run(src, doc, 0, 0, None) {
            Ok(o) => o.doc.expect("changed"),
            Err((e, _)) => panic!("{e}"),
        }
    }

    #[test]
    fn shapes_draw_on_the_current_cel() {
        let d = Document::new(8, 8);
        let out = ran(
            "sprite.line(0, 0, 7, 7, rgb(255, 0, 0));
             sprite.fill_rect(0, 6, 2, 2, rgb(0, 255, 0));
             sprite.rect(-3, -3, 2, 2, rgb(0, 0, 255));",
            &d,
        );
        let b = out.buffer(0, 0);
        assert_eq!(b[0], [255, 0, 0, 255]);
        assert_eq!(b[3 * 8 + 3], [255, 0, 0, 255]);
        assert_eq!(b[7 * 8 + 1], [0, 255, 0, 255]);
        assert_eq!(
            b.iter().filter(|p| p[2] == 255).count(),
            0,
            "off canvas: ignored"
        );
        let out = ran(
            "sprite.fill_ellipse(0, 0, 8, 8, rgb(1, 1, 1)); sprite.flood(0, 0, rgb(9, 9, 9));",
            &d,
        );
        let b = out.buffer(0, 0);
        assert_eq!(b[4 * 8 + 4], [1, 1, 1, 255], "inside the ellipse");
        assert_eq!(b[0], [9, 9, 9, 255], "the corner outside it, flooded");
    }

    #[test]
    fn selections_tags_and_slices() {
        let mut d = Document::new(8, 8);
        d.add_frame(1);
        d.add_frame(2);
        let out = run(
            "sprite.select(2, 2, 3, 3);
             print(sprite.selection.w);
             print(sprite.selected(0, 0));
             sprite.add_tag(\"walk\", 0, 2);
             sprite.add_slice(\"hit\", 1, 1, 4, 2);
             print(sprite.tags[0].name + \" \" + sprite.slices[0].w);",
            &d,
            0,
            0,
            None,
        )
        .unwrap_or_else(|(e, _)| panic!("{e}"));
        assert_eq!(out.log, ["3", "false", "walk 4"]);
        let sel = out
            .selection
            .expect("the selection changed")
            .expect("a selection");
        assert_eq!((sel.x, sel.y, sel.w, sel.h), (2, 2, 3, 3));
        let doc = out.doc.unwrap();
        assert_eq!(doc.tags[0].to, 2);
        assert_eq!(doc.slices[0].name, "hit");
        let out = run("sprite.deselect();", &d, 0, 0, None).ok().unwrap();
        assert_eq!(out.selection, Some(None));
        assert!(out.doc.is_none(), "selecting doesn't change the sprite");
        assert!(run("sprite.add_tag(\"x\", 2, 1);", &d, 0, 0, None).is_err());
    }

    #[test]
    fn cels_frames_and_layers() {
        let mut d = Document::new(2, 2);
        d.add_frame(1);
        d.buffer_mut(0, 0)[0] = [5, 5, 5, 255];
        let out = ran(
            "sprite.copy_cel(0, 0, 1, 0);
             sprite.set_opacity(0, 128);
             sprite.set_visible(0, false);",
            &d,
        );
        assert_eq!(out.buffer(1, 0)[0], [5, 5, 5, 255]);
        assert_eq!(out.layers[0].opacity, 128);
        assert!(!out.layers[0].visible);
        assert_eq!(ran("sprite.delete_frame(0);", &d).frames.len(), 1);
        let one = Document::new(2, 2);
        assert!(run("sprite.delete_frame(0);", &one, 0, 0, None).is_err());
    }

    #[test]
    fn tilemap_cells() {
        let mut d = Document::new(8, 4);
        d.make_tilemap(0, 4, 4);
        // a red tile in the first cell, absorbed into the tileset
        for y in 0..4 {
            for x in 0..4 {
                d.buffer_mut(0, 0)[y * 8 + x] = [255, 0, 0, 255];
            }
        }
        d.absorb_tiles(0);
        let out = run_with(
            "print(sprite.tile_width + \" \" + sprite.tile_count);
             print(sprite.tile(0, 0));
             print(sprite.tile(1, 0));
             sprite.set_tile(1, 0, 1);
             print(sprite.tile(1, 0));",
            &d,
            (0, 0),
            None,
            &Vars::default(),
        )
        .unwrap_or_else(|(e, _)| panic!("{e}"));
        assert_eq!(out.log, ["4 2", "1", "0", "1"]);
        assert_eq!(out.doc.unwrap().buffer(0, 0)[4], [255, 0, 0, 255]);
        let plain = Document::new(4, 4);
        let err = run("sprite.tile(0, 0);", &plain, 0, 0, None)
            .err()
            .unwrap()
            .0;
        assert!(err.contains("isn't a tilemap"), "{err}");
    }
}
