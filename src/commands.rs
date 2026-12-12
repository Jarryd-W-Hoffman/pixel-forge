//! Every command in one list, for the command palette (Ctrl+K), the quick
//! bar of pinned commands, and focus mode.
//!
//! A command is a shortcut action, a menu item, a timeline button, a
//! script or a recent file. Each has an id that stays the same across
//! versions and languages, so pinned commands survive both.

use eframe::egui::{self, Key, RichText, Ui};

use crate::app::App;
use crate::files::{Dialog, Pending};
use crate::i18n::tr;
use crate::keymap::Action;

/// What running a command does.
#[derive(Clone)]
enum Run {
    Action(Action),
    Menu(fn(&mut App)),
    Script(crate::script::ScriptInfo),
    Open(std::path::PathBuf),
}

/// One thing the palette can run.
#[derive(Clone)]
pub struct Command {
    /// Stable: `action.undo`, `menu.palette-check`, `script.Outline`.
    pub id: String,
    /// What it does, translated.
    pub label: String,
    /// Where it lives in the menus, like "Image › Palette".
    pub place: String,
    /// Its shortcut, if it has one.
    pub keys: String,
    /// Greyed out (and not run) when it can't be done right now.
    pub enabled: bool,
    /// On or off, for settings like the pixel grid.
    pub checked: Option<bool>,
    run: Run,
}

/// The palette's state while it's open.
#[derive(Default)]
pub struct Palette {
    pub query: String,
    /// The highlighted row.
    pub at: usize,
    /// Focus the text box on the next frame.
    pub focus: bool,
}

/// How many commands the palette remembers as recently run.
const RECENT: usize = 8;

/// A menu-style command: id, label, place, whether it can run, what it
/// does, and whether it's on.
type Item = (
    &'static str,
    &'static str,
    &'static str,
    fn(&App) -> bool,
    fn(&mut App),
    Option<fn(&App) -> bool>,
);

fn always(_: &App) -> bool {
    true
}
fn has_selection(a: &App) -> bool {
    a.selection.is_some()
}
fn many_frames(a: &App) -> bool {
    a.doc.frames.len() > 1
}
fn many_layers(a: &App) -> bool {
    a.doc.layers.len() > 1
}
fn native(_: &App) -> bool {
    !crate::platform::WEB
}

