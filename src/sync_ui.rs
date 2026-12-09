//! Game-engine sync in the app: the File → Sync to game dialog, exporting
//! on save, and live exports a moment after each change.

use crate::i18n::tr;
use eframe::egui::{self, RichText, Ui};

use crate::app::App;
use crate::dialogs::Choice;
use crate::files::Dialog;
use crate::sync::{self, Exports, Kind, Target};

/// Seconds after the last change before a live export.
const LIVE_DELAY: f64 = 0.4;

impl App {
    pub fn open_sync(&mut self) {
        self.dialog = Some(Dialog::Sync {
            exports: self.doc.exports.clone(),
        });
    }

    /// Export to every target. `saved` says this follows a save (and its
    /// toast); otherwise it's a live export, which only speaks up on error.
    pub fn run_sync(&mut self, saved: bool) {
        let Some(path) = self.path.clone() else {
            return;
        };
        if self.doc.exports.targets.is_empty() {
            return;
        }
        match sync::run(&self.doc, &path) {
            Ok(files) if saved => self.notify(crate::i18n::plural(
                files.len(),
                "Saved {name}, and synced {n} file",
                "Saved {name}, and synced {n} files",
                &[("name", &self.name)],
            )),
            Ok(_) => {}
            Err(e) => self.notify(crate::i18n::trf("Couldn't sync: {error}", &[("error", &e)])),
        }
    }

    /// Live sync: export a moment after the drawing stops changing.
    pub fn tick_sync(&mut self, ctx: &egui::Context) {
        if !self.doc.exports.live || self.path.is_none() || self.doc.exports.targets.is_empty() {
            self.sync_at = None;
            self.synced_revision = self.revision;
            return;
        }
        let now = ctx.input(|i| i.time);
        if self.revision != self.synced_revision {
            self.synced_revision = self.revision;
            self.sync_at = Some(now + LIVE_DELAY);
        }
        let Some(at) = self.sync_at else {
            return;
        };
        if now < at || self.gesture.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64((at - now).max(0.05)));
            return;
        }
        self.sync_at = None;
        self.run_sync(false);
    }

    /// Pick a file for a new target, starting in the project's folder.
    fn pick_target(&self, kind: Kind) -> Option<Target> {
        let project = self.path.as_ref()?;
        let base = project.parent()?;
        let stem = project.file_stem()?.to_string_lossy().into_owned();
        let mut dialog = crate::platform::FileDialog::new()
            .set_directory(base)
            .set_file_name(format!("{stem}.{}", kind.extension()))
            .add_filter(kind.label(), &[kind.extension()]);
        if kind == Kind::Godot {
            dialog = dialog.set_title("Where in your Godot project? (a .tres file)");
        }
        if kind == Kind::Unity {
            dialog = dialog.set_title("Where in your Unity project's Assets? (a .png file)");
        }
        let mut path = dialog.save_file()?;
        if path.extension().is_none() {
            path.set_extension(kind.extension());
        }
        Some(Target {
            kind,
            path: sync::relative(base, &path),
            scale: 1,
        })
    }
}

