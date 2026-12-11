//! Animation helpers: onion skinning and playback timing.

use crate::document::{blend, Direction, Document, Rgba, TRANSPARENT};

/// Tint for the previous frame's ghost (warm) and the next frame's (cool).
pub const ONION_PREV: Rgba = [255, 90, 90, 255];
pub const ONION_NEXT: Rgba = [90, 200, 255, 255];
/// Ghost strength, 0–255.
pub const ONION_ALPHA: u8 = 80;

/// Mix a pixel's colour three quarters of the way towards `tint`, keeping
/// its alpha: enough that red and blue ghosts stay distinct on any colour.
fn tinted(p: Rgba, tint: Rgba) -> Rgba {
    let mix = |a: u8, b: u8| ((a as u16 + 3 * b as u16) / 4) as u8;
    [
        mix(p[0], tint[0]),
        mix(p[1], tint[1]),
        mix(p[2], tint[2]),
        p[3],
    ]
}

/// The canvas image with onion skinning: faint, tinted ghosts of the
/// previous and next frames under the current one. With one frame (or
/// onion skin off) this is just `doc.composite(frame)`.
/// [`onion_composite`] for just the pixels in `rect` (x, y, w, h), row by
/// row: what the canvas re-uploads while you paint.
pub fn onion_region(
    doc: &Document,
    frame: usize,
    depth: (u8, u8),
    wrap: bool,
    rect: [u32; 4],
) -> Vec<Rgba> {
    let [x0, y0, rw, rh] = rect;
    let neighbours = ghosts(doc.frames.len(), frame, depth, wrap);
    let mut out = vec![TRANSPARENT; (rw * rh) as usize];
    let at = doc.compositor();
    // a big area (undoing a fill, say) is shared out over every core
    crate::parallel::fill(&mut out, |start, piece| {
        for (k, out) in piece.iter_mut().enumerate() {
            let j = (start + k) as u32;
            let (x, y) = (x0 + j % rw, y0 + j / rw);
            let i = (y * doc.width + x) as usize;
            let mut px = TRANSPARENT;
            for &(f, tint, alpha) in &neighbours {
                let src = at(f, i);
                if src[3] > 0 {
                    px = blend(px, tinted(src, tint), alpha);
                }
            }
            *out = blend(px, at(frame, i), 255);
        }
    });
    out
}

/// The frames to show as ghosts around `frame`: up to `before` earlier
/// (red) and `after` later (blue), each with its strength, the farthest
/// first so nearer ones lie over them. Each step further away is fainter.
pub fn ghosts(
    n: usize,
    frame: usize,
    (before, after): (u8, u8),
    wrap: bool,
) -> Vec<(usize, Rgba, u8)> {
    let mut out = Vec::new();
    if n < 2 {
        return out;
    }
    let depth = before.max(after) as isize;
    for d in (1..=depth).rev() {
        let alpha = (ONION_ALPHA as f32 * 0.6f32.powi(d as i32 - 1)).round() as u8;
        for (offset, tint, reach) in [(-d, ONION_PREV, before), (d, ONION_NEXT, after)] {
            if d > reach as isize {
                continue;
            }
            let i = frame as isize + offset;
            let i = if (0..n as isize).contains(&i) {
                i as usize
            } else if wrap {
                i.rem_euclid(n as isize) as usize
            } else {
                continue;
            };
            if i != frame && !out.iter().any(|(f, _, _)| *f == i) {
                out.push((i, tint, alpha));
            }
        }
    }
    out
}

pub fn onion_composite(doc: &Document, frame: usize, depth: (u8, u8), wrap: bool) -> Vec<Rgba> {
    if depth == (0, 0) || doc.frames.len() < 2 {
        return doc.composite(frame);
    }
    onion_region(doc, frame, depth, wrap, [0, 0, doc.width, doc.height])
}

/// The frames of `tag` (or of the whole document), in order.
pub fn frames_of(doc: &Document, tag: Option<usize>) -> Vec<usize> {
    match tag.and_then(|t| doc.tags.get(t)) {
        Some(t) => (t.from..=t.to).collect(),
        None => (0..doc.frames.len()).collect(),
    }
}