/// The menu items and buttons that aren't shortcut actions.
fn items() -> Vec<Item> {
    use crate::adjust::Adjustment;
    let mut v: Vec<Item> = vec![
        // File
        (
            "menu.import-sheet",
            "Import sprite sheet…",
            "File",
            native,
            |a| a.import_sheet_dialog(),
            None,
        ),
        (
            "menu.import-sound",
            "Import sound…",
            "File",
            always,
            |a| a.import_audio(),
            None,
        ),
        (
            "timeline.remove-sound",
            "Remove sound",
            "Timeline",
            |a| a.audio.is_some(),
            |a| a.clear_audio(),
            None,
        ),
        (
            "menu.import-reference",
            "Import reference image…",
            "File",
            always,
            |a| a.import_reference(),
            None,
        ),
        (
            "menu.export-png-2",
            "Export PNG at 2×",
            "File",
            always,
            |a| a.export_png(2),
            None,
        ),
        (
            "menu.export-png-4",
            "Export PNG at 4×",
            "File",
            always,
            |a| a.export_png(4),
            None,
        ),
        (
            "menu.export-png-8",
            "Export PNG at 8×",
            "File",
            always,
            |a| a.export_png(8),
            None,
        ),
        (
            "menu.export-slices",
            "Export slices",
            "File",
            |a| !a.doc.slices.is_empty(),
            |a| a.export_slices(1),
            None,
        ),
        (
            "menu.collaborate",
            "Collaborate…",
            "File",
            native,
            |a| a.collab.open = true,
            None,
        ),
        (
            "menu.sync",
            "Sync to game…",
            "File",
            native,
            |a| a.open_sync(),
            None,
        ),
        (
            "menu.export-tilemap",
            "Export tilemap (Tiled)…",
            "File",
            |a| native(a) && a.doc.layers.iter().any(|l| l.tileset.is_some()),
            |a| a.export_tilemap(),
            None,
        ),
        (
            "menu.clear-recent",
            "Clear recent",
            "File",
            |a| native(a) && !a.settings.recent.is_empty(),
            |a| {
                a.settings.recent.clear();
                a.save_settings();
            },
            None,
        ),
        (
            "menu.quit",
            "Quit",
            "File",
            native,
            |a| a.request(Pending::Quit),
            None,
        ),
        // Edit
        ("menu.cut", "Cut", "Edit", has_selection, |a| a.cut(), None),
        (
            "menu.copy",
            "Copy",
            "Edit",
            has_selection,
            |a| {
                a.copy();
            },
            None,
        ),
        (
            "menu.paste",
            "Paste",
            "Edit",
            |a| a.clipboard.is_some(),
            |a| a.paste(),
            None,
        ),
        (
            "menu.replace-colour",
            "Replace colour…",
            "Edit",
            always,
            |a| a.open_replace_colour(),
            None,
        ),
        // Image
        (
            "menu.flip-h",
            "Flip horizontally",
            "Image",
            always,
            |a| a.flip(true),
            None,
        ),
        (
            "menu.flip-v",
            "Flip vertically",
            "Image",
            always,
            |a| a.flip(false),
            None,
        ),
        (
            "menu.rotate-cw",
            "Rotate 90° clockwise",
            "Image",
            always,
            |a| a.transform(|px, w, h| crate::transform::rotate90(px, w, h, true)),
            None,
        ),
        (
            "menu.rotate-acw",
            "Rotate 90° anticlockwise",
            "Image",
            always,
            |a| a.transform(|px, w, h| crate::transform::rotate90(px, w, h, false)),
            None,
        ),
        (
            "menu.rotate-180",
            "Rotate 180°",
            "Image",
            always,
            |a| {
                a.transform(|px, w, h| {
                    crate::transform::rotate_scale(
                        px,
                        w,
                        h,
                        180.0,
                        1.0,
                        crate::transform::Resample::RotSprite,
                    )
                })
            },
            None,
        ),
        (
            "menu.rotate-scale",
            "Rotate and scale…",
            "Image",
            always,
            |a| a.open_rotate_scale(),
            None,
        ),
        (
            "menu.hue-sat",
            "Hue / saturation…",
            "Image › Adjustments",
            always,
            |a| a.open_adjust(Adjustment::hue_sat()),
            None,
        ),
        (
            "menu.bright-contrast",
            "Brightness / contrast…",
            "Image › Adjustments",
            always,
            |a| a.open_adjust(Adjustment::bright_contrast()),
            None,
        ),
        (
            "menu.curves",
            "Curves…",
            "Image › Adjustments",
            always,
            |a| a.open_adjust(Adjustment::curves()),
            None,
        ),
        (
            "menu.invert",
            "Invert colours",
            "Image › Adjustments",
            always,
            |a| a.open_adjust(Adjustment::Invert),
            None,
        ),
        (
            "menu.normal-map",
            "Normal map…",
            "Image",
            always,
            |a| a.dialog = Some(Dialog::Normals(Default::default())),
            None,
        ),
        (
            "menu.outline",
            "Outline…",
            "Image",
            always,
            |a| a.open_outline(),
            None,
        ),
        (
            "menu.canvas-size",
            "Canvas size…",
            "Image",
            always,
            |a| a.open_canvas_size(),
            None,
        ),
        (
            "menu.new-tilemap",
            "New tilemap layer…",
            "Image › Tilemap",
            always,
            |a| a.open_tilemap(false),
            None,
        ),
        (
            "menu.convert-tilemap",
            "Convert layer to tilemap…",
            "Image › Tilemap",
            |a| a.tileset().is_none() && !a.doc.layers[a.layer].group,
            |a| a.open_tilemap(true),
            None,
        ),
        (
            "menu.rgb",
            "RGB",
            "Image › Colour mode",
            |a| a.doc.indexed,
            |a| a.set_indexed(false, crate::colour::Dither::None),
            Some(|a| !a.doc.indexed),
        ),
        (
            "menu.indexed",
            "Indexed…",
            "Image › Colour mode",
            |a| !a.doc.indexed,
            |a| a.open_indexed(),
            Some(|a| a.doc.indexed),
        ),
        (
            "menu.reduce",
            "Reduce colours…",
            "Image",
            always,
            |a| a.open_reduce(),
            None,
        ),
        (
            "menu.variants",
            "Colour variants…",
            "Image",
            always,
            |a| a.open_variants(),
            None,
        ),
        (
            "menu.palette-add",
            "Add primary colour",
            "Image › Palette",
            always,
            |a| a.add_palette_colour(a.primary),
            None,
        ),
        (
            "menu.palette-remove",
            "Remove primary colour",
            "Image › Palette",
            |a| a.doc.palette.contains(&a.primary),
            |a| {
                if let Some(i) = a.doc.palette.iter().position(|c| *c == a.primary) {
                    a.remove_palette_colour(i);
                }
            },
            None,
        ),
        (
            "menu.ramp",
            "New ramp…",
            "Image › Palette",
            always,
            |a| a.dialog = Some(Dialog::Ramp(crate::ramp::RampOptions::new(a.primary))),
            None,
        ),
        (
            "menu.palette-from-image",
            "From image…",
            "Image › Palette",
            always,
            |a| a.palette_from_image(),
            None,
        ),
        (
            "menu.palette-check",
            "Check palette…",
            "Image › Palette",
            always,
            |a| a.dialog = Some(Dialog::PaletteCheck(0.05)),
            None,
        ),
        (
            "menu.palette-load",
            "Load palette…",
            "Image › Palette",
            always,
            |a| a.load_palette(),
            None,
        ),
        (
            "menu.lospec",
            "Download from Lospec…",
            "Image › Palette",
            native,
            |a| {
                a.dialog = Some(Dialog::Lospec {
                    input: String::new(),
                    error: None,
                })
            },
            None,
        ),
        (
            "menu.palette-save",
            "Save palette…",
            "Image › Palette",
            always,
            |a| a.save_palette(),
            None,
        ),
        (
            "menu.palette-reset",
            "Reset to default",
            "Image › Palette",
            always,
            |a| a.set_palette(crate::palette::default_palette()),
            None,
        ),
        // View
        (
            "menu.slices",
            "Slices",
            "View",
            always,
            |a| a.show_slices = !a.show_slices,
            Some(|a| a.show_slices),
        ),
        (
            "menu.custom-grid",
            "Custom grid",
            "View",
            always,
            |a| a.show_custom_grid = !a.show_custom_grid,
            Some(|a| a.show_custom_grid),
        ),
        (
            "menu.snap",
            "Snap to grid and guides",
            "View",
            always,
            |a| a.snap = !a.snap,
            Some(|a| a.snap),
        ),
        (
            "menu.grid-settings",
            "Grid settings…",
            "View",
            always,
            |a| a.dialog = Some(Dialog::GridSettings(a.doc.aids.grid)),
            None,
        ),
        (
            "menu.lighting",
            "Lighting preview",
            "View",
            always,
            |a| {
                a.light.on = !a.light.on;
                a.dirty = true;
            },
            Some(|a| a.light.on),
        ),
        (
            "menu.rulers",
            "Rulers and guides",
            "View",
            always,
            |a| a.show_rulers = !a.show_rulers,
            Some(|a| a.show_rulers),
        ),
        (
            "menu.clear-guides",
            "Clear guides",
            "View",
            |a| !a.doc.aids.guides.is_empty(),
            |a| a.set_guides(Vec::new()),
            None,
        ),
        (
            "menu.pixel-square",
            "Square (1:1)",
            "View › Pixel shape",
            always,
            |a| a.set_pixel_ratio((1, 1)),
            Some(|a| a.doc.aids.pixel_ratio == (1, 1)),
        ),
        (
            "menu.pixel-wide",
            "Wide (2:1)",
            "View › Pixel shape",
            always,
            |a| a.set_pixel_ratio((2, 1)),
            Some(|a| a.doc.aids.pixel_ratio == (2, 1)),
        ),
        (
            "menu.pixel-tall",
            "Tall (1:2)",
            "View › Pixel shape",
            always,
            |a| a.set_pixel_ratio((1, 2)),
            Some(|a| a.doc.aids.pixel_ratio == (1, 2)),
        ),
        (
            "menu.preview",
            "Preview window",
            "View",
            always,
            |a| a.toggle_preview(),
            Some(|a| a.preview.is_some()),
        ),
        // Timeline
        (
            "timeline.new-frame",
            "New frame",
            "Timeline",
            always,
            |a| a.add_frame(),
            None,
        ),
        (
            "timeline.duplicate-frame",
            "Duplicate frame",
            "Timeline",
            always,
            |a| a.duplicate_frame(),
            None,
        ),
        (
            "timeline.duplicate-linked",
            "Duplicate frame linked",
            "Timeline",
            always,
            |a| a.duplicate_frame_linked(),
            None,
        ),
        (
            "timeline.delete-frame",
            "Delete frame",
            "Timeline",
            many_frames,
            |a| a.delete_frame(),
            None,
        ),
        (
            "timeline.frame-left",
            "Move frame left",
            "Timeline",
            |a| a.frame > 0,
            |a| a.move_frame(false),
            None,
        ),
        (
            "timeline.frame-right",
            "Move frame right",
            "Timeline",
            |a| a.frame + 1 < a.doc.frames.len(),
            |a| a.move_frame(true),
            None,
        ),
        (
            "timeline.timing",
            "Frame timing…",
            "Timeline",
            many_frames,
            |a| a.open_timing(),
            None,
        ),
        (
            "image.hue-shift",
            "Hue-shift shading…",
            "Image › Adjustments",
            always,
            |a| a.dialog = Some(Dialog::HueShift(Default::default())),
            None,
        ),
        (
            "rig.tween-poses",
            "Tween poses",
            "Pose",
            |a| {
                let (x, y) = a.selected_frames();
                y >= x + 2
            },
            |a| a.tween_poses(a.pose_easing),
            None,
        ),
        (
            "rig.reset-pose",
            "Reset pose",
            "Pose",
            |a| a.doc.bone_of(a.layer).is_some(),
            |a| a.reset_pose(),
            None,
        ),
        (
            "timeline.smear",
            "Smear frame…",
            "Timeline",
            |a| a.frame + 1 < a.doc.frames.len(),
            |a| a.open_smear(),
            None,
        ),
        (
            "timeline.lip-sync",
            "Lip sync…",
            "Timeline",
            always,
            |a| a.open_lip_sync(),
            None,
        ),
        (
            "timeline.new-tag",
            "New tag",
            "Timeline",
            always,
            |a| a.new_tag_dialog(),
            None,
        ),
        (
            "timeline.onion",
            "Onion skin",
            "Timeline",
            always,
            |a| {
                a.onion = !a.onion;
                a.dirty = true;
            },
            Some(|a| a.onion),
        ),
        (
            "timeline.new-layer",
            "New layer",
            "Timeline",
            always,
            |a| a.add_layer(),
            None,
        ),
        (
            "timeline.new-group",
            "New group",
            "Timeline",
            always,
            |a| a.new_group(),
            None,
        ),
        (
            "timeline.duplicate-layer",
            "Duplicate layer",
            "Timeline",
            always,
            |a| a.duplicate_layer(),
            None,
        ),
        (
            "timeline.delete-layer",
            "Delete layer",
            "Timeline",
            many_layers,
            |a| a.delete_layer(),
            None,
        ),
        (
            "timeline.merge-down",
            "Merge down",
            "Timeline",
            |a| a.layer > 0,
            |a| a.merge_down(),
            None,
        ),
        // Help
        (
            "menu.about",
            "About Pixel Forge",
            "Help",
            always,
            |a| a.dialog = Some(Dialog::About),
            None,
        ),
    ];
    // colour vision, mirror modes and tiled preview: one command each
    v.extend([
        (
            "vision.normal",
            "Colour vision: normal",
            "View › Colour vision",
            always as fn(&App) -> bool,
            (|a: &mut App| a.set_vision(crate::palette_tools::Vision::Normal)) as fn(&mut App),
            Some((|a: &App| a.vision == crate::palette_tools::Vision::Normal) as fn(&App) -> bool),
        ),
        (
            "vision.protanopia",
            "Colour vision: protanopia",
            "View › Colour vision",
            always,
            |a| a.set_vision(crate::palette_tools::Vision::Protanopia),
            Some(|a| a.vision == crate::palette_tools::Vision::Protanopia),
        ),
        (
            "vision.deuteranopia",
            "Colour vision: deuteranopia",
            "View › Colour vision",
            always,
            |a| a.set_vision(crate::palette_tools::Vision::Deuteranopia),
            Some(|a| a.vision == crate::palette_tools::Vision::Deuteranopia),
        ),
        (
            "vision.tritanopia",
            "Colour vision: tritanopia",
            "View › Colour vision",
            always,
            |a| a.set_vision(crate::palette_tools::Vision::Tritanopia),
            Some(|a| a.vision == crate::palette_tools::Vision::Tritanopia),
        ),
        (
            "vision.greyscale",
            "Colour vision: greyscale",
            "View › Colour vision",
            always,
            |a| a.set_vision(crate::palette_tools::Vision::Greyscale),
            Some(|a| a.vision == crate::palette_tools::Vision::Greyscale),
        ),
        (
            "mirror.off",
            "Mirror: off",
            "Tool options",
            always,
            |a| a.opts.mirror = crate::tools::Mirror::Off,
            Some(|a| a.opts.mirror == crate::tools::Mirror::Off),
        ),
        (
            "mirror.x",
            "Mirror: left-right",
            "Tool options",
            always,
            |a| a.opts.mirror = crate::tools::Mirror::X,
            Some(|a| a.opts.mirror == crate::tools::Mirror::X),
        ),
        (
            "mirror.y",
            "Mirror: top-bottom",
            "Tool options",
            always,
            |a| a.opts.mirror = crate::tools::Mirror::Y,
            Some(|a| a.opts.mirror == crate::tools::Mirror::Y),
        ),
        (
            "mirror.both",
            "Mirror: both ways",
            "Tool options",
            always,
            |a| a.opts.mirror = crate::tools::Mirror::Both,
            Some(|a| a.opts.mirror == crate::tools::Mirror::Both),
        ),
        (
            "mirror.radial",
            "Mirror: radial",
            "Tool options",
            always,
            |a| a.opts.mirror = crate::tools::Mirror::Radial,
            Some(|a| a.opts.mirror == crate::tools::Mirror::Radial),
        ),
        (
            "mirror.curve",
            "Mirror: across a curve",
            "Tool options",
            always,
            |a| a.opts.mirror = crate::tools::Mirror::Curve,
            Some(|a| a.opts.mirror == crate::tools::Mirror::Curve),
        ),
        (
            "mirror.draw-curve",
            "Draw the mirror's curve",
            "Tool options",
            always,
            |a| a.draw_axis(),
            None,
        ),
        (
            "tiled.off",
            "Tiled preview: off",
            "View › Tiled preview",
            always,
            |a| a.tiled = crate::canvas::Tiled::Off,
            Some(|a| a.tiled == crate::canvas::Tiled::Off),
        ),
        (
            "tiled.x",
            "Tiled preview: left-right",
            "View › Tiled preview",
            always,
            |a| a.tiled = crate::canvas::Tiled::X,
            Some(|a| a.tiled == crate::canvas::Tiled::X),
        ),
        (
            "tiled.y",
            "Tiled preview: top-bottom",
            "View › Tiled preview",
            always,
            |a| a.tiled = crate::canvas::Tiled::Y,
            Some(|a| a.tiled == crate::canvas::Tiled::Y),
        ),
        (
            "tiled.both",
            "Tiled preview: both ways",
            "View › Tiled preview",
            always,
            |a| a.tiled = crate::canvas::Tiled::Both,
            Some(|a| a.tiled == crate::canvas::Tiled::Both),
        ),
    ]);
    v
}

