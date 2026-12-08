//! Document lifecycle: new, open, save, resize, recent files, autosave,
//! and the "save changes?" guard in front of anything that would lose work.

use std::path::{Path, PathBuf};

use eframe::egui;

use crate::app::App;
use crate::document::Document;
use crate::history::Edit;
use crate::settings::{self, Recovery};
use crate::{io, palette};

/// Something that replaces or closes the document, and so may need the
/// unsaved-changes prompt first.
#[derive(Clone, Debug, PartialEq)]
pub enum Pending {
    New,
    Open(Option<PathBuf>),
    /// Import a sprite sheet, cut by a grid (or by its JSON when `None`).
    ImportSheet {
        path: PathBuf,
        grid: Option<crate::import::Grid>,
    },
    Quit,
}

pub enum Dialog {
    Unsaved(Pending),
    NewDocument {
        width: u32,
        height: u32,
    },
    Resize {
        width: u32,
        height: u32,
        anchor: (u8, u8),
    },
    Recover(Box<Recovery>),
    ExportAnimation {
        gif: bool,
        scale: u32,
        columns: usize,
        /// The loop to export (a tag), or every frame.
        tag: Option<usize>,
        /// Write Aseprite-format JSON beside a sprite sheet.
        json: bool,
    },
    EditTag {
        index: usize,
        tag: crate::document::Tag,
    },
    /// Choose how to cut a sprite sheet into frames.
    ImportSheet {
        path: PathBuf,
        size: (u32, u32),
        grid: crate::import::Grid,
        /// Use the Aseprite-format JSON beside the image (when there is one).
        use_json: bool,
        has_json: bool,
    },
    About,
}

pub fn display_name(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Untitled".into())
}

impl App {
    /// Record that the document changed (for the title, the unsaved
    /// prompt and autosave).
    pub fn mark_modified(&mut self) {
        self.modified = true;
        self.revision += 1;
    }

    /// Mark the current state as matching what's on disk.
    fn mark_saved(&mut self) {
        self.modified = false;
        self.autosaved_revision = self.revision;
        self.dirty_since = None;
        if let Some(st) = &self.storage {
            settings::clear_autosave(st);
        }
    }

    /// Replace the whole document, resetting everything tied to the old one.
    pub fn set_document(&mut self, doc: Document, path: Option<PathBuf>, name: String) {
        self.doc = doc;
        self.path = path;
        self.name = name;
        self.frame = 0;
        self.layer = 0;
        self.history.clear();
        self.gesture = None;
        self.selection = None;
        self.floating = None;
        self.playback = crate::anim::Playback::default();
        self.image_filled.clear();
        self.range = None;
        self.play_tag = None;
        self.preview = None;
        self.texture = None;
        self.dirty = true;
        self.view.fit_pending = true;
        self.mark_saved();
    }

    /// Run `action`, asking to save first if there are unsaved changes.
    pub fn request(&mut self, action: Pending) {
        self.cancel_gesture();
        self.commit_floating();
        if self.modified {
            self.dialog = Some(Dialog::Unsaved(action));
        } else {
            self.run(action);
        }
    }

    /// Carry out an action once any unsaved changes are dealt with.
    pub fn run(&mut self, action: Pending) {
        match action {
            Pending::New => {
                self.dialog = Some(Dialog::NewDocument {
                    width: self.doc.width,
                    height: self.doc.height,
                });
            }
            Pending::Open(Some(path)) => self.open_path(&path),
            Pending::Open(None) => {
                let picked = rfd::FileDialog::new()
                    .add_filter(
                        "Everything Pixel Forge opens",
                        &["pxf", "aseprite", "ase", "png", "gif", "json"],
                    )
                    .add_filter("Pixel Forge project", &["pxf"])
                    .add_filter("Aseprite file", &["aseprite", "ase"])
                    .add_filter("Image or animated GIF", &["png", "gif"])
                    .add_filter("Sprite sheet data (Aseprite JSON)", &["json"])
                    .pick_file();
                if let Some(path) = picked {
                    self.open_path(&path);
                }
            }
            Pending::ImportSheet { path, grid } => {
                let result = match grid {
                    Some(g) => crate::import::import_sheet_grid(&path, g),
                    None => crate::import::import_sheet_with_json(&path),
                };
                match result {
                    Ok(doc) => {
                        let n = doc.frames.len();
                        self.set_document(doc, None, display_name(&path));
                        self.notify(format!("Imported {n} frames from {}", path.display()));
                    }
                    Err(e) => self.notify(format!("Couldn't import {}: {e}", path.display())),
                }
            }
            Pending::Quit => {
                if let Some(st) = &self.storage {
                    settings::clear_autosave(st);
                }
                self.close_now = true;
            }
        }
    }