/// One loop of `tag` (or the whole document) in playing order:
/// forward, reversed, or there and back without repeating the ends. The
/// whole document plays each tag with a repeat count that many times, in
/// its direction.
pub fn sequence(doc: &Document, tag: Option<usize>) -> Vec<usize> {
    if tag.is_none() && doc.tags.iter().any(|t| t.repeat > 0) {
        let mut out = Vec::new();
        let mut f = 0;
        while f < doc.frames.len() {
            match doc
                .tags
                .iter()
                .position(|t| t.from == f && t.repeat > 0 && t.to < doc.frames.len())
            {
                Some(i) => {
                    let one = sequence(doc, Some(i));
                    for _ in 0..doc.tags[i].repeat {
                        out.extend(&one);
                    }
                    f = doc.tags[i].to + 1;
                }
                None => {
                    out.push(f);
                    f += 1;
                }
            }
        }
        return out;
    }
    tag_sequence(doc, tag)
}

fn tag_sequence(doc: &Document, tag: Option<usize>) -> Vec<usize> {
    let frames = frames_of(doc, tag);
    let direction = tag
        .and_then(|t| doc.tags.get(t))
        .map(|t| t.direction)
        .unwrap_or_default();
    match direction {
        Direction::Forward => frames,
        Direction::Reverse => frames.into_iter().rev().collect(),
        Direction::PingPong => {
            let back = frames.iter().rev().skip(1);
            let back: Vec<usize> = back.take(frames.len().saturating_sub(2)).copied().collect();
            frames.into_iter().chain(back).collect()
        }
    }
}

/// Playback state: the loop being played, where in it, and when that
/// step started.
#[derive(Clone, Debug, Default)]
pub struct Playback {
    pub playing: bool,
    pub sequence: Vec<usize>,
    pub step: usize,
    pub step_started: f64,
}

impl Playback {
    /// Start playing `sequence` from the step showing `frame` (or its start).
    pub fn start(&mut self, sequence: Vec<usize>, frame: usize, now: f64) {
        self.step = sequence.iter().position(|f| *f == frame).unwrap_or(0);
        self.sequence = sequence;
        self.step_started = now;
        self.playing = !self.sequence.is_empty();
    }

    pub fn frame(&self) -> Option<usize> {
        self.sequence.get(self.step).copied()
    }