/// Translate each part of a place like "Image › Palette".
fn place(p: &str) -> String {
    p.split(" › ").map(tr).collect::<Vec<_>>().join(" › ")
}

/// Where an action is found, for the palette's second column.
fn action_place(a: Action) -> &'static str {
    match a.group() {
        "Files and tabs" => "File",
        "Editing" => "Edit",
        "Tools" => "Tools",
        "Colour and brush" => "Tool options",
        "Animation" => "Timeline",
        "View" => "View",
        "Scripts" => "Scripts",
        _ => "Image › Tilemap",
    }
}

impl App {
    /// Every command, as things stand right now.
    pub fn commands(&self) -> Vec<Command> {
        let mut out = Vec::new();
        for a in Action::all() {
            let enabled = match a {
                Action::Undo => self.history.can_undo() || self.floating.is_some(),
                Action::Redo => self.history.can_redo(),
                Action::Deselect | Action::DeleteSelection | Action::NewBrush => {
                    self.selection.is_some()
                }
                Action::RepeatScript => self.last_script.is_some(),
                Action::TileFlipH | Action::TileFlipV | Action::TileTurn => {
                    self.tileset().is_some()
                }
                // the palette is already open, and Commit and Cancel are
                // for the keys
                Action::CommandPalette | Action::Commit | Action::Cancel => continue,
                _ => true,
            };
            let checked = match a {
                Action::ToggleGrid => Some(self.show_grid),
                Action::ToggleHistory => Some(self.show_history),
                Action::TogglePanels => Some(self.hide_panels),
                Action::FocusMode => Some(self.focus),
                Action::Tool(t) => Some(self.tool == t),
                _ => None,
            };
            out.push(Command {
                id: format!("action.{}", a.id()),
                label: a.label(),
                place: place(action_place(a)),
                keys: self.keymap.label(a),
                enabled,
                checked,
                run: Run::Action(a),
            });
        }
        for (id, label, at, can, run, on) in items() {
            out.push(Command {
                id: id.into(),
                label: tr(label).into(),
                place: place(at),
                keys: String::new(),
                enabled: can(self),
                checked: on.map(|f| f(self)),
                run: Run::Menu(run),
            });
        }
        if let Some(dir) = self.scripts_dir() {
            for s in crate::script::scan(&dir) {
                if s.events.is_empty() {
                    out.push(Command {
                        id: format!("script.{}", s.name),
                        label: crate::i18n::trf("Run script: {name}", &[("name", &s.name)]),
                        place: tr("Scripts").into(),
                        keys: String::new(),
                        enabled: true,
                        checked: None,
                        run: Run::Script(s),
                    });
                }
            }
        }
        if !crate::platform::WEB {
            for path in &self.settings.recent {
                out.push(Command {
                    id: format!("recent.{}", path.display()),
                    label: crate::i18n::trf(
                        "Open recent: {name}",
                        &[("name", &crate::files::display_name(path))],
                    ),
                    place: path
                        .parent()
                        .map(|p| p.display().to_string())
                        .unwrap_or_default(),
                    keys: String::new(),
                    enabled: true,
                    checked: None,
                    run: Run::Open(path.clone()),
                });
            }
        }
        out
    }

