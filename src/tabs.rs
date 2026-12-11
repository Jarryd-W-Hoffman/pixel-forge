//! Several files open at once, one per tab.
//!
//! The tab you're working in lives in `App`'s own fields (`doc`,
//! `history`, `selection` …), so the rest of the editor never needs to know
//! about tabs. The others wait in `App::tabs` as [`Tab`]s; switching swaps
//! the current state out into its slot and the chosen tab's state in.

use crate::i18n::tr;
use std::path::PathBuf;

use eframe::egui::{self, Color32, RichText, Ui};

use crate::app::App;
use crate::canvas::{Tiled, View};
use crate::document::Document;
use crate::files::Pending;
use crate::history::History;
use crate::selection::Sel;

/// A tab you aren't working in right now.
pub struct Tab {
    pub id: u64,
    pub doc: Document,
    pub frame: usize,
    pub layer: usize,
    pub history: History,
    pub modified: bool,
    pub path: Option<PathBuf>,
    pub name: String,
    pub revision: u64,
    pub autosaved_revision: u64,
    pub dirty_since: Option<f64>,
    pub selection: Option<Sel>,
    pub view: View,
    pub tiled: Tiled,
    pub range: Option<(usize, usize)>,
    pub play_tag: Option<usize>,
    pub loop_frames: Option<(usize, usize)>,
    pub palette_range: Option<(usize, usize)>,
    pub audio: Option<crate::audio::Audio>,
}

/// A new tab's id: also names its autosave, so it must not clash with
/// one left behind by an earlier run.
pub fn fresh_id() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    // (the browser has no system clock through std)
    #[cfg(target_arch = "wasm32")]
    let now = (js_sys::Date::now() * 1000.0) as u64;
    #[cfg(not(target_arch = "wasm32"))]
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_micros() as u64)
        .unwrap_or(0);
    now.wrapping_add(NEXT.fetch_add(1, Ordering::Relaxed))
}

/// The autosave slot of tab `id`.
pub fn slot(id: u64) -> String {
    format!("{id:x}")
}

impl App {
    /// Move the current tab's state out, leaving a fresh, empty one.
    fn take_tab(&mut self) -> Tab {
        let budget = self.settings.prefs.undo_bytes();
        Tab {
            id: std::mem::replace(&mut self.tab_id, fresh_id()),
            doc: std::mem::replace(&mut self.doc, Document::new(1, 1)),
            frame: std::mem::take(&mut self.frame),
            layer: std::mem::take(&mut self.layer),
            history: std::mem::replace(&mut self.history, History::with_budget(200, budget)),
            modified: std::mem::take(&mut self.modified),
            path: self.path.take(),
            name: std::mem::replace(&mut self.name, "Untitled".into()),
            revision: std::mem::take(&mut self.revision),
            autosaved_revision: std::mem::take(&mut self.autosaved_revision),
            dirty_since: self.dirty_since.take(),
            selection: self.selection.take(),
            view: std::mem::take(&mut self.view),
            tiled: std::mem::take(&mut self.tiled),
            range: self.range.take(),
            play_tag: self.play_tag.take(),
            loop_frames: self.loop_frames.take(),
            palette_range: self.palette_range.take(),
            audio: {
                self.player.stop();
                self.audio.take()
            },
        }
    }

    /// Make `t` the current tab.
    fn put_tab(&mut self, t: Tab) {
        self.tab_id = t.id;
        self.doc = t.doc;
        self.frame = t.frame;
        self.layer = t.layer;
        self.history = t.history;
        self.modified = t.modified;
        self.path = t.path;
        self.name = t.name;
        self.revision = t.revision;
        self.autosaved_revision = t.autosaved_revision;
        self.dirty_since = t.dirty_since;
        self.selection = t.selection;
        self.view = t.view;
        self.tiled = t.tiled;
        self.range = t.range;
        self.play_tag = t.play_tag;
        self.loop_frames = t.loop_frames;
        self.palette_range = t.palette_range;
        self.audio = t.audio;
        self.synced_revision = self.revision;
        self.sync_at = None;
        // everything else is about the canvas on screen: start afresh
        self.gesture = None;
        self.floating = None;
        self.playback = crate::anim::Playback::default();
        self.image_filled.clear();
        self.renaming = None;
        self.menu_target = None;
        self.outline_cache = None;
        self.texture = None;
        self.damage = None;
        self.dirty = true;
        self.preview_stale = self.preview.is_some();
    }

    /// Put the current tab's work down safely before leaving it.
    fn settle(&mut self) {
        self.cancel_gesture();
        self.commit_floating();
        self.autosave_now();
    }

    pub fn switch_tab(&mut self, i: usize) {
        if i == self.active || i >= self.tabs.len() {
            return;
        }
        self.settle();
        let current = self.take_tab();
        self.tabs[self.active] = Some(current);
        let next = self.tabs[i].take().expect("only the active slot is empty");
        self.put_tab(next);
        self.active = i;
    }

    /// Next (`1`) or previous (`-1`) tab, wrapping around.
    pub fn cycle_tab(&mut self, dir: i32) {
        let n = self.tabs.len() as i32;
        self.switch_tab((self.active as i32 + dir).rem_euclid(n) as usize);
    }

