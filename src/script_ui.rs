//! Running scripts from the editor: the Scripts menu, and the output
//! window that shows what a script printed (or why it failed).

use std::path::PathBuf;

use eframe::egui::{self, RichText, Ui};

use crate::app::App;
use crate::dialogs::Choice;
use crate::files::Dialog;
use crate::keymap::Action;
use crate::script::{self, ScriptInfo, ScriptSource};

impl App {
    /// Where your own scripts go (`~/.config/pixel-forge/scripts`).
    pub fn scripts_dir(&self) -> Option<PathBuf> {
        self.storage.as_ref().map(|s| s.config.join("scripts"))
    }

    /// Run a script on the current document, as one undo step; a script
    /// with params asks for them first.
    pub fn run_script(&mut self, info: &ScriptInfo) {
        if info.params.is_empty() {
            self.run_script_with(info, Vec::new());
        } else {
            let values = crate::script_params::values_for(self, info);
            self.dialog = Some(Dialog::ScriptParams {
                info: Box::new(info.clone()),
                values,
            });
        }
    }

    /// Run a script with these param values (in its params' order).
    pub fn run_script_with(&mut self, info: &ScriptInfo, values: Vec<crate::script_params::Value>) {
        self.cancel_gesture();
        self.commit_floating();
        self.last_script = Some(info.clone());
        let text = match info.text() {
            Ok(t) => t,
            Err(e) => {
                self.notify(format!("Couldn't read {}: {e}", info.name));
                return;
            }
        };
        let sel = self.selection.clone();
        let vars = script::Vars {
            params: info
                .params
                .iter()
                .map(|p| p.name.clone())
                .zip(values)
                .collect(),
            event: String::new(),
        };
        match script::run_with(&text, &self.doc, (self.frame, self.layer), sel, &vars) {
            Ok(out) => {
                let changed = out.doc.is_some();
                if let Some(mut doc) = out.doc {
                    for l in 0..doc.layers.len() {
                        doc.absorb_tiles(l);
                    }
                    self.structural_named(Some(format!("Script: {}", info.name)), |d| *d = doc);
                }
                if out.log.is_empty() {
                    self.notify(if changed {
                        format!("Ran {}", info.name)
                    } else {
                        format!("{} didn't change anything", info.name)
                    });
                } else {
                    self.dialog = Some(Dialog::ScriptOutput {
                        title: info.name.clone(),
                        text: out.log.join("\n"),
                        failed: false,
                    });
                }
            }
            Err((error, log)) => {
                let mut text = log.join("\n");
                if !text.is_empty() {
                    text.push_str("\n\n");
                }
                text.push_str(&error);
                self.dialog = Some(Dialog::ScriptOutput {
                    title: info.name.clone(),
                    text,
                    failed: true,
                });
            }
        }
    }

    /// Pick a `.rhai` file and run it.
    fn run_script_file(&mut self) {
        if crate::platform::WEB {
            return self.web_run_script_file();
        }
        let mut pick = crate::platform::FileDialog::new().add_filter("Rhai script", &["rhai"]);
        if let Some(dir) = self.scripts_dir().filter(|d| d.exists()) {
            pick = pick.set_directory(dir);
        }
        let Some(path) = pick.pick_file() else {
            return;
        };
        let stem = crate::files::display_name(&path);
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let info = ScriptInfo::parse(&text, &stem, ScriptSource::File(path));
                self.run_script(&info);
            }
            Err(e) => self.notify(format!("Couldn't read {}: {e}", path.display())),
        }
    }

    pub fn repeat_script(&mut self) {
        match self.last_script.clone() {
            // the values chosen last time, without asking again
            Some(s) => {
                let values = crate::script_params::values_for(self, &s);
                self.run_script_with(&s, values)
            }
            None => self.notify("No script has run yet"),
        }
    }

    pub fn scripts_menu(&mut self, ui: &mut Ui) {
        let again = match &self.last_script {
            Some(s) => format!("Repeat “{}”", s.name),
            None => "Repeat last script".into(),
        };
        if ui
            .add_enabled(
                self.last_script.is_some(),
                egui::Button::new(again).shortcut_text(self.keymap.label(Action::RepeatScript)),
            )
            .clicked()
        {
            self.repeat_script();
        }
        ui.separator();
        let all = self
            .scripts_dir()
            .map(|d| script::scan(&d))
            .unwrap_or_default();
        let (plugins, mine): (Vec<ScriptInfo>, Vec<ScriptInfo>) =
            all.into_iter().partition(|s| !s.events.is_empty());
        if mine.is_empty() && !crate::platform::WEB {
            ui.weak("Your scripts appear here");
        }
        for s in mine {
            if script_button(ui, &s) {
                self.run_script(&s);
            }
        }
        if !crate::platform::WEB {
            ui.menu_button("Plugins", |ui| {
                if plugins.is_empty() {
                    ui.weak("Scripts with an “// on: …” line run by themselves\nwhen that happens, and are listed here");
                }
                for p in &plugins {
                    let mut on = self.plugin_on(&p.name);
                    let mut tip = format!("Runs on: {}", p.events.join(", "));
                    if !p.about.is_empty() {
                        tip = format!("{}\n{tip}", p.about);
                    }
                    if self.plugins_failed.contains(&p.name) {
                        tip.push_str("\nSwitched off after an error");
                    }
                    if ui.checkbox(&mut on, &p.name).on_hover_text(tip).changed() {
                        self.set_plugin_on(&p.name, on);
                    }
                }
            });
            // pick up plugins added or edited since
            self.plugins = Some(plugins);
        }
        ui.menu_button("Examples", |ui| {
            for s in script::examples() {
                if script_button(ui, &s) {
                    self.run_script(&s);
                }
            }
        });
        ui.separator();
        if ui.button("Run script file…").clicked() {
            self.run_script_file();
        }
        if let Some(dir) = self.scripts_dir().filter(|_| !crate::platform::WEB) {
            if ui
                .button("Open scripts folder")
                .on_hover_text(dir.display().to_string())
                .clicked()
            {
                match std::fs::create_dir_all(&dir)
                    .map_err(|e| e.to_string())
                    .and_then(|_| open_folder(&dir))
                {
                    Ok(()) => {}
                    Err(e) => self.notify(format!("Couldn't open {}: {e}", dir.display())),
                }
            }
        }
    }
}