    pub fn new_document(&mut self, width: u32, height: u32) {
        let (w, h) = (width.clamp(1, io::MAX_SIZE), height.clamp(1, io::MAX_SIZE));
        self.set_document(Document::new(w, h), None, "Untitled".into());
    }

    /// Open a `.pxf` project, or import any other image as a new document.
    pub fn open_path(&mut self, path: &Path) {
        match crate::import::open_any(path) {
            Ok(loaded) => {
                if !loaded.palette.is_empty() {
                    self.palette = loaded.palette;
                }
                // anything but a project has no file of ours yet: Save asks where
                let file = loaded.project.then(|| path.to_path_buf());
                self.set_document(loaded.doc, file, display_name(path));
                self.remember(path);
                if loaded.warnings.is_empty() {
                    self.notify(format!("Opened {}", path.display()));
                } else {
                    self.notify(format!(
                        "Opened {}. Note: {}",
                        path.display(),
                        loaded.warnings.join("; ")
                    ));
                }
            }
            Err(e) => {
                if !path.exists() {
                    self.settings.forget(path);
                    self.save_settings();
                }
                self.notify(format!("Couldn't open {}: {e}", path.display()));
            }
        }
    }

    /// Save to the current file, or ask for one. Returns true if saved.
    pub fn save(&mut self) -> bool {
        match self.path.clone() {
            Some(p) => self.save_to(&p),
            None => self.save_as(),
        }
    }

    pub fn save_as(&mut self) -> bool {
        let Some(mut path) = rfd::FileDialog::new()
            .add_filter("Pixel Forge project", &["pxf"])
            .set_file_name(format!("{}.pxf", self.name))
            .save_file()
        else {
            return false;
        };
        if path.extension().is_none() {
            path.set_extension("pxf");
        }
        self.save_to(&path)
    }

    pub fn save_to(&mut self, path: &Path) -> bool {
        self.commit_floating();
        match io::save_pxf(path, &self.doc, &self.palette) {
            Ok(()) => {
                self.path = Some(path.to_path_buf());
                self.name = display_name(path);
                self.mark_saved();
                self.remember(path);
                self.notify(format!("Saved {}", path.display()));
                true
            }
            Err(e) => {
                self.notify(format!("Couldn't save: {e}"));
                false
            }
        }
    }

    fn remember(&mut self, path: &Path) {
        let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        self.settings.push_recent(&abs);
        self.save_settings();
    }

    pub fn save_settings(&self) {
        if let Some(st) = &self.storage {
            self.settings.save(st).ok();
        }
    }

    /// Change the canvas size as one undoable step.
    pub fn resize_canvas(&mut self, width: u32, height: u32, anchor: (u8, u8)) {
        let (w, h) = (width.clamp(1, io::MAX_SIZE), height.clamp(1, io::MAX_SIZE));
        if (w, h) == (self.doc.width, self.doc.height) {
            return;
        }
        self.cancel_gesture();
        self.commit_floating();
        let before = Box::new(self.doc.clone());
        self.doc.resize(w, h, anchor);
        self.history.push(Edit::Document {
            before,
            after: Box::new(self.doc.clone()),
        });
        self.after_structural_change();
        self.mark_modified();
        self.view.fit_pending = true;
    }

    /// Fix up state that may not fit a document whose size or layers changed.
    pub fn after_structural_change(&mut self) {
        let (w, h) = (self.doc.width, self.doc.height);
        if self
            .selection
            .is_some_and(|s| s.x + s.w > w as i32 || s.y + s.h > h as i32)
        {
            self.selection = None;
        }
        self.frame = self.frame.min(self.doc.frames.len() - 1);
        self.layer = self.layer.min(self.doc.layers.len() - 1);
        self.texture = None;
        self.image_filled.clear();
        self.range = None;
        self.renaming = None;
        self.dirty = true;
    }

    pub fn recover(&mut self, r: Recovery) {
        let name = r
            .path
            .as_deref()
            .map(display_name)
            .unwrap_or_else(|| "Untitled".into());
        if !r.palette.is_empty() {
            self.palette = r.palette;
        }
        self.set_document(r.doc, r.path, name);
        // still unsaved: the autosave isn't the user's file
        self.mark_modified();
        self.notify("Recovered unsaved work");
    }