    /// Run a command (if it can run now) and remember it as recent.
    pub fn run_command(&mut self, c: &Command, ctx: &egui::Context) {
        if !c.enabled {
            return;
        }
        match &c.run {
            Run::Action(a) => self.perform(*a, ctx),
            Run::Menu(f) => f(self),
            Run::Script(s) => self.run_script(s),
            Run::Open(p) => self.request(Pending::Open(Some(p.clone()))),
        }
        let recent = &mut self.settings.recent_commands;
        recent.retain(|id| *id != c.id);
        recent.insert(0, c.id.clone());
        recent.truncate(RECENT);
        self.save_settings();
    }

    /// Run the command with this id, if there is one.
    #[cfg(test)]
    pub fn run_command_id(&mut self, id: &str, ctx: &egui::Context) {
        if let Some(c) = self.commands().into_iter().find(|c| c.id == id) {
            self.run_command(&c, ctx);
        }
    }

    pub fn open_command_palette(&mut self) {
        self.palette = Some(Palette {
            focus: true,
            ..Default::default()
        });
    }

    /// The commands matching what's typed, best first. With nothing
    /// typed: the recent ones, then the rest in menu order.
    pub fn palette_matches(&self, query: &str) -> Vec<Command> {
        let all = self.commands();
        let recent = &self.settings.recent_commands;
        if query.trim().is_empty() {
            let mut out: Vec<Command> = recent
                .iter()
                .filter_map(|id| all.iter().find(|c| &c.id == id).cloned())
                .collect();
            out.extend(all.into_iter().filter(|c| !recent.contains(&c.id)));
            return out;
        }
        let mut scored: Vec<(i32, Command)> = all
            .into_iter()
            .filter_map(|c| {
                let mut s = score(query, &c.label, &c.place, &c.id)?;
                // what you ran lately ranks higher, the latest most
                if let Some(k) = recent.iter().position(|id| *id == c.id) {
                    s += 40 - 4 * k as i32;
                }
                if !c.enabled {
                    s -= 20;
                }
                Some((s, c))
            })
            .collect();
        scored.sort_by_key(|s| std::cmp::Reverse(s.0));
        scored.into_iter().map(|(_, c)| c).collect()
    }

