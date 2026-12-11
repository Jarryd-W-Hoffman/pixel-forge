//! Persistent settings (recent files, preferences, shortcuts) and
//! crash-recovery autosaves.
//!
//! Settings live in the platform config dir (e.g. `~/.config/pixel-forge/
//! settings.json`); autosaves in the data dir, one per open tab
//! (`~/.local/share/pixel-forge/autosave-<slot>.pxf` plus a `.json`
//! remembering the original file path). Tests and documentation scenes pass `None` for storage, so
//! they never touch the real directories.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::document::Document;
use crate::io;
use crate::platform;

pub const MAX_RECENT: usize = 10;

#[derive(Clone, Debug)]
pub struct Storage {
    pub config: PathBuf,
    pub data: PathBuf,
}

impl Storage {
    /// In the browser: the site's local storage (see [`crate::platform`]).
    #[cfg(target_arch = "wasm32")]
    pub fn platform() -> Option<Self> {
        Some(Self {
            config: "config".into(),
            data: "data".into(),
        })
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn platform() -> Option<Self> {
        let dirs = directories::ProjectDirs::from("", "", "pixel-forge")?;
        Some(Self {
            config: dirs.config_dir().to_path_buf(),
            data: dirs.data_dir().to_path_buf(),
        })
    }

    fn settings_file(&self) -> PathBuf {
        self.config.join("settings.json")
    }

    /// The autosave for one tab. Slot "" is the single autosave that
    /// versions before tabs wrote.
    fn autosave_file(&self, slot: &str) -> PathBuf {
        self.data.join(Self::stem(slot) + ".pxf")
    }

    fn autosave_meta(&self, slot: &str) -> PathBuf {
        self.data.join(Self::stem(slot) + ".json")
    }

    fn stem(slot: &str) -> String {
        if slot.is_empty() {
            "autosave".into()
        } else {
            format!("autosave-{slot}")
        }
    }
}

/// How the transparency checkerboard looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Checker {
    #[default]
    Dark,
    Light,
    /// One flat grey, no squares.
    Plain,
}

impl Checker {
    pub const ALL: [Checker; 3] = [Checker::Dark, Checker::Light, Checker::Plain];

    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            Checker::Dark => "Dark",
            Checker::Light => "Light",
            Checker::Plain => "Plain grey",
        })
    }

    /// The two square colours.
    pub fn colours(self) -> [[u8; 4]; 2] {
        match self {
            Checker::Dark => [[58, 58, 66, 255], [74, 74, 84, 255]],
            Checker::Light => [[204, 204, 210, 255], [236, 236, 240, 255]],
            Checker::Plain => [[66, 66, 74, 255], [66, 66, 74, 255]],
        }
    }
}

/// Everything in the Preferences dialog except shortcuts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// Seconds from the first unsaved change to its autosave; 0 is off.
    pub autosave_secs: u32,
    /// Most memory each open file's undo history may use, in MB.
    pub undo_mb: u32,
    /// The zoom from which the pixel grid shows.
    pub grid_from: f32,
    pub checker: Checker,
    /// The mouse wheel zooms; when off it scrolls, and Ctrl+wheel zooms.
    pub wheel_zooms: bool,
    /// Pen pressure changes the brush size.
    pub pressure: bool,
    /// The brush size at the lightest touch, as a percentage of its size.
    pub pressure_min: u32,
    /// New projects are saved as text (readable diffs), not packed.
    pub text_projects: bool,
    pub theme: crate::look::Theme,
    pub custom_theme: crate::look::CustomTheme,
    pub layout: crate::look::Layout,
    /// The interface language's code (`en`, `de` …).
    pub language: String,
    /// How big the whole interface is drawn: 1 is normal.
    pub ui_scale: f32,
    /// Send each change to games running on this computer.
    pub live_link: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            autosave_secs: 60,
            undo_mb: 256,
            grid_from: 6.0,
            checker: Checker::Dark,
            wheel_zooms: true,
            pressure: true,
            pressure_min: 25,
            text_projects: false,
            theme: Default::default(),
            custom_theme: Default::default(),
            layout: Default::default(),
            language: "en".into(),
            ui_scale: 1.0,
            live_link: false,
        }
    }
}

