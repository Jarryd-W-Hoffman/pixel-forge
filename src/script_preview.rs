//! The script editor's live preview: while you change a script or its
//! params, it runs on a copy of the sprite (in the background, on the
//! desktop) and the canvas shows the result. Nothing is applied until
//! you press Run.
//!
//! ```text
//! each frame, with the editor open and Preview on:
//!     key = the script's text + its param values + the event
//!     if the document changed (you drew, or ran the script):
//!         hide the preview until the script changes again
//!     if key changed, and it's been still for a moment, and no run is going:
//!         run the script on a copy of the document → show the copy
//! ```

use std::sync::mpsc::{Receiver, TryRecvError};

use eframe::egui;

use crate::app::App;
use crate::document::Document;
use crate::script::{self, Vars};

/// How many steps a preview may take (a run may take far more).
pub const PREVIEW_OPS: u64 = 50_000_000;

/// How long the script must be left alone before it's previewed.
const SETTLE: f64 = 0.25;

type Job = Receiver<Result<Option<Document>, String>>;

#[derive(Default)]
pub struct Preview {
    /// Switched off in the editor.
    pub off: bool,
    /// The sprite as the script would leave it, shown on the canvas.
    pub shown: Option<Document>,
    /// Why the last preview failed.
    pub error: Option<String>,
    /// What the shown preview (or the one running) was made from.
    key: Option<String>,
    /// The key last seen, and when it last changed.
    seen: (String, f64),
    /// The document's revision the preview belongs to.
    rev: u64,
    /// A preview being made, for this revision.
    job: Option<(u64, Job)>,
    /// Take the script as it is to be already shown (for screenshots).
    pub hold: bool,
}

impl Preview {
    pub fn running(&self) -> bool {
        self.job.is_some()
    }
}

/// Run `text` on `doc` away from the window (on the desktop), handing back
/// the changed document, or none if it changed nothing.
fn start(
    text: String,
    doc: Document,
    here: (usize, usize),
    sel: Option<crate::selection::Sel>,
    vars: Vars,
) -> Job {
    let (tx, rx) = std::sync::mpsc::channel();
    let work = move || {
        let r = script::run_limited(&text, &doc, here, sel, &vars, PREVIEW_OPS)
            .map(|o| o.doc)
            .map_err(|(e, _)| {
                if e.starts_with("the script ran too long") {
                    "too slow to preview as you type: press Run to see it".to_string()
                } else {
                    e
                }
            });
        tx.send(r).ok();
    };
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::spawn(work);
    #[cfg(target_arch = "wasm32")]
    work();
    rx
}

impl App {
    /// The document the canvas shows: the preview, while there is one.
    pub fn shown_doc(&self) -> &Document {
        match &self.script_editor.preview.shown {
            Some(d) if self.gesture.is_none() && self.frame < d.frames.len() => d,
            _ => &self.doc,
        }
    }

    pub fn previewing(&self) -> bool {
        self.script_editor.preview.shown.is_some() && self.gesture.is_none()
    }

