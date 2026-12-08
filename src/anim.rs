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
pub fn onion_composite(doc: &Document, frame: usize, onion: bool, wrap: bool) -> Vec<Rgba> {
    let current = doc.composite(frame);
    let n = doc.frames.len();
    if !onion || n < 2 {
        return current;
    }
    let neighbour = |offset: isize| -> Option<usize> {
        let i = frame as isize + offset;
        if (0..n as isize).contains(&i) {
            Some(i as usize)
        } else if wrap {
            Some(i.rem_euclid(n as isize) as usize)
        } else {
            None
        }
    };
    let mut out = vec![TRANSPARENT; current.len()];
    for (offset, tint) in [(-1, ONION_PREV), (1, ONION_NEXT)] {
        let Some(i) = neighbour(offset).filter(|i| *i != frame) else {
            continue;
        };
        for (dst, src) in out.iter_mut().zip(doc.composite(i)) {
            if src[3] > 0 {
                *dst = blend(*dst, tinted(src, tint), ONION_ALPHA);
            }
        }
    }
    for (dst, src) in out.iter_mut().zip(current) {
        *dst = blend(*dst, src, 255);
    }
    out
}

/// The frames of `tag` (or of the whole document), in order.
pub fn frames_of(doc: &Document, tag: Option<usize>) -> Vec<usize> {
    match tag.and_then(|t| doc.tags.get(t)) {
        Some(t) => (t.from..=t.to).collect(),
        None => (0..doc.frames.len()).collect(),
    }
}

/// One loop of `tag` (or the whole document) in playing order:
/// forward, reversed, or there and back without repeating the ends.
pub fn sequence(doc: &Document, tag: Option<usize>) -> Vec<usize> {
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
        assert_eq!(onion_composite(&d, 1, false, false), d.composite(1));
        let one = Document::new(1, 1);
        assert_eq!(onion_composite(&one, 0, true, true), one.composite(0));
    }

    #[test]
    fn onion_shows_neighbours_faintly_under_current() {
        let d = three_frames();
        let ghost = onion_composite(&d, 1, true, false)[0];
        assert!(ghost[3] > 0 && ghost[3] < 255, "faint ghost of frame 0");
        assert!(ghost[0] > ghost[2], "previous frame is tinted warm");
        // frame 2's previous is 1 (empty) and there's no next without wrap
        assert_eq!(onion_composite(&d, 2, true, false)[0], TRANSPARENT);
        // with wrap, frame 2's next is frame 0
        assert!(onion_composite(&d, 2, true, true)[0][3] > 0);
        // the current frame always draws on top, fully
        let mut d2 = three_frames();
        d2.buffer_mut(1, 0)[0] = [9, 9, 9, 255];
        assert_eq!(onion_composite(&d2, 1, true, true)[0], [9, 9, 9, 255]);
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
    fn sequences_follow_tag_direction() {
        use crate::document::{Tag, TAG_COLOURS};
        let mut d = three_frames();
        d.add_frame(3);
        d.add_frame(4);
        let mut tag = Tag {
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
}
