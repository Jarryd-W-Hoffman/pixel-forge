//! Application state and top-level layout.

use eframe::egui::{self, Color32, Key, RichText, TextureHandle, Ui, Vec2};

use crate::canvas::{self, BrushStroke, View};
use crate::document::{Document, Rgba};
use crate::history::History;
use crate::raster::Point;
use crate::tools::Tool;
use crate::{devshot, icons, io, palette};

pub struct App {
    pub doc: Document,
    pub frame: usize,
    pub layer: usize,
    pub history: History,
    pub modified: bool,

    pub tool: Tool,
    pub primary: Rgba,
    pub secondary: Rgba,
    pub brush: u32,
    pub palette: Vec<Rgba>,

    pub view: View,
    pub show_grid: bool,
    pub export_scale: u32,

    pub stroke: Option<BrushStroke>,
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
        let doc = if devshot::demo_requested() {
            devshot::demo_document()
        } else {
            Document::new(32, 32)
        };
        Self::with_document(doc)
    }

    pub fn with_document(doc: Document) -> Self {
        let palette = palette::default_palette();
        Self {
            doc,
            frame: 0,
            layer: 0,
            history: History::default(),
            modified: false,
            tool: Tool::Pencil,
            primary: palette[0],
            secondary: [0, 0, 0, 0],
            brush: 1,
            palette,
            view: View::default(),
            show_grid: true,
            export_scale: 8,
            stroke: None,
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

    fn undo(&mut self) {
        if self.stroke.is_none() && self.history.undo(&mut self.doc) {
            self.dirty = true;
            self.modified = true;
        }
    }

    fn redo(&mut self) {
        if self.stroke.is_none() && self.history.redo(&mut self.doc) {
            self.dirty = true;
            self.modified = true;
        }
    }

    fn export_png(&mut self, scale: u32) {
        self.export_scale = scale;
        let Some(path) = rfd::FileDialog::new()
            .add_filter("PNG image", &["png"])
            .set_file_name("sprite.png")
            .save_file()
        else {
            return;
        };
        match io::export_png(&self.doc, self.frame, scale, &path) {
            Ok(()) => self.notify(format!("Exported {}", path.display())),
            Err(e) => self.notify(format!("Export failed: {e}")),
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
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
                self.export_png(self.export_scale);
            }
            return;
        }
        for t in Tool::ALL {
            if pressed(t.key()) {
                self.tool = t;
            }
        }
        if pressed(Key::X) {
            std::mem::swap(&mut self.primary, &mut self.secondary);
        }
        if pressed(Key::OpenBracket) {
            self.brush = self.brush.saturating_sub(1).max(1);
        }
        if pressed(Key::CloseBracket) {
            self.brush = (self.brush + 1).min(8);
        }
        if pressed(Key::Num0) {
            self.view.fit_pending = true;
        }
        let hash = ctx.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, egui::Event::Text(t) if t == "#"))
        });
        if hash {
            self.show_grid = !self.show_grid;
        }
    }

    fn menu_bar(&mut self, ui: &mut Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                ui.menu_button("Export PNG", |ui| {
                    for s in [1, 2, 4, 8, 16] {
                        if ui.button(format!("{s}×")).clicked() {
                            self.export_png(s);
                        }
                    }
                });
                ui.separator();
                if ui.button("Quit").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("Edit", |ui| {
                if ui
                    .add_enabled(self.history.can_undo(), egui::Button::new("Undo"))
                    .clicked()
                {
                    self.undo();
                }
                if ui
                    .add_enabled(self.history.can_redo(), egui::Button::new("Redo"))
                    .clicked()
                {
                    self.redo();
                }
            });
            ui.menu_button("View", |ui| {
                ui.checkbox(&mut self.show_grid, "Pixel grid  (#)");
                if ui.button("Fit to window  (0)").clicked() {
                    self.view.fit_pending = true;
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
                    self.tool = t;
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
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(2.0);
            for c in self.palette.clone() {
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::click());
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
        });
        ui.add_space(10.0);
        ui.heading("Brush");
        ui.add(egui::Slider::new(&mut self.brush, 1..=8).text("size  [ ]"));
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
            if let Some((msg, _)) = &self.toast {
                ui.separator();
                ui.label(RichText::new(msg).color(Color32::from_rgb(240, 200, 120)));
            }
        });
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
        self.shortcuts(&ctx);
        self.tick_toast(&ctx);
        devshot::tick(&ctx, &mut self.frame_no);

        egui::Panel::top("menu").show(ui, |ui| self.menu_bar(ui));
        egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));
        egui::Panel::left("tools")
            .resizable(false)
            .exact_size(52.0)
            .show(ui, |ui| self.tool_strip(ui));
        egui::Panel::right("side")
            .default_size(230.0)
            .show(ui, |ui| self.side_panel(ui));
        egui::CentralPanel::no_frame().show(ui, |ui| canvas::show(self, ui));
    }
}