fn script_button(ui: &mut Ui, s: &ScriptInfo) -> bool {
    let b = ui.button(&s.name);
    if s.about.is_empty() {
        b.clicked()
    } else {
        b.on_hover_text(&s.about).clicked()
    }
}

/// Show a folder in the system's file manager.
fn open_folder(dir: &std::path::Path) -> Result<(), String> {
    let program = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program)
        .arg(dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// What a script printed, or why it failed.
pub fn output_ui(
    ui: &mut Ui,
    title: &str,
    text: &str,
    failed: bool,
    enter: bool,
    esc: bool,
) -> Choice {
    ui.set_width(520.0);
    ui.heading(if failed {
        format!("“{title}” stopped")
    } else {
        format!("“{title}” says")
    });
    ui.add_space(6.0);
    egui::ScrollArea::vertical()
        .max_height(320.0)
        .show(ui, |ui| {
            let mut shown = text;
            ui.add(
                egui::TextEdit::multiline(&mut shown)
                    .font(egui::TextStyle::Monospace)
                    .desired_width(f32::INFINITY),
            );
        });
    if failed {
        ui.weak("Nothing was changed.");
    }
    ui.add_space(8.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui.button(RichText::new("Close").strong()).clicked() || enter || esc {
            choice = Choice::Close;
        }
        if ui.button("Copy").clicked() {
            ui.ctx().copy_text(text.to_string());
        }
    });
    choice
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Document;

    fn builtin(text: &'static str) -> ScriptInfo {
        ScriptInfo::parse(text, "test", ScriptSource::Builtin(text))
    }

    #[test]
    fn scripts_undo_and_report() {
        let mut a = App::with_document(Document::new(2, 2));
        a.run_script(&builtin("sprite.fill(rgb(1, 2, 3));"));
        assert_eq!(a.doc.buffer(0, 0)[0], [1, 2, 3, 255]);
        assert!(a.modified && a.dialog.is_none());
        a.undo();
        assert_eq!(a.doc.buffer(0, 0)[0][3], 0, "one undo step");
        // printing opens the output window
        a.run_script(&builtin("print(sprite.width);"));
        assert!(
            matches!(&a.dialog, Some(Dialog::ScriptOutput { text, failed: false, .. }) if text == "2")
        );
        // an error changes nothing and says why
        a.dialog = None;
        a.run_script(&builtin("sprite.fill(rgb(9, 9, 9));\nboom();"));
        assert!(matches!(
            &a.dialog,
            Some(Dialog::ScriptOutput { failed: true, .. })
        ));
        assert_eq!(a.doc.buffer(0, 0)[0][3], 0);
        // and Repeat runs the last one again
        a.dialog = None;
        a.run_script(&builtin("sprite.set(0, 0, sprite.get(0, 0) + 1);"));
        a.repeat_script();
        assert_eq!(a.doc.buffer(0, 0)[0], [0, 0, 0, 2]);
    }
}
