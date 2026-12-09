//! The Preferences dialog: general settings and keyboard shortcuts.

use eframe::egui::{self, Color32, RichText};

use crate::app::App;
use crate::dialogs::Choice;
use crate::files::PrefsPage;
use crate::i18n::tr;
use crate::keymap::{Action, Binding};
use crate::look::{Section, Theme};
use crate::settings::{Checker, Prefs};

pub fn prefs_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    page: &mut PrefsPage,
    recording: &mut Option<Action>,
    filter: &mut String,
    esc: bool,
) -> Choice {
    ui.set_width(560.0);
    let was_recording = recording.is_some();
    ui.horizontal(|ui| {
        ui.heading(tr("Preferences"));
        ui.add_space(16.0);
        ui.selectable_value(page, PrefsPage::General, tr("General"));
        ui.selectable_value(page, PrefsPage::Look, tr("Look and layout"));
        ui.selectable_value(page, PrefsPage::Shortcuts, tr("Shortcuts"));
    });
    ui.separator();
    match page {
        PrefsPage::General => general(app, ui),
        PrefsPage::Look => look(app, ui),
        PrefsPage::Shortcuts => shortcuts(app, ui, recording, filter),
    }
    ui.add_space(10.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui.button(RichText::new(tr("Done")).strong()).clicked() || (esc && !was_recording) {
            choice = Choice::Close;
        }
        ui.weak(tr("Changes apply straight away and are remembered."));
    });
    choice
}

fn general(app: &mut App, ui: &mut egui::Ui) {
    let before = app.settings.prefs.clone();
    let p = &mut app.settings.prefs;
    egui::Grid::new("prefs-general")
        .num_columns(2)
        .spacing([16.0, 10.0])
        .show(ui, |ui| {
            ui.label(tr("Autosave"));
            egui::ComboBox::from_id_salt("autosave")
                .selected_text(autosave_label(p.autosave_secs))
                .show_ui(ui, |ui| {
                    for s in [0, 15, 30, 60, 120, 300] {
                        ui.selectable_value(&mut p.autosave_secs, s, autosave_label(s));
                    }
                })
                .response
                .on_hover_text(tr(
                    "How long after a change unsaved work is saved for recovery",
                ));
            ui.end_row();

            ui.label(tr("Undo memory"));
            ui.add(
                egui::Slider::new(&mut p.undo_mb, 32..=2048)
                    .logarithmic(true)
                    .suffix(" MB"),
            )
            .on_hover_text(tr(
                "Per open file. When it fills up, the oldest steps are dropped.",
            ));
            ui.end_row();

            ui.label(tr("Pixel grid from"));
            ui.add(
                egui::Slider::new(&mut p.grid_from, 2.0..=32.0)
                    .step_by(1.0)
                    .suffix("× zoom"),
            );
            ui.end_row();

            ui.label(tr("Transparency"));
            ui.horizontal(|ui| {
                for c in Checker::ALL {
                    ui.selectable_value(&mut p.checker, c, c.label());
                }
            });
            ui.end_row();

            ui.label(tr("Mouse wheel"));
            ui.horizontal(|ui| {
                ui.selectable_value(&mut p.wheel_zooms, true, tr("Zooms"));
                ui.selectable_value(&mut p.wheel_zooms, false, tr("Scrolls"))
                    .on_hover_text(tr("Ctrl+wheel zooms. Suits touchpads."));
            });
            ui.end_row();

            ui.label(tr("New projects"));
            ui.horizontal(|ui| {
                ui.selectable_value(&mut p.text_projects, false, tr("Packed"))
                    .on_hover_text(tr("Small gzipped files"));
                ui.selectable_value(&mut p.text_projects, true, tr("Text"))
                    .on_hover_text(tr("Plain text with pixels as rows: readable diffs in git"));
            });
            ui.end_row();

            ui.label(tr("Pen pressure"));
            ui.checkbox(&mut p.pressure, tr("Changes the brush size"));
            ui.end_row();

            ui.label("");
            ui.add_enabled(
                p.pressure,
                egui::Slider::new(&mut p.pressure_min, 1..=100).suffix("% at the lightest touch"),
            );
            ui.end_row();
        });
    ui.weak(tr(
        "Pressure works where the system reports it for your pen or touch \
         screen. Pens that act as a mouse draw at full size.",
    ));
    if ui.small_button(tr("Reset to defaults")).clicked() {
        app.settings.prefs = Prefs::default();
    }
    if app.settings.prefs != before {
        apply(app, &before);
        app.save_settings();
    }
}