    /// Keep the preview up to date (call each frame).
    pub fn tick_script_preview(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let want = self.script_editor.open && !self.script_editor.preview.off;
        if !want {
            let p = &mut self.script_editor.preview;
            if p.shown.take().is_some() {
                self.dirty = true;
            }
            p.error = None;
            p.key = None;
            p.job = None;
            return;
        }
        let info = self.editor_info();
        let values = self.editor_values(&info);
        let event = self.script_editor.event.clone();
        let key = format!("{}\u{1}{values:?}\u{1}{event}", self.script_editor.doc.text);
        let revision = self.revision;
        let p = &mut self.script_editor.preview;
        if std::mem::take(&mut p.hold) {
            p.rev = revision;
            p.key = Some(key.clone());
        }
        if p.rev != revision {
            // the document changed: hide the preview until the script does
            p.rev = revision;
            if p.shown.take().is_some() {
                self.dirty = true;
            }
            p.error = None;
            p.job = None;
            if p.key.is_some() {
                p.key = Some(key.clone());
            }
        }
        if p.seen.0 != key {
            p.seen = (key.clone(), now);
        }
        if let Some((rev, rx)) = &p.job {
            match rx.try_recv() {
                Ok(result) => {
                    if *rev == revision {
                        match result {
                            Ok(doc) => {
                                p.shown = doc;
                                p.error = None;
                            }
                            Err(e) => {
                                p.shown = None;
                                p.error = Some(e);
                            }
                        }
                        self.dirty = true;
                    }
                    p.job = None;
                }
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(50));
                }
                Err(TryRecvError::Disconnected) => p.job = None,
            }
        }
        if p.job.is_none() && p.key.as_ref() != Some(&key) {
            if now - p.seen.1 >= SETTLE {
                p.key = Some(key);
                let vars = Vars {
                    params: info
                        .params
                        .iter()
                        .map(|p| p.name.clone())
                        .zip(values)
                        .collect(),
                    event,
                    folder: self.script_folder(&info),
                };
                let job = start(
                    self.script_editor.doc.text.clone(),
                    self.rerun_base().unwrap_or(&self.doc).clone(),
                    (self.frame, self.layer),
                    self.selection.clone(),
                    vars,
                );
                self.script_editor.preview.job = Some((revision, job));
                ctx.request_repaint_after(std::time::Duration::from_millis(30));
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script_editor::Draft;

    /// Tick until the preview settles (it waits for the script to be
    /// still, then runs in the background).
    fn settle(a: &mut App, ctx: &egui::Context) {
        for i in 0..200 {
            let input = egui::RawInput {
                time: Some(i as f64 * 0.1),
                ..Default::default()
            };
            ctx.begin_pass(input);
            a.tick_script_preview(ctx);
            ctx.end_pass().textures_delta.clear();
            if i > 5 && !a.script_editor.preview.running() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("the preview never finished");
    }

    #[test]
    fn previews_without_changing_the_document() {
        let ctx = egui::Context::default();
        let mut a = App::with_document(Document::new(4, 4));
        a.script_editor.doc = Draft::new("t", "sprite.fill(rgb(255, 0, 0));");
        a.script_editor.open = true;
        settle(&mut a, &ctx);
        assert_eq!(a.shown_doc().buffer(0, 0)[0], [255, 0, 0, 255], "shown");
        assert_eq!(a.doc.buffer(0, 0)[0], [0, 0, 0, 0], "not applied");
        assert!(!a.history.can_undo());

        // a mistake: the preview goes, and says why
        a.script_editor.doc.text = "sprite.fill(nope);".into();
        settle(&mut a, &ctx);
        assert!(a.script_editor.preview.shown.is_none());
        assert!(a.script_editor.preview.error.is_some());

        // running applies it, and the preview hides until the script changes
        a.script_editor.doc.text = "sprite.fill(rgb(0, 0, 255));".into();
        settle(&mut a, &ctx);
        assert!(a.previewing());
        a.run_editor_script();
        settle(&mut a, &ctx);
        assert!(!a.previewing(), "the run is the real thing now");
        assert_eq!(a.doc.buffer(0, 0)[0], [0, 0, 255, 255]);

        // after a run, tweaking previews from before it (a rerun undoes
        // it first), so the effect isn't shown twice
        a.script_editor.doc.text = "sprite.set(0, 0, rgb(9, 9, 9));".into();
        settle(&mut a, &ctx);
        assert_eq!(a.shown_doc().buffer(0, 0)[0], [9, 9, 9, 255]);
        assert_eq!(
            a.shown_doc().buffer(0, 0)[1],
            [0, 0, 0, 0],
            "not the run's blue"
        );

        // switched off: nothing shown
        a.script_editor.doc.text = "sprite.fill(rgb(0, 255, 0));".into();
        a.script_editor.preview.off = true;
        settle(&mut a, &ctx);
        assert!(!a.previewing());
    }
}