impl Prefs {
    pub fn undo_bytes(&self) -> usize {
        self.undo_mb.max(16) as usize * 1024 * 1024
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub recent: Vec<PathBuf>,
    #[serde(default)]
    pub prefs: Prefs,
    /// Shortcuts changed from the defaults: action id → keys, like
    /// `"undo": ["Ctrl+Z"]`. An empty list means no shortcut.
    #[serde(default)]
    pub keys: std::collections::BTreeMap<String, Vec<String>>,
    /// Plugins (by name) you've switched off.
    #[serde(default)]
    pub plugins_off: Vec<String>,
    /// Font files loaded for the Text tool, read back next time.
    #[serde(default)]
    pub fonts: Vec<PathBuf>,
    /// The name others see in a shared session (empty: the login name).
    #[serde(default)]
    pub collab_name: String,
    /// Commands pinned to the quick bar, by id, in order.
    #[serde(default)]
    pub quick_bar: Vec<String>,
    /// The commands run from the palette most recently, newest first.
    #[serde(default)]
    pub recent_commands: Vec<String>,
}

impl Settings {
    pub fn load(storage: &Storage) -> Self {
        platform::read(&storage.settings_file())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, storage: &Storage) -> Result<(), String> {
        let json = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        platform::write(&storage.settings_file(), &json)
    }

    /// Move `path` to the top of the recent list.
    pub fn push_recent(&mut self, path: &Path) {
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_path_buf());
        self.recent.truncate(MAX_RECENT);
    }

    pub fn forget(&mut self, path: &Path) {
        self.recent.retain(|p| p != path);
    }
}

#[derive(Serialize, Deserialize)]
struct AutosaveMeta {
    path: Option<PathBuf>,
}

/// An autosave found at startup.
pub struct Recovery {
    pub doc: Document,
    pub path: Option<PathBuf>,
    /// Which tab's autosave it is (see [`write_autosave`]).
    pub slot: String,
}

/// Save `doc` as the autosave for the tab with this `slot`.
pub fn write_autosave(
    storage: &Storage,
    slot: &str,
    doc: &Document,
    path: Option<&Path>,
) -> Result<(), String> {
    let bytes = io::to_pxf_as(doc, io::PxfLayout::Packed)?;
    platform::write(&storage.autosave_file(slot), &bytes)?;
    let meta = AutosaveMeta {
        path: path.map(Path::to_path_buf),
    };
    let json = serde_json::to_vec(&meta).map_err(|e| e.to_string())?;
    platform::write(&storage.autosave_meta(slot), &json)
}

fn read_slot(storage: &Storage, slot: &str) -> Option<Recovery> {
    let doc = io::from_pxf(&platform::read(&storage.autosave_file(slot))?).ok()?;
    let path = platform::read(&storage.autosave_meta(slot))
        .and_then(|b| serde_json::from_slice::<AutosaveMeta>(&b).ok())
        .and_then(|m| m.path);
    Some(Recovery {
        doc,
        path,
        slot: slot.into(),
    })
}

/// The slots that have an autosave, oldest first.
fn slots(storage: &Storage) -> Vec<String> {
    platform::list(&storage.data)
        .into_iter()
        .filter_map(|name| {
            let stem = name.strip_suffix(".pxf")?;
            match stem.strip_prefix("autosave") {
                Some("") => Some(String::new()),
                Some(rest) => Some(rest.strip_prefix('-')?.to_string()),
                None => None,
            }
        })
        .collect()
}

/// Every autosave left behind (one per tab that had unsaved work).
pub fn read_autosaves(storage: &Storage) -> Vec<Recovery> {
    slots(storage)
        .iter()
        .filter_map(|s| read_slot(storage, s))
        .collect()
}