    /// An untouched, empty, never-saved canvas: opening a file replaces
    /// it rather than leaving it behind in its own tab.
    pub fn is_blank(&self) -> bool {
        self.path.is_none()
            && self.revision == 0
            && !self.modified
            && self.doc.frames.len() == 1
            && self.doc.layers.len() == 1
            && self.doc.images.iter().all(|i| i.iter().all(|p| p[3] == 0))
    }

    /// Show `doc` in a new tab (or in this one, if it's blank).
    pub fn open_tab(&mut self, doc: Document, path: Option<PathBuf>, name: String) {
        if !self.is_blank() {
            self.settle();
            let current = self.take_tab();
            self.tabs[self.active] = Some(current);
            self.tabs.push(None);
            self.active = self.tabs.len() - 1;
            self.put_tab_fresh();
        }
        self.set_document(doc, path, name);
    }

    /// After `take_tab`: the fresh state it left is the new tab.
    fn put_tab_fresh(&mut self) {
        self.gesture = None;
        self.floating = None;
        self.playback = crate::anim::Playback::default();
        self.preview_stale = self.preview.is_some();
    }

    /// The tab (index) that has this file open.
    pub fn tab_with(&self, path: &std::path::Path) -> Option<usize> {
        let same = |p: &Option<PathBuf>| {
            p.as_deref().is_some_and(|p| {
                p == path
                    || std::fs::canonicalize(p).ok() == std::fs::canonicalize(path).ok()
                        && path.exists()
            })
        };
        (0..self.tabs.len()).find(|&i| match &self.tabs[i] {
            None => same(&self.path),
            Some(t) => same(&t.path),
        })
    }

    /// Name and unsaved flag of tab `i`.
    pub fn tab_label(&self, i: usize) -> (&str, bool, Option<&PathBuf>) {
        match &self.tabs[i] {
            None => (&self.name, self.modified, self.path.as_ref()),
            Some(t) => (&t.name, t.modified, t.path.as_ref()),
        }
    }

    /// The first tab with unsaved changes, if any.
    pub fn first_modified_tab(&self) -> Option<usize> {
        (0..self.tabs.len()).find(|&i| self.tab_label(i).1)
    }

    /// Close the current tab without asking (see `request`). The last tab
    /// leaves an empty canvas of the same size behind.
    pub fn close_tab_now(&mut self) {
        if let Some(st) = &self.storage {
            self.autosaver.clear(st, slot(self.tab_id));
        }
        if self.tabs.len() == 1 {
            let mut doc = Document::new(self.doc.width, self.doc.height);
            doc.palette = self.doc.palette.clone();
            self.take_tab();
            self.put_tab_fresh();
            self.set_document(doc, None, "Untitled".into());
            return;
        }
        self.tabs.remove(self.active);
        self.active = self.active.min(self.tabs.len() - 1);
        let next = self.tabs[self.active]
            .take()
            .expect("only the closed tab's slot was empty");
        self.put_tab(next);
    }

    /// Write the current tab's autosave now if it has changes that aren't
    /// in one yet (before switching away from it).
    pub fn autosave_now(&mut self) {
        if self.revision == self.autosaved_revision || self.settings.prefs.autosave_secs == 0 {
            return;
        }
        if let Some(st) = &self.storage {
            // written on the autosave thread: only the copy happens here
            self.autosaver
                .write(st, slot(self.tab_id), self.doc.clone(), self.path.clone());
        }
        self.autosaved_revision = self.revision;
        self.dirty_since = None;
    }

