//! Layer and frame operations on the app, and animation playback.
//! Every structural change (add, delete, reorder, merge) is one undo step;
//! layer properties (visibility, lock, opacity, name) are not.

use crate::app::App;
use crate::document::Document;
use crate::history::Edit;
use crate::{anim, io};

impl App {
    /// Apply a structural change to the document as one undoable step.
    pub fn structural(&mut self, change: impl FnOnce(&mut Document)) {
        self.stop_playback();
        self.cancel_gesture();
        self.commit_floating();
        let before = Box::new(self.doc.clone());
        change(&mut self.doc);
        self.history.push(Edit::Document {
            before,
            after: Box::new(self.doc.clone()),
        });
        self.after_structural_change();
        self.mark_modified();
    }

    // --- selection of layer and frame ---------------------------------

    pub fn set_layer(&mut self, layer: usize) {
        if layer != self.layer && layer < self.doc.layers.len() {
            self.cancel_gesture();
            self.commit_floating();
            self.layer = layer;
        }
    }

    pub fn set_frame(&mut self, frame: usize) {
        if frame != self.frame && frame < self.doc.frames.len() {
            self.cancel_gesture();
            self.commit_floating();
            self.frame = frame;
            self.dirty = true;
        }
    }

    pub fn step_frame(&mut self, delta: isize) {
        self.stop_playback();
        let n = self.doc.frames.len() as isize;
        self.set_frame((self.frame as isize + delta).rem_euclid(n) as usize);
    }

    // --- layers -----------------------------------------------------------

    pub fn add_layer(&mut self) {
        let at = self.layer + 1;
        let name = format!("Layer {}", self.doc.layers.len() + 1);
        self.structural(|d| d.add_layer(at, name));
        self.layer = at;
    }

    pub fn duplicate_layer(&mut self) {
        let at = self.layer;
        self.structural(|d| d.duplicate_layer(at));
        self.layer = at + 1;
    }

    pub fn delete_layer(&mut self) {
        if self.doc.layers.len() > 1 {
            let at = self.layer;
            self.structural(|d| {
                d.remove_layer(at);
            });
            self.layer = at.saturating_sub(1).min(self.doc.layers.len() - 1);
        }
    }

    /// Move the current layer up (towards the top of the stack) or down.
    pub fn move_layer(&mut self, up: bool) {
        let at = self.layer;
        let to = if up { at + 1 } else { at.wrapping_sub(1) };
        if to < self.doc.layers.len() {
            self.structural(|d| d.swap_layers(at, to));
            self.layer = to;
        }
    }

    pub fn merge_down(&mut self) {
        if self.layer > 0 {
            let at = self.layer;
            self.structural(|d| d.merge_down(at));
            self.layer = at - 1;
        }
    }

    pub fn toggle_visible(&mut self, layer: usize) {
        let l = &mut self.doc.layers[layer];
        l.visible = !l.visible;
        self.dirty = true;
        self.mark_modified();
    }

    pub fn toggle_locked(&mut self, layer: usize) {
        let l = &mut self.doc.layers[layer];
        l.locked = !l.locked;
        self.mark_modified();
    }

    pub fn set_opacity(&mut self, layer: usize, opacity: u8) {
        if self.doc.layers[layer].opacity != opacity {
            self.doc.layers[layer].opacity = opacity;
            self.dirty = true;
            self.mark_modified();
        }
    }

    pub fn rename_layer(&mut self, layer: usize, name: &str) {
        let name = name.trim();
        if !name.is_empty() && self.doc.layers[layer].name != name {
            self.doc.layers[layer].name = name.to_string();
            self.mark_modified();
        }
    }

    // --- frames -----------------------------------------------------------

    pub fn add_frame(&mut self) {
        let at = self.frame + 1;
        self.structural(|d| d.add_frame(at));
        self.frame = at;
    }

    pub fn duplicate_frame(&mut self) {
        let at = self.frame;
        self.structural(|d| d.duplicate_frame(at));
        self.frame = at + 1;
    }

    pub fn delete_frame(&mut self) {
        if self.doc.frames.len() > 1 {
            let at = self.frame;
            self.structural(|d| d.remove_frame(at));
            self.frame = at.min(self.doc.frames.len() - 1);
        }
    }

    pub fn move_frame(&mut self, right: bool) {
        let at = self.frame;
        let to = if right { at + 1 } else { at.wrapping_sub(1) };
        if to < self.doc.frames.len() {
            self.structural(|d| d.frames.swap(at, to));
            self.frame = to;
        }
    }

    /// Set the current frame's display time (or every frame's).
    pub fn set_delay(&mut self, ms: u32, all: bool) {
        let ms = ms.clamp(10, 10_000);
        let frames: Vec<usize> = if all {
            (0..self.doc.frames.len()).collect()
        } else {
            vec![self.frame]
        };
        let mut changed = false;
        for i in frames {
            changed |= self.doc.frames[i].delay_ms != ms;
            self.doc.frames[i].delay_ms = ms;
        }
        if changed {
            self.mark_modified();
        }
    }

    // --- playback ---------------------------------------------------------

