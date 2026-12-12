//! Smooth upscaling for export: the Scale2x and Scale3x (EPX / AdvMAME)
//! family. They enlarge pixel art and round off diagonal staircases, but
//! unlike hqx or xBR they never invent colours: every pixel of the result
//! is one of the original's, so the palette stays exactly as drawn.

use crate::document::{Document, Rgba, TRANSPARENT};

/// The neighbour of (cx, cy) at (x, y). Off the canvas it counts as the
/// centre pixel itself, so the edge neither cuts corners off nor fills
/// them in (a filled background keeps its corners, a line touching the
/// edge stays clean).
fn edge(px: &[Rgba], w: i32, h: i32) -> impl Fn(i32, i32, i32, i32) -> Rgba + '_ {
    move |cx, cy, x, y| {
        let (x, y) = if x < 0 || y < 0 || x >= w || y >= h {
            (cx, cy)
        } else {
            (x, y)
        };
        px[(y * w + x) as usize]
    }
}

/// Scale2x (EPX / AdvMAME2x): doubles the size, filling a corner where
/// the two edges beside it share a colour.
pub fn scale2x(px: &[Rgba], w: i32, h: i32) -> (Vec<Rgba>, i32, i32) {
    let nb = edge(px, w, h);
    let (w2, h2) = (w * 2, h * 2);
    let mut out = vec![TRANSPARENT; (w2 * h2) as usize];
    for y in 0..h {
        for x in 0..w {
            let at = |nx, ny| nb(x, y, nx, ny);
            let e = at(x, y);
            let (b, d, f, hh) = (at(x, y - 1), at(x - 1, y), at(x + 1, y), at(x, y + 1));
            let mut o = [e; 4];
            if b != hh && d != f {
                o[0] = if d == b { d } else { e };
                o[1] = if b == f { f } else { e };
                o[2] = if d == hh { d } else { e };
                o[3] = if hh == f { f } else { e };
            }
            for (k, &p) in o.iter().enumerate() {
                let (ox, oy) = (x * 2 + k as i32 % 2, y * 2 + k as i32 / 2);
                out[(oy * w2 + ox) as usize] = p;
            }
        }
    }
    (out, w2, h2)
}

/// Scale3x (AdvMAME3x): triples the size, filling corners and edges
/// where neighbouring edges share a colour.
pub fn scale3x(px: &[Rgba], w: i32, h: i32) -> (Vec<Rgba>, i32, i32) {
    let nb = edge(px, w, h);
    let (w3, h3) = (w * 3, h * 3);
    let mut out = vec![TRANSPARENT; (w3 * h3) as usize];
    for y in 0..h {
        for x in 0..w {
            let at = |nx, ny| nb(x, y, nx, ny);
            // A B C
            // D E F
            // G H I
            let (a, b, c) = (at(x - 1, y - 1), at(x, y - 1), at(x + 1, y - 1));
            let (d, e, f) = (at(x - 1, y), at(x, y), at(x + 1, y));
            let (g, hh, i) = (at(x - 1, y + 1), at(x, y + 1), at(x + 1, y + 1));
            let mut o = [e; 9];
            if b != hh && d != f {
                o[0] = if d == b { d } else { e };
                o[1] = if (d == b && e != c) || (b == f && e != a) {
                    b
                } else {
                    e
                };
                o[2] = if b == f { f } else { e };
                o[3] = if (d == b && e != g) || (d == hh && e != a) {
                    d
                } else {
                    e
                };
                o[5] = if (b == f && e != i) || (hh == f && e != c) {
                    f
                } else {
                    e
                };
                o[6] = if d == hh { d } else { e };
                o[7] = if (d == hh && e != i) || (hh == f && e != g) {
                    hh
                } else {
                    e
                };
                o[8] = if hh == f { f } else { e };
            }
            for (k, &p) in o.iter().enumerate() {
                let (ox, oy) = (x * 3 + k as i32 % 3, y * 3 + k as i32 / 3);
                out[(oy * w3 + ox) as usize] = p;
            }
        }
    }
    (out, w3, h3)
}

/// `scale` as (the part made of 2s and 3s, what's left): 12 → (12, 1),
/// 10 → (2, 5), 7 → (1, 7).
pub fn split(scale: u32) -> (u32, u32) {
    let mut smooth = 1;
    let mut rest = scale.max(1);
    for f in [3, 2] {
        while rest.is_multiple_of(f) {
            smooth *= f;
            rest /= f;
        }
    }
    (smooth, rest)
}

/// Smooth-scale one image by a product of 2s and 3s (threes first).
pub fn smooth(px: &[Rgba], w: u32, h: u32, factor: u32) -> (Vec<Rgba>, u32, u32) {
    let (mut px, mut w, mut h) = (px.to_vec(), w as i32, h as i32);
    let mut f = factor.max(1);
    while f.is_multiple_of(3) {
        (px, w, h) = scale3x(&px, w, h);
        f /= 3;
    }
    while f.is_multiple_of(2) {
        (px, w, h) = scale2x(&px, w, h);
        f /= 2;
    }
    (px, w as u32, h as u32)
}

