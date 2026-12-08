//! Animation helpers: onion skinning and playback timing.

use crate::document::{blend, Document, Rgba, TRANSPARENT};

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

/// Playback state: which frame is showing and when it started.
#[derive(Clone, Debug, Default)]
pub struct Playback {
    pub playing: bool,
    pub frame_started: f64,
}

/// Given the current frame, when it started and the time now, return the
/// frame that should be showing and when it started. Skips several frames
/// if the app was busy, so playback keeps real time.
pub fn advance(doc: &Document, mut frame: usize, mut started: f64, now: f64) -> (usize, f64) {
    loop {
        let delay = doc.frames[frame].delay_ms.max(10) as f64 / 1000.0;
        if now - started < delay {
            return (frame, started);
        }
        started += delay;
        frame = (frame + 1) % doc.frames.len();
    }
}

/// Seconds until the frame showing now should change.
pub fn time_left(doc: &Document, frame: usize, started: f64, now: f64) -> f64 {
    let delay = doc.frames[frame].delay_ms.max(10) as f64 / 1000.0;
    (started + delay - now).max(0.0)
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
    fn advance_keeps_real_time_and_loops() {
        let d = three_frames();
        assert_eq!(advance(&d, 0, 0.0, 0.05), (0, 0.0));
        assert_eq!(advance(&d, 0, 0.0, 0.1), (1, 0.1));
        let (f, s) = advance(&d, 0, 0.0, 0.35); // three frames later: loops to 0
        assert_eq!(f, 0);
        assert!((s - 0.3).abs() < 1e-9);
        assert!((time_left(&d, 0, 0.0, 0.04) - 0.06).abs() < 1e-9);
    }
}
