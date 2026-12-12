//! Document lifecycle: new, open, save, resize, recent files, autosave,
//! and the "save changes?" guard in front of anything that would lose work.

use std::path::{Path, PathBuf};

use eframe::egui;

use crate::app::App;
use crate::document::Document;
use crate::history::Edit;
use crate::settings::{self, Recovery};
use crate::{io, palette};

/// Seconds of no edits before autosave writes, however long the interval.
const IDLE_AUTOSAVE_SECS: f64 = 3.0;

/// Seconds until the next autosave is due (≤ 0: now), given the interval,
/// how long the work has been unsaved and how long since the last edit.
fn autosave_wait(every: f64, unsaved_for: f64, idle_for: f64) -> f64 {
    (every - unsaved_for).min(IDLE_AUTOSAVE_SECS - idle_for)
}

/// Something done to the documents. Closing a tab or quitting may need
/// the unsaved-changes prompt first; the rest open new tabs.
#[derive(Clone, Debug, PartialEq)]
pub enum Pending {
    New,
    CloseTab,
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
    GridSettings(crate::aids::Grid),
    Ramp(crate::ramp::RampOptions),
    Tween(crate::tween::TweenOptions),
    Timing(crate::timing::TimingOptions),
    PaletteFromImage(Box<crate::palette_tools::FromImage>),
    /// Check palette, with its closeness limit.
    PaletteCheck(f32),
    Normals(crate::normals::NormalOptions),
    /// A colour adjustment, previewed on `original`'s copy as it changes.
    Adjust {
        adj: crate::adjust::Adjustment,
        target: crate::adjust::Target,
        original: Box<crate::document::Document>,
        shown: Option<(crate::adjust::Adjustment, crate::adjust::Target)>,
    },
    NewDocument {
        width: u32,
        height: u32,
    },
    Resize {
        width: u32,
        height: u32,
        anchor: (u8, u8),
    },
    /// Autosaves found at startup, one per tab that had unsaved work.
    Recover(Vec<Recovery>),
    Preferences {
        page: PrefsPage,
        /// The shortcut waiting for a key press.
        recording: Option<crate::keymap::Action>,
        /// Only list shortcuts whose name contains this.
        filter: String,
    },
    ExportAnimation {
        kind: crate::io::ExportKind,
        /// The scale (for every kind) and the sheet's layout.
        sheet: crate::sheet::SheetOptions,
        /// The loop to export (a tag), or every frame.
        tag: Option<usize>,
        /// Write Aseprite-format JSON beside a sprite sheet.
        json: bool,
        /// A colour variant to export instead of the original.
        variant: Option<usize>,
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
    ReplaceColour {
        from: crate::document::Rgba,
        to: crate::document::Rgba,
        tolerance: u8,
        scope: crate::colour::Scope,
    },
    /// Convert to indexed mode.
    Reduce {
        colours: usize,
        dither: crate::colour::Dither,
        original: Box<crate::document::Document>,
        shown: Option<(usize, crate::colour::Dither)>,
    },
    Variants {
        variants: Vec<crate::variants::Variant>,
        selected: Option<usize>,
        original: Box<crate::document::Document>,
        shown: Option<(Vec<crate::variants::Variant>, Option<usize>)>,
        hue: i32,
    },
    Indexed {
        dither: crate::colour::Dither,
        /// Pixels that aren't palette colours yet.
        changes: usize,
    },
    EditColour {
        index: usize,
        colour: crate::document::Rgba,
        /// The hex field as typed.
        hex: String,
    },
    Transform {
        degrees: f32,
        percent: f32,
        how: crate::transform::Resample,
    },
    /// New tilemap layer, or convert the current layer (`convert`).
    Tilemap {
        convert: bool,
        tile_w: u32,
        tile_h: u32,
    },
    Outline {
        colour: crate::document::Rgba,
        place: crate::transform::OutlinePlace,
        shape: crate::transform::OutlineShape,
        frames: crate::anim_helpers::FrameScope,
    },
    Smear(crate::anim_helpers::SmearOptions),
    HueShift(crate::ramp::HueShift),
    LipSync(Box<crate::anim_helpers::LipSync>),
    /// A script's params, asked for before it runs.
    ScriptParams {
        info: Box<crate::script::ScriptInfo>,
        values: Vec<crate::script_params::Value>,
    },
    /// What a script printed, or the error that stopped it.
    ScriptOutput {
        title: String,
        text: String,
        failed: bool,
    },
    /// Game-engine sync targets, being edited.
    Sync {
        exports: crate::sync::Exports,
    },
    /// Download a palette from Lospec.
    Lospec {
        input: String,
        error: Option<String>,
    },
    About,
}

impl Dialog {
    /// Dialogs that change the picture: they open beside the canvas, not
    /// over it, so the art (and any live preview) can be seen.
    pub fn changes_picture(&self) -> bool {
        matches!(
            self,
            Dialog::Outline { .. }
                | Dialog::Adjust { .. }
                | Dialog::Reduce { .. }
                | Dialog::Variants { .. }
                | Dialog::ReplaceColour { .. }
                | Dialog::HueShift(_)
                | Dialog::Normals(_)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrefsPage {
    General,
    Look,
    Shortcuts,
}

/// A downloaded Lospec palette (name, author, colours), or why not.
pub type LospecResult = Result<(String, String, Vec<crate::document::Rgba>), String>;

/// Download a palette from lospec.com (blocking: run it on a thread).
#[cfg(target_arch = "wasm32")]
pub fn fetch_lospec(_slug: &str) -> LospecResult {
    Err("Lospec downloads are in the desktop app".into())
}

/// Download a palette from lospec.com (blocking: run it on a thread).
#[cfg(not(target_arch = "wasm32"))]
pub fn fetch_lospec(slug: &str) -> LospecResult {
    // ring builds everywhere with just a C compiler (aws-lc-rs needs cmake).
    // Its deprecation is about post-quantum key exchange, which doesn't
    // matter for fetching a public palette.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(20)))
        .build()
        .new_agent();
    let mut resp = agent
        .get(palette::lospec_url(slug))
        .header(
            "User-Agent",
            concat!("pixel-forge/", env!("CARGO_PKG_VERSION")),
        )
        .call()
        .map_err(|e| match e {
            ureq::Error::StatusCode(404) => format!("Lospec has no palette called \"{slug}\""),
            e => format!("couldn't reach Lospec ({e})"),
        })?;
    let body = resp
        .body_mut()
        .read_to_vec()
        .map_err(|e| format!("the download stopped ({e})"))?;
    let json: serde_json::Value = serde_json::from_slice(&body)
        .map_err(|_| format!("Lospec has no palette called \"{slug}\""))?;
    palette::parse_lospec(&json)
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
    pub fn mark_saved(&mut self) {
        self.modified = false;
        self.autosaved_revision = self.revision;
        self.dirty_since = None;
        if let Some(st) = &self.storage {
            self.autosaver.clear(st, crate::tabs::slot(self.tab_id));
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
        self.loop_frames = None;
        self.clear_audio();
        self.preview = None;
        self.texture = None;
        self.dirty = true;
        self.view.fit_pending = true;
        self.mark_saved();
    }

    /// Run `action`, asking to save first if it would close a tab with
    /// unsaved changes.
    pub fn request(&mut self, action: Pending) {
        self.cancel_gesture();
        self.commit_floating();
        let closes = matches!(action, Pending::CloseTab | Pending::Quit);
        if closes && self.modified {
            self.dialog = Some(Dialog::Unsaved(action));
        } else {
            self.run(action);
        }
    }

    /// "Don't save": drop this tab's changes, then carry on.
    pub fn discard_and_run(&mut self, action: Pending) {
        self.modified = false;
        if let Some(st) = &self.storage {
            self.autosaver.clear(st, crate::tabs::slot(self.tab_id));
        }
        self.run(action);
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
            Pending::CloseTab => self.close_tab_now(),
            Pending::Open(Some(path)) => self.open_path(&path),
            Pending::Open(None) if crate::platform::WEB => self.web_open(),
            Pending::Open(None) => {
                let picked = crate::platform::FileDialog::new()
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
                        self.open_tab(doc, None, display_name(&path));
                        self.notify(crate::i18n::trf(
                            "Imported {n} frames from {file}",
                            &[("n", &n), ("file", &path.display())],
                        ));
                    }
                    Err(e) => self.notify(crate::i18n::trf(
                        "Couldn't import {file}: {error}",
                        &[("file", &path.display()), ("error", &e)],
                    )),
                }
            }
            Pending::Quit => {
                // ask about each tab with unsaved work in turn
                if let Some(i) = self.first_modified_tab() {
                    self.switch_tab(i);
                    self.dialog = Some(Dialog::Unsaved(Pending::Quit));
                    return;
                }
                if let Some(st) = &self.storage {
                    settings::clear_all_autosaves(st);
                }
                self.close_now = true;
            }
        }
    }

    pub fn new_document(&mut self, width: u32, height: u32) {
        let (w, h) = (width.clamp(1, io::MAX_SIZE), height.clamp(1, io::MAX_SIZE));
        let mut doc = Document::new(w, h);
        doc.palette = self.doc.palette.clone(); // your palette carries over
        self.open_tab(doc, None, "Untitled".into());
    }

    /// Open a `.pxf` project, or import any other image as a new document.
    pub fn open_path(&mut self, path: &Path) {
        if let Some(i) = self.tab_with(path) {
            self.switch_tab(i);
            self.notify(crate::i18n::trf(
                "{file} is already open",
                &[("file", &path.display())],
            ));
            return;
        }
        match crate::import::open_any(path) {
            Ok(mut loaded) => {
                if !loaded.own_palette {
                    loaded.doc.palette = self.doc.palette.clone();
                }
                // anything but a project has no file of ours yet: Save asks where
                let file = loaded.project.then(|| path.to_path_buf());
                self.open_tab(loaded.doc, file, display_name(path));
                self.queue_event("open");
                self.remember(path);
                if loaded.warnings.is_empty() {
                    self.notify(crate::i18n::trf(
                        "Opened {file}",
                        &[("file", &path.display())],
                    ));
                } else {
                    self.notify(crate::i18n::trf(
                        "Opened {file}. Note: {notes}",
                        &[
                            ("file", &path.display()),
                            ("notes", &(loaded.warnings.join("; "))),
                        ],
                    ));
                }
            }
            Err(e) => {
                if !path.exists() {
                    self.settings.forget(path);
                    self.save_settings();
                }
                self.notify(crate::i18n::trf(
                    "Couldn't open {file}: {error}",
                    &[("file", &path.display()), ("error", &e)],
                ));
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
        if crate::platform::WEB {
            return self.web_save();
        }
        let ext = if self.path.as_deref().is_some_and(io::is_ase) {
            "aseprite"
        } else {
            "pxf"
        };
        let Some(mut path) = crate::platform::FileDialog::new()
            .add_filter("Pixel Forge project", &["pxf"])
            .add_filter("Aseprite file", &["aseprite", "ase"])
            .set_file_name(format!("{}.{ext}", self.name))
            .save_file()
        else {
            return false;
        };
        if path.extension().is_none() {
            path.set_extension("pxf");
        }
        self.save_to(&path)
    }

    /// Save to `path`, in the layout of the file already there (or the
    /// preference, for a new file).
    pub fn save_to(&mut self, path: &Path) -> bool {
        let layout = io::layout_of(path).unwrap_or(if self.settings.prefs.text_projects {
            io::PxfLayout::Text
        } else {
            io::PxfLayout::Packed
        });
        self.save_to_as(path, layout)
    }

    /// The current file's layout, once it's been saved.
    pub fn layout(&self) -> Option<io::PxfLayout> {
        self.path
            .as_deref()
            .filter(|p| !io::is_ase(p))
            .and_then(io::layout_of)
    }

    /// Save the current file again in `layout`.
    pub fn set_layout(&mut self, layout: io::PxfLayout) {
        if let Some(path) = self.path.clone() {
            if self.save_to_as(&path, layout) {
                self.notify(match layout {
                    io::PxfLayout::Text => "Saved as text: diffs now show changed rows",
                    io::PxfLayout::Packed => "Saved packed",
                });
            }
        }
    }

    pub fn save_to_as(&mut self, path: &Path, layout: io::PxfLayout) -> bool {
        self.commit_floating();
        // plugins on "save" run first, so what they change is saved
        self.fire("save");
        let saved = if io::is_ase(path) {
            crate::ase_write::save_ase(path, &self.doc)
        } else {
            io::save_pxf_as(path, &self.doc, layout).map(|()| Vec::new())
        };
        match saved {
            Ok(notes) => {
                self.path = Some(path.to_path_buf());
                self.name = display_name(path);
                self.mark_saved();
                self.remember(path);
                if notes.is_empty() {
                    self.notify(crate::i18n::trf(
                        "Saved {file}",
                        &[("file", &path.display())],
                    ));
                } else {
                    self.notify(crate::i18n::trf(
                        "Saved {file}. Note: {notes}",
                        &[("file", &path.display()), ("notes", &(notes.join("; ")))],
                    ));
                }
                self.run_sync(true);
                true
            }
            Err(e) => {
                self.notify(crate::i18n::trf("Couldn't save: {error}", &[("error", &e)]));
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
        self.history.push(
            Edit::Document {
                before,
                after: Box::new(self.doc.clone()),
            },
            &self.doc,
        );
        self.after_structural_change();
        self.mark_modified();
        self.view.fit_pending = true;
    }

    /// Fix up state that may not fit a document whose size or layers changed.
    pub fn after_structural_change(&mut self) {
        let (w, h) = (self.doc.width, self.doc.height);
        if self
            .selection
            .as_ref()
            .is_some_and(|s| s.x + s.w > w as i32 || s.y + s.h > h as i32)
        {
            self.selection = None;
        }
        self.frame = self.frame.min(self.doc.frames.len() - 1);
        self.layer = self.layer.min(self.doc.layers.len() - 1);
        self.image_filled.clear();
        self.range = None;
        self.layer_range = None;
        self.cel_drag = None;
        self.renaming = None;
        self.recheck = true; // the canvas works out what (if anything) to redraw
    }

    /// Reopen autosaved work, each file in its own tab.
    pub fn recover(&mut self, found: Vec<Recovery>) {
        let n = found.len();
        for r in found {
            let name = r
                .path
                .as_deref()
                .map(display_name)
                .unwrap_or_else(|| "Untitled".into());
            self.open_tab(r.doc, r.path, name);
            // carry on in the same autosave slot: it's this tab's now
            if let Some(st) = &self.storage {
                self.autosaver.clear(st, crate::tabs::slot(self.tab_id));
            }
            self.tab_id =
                u64::from_str_radix(&r.slot, 16).unwrap_or_else(|_| crate::tabs::fresh_id());
            // still unsaved: the autosave isn't the user's file
            self.mark_modified();
        }
        self.notify(if n == 1 {
            "Recovered unsaved work".to_string()
        } else {
            format!("Recovered unsaved work in {n} tabs")
        });
    }

    /// Write an autosave once editing pauses for a few seconds, or a while
    /// (a minute, unless changed in Preferences) after the first unsaved
    /// change if it never does.
    pub fn tick_autosave(&mut self, ctx: &egui::Context) {
        for e in self.autosaver.errors() {
            self.notify(crate::i18n::trf(
                "Autosave failed: {error}",
                &[("error", &e)],
            ));
        }
        let every = self.settings.prefs.autosave_secs;
        if self.revision == self.autosaved_revision || self.storage.is_none() || every == 0 {
            return;
        }
        let now = ctx.input(|i| i.time);
        let since = *self.dirty_since.get_or_insert(now);
        if self.last_change.0 != self.revision {
            self.last_change = (self.revision, now);
        }
        let wait = autosave_wait(every as f64, now - since, now - self.last_change.1);
        if wait > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
            return;
        }
        if self.gesture.is_some() {
            return; // wait for the stroke to finish
        }
        self.autosave_now();
    }

    pub fn load_palette(&mut self) {
        if crate::platform::WEB {
            return self.web_load_palette();
        }
        let Some(path) = crate::platform::FileDialog::new()
            .add_filter("Palette", &["hex", "gpl", "pal", "png", "gif"])
            .add_filter("Hex list", &["hex"])
            .add_filter("GIMP palette", &["gpl"])
            .add_filter("JASC palette", &["pal"])
            .add_filter("Palette image", &["png", "gif"])
            .pick_file()
        else {
            return;
        };
        match palette::load(&path) {
            Ok(p) => self.use_palette(p, &display_name(&path)),
            Err(e) => self.notify(crate::i18n::trf(
                "Couldn't load palette: {error}",
                &[("error", &e)],
            )),
        }
    }

    /// Switch to a loaded palette, saying what happened to the art.
    pub fn use_palette(&mut self, p: Vec<crate::document::Rgba>, name: &str) {
        let n = p.len();
        self.set_palette(p);
        if self.doc.indexed {
            self.notify(crate::i18n::trf(
                "Swapped to {name} ({n} colours): the art follows by index",
                &[("name", &name), ("n", &n)],
            ));
        } else {
            self.notify(crate::i18n::trf(
                "Loaded {name} ({n} colours)",
                &[("name", &name), ("n", &n)],
            ));
        }
    }

    /// Start downloading a Lospec palette in the background.
    pub fn start_lospec(&mut self, slug: String) {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(fetch_lospec(&slug));
        });
        self.lospec_job = Some(rx);
    }

    pub fn save_palette(&mut self) {
        if crate::platform::WEB {
            return self.web_save_palette();
        }
        let Some(mut path) = crate::platform::FileDialog::new()
            .add_filter("GIMP palette", &["gpl"])
            .add_filter("Hex list", &["hex"])
            .set_file_name("palette.gpl")
            .save_file()
        else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("gpl");
        }
        match palette::save(&path, &self.doc.palette) {
            Ok(()) => self.notify(crate::i18n::trf(
                "Saved {file}",
                &[("file", &path.display())],
            )),
            Err(e) => self.notify(crate::i18n::trf(
                "Couldn't save palette: {error}",
                &[("error", &e)],
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Talks to lospec.com: run with `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn lospec_download() {
        let (name, _, colours) = fetch_lospec("pico-8").unwrap();
        assert_eq!(name, "PICO-8");
        assert_eq!(colours.len(), 16);
        let missing = fetch_lospec("no-such-palette-pixel-forge").unwrap_err();
        assert!(missing.contains("no palette"), "{missing}");
    }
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
    fn aseprite_files_save_back_to_themselves() {
        let mut a = app_with_storage("save-ase");
        scribble(&mut a);
        let path = a.storage.as_ref().unwrap().data.join("hero.aseprite");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        assert!(a.save_to(&path));
        assert_eq!(a.layout(), None, "no text/packed choice for Aseprite files");
        let mut b = app_with_storage("save-ase-2");
        b.open_path(&path);
        assert_eq!(
            b.path.as_deref(),
            Some(path.as_path()),
            "Save writes it back"
        );
        assert_eq!(b.doc.composite(0), a.doc.composite(0));
        scribble(&mut b);
        assert!(b.save());
        assert_eq!(
            &std::fs::read(&path).unwrap()[4..6],
            &[0xE0, 0xA5],
            "still Aseprite"
        );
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
    fn new_never_asks_it_opens_a_tab() {
        let mut a = app_with_storage("prompt");
        scribble(&mut a);
        a.request(Pending::New);
        assert!(matches!(a.dialog, Some(Dialog::NewDocument { .. })));
        a.dialog = None;
        a.new_document(8, 8);
        assert_eq!(a.tabs.len(), 2, "the scribble keeps its own tab");
        assert!(a.first_modified_tab().is_some());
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
        a.new_document(64, 9000);
        assert_eq!((a.doc.width, a.doc.height), (64, io::MAX_SIZE), "capped");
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
    fn autosave_runs_when_editing_pauses_or_the_interval_passes() {
        // still drawing, a few seconds in: wait for a pause
        assert!(autosave_wait(60.0, 5.0, 0.5) > 0.0);
        // paused for 3 s: save now, long before the minute is up
        assert!(autosave_wait(60.0, 10.0, 3.0) <= 0.0);
        // drawing non-stop for a minute: save anyway
        assert!(autosave_wait(60.0, 60.0, 0.1) <= 0.0);
        // a short interval still wins over the pause
        assert!(autosave_wait(1.0, 1.0, 0.0) <= 0.0);
    }

    #[test]
    fn autosave_and_recover() {
        let mut a = app_with_storage("recover");
        scribble(&mut a);
        let st = a.storage.clone().unwrap();
        settings::write_autosave(&st, "1f", &a.doc, None).unwrap();
        let r = settings::read_autosaves(&st);
        let mut b = app_with_storage("recover-2");
        b.recover(r);
        assert_eq!(b.tab_id, 0x1f, "keeps autosaving in the same slot");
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
