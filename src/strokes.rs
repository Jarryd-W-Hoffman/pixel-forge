//! Freehand tools beyond the pencil: spray, blur, jumble and contour.

use crate::app::App;
use crate::document::Rgba;
use crate::edit::Gesture;
use crate::raster;
use crate::raster::Point;

/// A small, fast random number generator (xorshift64*): spray and jumble
/// only need noise, and a seed makes tests repeatable.
pub fn next_random(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *state = x;
    x.wrapping_mul(0x2545_f491_4f6c_dd1d)
}

impl App {
    fn random(&mut self, n: u32) -> i32 {
        (next_random(&mut self.rng) % n.max(1) as u64) as i32
    }

    /// One burst of spray at `p`: `spray_speed` dots in a disc of
    /// `spray_radius`.
    pub fn spray_at(&mut self, p: Point, colour: Rgba) {
        let r = self.opts.spray_radius.max(1) as i32;
        for _ in 0..self.opts.spray_speed {
            // pick a point in the square until it's in the disc
            let (dx, dy) = loop {
                let (dx, dy) = (
                    self.random(2 * r as u32 + 1) - r,
                    self.random(2 * r as u32 + 1) - r,
                );
                if dx * dx + dy * dy <= r * r {
                    break (dx, dy);
                }
            };
            self.plot((p.0 + dx, p.1 + dy), colour, false);
        }
    }

    /// The canvas pixels under the brush at `p` (and its mirrors) that may
    /// change: inside the canvas and the selection, each once.
    pub fn brushed_pixels(&self, p: Point) -> Vec<Point> {
        let (w, h) = (self.doc.width, self.doc.height);
        let mask = self.mask();
        let stamp = self.brush_points();
        let mut out = Vec::new();
        let p = self.tiled.wrap(p, w, h);
        for m in self.opts.mirror.points(p, w, h) {
            for &(o, _) in &stamp {
                let q = self.tiled.wrap((m.0 + o.0, m.1 + o.1), w, h);
                if self.doc.in_bounds(q.0, q.1)
                    && mask.as_ref().is_none_or(|s| s.contains(q))
                    && !out.contains(&q)
                {
                    out.push(q);
                }
            }
        }
        out
    }

