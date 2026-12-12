//! Undo/redo. Pixel edits are stored as patches covering only the changed
//! bounding box of one layer in one frame.

use crate::document::{Document, Rgba};
use crate::i18n::{plural, tr, trf};

#[derive(Clone, Debug, PartialEq)]
pub struct Patch {
    pub frame: usize,
    pub layer: usize,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub before: Vec<Rgba>,
    pub after: Vec<Rgba>,
}

impl Patch {
    /// Diff two full-size buffers. Returns `None` when they are identical.
    pub fn diff(
        doc_w: u32,
        frame: usize,
        layer: usize,
        before: &[Rgba],
        after: &[Rgba],
    ) -> Option<Self> {
        let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
        for (i, (a, b)) in before.iter().zip(after).enumerate() {
            if a != b {
                let (x, y) = (i as u32 % doc_w, i as u32 / doc_w);
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
        if x0 == u32::MAX {
            return None;
        }
        let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
        let crop = |buf: &[Rgba]| {
            let mut v = Vec::with_capacity((w * h) as usize);
            for y in y0..=y1 {
                let s = (y * doc_w + x0) as usize;
                v.extend_from_slice(&buf[s..s + w as usize]);
            }
            v
        };
        Some(Self {
            frame,
            layer,
            x: x0,
            y: y0,
            w,
            h,
            before: crop(before),
            after: crop(after),
        })
    }

    fn write(&self, doc: &mut Document, src: &[Rgba]) {
        let dw = doc.width;
        let buf = doc.buffer_mut(self.frame, self.layer);
        for row in 0..self.h {
            let d = ((self.y + row) * dw + self.x) as usize;
            let s = (row * self.w) as usize;
            buf[d..d + self.w as usize].copy_from_slice(&src[s..s + self.w as usize]);
        }
    }
}

/// Anything that can be undone. Structural edits store whole snapshots,
/// which keeps them simple and is cheap at pixel-art sizes.
#[derive(Clone, Debug)]
pub enum Edit {
    Pixels(Patch),
    Document {
        before: Box<Document>,
        after: Box<Document>,
    },
    /// Slices added, moved, changed or removed. Edits to the same slice
    /// in the slice panel (`merge` set) join into one step.
    Slices {
        before: Vec<crate::slices::Slice>,
        after: Vec<crate::slices::Slice>,
        merge: Option<usize>,
    },
}

impl Edit {
    /// Approximate memory held by this edit, not counting the images of
    /// its snapshots (see [`History::bytes`]).
    fn byte_size(&self) -> usize {
        match self {
            Edit::Pixels(p) => (p.before.len() + p.after.len()) * 4,
            Edit::Document { .. } => 1024,
            Edit::Slices { before, after, .. } => (before.len() + after.len()) * 64,
        }
    }

    fn undo(&self, doc: &mut Document) {
        match self {
            Edit::Pixels(p) => p.write(doc, &p.before),
            Edit::Document { before, .. } => *doc = (**before).clone(),
            Edit::Slices { before, .. } => doc.slices = before.clone(),
        }
    }

    fn redo(&self, doc: &mut Document) {
        match self {
            Edit::Pixels(p) => p.write(doc, &p.after),
            Edit::Document { after, .. } => *doc = (**after).clone(),
            Edit::Slices { after, .. } => doc.slices = after.clone(),
        }
    }

    /// A name for the step, when nothing better was given: what changed.
    pub fn describe(&self) -> String {
        match self {
            Edit::Pixels(_) => tr("Draw").into(),
            Edit::Slices { .. } => tr("Slices").into(),
            Edit::Document { before, after } => describe_change(before, after),
        }
    }
}

/// What changed between two documents, in a few words.
fn describe_change(a: &Document, b: &Document) -> String {
    if (a.width, a.height) != (b.width, b.height) {
        return trf("Canvas size {w}×{h}", &[("w", &b.width), ("h", &b.height)]);
    }
    let (fa, fb) = (a.frames.len(), b.frames.len());
    if fb > fa {
        return plural(fb - fa, "Add frame", "Add {n} frames", &[]);
    }
    if fb < fa {
        return plural(fa - fb, "Delete frame", "Delete {n} frames", &[]);
    }
    let (la, lb) = (a.layers.len(), b.layers.len());
    if lb > la {
        let new = b
            .layers
            .iter()
            .find(|l| !a.layers.iter().any(|o| o.name == l.name));
        return match new {
            Some(l) if lb == la + 1 => trf("Add layer “{name}”", &[("name", &l.name)]),
            _ => plural(lb - la, "Add layer", "Add {n} layers", &[]),
        };
    }
    if lb < la {
        return plural(la - lb, "Delete layer", "Delete {n} layers", &[]);
    }
    if a.tags != b.tags {
        return tr("Tags").into();
    }
    if a.palette != b.palette || a.indexed != b.indexed {
        return tr("Palette").into();
    }
    if a.layers != b.layers {
        return tr("Layers").into();
    }
    if a.slices != b.slices {
        return tr("Slices").into();
    }
    if a.aids != b.aids {
        return tr("Grid and guides").into();
    }
    if a.exports != b.exports {
        return tr("Sync targets").into();
    }
    if a.frames
        .iter()
        .zip(&b.frames)
        .any(|(x, y)| x.delay_ms != y.delay_ms)
    {
        return tr("Frame timing").into();
    }
    tr("Edit pixels").into()
}

/// One undo step: the change, and what to call it.
#[derive(Clone, Debug)]
struct Step {
    edit: Edit,
    label: String,
    /// The selection before and after, for steps that moved it (a moved
    /// block of pixels), so undo and redo put the outline back too.
    selection: Option<(Option<Sel>, Option<Sel>)>,
}

type Sel = crate::selection::Sel;

/// Most memory the undo history may hold before dropping old steps.
pub const BYTE_BUDGET: usize = 256 * 1024 * 1024;

pub struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
    cap: usize,
    budget: usize,
    /// The name for the next step pushed (see [`Self::name_next`]).
    next_label: Option<String>,
}

impl Default for History {
    fn default() -> Self {
        Self::new(200)
    }
}

impl History {
    pub fn new(cap: usize) -> Self {
        Self::with_budget(cap, BYTE_BUDGET)
    }

