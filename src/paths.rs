//! Tools drawn over several clicks: the polygon and the curve. Between
//! clicks the drawing waits in `App::path_draft`; Enter (or the last
//! click) finishes it, Escape abandons it.

use crate::app::App;
use crate::document::Rgba;
use crate::edit::{constrain_line, Gesture};
use crate::raster;
use crate::raster::Point;
use crate::tools::Tool;
use eframe::egui::Modifiers;

/// A polygon or curve being drawn.
#[derive(Clone, Debug)]
pub struct PathDraft {
    pub tool: Tool,
    /// The layer before the drawing started.
    pub before: Vec<Rgba>,
    pub colour: Rgba,
    pub frame: usize,
    pub layer: usize,
    /// Polygon: the corners. Curve: start, control 1, control 2, end.
    pub points: Vec<Point>,
    /// Curve: 0 placing the end, 1 bending (both controls), 2 the second
    /// control. Polygon: unused.
    pub stage: u8,
}

/// The pixels along a cubic Bézier curve, each step joined to the last.
pub fn bezier(p: [Point; 4]) -> Vec<Point> {
    let f = |p: Point| (p.0 as f32, p.1 as f32);
    let [a, b, c, d] = p.map(f);
    let dist = |p: (f32, f32), q: (f32, f32)| ((p.0 - q.0).abs()).max((p.1 - q.1).abs());
    let steps = ((dist(a, b) + dist(b, c) + dist(c, d)) as usize).max(1) * 2;
    let mut out: Vec<Point> = Vec::new();
    let mut last: Option<Point> = None;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let u = 1.0 - t;
        let (w0, w1, w2, w3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        let x = w0 * a.0 + w1 * b.0 + w2 * c.0 + w3 * d.0;
        let y = w0 * a.1 + w1 * b.1 + w2 * c.1 + w3 * d.1;
        let q = (x.round() as i32, y.round() as i32);
        match last {
            Some(l) if l == q => {}
            Some(l) => out.extend(raster::line(l, q).into_iter().skip(1)),
            None => out.push(q),
        }
        last = Some(q);
    }
    out
}

impl App {
    /// Draw `d` on its layer from scratch. A finished polygon closes.
    fn render_path(&mut self, d: &PathDraft, finished: bool) {
        let (frame, layer) = (self.frame, self.layer);
        self.doc.buffer_mut(frame, layer).copy_from_slice(&d.before);
        self.dirty = true;
        let (w, h) = (self.doc.width, self.doc.height);
        match d.tool {
            Tool::Curve => {
                let p = [d.points[0], d.points[1], d.points[2], d.points[3]];
                for q in bezier(p) {
                    self.plot(q, d.colour, true);
                }
            }
            _ => {
                let filled = self.opts.shape_filled && finished;
                if filled {
                    if let Some(area) = crate::selection::lasso(&d.points, w, h) {
                        for y in area.y..area.y + area.h {
                            for x in area.x..area.x + area.w {
                                if area.contains((x, y)) {
                                    self.plot((x, y), d.colour, false);
                                }
                            }
                        }
                    }
                    return;
                }
                let n = d.points.len();
                let edges = if finished && n >= 3 { n } else { n - 1 };
                if n == 1 {
                    self.plot(d.points[0], d.colour, true);
                }
                for i in 0..edges {
                    for q in raster::line(d.points[i], d.points[(i + 1) % n]) {
                        self.plot(q, d.colour, true);
                    }
                }
            }
        }
    }

    /// A press with the polygon or curve: start one, or carry on with the
    /// one waiting.
    pub fn press_path(&mut self, p: Point, colour: Rgba, before: Vec<Rgba>, mods: Modifiers) {
        let tool = self.tool;
        let carries_on = self
            .path_draft
            .as_ref()
            .is_some_and(|d| d.tool == tool && d.frame == self.frame && d.layer == self.layer);
        let waiting = if carries_on {
            self.path_draft.take()
        } else {
            None
        };
        let mut d = match waiting {
            Some(mut d) => {
                match tool {
                    Tool::Curve => d.stage += 1,
                    _ => {
                        // clicking the first corner closes the polygon
                        let first = d.points[0];
                        let near = (p.0 - first.0).abs() <= 1 && (p.1 - first.1).abs() <= 1;
                        if near && d.points.len() >= 3 {
                            self.render_path(&d, true);
                            self.push_patch(&d.before);
                            self.gesture = Some(Gesture::Idle);
                            return;
                        }
                        d.points.push(p);
                    }
                }
                d
            }
            None => {
                self.finish_path();
                // finishing may have changed the layer: start from it now
                let before = if before.as_slice() == self.layer_buf() {
                    before
                } else {
                    self.layer_buf().to_vec()
                };
                PathDraft {
                    tool,
                    before,
                    colour,
                    frame: self.frame,
                    layer: self.layer,
                    points: if tool == Tool::Curve {
                        vec![p; 4]
                    } else {
                        vec![p]
                    },
                    stage: 0,
                }
            }
        };
        self.place_path_point(&mut d, p, mods);
        self.gesture = Some(Gesture::Path(Box::new(d)));
    }

