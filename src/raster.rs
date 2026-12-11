//! Pure rasterisation helpers: lines, rectangles, ellipses and flood fill.
//! Everything works in integer pixel coordinates and returns point lists so
//! callers can apply brushes, mirroring and clipping on top.

pub type Point = (i32, i32);

/// Bresenham line from `a` to `b`, inclusive of both ends.
pub fn line(a: Point, b: Point) -> Vec<Point> {
    // exactly 2:1 (isometric): even steps of two, as pixel art draws them
    let (ddx, ddy) = (b.0 - a.0, b.1 - a.1);
    if ddy != 0 && ddx.abs() == 2 * ddy.abs() {
        let (sx, sy) = (ddx.signum(), ddy.signum());
        return (0..=ddx.abs())
            .map(|i| (a.0 + sx * i, a.1 + sy * (i / 2)))
            .collect();
    }
    if ddx != 0 && ddy.abs() == 2 * ddx.abs() {
        let (sx, sy) = (ddx.signum(), ddy.signum());
        return (0..=ddy.abs())
            .map(|i| (a.0 + sx * (i / 2), a.1 + sy * i))
            .collect();
    }
    let (mut x0, mut y0) = a;
    let (x1, y1) = b;
    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    let mut out = Vec::with_capacity((dx.max(-dy) + 1) as usize);
    loop {
        out.push((x0, y0));
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
    out
}

/// Normalise two corners into (min, max).
pub fn bounds(a: Point, b: Point) -> (Point, Point) {
    ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)))
}

/// Constrain `b` so the box from `a` is square (Shift-drag).
pub fn constrain_square(a: Point, b: Point) -> Point {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let s = dx.abs().max(dy.abs());
    (
        a.0 + s * dx.signum().max_if_zero(),
        a.1 + s * dy.signum().max_if_zero(),
    )
}

trait SignOr {
    fn max_if_zero(self) -> i32;
}
impl SignOr for i32 {
    fn max_if_zero(self) -> i32 {
        if self == 0 {
            1
        } else {
            self
        }
    }
}

/// Rectangle between two corners, outline or filled.
pub fn rect(a: Point, b: Point, filled: bool) -> Vec<Point> {
    let ((x0, y0), (x1, y1)) = bounds(a, b);
    let mut out = Vec::new();
    for y in y0..=y1 {
        for x in x0..=x1 {
            if filled || x == x0 || x == x1 || y == y0 || y == y1 {
                out.push((x, y));
            }
        }
    }
    out
}

/// Ellipse inscribed in the box between two corners, outline or filled.
/// Uses a scanline test against the ellipse equation evaluated at pixel
/// centres, which handles even and odd sizes symmetrically.
pub fn ellipse(a: Point, b: Point, filled: bool) -> Vec<Point> {
    let ((x0, y0), (x1, y1)) = bounds(a, b);
    let cx = (x0 + x1) as f64 / 2.0;
    let cy = (y0 + y1) as f64 / 2.0;
    let rx = (x1 - x0) as f64 / 2.0 + 0.5;
    let ry = (y1 - y0) as f64 / 2.0 + 0.5;
    let inside = |x: i32, y: i32| {
        let nx = (x as f64 - cx) / rx;
        let ny = (y as f64 - cy) / ry;
        nx * nx + ny * ny <= 1.0
    };
    let mut out = Vec::new();
    for y in y0..=y1 {
        for x in x0..=x1 {
            if !inside(x, y) {
                continue;
            }
            let edge =
                !inside(x - 1, y) || !inside(x + 1, y) || !inside(x, y - 1) || !inside(x, y + 1);
            if filled || edge {
                out.push((x, y));
            }
        }
    }
    out
}

/// Square brush stamp of `size` pixels centred on `p`.
pub fn stamp(p: Point, size: u32) -> impl Iterator<Item = Point> {
    let s = size.max(1) as i32;
    let off = (s - 1) / 2;
    (0..s).flat_map(move |dy| (0..s).map(move |dx| (p.0 - off + dx, p.1 - off + dy)))
}

/// The pixels of a brush of `shape` and `size`, as offsets from its
/// centre (the pixel under the pointer).
pub fn brush_offsets(shape: crate::tools::BrushShape, size: u32, angle: i32) -> Vec<Point> {
    use crate::tools::BrushShape;
    let s = size.max(1) as i32;
    let off = (s - 1) / 2;
    match shape {
        BrushShape::Square => stamp((0, 0), size).collect(),
        BrushShape::Circle => {
            let r = s as f32 / 2.0;
            let mut out = Vec::new();
            for y in 0..s {
                for x in 0..s {
                    let (dx, dy) = (x as f32 + 0.5 - r, y as f32 + 0.5 - r);
                    // a little give, so small circles aren't diamonds
                    if dx * dx + dy * dy <= r * r + r * 0.4 {
                        out.push((x - off, y - off));
                    }
                }
            }
            out
        }
        BrushShape::Line => {
            let a = (angle as f32).to_radians();
            // `size` pixels long whatever the angle: a 45° nib of 5 covers
            // 5 pixels, as a flat one does
            let half = (s - 1) as f32 / 2.0 / a.cos().abs().max(a.sin().abs());
            let (cx, cy) = (a.cos() * half, -a.sin() * half);
            line(
                (-cx.round() as i32, -cy.round() as i32),
                (cx.round() as i32, cy.round() as i32),
            )
        }
    }
}

