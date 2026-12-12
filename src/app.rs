//! Application state and top-level layout.

use eframe::egui::{self, Color32, Key, RichText, TextureHandle, Ui, Vec2};

use crate::canvas::{self, View};
use crate::colour::Dither;
use crate::document::{Document, Rgba};
use crate::edit::Gesture;
use crate::files::{Dialog, Pending};
use crate::history::History;
use crate::i18n::tr;
use crate::keymap::{Action, Keymap};
use crate::raster::Point;
use crate::selection::{Clip, Floating, Sel, SelKey};
use crate::settings::{self, Settings, Storage};
use crate::tools::{Ink, Mirror, Tool, ToolOptions};
use crate::{devshot, icons, io, palette};

pub struct App {
    /// Every open tab; the one you're in (`active`) is `None` here because
    /// its state is in the fields below. See `tabs.rs`.
    pub tabs: Vec<Option<crate::tabs::Tab>>,
    pub active: usize,
    /// The current tab's id (names its autosave).
    pub tab_id: u64,
    /// The shortcuts in use (defaults plus the user's changes).
    pub keymap: Keymap,
    /// How hard the pen is pressing (0–1), while a pen that reports it
    /// is down.
    pub pressure: Option<f32>,
    /// The preview window shows another tab's document: rebuild it.
    pub preview_stale: bool,
    /// The script run last, for Scripts → Repeat.
    pub last_script: Option<crate::script::ScriptInfo>,
    pub script_editor: crate::script_editor::ScriptEditor,
    /// The theme last put into effect (to notice changes).
    pub applied_look: Option<(crate::look::Theme, crate::look::CustomTheme)>,
    /// The interface size last asked of egui, to tell a change made by
    /// Ctrl+Plus/Minus from one made in Preferences.
    pub applied_scale: f32,
    /// The live link to running games.
    pub live: crate::live_ui::Live,
    pub collab: crate::collab_ui::Collab,
    /// The undo history window is open.
    pub show_history: bool,
    /// Only the canvas, menus and status bar show (Tab).
    pub hide_panels: bool,
    /// The command palette, while it's open.
    pub palette: Option<crate::commands::Palette>,
    /// Focus mode: only the canvas, full screen.
    pub focus: bool,
    /// When focus mode started, to show how to leave for a moment.
    pub focus_hint: f64,
    /// The lighting preview's light.
    pub light: crate::normals::Light,
    /// The param values each script (by name) last ran with.
    pub script_params: std::collections::HashMap<String, Vec<crate::script_params::Value>>,
    /// Plugins in the scripts folder; `None`: not read yet.
    pub plugins: Option<Vec<crate::script::ScriptInfo>>,
    /// Plugins that failed this session (switched off until turned on).
    pub plugins_failed: std::collections::HashSet<String>,
    /// Events waiting for their plugins to run.
    pub queued_events: Vec<&'static str>,
    /// Plugins are running (their changes don't fire events).
    pub firing: bool,
    /// The tile placed in tile mode (an index into the layer's tileset).
    pub tile: usize,
    /// The tileset panel's picture of the tiles, and what it was made from.
    pub tiles_tex: Option<((u64, usize, u64, usize), TextureHandle)>,
    pub doc: Document,
    pub frame: usize,
    pub layer: usize,
    pub history: History,
    pub modified: bool,
    /// The project file, once saved or opened.
    pub path: Option<std::path::PathBuf>,
    /// Shown in the title bar and save dialogs.
    pub name: String,
    /// Bumped on every change; autosave compares it with `autosaved_revision`.
    pub revision: u64,
    pub autosaved_revision: u64,
    /// Live sync: the revision last seen, and when to export.
    pub synced_revision: u64,
    pub sync_at: Option<f64>,
    /// When the oldest change not yet autosaved happened (egui time).
    pub dirty_since: Option<f64>,
    /// The revision last seen by autosave, and when it changed.
    pub last_change: (u64, f64),
    /// Where settings and autosaves live; `None` in tests and scenes.
    pub storage: Option<Storage>,
    /// Writes autosaves without holding up the frame.
    pub autosaver: crate::settings::Autosaver,
    pub settings: Settings,
    pub dialog: Option<Dialog>,
    /// Quit was confirmed: close the window on the next frame.
    pub close_now: bool,
    allow_close: bool,
    title: String,

    pub tool: Tool,
    pub opts: ToolOptions,
    pub primary: Rgba,
    pub secondary: Rgba,
    /// Palette entries picked with Shift+click (first, last): the ramp the
    /// shading brush and ramp gradients step through.
    pub palette_range: Option<(usize, usize)>,
    /// A Lospec palette being downloaded in the background.
    pub lospec_job: Option<std::sync::mpsc::Receiver<crate::files::LospecResult>>,

    pub gesture: Option<Gesture>,
    pub picking_secondary: bool,
    /// Set when a gesture is cancelled mid-drag (Esc, undo): ignore the
    /// pointer until the button is released, so no new stroke starts.
    pub wait_for_release: bool,
    pub selection: Option<Sel>,
    pub floating: Option<Floating>,
    /// A polygon or curve waiting for its next click.
    pub path_draft: Option<crate::paths::PathDraft>,
    /// The Text tool's fonts and settings.
    pub text: crate::text_ui::TextTool,
    /// Text being typed with the Text tool.
    pub text_draft: Option<crate::text_ui::TextDraft>,
    /// Noise for the spray and jumble.
    pub rng: u64,
    /// Curve mirror: the last pixel painted and its image, to join up
    /// a stretched reflection.
    pub curve_prev: Option<(Point, Point)>,
    /// A brush stroke mirrored across a curve, drawing its image as a
    /// second stroke (see `mirror_stroke_to`).
    pub curve_stroke: bool,
    pub curve_path: Vec<Point>,
    /// The sound track under the timeline, and what's playing it.
    pub audio: Option<crate::audio::Audio>,
    pub player: crate::audio::Player,
    pub sound_warned: bool,
    /// The next drag draws the curve mirror's axis.
    pub drawing_axis: bool,
    /// The Pose tool's easing for Tween poses.
    pub pose_easing: crate::tween::Easing,
    /// Turned and flipped custom brushes for the stroke being drawn.
    pub stamp_cache: crate::dynamics::StampCache,
    /// The tool each tool-strip button shows: its group's last used.
    pub group_tool: [Tool; crate::tools::GROUPS.len()],
    /// How tile mode places tiles: flipped or turned.
    pub tile_orient: crate::tilemap::Orient,
    /// Tile mode paints this terrain of the tileset (auto-tiling).
    pub terrain: Option<usize>,
    /// The ink of the stroke being drawn (the eraser's is always Simple).
    pub stroke_ink: Ink,
    /// The other colour for the stroke (the Dither ink's off pixels).
    pub stroke_other: Rgba,
    /// The stroke paints a custom brush's own colours.
    pub stroke_own_colours: bool,
    /// The slice picked with the slice tool (an index into `doc.slices`).
    pub slice: Option<usize>,
    /// Draw slices on the canvas (they always show with the slice tool).
    pub show_slices: bool,
    /// Show the document's custom grid.
    pub show_custom_grid: bool,
    /// Snap boxes, shapes and lines to the custom grid and guides.
    pub snap: bool,
    /// Show rulers along the canvas (drag from them for guides).
    pub show_rulers: bool,
    /// A guide being dragged.
    pub guide_drag: Option<crate::guides::GuideDrag>,
    /// Copied pixels and where they came from.
    pub clipboard: Option<(Clip, Point)>,

    pub view: View,
    pub tiled: canvas::Tiled,
    pub show_grid: bool,
    pub export_scale: u32,
    /// Export scaled up with Scale2x/Scale3x instead of repeating pixels.
    pub export_smooth: bool,
    /// Export animation's last choices, for next time.
    pub export_kind: crate::io::ExportKind,
    pub export_sheet: crate::sheet::SheetOptions,

