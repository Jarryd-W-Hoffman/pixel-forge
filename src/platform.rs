//! What differs between the desktop app and the browser build: file
//! dialogs, where settings and autosaves are kept, and handing files over.
//!
//! In the browser there are no paths: picked files arrive as their contents
//! (later, once the person has chosen), and saving is a download.

use std::path::Path;

/// True in the browser build.
pub const WEB: bool = cfg!(target_arch = "wasm32");

/// The system's file dialog. In play mode (`PF_PLAY`) a scripted
/// `answer` stands in for the person's choice, so a session can save and
/// export without a dialog it can't see.
#[cfg(not(target_arch = "wasm32"))]
pub struct FileDialog(rfd::FileDialog);

#[cfg(not(target_arch = "wasm32"))]
#[allow(dead_code)]
impl FileDialog {
    pub fn new() -> Self {
        Self(rfd::FileDialog::new())
    }
    pub fn add_filter(self, name: impl Into<String>, extensions: &[impl ToString]) -> Self {
        Self(self.0.add_filter(name, extensions))
    }
    pub fn set_file_name(self, name: impl Into<String>) -> Self {
        Self(self.0.set_file_name(name))
    }
    pub fn set_directory(self, dir: impl AsRef<Path>) -> Self {
        Self(self.0.set_directory(dir))
    }
    pub fn set_title(self, title: impl Into<String>) -> Self {
        Self(self.0.set_title(title))
    }
    pub fn pick_file(self) -> Option<std::path::PathBuf> {
        match crate::play::take_answer() {
            Some(answer) => answer,
            None => watch(|| self.0.pick_file()),
        }
    }
    pub fn pick_folder(self) -> Option<std::path::PathBuf> {
        match crate::play::take_answer() {
            Some(answer) => answer,
            None => watch(|| self.0.pick_folder()),
        }
    }
    pub fn save_file(self) -> Option<std::path::PathBuf> {
        match crate::play::take_answer() {
            Some(answer) => answer,
            None => watch(|| self.0.save_file()),
        }
    }
}

/// Set when a dialog came back empty too fast for anyone to have seen it:
/// no portal or zenity to show one, rather than the person cancelling.
#[cfg(not(target_arch = "wasm32"))]
static DIALOG_FAILED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(not(target_arch = "wasm32"))]
fn watch(show: impl FnOnce() -> Option<std::path::PathBuf>) -> Option<std::path::PathBuf> {
    let start = std::time::Instant::now();
    let picked = show();
    if picked.is_none() && start.elapsed() < std::time::Duration::from_millis(250) {
        DIALOG_FAILED.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    picked
}

/// True (once) if a file dialog failed to open since the last call.
pub fn take_dialog_failure() -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        DIALOG_FAILED.swap(false, std::sync::atomic::Ordering::Relaxed)
    }
    #[cfg(target_arch = "wasm32")]
    {
        false
    }
}

/// The browser has no dialogs that hand back a path, so these never pick
/// anything; the browser build goes through [`pick`] and [`download`].
#[cfg(target_arch = "wasm32")]
pub struct FileDialog;

#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
impl FileDialog {
    pub fn new() -> Self {
        Self
    }
    pub fn add_filter(self, _: impl Into<String>, _: &[impl ToString]) -> Self {
        self
    }
    pub fn set_file_name(self, _: impl Into<String>) -> Self {
        self
    }
    pub fn set_directory(self, _: impl AsRef<Path>) -> Self {
        self
    }
    pub fn set_title(self, _: impl Into<String>) -> Self {
        self
    }
    pub fn pick_file(self) -> Option<std::path::PathBuf> {
        None
    }
    pub fn save_file(self) -> Option<std::path::PathBuf> {
        None
    }
    pub fn pick_folder(self) -> Option<std::path::PathBuf> {
        None
    }
}

/// What a picked file is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Open,
    Palette,
    Script,
    Reference,
    /// A script to open in the script editor.
    ScriptEdit,
    /// A font for the Text tool.
    Font,
    /// A sound track for the timeline.
    Audio,
    /// A picture to take a palette from.
    PaletteImage,
}

