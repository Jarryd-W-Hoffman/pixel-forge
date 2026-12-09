//! Pixel-art transforms: exact quarter turns, RotSprite rotation and
//! scaling, and outlines. All work on a block of pixels (`w × h`, row by
//! row) and return a new block, so they apply equally to a selection or a
//! whole layer.

use crate::document::{Rgba, TRANSPARENT};

/// A block of pixels and its size.
pub type Block = (Vec<Rgba>, i32, i32);

/// Rotate a quarter turn, clockwise or anticlockwise. Exact: no pixel is
/// lost or invented.
pub fn rotate90(px: &[Rgba], w: i32, h: i32, clockwise: bool) -> Block {
    let mut out = vec![TRANSPARENT; px.len()];
    for y in 0..h {
        for x in 0..w {
            // new block is h wide, w tall
            let (nx, ny) = if clockwise {
                (h - 1 - y, x)
            } else {
                (y, w - 1 - x)
            };
            out[(ny * h + nx) as usize] = px[(y * w + x) as usize];
        }
    }
    (out, h, w)
}

/// Scale2x (EPX): doubles the size, but where two neighbouring edges
/// share a colour it fills the corner with it, so diagonals stay smooth
/// instead of turning into staircases.
pub fn scale2x(px: &[Rgba], w: i32, h: i32) -> Block {
    // off the edge counts as clear: sprites sit on a clear background
    let at = |x: i32, y: i32| {
        if x < 0 || y < 0 || x >= w || y >= h {
            TRANSPARENT
        } else {
            px[(y * w + x) as usize]
        }
    };
    let (w2, h2) = (w * 2, h * 2);
    let mut out = vec![TRANSPARENT; (w2 * h2) as usize];
    for y in 0..h {
        for x in 0..w {
            let p = at(x, y);
            let (a, b, c, d) = (at(x, y - 1), at(x + 1, y), at(x - 1, y), at(x, y + 1));
            //   A        1 2
            // C P B  →   3 4
            //   D
            let mut e = [p; 4];
            if c == a && c != d && a != b {
                e[0] = a;
            }
            if a == b && a != c && b != d {
                e[1] = b;
            }
            if d == c && d != b && c != a {
                e[2] = c;
            }
            if b == d && b != a && d != c {
                e[3] = d;
            }
            let (ox, oy) = (x * 2, y * 2);
            out[(oy * w2 + ox) as usize] = e[0];
            out[(oy * w2 + ox + 1) as usize] = e[1];
            out[((oy + 1) * w2 + ox) as usize] = e[2];
            out[((oy + 1) * w2 + ox + 1) as usize] = e[3];
        }
    }
    (out, w2, h2)
}

/// How a rotation or scale picks its pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Resample {
    /// RotSprite: smooth the art 8× with Scale2x first, so rotated lines
    /// stay clean and one pixel wide.
    #[default]
    RotSprite,
    /// Plain nearest neighbour: faster, more jagged.
    Nearest,
}

impl Resample {
    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            Resample::RotSprite => "RotSprite",
            Resample::Nearest => "Nearest neighbour",
        })
    }
}

/// Rotate by `degrees` (clockwise) and scale by `scale`, around the
/// block's centre. The result is just big enough to hold everything.
/// Quarter turns at 100% are done exactly with [`rotate90`].
pub fn rotate_scale(px: &[Rgba], w: i32, h: i32, degrees: f32, scale: f32, how: Resample) -> Block {
    let turns = degrees / 90.0;
    if (scale - 1.0).abs() < 1e-6 && (turns - turns.round()).abs() < 1e-6 {
        let mut b = (px.to_vec(), w, h);
        for _ in 0..(turns.round() as i32).rem_euclid(4) {
            b = rotate90(&b.0, b.1, b.2, true);
        }
        return b;
    }
    // sample from an 8× Scale2x copy (RotSprite) or the original
    let (src, sw, sh, k) = match how {
        Resample::RotSprite => {
            let mut b = (px.to_vec(), w, h);
            for _ in 0..3 {
                b = scale2x(&b.0, b.1, b.2);
            }
            (b.0, b.1, b.2, 8.0)
        }
        Resample::Nearest => (px.to_vec(), w, h, 1.0),
    };
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (fw, fh) = (w as f32 * scale, h as f32 * scale);
    let nw = ((fw * cos.abs() + fh * sin.abs()) - 1e-3).ceil().max(1.0) as i32;
    let nh = ((fw * sin.abs() + fh * cos.abs()) - 1e-3).ceil().max(1.0) as i32;
    let mut out = vec![TRANSPARENT; (nw * nh) as usize];
    for oy in 0..nh {
        for ox in 0..nw {
            // output pixel centre, relative to the output centre
            let (dx, dy) = (
                ox as f32 + 0.5 - nw as f32 / 2.0,
                oy as f32 + 0.5 - nh as f32 / 2.0,
            );
            // undo the rotation, then the scale: a point in source pixels
            let sx = (dx * cos + dy * sin) / scale + w as f32 / 2.0;
            let sy = (-dx * sin + dy * cos) / scale + h as f32 / 2.0;
            let (bx, by) = ((sx * k).floor() as i32, (sy * k).floor() as i32);
            if bx >= 0 && by >= 0 && bx < sw && by < sh {
                out[(oy * nw + ox) as usize] = src[(by * sw + bx) as usize];
            }
        }
    }
    (out, nw, nh)
}

/// Where an outline goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum OutlinePlace {
    /// Around the art, on clear pixels touching it.
    #[default]
    Outside,
    /// On the art's own edge pixels.
    Inside,
}