pub fn clear_autosave(storage: &Storage, slot: &str) {
    platform::remove(&storage.autosave_file(slot));
    platform::remove(&storage.autosave_meta(slot));
}

pub fn clear_all_autosaves(storage: &Storage) {
    for s in slots(storage) {
        clear_autosave(storage, &s);
    }
}

/// Something for the [`Autosaver`] to do.
enum Job {
    Write {
        storage: Storage,
        slot: String,
        doc: Box<Document>,
        path: Option<PathBuf>,
    },
    Clear(Storage, String),
    ClearAll(Storage),
    /// Answer once everything before it is done.
    Flush(std::sync::mpsc::Sender<()>),
}

impl Job {
    /// Do it; a write's error, if any.
    fn run(self) -> Option<String> {
        match self {
            Job::Write {
                storage,
                slot,
                doc,
                path,
            } => write_autosave(&storage, &slot, &doc, path.as_deref()).err(),
            Job::Clear(storage, slot) => {
                clear_autosave(&storage, &slot);
                None
            }
            Job::ClearAll(storage) => {
                clear_all_autosaves(&storage);
                None
            }
            Job::Flush(done) => {
                done.send(()).ok();
                None
            }
        }
    }
}

/// Writes and clears autosaves on a thread of its own, one after another
/// in the order asked, so compressing a big document never stalls drawing
/// and a clear never overtakes a write. In the browser it does each at
/// once.
#[derive(Default)]
pub struct Autosaver {
    jobs: Option<std::sync::mpsc::Sender<Job>>,
    errors: Option<std::sync::mpsc::Receiver<String>>,
    /// Errors from jobs done at once (no thread).
    failed: Vec<String>,
}

impl Autosaver {
    fn send(&mut self, job: Job) {
        if cfg!(target_arch = "wasm32") {
            self.failed.extend(job.run());
            return;
        }
        let job = match &self.jobs {
            Some(tx) => match tx.send(job) {
                Ok(()) => return,
                Err(std::sync::mpsc::SendError(job)) => job, // the thread is gone
            },
            None => job,
        };
        let (tx, rx) = std::sync::mpsc::channel::<Job>();
        let (etx, erx) = std::sync::mpsc::channel();
        let started = std::thread::Builder::new()
            .name("autosave".into())
            .spawn(move || {
                for job in rx {
                    if let Some(e) = job.run() {
                        etx.send(e).ok();
                    }
                }
            });
        if started.is_err() {
            self.failed.extend(job.run());
            return;
        }
        tx.send(job).ok();
        self.jobs = Some(tx);
        self.errors = Some(erx);
    }

    /// Save `doc` as the autosave in `slot`, soon.
    pub fn write(&mut self, storage: &Storage, slot: String, doc: Document, path: Option<PathBuf>) {
        self.send(Job::Write {
            storage: storage.clone(),
            slot,
            doc: Box::new(doc),
            path,
        });
    }

    /// Remove the autosave in `slot`, after any writes asked for before.
    pub fn clear(&mut self, storage: &Storage, slot: String) {
        self.send(Job::Clear(storage.clone(), slot));
    }

    /// Remove every autosave, after any writes asked for before.
    pub fn clear_all(&mut self, storage: &Storage) {
        self.send(Job::ClearAll(storage.clone()));
    }

    /// Wait until everything asked for is done (before quitting, say).
    pub fn flush(&mut self) {
        if self.jobs.is_none() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.send(Job::Flush(tx));
        rx.recv().ok();
    }

    /// Writes that failed since the last call.
    pub fn errors(&mut self) -> Vec<String> {
        let mut out = std::mem::take(&mut self.failed);
        if let Some(rx) = &self.errors {
            out.extend(rx.try_iter());
        }
        out
    }
}