/// A file the person picked in the browser.
pub struct Picked {
    pub purpose: Purpose,
    pub name: String,
    pub bytes: Vec<u8>,
}

// ---- the small store for settings and autosaves -------------------------

/// The bytes stored at `path`.
pub fn read(path: &Path) -> Option<Vec<u8>> {
    imp::read(path)
}

/// Store `bytes` at `path`, replacing what was there.
pub fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    imp::write(path, bytes)
}

pub fn remove(path: &Path) {
    imp::remove(path)
}

/// The names stored in the folder `dir`, oldest first.
pub fn list(dir: &Path) -> Vec<String> {
    imp::list(dir)
}

/// Ask for a file; it arrives later through [`take_picked`].
pub fn pick(purpose: Purpose, filter: &str, extensions: &[&str]) {
    imp::pick(purpose, filter, extensions)
}

/// Keep the UI context, so a picked file can wake the app up.
pub fn set_context(ctx: &eframe::egui::Context) {
    imp::set_context(ctx)
}

/// Whether leaving the page should ask first (unsaved work).
pub fn set_unsaved(unsaved: bool) {
    imp::set_unsaved(unsaved)
}

/// The page address's query (after `?`); empty outside the browser.
pub fn page_query() -> String {
    imp::page_query()
}

/// Files picked since last asked.
pub fn take_picked() -> Vec<Picked> {
    imp::take_picked()
}