    pub fn toggle_playback(&mut self, now: f64) {
        if self.playback.playing {
            self.stop_playback();
        } else if self.doc.frames.len() > 1 {
            self.cancel_gesture();
            self.commit_floating();
            self.playback.playing = true;
            self.playback.frame_started = now;
        }
    }

    pub fn stop_playback(&mut self) {
        if self.playback.playing {
            self.playback.playing = false;
            self.dirty = true; // bring the onion skin back
        }
    }

    /// Advance playback; returns seconds until the next frame change.
    pub fn tick_playback(&mut self, now: f64) -> Option<f64> {
        if !self.playback.playing {
            return None;
        }
        let (f, started) = anim::advance(&self.doc, self.frame, self.playback.frame_started, now);
        if f != self.frame {
            self.frame = f;
            self.dirty = true;
        }
        self.playback.frame_started = started;
        Some(anim::time_left(&self.doc, f, started, now))
    }

    // --- export -----------------------------------------------------------

    pub fn export_animation(&mut self, gif: bool, scale: u32, columns: usize) {
        self.stop_playback();
        self.commit_floating();
        let (filter, ext) = if gif {
            ("GIF animation", "gif")
        } else {
            ("PNG sprite sheet", "png")
        };
        let suffix = if gif { "" } else { "-sheet" };
        let Some(mut path) = rfd::FileDialog::new()
            .add_filter(filter, &[ext])
            .set_file_name(format!("{}{suffix}.{ext}", self.name))
            .save_file()
        else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension(ext);
        }
        let result = if gif {
            io::export_gif(&self.doc, scale, &path)
        } else {
            io::export_sheet(&self.doc, scale, columns, &path)
        };
        match result {
            Ok(()) => self.notify(format!("Exported {}", path.display())),
            Err(e) => self.notify(format!("Export failed: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::app::App;
    use crate::document::Document;
    use eframe::egui::Modifiers;

    fn app() -> App {
        App::with_document(Document::new(4, 4))
    }

    #[test]
    fn layer_ops_are_undoable_and_track_current() {
        let mut a = app();
        a.add_layer();
        assert_eq!((a.doc.layers.len(), a.layer), (2, 1));
        a.duplicate_layer();
        assert_eq!((a.doc.layers.len(), a.layer), (3, 2));
        a.move_layer(false);
        assert_eq!(a.layer, 1);
        a.move_layer(false);
        a.move_layer(false); // already at the bottom: no-op
        assert_eq!(a.layer, 0);
        a.delete_layer();
        assert_eq!(a.doc.layers.len(), 2);
        assert!(a.history.undo(&mut a.doc));
        assert_eq!(a.doc.layers.len(), 3);
    }

    #[test]
    fn last_layer_and_frame_cannot_be_deleted() {
        let mut a = app();
        a.delete_layer();
        a.delete_frame();
        assert_eq!((a.doc.layers.len(), a.doc.frames.len()), (1, 1));
        assert!(!a.history.can_undo());
    }

    #[test]
    fn merge_down_combines_and_selects_lower() {
        let mut a = app();
        a.add_layer();
        a.primary = [7, 7, 7, 255];
        a.press((0, 0), false, Modifiers::NONE);
        a.release();
        a.merge_down();
        assert_eq!((a.doc.layers.len(), a.layer), (1, 0));
        assert_eq!(a.doc.buffer(0, 0)[0], [7, 7, 7, 255]);
    }

    #[test]
    fn hidden_layer_refuses_paint() {
        let mut a = app();
        a.toggle_visible(0);
        a.press((0, 0), false, Modifiers::NONE);
        a.release();
        assert!(a.doc.buffer(0, 0).iter().all(|p| p[3] == 0));
    }

    #[test]
    fn frame_ops_and_delays() {
        let mut a = app();
        a.add_frame();
        a.duplicate_frame();
        assert_eq!((a.doc.frames.len(), a.frame), (3, 2));
        a.move_frame(true); // already last: no-op
        a.move_frame(false);
        assert_eq!(a.frame, 1);
        a.set_delay(5, false);
        assert_eq!(a.doc.frames[1].delay_ms, 10, "clamped");
        a.set_delay(120, true);
        assert!(a.doc.frames.iter().all(|f| f.delay_ms == 120));
        a.step_frame(-2);
        assert_eq!(a.frame, 2, "wraps around");
    }

    #[test]
    fn playback_advances_and_stops() {
        let mut a = app();
        a.add_frame();
        a.set_delay(100, true);
        a.set_frame(0);
        a.toggle_playback(0.0);
        assert!(a.playback.playing);
        a.tick_playback(0.15);
        assert_eq!(a.frame, 1);
        a.step_frame(1); // stepping stops playback
        assert!(!a.playback.playing);
    }

    #[test]
    fn rename_ignores_blank() {
        let mut a = app();
        a.rename_layer(0, "  Ink ");
        assert_eq!(a.doc.layers[0].name, "Ink");
        a.rename_layer(0, "   ");
        assert_eq!(a.doc.layers[0].name, "Ink");
    }
}