#[cfg(test)]
pub fn temp_storage(name: &str) -> Storage {
    let root = std::env::temp_dir().join(format!("pf-storage-{}-{name}", std::process::id()));
    std::fs::remove_dir_all(&root).ok();
    Storage {
        config: root.join("config"),
        data: root.join("data"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autosaves_are_written_in_the_background_in_order() {
        let st = temp_storage("autosaver");
        let mut a = Autosaver::default();
        // a clear asked for after a write never comes first
        for _ in 0..3 {
            a.write(&st, "s".into(), Document::new(256, 256), None);
            a.clear(&st, "s".into());
        }
        a.write(&st, "t".into(), Document::new(3, 3), Some("/x.pxf".into()));
        a.flush();
        let left = read_autosaves(&st);
        assert_eq!(left.len(), 1, "only t is left");
        assert_eq!(left[0].slot, "t");
        assert_eq!(left[0].path.as_deref(), Some(Path::new("/x.pxf")));
        a.clear_all(&st);
        a.flush();
        assert!(read_autosaves(&st).is_empty());
        assert!(a.errors().is_empty());

        // a write that can't happen is reported
        let blocked = Storage {
            config: st.config.clone(),
            data: st.config.join("settings-file-in-the-way"),
        };
        std::fs::create_dir_all(&st.config).unwrap();
        std::fs::write(&blocked.data, b"not a folder").unwrap();
        a.write(&blocked, "u".into(), Document::new(2, 2), None);
        a.flush();
        assert_eq!(a.errors().len(), 1);
    }

    #[test]
    fn recent_list_dedupes_caps_and_persists() {
        let st = temp_storage("recent");
        let mut s = Settings::load(&st);
        assert!(s.recent.is_empty(), "missing file loads defaults");
        for i in 0..12 {
            s.push_recent(Path::new(&format!("/tmp/{i}.pxf")));
        }
        s.push_recent(Path::new("/tmp/5.pxf"));
        assert_eq!(s.recent.len(), MAX_RECENT);
        assert_eq!(s.recent[0], Path::new("/tmp/5.pxf"));
        assert_eq!(s.recent.iter().filter(|p| p.ends_with("5.pxf")).count(), 1);
        s.save(&st).unwrap();
        assert_eq!(Settings::load(&st), s);
        s.forget(Path::new("/tmp/5.pxf"));
        assert!(!s.recent.iter().any(|p| p.ends_with("5.pxf")));
    }

    #[test]
    fn autosave_round_trip_and_clear() {
        let st = temp_storage("autosave");
        assert!(read_autosaves(&st).is_empty());
        let mut doc = Document::new(2, 2);
        doc.buffer_mut(0, 0)[1] = [4, 5, 6, 255];
        write_autosave(&st, "a1", &doc, Some(Path::new("/x/y.pxf"))).unwrap();
        // the single autosave older versions wrote still counts
        write_autosave(&st, "", &Document::new(3, 3), None).unwrap();
        let found = read_autosaves(&st);
        assert_eq!(found.len(), 2);
        let r = found.iter().find(|r| r.slot == "a1").unwrap();
        assert_eq!(r.doc, doc);
        assert_eq!(r.path.as_deref(), Some(Path::new("/x/y.pxf")));
        clear_autosave(&st, "a1");
        assert_eq!(read_autosaves(&st).len(), 1);
        clear_all_autosaves(&st);
        assert!(read_autosaves(&st).is_empty());
    }

    #[test]
    fn old_settings_files_still_load() {
        let st = temp_storage("old-settings");
        std::fs::create_dir_all(&st.config).unwrap();
        std::fs::write(st.settings_file(), r#"{"recent":["/a.pxf"]}"#).unwrap();
        let s = Settings::load(&st);
        assert_eq!(s.recent.len(), 1);
        assert_eq!(s.prefs, Prefs::default());
        // a partial prefs block fills in the rest
        std::fs::write(st.settings_file(), r#"{"prefs":{"undo_mb":64}}"#).unwrap();
        let s = Settings::load(&st);
        assert_eq!(s.prefs.undo_mb, 64);
        assert_eq!(s.prefs.autosave_secs, 60);
    }
}