/// Hand a file to the person: a download, in the browser.
pub fn download(name: &str, bytes: &[u8]) -> Result<(), String> {
    imp::download(name, bytes)
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use super::*;

    pub fn read(path: &Path) -> Option<Vec<u8>> {
        std::fs::read(path).ok()
    }

    pub fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        crate::io::write_atomic(path, bytes)
    }

    pub fn remove(path: &Path) {
        std::fs::remove_file(path).ok();
    }

    pub fn list(dir: &Path) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut found: Vec<_> = entries
            .flatten()
            .filter_map(|e| {
                let when = e.metadata().and_then(|m| m.modified()).ok()?;
                Some((when, e.file_name().to_string_lossy().into_owned()))
            })
            .collect();
        found.sort();
        found.into_iter().map(|(_, n)| n).collect()
    }

    // the desktop app uses real dialogs and paths instead
    pub fn pick(_: Purpose, _: &str, _: &[&str]) {}

    pub fn set_context(_: &eframe::egui::Context) {}

    pub fn page_query() -> String {
        String::new()
    }

    // the desktop app asks in its own Unsaved changes dialog
    pub fn set_unsaved(_: bool) {}

    pub fn take_picked() -> Vec<Picked> {
        Vec::new()
    }

    pub fn download(_: &str, _: &[u8]) -> Result<(), String> {
        Err("downloads are for the browser".into())
    }
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use super::*;
    use base64::Engine;
    use std::cell::RefCell;
    use wasm_bindgen::JsCast;

    thread_local! {
        static PICKED: RefCell<Vec<Picked>> = const { RefCell::new(Vec::new()) };
        static CONTEXT: RefCell<Option<eframe::egui::Context>> = const { RefCell::new(None) };
    }

    pub fn set_context(ctx: &eframe::egui::Context) {
        CONTEXT.with(|c| {
            if c.borrow().is_none() {
                *c.borrow_mut() = Some(ctx.clone());
            }
        });
    }

    const PREFIX: &str = "pixel-forge/";

    fn key(path: &Path) -> String {
        format!("{PREFIX}{}", path.to_string_lossy().replace('\\', "/"))
    }

    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }

    fn b64() -> base64::engine::GeneralPurpose {
        base64::engine::general_purpose::STANDARD
    }

    /// Stored as "<milliseconds> <base64>", so `list` can sort by age.
    fn parse(value: &str) -> Option<(f64, Vec<u8>)> {
        let (when, data) = value.split_once(' ')?;
        Some((when.parse().ok()?, b64().decode(data).ok()?))
    }

    pub fn read(path: &Path) -> Option<Vec<u8>> {
        let value = storage()?.get_item(&key(path)).ok()??;
        parse(&value).map(|(_, b)| b)
    }

    pub fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
        let value = format!("{} {}", js_sys::Date::now(), b64().encode(bytes));
        storage()
            .ok_or("this browser keeps no local storage")?
            .set_item(&key(path), &value)
            .map_err(|_| "the browser's storage for this site is full".to_string())
    }

    pub fn remove(path: &Path) {
        if let Some(s) = storage() {
            s.remove_item(&key(path)).ok();
        }
    }

    pub fn list(dir: &Path) -> Vec<String> {
        let Some(s) = storage() else {
            return Vec::new();
        };
        let prefix = format!("{}/", key(dir));
        let mut found = Vec::new();
        for i in 0..s.length().unwrap_or(0) {
            let Some(k) = s.key(i).ok().flatten() else {
                continue;
            };
            let Some(name) = k.strip_prefix(&prefix) else {
                continue;
            };
            if name.contains('/') {
                continue;
            }
            let when = s
                .get_item(&k)
                .ok()
                .flatten()
                .and_then(|v| v.split_once(' ').and_then(|(w, _)| w.parse::<f64>().ok()))
                .unwrap_or(0.0);
            found.push((when, name.to_string()));
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        found.into_iter().map(|(_, n)| n).collect()
    }

    pub fn pick(purpose: Purpose, filter: &str, extensions: &[&str]) {
        let dialog = rfd::AsyncFileDialog::new().add_filter(filter, extensions);
        wasm_bindgen_futures::spawn_local(async move {
            if let Some(file) = dialog.pick_file().await {
                let bytes = file.read().await;
                PICKED.with(|p| {
                    p.borrow_mut().push(Picked {
                        purpose,
                        name: file.file_name(),
                        bytes,
                    })
                });
                CONTEXT.with(|c| {
                    if let Some(ctx) = &*c.borrow() {
                        ctx.request_repaint();
                    }
                });
            }
        });
    }

    thread_local! {
        static UNSAVED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    pub fn page_query() -> String {
        web_sys::window()
            .and_then(|w| w.location().search().ok())
            .map(|s| s.trim_start_matches('?').to_string())
            .unwrap_or_default()
    }

    pub fn set_unsaved(unsaved: bool) {
        if UNSAVED.with(|u| u.replace(unsaved)) == unsaved {
            return;
        }
        let Some(window) = web_sys::window() else {
            return;
        };
        if unsaved {
            // the browser's own "Leave site? Changes you made may not be saved."
            let ask =
                js_sys::Function::new_with_args("e", "e.preventDefault(); e.returnValue = '';");
            window.set_onbeforeunload(Some(&ask));
        } else {
            window.set_onbeforeunload(None);
        }
    }

    pub fn take_picked() -> Vec<Picked> {
        PICKED.with(|p| std::mem::take(&mut *p.borrow_mut()))
    }

    pub fn download(name: &str, bytes: &[u8]) -> Result<(), String> {
        let fail = |_| format!("couldn't download {name}");
        let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes));
        let blob = web_sys::Blob::new_with_u8_array_sequence(&parts).map_err(fail)?;
        let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(fail)?;
        let document = web_sys::window()
            .and_then(|w| w.document())
            .ok_or("no page to download from")?;
        let a: web_sys::HtmlAnchorElement = document
            .create_element("a")
            .map_err(fail)?
            .dyn_into()
            .map_err(|_| format!("couldn't download {name}"))?;
        a.set_href(&url);
        a.set_download(name);
        a.click();
        web_sys::Url::revoke_object_url(&url).ok();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_store_lists_oldest_first() {
        let dir = std::env::temp_dir().join(format!("pf-platform-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        write(&dir.join("a"), b"1").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        write(&dir.join("b"), b"2").unwrap();
        assert_eq!(list(&dir), ["a", "b"]);
        assert_eq!(read(&dir.join("b")).as_deref(), Some(&b"2"[..]));
        remove(&dir.join("a"));
        assert_eq!(list(&dir), ["b"]);
        std::fs::remove_dir_all(&dir).ok();
    }
}