    /// Write an autosave a minute after the first unsaved change.
    pub fn tick_autosave(&mut self, ctx: &egui::Context) {
        if self.revision == self.autosaved_revision || self.storage.is_none() {
            return;
        }
        let now = ctx.input(|i| i.time);
        let since = *self.dirty_since.get_or_insert(now);
        let wait = settings::AUTOSAVE_SECS - (now - since);
        if wait > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
            return;
        }
        if self.gesture.is_some() {
            return; // wait for the stroke to finish
        }
        if let Some(st) = &self.storage {
            if let Err(e) =
                settings::write_autosave(st, &self.doc, &self.palette, self.path.as_deref())
            {
                self.notify(format!("Autosave failed: {e}"));
            }
        }
        self.autosaved_revision = self.revision;
        self.dirty_since = None;
    }

    pub fn load_palette(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Palette", &["hex"])
            .pick_file()
        else {
            return;
        };
        match std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|t| palette::parse_hex(&t))
        {
            Ok(p) if !p.is_empty() => {
                self.notify(format!("Loaded {} colours", p.len()));
                self.palette = p;
            }
            Ok(_) => self.notify("That palette has no colours"),
            Err(e) => self.notify(format!("Couldn't load palette: {e}")),
        }
    }

    pub fn save_palette(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Palette", &["hex"])
            .set_file_name("palette.hex")
            .save_file()
        else {
            return;
        };
        match io::write_atomic(&path, palette::to_hex(&self.palette).as_bytes()) {
            Ok(()) => self.notify(format!("Saved {}", path.display())),
            Err(e) => self.notify(format!("Couldn't save palette: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::temp_storage;

    fn app_with_storage(name: &str) -> App {
        let mut a = App::with_document(Document::new(4, 4));
        a.storage = Some(temp_storage(name));
        a
    }

    fn scribble(a: &mut App) {
        a.press((1, 1), false, egui::Modifiers::NONE);
        a.release();
    }

    #[test]
    fn save_then_open_round_trip() {
        let mut a = app_with_storage("save-open");
        scribble(&mut a);
        assert!(a.modified);
        let path = a.storage.as_ref().unwrap().data.join("art.pxf");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        assert!(a.save_to(&path));
        assert!(!a.modified);
        assert_eq!(a.name, "art");
        assert_eq!(a.settings.recent.len(), 1);

        let mut b = app_with_storage("save-open-2");
        b.open_path(&path);
        assert_eq!(b.doc, a.doc);
        assert_eq!(b.path.as_deref(), Some(path.as_path()));
        assert!(!b.modified);
    }

    #[test]
    fn open_missing_file_is_forgotten() {
        let mut a = app_with_storage("missing");
        let ghost = PathBuf::from("/nonexistent/ghost.pxf");
        a.settings.push_recent(&ghost);
        a.open_path(&ghost);
        assert!(a.settings.recent.is_empty());
        assert_eq!(a.doc.width, 4, "document untouched");
    }

    #[test]
    fn unsaved_changes_prompt_before_new() {
        let mut a = app_with_storage("prompt");
        a.request(Pending::New);
        assert!(matches!(a.dialog, Some(Dialog::NewDocument { .. })));
        a.dialog = None;
        scribble(&mut a);
        a.request(Pending::New);
        assert!(matches!(a.dialog, Some(Dialog::Unsaved(Pending::New))));
    }

    #[test]
    fn quit_clears_autosave_and_closes() {
        let mut a = app_with_storage("quit");
        a.run(Pending::Quit);
        assert!(a.close_now);
    }

    #[test]
    fn new_document_resets_state() {
        let mut a = app_with_storage("new");
        scribble(&mut a);
        a.new_document(64, 2000);
        assert_eq!((a.doc.width, a.doc.height), (64, io::MAX_SIZE));
        assert!(!a.history.can_undo());
        assert!(!a.modified);
        assert_eq!(a.name, "Untitled");
    }

    #[test]
    fn resize_is_undoable() {
        let mut a = app_with_storage("resize");
        a.doc.buffer_mut(0, 0)[0] = [1, 1, 1, 255];
        a.resize_canvas(8, 6, (0, 0));
        assert_eq!((a.doc.width, a.doc.height), (8, 6));
        assert_eq!(a.doc.buffer(0, 0)[0], [1, 1, 1, 255]);
        assert!(a.modified);
        a.history.undo(&mut a.doc);
        assert_eq!((a.doc.width, a.doc.height), (4, 4));
    }

    #[test]
    fn autosave_and_recover() {
        let mut a = app_with_storage("recover");
        scribble(&mut a);
        let st = a.storage.clone().unwrap();
        settings::write_autosave(&st, &a.doc, &a.palette, None).unwrap();
        let r = settings::read_autosave(&st).unwrap();
        let mut b = app_with_storage("recover-2");
        b.recover(r);
        assert_eq!(b.doc, a.doc);
        assert!(b.modified, "recovered work still needs saving");
    }

    #[test]
    fn import_png_has_no_path() {
        let mut a = app_with_storage("import");
        let dir = a.storage.as_ref().unwrap().data.clone();
        std::fs::create_dir_all(&dir).unwrap();
        let png = dir.join("hero.png");
        io::export_png(&Document::new(3, 5), 0, 1, &png).unwrap();
        a.open_path(&png);
        assert_eq!((a.doc.width, a.doc.height), (3, 5));
        assert_eq!(a.path, None);
        assert_eq!(a.name, "hero");
    }
}