    /// Pin a command to the quick bar, or take it off.
    pub fn toggle_pin(&mut self, id: &str) {
        let bar = &mut self.settings.quick_bar;
        match bar.iter().position(|p| p == id) {
            Some(i) => {
                bar.remove(i);
            }
            None => bar.push(id.to_string()),
        }
        self.save_settings();
    }

    /// Enter or leave focus mode: only the canvas, full screen.
    pub fn toggle_focus(&mut self, ctx: &egui::Context) {
        self.focus = !self.focus;
        if !crate::platform::WEB {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.focus));
        }
        if self.focus {
            self.focus_hint = ctx.input(|i| i.time);
        }
    }

    /// The command palette, while it's open.
    pub fn command_palette(&mut self, ctx: &egui::Context) {
        let Some(mut pal) = self.palette.take() else {
            return;
        };
        let (up, down, enter, escape) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, Key::ArrowDown),
                i.key_pressed(Key::Enter),
                i.key_pressed(Key::Escape),
            )
        });
        let matches = self.palette_matches(&pal.query);
        let shown = matches.len().min(12);
        if down && shown > 0 {
            pal.at = (pal.at + 1) % shown;
        }
        if up && shown > 0 {
            pal.at = (pal.at + shown - 1) % shown;
        }
        pal.at = pal.at.min(shown.saturating_sub(1));
        let mut run = None;
        let mut pin = None;
        let mut close = escape;
        let screen = ctx.content_rect();
        let width = 520.0_f32.min(screen.width() - 40.0);
        let area = egui::Area::new(egui::Id::unique("command-palette"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(
                screen.center().x - width / 2.0,
                screen.top() + 60.0,
            ))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(width);
                    let before = pal.query.clone();
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut pal.query)
                            .hint_text(tr("Type a command…"))
                            .desired_width(f32::INFINITY),
                    );
                    if pal.focus {
                        edit.request_focus();
                        pal.focus = false;
                    }
                    if pal.query != before {
                        pal.at = 0;
                    }
                    ui.separator();
                    if shown == 0 {
                        ui.weak(tr("No command matches"));
                    }
                    for (k, c) in matches.iter().take(shown).enumerate() {
                        let pinned = self.settings.quick_bar.contains(&c.id);
                        let row = ui.horizontal(|ui| {
                            if star(ui, pinned)
                                .on_hover_text(if pinned {
                                    tr("Take off the quick bar")
                                } else {
                                    tr("Pin to the quick bar")
                                })
                                .clicked()
                            {
                                pin = Some(c.id.clone());
                            }
                            tick(ui, c.checked == Some(true));
                            let mut text = RichText::new(&c.label);
                            if !c.enabled {
                                text = text.weak();
                            }
                            let resp = ui.add(
                                egui::Button::selectable(k == pal.at, text)
                                    .shortcut_text(c.keys.as_str())
                                    .min_size(egui::vec2(ui.available_width() - 150.0, 0.0)),
                            );
                            ui.weak(&c.place);
                            resp
                        });
                        let resp = row.inner;
                        if resp.hovered() && ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO) {
                            pal.at = k;
                        }
                        if resp.clicked() {
                            run = Some(c.clone());
                        }
                        if k == pal.at && (up || down) {
                            resp.scroll_to_me(None);
                        }
                    }
                    if matches.len() > shown {
                        ui.weak(crate::i18n::trf(
                            "{n} more: keep typing",
                            &[("n", &(matches.len() - shown))],
                        ));
                    }
                    ui.weak(tr(
                        "Up and Down choose · Enter runs · the star pins it to the quick bar · Esc closes",
                    ));
                });
            });
        if enter && run.is_none() {
            run = matches.get(pal.at).cloned();
        }
        // a click anywhere else closes it
        if ctx.input(|i| i.pointer.any_pressed())
            && !area.response.contains_pointer()
            && pin.is_none()
        {
            close = true;
        }
        if let Some(id) = pin {
            self.toggle_pin(&id);
        }
        if let Some(c) = run {
            if c.enabled {
                self.run_command(&c, ctx);
                close = true;
            } else {
                self.notify(tr("That can't be done right now"));
            }
        }
        if !close {
            self.palette = Some(pal);
        }
    }

    /// The pinned commands, as a row of buttons under the menus.
    pub fn quick_bar(&mut self, ui: &mut Ui) {
        let all = self.commands();
        let mut run = None;
        let mut unpin = None;
        let mut shift = None;
        let ids = self.settings.quick_bar.clone();
        ui.horizontal_wrapped(|ui| {
            for (k, id) in ids.iter().enumerate() {
                let Some(c) = all.iter().find(|c| &c.id == id) else {
                    continue; // a script that's gone, say
                };
                let mut button = egui::Button::new(&c.label).small();
                if let Some(on) = c.checked {
                    button = button.selected(on);
                }
                let resp = ui
                    .add_enabled(c.enabled, button)
                    .on_hover_text(if c.keys.is_empty() {
                        c.place.clone()
                    } else {
                        format!("{}  ({})", c.place, c.keys)
                    });
                if resp.clicked() {
                    run = Some(c.clone());
                }
                resp.context_menu(|ui| {
                    if ui.button(tr("Move left")).clicked() {
                        shift = Some((k, -1));
                    }
                    if ui.button(tr("Move right")).clicked() {
                        shift = Some((k, 1));
                    }
                    if ui.button(tr("Take off the quick bar")).clicked() {
                        unpin = Some(id.clone());
                    }
                });
            }
            if ui
                .small_button("+")
                .on_hover_text(tr(
                    "Pin more commands: find them with Ctrl+K and click the star",
                ))
                .clicked()
            {
                self.open_command_palette();
            }
        });
        if let Some(c) = run {
            self.run_command(&c, ui.ctx());
        }
        if let Some(id) = unpin {
            self.toggle_pin(&id);
        }
        if let Some((k, d)) = shift {
            let bar = &mut self.settings.quick_bar;
            let to = k as i32 + d;
            if to >= 0 && (to as usize) < bar.len() {
                bar.swap(k, to as usize);
                self.save_settings();
            }
        }
    }

    /// In focus mode: a hint for a few seconds of how to get out.
    pub fn focus_overlay(&mut self, ctx: &egui::Context) {
        if !self.focus {
            return;
        }
        let now = ctx.input(|i| i.time);
        let age = now - self.focus_hint;
        if age > 3.0 {
            return;
        }
        ctx.request_repaint();
        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::unique("focus-hint"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 24.0))
            .interactable(false)
            .show(ctx, |ui| {
                ui.set_max_width(screen.width());
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.label(crate::i18n::trf(
                        "Focus mode: {focus} or Esc to leave · {palette} for every command",
                        &[
                            ("focus", &self.keymap.label(Action::FocusMode)),
                            ("palette", &self.keymap.label(Action::CommandPalette)),
                        ],
                    ));
                });
            });
    }

    // dialogs the menus and the palette both open

    pub fn open_replace_colour(&mut self) {
        self.dialog = Some(Dialog::ReplaceColour {
            from: self.primary,
            to: self.secondary,
            tolerance: 0,
            scope: crate::colour::Scope::Cel,
        });
    }

    pub fn open_rotate_scale(&mut self) {
        self.dialog = Some(Dialog::Transform {
            degrees: 0.0,
            percent: 100.0,
            how: crate::transform::Resample::RotSprite,
        });
    }

    pub fn open_outline(&mut self) {
        // outlines are almost always dark: start with the palette's darkest
        // colour (the primary is often the art's own colour, which would vanish)
        let luma =
            |c: &crate::document::Rgba| 299 * c[0] as u32 + 587 * c[1] as u32 + 114 * c[2] as u32;
        let colour = self
            .doc
            .palette
            .iter()
            .filter(|c| c[3] == 255)
            .min_by_key(|c| luma(c))
            .copied()
            .unwrap_or([0, 0, 0, 255]);
        self.dialog = Some(Dialog::Outline {
            colour,
            place: crate::transform::OutlinePlace::Outside,
            shape: crate::transform::OutlineShape::Round,
            frames: Default::default(),
        });
    }

    pub fn open_canvas_size(&mut self) {
        self.dialog = Some(Dialog::Resize {
            width: self.doc.width,
            height: self.doc.height,
            anchor: (1, 1),
        });
    }

    pub fn open_tilemap(&mut self, convert: bool) {
        self.dialog = Some(Dialog::Tilemap {
            convert,
            tile_w: 16,
            tile_h: 16,
        });
    }

    pub fn open_indexed(&mut self) {
        self.dialog = Some(Dialog::Indexed {
            dither: crate::colour::Dither::None,
            changes: crate::colour::off_palette(&self.doc),
        });
    }

    pub fn set_vision(&mut self, v: crate::palette_tools::Vision) {
        self.vision = v;
        self.dirty = true;
    }

    pub fn toggle_preview(&mut self) {
        self.preview = match self.preview {
            Some(_) => None,
            None => Some(crate::panels::Preview::new(self, 0.0)),
        };
    }
}