    /// The strip of tabs under the menu bar.
    pub fn tab_bar(&mut self, ui: &mut Ui) {
        let mut switch = None;
        let mut close = None;
        egui::ScrollArea::horizontal()
            .id_salt("tabs")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for i in 0..self.tabs.len() {
                        let (name, modified, path) = self.tab_label(i);
                        let active = i == self.active;
                        let text = format!("{name}{}", if modified { " •" } else { "" });
                        let tip = path
                            .map(|p| p.display().to_string())
                            .unwrap_or_else(|| "Not saved yet".into());
                        let frame = egui::Frame::new()
                            .fill(if active {
                                ui.visuals().selection.bg_fill.gamma_multiply(0.55)
                            } else {
                                ui.visuals().faint_bg_color
                            })
                            .corner_radius(egui::CornerRadius {
                                nw: 5,
                                ne: 5,
                                sw: 0,
                                se: 0,
                            })
                            .inner_margin(egui::Margin::symmetric(8, 3));
                        frame.show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let label = RichText::new(text).color(if active {
                                    Color32::WHITE
                                } else {
                                    ui.visuals().weak_text_color()
                                });
                                let r = ui
                                    .add(egui::Label::new(label).sense(egui::Sense::click()))
                                    .on_hover_text(tip);
                                if r.clicked() {
                                    switch = Some(i);
                                }
                                if r.middle_clicked() {
                                    close = Some(i);
                                }
                                let x = ui
                                    .add(egui::Button::new("×").small().frame(false))
                                    .on_hover_text(tr("Close tab"));
                                if x.clicked() {
                                    close = Some(i);
                                }
                            });
                        });
                    }
                    if ui
                        .add(egui::Button::new("+").small().frame(false))
                        .on_hover_text(tr("New canvas"))
                        .clicked()
                    {
                        self.request(Pending::New);
                    }
                });
            });
        if let Some(i) = switch {
            self.switch_tab(i);
        }
        if let Some(i) = close {
            self.switch_tab(i);
            self.request(Pending::CloseTab);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::TRANSPARENT;

    const RED: [u8; 4] = [255, 0, 0, 255];

    fn scribble(a: &mut App, p: (i32, i32)) {
        a.press(p, false, egui::Modifiers::NONE);
        a.release();
    }

    #[test]
    fn tabs_keep_their_own_work() {
        let mut a = App::with_document(Document::new(4, 4));
        a.primary = RED;
        scribble(&mut a, (0, 0));
        a.open_tab(Document::new(8, 2), None, "second".into());
        assert_eq!(a.tabs.len(), 2);
        assert_eq!(a.active, 1);
        assert_eq!((a.doc.width, a.name.as_str()), (8, "second"));
        assert!(!a.history.can_undo(), "a new tab has its own history");
        scribble(&mut a, (7, 1));
        a.switch_tab(0);
        assert_eq!(a.doc.width, 4);
        assert_eq!(a.doc.buffer(0, 0)[0], RED);
        assert!(a.modified);
        a.undo();
        assert_eq!(a.doc.buffer(0, 0)[0], TRANSPARENT, "undo is per tab");
        a.cycle_tab(1);
        assert_eq!(a.doc.buffer(0, 0)[15], RED, "the other tab is untouched");
        a.cycle_tab(1);
        assert_eq!(a.active, 0);
    }

    #[test]
    fn a_blank_canvas_is_replaced_not_kept() {
        let mut a = App::with_document(Document::new(4, 4));
        assert!(a.is_blank());
        a.open_tab(Document::new(8, 8), None, "art".into());
        assert_eq!(a.tabs.len(), 1);
        assert_eq!(a.name, "art");
    }

    #[test]
    fn closing_tabs() {
        let mut a = App::with_document(Document::new(4, 4));
        scribble(&mut a, (0, 0));
        // saved files, so neither counts as a blank canvas to replace
        a.open_tab(Document::new(8, 8), Some("/tmp/b.pxf".into()), "b".into());
        a.open_tab(Document::new(9, 9), Some("/tmp/c.pxf".into()), "c".into());
        a.switch_tab(1);
        // closing a tab with unsaved work asks first
        scribble(&mut a, (1, 1));
        a.request(Pending::CloseTab);
        assert!(matches!(a.dialog, Some(crate::files::Dialog::Unsaved(_))));
        a.dialog = None;
        a.close_tab_now();
        assert_eq!(a.tabs.len(), 2);
        assert_eq!(a.name, "c", "the next tab along takes over");
        a.request(Pending::CloseTab); // no changes: closes straight away
        assert_eq!((a.tabs.len(), a.active), (1, 0));
        assert_eq!(a.doc.width, 4);
        // the last tab leaves an empty canvas of its size
        a.close_tab_now();
        assert_eq!(a.tabs.len(), 1);
        assert!(a.is_blank());
        assert_eq!(a.doc.width, 4);
    }

    #[test]
    fn quitting_asks_about_each_unsaved_tab() {
        let mut a = App::with_document(Document::new(4, 4));
        scribble(&mut a, (0, 0));
        a.open_tab(Document::new(8, 8), Some("/tmp/b.pxf".into()), "b".into());
        a.open_tab(Document::new(9, 9), None, "c".into());
        scribble(&mut a, (0, 0));
        a.switch_tab(1); // the tab without changes
        a.request(Pending::Quit);
        assert_eq!(a.active, 0, "goes to the first unsaved tab to ask");
        assert!(matches!(
            a.dialog,
            Some(crate::files::Dialog::Unsaved(Pending::Quit))
        ));
        a.dialog = None;
        a.discard_and_run(Pending::Quit);
        assert_eq!(a.active, 2, "then the next");
        assert!(!a.close_now);
        a.dialog = None;
        a.discard_and_run(Pending::Quit);
        assert!(a.close_now);
    }

    #[test]
    fn tab_autosaves_are_separate() {
        let st = crate::settings::temp_storage("tab-autosave");
        let mut a = App::with_document(Document::new(4, 4));
        a.storage = Some(st.clone());
        scribble(&mut a, (0, 0));
        a.open_tab(Document::new(8, 8), None, "b".into()); // autosaves tab 1
        scribble(&mut a, (0, 0));
        a.switch_tab(0); // autosaves tab 2
        a.autosaver.flush(); // (they're written on a thread of their own)
        assert_eq!(crate::settings::read_autosaves(&st).len(), 2);
        a.close_tab_now(); // discards tab 1's work and its autosave
        a.autosaver.flush();
        let left = crate::settings::read_autosaves(&st);
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].doc.width, 8);
    }
}
