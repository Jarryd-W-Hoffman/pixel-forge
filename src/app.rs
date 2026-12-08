//! Application state and top-level layout.

use eframe::egui::{self, Color32, Key, RichText, TextureHandle, Ui, Vec2};

use crate::canvas::{self, View};
use crate::document::{Document, Rgba};
use crate::edit::Gesture;
use crate::files::{Dialog, Pending};
use crate::history::History;
use crate::raster::Point;
use crate::selection::{Clip, Floating, Sel};
use crate::settings::{self, Settings, Storage};
use crate::tools::{Mirror, Tool, ToolOptions};
use crate::{devshot, icons, io, palette};

pub struct App {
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
    /// When the oldest change not yet autosaved happened (egui time).
    pub dirty_since: Option<f64>,
    /// Where settings and autosaves live; `None` in tests and scenes.
    pub storage: Option<Storage>,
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
    pub palette: Vec<Rgba>,

    pub gesture: Option<Gesture>,
    pub picking_secondary: bool,
    /// Set when a gesture is cancelled mid-drag (Esc, undo): ignore the
    /// pointer until the button is released, so no new stroke starts.
    pub wait_for_release: bool,
    pub selection: Option<Sel>,
    pub floating: Option<Floating>,
    /// Copied pixels and where they came from.
    pub clipboard: Option<(Clip, Point)>,

    pub view: View,
    pub show_grid: bool,
    pub export_scale: u32,

    /// Show faint previous/next frames on the canvas.
    pub onion: bool,
    pub playback: crate::anim::Playback,
    /// For each document image: does it have any visible pixels? Drawn as
    /// filled or hollow cels in the timeline; empty means rebuild.
    pub image_filled: Vec<bool>,
    /// Frames selected by shift-clicking in the timeline (anchor, end).
    pub range: Option<(usize, usize)>,
    /// The loop played and exported: a tag index, or `None` for every frame.
    pub play_tag: Option<usize>,
    /// The floating preview window, when open.
    pub preview: Option<crate::panels::Preview>,
    /// What the timeline's open right-click menu is for.
    pub menu_target: Option<crate::panels::MenuTarget>,
    /// Layer being renamed and the text typed so far.
    pub renaming: Option<(usize, String)>,

