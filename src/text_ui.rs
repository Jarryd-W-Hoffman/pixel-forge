//! The Text tool: click the canvas, type, and the text appears there as
//! you type, in the primary colour. **Done** (or Ctrl+Enter) leaves it
//! floating to drag into place; Enter or any other tool puts it down, as
//! one undo step. Esc takes it away.

use eframe::egui;

use crate::app::App;
use crate::i18n::tr;
use crate::raster::Point;
use crate::selection::{Clip, Floating};
use crate::text::{self, Align, Face, TextOptions};
use crate::tools::Tool;

/// The fonts to choose from and how text is set.
pub struct TextTool {
    pub fonts: Vec<Face>,
    pub font: usize,
    pub opts: TextOptions,
    /// Fonts loaded in earlier sessions have been read back.
    saved_loaded: bool,
}

impl Default for TextTool {
    fn default() -> Self {
        Self {
            fonts: text::builtin(),
            font: 0,
            opts: TextOptions::default(),
            saved_loaded: false,
        }
    }
}

impl TextTool {
    pub fn face(&self) -> &Face {
        &self.fonts[self.font.min(self.fonts.len() - 1)]
    }
}

/// Text being typed: where it starts and what it says so far.
pub struct TextDraft {
    pub at: Point,
    pub text: String,
    /// Where on screen it was started, to open the box beside it.
    pub screen: Option<egui::Pos2>,
}

impl App {
    /// A click with the Text tool: start typing there.
    pub fn press_text(&mut self, p: Point) {
        self.commit_floating();
        self.text_draft = None;
        if let Some(why) = self.layer_blocked() {
            self.notify(tr(why));
            return;
        }
        let clip = Clip {
            pixels: vec![crate::document::TRANSPARENT],
            w: 1,
            h: 1,
        };
        let f = Floating::paste(&mut self.doc, self.frame, self.layer, &clip, p);
        self.selection = Some(f.sel());
        self.floating = Some(f);
        self.text_draft = Some(TextDraft {
            at: p,
            text: String::new(),
            screen: None,
        });
        self.dirty = true;
    }

    /// Set the draft's text again (after typing or a change of font).
    pub fn reset_text(&mut self) {
        let colour = self.paint_colour(self.primary);
        let Some(d) = &self.text_draft else { return };
        let Some(fl) = &mut self.floating else { return };
        let set = text::set(self.text.face(), &d.text, &self.text.opts);
        fl.replace(set.coloured(colour), set.w, set.h);
        (fl.x, fl.y) = d.at;
        fl.apply(&mut self.doc);
        self.selection = Some(fl.sel());
        self.dirty = true;
    }

    /// Stop typing and leave the text floating, ready to drag.
    pub fn finish_text(&mut self) {
        let Some(d) = self.text_draft.take() else {
            return;
        };
        if d.text.trim().is_empty() {
            self.cancel_text_floating();
            return;
        }
        self.tool = Tool::Select;
        self.notify(tr("Drag the text into place; Enter puts it down"));
    }

    /// Stop typing and take the text away.
    pub fn cancel_text(&mut self) {
        if self.text_draft.take().is_some() {
            self.cancel_text_floating();
        }
    }

    fn cancel_text_floating(&mut self) {
        if let Some(f) = self.floating.take() {
            *crate::document::Image::make_mut(
                &mut self.doc.images[self.doc.frames[f.frame].cels[f.layer].image],
            ) = f.before;
        }
        self.selection = None;
        self.dirty = true;
    }