    /// Move on to the step that should be showing `now`, skipping steps if
    /// the app was busy so playback keeps real time. Returns seconds until
    /// the next change.
    pub fn advance(&mut self, doc: &Document, now: f64) -> f64 {
        let delay = |p: &Self| doc.frames[p.sequence[p.step]].delay_ms.max(10) as f64 / 1000.0;
        if self.sequence.iter().any(|f| *f >= doc.frames.len()) {
            self.playing = false; // frames changed under us
            return 0.0;
        }
        while now - self.step_started >= delay(self) {
            self.step_started += delay(self);
            self.step = (self.step + 1) % self.sequence.len();
        }
        (self.step_started + delay(self) - now).max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn three_frames() -> Document {
        let mut d = Document::new(1, 1);
        d.add_frame(1);
        d.add_frame(2);
        d.buffer_mut(0, 0)[0] = [0, 0, 0, 255];
        for f in &mut d.frames {
            f.delay_ms = 100;
        }
        d
    }

    #[test]
    fn onion_off_or_single_frame_is_plain_composite() {
        let d = three_frames();
        assert_eq!(onion_composite(&d, 1, (0, 0), false), d.composite(1));
        let one = Document::new(1, 1);
        assert_eq!(onion_composite(&one, 0, (1, 1), true), one.composite(0));
    }

    #[test]
    fn onion_shows_neighbours_faintly_under_current() {
        let d = three_frames();
        let ghost = onion_composite(&d, 1, (1, 1), false)[0];
        assert!(ghost[3] > 0 && ghost[3] < 255, "faint ghost of frame 0");
        assert!(ghost[0] > ghost[2], "previous frame is tinted warm");
        // frame 2's previous is 1 (empty) and there's no next without wrap
        assert_eq!(onion_composite(&d, 2, (1, 1), false)[0], TRANSPARENT);
        // with wrap, frame 2's next is frame 0
        assert!(onion_composite(&d, 2, (1, 1), true)[0][3] > 0);
        // the current frame always draws on top, fully
        let mut d2 = three_frames();
        d2.buffer_mut(1, 0)[0] = [9, 9, 9, 255];
        assert_eq!(onion_composite(&d2, 1, (1, 1), true)[0], [9, 9, 9, 255]);
    }

    #[test]
    fn playback_keeps_real_time_and_loops() {
        let d = three_frames();
        let mut p = Playback::default();
        p.start(sequence(&d, None), 0, 0.0);
        assert!((p.advance(&d, 0.05) - 0.05).abs() < 1e-9);
        assert_eq!(p.frame(), Some(0));
        p.advance(&d, 0.1);
        assert_eq!(p.frame(), Some(1));
        p.advance(&d, 0.35); // three frames in: looped back to 0
        assert_eq!(p.frame(), Some(0));
        assert!((p.step_started - 0.3).abs() < 1e-9);
    }

    #[test]
    fn repeats_play_a_tag_several_times() {
        let mut d = Document::new(1, 1);
        for _ in 0..4 {
            d.add_frame(0);
        }
        d.tags.push(crate::document::Tag {
            name: "hop".into(),
            from: 1,
            to: 3,
            direction: Direction::PingPong,
            colour: [0; 4],
            repeat: 2,
        });
        // 0, then 1 2 3 2 twice, then 4
        assert_eq!(sequence(&d, None), vec![0, 1, 2, 3, 2, 1, 2, 3, 2, 4]);
        assert_eq!(
            sequence(&d, Some(0)),
            vec![1, 2, 3, 2],
            "on its own: one loop"
        );
        d.tags[0].repeat = 0;
        assert_eq!(sequence(&d, None), vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn sequences_follow_tag_direction() {
        use crate::document::{Tag, TAG_COLOURS};
        let mut d = three_frames();
        d.add_frame(3);
        d.add_frame(4);
        let mut tag = Tag {
            repeat: 0,
            name: "t".into(),
            from: 1,
            to: 4,
            direction: Direction::Forward,
            colour: TAG_COLOURS[0],
        };
        d.tags.push(tag.clone());
        assert_eq!(sequence(&d, None), vec![0, 1, 2, 3, 4]);
        assert_eq!(sequence(&d, Some(0)), vec![1, 2, 3, 4]);
        tag.direction = Direction::Reverse;
        d.tags[0] = tag.clone();
        assert_eq!(sequence(&d, Some(0)), vec![4, 3, 2, 1]);
        tag.direction = Direction::PingPong;
        d.tags[0] = tag.clone();
        assert_eq!(sequence(&d, Some(0)), vec![1, 2, 3, 4, 3, 2]);
        tag.to = 1; // one frame ping-pong is just that frame
        d.tags[0] = tag;
        assert_eq!(sequence(&d, Some(0)), vec![1]);
        assert_eq!(frames_of(&d, Some(0)), vec![1]);
    }

    #[test]
    fn playback_starts_at_the_current_frame_and_stops_if_frames_vanish() {
        let mut d = three_frames();
        let mut p = Playback::default();
        p.start(sequence(&d, None), 2, 0.0);
        assert_eq!(p.frame(), Some(2));
        d.remove_frame(2);
        p.advance(&d, 0.0);
        assert!(!p.playing);
    }

    #[test]
    fn deeper_onion_skin_fades_with_distance() {
        // five frames, on frame 2, two either side
        let g = ghosts(5, 2, (2, 2), false);
        let alpha = |f: usize| g.iter().find(|x| x.0 == f).map(|x| x.2);
        assert_eq!(alpha(1), Some(ONION_ALPHA));
        assert_eq!(alpha(3), Some(ONION_ALPHA));
        assert!(alpha(0).unwrap() < ONION_ALPHA);
        assert_eq!(alpha(0), alpha(4));
        // farthest first, so the nearest is drawn over them
        assert_eq!(g.last().unwrap().2, ONION_ALPHA);
        // only frames before
        assert!(ghosts(5, 2, (3, 0), false)
            .iter()
            .all(|x| x.0 < 2 && x.1 == ONION_PREV));
        // wrapping round a short loop never shows a frame twice, or itself
        let w = ghosts(3, 0, (3, 3), true);
        assert_eq!(w.len(), 2);
        assert!(w.iter().all(|x| x.0 != 0));
        assert!(ghosts(1, 0, (3, 3), true).is_empty());
    }

    #[test]
    fn regions_match_the_whole_composite() {
        let mut d = Document::new(5, 4);
        d.add_frame(1);
        d.add_frame(2);
        for (f, i) in [(0, 3), (1, 7), (2, 7), (2, 18)] {
            let img = d.cel(f, 0).image;
            crate::document::Image::make_mut(&mut d.images[img])[i] = [200, 40, 90, 255];
        }
        for onion in [(0, 0), (1, 1), (2, 3)] {
            let whole = onion_composite(&d, 1, onion, true);
            let part = onion_region(&d, 1, onion, true, [1, 1, 3, 3]);
            for y in 0..3 {
                for x in 0..3 {
                    let i = ((y + 1) * 5 + x + 1) as usize;
                    assert_eq!(
                        part[(y * 3 + x) as usize],
                        whole[i],
                        "onion {onion:?} at {x},{y}"
                    );
                }
            }
            for i in 0..20 {
                assert_eq!(d.composite_at(1, i), d.composite(1)[i]);
            }
        }
    }
}