    /// Show faint previous/next frames on the canvas.
    pub onion: bool,
    /// Onion skin: how many frames before and after to show, 1–3 each.
    pub onion_depth: (u8, u8),
    /// See the canvas (and palette) as someone with colour blindness.
    pub vision: crate::palette_tools::Vision,
    pub playback: crate::anim::Playback,
    /// For each document image: does it have any visible pixels? Drawn as
    /// filled or hollow cels in the timeline; empty means rebuild.
    pub image_filled: Vec<bool>,
    /// Frames selected by shift-clicking in the timeline (anchor, end).
    pub range: Option<(usize, usize)>,
    /// Layers selected with the frames, by shift-clicking a cel (anchor,
    /// end); `None`: just the current layer.
    pub layer_range: Option<(usize, usize)>,
    /// Dragging selected cels in the timeline: the frame it started on.
    pub cel_drag: Option<usize>,
    /// The loop played and exported: a tag index, or `None` for every frame.
    pub play_tag: Option<usize>,
    /// Play loops just these frames (first, last) instead of a tag.
    pub loop_frames: Option<(usize, usize)>,
    /// The floating preview window, when open.
    pub preview: Option<crate::panels::Preview>,
    /// What the timeline's open right-click menu is for.
    pub menu_target: Option<crate::panels::MenuTarget>,
    /// Layer being renamed and the text typed so far.
    pub renaming: Option<(usize, String)>,
    /// The rename has just started: focus its field (once).
    pub rename_fresh: bool,

