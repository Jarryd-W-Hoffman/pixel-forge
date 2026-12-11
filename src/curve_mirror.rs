//! Mirroring across a curve you draw: wings either side of a bent body,
//! the two halves of an arch, ripples either side of a winding river.
//!
//! Each point is reflected across the curve where the curve is closest:
//! across the line that touches the curve there. For a straight curve
//! that's an ordinary mirror; for a bent one the reflection bends with
//! it.

use crate::app::App;
use crate::i18n::tr;
use crate::raster::{self, Point};

type V = (f32, f32);

fn sub(a: V, b: V) -> V {
    (a.0 - b.0, a.1 - b.1)
}
fn dot(a: V, b: V) -> f32 {
    a.0 * b.0 + a.1 * b.1
}
fn unit(a: V) -> V {
    let l = dot(a, a).sqrt();
    if l < 1e-6 {
        (0.0, 0.0)
    } else {
        (a.0 / l, a.1 / l)
    }
}

/// The mirror's axis: a smoothed curve, a point about every pixel, with
/// a normal at each point.
#[derive(Clone, Debug, PartialEq)]
pub struct Axis {
    pub pts: Vec<V>,
    normals: Vec<V>,
}

impl Axis {
    /// The axis through the pixels you dragged over: rounded off (Chaikin
    /// corner cutting) and spaced a pixel apart. None for a dot.
    pub fn new(dragged: &[Point]) -> Option<Axis> {
        let mut pts: Vec<V> = dragged
            .iter()
            .map(|p| (p.0 as f32 + 0.5, p.1 as f32 + 0.5))
            .collect();
        pts.dedup();
        if pts.len() < 2 {
            return None;
        }
        // cut corners twice, keeping the ends where they are
        for _ in 0..2 {
            let mut out = vec![pts[0]];
            for w in pts.windows(2) {
                let (a, b) = (w[0], w[1]);
                out.push((a.0 * 0.75 + b.0 * 0.25, a.1 * 0.75 + b.1 * 0.25));
                out.push((a.0 * 0.25 + b.0 * 0.75, a.1 * 0.25 + b.1 * 0.75));
            }
            out.push(*pts.last().expect("two or more"));
            pts = out;
        }
        // a point every pixel along it
        let mut even = vec![pts[0]];
        let mut carry = 0.0;
        for w in pts.windows(2) {
            let d = sub(w[1], w[0]);
            let len = dot(d, d).sqrt();
            let mut t = 1.0 - carry;
            while t <= len {
                even.push((w[0].0 + d.0 * t / len, w[0].1 + d.1 * t / len));
                t += 1.0;
            }
            carry = len - (t - 1.0);
        }
        if even.last() != pts.last() {
            even.push(*pts.last().expect("two or more"));
        }
        if even.len() < 2 {
            return None;
        }
        // each point's normal: across the curve, averaged over its two sides
        let seg: Vec<V> = even
            .windows(2)
            .map(|w| {
                let u = unit(sub(w[1], w[0]));
                (-u.1, u.0)
            })
            .collect();
        let normals = (0..even.len())
            .map(|i| {
                let a = seg[i.saturating_sub(1).min(seg.len() - 1)];
                let b = seg[i.min(seg.len() - 1)];
                unit((a.0 + b.0, a.1 + b.1))
            })
            .collect();
        Some(Axis { pts: even, normals })
    }

    /// `p` reflected across the curve where it's closest. Past the ends,
    /// the curve carries on straight.
    pub fn reflect(&self, p: V) -> V {
        let last = self.pts.len() - 2;
        let mut best = (f32::INFINITY, (0.0, 0.0), (0.0, 0.0));
        for i in 0..=last {
            let (a, b) = (self.pts[i], self.pts[i + 1]);
            let ab = sub(b, a);
            let len2 = dot(ab, ab).max(1e-9);
            let mut t = dot(sub(p, a), ab) / len2;
            // only the end segments reach past the ends
            if i > 0 {
                t = t.max(0.0);
            }
            if i < last {
                t = t.min(1.0);
            }
            let q = (a.0 + ab.0 * t, a.1 + ab.1 * t);
            let d2 = dot(sub(p, q), sub(p, q));
            if d2 < best.0 {
                let (na, nb) = (self.normals[i], self.normals[i + 1]);
                let s = t.clamp(0.0, 1.0);
                let n = unit((na.0 + (nb.0 - na.0) * s, na.1 + (nb.1 - na.1) * s));
                best = (d2, q, n);
            }
        }
        let (_, q, n) = best;
        let d = dot(sub(p, q), n);
        (p.0 - 2.0 * d * n.0, p.1 - 2.0 * d * n.1)
    }

