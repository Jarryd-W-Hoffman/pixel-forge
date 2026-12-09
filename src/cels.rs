//! Selecting a block of cels (frames × layers) and moving it in time.
//!
//! Shift-click a cel to select every cel between it and the current one;
//! shift-click a frame number to select whole frames. Drag the block, or
//! press <kbd>Alt</kbd>+<kbd>,</kbd> / <kbd>.</kbd>, to move it.

use crate::app::App;
use crate::document::{Cel, Document};

impl Document {
    /// Move the cels of `layers` in frames `from..=to` by `delta` frames.
    /// The cels they land on are replaced; the frames they leave are blank.
    /// Returns false (changing nothing) if the block wouldn't fit.
    pub fn move_cels(&mut self, layers: &[usize], from: usize, to: usize, delta: isize) -> bool {
        let n = self.frames.len() as isize;
        let start = from as isize + delta;
        if delta == 0 || from > to || start < 0 || to as isize + delta >= n {
            return false;
        }
        for &l in layers {
            let moved: Vec<Cel> = (from..=to).map(|f| self.cel(f, l)).collect();
            for f in from..=to {
                self.frames[f].cels[l] = self.blank_cel();
            }
            for (i, c) in moved.into_iter().enumerate() {
                self.frames[start as usize + i].cels[l] = c;
            }
        }
        self.compact();
        true
    }
}

impl App {
    /// The layers whose cels are selected: a shift-clicked block, or the
    /// current layer. Groups have no cels of their own and are skipped.
    pub fn selected_layers(&self) -> Vec<usize> {
        let n = self.doc.layers.len();
        match self.layer_range {
            Some((a, b)) if a < n && b < n => (a.min(b)..=a.max(b))
                .filter(|&l| !self.doc.layers[l].group)
                .collect(),
            _ if self.doc.layers[self.layer].group => Vec::new(),
            _ => vec![self.layer],
        }
    }

    /// Is this cel in the selected block (shown highlighted)?
    pub fn cel_selected(&self, frame: usize, layer: usize) -> bool {
        if self.range.is_none() && self.layer_range.is_none() {
            return false;
        }
        let (a, b) = self.selected_frames();
        (a..=b).contains(&frame) && self.selected_layers().contains(&layer)
    }

    /// Select from the current cel to (`frame`, `layer`) (shift-click).
    pub fn extend_cel_range(&mut self, frame: usize, layer: usize) {
        let anchor = self.layer_range.map_or(self.layer, |(a, _)| a);
        self.extend_range(frame);
        self.layer_range = Some((anchor, layer));
        self.set_layer(layer);
    }

    /// How far the selected cels can move: `delta` clamped to the frames.
    pub fn cel_move_limit(&self, delta: isize) -> isize {
        let (a, b) = self.selected_frames();
        let last = self.doc.frames.len() as isize - 1;
        delta.clamp(-(a as isize), last - b as isize)
    }

    /// Move the selected cels `delta` frames (as far as they fit), as one
    /// undo step. The selection moves with them.
    pub fn move_cels(&mut self, delta: isize) {
        let d = self.cel_move_limit(delta);
        let layers = self.selected_layers();
        if d == 0 || layers.is_empty() {
            return;
        }
        let (a, b) = self.selected_frames();
        let (range, layer_range) = (self.range, self.layer_range);
        self.structural_named(Some("Move cels"), |doc| {
            doc.move_cels(&layers, a, b, d);
        });
        let shift = |f: usize| (f as isize + d) as usize;
        self.range = Some(range.map_or((shift(a), shift(b)), |(x, y)| (shift(x), shift(y))));
        self.layer_range = layer_range;
        self.frame = shift(self.frame).min(self.doc.frames.len() - 1);
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use crate::app::App;
    use crate::document::Document;

    const R: [u8; 4] = [255, 0, 0, 255];
    const B: [u8; 4] = [0, 0, 255, 255];

    /// 5 frames, 2 layers: a red dot on layer 0 in frame 0, blue on
    /// layer 1 in frame 1.
    fn app() -> App {
        let mut d = Document::new(2, 1);
        d.add_layer(1, "top");
        for _ in 0..4 {
            d.add_frame(1);
        }
        d.buffer_mut(0, 0)[0] = R;
        d.buffer_mut(1, 1)[0] = B;
        App::with_document(d)
    }

    #[test]
    fn a_block_of_cels_moves_together_and_undoes() {
        let mut a = app();
        a.extend_cel_range(1, 1); // frames 0–1, layers 0–1
        assert_eq!(a.selected_layers(), vec![0, 1]);
        assert!(a.cel_selected(1, 0));
        a.move_cels(2);
        assert_eq!(a.doc.buffer(2, 0)[0], R);
        assert_eq!(a.doc.buffer(3, 1)[0], B);
        assert_eq!(a.doc.buffer(0, 0)[0][3], 0, "left behind blank");
        assert_eq!(a.selected_frames(), (2, 3), "the selection moved along");
        assert_eq!(a.selected_layers(), vec![0, 1]);
        a.undo();
        assert_eq!(a.doc.buffer(0, 0)[0], R);
        assert_eq!(a.doc.buffer(2, 0)[0][3], 0);
    }

    #[test]
    fn moves_stop_at_the_ends() {
        let mut a = app();
        a.move_cels(-3); // frame 0, layer 0: can't go left
        assert!(!a.history.can_undo());
        a.move_cels(99);
        assert_eq!(a.doc.buffer(4, 0)[0], R, "as far right as it fits");
        assert_eq!(a.frame, 4);
        // an unselected single cel only moves on its own layer
        assert_eq!(a.doc.buffer(1, 1)[0], B);
    }
}