/// A star to click: filled when the command is pinned.
fn star(ui: &mut Ui, filled: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::click());
    let c = rect.center();
    let colour = if filled {
        egui::Color32::from_rgb(240, 200, 90)
    } else if resp.hovered() {
        ui.visuals().strong_text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    let pts: Vec<egui::Pos2> = (0..10)
        .map(|k| {
            let r = if k % 2 == 0 { 7.0 } else { 3.0 };
            let a = std::f32::consts::PI * (k as f32 / 5.0 - 0.5);
            c + egui::vec2(a.cos(), a.sin()) * r
        })
        .collect();
    let p = ui.painter();
    if filled {
        // a star isn't convex: fill it as triangles from the middle
        for k in 0..10 {
            p.add(egui::Shape::convex_polygon(
                vec![c, pts[k], pts[(k + 1) % 10]],
                colour,
                egui::Stroke::NONE,
            ));
        }
    } else {
        p.add(egui::Shape::closed_line(
            pts,
            egui::Stroke::new(1.2, colour),
        ));
    }
    resp
}

/// A tick for settings that are on, or the same space when they're off.
fn tick(ui: &mut Ui, on: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 16.0), egui::Sense::hover());
    if on {
        let s = egui::Stroke::new(1.8, ui.visuals().strong_text_color());
        let at = |x: f32, y: f32| rect.left_top() + egui::vec2(x, y);
        ui.painter().line_segment([at(1.0, 8.5), at(4.5, 12.0)], s);
        ui.painter().line_segment([at(4.5, 12.0), at(11.0, 4.0)], s);
    }
}