    /// The pixels that make up `p`'s mirror image: those round its
    /// reflection whose own reflection lands on `p`. Sampling backwards
    /// like this leaves no holes where the reflection turns or stretches,
    /// and doesn't double up where it squeezes. It looks as far as the
    /// pixels next to `p` land from its image, plus one (there and back
    /// again don't quite agree across a curve). When nothing samples back
    /// to `p`, the nearest pixel will do.
    pub fn image(&self, p: Point) -> Vec<Point> {
        let m = self.reflect_px(p);
        let f = |q: Point| self.reflect((q.0 as f32 + 0.5, q.1 as f32 + 0.5));
        let c = f(p);
        let reach = [f((p.0 + 1, p.1)), f((p.0, p.1 + 1))]
            .iter()
            .map(|q| ((q.0 - c.0).powi(2) + (q.1 - c.1).powi(2)).sqrt())
            .fold(1.0_f32, f32::max);
        let r = (reach.ceil() as i32 + 1).clamp(1, 5);
        let mut out = Vec::new();
        for dy in -r..=r {
            for dx in -r..=r {
                let n = (m.0 + dx, m.1 + dy);
                if n != p && self.reflect_px(n) == p {
                    out.push(n);
                }
            }
        }
        if out.is_empty() && m != p {
            out.push(m);
        }
        out
    }

    /// The mirror image of pixel `p`.
    pub fn reflect_px(&self, p: Point) -> Point {
        let (x, y) = self.reflect((p.0 as f32 + 0.5, p.1 as f32 + 0.5));
        (x.floor() as i32, y.floor() as i32)
    }
}

impl App {
    /// Where to paint for `p` when mirroring across a curve: `p`, its
    /// image, and, when the stroke has just moved on by a pixel, the
    /// pixels between this image and the last, so a reflection that
    /// stretches the stroke leaves no gaps.
    pub fn curve_targets(&mut self, p: Point) -> Vec<Point> {
        let Some(axis) = self.opts.axis.clone() else {
            return vec![p];
        };
        let m = axis.reflect_px(p);
        let mut out = vec![p];
        out.extend(axis.image(p));
        // a stroke that moved on a pixel, whose image jumped further: join
        // the images up
        if let Some((src, img)) = self.curve_prev {
            let jump = (img.0 - m.0).abs().max((img.1 - m.1).abs());
            if (src.0 - p.0).abs() <= 1
                && (src.1 - p.1).abs() <= 1
                && src != p
                && (2..=12).contains(&jump)
            {
                for q in raster::line(img, m) {
                    if q != p && !out.contains(&q) {
                        out.push(q);
                    }
                }
            }
        }
        self.curve_prev = Some((p, m));
        out
    }

    /// Start drawing the mirror's axis: the next drag on the canvas.
    pub fn draw_axis(&mut self) {
        self.drawing_axis = true;
        self.opts.mirror = crate::tools::Mirror::Curve;
        self.notify(tr("Drag along the canvas to draw the mirror's curve"));
    }

