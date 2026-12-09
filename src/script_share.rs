//! Sharing scripts: copy or export one to pass on, and install one from a
//! link, a file, or by dropping it on the window.
//!
//! Installing never runs anything: the script opens in the editor, marked
//! with where it came from, so you can read it first. Saving it puts it
//! in your scripts folder (and, for a plugin, lets it run by itself).

use std::path::Path;
use std::sync::mpsc::{Receiver, TryRecvError};

use eframe::egui;

use crate::app::App;
use crate::script::{ScriptInfo, ScriptSource};
use crate::script_editor::{file_stem, Draft};

/// The most a script may be.
const MAX_BYTES: usize = 256 * 1024;

/// A script being downloaded: its link, and the text or why not.
pub type Download = (String, Receiver<Result<String, String>>);

/// The link to download for `url`: GitHub file pages and gists become
/// their raw text.
pub fn raw_url(url: &str) -> Result<String, String> {
    let url = url.trim();
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .ok_or("a link starts with https://")?;
    let parts: Vec<&str> = rest.split('/').filter(|p| !p.is_empty()).collect();
    Ok(match parts.as_slice() {
        // github.com/owner/repo/blob/ref/path… → raw.githubusercontent.com/owner/repo/ref/path…
        ["github.com", owner, repo, "blob", reference, path @ ..] if !path.is_empty() => format!(
            "https://raw.githubusercontent.com/{owner}/{repo}/{reference}/{}",
            path.join("/")
        ),
        // gist.github.com/user/id → its raw text (the first file)
        ["gist.github.com", user, id] => {
            format!("https://gist.githubusercontent.com/{user}/{id}/raw")
        }
        _ => url.to_string(),
    })
}

/// The text of a downloaded or opened script, or why it isn't one.
pub fn script_text(bytes: Vec<u8>) -> Result<String, String> {
    if bytes.len() > MAX_BYTES {
        return Err("that's too big for a script (the limit is 256 KB)".into());
    }
    let text = String::from_utf8(bytes).map_err(|_| "that isn't a text file".to_string())?;
    let head = text.trim_start().to_lowercase();
    if head.starts_with("<!doctype") || head.starts_with("<html") {
        return Err("that link is a web page, not a script: use the link to its raw text".into());
    }
    Ok(text)
}

/// Download a script (blocking: run it on a thread).
#[cfg(not(target_arch = "wasm32"))]
fn fetch(url: &str) -> Result<String, String> {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(20)))
        .build()
        .new_agent();
    let mut resp = agent
        .get(url)
        .header(
            "User-Agent",
            concat!("pixel-forge/", env!("CARGO_PKG_VERSION")),
        )
        .call()
        .map_err(|e| match e {
            ureq::Error::StatusCode(404) => "nothing is at that link".to_string(),
            e => format!("couldn't download it ({e})"),
        })?;
    let bytes = resp
        .body_mut()
        .with_config()
        .limit(MAX_BYTES as u64 + 1)
        .read_to_vec()
        .map_err(|e| format!("the download stopped ({e})"))?;
    script_text(bytes)
}

/// A new script to install, from `text` that came from `origin`.
pub fn incoming(text: String, fallback: &str, origin: String) -> Draft {
    let info = ScriptInfo::parse(&text, fallback, ScriptSource::Text(String::new()));
    Draft {
        name: file_stem(&info.name),
        path: None,
        text,
        saved: String::new(),
        origin: Some(origin),
    }
}

