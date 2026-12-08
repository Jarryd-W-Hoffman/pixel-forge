//! Persistent settings (recent files) and crash-recovery autosaves.
//!
//! Settings live in the platform config dir (e.g. `~/.config/pixel-forge/
//! settings.json`); autosaves in the data dir (`~/.local/share/
//! pixel-forge/autosave.pxf` plus `autosave.json` remembering the original
//! file path). Tests and documentation scenes pass `None` for storage, so
//! they never touch the real directories.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::document::{Document, Rgba};
use crate::io;

pub const MAX_RECENT: usize = 10;
/// Seconds between autosaves while there are unsaved changes.
pub const AUTOSAVE_SECS: f64 = 60.0;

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

    fn autosave_file(&self) -> PathBuf {
        self.data.join("autosave.pxf")
    }

    fn autosave_meta(&self) -> PathBuf {
        self.data.join("autosave.json")
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub recent: Vec<PathBuf>,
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
    pub palette: Vec<Rgba>,
    pub path: Option<PathBuf>,
}

pub fn write_autosave(
    storage: &Storage,
    doc: &Document,
    palette: &[Rgba],
    path: Option<&Path>,
) -> Result<(), String> {
    std::fs::create_dir_all(&storage.data).map_err(|e| e.to_string())?;
    io::save_pxf(&storage.autosave_file(), doc, palette)?;
    let meta = AutosaveMeta {
        path: path.map(Path::to_path_buf),
    };
    let json = serde_json::to_vec(&meta).map_err(|e| e.to_string())?;
    io::write_atomic(&storage.autosave_meta(), &json)
}

pub fn read_autosave(storage: &Storage) -> Option<Recovery> {
    let (doc, palette) = io::load_pxf(&storage.autosave_file()).ok()?;
    let path = std::fs::read(storage.autosave_meta())
        .ok()
        .and_then(|b| serde_json::from_slice::<AutosaveMeta>(&b).ok())
        .and_then(|m| m.path);
    Some(Recovery { doc, palette, path })
}

pub fn clear_autosave(storage: &Storage) {
    std::fs::remove_file(storage.autosave_file()).ok();
    std::fs::remove_file(storage.autosave_meta()).ok();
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
        assert!(read_autosave(&st).is_none());
        let mut doc = Document::new(2, 2);
        doc.buffer_mut(0, 0)[1] = [4, 5, 6, 255];
        write_autosave(&st, &doc, &[], Some(Path::new("/x/y.pxf"))).unwrap();
        let r = read_autosave(&st).unwrap();
        assert_eq!(r.doc, doc);
        assert_eq!(r.path.as_deref(), Some(Path::new("/x/y.pxf")));
        clear_autosave(&st);
        assert!(read_autosave(&st).is_none());
    }
}