/// Which neighbours count as touching.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum OutlineShape {
    /// Up, down, left, right: rounded corners.
    #[default]
    Round,
    /// Diagonals too: square corners.
    Square,
}

/// Draw a one-pixel outline in `colour` around (or along the edge of) the
/// non-clear pixels.
pub fn outline(
    px: &[Rgba],
    w: i32,
    h: i32,
    colour: Rgba,
    place: OutlinePlace,
    shape: OutlineShape,
) -> Vec<Rgba> {
    let solid =
        |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && px[(y * w + x) as usize][3] > 0;
    let four = [(0, -1), (1, 0), (0, 1), (-1, 0)];
    let eight = [
        (0, -1),
        (1, 0),
        (0, 1),
        (-1, 0),
        (-1, -1),
        (1, -1),
        (-1, 1),
        (1, 1),
    ];
    let near: &[(i32, i32)] = match shape {
        OutlineShape::Round => &four,
        OutlineShape::Square => &eight,
    };
    let mut out = px.to_vec();
    for y in 0..h {
        for x in 0..w {
            let touches = |want: bool| near.iter().any(|(dx, dy)| solid(x + dx, y + dy) == want);
            let mark = match place {
                OutlinePlace::Outside => !solid(x, y) && touches(true),
                OutlinePlace::Inside => solid(x, y) && touches(false),
            };
            if mark {
                out[(y * w + x) as usize] = colour;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const X: Rgba = [255, 255, 255, 255];
    const O: Rgba = TRANSPARENT;

    fn show(b: &[Rgba], w: i32) -> String {
        b.chunks(w as usize)
            .map(|r| {
                r.iter()
                    .map(|p| if p[3] > 0 { '#' } else { '.' })
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("/")
    }

    #[test]
    fn quarter_turns_are_exact() {
        // an L: 3 wide, 2 tall
        let px = [X, O, O, X, X, X];
        let (cw, w, h) = rotate90(&px, 3, 2, true);
        assert_eq!((w, h), (2, 3));
        assert_eq!(show(&cw, w), "##/#./#.");
        let (back, w2, _) = rotate90(&cw, w, h, false);
        assert_eq!((back, w2), (px.to_vec(), 3));
        let (half, ..) = rotate_scale(&px, 3, 2, 180.0, 1.0, Resample::RotSprite);
        assert_eq!(show(&half, 3), "###/..#");
        let (none, ..) = rotate_scale(&px, 3, 2, -360.0, 1.0, Resample::RotSprite);
        assert_eq!(none, px.to_vec());
    }

    #[test]
    fn scale2x_rounds_diagonals() {
        // a diagonal line: scale2x fills the corners between its steps,
        // where plain doubling would leave a staircase
        let px = [X, O, O, O, X, O, O, O, X];
        let (big, w, h) = scale2x(&px, 3, 3);
        assert_eq!((w, h), (6, 6));
        assert_eq!(show(&big, 6), "##..../###.../.###../..###./...###/....##");
        // a solid block stays solid, except its four outer corners round
        let (block, ..) = scale2x(&[X; 9], 3, 3);
        assert_eq!(block.iter().filter(|p| p[3] > 0).count(), 36 - 4);
        assert_eq!(show(&block, 6), ".####./######/######/######/######/.####.");
    }

    #[test]
    fn rotsprite_keeps_lines_thin() {
        // a horizontal line, 9 long, turned 45°: every row of the result
        // has one run of pixels, no thick clumps
        let mut px = vec![O; 9 * 3];
        for x in 0..9 {
            px[9 + x] = X;
        }
        let (r, w, h) = rotate_scale(&px, 9, 3, 45.0, 1.0, Resample::RotSprite);
        assert!(w >= 8 && h >= 8, "{w}×{h}");
        for row in r.chunks(w as usize) {
            let n = row.iter().filter(|p| p[3] > 0).count();
            assert!(n <= 2, "a row has {n} pixels: {}", show(&r, w));
        }
        let lit = r.iter().filter(|p| p[3] > 0).count();
        assert!((6..=14).contains(&lit), "{lit} pixels: {}", show(&r, w));
    }

    #[test]
    fn scaling_up_and_down() {
        let px = [X, O, O, X];
        let (up, w, h) = rotate_scale(&px, 2, 2, 0.0, 2.0, Resample::Nearest);
        assert_eq!((w, h), (4, 4));
        assert_eq!(show(&up, 4), "##../##../..##/..##");
        let (down, w, h) = rotate_scale(&up, 4, 4, 0.0, 0.5, Resample::Nearest);
        assert_eq!((w, h), (2, 2));
        assert_eq!(down, px.to_vec());
    }

    #[test]
    fn outlines() {
        // a single pixel in a 3×3 block
        let mut px = vec![O; 9];
        px[4] = X;
        let red = [255, 0, 0, 255];
        let round = outline(&px, 3, 3, red, OutlinePlace::Outside, OutlineShape::Round);
        assert_eq!(show(&round, 3), ".#./###/.#.");
        assert_eq!(round[1], red);
        let square = outline(&px, 3, 3, red, OutlinePlace::Outside, OutlineShape::Square);
        assert_eq!(show(&square, 3), "###/###/###");
        // inside: a 3×3 block's edge, not its centre
        let inside = outline(
            &[X; 9],
            3,
            3,
            red,
            OutlinePlace::Inside,
            OutlineShape::Round,
        );
        assert_eq!(inside.iter().filter(|p| **p == red).count(), 8);
        assert_eq!(inside[4], X);
    }
}