pub fn sync_ui(
    app: &mut App,
    ui: &mut Ui,
    exports: &mut Exports,
    enter: bool,
    esc: bool,
) -> Choice {
    ui.set_width(560.0);
    ui.heading(tr("Sync to game"));
    ui.label(tr(
        "Every time you save, these files are exported again, so your game \
         sees the new art straight away.",
    ));
    ui.add_space(6.0);
    let saved = app.path.is_some();
    if !saved {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            tr("Save the project first: targets are kept in it, relative to where it's saved."),
        );
    }
    let mut remove = None;
    for (i, t) in exports.targets.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt(("sync-kind", i))
                .selected_text(t.kind.label())
                .width(170.0)
                .show_ui(ui, |ui| {
                    for k in Kind::ALL {
                        if ui.selectable_value(&mut t.kind, k, k.label()).changed() {
                            let p = std::path::Path::new(&t.path).with_extension(k.extension());
                            t.path = p.to_string_lossy().replace('\\', "/");
                        }
                    }
                });
            ui.add_sized([230.0, 20.0], egui::TextEdit::singleline(&mut t.path))
                .on_hover_text(tr("Relative to the project file"));
            ui.add(egui::DragValue::new(&mut t.scale).range(1..=16).suffix("×"))
                .on_hover_text(tr("Scale"));
            if ui.small_button(tr("Remove")).clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        exports.targets.remove(i);
    }
    if exports.targets.is_empty() {
        ui.weak(tr("No targets yet."));
    }
    ui.add_space(4.0);
    ui.add_enabled_ui(saved, |ui| {
        ui.horizontal(|ui| {
            ui.label(tr("Add:"));
            for k in Kind::ALL {
                if ui.button(k.label()).clicked() {
                    if let Some(t) = app.pick_target(k) {
                        exports.targets.push(t);
                    }
                }
            }
        });
    });
    if let (Some(project), Some(t)) = (
        app.path.as_ref(),
        exports.targets.iter().find(|t| t.kind == Kind::Godot),
    ) {
        let at = sync::resolve(project, t);
        if sync::godot_root(&at).is_none() {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                crate::i18n::trf(
                    "{path} isn't inside a Godot project: there's no project.godot above it.",
                    &[("path", &t.path)],
                ),
            );
        }
    }
    if let (Some(project), Some(t)) = (
        app.path.as_ref(),
        exports.targets.iter().find(|t| t.kind == Kind::Unity),
    ) {
        let at = sync::resolve(project, t);
        if sync::unity_root(&at).is_none() {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                crate::i18n::trf(
                    "{path} isn't in a Unity project's Assets folder: there's no Assets and ProjectSettings above it.",
                    &[("path", &t.path)],
                ),
            );
        }
    }
    ui.add_space(6.0);
    ui.checkbox(
        &mut exports.live,
        tr("Live: also export a moment after each change"),
    )
    .on_hover_text(tr(
        "Without saving. The game editor picks up the change when you switch to it.",
    ));
    ui.weak(tr(
        "Godot targets write a sprite sheet and a SpriteFrames resource with an \
         animation for each tag, for an AnimatedSprite2D.",
    ));
    crate::live_ui::live_ui(app, ui, exports);
    ui.add_space(8.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui.button(RichText::new(tr("OK")).strong()).clicked() || enter {
            if *exports != app.doc.exports {
                let new = exports.clone();
                app.structural(|d| d.exports = new);
            }
            app.run_sync(app.path.is_some() && !app.modified);
            choice = Choice::Close;
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            choice = Choice::Close;
        }
    });
    choice
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Document;

    #[test]
    fn saving_syncs_and_live_waits_for_a_pause() {
        let dir = std::env::temp_dir().join(format!("pf-sync-ui-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let mut a = App::with_document(Document::new(4, 4));
        a.doc.exports.targets.push(Target {
            kind: Kind::Png,
            path: "out/hero.png".into(),
            scale: 2,
        });
        let project = dir.join("hero.pxf");
        assert!(a.save_to(&project));
        let png = dir.join("out/hero.png");
        assert!(png.is_file(), "saving exports");
        // the targets were saved with the project
        let back = crate::io::load_pxf(&project).unwrap();
        assert_eq!(back.exports, a.doc.exports);

        // live: an edit exports after a pause, not straight away
        std::fs::remove_file(&png).unwrap();
        a.doc.exports.live = true;
        let ctx = egui::Context::default();
        let step = |a: &mut App, t: f64| {
            let input = egui::RawInput {
                time: Some(t),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| a.tick_sync(ui.ctx()));
            out.textures_delta.clear();
        };
        step(&mut a, 1.0);
        a.mark_modified();
        step(&mut a, 1.1);
        assert!(!png.exists());
        step(&mut a, 1.6);
        assert!(png.is_file(), "exported after the pause");
        std::fs::remove_dir_all(&dir).ok();
    }
}