    pub texture: Option<TextureHandle>,
    pub checker: Option<TextureHandle>,
    pub dirty: bool,
    pub hover_px: Option<Point>,
    toast: Option<(String, f64)>,
    frame_no: u32,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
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
            if let Some(r) = settings::read_autosave(st) {
                app.dialog = Some(Dialog::Recover(Box::new(r)));
            }
        }
        // `pixel-forge some.pxf` opens a file
        if let Some(path) = std::env::args_os().nth(1) {
            app.open_path(std::path::Path::new(&path));
        }
        app
    }

    pub fn with_document(doc: Document) -> Self {
        let palette = palette::default_palette();
        Self {
            doc,
            frame: 0,
            layer: 0,
            history: History::default(),
            modified: false,
            path: None,
            name: "Untitled".into(),
            revision: 0,
            autosaved_revision: 0,
            dirty_since: None,
            storage: None,
            settings: Settings::default(),
            dialog: None,
            close_now: false,
            allow_close: false,
            title: String::new(),
            tool: Tool::Pencil,
            opts: ToolOptions::default(),
            primary: palette[0],
            secondary: [0, 0, 0, 0],
            palette,
            gesture: None,
            picking_secondary: false,
            wait_for_release: false,
            selection: None,
            floating: None,
            clipboard: None,
            view: View::default(),
            show_grid: true,
            export_scale: 8,
            onion: true,
            playback: crate::anim::Playback::default(),
            image_filled: Vec::new(),
            range: None,
            play_tag: None,
            preview: None,
            menu_target: None,
            renaming: None,
            texture: None,
            checker: None,
            dirty: true,
            hover_px: None,
            toast: None,
            frame_no: 0,
        }
    }

    pub fn notify(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), 0.0));
    }

    /// Pick a sheet image, then ask how to cut it.
    fn import_sheet_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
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
            Err(e) => self.notify(format!("Couldn't read {}: {e}", path.display())),
        }
    }

    /// The Export animation dialog, set up for the current loop.
    pub fn export_dialog(&self) -> Dialog {
        Dialog::ExportAnimation {
            gif: true,
            scale: self.export_scale,
            columns: 0,
            tag: self.loop_tag(),
            json: true,
        }
    }

    pub fn undo(&mut self) {
        self.cancel_gesture();
        self.commit_floating();
        if self.history.undo(&mut self.doc) {
            self.after_structural_change();
            self.mark_modified();
        }
    }

    fn redo(&mut self) {
        self.cancel_gesture();
        self.commit_floating();
        if self.history.redo(&mut self.doc) {
            self.after_structural_change();
            self.mark_modified();
        }
    }

    fn set_tool(&mut self, tool: Tool) {
        if tool != Tool::Select {
            self.commit_floating();
        }
        self.tool = tool;
    }

    fn export_png(&mut self, scale: u32) {
        self.commit_floating();
        self.export_scale = scale;
        let Some(path) = rfd::FileDialog::new()
            .add_filter("PNG image", &["png"])
            .set_file_name(format!("{}.png", self.name))
            .save_file()
        else {
            return;
        };
        match io::export_png(&self.doc, self.frame, scale, &path) {
            Ok(()) => self.notify(format!("Exported {}", path.display())),
            Err(e) => self.notify(format!("Export failed: {e}")),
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
                egui::Event::Text(t) if t == "#" && !typing => self.show_grid = !self.show_grid,
                _ => {}
            }
        }
        if typing {
            return;
        }
        let (cmd, shift) = ctx.input(|i| (i.modifiers.command, i.modifiers.shift));
        let pressed = |k: Key| ctx.input(|i| i.key_pressed(k));
        if cmd {
            if pressed(Key::Z) {
                if shift {
                    self.redo();
                } else {
                    self.undo();
                }
            }
            if pressed(Key::Y) {
                self.redo();
            }
            if pressed(Key::E) {
                if shift {
                    self.dialog = Some(self.export_dialog());
                } else {
                    self.export_png(self.export_scale);
                }
            }
            if pressed(Key::N) {
                self.request(Pending::New);
            }
            if pressed(Key::O) {
                self.request(Pending::Open(None));
            }
            if pressed(Key::S) {
                if shift {
                    self.save_as();
                } else {
                    self.save();
                }
            }
            if pressed(Key::A) {
                self.select_all();
            }
            if pressed(Key::D) {
                self.deselect();
            }
            return;
        }
        for t in Tool::ALL {
            if pressed(t.key()) {
                self.set_tool(t);
            }
        }
        if pressed(Key::X) {
            std::mem::swap(&mut self.primary, &mut self.secondary);
        }
        if pressed(Key::Comma) {
            self.step_frame(-1);
        }
        if pressed(Key::Period) {
            self.step_frame(1);
        }
        if pressed(Key::P) {
            let now = ctx.input(|i| i.time);
            self.toggle_playback(now);
        }
        if pressed(Key::OpenBracket) {
            self.opts.brush = self.opts.brush.saturating_sub(1).max(1);
        }
        if pressed(Key::CloseBracket) {
            self.opts.brush = (self.opts.brush + 1).min(8);
        }
        if pressed(Key::Num0) {
            self.view.fit_pending = true;
        }
        if pressed(Key::Delete) || pressed(Key::Backspace) {
            self.delete_selection();
        }
        if pressed(Key::Enter) {
            self.commit_floating();
        }
        if pressed(Key::Escape) {
            if self.gesture.is_some() {
                self.cancel_gesture();
            } else {
                self.deselect();
            }
        }
        if self.selection.is_some() {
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

    fn menu_bar(&mut self, ui: &mut Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui
                    .add(egui::Button::new("New…").shortcut_text("Ctrl+N"))
                    .clicked()
                {
                    self.request(Pending::New);
                }
                if ui
                    .add(egui::Button::new("Open…").shortcut_text("Ctrl+O"))
                    .clicked()
                {
                    self.request(Pending::Open(None));
                }
                ui.add_enabled_ui(!self.settings.recent.is_empty(), |ui| {
                    ui.menu_button("Open recent", |ui| {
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
                        if ui.button("Clear recent").clicked() {
                            self.settings.recent.clear();
                            self.save_settings();
                        }
                    });
                });
                if ui
                    .button("Import sprite sheet…")
                    .on_hover_text("Cut a sheet image into frames, by a grid or by its JSON")
                    .clicked()
                {
                    self.import_sheet_dialog();
                }
                ui.separator();
                if ui
                    .add(egui::Button::new("Save").shortcut_text("Ctrl+S"))
                    .clicked()
                {
                    self.save();
                }
                if ui
                    .add(egui::Button::new("Save as…").shortcut_text("Ctrl+Shift+S"))
                    .clicked()
                {
                    self.save_as();
                }
                ui.separator();
                ui.menu_button("Export PNG (this frame)", |ui| {
                    for s in [1, 2, 4, 8, 16] {
                        if ui.button(format!("{s}×")).clicked() {
                            self.export_png(s);
                        }
                    }
                });
                if ui
                    .add(egui::Button::new("Export animation…").shortcut_text("Ctrl+Shift+E"))
                    .clicked()
                {
                    self.dialog = Some(self.export_dialog());
                }
                ui.separator();
                if ui.button("Quit").clicked() {
                    self.request(Pending::Quit);
                }
            });
            ui.menu_button("Edit", |ui| {
                let can_undo = self.history.can_undo() || self.floating.is_some();
                if ui
                    .add_enabled(can_undo, egui::Button::new("Undo").shortcut_text("Ctrl+Z"))
                    .clicked()
                {
                    self.undo();
                }
                if ui
                    .add_enabled(
                        self.history.can_redo(),
                        egui::Button::new("Redo").shortcut_text("Ctrl+Shift+Z"),
                    )
                    .clicked()
                {
                    self.redo();
                }
                ui.separator();
                let has_sel = self.selection.is_some();
                let ctx = ui.ctx().clone();
                if ui
                    .add_enabled(has_sel, egui::Button::new("Cut").shortcut_text("Ctrl+X"))
                    .clicked()
                {
                    self.copy_out(&ctx, true);
                }
                if ui
                    .add_enabled(has_sel, egui::Button::new("Copy").shortcut_text("Ctrl+C"))
                    .clicked()
                {
                    self.copy_out(&ctx, false);
                }
                if ui
                    .add_enabled(
                        self.clipboard.is_some(),
                        egui::Button::new("Paste").shortcut_text("Ctrl+V"),
                    )
                    .clicked()
                {
                    self.paste();
                }
                if ui
                    .add_enabled(has_sel, egui::Button::new("Delete").shortcut_text("Del"))
                    .clicked()
                {
                    self.delete_selection();
                }
                ui.separator();
                if ui
                    .add(egui::Button::new("Select all").shortcut_text("Ctrl+A"))
                    .clicked()
                {
                    self.select_all();
                }
                if ui
                    .add_enabled(
                        has_sel,
                        egui::Button::new("Deselect").shortcut_text("Ctrl+D"),
                    )
                    .clicked()
                {
                    self.deselect();
                }
            });
            ui.menu_button("Image", |ui| {
                let target = if self.selection.is_some() {
                    "selection"
                } else {
                    "layer"
                };
                if ui.button(format!("Flip {target} horizontally")).clicked() {
                    self.flip(true);
                }
                if ui.button(format!("Flip {target} vertically")).clicked() {
                    self.flip(false);
                }
                ui.separator();
                if ui.button("Canvas size…").clicked() {
                    self.dialog = Some(Dialog::Resize {
                        width: self.doc.width,
                        height: self.doc.height,
                        anchor: (1, 1),
                    });
                }
                ui.separator();
                ui.menu_button("Palette", |ui| {
                    if ui.button("Add primary colour").clicked()
                        && !self.palette.contains(&self.primary)
                    {
                        self.palette.push(self.primary);
                    }
                    if ui.button("Remove primary colour").clicked() {
                        let c = self.primary;
                        self.palette.retain(|p| *p != c);
                    }
                    ui.separator();
                    if ui.button("Load .hex…").clicked() {
                        self.load_palette();
                    }
                    if ui.button("Save .hex…").clicked() {
                        self.save_palette();
                    }
                    if ui.button("Reset to default").clicked() {
                        self.palette = palette::default_palette();
                    }
                });
            });
            ui.menu_button("View", |ui| {
                ui.checkbox(&mut self.show_grid, "Pixel grid  (#)");
                if ui.button("Fit to window  (0)").clicked() {
                    self.view.fit_pending = true;
                }
                let mut open = self.preview.is_some();
                if ui.checkbox(&mut open, "Preview window").changed() {
                    let now = ui.input(|i| i.time);
                    self.preview = open.then(|| crate::panels::Preview::new(self, now));
                }
            });
            ui.menu_button("Help", |ui| {
                if ui.button("About Pixel Forge").clicked() {
                    self.dialog = Some(Dialog::About);
                }
            });
        });
    }

    fn tool_strip(&mut self, ui: &mut Ui) {
        ui.add_space(6.0);
        ui.vertical_centered(|ui| {
            for t in Tool::ALL {
                let selected = self.tool == t;
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(38.0), egui::Sense::click());
                let visuals = ui.style().interact_selectable(&resp, selected);
                ui.painter().rect_filled(rect, 6.0, visuals.weak_bg_fill);
                let fg = if selected {
                    Color32::WHITE
                } else {
                    visuals.fg_stroke.color
                };
                icons::paint(ui.painter(), rect.shrink(7.0), t, fg);
                if resp
                    .on_hover_text(format!("{}  ({:?})", t.label(), t.key()))
                    .clicked()
                {
                    self.set_tool(t);
                }
            }
        });
    }

    fn side_panel(&mut self, ui: &mut Ui) {
        ui.add_space(6.0);
        ui.heading("Colour");
        ui.horizontal(|ui| {
            ui.color_edit_button_srgba_unmultiplied(&mut self.primary)
                .on_hover_text("Primary (left click)");
            ui.color_edit_button_srgba_unmultiplied(&mut self.secondary)
                .on_hover_text("Secondary (right click)");
            if ui.small_button("swap").on_hover_text("Swap  (X)").clicked() {
                std::mem::swap(&mut self.primary, &mut self.secondary);
            }
        });
        ui.add_space(4.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        for row in self.palette.clone().chunks(8) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for &c in row {
                    self.swatch(ui, c);
                }
            });
        }

        ui.add_space(10.0);
        ui.heading(self.tool.label());
        self.tool_options(ui);
    }

    fn swatch(&mut self, ui: &mut Ui, c: Rgba) {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::click());
        let col = Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]);
        ui.painter().rect_filled(rect, 2.0, col);
        if c == self.primary {
            ui.painter().rect_stroke(
                rect,
                2.0,
                egui::Stroke::new(2.0, Color32::WHITE),
                egui::StrokeKind::Inside,
            );
        }
        if resp.clicked() {
            self.primary = c;
        }
        if resp.secondary_clicked() {
            self.secondary = c;
        }
    }

    fn tool_options(&mut self, ui: &mut Ui) {
        let t = self.tool;
        let filled_shape = matches!(t, Tool::Rect | Tool::Ellipse) && self.opts.shape_filled;
        if t.uses_brush() && !filled_shape {
            ui.add(egui::Slider::new(&mut self.opts.brush, 1..=8).text("size  [ ]"));
        }
        if matches!(t, Tool::Pencil | Tool::Eraser) {
            ui.checkbox(&mut self.opts.pixel_perfect, "Pixel perfect")
                .on_hover_text("Removes L-shaped corners from 1px strokes");
        }
        if matches!(t, Tool::Rect | Tool::Ellipse) {
            ui.checkbox(&mut self.opts.shape_filled, "Filled");
            ui.weak("Shift: square / circle");
        }
        if t == Tool::Line {
            ui.weak("Shift: snap to 45°");
        }
        if t == Tool::Fill {
            ui.add(egui::Slider::new(&mut self.opts.fill_tolerance, 0..=255).text("tolerance"));
            ui.checkbox(&mut self.opts.fill_contiguous, "Contiguous");
        }
        if t == Tool::Select {
            ui.weak(
                "Drag to select, drag inside to move.\n\
                 Arrows nudge, Enter commits,\n\
                 Del clears, Esc deselects.",
            );
        }
        if t == Tool::Eyedropper {
            ui.weak("Left: primary, right: secondary.\nAlt+click with any tool.");
        }
        if t.uses_brush() {
            ui.horizontal(|ui| {
                ui.label("Mirror");
                for m in Mirror::ALL {
                    ui.selectable_value(&mut self.opts.mirror, m, m.label());
                }
            });
        }
    }

    fn status_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            match self.hover_px {
                Some((x, y)) => {
                    ui.monospace(format!("{x:>4}, {y:<4}"));
                    let i = (y as u32 * self.doc.width + x as u32) as usize;
                    let c = self.doc.composite(self.frame)[i];
                    ui.monospace(format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3]));
                }
                None => {
                    ui.monospace("   –, –   ");
                }
            }
            ui.separator();
            ui.monospace(format!("{}×{}", self.doc.width, self.doc.height));
            ui.separator();
            ui.monospace(format!("{:.0}%", self.view.zoom * 100.0));
            ui.separator();
            ui.label(self.tool.label());
            ui.separator();
            ui.label(format!(
                "{}  ·  layer {}/{}  ·  frame {}/{}",
                self.doc.layers[self.layer].name,
                self.layer + 1,
                self.doc.layers.len(),
                self.frame + 1,
                self.doc.frames.len()
            ));
            if let Some(s) = self.selection {
                ui.separator();
                ui.monospace(format!("sel {}×{} @ {},{}", s.w, s.h, s.x, s.y));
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
            if self.modified {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.request(Pending::Quit);
            } else if let Some(st) = &self.storage {
                settings::clear_autosave(st);
            }
        }
        if self.close_now {
            self.close_now = false;
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let dropped = ctx.input(|i| {
            i.raw
                .dropped_files
                .first()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
        });
        if let Some(path) = dropped {
            self.request(Pending::Open(Some(path)));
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
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_window(&ctx);
        if self.dialog.is_none() {
            self.shortcuts(&ctx);
        }
        self.tick_toast(&ctx);
        self.tick_autosave(&ctx);
        let now = ctx.input(|i| i.time);
        if let Some(wait) = self.tick_playback(now) {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
        }
        devshot::tick(&ctx, &mut self.frame_no);

        egui::Panel::top("menu").show(ui, |ui| self.menu_bar(ui));
        egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));
        egui::Panel::bottom("timeline")
            .resizable(true)
            .default_size(190.0)
            .min_size(120.0)
            .show(ui, |ui| self.timeline(ui));
        egui::Panel::left("tools")
            .resizable(false)
            .exact_size(52.0)
            .show(ui, |ui| self.tool_strip(ui));
        egui::Panel::right("side")
            .default_size(240.0)
            .show(ui, |ui| self.side_panel(ui));
        egui::CentralPanel::no_frame().show(ui, |ui| canvas::show(self, ui));
        self.preview_window(&ctx);
        self.show_dialogs(&ctx);
    }
}