    pub fn with_budget(cap: usize, budget: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            cap,
            budget,
            next_label: None,
        }
    }

    /// Call the next step pushed `label` (rather than describing it).
    pub fn name_next(&mut self, label: impl Into<String>) {
        self.next_label = Some(label.into());
    }

    /// The steps' names: those done (oldest first), then those undone
    /// (the next to redo first).
    pub fn labels(&self) -> (Vec<&str>, Vec<&str>) {
        (
            self.undo.iter().map(|s| s.label.as_str()).collect(),
            self.redo.iter().rev().map(|s| s.label.as_str()).collect(),
        )
    }

    /// Change how much memory the history may use (from the next step on).
    pub fn set_budget(&mut self, budget: usize) {
        self.budget = budget;
    }

    /// The memory the history keeps that `live` (the document as it is)
    /// doesn't: snapshots share images with each other and with the
    /// document, so each image counts once, and not at all if the
    /// document still has it.
    fn bytes(&self, live: &Document) -> usize {
        let mut seen: std::collections::HashSet<*const Vec<crate::document::Rgba>> =
            live.images.iter().map(std::sync::Arc::as_ptr).collect();
        let mut total = 0;
        for step in self.undo.iter().chain(&self.redo) {
            total += step.edit.byte_size();
            if let Edit::Document { before, after } = &step.edit {
                for img in before.images.iter().chain(&after.images) {
                    if seen.insert(std::sync::Arc::as_ptr(img)) {
                        total += img.len() * 4;
                    }
                }
            }
        }
        total
    }

