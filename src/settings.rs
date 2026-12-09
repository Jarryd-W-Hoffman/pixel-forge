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

pub const MAX_RECENT: usize = 10;

#[derive(Clone, Debug)]
pub struct Storage {
    pub config: PathBuf,
    pub data: PathBuf,
}

impl Storage {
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
        match self {
            Checker::Dark => "Dark",
            Checker::Light => "Light",
            Checker::Plain => "Plain grey",
        }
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
}

impl Settings {
    pub fn load(storage: &Storage) -> Self {
        std::fs::read(storage.settings_file())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, storage: &Storage) -> Result<(), String> {
        std::fs::create_dir_all(&storage.config).map_err(|e| e.to_string())?;
        let json = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        io::write_atomic(&storage.settings_file(), &json)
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
    std::fs::create_dir_all(&storage.data).map_err(|e| e.to_string())?;
    io::save_pxf(&storage.autosave_file(slot), doc)?;
    let meta = AutosaveMeta {
        path: path.map(Path::to_path_buf),
    };
    let json = serde_json::to_vec(&meta).map_err(|e| e.to_string())?;
    io::write_atomic(&storage.autosave_meta(slot), &json)
}

fn read_slot(storage: &Storage, slot: &str) -> Option<Recovery> {
    let doc = io::load_pxf(&storage.autosave_file(slot)).ok()?;
    let path = std::fs::read(storage.autosave_meta(slot))
        .ok()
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
    let Ok(dir) = std::fs::read_dir(&storage.data) else {
        return Vec::new();
    };
    let mut found: Vec<(std::time::SystemTime, String)> = dir
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let stem = name.strip_suffix(".pxf")?;
            let slot = match stem.strip_prefix("autosave") {
                Some("") => String::new(),
                Some(rest) => rest.strip_prefix('-')?.to_string(),
                None => return None,
            };
            let when = e.metadata().and_then(|m| m.modified()).ok()?;
            Some((when, slot))
        })
        .collect();
    found.sort();
    found.into_iter().map(|(_, s)| s).collect()
}

/// Every autosave left behind (one per tab that had unsaved work).
pub fn read_autosaves(storage: &Storage) -> Vec<Recovery> {
    slots(storage)
        .iter()
        .filter_map(|s| read_slot(storage, s))
        .collect()
}

pub fn clear_autosave(storage: &Storage, slot: &str) {
    std::fs::remove_file(storage.autosave_file(slot)).ok();
    std::fs::remove_file(storage.autosave_meta(slot)).ok();
}

pub fn clear_all_autosaves(storage: &Storage) {
    for s in slots(storage) {
        clear_autosave(storage, &s);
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