    /// Move the point being placed to `p`.
    pub fn place_path_point(&mut self, d: &mut PathDraft, p: Point, mods: Modifiers) {
        match d.tool {
            Tool::Curve => match d.stage {
                0 => {
                    let p = if mods.shift {
                        constrain_line(d.points[0], p)
                    } else {
                        p
                    };
                    d.points[3] = p;
                    d.points[1] = d.points[0];
                    d.points[2] = p;
                }
                1 => {
                    d.points[1] = p;
                    d.points[2] = p;
                }
                _ => d.points[2] = p,
            },
            _ => {
                let n = d.points.len();
                let p = if mods.shift && n >= 2 {
                    constrain_line(d.points[n - 2], p)
                } else {
                    p
                };
                d.points[n - 1] = p;
            }
        }
        self.render_path(d, false);
    }

    /// Letting go: the curve's last stage finishes it; otherwise it waits
    /// for the next click.
    pub fn release_path(&mut self, d: PathDraft) {
        if d.tool == Tool::Curve && d.stage >= 2 {
            self.render_path(&d, true);
            self.push_patch(&d.before);
        } else {
            self.path_draft = Some(d);
        }
    }

    /// Finish the waiting polygon or curve, keeping it.
    pub fn finish_path(&mut self) {
        let Some(d) = self.path_draft.take() else {
            return;
        };
        let (frame, layer) = (self.frame, self.layer);
        (self.frame, self.layer) = (d.frame, d.layer);
        if d.layer < self.doc.layers.len() && d.frame < self.doc.frames.len() {
            self.render_path(&d, true);
            self.push_patch(&d.before);
        }
        (self.frame, self.layer) = (frame, layer);
        self.dirty = true;
    }

    /// Abandon the waiting polygon or curve.
    pub fn cancel_path(&mut self) -> bool {
        let Some(d) = self.path_draft.take() else {
            return false;
        };
        if d.layer < self.doc.layers.len() && d.frame < self.doc.frames.len() {
            self.doc
                .buffer_mut(d.frame, d.layer)
                .copy_from_slice(&d.before);
            self.dirty = true;
        }
        true
    }

    /// Finish a waiting path when its tool, frame or layer is left.
    pub fn check_path_draft(&mut self) {
        if let Some(d) = &self.path_draft {
            if d.tool != self.tool || d.frame != self.frame || d.layer != self.layer {
                self.finish_path();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::bezier;
    use crate::app::App;
    use crate::document::Document;
    use crate::tools::Tool;
    use eframe::egui::Modifiers;

    fn click(a: &mut App, p: (i32, i32)) {
        a.press(p, false, Modifiers::NONE);
        a.release();
    }

    #[test]
    fn bezier_joins_up() {
        let pts = bezier([(0, 0), (0, 10), (10, 10), (10, 0)]);
        assert_eq!(pts[0], (0, 0));
        assert_eq!(*pts.last().unwrap(), (10, 0));
        for w in pts.windows(2) {
            assert!((w[0].0 - w[1].0).abs() <= 1 && (w[0].1 - w[1].1).abs() <= 1);
        }
        assert!(
            pts.iter().all(|p| p.1 <= 8),
            "bends toward the controls, not past them"
        );
    }

    #[test]
    fn polygon_closes_on_its_first_corner() {
        let mut a = App::with_document(Document::new(10, 10));
        a.set_tool(Tool::Polygon);
        for p in [(1, 1), (8, 1), (8, 8), (1, 1)] {
            click(&mut a, p);
        }
        assert!(a.path_draft.is_none() && a.history.can_undo());
        let buf = a.doc.buffer(0, 0);
        assert_ne!(
            buf[4 * 10 + 4][3],
            0,
            "the closing edge from (8,8) back to (1,1)"
        );
        assert_ne!(buf[10 + 4][3], 0);
        assert_eq!(buf[8 * 10 + 4][3], 0);
        a.undo();
        assert!(a.doc.buffer(0, 0).iter().all(|c| c[3] == 0));
    }

    #[test]
    fn filled_polygon_and_enter() {
        let mut a = App::with_document(Document::new(10, 10));
        a.set_tool(Tool::Polygon);
        a.opts.shape_filled = true;
        for p in [(0, 0), (9, 0), (9, 9), (0, 9)] {
            click(&mut a, p);
        }
        assert!(a.path_draft.is_some(), "waits for more corners");
        a.finish_path();
        assert!(a.doc.buffer(0, 0).iter().all(|c| c[3] != 0));
    }

    #[test]
    fn curve_in_three_drags_and_escape() {
        let mut a = App::with_document(Document::new(20, 20));
        a.set_tool(Tool::Curve);
        a.press((2, 10), false, Modifiers::NONE);
        a.drag((17, 10), Modifiers::NONE);
        a.release();
        assert!(a.path_draft.is_some());
        a.press((10, 2), false, Modifiers::NONE);
        a.release();
        a.press((10, 2), false, Modifiers::NONE);
        a.release();
        assert!(a.path_draft.is_none() && a.history.can_undo());
        assert_eq!(
            a.doc.buffer(0, 0)[10 * 20 + 10][3],
            0,
            "bent away from the straight line"
        );
        // Escape abandons a waiting curve
        a.press((2, 15), false, Modifiers::NONE);
        a.drag((17, 15), Modifiers::NONE);
        a.release();
        assert!(a.cancel_path());
        assert_eq!(a.doc.buffer(0, 0)[15 * 20 + 10][3], 0);
    }
}