impl App {
    /// Start downloading a script from a link.
    pub fn install_from_link(&mut self, link: &str) {
        let url = match raw_url(link) {
            Ok(u) => u,
            Err(e) => {
                self.script_editor.link_error = Some(e);
                return;
            }
        };
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (tx, rx) = std::sync::mpsc::channel();
            let fetching = url.clone();
            std::thread::spawn(move || {
                tx.send(fetch(&fetching)).ok();
            });
            self.script_editor.link_job = Some((link.trim().to_string(), rx));
            self.script_editor.link_error = None;
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = url;
            self.script_editor.link_error =
                Some("installing from a link is in the desktop app".into());
        }
    }

    /// Open a finished download in the editor.
    pub fn poll_script_download(&mut self, ctx: &egui::Context) {
        let Some((link, rx)) = &self.script_editor.link_job else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(text)) => {
                let link = link.clone();
                self.script_editor.link_job = None;
                self.script_editor.link = None;
                let stem = link
                    .rsplit('/')
                    .next()
                    .unwrap_or("script")
                    .trim_end_matches(".rhai")
                    .to_string();
                self.open_script_editor(Some(incoming(text, &stem, link)));
            }
            Ok(Err(e)) => {
                self.script_editor.link_job = None;
                self.script_editor.link_error = Some(e);
            }
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            Err(TryRecvError::Disconnected) => {
                self.script_editor.link_job = None;
                self.script_editor.link_error = Some("the download stopped".into());
            }
        }
    }

    /// Open a `.rhai` file in the editor: in place if it's one of your
    /// scripts, otherwise as a new script to install.
    pub fn open_script_path(&mut self, path: &Path) {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                return self.notify(crate::i18n::trf(
                    "Couldn't read {file}: {error}",
                    &[("file", &path.display()), ("error", &e)],
                ))
            }
        };
        self.open_script_bytes(&path.display().to_string(), bytes, Some(path));
    }

    /// [`Self::open_script_path`], for a file's name and bytes.
    pub fn open_script_bytes(&mut self, name: &str, bytes: Vec<u8>, path: Option<&Path>) {
        let text = match script_text(bytes) {
            Ok(t) => t,
            Err(e) => {
                return self.notify(crate::i18n::trf(
                    "Couldn't open {name}: {error}",
                    &[("name", &name), ("error", &e)],
                ))
            }
        };
        let stem = Path::new(name)
            .file_stem()
            .map_or("script".into(), |s| s.to_string_lossy().into_owned());
        let mine = match (path, self.scripts_dir()) {
            (Some(p), Some(dir)) => p.parent() == Some(dir.as_path()),
            _ => false,
        };
        let draft = if mine {
            Draft {
                name: stem,
                path: path.map(Path::to_path_buf),
                saved: text.clone(),
                text,
                origin: None,
            }
        } else {
            incoming(text, &stem, name.to_string())
        };
        self.open_script_editor(Some(draft));
    }

    /// Save a copy of the script anywhere (in the browser: download it).
    pub fn export_editor_script(&mut self) {
        let d = &self.script_editor.doc;
        let file = format!("{}.rhai", d.name);
        let bytes = d.text.clone().into_bytes();
        if crate::platform::WEB {
            if let Err(e) = crate::platform::download(&file, &bytes) {
                self.notify(crate::i18n::trf(
                    "Couldn't download it: {error}",
                    &[("error", &e)],
                ));
            }
            return;
        }
        let Some(path) = crate::platform::FileDialog::new()
            .add_filter("Rhai script", &["rhai"])
            .set_file_name(&file)
            .save_file()
        else {
            return;
        };
        match crate::platform::write(&path, &bytes) {
            Ok(()) => self.notify(crate::i18n::trf(
                "Exported {file}",
                &[("file", &path.display())],
            )),
            Err(e) => self.notify(crate::i18n::trf(
                "Couldn't export it: {error}",
                &[("error", &e)],
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_become_raw_text() {
        assert_eq!(
            raw_url("https://github.com/a/b/blob/main/scripts/glow.rhai").unwrap(),
            "https://raw.githubusercontent.com/a/b/main/scripts/glow.rhai"
        );
        assert_eq!(
            raw_url(" https://gist.github.com/someone/abc123 ").unwrap(),
            "https://gist.githubusercontent.com/someone/abc123/raw"
        );
        let raw = "https://example.com/x.rhai";
        assert_eq!(raw_url(raw).unwrap(), raw);
        assert!(raw_url("file:///etc/passwd").is_err());
    }

    #[test]
    fn only_text_scripts_come_in() {
        assert!(script_text(b"print(1);".to_vec()).is_ok());
        assert!(script_text(vec![0xff, 0xfe]).is_err());
        assert!(script_text(b"  <!DOCTYPE html><html>".to_vec())
            .unwrap_err()
            .contains("raw"));
        assert!(script_text(vec![b' '; MAX_BYTES + 1]).is_err());
    }

    #[test]
    fn installing_opens_a_copy_to_read_first() {
        let mut a = App::with_document(crate::document::Document::new(4, 4));
        a.storage = Some(crate::settings::temp_storage("script-share"));
        let dir = std::env::temp_dir().join(format!("pf-share-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Glow Up.rhai");
        std::fs::write(&file, "// name: Glow up\nprint(1);").unwrap();
        a.open_script_path(&file);
        let d = &a.script_editor.doc;
        assert_eq!(d.name, "glow-up");
        assert!(d.path.is_none(), "not edited where it is");
        assert!(d.changed(), "unsaved until you save it");
        assert!(d.origin.as_deref().unwrap().ends_with("Glow Up.rhai"));
        assert!(!a.history.can_undo(), "nothing ran");
        a.save_editor_script();
        let stem = a.script_editor.naming.clone().unwrap();
        a.save_editor_script_as(&stem);
        let saved = a.script_editor.doc.path.clone().unwrap();
        assert!(saved.starts_with(a.scripts_dir().unwrap()));
        assert!(a.script_editor.doc.origin.is_none(), "it's yours now");
        // one of your own opens in place
        a.load_script(Draft::default());
        a.open_script_path(&saved);
        assert_eq!(a.script_editor.doc.path.as_ref(), Some(&saved));
        assert!(!a.script_editor.doc.changed());
        std::fs::remove_dir_all(&dir).ok();
    }
}