    /// The axis was dragged over these pixels.
    pub fn finish_axis(&mut self, pts: &[Point]) {
        self.drawing_axis = false;
        match Axis::new(pts) {
            Some(a) => self.opts.axis = Some(std::sync::Arc::new(a)),
            None => self.notify(tr("Drag a line, not a dot, to make the mirror's curve")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Document;
    use crate::tools::{Mirror, Tool};
    use eframe::egui::Modifiers;

    fn app() -> App {
        let mut a = App::with_document(Document::new(48, 48));
        a.tool = Tool::Pencil;
        a.primary = [0, 0, 0, 255];
        a
    }

    fn drag(a: &mut App, pts: &[Point]) {
        a.press(pts[0], false, Modifiers::NONE);
        for &p in &pts[1..] {
            a.drag(p, Modifiers::NONE);
        }
        a.release();
    }

    fn painted(a: &App) -> Vec<Point> {
        let w = a.doc.width as i32;
        a.layer_buf()
            .iter()
            .enumerate()
            .filter(|(_, c)| c[3] != 0)
            .map(|(i, _)| (i as i32 % w, i as i32 / w))
            .collect()
    }

    #[test]
    fn a_straight_axis_is_an_ordinary_mirror() {
        // down the middle of a 48-wide canvas, like Mirror X
        let axis = Axis::new(&[(23, 0), (23, 47)]).unwrap();
        // the axis runs through pixel centres at x = 23.5: 23 ↔ 23, 20 ↔ 26
        assert_eq!(axis.reflect_px((20, 10)), (26, 10));
        assert_eq!(axis.reflect_px((26, 30)), (20, 30));
        // past the ends it carries on straight
        assert_eq!(axis.reflect_px((10, 60)), (36, 60));
    }

    #[test]
    fn a_bent_axis_reflects_across_its_curve() {
        // a quarter circle of radius 20 around (4, 4)
        let arc: Vec<Point> = (0..=30)
            .map(|k| {
                let a = std::f32::consts::FRAC_PI_2 * k as f32 / 30.0;
                (
                    (4.0 + 20.0 * a.cos()).round() as i32,
                    (4.0 + 20.0 * a.sin()).round() as i32,
                )
            })
            .collect();
        let axis = Axis::new(&arc).unwrap();
        // a point inside the arc, 6 px in at 45°, lands about 6 px outside
        let c = (4.5, 4.5);
        let dir = std::f32::consts::FRAC_1_SQRT_2;
        let p = (c.0 + 14.0 * dir, c.1 + 14.0 * dir);
        let m = axis.reflect(p);
        let r = ((m.0 - c.0).powi(2) + (m.1 - c.1).powi(2)).sqrt();
        assert!((r - 26.0).abs() < 1.5, "{r}");
        // and back again, to within a pixel or so (a point's closest spot on
        // the curve differs a little from each side)
        let back = axis.reflect(m);
        assert!(
            (back.0 - p.0).abs() < 1.5 && (back.1 - p.1).abs() < 1.5,
            "{back:?}"
        );
    }

    #[test]
    fn drawing_the_axis_then_painting_mirrors_across_it() {
        let mut a = app();
        a.draw_axis();
        drag(&mut a, &[(24, 2), (24, 45)]);
        assert!(!a.drawing_axis && a.opts.axis.is_some());
        assert!(painted(&a).is_empty(), "drawing the axis paints nothing");
        assert_eq!(a.opts.mirror, Mirror::Curve);
        drag(&mut a, &[(20, 10), (20, 20)]);
        let px = painted(&a);
        assert!(px.contains(&(20, 15)) && px.contains(&(28, 15)), "{px:?}");
        assert_eq!(px.len(), 22);
        // one undo step for both
        a.undo();
        assert!(painted(&a).is_empty());
    }

    #[test]
    fn stretched_reflections_have_no_gaps() {
        // a tight arc: strokes inside it come out much longer outside
        let mut a = app();
        a.draw_axis();
        let arc: Vec<Point> = (0..=40)
            .map(|k| {
                let t = std::f32::consts::PI * k as f32 / 40.0;
                (
                    (24.0 - 12.0 * t.cos()) as i32,
                    (30.0 - 12.0 * t.sin()) as i32,
                )
            })
            .collect();
        drag(&mut a, &arc);
        // a short stroke just inside the top of the arc
        drag(&mut a, &[(20, 24), (28, 24)]);
        let px = painted(&a);
        let image: Vec<Point> = px.iter().copied().filter(|p| p.1 < 18).collect();
        assert!(image.len() >= 9, "{image:?}");
        // every pixel of the image touches another: no gaps
        for p in &image {
            assert!(
                image
                    .iter()
                    .any(|q| q != p && (q.0 - p.0).abs() <= 1 && (q.1 - p.1).abs() <= 1),
                "{p:?} is on its own in {image:?}"
            );
        }
    }

    #[test]
    fn filled_shapes_reflect_without_holes() {
        let mut a = app();
        a.draw_axis();
        let arc: Vec<Point> = (0..=40)
            .map(|k| {
                let t = std::f32::consts::PI * k as f32 / 40.0;
                (
                    (24.0 - 16.0 * t.cos()).round() as i32,
                    (36.0 - 16.0 * t.sin()).round() as i32,
                )
            })
            .collect();
        drag(&mut a, &arc);
        a.tool = Tool::Rect;
        a.opts.shape_filled = true;
        // an 7×5 block just inside the top of the arc
        drag(&mut a, &[(21, 24), (27, 28)]);
        let image: Vec<Point> = painted(&a).into_iter().filter(|p| p.1 < 20).collect();
        assert!(image.len() >= 35, "{}", image.len());
        // no holes: every pixel with image pixels left and right, or above
        // and below, is painted too
        let has = |p: Point| image.contains(&p);
        let (x0, x1) = (
            image.iter().map(|p| p.0).min().unwrap(),
            image.iter().map(|p| p.0).max().unwrap(),
        );
        let (y0, y1) = (
            image.iter().map(|p| p.1).min().unwrap(),
            image.iter().map(|p| p.1).max().unwrap(),
        );
        for y in y0..=y1 {
            for x in x0..=x1 {
                let row = (x0..x).any(|l| has((l, y))) && (x + 1..=x1).any(|r| has((r, y)));
                let col = (y0..y).any(|t| has((x, t))) && (y + 1..=y1).any(|b| has((x, b)));
                assert!(has((x, y)) || !(row && col), "hole at {:?}", (x, y));
            }
        }
    }

    #[test]
    fn without_an_axis_curve_mode_paints_once() {
        let mut a = app();
        a.opts.mirror = Mirror::Curve;
        drag(&mut a, &[(5, 5), (9, 5)]);
        assert_eq!(painted(&a).len(), 5);
    }
}