    /// Add a step; `live` is the document after it (to see what memory
    /// the history really adds).
    pub fn push(&mut self, edit: Edit, live: &Document) {
        let label = self.next_label.take().unwrap_or_else(|| edit.describe());
        if let Edit::Slices {
            after,
            merge: Some(k),
            ..
        } = &edit
        {
            if let Some(Step {
                edit:
                    Edit::Slices {
                        after: top,
                        merge: Some(j),
                        ..
                    },
                ..
            }) = self.undo.last_mut()
            {
                if j == k && self.redo.is_empty() {
                    *top = after.clone();
                    return;
                }
            }
        }
        self.redo.clear();
        self.undo.push(Step {
            edit,
            label,
            selection: None,
        });
        if self.undo.len() > self.cap {
            self.undo.remove(0);
        }
        // keep at least the newest step, however big
        while self.undo.len() > 1 && self.bytes(live) > self.budget {
            self.undo.remove(0);
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self, doc: &mut Document) -> bool {
        let Some(e) = self.undo.pop() else {
            return false;
        };
        e.edit.undo(doc);
        self.redo.push(e);
        true
    }

    pub fn redo(&mut self, doc: &mut Document) -> bool {
        let Some(e) = self.redo.pop() else {
            return false;
        };
        e.edit.redo(doc);
        self.undo.push(e);
        true
    }

    /// Record that the newest step also moved the selection.
    pub fn set_selection(&mut self, before: Option<Sel>, after: Option<Sel>) {
        if let Some(s) = self.undo.last_mut() {
            s.selection = Some((before, after));
        }
    }

    /// The selection to show after the last undo (`redo: false`) or redo,
    /// if that step moved it.
    pub fn stepped_selection(&self, redo: bool) -> Option<Option<Sel>> {
        let (step, pick_after) = if redo {
            (self.undo.last()?, true)
        } else {
            (self.redo.last()?, false)
        };
        let (before, after) = step.selection.clone()?;
        Some(if pick_after { after } else { before })
    }

    /// Where the next undo (or redo) changes pixels, if that's all it
    /// does: its frame, layer and [x0, y0, x1, y1] (so only that part of
    /// the canvas needs drawing again).
    pub fn next_patch(&self, redo: bool) -> Option<(usize, usize, [u32; 4])> {
        let step = if redo {
            self.redo.last()
        } else {
            self.undo.last()
        }?;
        match &step.edit {
            Edit::Pixels(p) if p.w > 0 && p.h > 0 => {
                Some((p.frame, p.layer, [p.x, p.y, p.x + p.w - 1, p.y + p.h - 1]))
            }
            _ => None,
        }
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.next_label = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_crops_to_changed_box() {
        let before = vec![[0; 4]; 16];
        let mut after = before.clone();
        after[5] = [1, 1, 1, 255]; // (1,1)
        after[10] = [2, 2, 2, 255]; // (2,2)
        let p = Patch::diff(4, 0, 0, &before, &after).unwrap();
        assert_eq!((p.x, p.y, p.w, p.h), (1, 1, 2, 2));
        assert_eq!(p.after.len(), 4);
        assert!(Patch::diff(4, 0, 0, &before, &before).is_none());
    }

    #[test]
    fn undo_redo_round_trip() {
        let mut doc = Document::new(4, 4);
        let before = doc.buffer(0, 0).to_vec();
        doc.buffer_mut(0, 0)[7] = [9, 9, 9, 255];
        let after = doc.buffer(0, 0).to_vec();
        let mut h = History::default();
        h.push(
            Edit::Pixels(Patch::diff(4, 0, 0, &before, &after).unwrap()),
            &doc,
        );
        assert!(h.undo(&mut doc));
        assert_eq!(doc.buffer(0, 0), &before[..]);
        assert!(h.redo(&mut doc));
        assert_eq!(doc.buffer(0, 0), &after[..]);
        assert!(!h.redo(&mut doc));
    }

    #[test]
    fn byte_budget_drops_oldest_steps() {
        let mut doc = Document::new(8, 8); // 256 bytes an image
        let mut h = History::with_budget(200, 1200 + 5 * 1024);
        for k in 0..5 {
            // every pixel changes: the old image is the history's alone
            let before = doc.clone();
            doc.buffer_mut(0, 0).fill([k, 0, 0, 255]);
            h.push(
                Edit::Document {
                    before: Box::new(before),
                    after: Box::new(doc.clone()),
                },
                &doc,
            );
        }
        assert!(h.bytes(&doc) <= 1200 + 5 * 1024);
        assert!(h.undo.len() < 5, "{}", h.undo.len());
        assert!(h.undo(&mut doc));
    }

    #[test]
    fn snapshots_share_the_images_they_dont_change() {
        // 8 images of 16 KB each; adding layers changes none of them
        let mut doc = Document::new(64, 64);
        for l in 1..8 {
            doc.add_layer(l, "layer");
        }
        let mut h = History::with_budget(200, 64 * 1024);
        for _ in 0..20 {
            let before = doc.clone();
            let at = doc.layers.len();
            doc.add_layer(at, "more");
            h.push(
                Edit::Document {
                    before: Box::new(before),
                    after: Box::new(doc.clone()),
                },
                &doc,
            );
        }
        assert_eq!(h.undo.len(), 20, "none dropped: the snapshots cost little");
        assert!(h.bytes(&doc) < 64 * 1024);
        for _ in 0..20 {
            assert!(h.undo(&mut doc));
        }
        assert_eq!(doc.layers.len(), 8);
    }

    #[test]
    fn steps_are_named() {
        let mut doc = Document::new(2, 2);
        let mut h = History::default();
        let before = doc.clone();
        doc.add_frame(1);
        doc.add_frame(1);
        h.push(
            Edit::Document {
                before: Box::new(before),
                after: Box::new(doc.clone()),
            },
            &doc,
        );
        let before = doc.clone();
        doc.add_layer(1, "Shading");
        h.push(
            Edit::Document {
                before: Box::new(before),
                after: Box::new(doc.clone()),
            },
            &doc,
        );
        let before = doc.clone();
        doc.tags.push(crate::document::Tag {
            name: "t".into(),
            from: 0,
            to: 0,
            direction: Default::default(),
            colour: [0; 4],
            repeat: 0,
        });
        h.name_next("Tween");
        h.push(
            Edit::Document {
                before: Box::new(before),
                after: Box::new(doc.clone()),
            },
            &doc,
        );
        assert_eq!(
            h.labels(),
            (vec!["Add 2 frames", "Add layer “Shading”", "Tween"], vec![])
        );
        h.undo(&mut doc);
        h.undo(&mut doc);
        assert_eq!(
            h.labels(),
            (vec!["Add 2 frames"], vec!["Add layer “Shading”", "Tween"])
        );
    }

    #[test]
    fn document_edits_and_cap() {
        let mut doc = Document::new(2, 2);
        let mut h = History::new(2);
        for i in 0..3 {
            let before = doc.clone();
            doc.add_layer(doc.layers.len(), format!("L{i}"));
            h.push(
                Edit::Document {
                    before: Box::new(before),
                    after: Box::new(doc.clone()),
                },
                &doc,
            );
        }
        assert_eq!(doc.layers.len(), 4);
        assert!(h.undo(&mut doc));
        assert!(h.undo(&mut doc));
        assert!(!h.undo(&mut doc));
        assert_eq!(doc.layers.len(), 2);
    }
}