    /// Soften the pixels under the brush: each becomes the average of it
    /// and its eight neighbours, weighted by how opaque they are.
    pub fn blur_at(&mut self, p: Point) {
        let pts = self.brushed_pixels(p);
        let (frame, layer) = (self.frame, self.layer);
        let buf = self.doc.buffer(frame, layer);
        let w = self.doc.width as i32;
        let h = self.doc.height as i32;
        let new: Vec<(Point, Rgba)> = pts
            .iter()
            .map(|&(x, y)| {
                let (mut sum, mut alpha, mut n) = ([0u32; 3], 0u32, 0u32);
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let (nx, ny) = (x + dx, y + dy);
                        if nx < 0 || ny < 0 || nx >= w || ny >= h {
                            continue;
                        }
                        let c = buf[(ny * w + nx) as usize];
                        let a = c[3] as u32;
                        for k in 0..3 {
                            sum[k] += c[k] as u32 * a;
                        }
                        alpha += a;
                        n += 1;
                    }
                }
                let avg = |s: u32| (s + alpha / 2).checked_div(alpha).unwrap_or(0) as u8;
                let c = if alpha == 0 {
                    [0, 0, 0, 0]
                } else {
                    [
                        avg(sum[0]),
                        avg(sum[1]),
                        avg(sum[2]),
                        ((alpha + n / 2) / n) as u8,
                    ]
                };
                ((x, y), c)
            })
            .collect();
        for (q, c) in new {
            let i = (q.1 * w + q.0) as usize;
            let buf = self.doc.buffer_mut(frame, layer);
            if buf[i] != c {
                buf[i] = c;
                self.damage_px(q);
            }
        }
    }

    /// Shuffle the pixels under the brush: each swaps with a random
    /// neighbour (also under the brush).
    pub fn jumble_at(&mut self, p: Point) {
        let pts = self.brushed_pixels(p);
        if pts.len() < 2 {
            return;
        }
        let w = self.doc.width as i32;
        let (frame, layer) = (self.frame, self.layer);
        for &q in &pts {
            let (dx, dy) = (self.random(3) - 1, self.random(3) - 1);
            let r = (q.0 + dx, q.1 + dy);
            if r == q || !pts.contains(&r) {
                continue;
            }
            let (i, j) = ((q.1 * w + q.0) as usize, (r.1 * w + r.0) as usize);
            self.doc.buffer_mut(frame, layer).swap(i, j);
            self.damage_px(q);
            self.damage_px(r);
        }
    }

    /// Blur or jumble along the line from `from` to `to`.
    pub fn smudge(&mut self, from: Option<Point>, to: Point, jumble: bool) {
        let pts = match from {
            Some(a) => raster::line(a, to).into_iter().skip(1).collect(),
            None => vec![to],
        };
        for q in pts {
            if jumble {
                self.jumble_at(q);
            } else {
                self.blur_at(q);
            }
        }
    }

    /// Contour: fill the loop the stroke drew, outline included.
    pub fn fill_contour(&mut self, before: &[Rgba], points: &[Point], colour: Rgba) {
        let (frame, layer) = (self.frame, self.layer);
        self.doc.buffer_mut(frame, layer).copy_from_slice(before);
        self.dirty = true;
        let (w, h) = (self.doc.width, self.doc.height);
        if let Some(area) = crate::selection::lasso(points, w, h) {
            for y in area.y..area.y + area.h {
                for x in area.x..area.x + area.w {
                    if area.contains((x, y)) {
                        self.plot((x, y), colour, false);
                    }
                }
            }
        }
    }

    pub fn press_freehand(&mut self, p: Point, colour: Rgba, before: Vec<Rgba>) {
        let tool = self.tool;
        self.gesture = Some(match tool {
            crate::tools::Tool::Spray => {
                self.spray_at(p, colour);
                Gesture::Spray { before, colour }
            }
            crate::tools::Tool::Contour => {
                self.plot(p, colour, false);
                Gesture::Contour {
                    before,
                    points: vec![p],
                    colour,
                }
            }
            t => {
                let jumble = t == crate::tools::Tool::Jumble;
                self.smudge(None, p, jumble);
                Gesture::Smudge {
                    before,
                    last: p,
                    jumble,
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::app::App;
    use crate::document::Document;
    use crate::tools::Tool;
    use eframe::egui::Modifiers;

    fn app(w: u32, h: u32, tool: Tool) -> App {
        let mut a = App::with_document(Document::new(w, h));
        a.set_tool(tool);
        a.rng = 0x1234_5678;
        a
    }

    #[test]
    fn spray_scatters_inside_its_radius() {
        let mut a = app(32, 32, Tool::Spray);
        a.opts.spray_radius = 4;
        a.opts.spray_speed = 20;
        a.press((16, 16), false, Modifiers::NONE);
        for _ in 0..5 {
            a.drag((16, 16), Modifiers::NONE);
        }
        a.release();
        let painted: Vec<(i32, i32)> = (0..32 * 32)
            .filter(|&i| a.doc.buffer(0, 0)[i][3] != 0)
            .map(|i| ((i % 32) as i32, (i / 32) as i32))
            .collect();
        assert!(painted.len() > 10, "{}", painted.len());
        assert!(painted
            .iter()
            .all(|p| (p.0 - 16).pow(2) + (p.1 - 16).pow(2) <= 16));
        assert!(a.history.can_undo());
    }

    #[test]
    fn blur_softens_an_edge() {
        let mut a = app(5, 1, Tool::Blur);
        for x in 0..5 {
            a.doc.buffer_mut(0, 0)[x] = if x < 2 {
                [0, 0, 0, 255]
            } else {
                [255, 255, 255, 255]
            };
        }
        a.press((2, 0), false, Modifiers::NONE);
        a.release();
        let c = a.doc.buffer(0, 0)[2];
        assert!(c[0] > 60 && c[0] < 200, "{c:?}");
        assert_eq!(c[3], 255);
        assert_eq!(
            a.doc.buffer(0, 0)[4],
            [255, 255, 255, 255],
            "outside the brush"
        );
    }

    #[test]
    fn jumble_keeps_the_same_pixels() {
        let mut a = app(8, 8, Tool::Jumble);
        a.opts.brush = 5;
        for (i, px) in a.doc.buffer_mut(0, 0).iter_mut().enumerate() {
            *px = [i as u8, 0, 0, 255];
        }
        let mut before: Vec<_> = a.doc.buffer(0, 0).to_vec();
        a.press((4, 4), false, Modifiers::NONE);
        a.drag((5, 4), Modifiers::NONE);
        a.release();
        let mut after = a.doc.buffer(0, 0).to_vec();
        assert_ne!(before, after, "something moved");
        before.sort();
        after.sort();
        assert_eq!(before, after, "only moved, never changed");
    }

    #[test]
    fn contour_fills_the_loop() {
        let mut a = app(10, 10, Tool::Contour);
        a.press((1, 1), false, Modifiers::NONE);
        for p in [(8, 1), (8, 8), (1, 8)] {
            a.drag(p, Modifiers::NONE);
        }
        a.release();
        let filled = a.doc.buffer(0, 0).iter().filter(|c| c[3] != 0).count();
        assert_eq!(filled, 64);
    }
}