    pub texture: Option<TextureHandle>,
    /// The reference layers, drawn under the art (`None`: there are none).
    pub ref_texture: Option<TextureHandle>,
    pub checker: Option<(settings::Checker, TextureHandle)>,
    /// The whole canvas texture needs rebuilding.
    pub dirty: bool,
    /// Just these pixels changed (min x, min y, max x, max y): painting
    /// re-uploads only this part of the texture.
    pub damage: Option<[u32; 4]>,
    /// The document may have changed under the canvas (a structural step,
    /// another frame): compare with what's drawn before redrawing.
    pub recheck: bool,
    /// What the canvas texture shows (see [`crate::redraw`]).
    pub drawn: Option<crate::redraw::Drawn>,
    /// The marching-ants outline of a shaped selection, kept until the
    /// selection changes: (which selection, its edges).
    pub outline_cache: Option<(SelKey, Vec<(Point, Point)>)>,
    pub hover_px: Option<Point>,
    pub toast: Option<(String, f64)>,
    frame_no: u32,
    /// Scripted input (`PF_PLAY`), for dogfooding and end-to-end checks.
    play: Option<crate::play::Play>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // dark always: the browser would otherwise follow the system theme
        cc.egui_ctx.set_theme(egui::ThemePreference::Dark);
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        if let Some(name) = devshot::scene_requested() {
            return devshot::scene(&name);
        }
        let doc = if devshot::demo_requested() {
            devshot::demo_document()
        } else {
            Document::new(32, 32)
        };
        let mut app = Self::with_document(doc);
        app.storage = Storage::platform();
        if let Some(st) = &app.storage {
            app.settings = Settings::load(st);
            app.keymap = Keymap::with_overrides(&app.settings.keys);
            app.history.set_budget(app.settings.prefs.undo_bytes());
            crate::i18n::set_language(&app.settings.prefs.language);
            let found = settings::read_autosaves(st);
            if !found.is_empty() {
                app.dialog = Some(Dialog::Recover(found));
            }
        }
        // `pixel-forge a.pxf b.png` opens each file in a tab
        for path in std::env::args_os().skip(1) {
            app.open_path(std::path::Path::new(&path));
        }
        app
    }

    pub fn with_document(doc: Document) -> Self {
        let primary = doc.palette.first().copied().unwrap_or([0, 0, 0, 255]);
        Self {
            tabs: vec![None],
            active: 0,
            tab_id: crate::tabs::fresh_id(),
            keymap: Keymap::default(),
            pressure: None,
            preview_stale: false,
            tile: 1,
            tiles_tex: None,
            last_script: None,
            script_editor: Default::default(),
            light: Default::default(),
            applied_look: None,
            applied_scale: 1.0,
            live: Default::default(),
            collab: Default::default(),
            autosaver: Default::default(),
            show_history: false,
            hide_panels: false,
            palette: None,
            focus: false,
            focus_hint: 0.0,
            script_params: Default::default(),
            plugins: None,
            plugins_failed: Default::default(),
            queued_events: Vec::new(),
            firing: false,
            doc,
            frame: 0,
            layer: 0,
            history: History::default(),
            modified: false,
            path: None,
            name: "Untitled".into(),
            revision: 0,
            autosaved_revision: 0,
            synced_revision: 0,
            sync_at: None,
            dirty_since: None,
            last_change: (0, 0.0),
            storage: None,
            settings: Settings::default(),
            dialog: None,
            close_now: false,
            allow_close: false,
            title: String::new(),
            tool: Tool::Pencil,
            opts: ToolOptions::default(),
            primary,
            secondary: [0, 0, 0, 0],
            palette_range: None,
            lospec_job: None,
            gesture: None,
            picking_secondary: false,
            wait_for_release: false,
            selection: None,
            floating: None,
            path_draft: None,
            text: Default::default(),
            text_draft: None,
            tile_orient: 0,
            terrain: None,
            rng: 0x9e37_79b9_7f4a_7c15,
            stamp_cache: Default::default(),
            curve_prev: None,
            curve_stroke: false,
            curve_path: Vec::new(),
            audio: None,
            player: Default::default(),
            sound_warned: false,
            drawing_axis: false,
            pose_easing: crate::tween::Easing::EaseInOut,
            group_tool: crate::tools::GROUPS.map(|g| g[0]),
            stroke_ink: Ink::Simple,
            stroke_other: [0, 0, 0, 0],
            stroke_own_colours: false,
            slice: None,
            show_slices: true,
            show_custom_grid: false,
            snap: false,
            show_rulers: false,
            guide_drag: None,
            clipboard: None,
            view: View::default(),
            tiled: canvas::Tiled::Off,
            show_grid: true,
            export_scale: 8,
            export_smooth: false,
            export_kind: Default::default(),
            export_sheet: Default::default(),
            onion: true,
            onion_depth: (1, 1),
            vision: Default::default(),
            playback: crate::anim::Playback::default(),
            image_filled: Vec::new(),
            range: None,
            layer_range: None,
            cel_drag: None,
            play_tag: None,
            loop_frames: None,
            preview: None,
            menu_target: None,
            renaming: None,
            rename_fresh: false,
            ref_texture: None,
            texture: None,
            checker: None,
            dirty: true,
            damage: None,
            recheck: false,
            drawn: None,
            outline_cache: None,
            hover_px: None,
            toast: None,
            frame_no: 0,
            play: crate::play::Play::from_env(),
        }
    }

    pub fn notify(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), 0.0));
    }

    /// Pick a sheet image, then ask how to cut it.
    pub fn import_sheet_dialog(&mut self) {
        let Some(path) = crate::platform::FileDialog::new()
            .add_filter("Sprite sheet image", &["png", "gif"])
            .pick_file()
        else {
            return;
        };
        match crate::import::image_size(&path) {
            Ok(size) => {
                let has_json = crate::import::json_beside(&path).is_some();
                self.dialog = Some(Dialog::ImportSheet {
                    path,
                    size,
                    grid: crate::import::Grid::guess(size.0, size.1),
                    use_json: has_json,
                    has_json,
                });
            }
            Err(e) => self.notify(crate::i18n::trf(
                "Couldn't read {file}: {error}",
                &[("file", &path.display()), ("error", &e)],
            )),
        }
    }

    /// The Export animation dialog, set up for the current loop.
    pub fn export_dialog(&self) -> Dialog {
        Dialog::ExportAnimation {
            kind: self.export_kind,
            sheet: crate::sheet::SheetOptions {
                scale: self.export_scale,
                ..self.export_sheet
            },
            tag: self.loop_tag(),
            json: true,
            variant: None,
        }
    }

    pub fn undo(&mut self) {
        self.finish_path();
        self.cancel_gesture();
        self.commit_floating();
        let patch = self.history.next_patch(false);
        if self.history.undo(&mut self.doc) {
            if let Some(sel) = self.history.stepped_selection(false) {
                self.selection = sel;
            }
            self.after_step(patch);
        }
    }

    pub fn redo(&mut self) {
        self.finish_path();
        self.cancel_gesture();
        self.commit_floating();
        let patch = self.history.next_patch(true);
        if self.history.redo(&mut self.doc) {
            if let Some(sel) = self.history.stepped_selection(true) {
                self.selection = sel;
            }
            self.after_step(patch);
        }
    }

    /// After an undo or redo: a pixel patch redraws just its rectangle
    /// (a big canvas needn't be drawn again for a small stroke); anything
    /// else may have changed everything.
    fn after_step(&mut self, patch: Option<(usize, usize, [u32; 4])>) {
        match patch {
            Some((frame, layer, [x0, y0, x1, y1])) if self.texture.is_some() => {
                if frame == self.frame {
                    self.damage_px((x0 as i32, y0 as i32));
                    self.damage_px((x1 as i32, y1 as i32));
                }
                // the timeline's filled marks: that cel's, unless it's the
                // current one (which the redraw refreshes)
                if (frame, layer) != (self.frame, self.layer) {
                    self.image_filled.clear();
                }
                // other frames show through onion skin and the preview
                if self.onion && frame != self.frame {
                    self.dirty = true;
                }
                self.preview_stale = true;
            }
            _ => self.after_structural_change(),
        }
        self.mark_modified();
    }

    pub fn set_tool(&mut self, tool: Tool) {
        if !tool.selects() {
            self.commit_floating();
        }
        self.tool = tool;
        self.group_tool[tool.group()] = tool;
        self.check_path_draft();
    }

    pub fn export_png(&mut self, scale: u32) {
        self.commit_floating();
        self.export_scale = scale;
        if crate::platform::WEB {
            return self.web_export_png(scale);
        }
        let Some(path) = crate::platform::FileDialog::new()
            .add_filter("PNG image", &["png"])
            .set_file_name(format!("{}.png", self.name))
            .save_file()
        else {
            return;
        };
        let (doc, rest) = crate::upscale::prepare(&self.doc, scale, self.export_smooth);
        match io::export_png(&doc, self.frame, rest, &path) {
            Ok(()) => self.notify(crate::i18n::trf(
                "Exported {file}",
                &[("file", &path.display())],
            )),
            Err(e) => self.notify(crate::i18n::trf("Export failed: {error}", &[("error", &e)])),
        }
    }

    /// Copy to our clipboard and the system clipboard (as an image).
    fn copy_out(&mut self, ctx: &egui::Context, cut: bool) {
        let ok = if cut {
            let had = self.selection.is_some();
            self.cut();
            had
        } else {
            self.copy()
        };
        if let (true, Some((clip, _))) = (ok, &self.clipboard) {
            let bytes: Vec<u8> = clip.pixels.iter().flatten().copied().collect();
            ctx.copy_image(egui::ColorImage::from_rgba_unmultiplied(
                [clip.w as usize, clip.h as usize],
                &bytes,
            ));
        }
    }

    fn paste_image(&mut self, img: &egui::ColorImage) {
        let [w, h] = img.resolution();
        let pixels = img
            .pixels()
            .iter()
            .map(|c| c.to_srgba_unmultiplied())
            .collect();
        self.clipboard = Some((
            Clip {
                pixels,
                w: w as i32,
                h: h as i32,
            },
            (0, 0),
        ));
        self.paste();
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        // clipboard arrives as events, not key presses
        let events = ctx.input(|i| i.events.clone());
        let typing = ctx.egui_wants_keyboard_input();
        for e in &events {
            match e {
                egui::Event::Copy if !typing => self.copy_out(ctx, false),
                egui::Event::Cut if !typing => self.copy_out(ctx, true),
                egui::Event::Paste(_) if !typing => self.paste(),
                egui::Event::PasteImage(img) if !typing => self.paste_image(img),
                _ => {}
            }
        }
        if typing {
            return;
        }
        for action in ctx.input(|i| self.keymap.triggered(i)) {
            self.perform(action, ctx);
        }
        // arrow keys always nudge (8 pixels with Shift)
        let (cmd, shift) = ctx.input(|i| (i.modifiers.command, i.modifiers.shift));
        let pressed = |k: Key| ctx.input(|i| i.key_pressed(k));
        if self.selection.is_some() && !cmd {
            let step = if shift { 8 } else { 1 };
            for (k, d) in [
                (Key::ArrowLeft, (-step, 0)),
                (Key::ArrowRight, (step, 0)),
                (Key::ArrowUp, (0, -step)),
                (Key::ArrowDown, (0, step)),
            ] {
                if pressed(k) {
                    self.nudge(d.0, d.1);
                }
            }
        }
    }

    /// Do what a shortcut asks.
    pub fn perform(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::New => self.request(Pending::New),
            Action::Open => self.request(Pending::Open(None)),
            Action::Save => {
                self.save();
            }
            Action::SaveAs => {
                self.save_as();
            }
            Action::CloseTab => self.request(Pending::CloseTab),
            Action::NextTab => self.cycle_tab(1),
            Action::PrevTab => self.cycle_tab(-1),
            Action::ExportPng => self.export_png(self.export_scale),
            Action::ExportAnimation => self.dialog = Some(self.export_dialog()),
            Action::Preferences => self.open_preferences(),
            Action::Undo => self.undo(),
            Action::Redo => self.redo(),
            Action::SelectAll => self.select_all(),
            Action::NewBrush => self.brush_from_selection(),
            Action::Deselect => self.deselect(),
            Action::DeleteSelection => match self.current_slice() {
                Some(i) if self.tool == Tool::Slice => self.delete_slice(i),
                _ => self.delete_selection(),
            },
            Action::Commit => {
                self.finish_path();
                self.commit_floating();
            }
            Action::Cancel => {
                if self.cancel_path() {
                } else if self.gesture.is_some() {
                    self.cancel_gesture();
                } else if self.cancel_floating() {
                    // moved pixels go back; the next Esc deselects
                } else if self.focus && self.selection.is_none() && self.floating.is_none() {
                    self.toggle_focus(ctx);
                } else {
                    self.deselect();
                }
            }
            Action::Tool(t) => self.set_tool(t),
            Action::SwapColours => std::mem::swap(&mut self.primary, &mut self.secondary),
            Action::BrushSmaller => self.opts.brush = self.opts.brush.saturating_sub(1).max(1),
            Action::BrushBigger => {
                self.opts.brush = (self.opts.brush + 1).min(crate::tools::MAX_BRUSH)
            }
            Action::PrevFrame => self.step_frame(-1),
            Action::NextFrame => self.step_frame(1),
            Action::PlayPause => {
                let now = ctx.input(|i| i.time);
                self.toggle_playback(now);
            }
            Action::FitWindow => self.view.fit_pending = true,
            Action::ToggleGrid => self.show_grid = !self.show_grid,
            Action::ToggleHistory => self.show_history = !self.show_history,
            Action::ScriptEditor => self.open_script_editor(None),
            Action::TogglePanels => self.hide_panels = !self.hide_panels,
            Action::RepeatScript => self.repeat_script(),
            Action::TileFlipH => self.turn_tile(crate::tilemap::FLIP_H),
            Action::TileFlipV => self.turn_tile(crate::tilemap::FLIP_V),
            Action::TileTurn => self.turn_tile(crate::tilemap::ROTATE),
            Action::MoveCelsLeft => self.move_cels(-1),
            Action::MoveCelsRight => self.move_cels(1),
            Action::Tween => self.open_tween(),
            Action::CommandPalette => self.open_command_palette(),
            Action::FocusMode => self.toggle_focus(ctx),
        }
    }

    pub fn open_preferences(&mut self) {
        self.dialog = Some(Dialog::Preferences {
            page: crate::files::PrefsPage::General,
            recording: None,
            filter: String::new(),
        });
    }

    /// A menu button showing `action`'s shortcut.
    fn item(&self, text: &str, action: Action) -> egui::Button<'static> {
        egui::Button::new(text.to_string()).shortcut_text(self.keymap.label(action))
    }

    fn menu_bar(&mut self, ui: &mut Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(tr("File"), |ui| {
                if ui.add(self.item(tr("New…"), Action::New)).clicked() {
                    self.request(Pending::New);
                }
                if ui.add(self.item(tr("Open…"), Action::Open)).clicked() {
                    self.request(Pending::Open(None));
                }
                if !crate::platform::WEB {
                    ui.add_enabled_ui(!self.settings.recent.is_empty(), |ui| {
                        ui.menu_button(tr("Open recent"), |ui| {
                            for path in self.settings.recent.clone() {
                                let label = format!(
                                    "{}  —  {}",
                                    crate::files::display_name(&path),
                                    path.parent()
                                        .map(|p| p.display().to_string())
                                        .unwrap_or_default()
                                );
                                if ui.button(label).clicked() {
                                    self.request(Pending::Open(Some(path)));
                                }
                            }
                            ui.separator();
                            if ui.button(tr("Clear recent")).clicked() {
                                self.settings.recent.clear();
                                self.save_settings();
                            }
                        });
                    });
                    if ui
                        .button(tr("Import sprite sheet…"))
                        .on_hover_text(tr("Cut a sheet image into frames, by a grid or by its JSON"))
                        .clicked()
                    {
                        self.import_sheet_dialog();
                    }
                }
                if ui
                    .button(tr("Import reference image…"))
                    .on_hover_text(
                        tr("An image to trace or match, shown under your art and never exported"),
                    )
                    .clicked()
                {
                    self.import_reference();
                }
                if ui
                    .button(tr("Import sound…"))
                    .on_hover_text(tr(
                        "A WAV voice track under the timeline, to lip sync to and play along"
                    ))
                    .clicked()
                {
                    self.import_audio();
                }
                ui.separator();
                if ui.add(self.item(tr("Save"), Action::Save)).clicked() {
                    self.save();
                }
                if ui.add(self.item(tr("Save as…"), Action::SaveAs)).clicked() {
                    self.save_as();
                }
                if crate::platform::WEB
                    && ui
                        .button(tr("Download as .aseprite"))
                        .on_hover_text(tr("An Aseprite file of this document"))
                        .clicked()
                {
                    self.web_save_ase();
                }
                if !crate::platform::WEB {
                    let layout = self.layout();
                    let mut text = layout == Some(crate::io::PxfLayout::Text);
                    if ui
                        .add_enabled(
                            layout.is_some(),
                            egui::Checkbox::new(&mut text, "Save as text"),
                        )
                        .on_hover_text(
                            tr("Plain text with pixels as rows, so git shows which rows changed. \
                             Off: smaller, packed files."),
                        )
                        .on_disabled_hover_text(
                            tr("Save the file first (Preferences sets new files' layout)"),
                        )
                        .changed()
                    {
                        self.set_layout(if text {
                            crate::io::PxfLayout::Text
                        } else {
                            crate::io::PxfLayout::Packed
                        });
                    }
                }
                if ui.add(self.item(tr("Close tab"), Action::CloseTab)).clicked() {
                    self.request(Pending::CloseTab);
                }
                ui.separator();
                ui.menu_button(tr("Export PNG (this frame)"), |ui| {
                    smooth_checkbox(ui, &mut self.export_smooth);
                    for s in [1, 2, 3, 4, 6, 8, 16] {
                        if ui.button(format!("{s}×")).clicked() {
                            self.export_png(s);
                        }
                    }
                });
                if !self.doc.slices.is_empty() {
                    ui.menu_button(tr("Export slices (this frame)"), |ui| {
                        smooth_checkbox(ui, &mut self.export_smooth);
                        for s in [1, 2, 3, 4, 6, 8, 16] {
                            if ui.button(format!("{s}×")).clicked() {
                                self.export_slices(s);
                            }
                        }
                    });
                }
                if ui
                    .add(self.item(tr("Export animation…"), Action::ExportAnimation))
                    .clicked()
                {
                    self.dialog = Some(self.export_dialog());
                }
                if !crate::platform::WEB
                    && ui
                        .button(tr("Collaborate…"))
                        .on_hover_text(tr("Edit this document together with others on your network"))
                        .clicked()
                {
                    self.collab.open = true;
                }
                if !crate::platform::WEB {
                    let n = self.doc.exports.targets.len();
                    let label = if n == 0 {
                        tr("Sync to game…").to_string()
                    } else {
                        crate::i18n::trf("Sync to game… ({n})", &[("n", &n)])
                    };
                    if ui
                        .button(label)
                        .on_hover_text(
                            tr("Export into a Godot or other game project every time you save"),
                        )
                        .clicked()
                    {
                        self.open_sync();
                    }
                    let has_tiles = self.doc.layers.iter().any(|l| l.tileset.is_some());
                    if ui
                        .add_enabled(has_tiles, egui::Button::new(tr("Export tilemap (Tiled)…")))
                        .on_disabled_hover_text(tr("Needs a tilemap layer (Image → Tilemap)"))
                        .clicked()
                    {
                        self.export_tilemap();
                    }
                }
                ui.separator();
                if ui
                    .add(self.item(tr("Preferences…"), Action::Preferences))
                    .clicked()
                {
                    self.open_preferences();
                }
                if !crate::platform::WEB {
                    ui.separator();
                    if ui.button(tr("Quit")).clicked() {
                        self.request(Pending::Quit);
                    }
                }
            });
            ui.menu_button(tr("Edit"), |ui| {
                let can_undo = self.history.can_undo() || self.floating.is_some();
                if ui
                    .add_enabled(can_undo, self.item(tr("Undo"), Action::Undo))
                    .clicked()
                {
                    self.undo();
                }
                if ui
                    .add_enabled(self.history.can_redo(), self.item(tr("Redo"), Action::Redo))
                    .clicked()
                {
                    self.redo();
                }
                ui.separator();
                let has_sel = self.selection.is_some();
                let ctx = ui.ctx().clone();
                if ui
                    .add_enabled(has_sel, egui::Button::new(tr("Cut")).shortcut_text("Ctrl+X"))
                    .clicked()
                {
                    self.copy_out(&ctx, true);
                }
                if ui
                    .add_enabled(has_sel, egui::Button::new(tr("Copy")).shortcut_text("Ctrl+C"))
                    .clicked()
                {
                    self.copy_out(&ctx, false);
                }
                if ui
                    .add_enabled(
                        self.clipboard.is_some(),
                        egui::Button::new(tr("Paste")).shortcut_text("Ctrl+V"),
                    )
                    .clicked()
                {
                    self.paste();
                }
                if ui
                    .add_enabled(has_sel, self.item(tr("Delete"), Action::DeleteSelection))
                    .clicked()
                {
                    self.delete_selection();
                }
                if ui
                    .add_enabled(
                        has_sel,
                        self.item(tr("New brush from selection"), Action::NewBrush),
                    )
                    .clicked()
                {
                    self.brush_from_selection();
                }
                ui.separator();
                if ui.add(self.item(tr("Select all"), Action::SelectAll)).clicked() {
                    self.select_all();
                }
                if ui
                    .add_enabled(has_sel, self.item(tr("Deselect"), Action::Deselect))
                    .clicked()
                {
                    self.deselect();
                }
                ui.separator();
                if ui.button(tr("Replace colour…")).clicked() {
                    self.open_replace_colour();
                }
            });
            ui.menu_button(tr("Image"), |ui| {
                let sel = self.selection.is_some();
                let pick = |selection: &'static str, layer: &'static str| if sel { selection } else { layer };
                if ui.button(pick(tr("Flip selection horizontally"), tr("Flip layer horizontally"))).clicked() {
                    self.flip(true);
                }
                if ui.button(pick(tr("Flip selection vertically"), tr("Flip layer vertically"))).clicked() {
                    self.flip(false);
                }
                if ui
                    .button(pick(tr("Rotate selection 90° clockwise"), tr("Rotate layer 90° clockwise")))
                    .clicked()
                {
                    self.transform(|px, w, h| crate::transform::rotate90(px, w, h, true));
                }
                if ui
                    .button(pick(tr("Rotate selection 90° anticlockwise"), tr("Rotate layer 90° anticlockwise")))
                    .clicked()
                {
                    self.transform(|px, w, h| crate::transform::rotate90(px, w, h, false));
                }
                if ui.button(pick(tr("Rotate selection 180°"), tr("Rotate layer 180°"))).clicked() {
                    self.transform(|px, w, h| {
                        let how = crate::transform::Resample::RotSprite;
                        crate::transform::rotate_scale(px, w, h, 180.0, 1.0, how)
                    });
                }
                if ui.button(pick(tr("Rotate and scale selection…"), tr("Rotate and scale layer…"))).clicked() {
                    self.open_rotate_scale();
                }
                ui.menu_button(tr("Tilemap"), |ui| self.tilemap_menu(ui));
                ui.menu_button(tr("Adjustments"), |ui| {
                    use crate::adjust::Adjustment;
                    for (label, adj) in [
                        ("Hue / saturation…", Adjustment::hue_sat()),
                        ("Brightness / contrast…", Adjustment::bright_contrast()),
                        ("Curves…", Adjustment::curves()),
                        ("Invert colours", Adjustment::Invert),
                    ] {
                        if ui.button(tr(label)).clicked() {
                            self.open_adjust(adj);
                            ui.close();
                        }
                    }
                    if ui
                        .button(tr("Hue-shift shading…"))
                        .on_hover_text(tr("Shadows cooler, highlights warmer"))
                        .clicked()
                    {
                        self.dialog = Some(Dialog::HueShift(Default::default()));
                        ui.close();
                    }
                });
                if ui
                    .button(tr("Normal map…"))
                    .on_hover_text(tr("Make a normal map of the art, for lighting"))
                    .clicked()
                {
                    self.dialog = Some(Dialog::Normals(Default::default()));
                }
                if ui.button(tr("Outline…")).clicked() {
                    self.open_outline();
                }
                ui.separator();
                if ui.button(tr("Canvas size…")).clicked() {
                    self.open_canvas_size();
                }
                ui.separator();
                ui.menu_button(tr("Colour mode"), |ui| {
                    if ui.radio(!self.doc.indexed, tr("RGB")).clicked() {
                        self.set_indexed(false, Dither::None);
                        ui.close();
                    }
                    if ui
                        .radio(self.doc.indexed, tr("Indexed…"))
                        .on_hover_text(tr("Every pixel is a palette colour"))
                        .clicked()
                        && !self.doc.indexed
                    {
                        self.open_indexed();
                        ui.close();
                    }
                });
                if ui
                    .button(tr("Reduce colours…"))
                    .on_hover_text(tr("Keep the best few colours; they become the palette"))
                    .clicked()
                {
                    self.open_reduce();
                    ui.close();
                }
                let n = self.doc.variants.len();
                let label = if n == 0 {
                    tr("Colour variants…").to_string()
                } else {
                    crate::i18n::trf("Colour variants… ({n})", &[("n", &n)])
                };
                if ui
                    .button(label)
                    .on_hover_text(tr("The same sprite in other colours, synced beside it"))
                    .clicked()
                {
                    self.open_variants();
                    ui.close();
                }
                ui.menu_button(tr("Palette"), |ui| {
                    let primary = self.primary;
                    if ui.button(tr("Add primary colour")).clicked() {
                        self.add_palette_colour(primary);
                    }
                    let at = self.doc.palette.iter().position(|c| *c == primary);
                    if ui
                        .add_enabled(at.is_some(), egui::Button::new(tr("Remove primary colour")))
                        .clicked()
                    {
                        self.remove_palette_colour(at.unwrap_or(0));
                    }
                    if ui.button(tr("New ramp…")).clicked() {
                        self.dialog = Some(Dialog::Ramp(crate::ramp::RampOptions::new(primary)));
                    }
                    if ui
                        .button(tr("From image…"))
                        .on_hover_text(tr("Take the best colours from a photo, painting or screenshot"))
                        .clicked()
                    {
                        self.palette_from_image();
                    }
                    if ui
                        .button(tr("Check palette…"))
                        .on_hover_text(tr("Find colours that are hard to tell apart, including with colour blindness"))
                        .clicked()
                    {
                        self.dialog = Some(Dialog::PaletteCheck(0.05));
                    }
                    ui.separator();
                    if ui.button(tr("Load palette…")).clicked() {
                        self.load_palette();
                    }
                    if !crate::platform::WEB && ui.button(tr("Download from Lospec…")).clicked() {
                        self.dialog = Some(Dialog::Lospec {
                            input: String::new(),
                            error: None,
                        });
                    }
                    if ui.button(tr("Save palette…")).clicked() {
                        self.save_palette();
                    }
                    ui.separator();
                    if ui.button(tr("Reset to default")).clicked() {
                        self.set_palette(palette::default_palette());
                    }
                });
            });
            ui.menu_button(tr("View"), |ui| {
                let grid = format!("{}  ({})", tr("Pixel grid"), self.keymap.label(Action::ToggleGrid));
                ui.checkbox(&mut self.show_grid, grid);
                let history = format!(
                    "{}  ({})",
                    tr("Undo history"),
                    self.keymap.label(Action::ToggleHistory)
                );
                ui.checkbox(&mut self.show_history, history)
                    .on_hover_text(tr("Every step, by name: click one to go back to it"));
                let hide = format!("{}  ({})", tr("Hide panels"), self.keymap.label(Action::TogglePanels));
                ui.checkbox(&mut self.hide_panels, hide)
                    .on_hover_text(tr("Only the canvas: more room to draw"));
                if ui
                    .add(self.item(tr("Focus mode"), Action::FocusMode))
                    .on_hover_text(tr("Full screen with only the canvas; Esc leaves"))
                    .clicked()
                {
                    let ctx = ui.ctx().clone();
                    self.toggle_focus(&ctx);
                }
                if ui
                    .add(self.item(tr("Command palette…"), Action::CommandPalette))
                    .on_hover_text(tr("Find and run any command by typing its name"))
                    .clicked()
                {
                    self.open_command_palette();
                }
                ui.checkbox(&mut self.show_slices, tr("Slices"))
                    .on_hover_text(tr("Show slices when another tool is in use"));
                ui.menu_button(tr("Colour vision"), |ui| {
                    for v in crate::palette_tools::Vision::ALL {
                        if ui.radio(self.vision == v, v.label()).clicked() {
                            self.set_vision(v);
                        }
                    }
                    ui.weak(tr("Only how it shows here: the art isn't changed"));
                });
                ui.separator();
                ui.checkbox(&mut self.show_custom_grid, tr("Custom grid"))
                    .on_hover_text(tr("Lines every few pixels, set in Grid settings"));
                ui.checkbox(&mut self.snap, tr("Snap to grid and guides"))
                    .on_hover_text(
                        tr("Selections, shapes and lines line up with the custom grid and guides"),
                    );
                if ui.button(tr("Grid settings…")).clicked() {
                    self.dialog = Some(Dialog::GridSettings(self.doc.aids.grid));
                    ui.close();
                }
                if ui
                    .checkbox(&mut self.light.on, tr("Lighting preview"))
                    .on_hover_text(tr("Light the art with a light that follows the pointer, using its normal maps"))
                    .changed()
                {
                    self.dirty = true;
                }
                ui.checkbox(&mut self.show_rulers, tr("Rulers and guides"))
                    .on_hover_text(tr("Drag from a ruler to make a guide; drag it back to remove it"));
                if ui
                    .add_enabled(
                        !self.doc.aids.guides.is_empty(),
                        egui::Button::new(tr("Clear guides")),
                    )
                    .clicked()
                {
                    self.set_guides(Vec::new());
                    ui.close();
                }
                ui.menu_button(tr("Pixel shape"), |ui| {
                    for (r, label) in [
                        ((1, 1), "Square (1:1)"),
                        ((2, 1), "Wide (2:1)"),
                        ((1, 2), "Tall (1:2)"),
                    ] {
                        if ui.radio(self.doc.aids.pixel_ratio == r, tr(label)).clicked() {
                            self.set_pixel_ratio(r);
                            ui.close();
                        }
                    }
                })
                .response
                .on_hover_text(tr("For art made for screens with non-square pixels"));
                ui.separator();
                if ui
                    .add(self.item(tr("Fit to window"), Action::FitWindow))
                    .clicked()
                {
                    self.view.fit_pending = true;
                }
                ui.menu_button(tr("Tiled preview"), |ui| {
                    for t in canvas::Tiled::ALL {
                        if ui.radio(self.tiled == t, t.label()).clicked() {
                            self.tiled = t;
                            ui.close();
                        }
                    }
                })
                .response
                .on_hover_text(tr("Repeat the canvas around itself; painting wraps across the edges"));
                let mut open = self.preview.is_some();
                if ui.checkbox(&mut open, tr("Preview window")).changed() {
                    self.toggle_preview();
                }
            });
            ui.menu_button(tr("Scripts"), |ui| self.scripts_menu(ui));
            ui.menu_button(tr("Help"), |ui| {
                if ui.button(tr("About Pixel Forge")).clicked() {
                    self.dialog = Some(Dialog::About);
                }
            });
        });
    }

    fn tilemap_menu(&mut self, ui: &mut Ui) {
        let is_map = self.tileset().is_some();
        let is_group = self.doc.layers[self.layer].group;
        if ui.button(tr("New tilemap layer…")).clicked() {
            self.open_tilemap(false);
        }
        if ui
            .add_enabled(
                !is_map && !is_group,
                egui::Button::new(tr("Convert layer to tilemap…")),
            )
            .clicked()
        {
            self.open_tilemap(true);
        }
        if ui
            .add_enabled(is_map, egui::Button::new(tr("Convert to pixel layer")))
            .clicked()
        {
            self.convert_to_pixels();
        }
        if ui
            .add_enabled(is_map, egui::Button::new(tr("Remove unused tiles")))
            .clicked()
        {
            self.remove_unused_tiles();
        }
    }

    fn tool_strip(&mut self, ui: &mut Ui) {
        ui.add_space(6.0);
        // buttons shrink to fit a short window, so every tool stays in reach
        let gap = ui.spacing().item_spacing.y;
        let groups = crate::tools::GROUPS;
        let size = ((ui.available_height() - 6.0) / groups.len() as f32 - gap).clamp(24.0, 38.0);
        ui.vertical_centered(|ui| {
            for (g, members) in groups.iter().enumerate() {
                let t = self.group_tool[g];
                let selected = self.tool.group() == g;
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click());
                let visuals = ui.style().interact_selectable(&resp, selected);
                ui.painter().rect_filled(rect, 6.0, visuals.weak_bg_fill);
                let fg = if selected {
                    Color32::WHITE
                } else {
                    visuals.fg_stroke.color
                };
                icons::paint(ui.painter(), rect.shrink(size * 0.18), t, fg);
                let name = |app: &Self, t: Tool| match app.keymap.label(Action::Tool(t)) {
                    k if k.is_empty() => t.label().to_string(),
                    k => format!("{}  ({k})", t.label()),
                };
                if members.len() > 1 {
                    // a corner mark: there are more tools here
                    let c = rect.right_bottom() - Vec2::splat(3.0);
                    ui.painter().add(egui::Shape::convex_polygon(
                        vec![c, c - Vec2::new(6.0, 0.0), c - Vec2::new(0.0, 6.0)],
                        fg.gamma_multiply(0.7),
                        egui::Stroke::NONE,
                    ));
                }
                let hover = if members.len() > 1 {
                    format!("{}\nRight-click for more", name(self, t))
                } else {
                    name(self, t)
                };
                let resp = resp.on_hover_text(hover);
                if resp.clicked() {
                    self.set_tool(t);
                }
                if members.len() > 1 {
                    resp.context_menu(|ui| {
                        for &m in *members {
                            if ui.selectable_label(self.tool == m, name(self, m)).clicked() {
                                self.set_tool(m);
                                ui.close();
                            }
                        }
                    });
                }
            }
        });
    }

    fn side_panel(&mut self, ui: &mut Ui) {
        ui.add_space(6.0);
        self.side_sections(ui);
    }

    /// The colours, palette and swatches.
    pub fn colour_section(&mut self, ui: &mut Ui) {
        ui.heading(crate::i18n::tr("Colour"));
        ui.horizontal(|ui| {
            ui.color_edit_button_srgba_unmultiplied(&mut self.primary)
                .on_hover_text(tr("Primary (left click)"));
            ui.color_edit_button_srgba_unmultiplied(&mut self.secondary)
                .on_hover_text(tr("Secondary (right click)"));
            if ui
                .small_button(tr("swap"))
                .on_hover_text(tr("Swap  (X)"))
                .clicked()
            {
                std::mem::swap(&mut self.primary, &mut self.secondary);
            }
        });
        ui.add_space(4.0);
        let range = self.palette_range.map(|(a, b)| a.min(b)..=a.max(b));
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let pal = self.doc.palette.clone();
            for (r, row) in pal.chunks(8).enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (k, &c) in row.iter().enumerate() {
                        let i = r * 8 + k;
                        let in_range = range.as_ref().is_some_and(|r| r.contains(&i));
                        self.swatch(ui, i, c, in_range);
                    }
                });
            }
        });
        ui.horizontal(|ui| {
            if self.doc.indexed {
                ui.label(RichText::new(tr("Indexed")).small().strong())
                    .on_hover_text(tr("Every pixel is a palette colour (Image → Colour mode)"));
            }
            match &range {
                Some(r) => {
                    ui.weak(crate::i18n::trf(
                        "Ramp: {n} colours",
                        &[("n", &(r.end() - r.start() + 1))],
                    ));
                    if ui.small_button(tr("clear")).clicked() {
                        self.palette_range = None;
                    }
                }
                None => {
                    ui.weak(crate::i18n::trf(
                        "{n} colours",
                        &[("n", &self.doc.palette.len())],
                    ))
                    .on_hover_text(tr("Shift+click a swatch to pick a ramp for shading"));
                }
            }
        });
    }

    fn swatch(&mut self, ui: &mut Ui, index: usize, c: Rgba, in_range: bool) {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::click());
        // shown as the canvas is (colour vision), picked as it really is
        let s = self.vision.see(c);
        let col = Color32::from_rgba_unmultiplied(s[0], s[1], s[2], s[3]);
        let painter = ui.painter();
        painter.rect_filled(rect, 2.0, col);
        if in_range {
            // a bar under each colour of the shading ramp
            let bar = egui::Rect::from_min_max(
                rect.left_bottom() - egui::vec2(0.0, 4.0),
                rect.right_bottom(),
            );
            painter.rect_filled(bar, 0.0, ui.visuals().selection.bg_fill);
        }
        if c == self.primary {
            painter.rect_stroke(
                rect,
                2.0,
                egui::Stroke::new(2.0, Color32::WHITE),
                egui::StrokeKind::Inside,
            );
        }
        let resp = resp.on_hover_text(format!(
            "#{:02x}{:02x}{:02x}  ·  index {index}\n\
             Click: primary, right click: secondary\n\
             Shift+click: shading ramp, double-click: edit",
            c[0], c[1], c[2]
        ));
        if resp.double_clicked() {
            self.dialog = Some(Dialog::EditColour {
                index,
                colour: c,
                hex: format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2]),
            });
        } else if resp.clicked() {
            if ui.input(|i| i.modifiers.shift) {
                let anchor = self
                    .palette_range
                    .map(|(a, _)| a)
                    .or_else(|| self.doc.palette.iter().position(|p| *p == self.primary))
                    .unwrap_or(index);
                self.palette_range = Some((anchor, index));
            } else {
                self.primary = c;
            }
        }
        if resp.secondary_clicked() {
            self.secondary = c;
        }
    }

    /// The Dither ink's pattern, its density, and a swatch of it in the
    /// two colours.
    fn pattern_options(&mut self, ui: &mut Ui) {
        use crate::dither::Pattern;
        let p = &mut self.opts.pattern;
        ui.horizontal(|ui| {
            ui.label(tr("Pattern"));
            egui::ComboBox::from_id_salt("dither-pattern")
                .selected_text(p.pattern.label())
                .show_ui(ui, |ui| {
                    for pat in Pattern::ALL {
                        if ui
                            .selectable_value(&mut p.pattern, pat, pat.label())
                            .changed()
                        {
                            p.level = if pat == Pattern::Ordered { 8 } else { 2 };
                        }
                    }
                });
        });
        ui.horizontal(|ui| {
            if p.pattern == Pattern::Ordered {
                ui.label(tr("Density"));
                ui.add(egui::Slider::new(&mut p.level, p.pattern.levels()).suffix("/16"));
            } else {
                ui.label(tr("Every"));
                ui.add(egui::Slider::new(&mut p.level, p.pattern.levels()).suffix(" px"));
            }
        });
        // the pattern in the two colours, 16×16 at 4 screen pixels each
        let cell = 4.0;
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(16.0 * cell, 16.0 * cell), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        let colour = |c: Rgba, x: i32, y: i32| {
            if c[3] == 0 {
                // clear: the checkerboard shows
                if (x / 2 + y / 2) % 2 == 0 {
                    egui::Color32::from_gray(90)
                } else {
                    egui::Color32::from_gray(60)
                }
            } else {
                egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
            }
        };
        for y in 0..16 {
            for x in 0..16 {
                let c = if p.on(x, y) {
                    self.primary
                } else {
                    self.secondary
                };
                let min = rect.min + egui::vec2(x as f32 * cell, y as f32 * cell);
                painter.rect_filled(
                    egui::Rect::from_min_size(min, egui::vec2(cell, cell)),
                    0.0,
                    colour(c, x, y),
                );
            }
        }
        ui.weak(tr(
            "Right click swaps the colours. A clear secondary leaves the art showing between.",
        ));
    }

    pub(crate) fn tool_options(&mut self, ui: &mut Ui) {
        let t = self.tool;
        let filled_shape =
            matches!(t, Tool::Rect | Tool::Ellipse | Tool::Polygon) && self.opts.shape_filled;
        if t.uses_brush() && !filled_shape {
            self.brush_options(ui);
        }
        if matches!(t, Tool::Pencil | Tool::Eraser) && !self.tile_mode() {
            self.dynamics_options(ui);
        }
        if t.uses_ink() {
            ui.horizontal(|ui| {
                ui.label(tr("Ink"));
                egui::ComboBox::from_id_salt("ink")
                    .selected_text(self.opts.ink.label())
                    .show_ui(ui, |ui| {
                        for ink in Ink::ALL {
                            if ink == Ink::Shading && t != Tool::Pencil {
                                continue;
                            }
                            ui.selectable_value(&mut self.opts.ink, ink, ink.label())
                                .on_hover_text(ink.help());
                        }
                    })
                    .response
                    .on_hover_text(self.opts.ink.help());
            });
            if self.opts.ink == Ink::Shading && t != Tool::Pencil {
                ui.weak(tr("Shading is for the pencil: this tool paints Simple."));
            }
            if self.opts.ink == Ink::Dither {
                self.pattern_options(ui);
            }
        }
        if t == Tool::Pencil && self.opts.ink == Ink::Shading {
            self.shading_options(ui);
        }
        if matches!(t, Tool::Pencil | Tool::Eraser) {
            ui.checkbox(&mut self.opts.pixel_perfect, tr("Pixel perfect"))
                .on_hover_text(tr("Removes L-shaped corners from 1px strokes"));
        }
        if t == Tool::Gradient {
            ui.horizontal(|ui| {
                ui.label(tr("Dither"));
                egui::ComboBox::from_id_salt("dither")
                    .selected_text(self.opts.dither.label())
                    .show_ui(ui, |ui| {
                        for d in Dither::ALL {
                            ui.selectable_value(&mut self.opts.dither, d, d.label());
                        }
                    });
            });
            ui.checkbox(&mut self.opts.gradient_ramp, tr("Through the palette ramp"))
                .on_hover_text(tr(
                    "Step through every ramp colour instead of primary → secondary",
                ));
            ui.weak(tr("Drag across the area to fill:\n\
                 the selection, or the region you\n\
                 start in (as Fill would). Shift: 45°."));
        }
        if matches!(t, Tool::Rect | Tool::Ellipse | Tool::Polygon) {
            ui.checkbox(&mut self.opts.shape_filled, tr("Filled"));
        }
        if matches!(t, Tool::Rect | Tool::Ellipse) {
            ui.weak(tr("Shift: square / circle"));
        }
        if t == Tool::Polygon {
            ui.weak(tr(
                "Click each corner. Click the first corner again, or press Enter, \
                 to finish; Escape abandons it. Shift: snap the edge to 45°.",
            ));
        }
        if t == Tool::Curve {
            ui.weak(tr(
                "Drag from start to end, then click or drag twice to bend it. \
                 Enter keeps it as it is; Escape abandons it.",
            ));
        }
        if t == Tool::Spray {
            ui.add(egui::Slider::new(&mut self.opts.spray_radius, 1..=48).text("radius"));
            ui.add(egui::Slider::new(&mut self.opts.spray_speed, 1..=40).text("speed"));
        }
        if t == Tool::Contour {
            ui.weak(tr("Draw round a shape: it fills when you let go"));
        }
        if t == Tool::Blur {
            ui.weak(tr("Softens the pixels under the brush"));
        }
        if t == Tool::Jumble {
            ui.weak(tr("Shuffles the pixels under the brush"));
        }
        if t == Tool::Line {
            ui.weak(tr("Shift: snap to 45°"));
        }
        if t == Tool::Fill {
            ui.add(egui::Slider::new(&mut self.opts.fill_tolerance, 0..=255).text("tolerance"));
            ui.checkbox(&mut self.opts.fill_contiguous, tr("Contiguous"));
        }
        if t == Tool::Wand {
            ui.add(egui::Slider::new(&mut self.opts.fill_tolerance, 0..=255).text("tolerance"));
            ui.checkbox(&mut self.opts.fill_contiguous, tr("Contiguous"))
                .on_hover_text(tr("Off: every pixel of a similar colour, anywhere"));
        }
        if t.selects() {
            ui.weak(match t {
                Tool::Lasso => "Draw a loop around the pixels.",
                Tool::Wand => "Click a colour to select it\n(the same pixels Fill would fill).",
                _ => "Drag a rectangle.",
            });
            ui.weak(tr("Shift: add, Alt: subtract.\n\
                 Drag inside to move.\n\
                 Arrows nudge, Enter commits,\n\
                 Esc puts moved pixels back\n\
                 (again: deselects), Del clears."));
        }
        if t == Tool::Slice {
            self.slice_panel(ui);
        }
        if t == Tool::Pose {
            self.pose_panel(ui);
        }
        if t == Tool::Text {
            self.text_options(ui);
        }
        if matches!(t, Tool::Line | Tool::Curve | Tool::Polygon | Tool::Gradient) {
            ui.checkbox(&mut self.opts.iso_lines, tr("Isometric lines"))
                .on_hover_text(tr(
                    "Shift snaps to 2:1 angles too, drawn in even steps of two pixels",
                ));
        }
        if t == Tool::Eyedropper {
            ui.weak(tr(
                "Left: primary, right: secondary.\nAlt+click with any tool.",
            ));
        }
        if t.uses_brush() {
            ui.horizontal(|ui| {
                ui.label(tr("Mirror"));
                for m in Mirror::ALL {
                    ui.selectable_value(&mut self.opts.mirror, m, m.label());
                }
            });
            if self.opts.mirror == Mirror::Radial {
                ui.horizontal(|ui| {
                    ui.label(tr("Spokes"));
                    ui.add(egui::Slider::new(&mut self.opts.spokes, 2..=16));
                });
                ui.checkbox(&mut self.opts.kaleidoscope, tr("Kaleidoscope"))
                    .on_hover_text(tr("Reflect in each spoke too, like a snowflake"));
            }
            if self.opts.mirror == Mirror::Curve {
                ui.horizontal(|ui| {
                    let label = if self.opts.axis.is_some() {
                        tr("Redraw the curve")
                    } else {
                        tr("Draw the curve")
                    };
                    if ui
                        .selectable_label(self.drawing_axis, label)
                        .on_hover_text(tr(
                            "Then drag on the canvas: strokes are reflected across that curve",
                        ))
                        .clicked()
                    {
                        if self.drawing_axis {
                            self.drawing_axis = false;
                        } else {
                            self.draw_axis();
                        }
                    }
                    if ui
                        .add_enabled(self.opts.axis.is_some(), egui::Button::new(tr("Clear")))
                        .clicked()
                    {
                        self.opts.axis = None;
                    }
                });
                if self.drawing_axis {
                    ui.weak(tr("Drag along the canvas to draw the mirror's curve"));
                } else if self.opts.axis.is_none() {
                    ui.weak(tr("No curve yet: strokes aren't mirrored"));
                }
            }
        }
    }

    fn status_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            // a recording's pointer isn't a real one: keep the status bar still
            match self
                .hover_px
                .filter(|_| crate::devshot::pointer().is_none())
            {
                Some((x, y)) => {
                    ui.monospace(format!("{x:>4}, {y:<4}"));
                    let i = (y as u32 * self.doc.width + x as u32) as usize;
                    let c = self.doc.composite_at(self.frame, i);
                    ui.monospace(format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3]));
                    if let Some(k) = self.doc.palette.iter().position(|p| *p == c) {
                        ui.monospace(format!("index {k}"));
                    }
                }
                None => {
                    ui.monospace("   –, –   ");
                }
            }
            ui.separator();
            ui.monospace(format!("{}×{}", self.doc.width, self.doc.height));
            ui.separator();
            ui.monospace(canvas::zoom_label(self.view.zoom));
            ui.separator();
            ui.label(self.tool.label());
            ui.separator();
            ui.label(crate::i18n::trf(
                "{name}  ·  layer {layer}/{layers}  ·  frame {frame}/{frames}",
                &[
                    ("name", &self.doc.layers[self.layer].name),
                    ("layer", &(self.layer + 1)),
                    ("layers", &self.doc.layers.len()),
                    ("frame", &(self.frame + 1)),
                    ("frames", &self.doc.frames.len()),
                ],
            ));
            if let Some(s) = &self.selection {
                ui.separator();
                ui.monospace(format!("sel {}×{} @ {},{}", s.w, s.h, s.x, s.y));
            }
            if let Some(c) = self.collab_status() {
                ui.separator();
                ui.label(RichText::new(c).color(crate::collab_ui::colour(0)));
            }
            if let Some(live) = self.live_status() {
                ui.separator();
                ui.label(RichText::new(live).color(ui.visuals().selection.bg_fill));
            }
            if let Some((msg, _)) = &self.toast {
                ui.separator();
                ui.label(RichText::new(msg).color(Color32::from_rgb(240, 200, 120)));
            }
        });
    }

    /// Close requests, dropped files and the window title.
    fn handle_window(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            if self.first_modified_tab().is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.request(Pending::Quit);
            } else if let Some(st) = &self.storage {
                self.autosaver.clear_all(st);
            }
        }
        if self.close_now {
            self.close_now = false;
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let dropped: Vec<_> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        for path in dropped {
            // a script opens in the script editor, to read before installing
            if path.extension().is_some_and(|e| e == "rhai") {
                self.open_script_path(&path);
            } else if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("wav"))
            {
                self.import_audio_path(&path);
            } else {
                self.request(Pending::Open(Some(path)));
            }
        }
        let title = format!(
            "{}{} — Pixel Forge",
            self.name,
            if self.modified { " •" } else { "" }
        );
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    fn tick_toast(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if let Some((_, started)) = &mut self.toast {
            if *started == 0.0 {
                *started = now;
            }
            if now - *started > 4.0 {
                self.toast = None;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
            }
        }
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if let Some(play) = &mut self.play {
            play.feed(ctx, raw);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.autosaver.flush(); // don't lose an autosave, or leave a stale one
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        crate::platform::set_context(&ctx);
        self.take_picked();
        if crate::platform::WEB {
            crate::platform::set_unsaved(self.first_modified_tab().is_some());
        }
        self.handle_window(&ctx);
        if self.dialog.is_none() && self.palette.is_none() {
            self.shortcuts(&ctx);
        }
        self.tick_toast(&ctx);
        self.tick_autosave(&ctx);
        self.tick_sync(&ctx);
        self.tick_live(&ctx);
        let now = ctx.input(|i| i.time);
        if self.collab.net.is_some() {
            self.tick_collab(now);
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        self.run_queued_events();
        if let Some(wait) = self.tick_playback(now) {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
        }
        devshot::tick(&ctx, &mut self.frame_no);
        devshot::record(&ctx, self);
        if crate::platform::take_dialog_failure() {
            self.notify(tr("No file dialog could be opened, so nothing was saved or opened. Install xdg-desktop-portal (or zenity) and try again."));
        }
        if let Some(play) = &self.play {
            crate::play::draw_pointer(&ctx, play.pointer());
            // keep reading commands (a request made before the pass is dropped)
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
        self.apply_look(&ctx);

        let focus = self.focus;
        if !focus {
            egui::Panel::top("menu").show(ui, |ui| self.menu_bar(ui));
        }
        if !focus && !self.settings.quick_bar.is_empty() {
            egui::Panel::top("quick-bar").show(ui, |ui| self.quick_bar(ui));
        }
        if !focus {
            egui::Panel::top("tab-bar")
                .frame(
                    egui::Frame::new()
                        .fill(ui.visuals().panel_fill)
                        .inner_margin(egui::Margin {
                            left: 6,
                            right: 6,
                            top: 4,
                            bottom: 0,
                        }),
                )
                .show(ui, |ui| self.tab_bar(ui));
            egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));
        }
        if !self.hide_panels && !focus {
            let layout = self.settings.prefs.layout.clone();
            let timeline = if layout.timeline_top {
                egui::Panel::top("timeline")
            } else {
                egui::Panel::bottom("timeline")
            };
            timeline
                .resizable(true)
                .default_size(240.0)
                .min_size(120.0)
                .show(ui, |ui| self.timeline(ui));
            let tools = if layout.tools_right {
                egui::Panel::right("tools")
            } else {
                egui::Panel::left("tools")
            };
            tools
                .resizable(false)
                .exact_size(52.0)
                .show(ui, |ui| self.tool_strip(ui));
            let side = if layout.panel_left {
                egui::Panel::left("side")
            } else {
                egui::Panel::right("side")
            };
            // as wide as the widest tool's options, so changing tools never
            // moves the canvas (the width only changes when you drag it)
            side.default_size(330.0).show(ui, |ui| {
                // long tool options (slices, say) scroll rather than vanish
                egui::ScrollArea::vertical()
                    .id_salt("side")
                    .auto_shrink([false, true])
                    .show(ui, |ui| self.side_panel(ui));
            });
        }
        egui::CentralPanel::no_frame().show(ui, |ui| canvas::show(self, ui));
        self.preview_window(&ctx);
        self.history_window(&ctx);
        self.text_window(&ctx);
        self.collab_window(&ctx);
        self.script_editor_window(&ctx);
        self.show_dialogs(&ctx);
        self.command_palette(&ctx);
        self.focus_overlay(&ctx);
    }
}

/// "Smooth": export scaled up with Scale2x/Scale3x.
pub fn smooth_checkbox(ui: &mut egui::Ui, smooth: &mut bool) {
    ui.checkbox(smooth, tr("Smooth (Scale2x/3x)"))
        .on_hover_text(tr(
            "Round off diagonal steps when scaling up, using only the colours already there. \
         Works on the 2s and 3s in the scale: 2×, 3×, 4×, 6×, 8×, 16×.",
        ));
}