/// Squared per-channel distance used for fill tolerance (0..=255 scale).
pub fn close(a: [u8; 4], b: [u8; 4], tolerance: u8) -> bool {
    a.iter()
        .zip(b.iter())
        .all(|(x, y)| x.abs_diff(*y) <= tolerance)
}

/// Flood fill on a `width`×`height` RGBA buffer starting at `start`.
/// Returns the indices that should be painted. `contiguous = false` selects
/// every matching pixel in the buffer.
pub fn flood_fill(
    pixels: &[[u8; 4]],
    width: u32,
    height: u32,
    start: Point,
    tolerance: u8,
    contiguous: bool,
) -> Vec<usize> {
    let (w, h) = (width as i32, height as i32);
    if start.0 < 0 || start.1 < 0 || start.0 >= w || start.1 >= h {
        return Vec::new();
    }
    let target = pixels[(start.1 * w + start.0) as usize];
    if !contiguous {
        return pixels
            .iter()
            .enumerate()
            .filter(|(_, p)| close(**p, target, tolerance))
            .map(|(i, _)| i)
            .collect();
    }
    let mut seen = vec![false; pixels.len()];
    let mut out = Vec::new();
    let mut stack = vec![start];
    while let Some((x, y)) = stack.pop() {
        if x < 0 || y < 0 || x >= w || y >= h {
            continue;
        }
        let i = (y * w + x) as usize;
        if seen[i] || !close(pixels[i], target, tolerance) {
            continue;
        }
        seen[i] = true;
        out.push(i);
        stack.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_includes_endpoints_and_is_connected() {
        let pts = line((0, 0), (5, 2));
        assert_eq!(pts.first(), Some(&(0, 0)));
        assert_eq!(pts.last(), Some(&(5, 2)));
        assert_eq!(pts.len(), 6);
        for w in pts.windows(2) {
            assert!((w[0].0 - w[1].0).abs() <= 1 && (w[0].1 - w[1].1).abs() <= 1);
        }
    }

    #[test]
    fn line_single_point_and_reverse() {
        assert_eq!(line((3, 3), (3, 3)), vec![(3, 3)]);
        assert_eq!(line((4, 0), (0, 0)).len(), 5);
    }

    #[test]
    fn rect_outline_vs_filled() {
        assert_eq!(rect((0, 0), (3, 3), true).len(), 16);
        assert_eq!(rect((3, 3), (0, 0), false).len(), 12);
    }

    #[test]
    fn two_to_one_lines_step_evenly() {
        assert_eq!(
            line((0, 0), (4, 2)),
            vec![(0, 0), (1, 0), (2, 1), (3, 1), (4, 2)]
        );
        assert_eq!(
            line((0, 0), (-2, 4)),
            vec![(0, 0), (0, 1), (-1, 2), (-1, 3), (-2, 4)]
        );
        // anything else is still Bresenham
        assert_eq!(line((0, 0), (3, 1)).len(), 4);
    }

    #[test]
    fn constrain_square_keeps_direction() {
        assert_eq!(constrain_square((0, 0), (5, -2)), (5, -5));
        assert_eq!(constrain_square((0, 0), (0, 3)), (3, 3));
    }

    #[test]
    fn ellipse_is_symmetric_and_outline_subset_of_filled() {
        let filled = ellipse((0, 0), (9, 5), true);
        let outline = ellipse((0, 0), (9, 5), false);
        assert!(outline.iter().all(|p| filled.contains(p)));
        for &(x, y) in &filled {
            assert!(filled.contains(&(9 - x, y)));
            assert!(filled.contains(&(x, 5 - y)));
        }
        assert!(ellipse((2, 2), (2, 2), false).contains(&(2, 2)));
    }

    #[test]
    fn stamp_sizes() {
        assert_eq!(stamp((5, 5), 1).collect::<Vec<_>>(), vec![(5, 5)]);
        assert_eq!(stamp((5, 5), 3).count(), 9);
        assert!(stamp((5, 5), 3).any(|p| p == (4, 4)));
    }

    #[test]
    fn flood_fill_contiguous_vs_global() {
        let a = [0, 0, 0, 255];
        let b = [255, 255, 255, 255];
        // 3x3 with a wall down the middle column
        let px = vec![a, b, a, a, b, a, a, b, a];
        let fill = flood_fill(&px, 3, 3, (0, 0), 0, true);
        assert_eq!(fill.len(), 3);
        let all = flood_fill(&px, 3, 3, (0, 0), 0, false);
        assert_eq!(all.len(), 6);
        assert!(flood_fill(&px, 3, 3, (9, 9), 0, true).is_empty());
    }

    #[test]
    fn flood_fill_tolerance() {
        let px = vec![[10, 10, 10, 255], [14, 14, 14, 255], [200, 0, 0, 255]];
        assert_eq!(flood_fill(&px, 3, 1, (0, 0), 3, true).len(), 1);
        assert_eq!(flood_fill(&px, 3, 1, (0, 0), 4, true).len(), 2);
    }
}