fn look(app: &mut App, ui: &mut egui::Ui) {
    let before = app.settings.prefs.clone();
    let p = &mut app.settings.prefs;
    egui::Grid::new("prefs-look")
        .num_columns(2)
        .spacing([16.0, 10.0])
        .show(ui, |ui| {
            ui.label(tr("Theme"));
            ui.horizontal(|ui| {
                for th in Theme::ALL {
                    ui.selectable_value(&mut p.theme, th, th.label());
                }
            });
            ui.end_row();
            if p.theme == Theme::Custom {
                let c = &mut p.custom_theme;
                ui.label("");
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut c.light, false, tr("Dark base"));
                        ui.selectable_value(&mut c.light, true, tr("Light base"));
                    });
                    egui::Grid::new("custom-theme")
                        .num_columns(2)
                        .show(ui, |ui| {
                            for (label, colour) in [
                                ("Panels", &mut c.panel),
                                ("Background", &mut c.background),
                                ("Text", &mut c.text),
                                ("Accent", &mut c.accent),
                            ] {
                                ui.label(tr(label));
                                ui.color_edit_button_srgba_unmultiplied(colour);
                                ui.end_row();
                            }
                        });
                    if ui.small_button(tr("Reset colours")).clicked() {
                        *c = Default::default();
                    }
                });
                ui.end_row();
            }

            ui.label(tr("Interface size"));
            ui.horizontal(|ui| {
                let percent = (p.ui_scale * 100.0).round() as i32;
                let (lo, hi) = (
                    (crate::look::SCALES.start() * 100.0) as i32,
                    (crate::look::SCALES.end() * 100.0) as i32,
                );
                if ui
                    .add_enabled(percent > lo, egui::Button::new(tr("Smaller")))
                    .clicked()
                {
                    p.ui_scale = ((percent - 10).max(lo)) as f32 / 100.0;
                }
                ui.label(format!("{percent}%")).on_hover_text(tr(
                    "Ctrl+Plus and Ctrl+Minus change it too; Ctrl+0 resets it",
                ));
                if ui
                    .add_enabled(percent < hi, egui::Button::new(tr("Bigger")))
                    .clicked()
                {
                    p.ui_scale = ((percent + 10).min(hi)) as f32 / 100.0;
                }
                if percent != 100 && ui.small_button(tr("Reset")).clicked() {
                    p.ui_scale = 1.0;
                }
            });
            ui.end_row();

            ui.label(tr("Language"));
            egui::ComboBox::from_id_salt("language")
                .selected_text(
                    crate::i18n::LANGUAGES
                        .iter()
                        .find(|l| l.code == p.language)
                        .map_or("English", |l| l.name),
                )
                .show_ui(ui, |ui| {
                    for l in &crate::i18n::LANGUAGES {
                        let (done, all) = crate::i18n::coverage(l.code);
                        let r = ui.selectable_value(&mut p.language, l.code.to_string(), l.name);
                        if l.code != "en" {
                            r.on_hover_text(crate::i18n::trf(
                                "{done} of {all} phrases translated",
                                &[("done", &done), ("all", &all)],
                            ));
                        }
                    }
                });
            ui.end_row();

            ui.label(tr("Layout"));
            ui.vertical(|ui| {
                let l = &mut p.layout;
                ui.checkbox(&mut l.tools_right, tr("Tools on the right"));
                ui.checkbox(&mut l.panel_left, tr("Side panel on the left"));
                ui.checkbox(&mut l.timeline_top, tr("Timeline at the top"));
            });
            ui.end_row();

            ui.label(tr("Side panel"));
            ui.vertical(|ui| {
                let order = p.layout.order();
                for (i, s) in order.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(i > 0, egui::Button::new(tr("Up")).small())
                            .on_hover_text(tr("Move up"))
                            .clicked()
                        {
                            p.layout.shift(i, -1);
                        }
                        if ui
                            .add_enabled(i + 1 < order.len(), egui::Button::new(tr("Down")).small())
                            .on_hover_text(tr("Move down"))
                            .clicked()
                        {
                            p.layout.shift(i, 1);
                        }
                        ui.label(s.label());
                    });
                }
                if p.layout.order() != Section::ALL.to_vec()
                    && ui.small_button(tr("Default order")).clicked()
                {
                    p.layout.sections = Section::ALL.to_vec();
                }
            });
            ui.end_row();
        });
    ui.weak(tr("Tab hides and shows the panels, for more room to draw."));
    if app.settings.prefs != before {
        crate::i18n::set_language(&app.settings.prefs.language);
        app.save_settings();
    }
}