/// A copy of `doc` smooth-scaled for export at `scale`: each frame
/// flattened to one layer and enlarged by the 2s and 3s in `scale`, with
/// tags, timing and slices kept. Returns it and the scale still to apply
/// (plain, by repeating pixels).
pub fn smoothed(doc: &Document, scale: u32) -> (Document, u32) {
    let (factor, rest) = split(scale);
    let (w, h) = (doc.width * factor, doc.height * factor);
    let mut out = Document::new(w, h);
    out.layers[0].name = "Art".into();
    out.frames.clear();
    out.images.clear();
    let frames: Vec<usize> = (0..doc.frames.len()).collect();
    let images = crate::parallel::map(&frames, |f| {
        smooth(&doc.composite(f), doc.width, doc.height, factor).0
    });
    for (f, img) in images.into_iter().enumerate() {
        out.images.push(img.into());
        out.frames.push(crate::document::Frame {
            cels: vec![crate::document::Cel {
                image: f,
                opacity: 255,
                pose: None,
            }],
            delay_ms: doc.frames[f].delay_ms,
        });
    }
    out.tags = doc.tags.clone();
    out.palette = doc.palette.clone();
    out.exports = doc.exports.clone();
    let k = factor as i32;
    out.slices = doc
        .slices
        .iter()
        .map(|s| {
            let mut s = s.clone();
            s.bounds = grow(s.bounds, factor);
            s.centre = s.centre.map(|c| grow(c, factor));
            s.pivot = s.pivot.map(|p| crate::slices::Point {
                x: p.x * k,
                y: p.y * k,
            });
            s
        })
        .collect();
    (out, rest)
}

fn grow(r: crate::slices::Rect, k: u32) -> crate::slices::Rect {
    crate::slices::Rect::new(r.x * k as i32, r.y * k as i32, r.w * k, r.h * k)
}

/// The document to export at `scale`, and the scale still to apply:
/// smoothed when `smooth` is on (and `scale` has a 2 or 3 in it),
/// otherwise the document as it is.
pub fn prepare(doc: &Document, scale: u32, smooth: bool) -> (std::borrow::Cow<'_, Document>, u32) {
    if smooth && split(scale).0 > 1 {
        let (d, rest) = smoothed(doc, scale);
        (std::borrow::Cow::Owned(d), rest)
    } else {
        (std::borrow::Cow::Borrowed(doc), scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: Rgba = [255, 0, 0, 255];
    const C: Rgba = TRANSPARENT;

    fn rows(px: &[Rgba], w: i32) -> Vec<String> {
        px.chunks(w as usize)
            .map(|r| r.iter().map(|p| if *p == R { '#' } else { '.' }).collect())
            .collect()
    }

    #[test]
    fn scale3x_rounds_a_diagonal() {
        // a diagonal line across a clear 4×4
        let mut src = [C; 16];
        for i in 0..4 {
            src[i * 4 + i] = R;
        }
        let (px, w, h) = scale3x(&src, 4, 4);
        assert_eq!((w, h), (12, 12));
        let got = rows(&px, w);
        // a diagonal in, a diagonal out: the result mirrors across it
        for y in 0..12 {
            for x in 0..12 {
                assert_eq!(px[y * 12 + x], px[x * 12 + y], "{x},{y}");
            }
        }
        // and the 3×3 steps are rounded, not what repeating pixels gives
        let nearest: Vec<String> = (0..12)
            .map(|y| {
                (0..12)
                    .map(|x| if x / 3 == y / 3 { '#' } else { '.' })
                    .collect()
            })
            .collect();
        assert_ne!(got, nearest);
        assert_eq!(&got[2][..4], "##.#", "{got:#?}");
    }

    #[test]
    fn flat_areas_and_lone_pixels_just_grow() {
        let (px, w, _) = scale3x(&[R], 1, 1);
        assert_eq!(rows(&px, w), vec!["###", "###", "###"]);
        let (px, _, _) = scale3x(&[R; 9], 3, 3);
        assert!(px.iter().all(|p| *p == R));
    }

    #[test]
    fn no_new_colours() {
        let a = [10, 20, 30, 255];
        let b = [200, 100, 0, 255];
        let src: Vec<Rgba> = (0..64)
            .map(|i| if (i * 7) % 5 < 2 { a } else { b })
            .collect();
        let (px, _, _) = smooth(&src, 8, 8, 6);
        assert!(px.iter().all(|p| *p == a || *p == b));
    }

    #[test]
    fn scales_split_into_smooth_and_plain() {
        assert_eq!(split(1), (1, 1));
        assert_eq!(split(4), (4, 1));
        assert_eq!(split(6), (6, 1));
        assert_eq!(split(10), (2, 5));
        assert_eq!(split(7), (1, 7));
        assert_eq!(split(16), (16, 1));
    }

    #[test]
    fn a_smoothed_document_keeps_frames_tags_and_slices() {
        let mut d = Document::new(4, 2);
        d.add_frame(1);
        d.frames[1].delay_ms = 250;
        d.buffer_mut(1, 0)[0] = R;
        d.slices.push(crate::slices::Slice::new(
            "a",
            crate::slices::Rect::new(1, 0, 2, 2),
            R,
        ));
        let (s, rest) = smoothed(&d, 12);
        assert_eq!(rest, 1);
        assert_eq!((s.width, s.height, s.frames.len()), (48, 24, 2));
        assert_eq!(s.frames[1].delay_ms, 250);
        assert_eq!(s.slices[0].bounds, crate::slices::Rect::new(12, 0, 24, 24));
        assert_eq!(s.composite(1)[0], R);
        assert_eq!(s.composite(0)[0], C);
    }
}
