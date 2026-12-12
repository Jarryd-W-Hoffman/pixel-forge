//! Layer, frame, cel and tag operations on the app, and playback.
//! Every structural change (add, delete, reorder, merge, link, tags) is one
//! undo step; layer and cel properties (visibility, lock, opacity, name)
//! and frame durations are not.

use crate::app::App;
use crate::document::{Document, Tag, TAG_COLOURS};
use crate::history::Edit;
use crate::{anim, io};

impl App {
    /// Apply a structural change to the document as one undoable step.
    pub fn structural(&mut self, change: impl FnOnce(&mut Document)) {
        self.structural_named(None::<String>, change);
    }

    /// [`Self::structural`], called `label` in the undo history (`None`:
    /// described by what changed).
    pub fn structural_named(
        &mut self,
        label: Option<impl Into<String>>,
        change: impl FnOnce(&mut Document),
    ) {
        self.stop_playback();
        self.cancel_gesture();
        self.commit_floating();
        if let Some(l) = label {
            self.history.name_next(l);
        }
        let before = Box::new(self.doc.clone());
        change(&mut self.doc);
        self.history.push(
            Edit::Document {
                before,
                after: Box::new(self.doc.clone()),
            },
            &self.doc,
        );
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
            self.recheck = true;
        }
    }

    /// Select frames from the current one to `frame` (shift-click).
    pub fn extend_range(&mut self, frame: usize) {
        let anchor = self.range.map_or(self.frame, |(a, _)| a);
        self.range = Some((anchor, frame));
        self.set_frame(frame);
    }

    /// The selected frames, in order, or just the current frame.
    pub fn selected_frames(&self) -> (usize, usize) {
        let n = self.doc.frames.len();
        match self.range {
            Some((a, b)) if a < n && b < n => (a.min(b), a.max(b)),
            _ => (self.frame, self.frame),
        }
    }

    pub fn step_frame(&mut self, delta: isize) {
        self.stop_playback();
        let n = self.doc.frames.len() as isize;
        self.set_frame((self.frame as isize + delta).rem_euclid(n) as usize);
    }

    // --- layers -----------------------------------------------------------

    /// Add a layer above the current one: inside it, at the top, when
    /// it's a group.
    pub fn add_layer(&mut self) {
        let cur = self.layer;
        let (at, depth) = self.above_current();
        let name = format!("Layer {}", self.doc.layers.len() + 1);
        self.structural(|d| {
            d.add_layer(at, name);
            d.layers[at].depth = depth;
            if depth > d.layers[cur].depth {
                d.layers[cur].collapsed = false;
            }
        });
        self.layer = at;
        self.queue_event("new-layer");
    }

    /// Where a new layer goes, and how deep: just above the current
    /// layer, or at the top inside it when it's a group.
    pub fn above_current(&self) -> (usize, u8) {
        let info = &self.doc.layers[self.layer];
        (
            self.doc.block_end(self.layer),
            info.depth + u8::from(info.group),
        )
    }

    /// Add an empty group above the current layer (or group).
    pub fn new_group(&mut self) {
        let at = self.doc.block_end(self.layer);
        let depth = self.doc.layers[self.layer].depth;
        let name = format!(
            "Group {}",
            self.doc.layers.iter().filter(|l| l.group).count() + 1
        );
        self.structural(|d| d.add_group(at, depth, name));
        self.layer = at;
    }

    /// Put the current layer (or group) in a new group.
    pub fn group_layer(&mut self) {
        let at = self.layer;
        let name = format!(
            "Group {}",
            self.doc.layers.iter().filter(|l| l.group).count() + 1
        );
        self.structural(|d| {
            d.group_block(at, name);
        });
        self.layer = at;
    }

    /// Remove the current group, keeping its layers.
    pub fn ungroup(&mut self) {
        let at = self.layer;
        if self.doc.layers[at].group {
            self.structural(|d| d.ungroup(at));
            self.layer = at.min(self.doc.layers.len() - 1);
        }
    }

    /// Merge the current group into one layer that looks the same.
    pub fn flatten_group(&mut self) {
        let at = self.layer;
        if self.doc.layers[at].group {
            self.structural(|d| d.flatten_group(at));
        }
    }

    pub fn duplicate_layer(&mut self) {
        let at = self.layer;
        let copy = self.doc.block_end(at);
        self.structural(|d| d.duplicate_block(at));
        self.layer = copy;
    }

    /// Whether deleting the current layer (and, for a group, all in it)
    /// leaves a layer to draw on.
    pub fn can_delete_layer(&self) -> bool {
        let (a, b) = (self.layer, self.doc.block_end(self.layer));
        self.doc
            .layers
            .iter()
            .enumerate()
            .any(|(i, l)| !(a..b).contains(&i) && !l.group)
    }

    pub fn delete_layer(&mut self) {
        if self.can_delete_layer() {
            let at = self.layer;
            self.structural(|d| d.remove_block(at));
            self.layer = at.saturating_sub(1).min(self.doc.layers.len() - 1);
        }
    }

    /// Move the current layer up (towards the top of the stack) or down,
    /// stepping into and out of groups on the way.
    pub fn move_layer(&mut self, up: bool) {
        let at = self.layer;
        if self.doc.can_move(at, up) {
            let mut to = at;
            self.structural(|d| to = d.move_layer(at, up));
            self.layer = to;
        }
    }

    /// Whether the current layer can merge onto the one below it: both
    /// plain layers, side by side in the same group.
    pub fn can_merge_down(&self) -> bool {
        let l = self.layer;
        l > 0
            && !self.doc.layers[l].group
            && !self.doc.layers[l - 1].group
            && self.doc.layers[l - 1].depth == self.doc.layers[l].depth
    }

    pub fn merge_down(&mut self) {
        if self.can_merge_down() {
            let at = self.layer;
            self.structural(|d| d.merge_down(at));
            self.layer = at - 1;
        }
    }

    pub fn set_blend(&mut self, layer: usize, mode: crate::blend::BlendMode) {
        if self.doc.layers[layer].blend != mode {
            self.structural(|d| d.layers[layer].blend = mode);
        }
    }

    /// Fold a group up in the timeline, or open it.
    pub fn toggle_collapsed(&mut self, group: usize) {
        let folded = !self.doc.layers[group].collapsed;
        self.doc.layers[group].collapsed = folded;
        // the current layer mustn't vanish inside it
        if folded && (group + 1..self.doc.block_end(group)).contains(&self.layer) {
            self.set_layer(group);
        }
        self.mark_modified();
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
        self.queue_event("new-frame");
    }

    pub fn duplicate_frame(&mut self) {
        let at = self.frame;
        self.structural(|d| d.duplicate_frame(at));
        self.frame = at + 1;
        self.queue_event("new-frame");
    }

    /// Copy the current frame with every cel linked to it.
    pub fn duplicate_frame_linked(&mut self) {
        let at = self.frame;
        self.structural(|d| d.duplicate_frame_linked(at));
        self.frame = at + 1;
        self.queue_event("new-frame");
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
            self.structural(|d| d.swap_frames(at, to));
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

    // --- cels ---------------------------------------------------------------

    /// Make the cel share the previous frame's pixels on the same layer.
    pub fn link_cel(&mut self, frame: usize, layer: usize) {
        if frame > 0 && !self.doc.linked_to_previous(frame, layer) {
            self.structural(|d| d.link_to_previous(frame, layer));
        }
    }

    /// Give the cel its own copy of its pixels.
    pub fn unlink_cel(&mut self, frame: usize, layer: usize) {
        if self.doc.link_count(frame, layer) > 1 {
            self.structural(|d| d.unlink(frame, layer));
        }
    }

    pub fn set_cel_opacity(&mut self, frame: usize, layer: usize, opacity: u8) {
        let cel = &mut self.doc.frames[frame].cels[layer];
        if cel.opacity != opacity {
            cel.opacity = opacity;
            self.dirty = true;
            self.mark_modified();
        }
    }

    // --- tags ---------------------------------------------------------------

    /// Tag the selected frames (or the current one), and return its index.
    pub fn add_tag(&mut self) -> usize {
        let (from, to) = self.selected_frames();
        let n = self.doc.tags.len();
        let tag = Tag {
            repeat: 0,
            name: format!("Tag {}", n + 1),
            from,
            to,
            direction: Default::default(),
            colour: TAG_COLOURS[n % TAG_COLOURS.len()],
        };
        self.structural(|d| d.tags.push(tag));
        self.range = None;
        n
    }

    /// Replace tag `i` (fixing its range to fit the frames).
    pub fn update_tag(&mut self, i: usize, mut tag: Tag) {
        let last = self.doc.frames.len() - 1;
        tag.to = tag.to.min(last);
        tag.from = tag.from.min(tag.to);
        let name = tag.name.trim();
        if name.is_empty() {
            tag.name = self.doc.tags[i].name.clone();
        } else {
            tag.name = name.to_string();
        }
        if self.doc.tags.get(i) != Some(&tag) {
            self.structural(|d| d.tags[i] = tag);
        }
    }

    pub fn delete_tag(&mut self, i: usize) {
        if i < self.doc.tags.len() {
            self.structural(|d| {
                d.tags.remove(i);
            });
            if self.play_tag == Some(i) {
                self.play_tag = None;
            }
        }
    }

    /// What Play and the preview loop: the chosen frames, else the loop
    /// tag's (or every frame) in playing order.
    pub fn play_sequence(&self) -> Vec<usize> {
        let n = self.doc.frames.len();
        match self.loop_frames {
            Some((a, b)) if a < n && b < n && a < b => (a..=b).collect(),
            _ => anim::sequence(&self.doc, self.loop_tag()),
        }
    }

    /// The loop chosen for playback and export: a tag, or every frame.
    pub fn loop_tag(&self) -> Option<usize> {
        self.play_tag.filter(|t| *t < self.doc.tags.len())
    }

    // --- playback ---------------------------------------------------------

    pub fn toggle_playback(&mut self, now: f64) {
        if self.playback.playing {
            self.stop_playback();
            return;
        }
        let seq = self.play_sequence();
        if seq.len() > 1 {
            self.cancel_gesture();
            self.commit_floating();
            self.playback.start(seq, self.frame, now);
            if let Some(f) = self.playback.frame() {
                self.frame = f;
                self.dirty = true;
            }
            self.sync_sound();
        }
    }

    pub fn stop_playback(&mut self) {
        self.player.stop();
        if self.playback.playing {
            self.playback.playing = false;
            self.dirty = true; // bring the onion skin back
        } else {
            self.playback.playing = false;
        }
    }

    /// Advance playback; returns seconds until the next frame change.
    pub fn tick_playback(&mut self, now: f64) -> Option<f64> {
        if !self.playback.playing {
            return None;
        }
        let wait = self.playback.advance(&self.doc, now);
        match self.playback.frame() {
            Some(f) if self.playback.playing => {
                if f != self.frame {
                    // the sound restarts when the loop comes back round to it
                    let restart =
                        self.audio.as_ref().is_some_and(|a| a.start_frame == f) || f < self.frame;
                    self.frame = f;
                    self.recheck = true;
                    if restart {
                        self.sync_sound();
                    }
                }
                Some(wait)
            }
            _ => {
                self.stop_playback();
                None
            }
        }
    }

    // --- export -----------------------------------------------------------

    /// Export the loop `tag` (or every frame): an animation plays it in
    /// order (ping-pong included); a sheet holds each of its frames once.
    pub fn export_animation(
        &mut self,
        kind: io::ExportKind,
        mut sheet: crate::sheet::SheetOptions,
        tag: Option<usize>,
        json: bool,
        variant: Option<usize>,
    ) {
        self.stop_playback();
        self.commit_floating();
        let tag_name = tag
            .and_then(|t| self.doc.tags.get(t))
            .map(|t| format!("-{}", crate::cli::slug(&t.name)))
            .unwrap_or_default();
        let (doc, tag_name) = match variant.filter(|&v| v < self.doc.variants.len()) {
            Some(v) => (
                crate::variants::variant_doc(&self.doc, v),
                format!("_{}{tag_name}", self.doc.variants[v].slug()),
            ),
            None => (self.doc.clone(), tag_name),
        };
        let (doc, rest) = crate::upscale::prepare(&doc, sheet.scale, self.export_smooth);
        sheet.scale = rest;
        let suffix = match kind {
            io::ExportKind::Sheet => format!("{tag_name}-sheet"),
            io::ExportKind::Apng => format!("{tag_name}-anim"),
            _ => tag_name,
        };
        let ext = kind.ext();
        let file_name = format!("{}{suffix}.{ext}", self.name);
        let path = if crate::platform::WEB {
            None
        } else {
            let Some(mut p) = crate::platform::FileDialog::new()
                .add_filter(kind.label(), &[ext])
                .set_file_name(&file_name)
                .save_file()
            else {
                return;
            };
            if p.extension().is_none() {
                p.set_extension(ext);
            }
            Some(p)
        };
        let name = path
            .as_deref()
            .and_then(|p| p.file_name())
            .map_or(file_name.clone(), |n| n.to_string_lossy().into_owned());
        let stem = name
            .rsplit_once('.')
            .map_or(name.as_str(), |(s, _)| s)
            .to_string();
        let files = if kind.plays() {
            kind.encode(&doc, &anim::sequence(&doc, tag), sheet.scale)
                .map(|b| (b, None, None))
        } else {
            let frames = anim::frames_of(&doc, tag);
            crate::sheet::sheet_files(&doc, &frames, &sheet, json, &stem, &name)
                .map(|f| (f.png, f.json, f.normals))
        };
        let result = files.and_then(|(bytes, data, normals)| match &path {
            Some(p) => {
                io::write_atomic(p, &bytes)?;
                if let Some(n) = normals {
                    io::write_atomic(&crate::sheet::normal_path(p), &n)?;
                }
                match data {
                    Some(d) => io::write_atomic(&p.with_extension("json"), &d),
                    None => Ok(()),
                }
            }
            None => {
                crate::platform::download(&name, &bytes)?;
                if let Some(n) = normals {
                    crate::platform::download(&format!("{stem}_n.png"), &n)?;
                }
                match data {
                    Some(d) => crate::platform::download(&format!("{stem}.json"), &d),
                    None => Ok(()),
                }
            }
        });
        match (result, path) {
            (Ok(()), Some(p)) => self.notify(crate::i18n::trf(
                "Exported {file}",
                &[("file", &p.display())],
            )),
            (Ok(()), None) => {
                self.notify(crate::i18n::trf("Downloaded {name}", &[("name", &name)]))
            }
            (Err(e), _) => {
                self.notify(crate::i18n::trf("Export failed: {error}", &[("error", &e)]))
            }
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
    fn groups_take_new_layers_and_refuse_paint() {
        let mut a = app();
        a.group_layer(); // Layer 1 in Group 1
        assert_eq!(a.layer, 0);
        assert!(a.doc.layers[0].group);
        a.primary = [9, 9, 9, 255];
        a.press((1, 1), false, Modifiers::NONE);
        a.release();
        assert_eq!(
            a.doc.composite(0)[5],
            [0, 0, 0, 0],
            "painting a group does nothing"
        );
        a.add_layer(); // inside, at the top
        assert_eq!((a.layer, a.doc.layers[a.layer].depth), (2, 1));
        assert_eq!(a.doc.parent(2), Some(0));
        a.set_layer(0);
        a.add_layer(); // a group's block ends past its children
        assert_eq!((a.layer, a.doc.layers[a.layer].depth), (3, 1));
        // the only plain layers are inside: deleting the group isn't allowed
        a.set_layer(0);
        assert!(!a.can_delete_layer());
        a.flatten_group();
        assert_eq!(a.doc.layers.len(), 1);
        assert!(!a.doc.layers[0].group);
        assert!(a.history.undo(&mut a.doc));
        assert_eq!(a.doc.layers.len(), 4);
    }

    #[test]
    fn merge_down_stays_within_a_group() {
        let mut a = app();
        a.group_layer();
        a.set_layer(1);
        a.add_layer();
        assert!(a.can_merge_down(), "two layers side by side in a group");
        a.set_layer(1);
        assert!(!a.can_merge_down(), "the layer below is the group header");
    }

    #[test]
    fn blend_mode_is_undoable() {
        use crate::blend::BlendMode;
        let mut a = app();
        a.set_blend(0, BlendMode::Multiply);
        assert_eq!(a.doc.layers[0].blend, BlendMode::Multiply);
        assert!(a.history.undo(&mut a.doc));
        assert_eq!(a.doc.layers[0].blend, BlendMode::Normal);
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
    fn tags_from_range_are_undoable_and_clamped() {
        let mut a = app();
        for _ in 0..3 {
            a.add_frame();
        }
        a.set_frame(1);
        a.extend_range(2);
        assert_eq!(a.selected_frames(), (1, 2));
        let t = a.add_tag();
        assert_eq!((a.doc.tags[t].from, a.doc.tags[t].to), (1, 2));
        assert_eq!(a.selected_frames(), (2, 2), "range cleared");
        let mut edited = a.doc.tags[t].clone();
        edited.name = "  ".into();
        edited.to = 99;
        a.update_tag(t, edited);
        assert_eq!(a.doc.tags[t].name, "Tag 1", "blank names are ignored");
        assert_eq!(a.doc.tags[t].to, 3, "clamped to the last frame");
        a.delete_tag(t);
        assert!(a.doc.tags.is_empty());
        a.undo();
        assert_eq!(a.doc.tags.len(), 1);
    }

    #[test]
    fn playback_loops_the_chosen_tag() {
        use crate::document::Direction;
        let mut a = app();
        for _ in 0..3 {
            a.add_frame();
        }
        a.set_delay(100, true);
        a.set_frame(1);
        a.extend_range(3);
        let t = a.add_tag();
        let mut tag = a.doc.tags[t].clone();
        tag.direction = Direction::PingPong;
        a.update_tag(t, tag);
        a.play_tag = Some(t);
        a.set_frame(0); // outside the tag: playback starts at its beginning
        a.toggle_playback(0.0);
        let mut seen = vec![a.frame];
        for i in 1..6 {
            // sample mid-step: exact boundaries are at the mercy of rounding
            a.tick_playback(i as f64 * 0.1 + 0.05);
            seen.push(a.frame);
        }
        assert_eq!(seen, vec![1, 2, 3, 2, 1, 2]);
    }

    #[test]
    fn linking_cels_is_undoable() {
        let mut a = app();
        a.add_frame();
        a.link_cel(1, 0);
        assert!(a.doc.linked_to_previous(1, 0));
        a.unlink_cel(1, 0);
        assert!(!a.doc.linked_to_previous(1, 0));
        a.undo();
        assert!(a.doc.linked_to_previous(1, 0));
        a.duplicate_frame_linked();
        assert_eq!(a.doc.link_count(2, 0), 3);
        a.set_cel_opacity(2, 0, 100);
        assert_eq!(a.doc.cel(2, 0).opacity, 100);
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