    /// The box the text is typed in, beside where it starts.
    pub fn text_window(&mut self, ctx: &egui::Context) {
        // the floating text went down some other way
        if self.text_draft.is_some() && self.floating.is_none() {
            self.text_draft = None;
        }
        let Some(d) = &mut self.text_draft else {
            return;
        };
        let pos = *d
            .screen
            .get_or_insert_with(|| ctx.input(|i| i.pointer.interact_pos()).unwrap_or_default());
        let mut text = d.text.clone();
        let (mut done, mut cancel) = (false, false);
        egui::Window::new(tr("Text"))
            .default_pos(pos + egui::vec2(16.0, 16.0))
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                let edit = ui.add(
                    egui::TextEdit::multiline(&mut text)
                        .desired_rows(2)
                        .desired_width(220.0)
                        .hint_text(tr("Type here")),
                );
                if !edit.has_focus() && !ui.memory(|m| m.has_focus(edit.id)) {
                    edit.request_focus();
                }
                let (enter, esc) = ui.input(|i| {
                    (
                        i.modifiers.command && i.key_pressed(egui::Key::Enter),
                        i.key_pressed(egui::Key::Escape),
                    )
                });
                ui.horizontal(|ui| {
                    done = ui.button(tr("Done")).clicked() || enter;
                    cancel = ui.button(tr("Cancel")).clicked() || esc;
                    ui.weak(tr("Ctrl+Enter: done"));
                });
            });
        // Ctrl+Enter types a newline in the box first: take it back off
        if done && text.ends_with('\n') && !d.text.ends_with('\n') {
            text.pop();
        }
        if text != d.text {
            d.text = text;
            self.reset_text();
        }
        if cancel {
            self.cancel_text();
        } else if done {
            self.finish_text();
        }
    }

    /// The Text tool's options: font, size, spacing, alignment.
    pub fn text_options(&mut self, ui: &mut egui::Ui) {
        self.load_saved_fonts();
        let before = (self.text.font, self.text.opts.clone());
        ui.horizontal(|ui| {
            ui.label(tr("Font"));
            egui::ComboBox::from_id_salt("text-font")
                .selected_text(self.text.face().name().to_string())
                .show_ui(ui, |ui| {
                    for (i, f) in self.text.fonts.iter().enumerate() {
                        ui.selectable_value(&mut self.text.font, i, f.name());
                    }
                });
        });
        if ui.button(tr("Load font…")).clicked() {
            self.load_font();
        }
        let outline = self.text.face().is_outline();
        if self.text.font != before.0 {
            // a bitmap font's size is a multiple; an outline's is pixels
            self.text.opts.size = self.text.face().default_size();
        }
        ui.horizontal(|ui| {
            ui.label(tr("Size"));
            if outline {
                ui.add(
                    egui::DragValue::new(&mut self.text.opts.size)
                        .range(4..=200)
                        .suffix(" px"),
                );
            } else {
                ui.add(
                    egui::DragValue::new(&mut self.text.opts.size)
                        .range(1..=16)
                        .suffix("×"),
                );
            }
        });
        ui.horizontal(|ui| {
            ui.label(tr("Letter spacing"));
            ui.add(egui::DragValue::new(&mut self.text.opts.spacing).range(-8..=32));
        });
        ui.horizontal(|ui| {
            ui.label(tr("Line spacing"));
            ui.add(egui::DragValue::new(&mut self.text.opts.line_spacing).range(-16..=64));
        });
        ui.horizontal(|ui| {
            for a in Align::ALL {
                ui.selectable_value(&mut self.text.opts.align, a, a.label());
            }
        });
        ui.weak(tr(
            "Click to type. Bitmap fonts (.bdf) and outline fonts (.ttf, .otf) both draw with hard pixel edges.",
        ));
        if (self.text.font, self.text.opts.clone()) != before {
            self.reset_text();
        }
    }

    /// Ask for a font file and add it to the list.
    pub fn load_font(&mut self) {
        if crate::platform::WEB {
            crate::platform::pick(
                crate::platform::Purpose::Font,
                "Font",
                &["ttf", "otf", "bdf"],
            );
            return;
        }
        let Some(path) = crate::platform::FileDialog::new()
            .add_filter("Font", &["ttf", "otf", "bdf"])
            .pick_file()
        else {
            return;
        };
        match std::fs::read(&path) {
            Ok(bytes) => {
                if self.add_font(&path.to_string_lossy(), bytes) {
                    self.settings.fonts.retain(|p| *p != path);
                    self.settings.fonts.push(path);
                    self.save_settings();
                }
            }
            Err(e) => self.notify(crate::i18n::trf(
                "Couldn't load font: {error}",
                &[("error", &e.to_string())],
            )),
        }
    }

    /// Add a font from its bytes and choose it; false if it can't be read.
    pub fn add_font(&mut self, name: &str, bytes: Vec<u8>) -> bool {
        match text::load(name, bytes) {
            Ok(face) => {
                self.text.fonts.retain(|f| f.name() != face.name());
                self.text.fonts.push(face);
                self.text.font = self.text.fonts.len() - 1;
                self.text.opts.size = self.text.face().default_size();
                self.reset_text();
                true
            }
            Err(e) => {
                self.notify(crate::i18n::trf(
                    "Couldn't load font: {error}",
                    &[("error", &e)],
                ));
                false
            }
        }
    }

    /// Read back the fonts loaded in earlier sessions (once).
    fn load_saved_fonts(&mut self) {
        if self.text.saved_loaded {
            return;
        }
        self.text.saved_loaded = true;
        let paths = self.settings.fonts.clone();
        for p in paths {
            if let Ok(bytes) = std::fs::read(&p) {
                if let Ok(face) = text::load(&p.to_string_lossy(), bytes) {
                    self.text.fonts.push(face);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut a = App::with_document(crate::document::Document::new(32, 16));
        a.primary = [255, 0, 0, 255];
        a.set_tool(Tool::Text);
        a
    }

    fn type_text(a: &mut App, s: &str) {
        a.text_draft.as_mut().unwrap().text = s.into();
        a.reset_text();
    }

    #[test]
    fn typed_text_shows_as_it_is_typed_and_goes_down_as_one_step() {
        let mut a = app();
        a.press_text((2, 3));
        type_text(&mut a, "Hi");
        // H's top-left corner is ink, in the primary colour
        assert_eq!(a.doc.buffer(0, 0)[(3 * 32 + 2) as usize], [255, 0, 0, 255]);
        assert!(!a.history.can_undo(), "nothing recorded while typing");
        a.finish_text();
        assert_eq!(a.tool, Tool::Select);
        a.commit_floating();
        assert!(a.history.can_undo());
        a.undo();
        assert!(a.doc.buffer(0, 0).iter().all(|p| p[3] == 0));
    }

    #[test]
    fn cancelling_leaves_the_layer_as_it_was() {
        let mut a = app();
        a.doc.buffer_mut(0, 0)[0] = [1, 2, 3, 255];
        a.press_text((0, 0));
        type_text(&mut a, "AB");
        a.cancel_text();
        assert!(a.floating.is_none() && a.selection.is_none());
        let px = a.doc.buffer(0, 0);
        assert_eq!(px[0], [1, 2, 3, 255]);
        assert!(px[1..].iter().all(|p| p[3] == 0));
        assert!(!a.history.can_undo());
    }

    #[test]
    fn changing_the_font_resets_the_text() {
        let mut a = app();
        a.press_text((0, 0));
        type_text(&mut a, "A");
        let plain = a.floating.as_ref().unwrap().h;
        a.text.font = 1;
        a.reset_text();
        let tiny = a.floating.as_ref().unwrap().h;
        assert!(tiny < plain, "{tiny} < {plain}");
    }

    #[test]
    fn empty_text_leaves_nothing() {
        let mut a = app();
        a.press_text((4, 4));
        a.finish_text();
        assert!(a.floating.is_none());
        assert_eq!(a.tool, Tool::Text);
    }
}