/// Put changed preferences into effect.
fn apply(app: &mut App, before: &Prefs) {
    let now = app.settings.prefs.clone();
    if now.undo_mb != before.undo_mb {
        let budget = now.undo_bytes();
        app.history.set_budget(budget);
        for t in app.tabs.iter_mut().flatten() {
            t.history.set_budget(budget);
        }
    }
    if now.autosave_secs == 0 && before.autosave_secs != 0 {
        if let Some(st) = &app.storage {
            crate::settings::clear_all_autosaves(st);
        }
    }
}

fn autosave_label(secs: u32) -> String {
    match secs {
        0 => "Off".into(),
        s if s < 60 => format!("After {s} seconds"),
        60 => "After a minute".into(),
        s => format!("After {} minutes", s / 60),
    }
}

fn shortcuts(
    app: &mut App,
    ui: &mut egui::Ui,
    recording: &mut Option<Action>,
    filter: &mut String,
) {
    // a key pressed while recording becomes that action's shortcut
    if let Some(action) = *recording {
        let pressed = ui.input(|i| i.events.iter().find_map(Binding::from_event));
        if let Some(b) = pressed {
            *recording = None;
            if b != Binding::key(egui::Key::Escape, false, false, false) {
                if let Some(other) = app.keymap.used_by(b, action) {
                    app.notify(crate::i18n::trf(
                        "{text} was {label}'s: it isn't any more",
                        &[("text", &b.text()), ("label", &other.label())],
                    ));
                }
                app.keymap.assign(action, b);
                save_keys(app);
            }
        }
    }
    ui.horizontal(|ui| {
        ui.label(tr("Find"));
        ui.add(egui::TextEdit::singleline(filter).desired_width(200.0));
        if ui.small_button(tr("Reset all")).clicked() {
            app.keymap = Default::default();
            save_keys(app);
        }
    });
    ui.add_space(4.0);
    let needle = filter.to_lowercase();
    egui::ScrollArea::vertical()
        .max_height(380.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            let mut group = "";
            for action in Action::all() {
                if !action.label().to_lowercase().contains(&needle) {
                    continue;
                }
                if action.group() != group {
                    group = action.group();
                    ui.add_space(6.0);
                    ui.label(RichText::new(group).strong());
                }
                row(app, ui, action, recording);
            }
            ui.add_space(8.0);
            ui.weak(tr(
                "Fixed: arrow keys nudge (Shift: 8 pixels), Ctrl+X / C / V cut, copy \
                 and paste, Space+drag pans, Alt+click picks a colour, Shift and Alt \
                 add to and take from a selection.",
            ));
        });
}

fn row(app: &mut App, ui: &mut egui::Ui, action: Action, recording: &mut Option<Action>) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(220.0, 18.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_width(220.0);
                ui.add(egui::Label::new(action.label()).truncate());
            },
        );
        let keys = app.keymap.get(action).to_vec();
        if *recording == Some(action) {
            ui.label(
                RichText::new(tr("Press a key…  (Esc cancels)"))
                    .color(Color32::from_rgb(240, 200, 120)),
            );
        } else if keys.is_empty() {
            ui.weak(tr("none"));
        } else {
            for k in &keys {
                ui.label(RichText::new(k.text()).monospace());
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if keys != action.defaults()
                && ui
                    .small_button(tr("Reset"))
                    .on_hover_text(tr("Back to the default"))
                    .clicked()
            {
                app.keymap.set(action, action.defaults());
                save_keys(app);
            }
            if !keys.is_empty() && ui.small_button(tr("Clear")).clicked() {
                app.keymap.set(action, Vec::new());
                save_keys(app);
            }
            if ui.small_button(tr("Change")).clicked() {
                *recording = Some(action);
            }
        });
    });
}

fn save_keys(app: &mut App) {
    app.settings.keys = app.keymap.overrides();
    app.save_settings();
}