/// How well `query` matches a command, or None if it doesn't. Every word
/// typed must appear in order (letters may be spread out, as in "rcol"
/// for "Replace colour"); matches at the starts of words, in the label
/// and close together score higher.
pub fn score(query: &str, label: &str, place: &str, id: &str) -> Option<i32> {
    let label_l = label.to_lowercase();
    let hay = format!(
        "{label_l} {} {}",
        place.to_lowercase(),
        id.replace(['.', '-'], " ")
    );
    let mut total = 0;
    for word in query.to_lowercase().split_whitespace() {
        // the better of the label alone and everything (less a bit)
        let in_label = subsequence(word, &label_l);
        let anywhere = subsequence(word, &hay).map(|s| s - 10);
        total += in_label.max(anywhere)?;
    }
    let q = query.trim().to_lowercase();
    if label_l == q || label_l.trim_end_matches('…') == q {
        total += 60;
    } else if label_l.starts_with(&q) {
        total += 30;
    }
    Some(total - label.len() as i32 / 8)
}

/// Find `needle`'s letters in order in `hay`: a score for how well they
/// line up, or None.
fn subsequence(needle: &str, hay: &str) -> Option<i32> {
    if let Some(at) = hay.find(needle) {
        // all together: best at the start of a word
        let start = at == 0 || !hay[..at].ends_with(char::is_alphanumeric);
        return Some(20 + needle.len() as i32 * 3 + if start { 15 } else { 0 });
    }
    // the best way to line the letters up: best[j] is the best score
    // with the letters so far, the last one at hay[j]
    let hay: Vec<char> = hay.chars().collect();
    let start = |j: usize| j == 0 || !hay[j - 1].is_alphanumeric();
    let mut best: Vec<Option<i32>> = vec![None; hay.len()];
    for (i, n) in needle.chars().enumerate() {
        let mut next = vec![None; hay.len()];
        for j in 0..hay.len() {
            if hay[j] != n {
                continue;
            }
            let own = if start(j) { 5 } else { 1 };
            next[j] = if i == 0 {
                Some(own)
            } else {
                (0..j)
                    .filter_map(|k| {
                        let s = best[k]?;
                        // next to the one before: a run of letters
                        Some(s + if k + 1 == j { own.max(3) } else { own })
                    })
                    .max()
            };
        }
        best = next;
    }
    best.into_iter().flatten().max()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Document;

    fn app() -> App {
        App::with_document(Document::new(8, 8))
    }

    #[test]
    fn every_command_has_its_own_id() {
        let a = app();
        let cmds = a.commands();
        let mut ids: Vec<&str> = cmds.iter().map(|c| c.id.as_str()).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n, "duplicate command ids");
        assert!(n > 100, "only {n} commands");
    }

    #[test]
    fn typing_finds_the_right_command() {
        let a = app();
        let first = |q: &str| a.palette_matches(q)[0].id.clone();
        assert_eq!(first("undo"), "action.undo");
        assert_eq!(first("check pal"), "menu.palette-check");
        assert_eq!(first("rcol"), "menu.replace-colour");
        assert_eq!(first("canvas size"), "menu.canvas-size");
        assert_eq!(first("deuter"), "vision.deuteranopia");
        // places count too: "adjustments" finds the four adjustments
        let adj: Vec<_> = a
            .palette_matches("adjustments")
            .into_iter()
            .take(4)
            .collect();
        assert!(
            adj.iter().all(|c| c.place.contains("Adjustments")),
            "{:?}",
            adj.iter().map(|c| &c.id).collect::<Vec<_>>()
        );
        assert!(a.palette_matches("zzqqx").is_empty());
    }

    #[test]
    fn recent_commands_come_first() {
        let mut a = app();
        let ctx = egui::Context::default();
        a.run_command_id("menu.custom-grid", &ctx);
        assert!(a.show_custom_grid);
        a.run_command_id("action.toggle-grid", &ctx);
        let list = a.palette_matches("");
        assert_eq!(list[0].id, "action.toggle-grid");
        assert_eq!(list[1].id, "menu.custom-grid");
        // and they rank higher when typed for
        assert_eq!(a.palette_matches("grid")[0].id, "action.toggle-grid");
    }

    #[test]
    fn commands_that_cant_run_dont() {
        let mut a = app();
        let ctx = egui::Context::default();
        let undo = a
            .commands()
            .into_iter()
            .find(|c| c.id == "action.undo")
            .unwrap();
        assert!(!undo.enabled);
        let frames = a.doc.frames.len();
        a.run_command_id("timeline.delete-frame", &ctx); // the only frame
        assert_eq!(a.doc.frames.len(), frames);
        a.run_command_id("timeline.new-frame", &ctx);
        assert_eq!(a.doc.frames.len(), frames + 1);
        a.run_command_id("action.undo", &ctx);
        assert_eq!(a.doc.frames.len(), frames);
    }

    #[test]
    fn pins_keep_their_order_and_survive_a_restart() {
        let mut a = app();
        a.toggle_pin("menu.outline");
        a.toggle_pin("action.undo");
        a.toggle_pin("vision.greyscale");
        a.toggle_pin("action.undo");
        assert_eq!(a.settings.quick_bar, ["menu.outline", "vision.greyscale"]);
        let json = serde_json::to_string(&a.settings).unwrap();
        let back: crate::settings::Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.quick_bar, a.settings.quick_bar);
    }

    #[test]
    fn focus_mode_hides_everything_and_esc_leaves() {
        let mut a = app();
        let ctx = egui::Context::default();
        a.perform(Action::FocusMode, &ctx);
        assert!(a.focus);
        a.perform(Action::Cancel, &ctx);
        assert!(!a.focus, "Esc with nothing to cancel leaves focus mode");
        // with a selection, Esc deselects first
        a.perform(Action::FocusMode, &ctx);
        a.select_all();
        a.perform(Action::Cancel, &ctx);
        assert!(a.focus && a.selection.is_none());
    }

    #[test]
    fn esc_puts_moved_pixels_back_then_deselects() {
        let mut a = app();
        let ctx = egui::Context::default();
        let red = crate::palette::rgb(0xff0000);
        let i = a.doc.index(1, 1).unwrap();
        a.doc.buffer_mut(0, 0)[i] = red;
        let before = a.doc.buffer(0, 0).to_vec();
        a.selection = Some(crate::selection::Sel::rect(0, 0, 3, 3));
        a.nudge(0, 1);
        a.nudge(1, 0);
        assert_ne!(a.doc.buffer(0, 0).to_vec(), before, "the block moved");
        a.perform(Action::Cancel, &ctx);
        assert_eq!(a.doc.buffer(0, 0).to_vec(), before, "Esc puts it back");
        assert!(a.floating.is_none());
        assert_eq!(a.selection, Some(crate::selection::Sel::rect(0, 0, 3, 3)));
        assert!(!a.history.can_undo(), "nothing to undo: it never happened");
        a.perform(Action::Cancel, &ctx);
        assert!(a.selection.is_none(), "a second Esc deselects");
    }

    #[test]
    fn undo_and_redo_move_the_selection_with_the_pixels() {
        use crate::selection::Sel;
        let mut a = app();
        let i = a.doc.index(1, 1).unwrap();
        a.doc.buffer_mut(0, 0)[i] = crate::palette::rgb(0xff0000);
        a.selection = Some(Sel::rect(0, 0, 3, 3));
        a.nudge(2, 0);
        a.commit_floating();
        assert_eq!(a.selection, Some(Sel::rect(2, 0, 3, 3)));
        a.undo();
        assert_eq!(
            a.selection,
            Some(Sel::rect(0, 0, 3, 3)),
            "back with the pixels"
        );
        a.redo();
        assert_eq!(a.selection, Some(Sel::rect(2, 0, 3, 3)));
    }
}
