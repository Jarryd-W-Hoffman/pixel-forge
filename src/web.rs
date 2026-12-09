//! The browser build's file handling: picked files arrive as contents,
//! and saving or exporting downloads a file. (The desktop app never calls
//! these: it has paths and real dialogs.)

use crate::anim;
use crate::app::App;
use crate::io;
use crate::platform::{self, Purpose};
use crate::script::{ScriptInfo, ScriptSource};

fn stem(name: &str) -> String {
    std::path::Path::new(name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Untitled".into())
}

impl App {
    /// Ask the browser for a file to open.
    pub fn web_open(&mut self) {
        platform::pick(
            Purpose::Open,
            "Everything Pixel Forge opens",
            &["pxf", "aseprite", "ase", "png", "gif"],
        );
    }

    pub fn web_load_palette(&mut self) {
        platform::pick(
            Purpose::Palette,
            "Palette",
            &["hex", "gpl", "pal", "png", "gif"],
        );
    }

    pub fn web_run_script_file(&mut self) {
        platform::pick(Purpose::Script, "Rhai script", &["rhai"]);
    }

    /// Deal with files the browser has handed over since the last frame.
    pub fn take_picked(&mut self) {
        for p in platform::take_picked() {
            match p.purpose {
                Purpose::Open => self.open_bytes(&p.name, &p.bytes),
                Purpose::Palette => match crate::palette::load_bytes(&p.name, &p.bytes) {
                    Ok(c) => self.use_palette(c, &stem(&p.name)),
                    Err(e) => self.notify(format!("Couldn't load palette: {e}")),
                },
                Purpose::Script => match String::from_utf8(p.bytes) {
                    Ok(text) => {
                        let info = ScriptInfo::parse(
                            &text,
                            &stem(&p.name),
                            ScriptSource::Text(text.clone()),
                        );
                        self.run_script(&info);
                    }
                    Err(_) => self.notify(format!("{} isn't a text file", p.name)),
                },
            }
        }
    }

    /// Open a file's contents in a new tab.
    pub fn open_bytes(&mut self, name: &str, bytes: &[u8]) {
        match crate::import::open_bytes(name, bytes) {
            Ok(mut loaded) => {
                if !loaded.own_palette {
                    loaded.doc.palette = self.doc.palette.clone();
                }
                self.open_tab(loaded.doc, None, stem(name));
                if loaded.warnings.is_empty() {
                    self.notify(format!("Opened {name}"));
                } else {
                    self.notify(format!(
                        "Opened {name}. Note: {}",
                        loaded.warnings.join("; ")
                    ));
                }
            }
            Err(e) => self.notify(format!("Couldn't open {name}: {e}")),
        }
    }

    /// Save: download the project (a text project, if Preferences says so).
    /// Download the document as an Aseprite file.
    pub fn web_save_ase(&mut self) {
        self.commit_floating();
        let name = format!("{}.aseprite", self.name);
        let result =
            crate::ase_write::to_ase(&self.doc).and_then(|(b, _)| platform::download(&name, &b));
        self.report_download(&name, result);
    }

    pub fn web_save(&mut self) -> bool {
        self.commit_floating();
        let layout = if self.settings.prefs.text_projects {
            io::PxfLayout::Text
        } else {
            io::PxfLayout::Packed
        };
        let name = format!("{}.pxf", self.name);
        match io::to_pxf_as(&self.doc, layout).and_then(|b| platform::download(&name, &b)) {
            Ok(()) => {
                self.mark_saved();
                self.notify(format!("Downloaded {name}"));
                true
            }
            Err(e) => {
                self.notify(format!("Couldn't save: {e}"));
                false
            }
        }
    }

    pub fn web_export_png(&mut self, scale: u32) {
        let name = format!("{}.png", self.name);
        let result =
            io::png_bytes(&self.doc, self.frame, scale).and_then(|b| platform::download(&name, &b));
        self.report_download(&name, result);
    }

    /// Export an animation: a GIF, or a sheet PNG (and its JSON).
    pub fn web_export_animation(
        &mut self,
        name: &str,
        gif: bool,
        scale: u32,
        columns: usize,
        tag: Option<usize>,
        json: bool,
    ) {
        let result = if gif {
            io::to_gif(&self.doc, &anim::sequence(&self.doc, tag), scale)
                .and_then(|b| platform::download(name, &b))
        } else {
            let frames = anim::frames_of(&self.doc, tag);
            let (w, h, rgba) = io::render_sheet(&self.doc, &frames, scale, columns);
            io::encode_png(&rgba, w, h)
                .and_then(|b| platform::download(name, &b))
                .and_then(|()| {
                    if !json {
                        return Ok(());
                    }
                    let data =
                        io::sheet_json(&self.doc, &frames, scale, columns, &stem(name), name);
                    let text = serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?;
                    platform::download(&format!("{}.json", stem(name)), &text)
                })
        };
        self.report_download(name, result);
    }

    pub fn web_save_palette(&mut self) {
        let text = crate::palette::to_gpl(&self.doc.palette, "palette");
        let result = platform::download("palette.gpl", text.as_bytes());
        self.report_download("palette.gpl", result);
    }

    fn report_download(&mut self, name: &str, result: Result<(), String>) {
        match result {
            Ok(()) => self.notify(format!("Downloaded {name}")),
            Err(e) => self.notify(format!("Export failed: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Document;

    #[test]
    fn files_open_from_their_contents() {
        let mut a = App::with_document(Document::new(2, 2));
        let mut art = Document::new(3, 1);
        art.buffer_mut(0, 0)[1] = [9, 8, 7, 255];
        let pxf = io::to_pxf_as(&art, io::PxfLayout::Text).unwrap();
        a.open_bytes("hero.pxf", &pxf);
        assert_eq!(a.name, "hero");
        assert_eq!(a.doc.buffer(0, 0)[1], [9, 8, 7, 255]);
        assert!(a.path.is_none(), "the browser has no path to save back to");

        let png = io::png_bytes(&art, 0, 2).unwrap();
        a.open_bytes("big.png", &png);
        assert_eq!((a.doc.width, a.doc.height), (6, 2));
        assert_eq!(a.doc.layers[0].name, "big");

        a.open_bytes("notes.txt", b"hello");
        assert!(a
            .toast
            .as_ref()
            .is_some_and(|(t, _)| t.starts_with("Couldn't open notes.txt")));
    }
}
