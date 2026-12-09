//! The undo history panel: every step, by name, to jump back or forward
//! to any of them.

use crate::i18n::tr;
use eframe::egui::{self, RichText};

use crate::app::App;

impl App {
    /// Undo or redo until `done` steps are done.
    pub fn jump_history(&mut self, done: usize) {
        loop {
            let now = self.history.labels().0.len();
            let before = (now, self.history.labels().1.len());
            if now > done {
                self.undo();
            } else if now < done {
                self.redo();
            } else {
                break;
            }
            // nothing moved (a step couldn't be undone): stop
            if (self.history.labels().0.len(), self.history.labels().1.len()) == before {
                break;
            }
        }
    }

    /// The floating History window, when it's open.
    pub fn history_window(&mut self, ctx: &egui::Context) {
        if !self.show_history {
            return;
        }
        let mut open = true;
        let (done, undone): (Vec<String>, Vec<String>) = {
            let (d, u) = self.history.labels();
            (
                d.into_iter().map(str::to_string).collect(),
                u.into_iter().map(str::to_string).collect(),
            )
        };
        let mut jump = None;
        egui::Window::new(crate::i18n::tr("History"))
            .open(&mut open)
            .default_size([220.0, 320.0])
            .default_pos(ctx.content_rect().right_top() + egui::vec2(-480.0, 90.0))
            .show(ctx, |ui| {
                ui.weak(crate::i18n::plural(
                    done.len(),
                    "{n} step · click one to go back to it",
                    "{n} steps · click one to go back to it",
                    &[],
                ));
                ui.separator();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let here = done.len();
                        if ui
                            .selectable_label(here == 0, RichText::new(tr("Start")).italics())
                            .clicked()
                        {
                            jump = Some(0);
                        }
                        for (i, label) in done.iter().enumerate() {
                            let r =
                                ui.selectable_label(i + 1 == here, format!("{}  {label}", i + 1));
                            if i + 1 == here {
                                r.scroll_to_me(None);
                            }
                            if r.clicked() {
                                jump = Some(i + 1);
                            }
                        }
                        for (j, label) in undone.iter().enumerate() {
                            let n = here + j + 1;
                            let r = ui
                                .selectable_label(
                                    false,
                                    RichText::new(format!("{n}  {label}")).weak(),
                                )
                                .on_hover_text(tr("Undone: click to redo up to here"));
                            if r.clicked() {
                                jump = Some(n);
                            }
                        }
                    });
            });
        self.show_history = open;
        if let Some(n) = jump {
            self.jump_history(n);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::app::App;
    use crate::document::Document;

    #[test]
    fn jumping_undoes_and_redoes_to_a_step() {
        let mut a = App::with_document(Document::new(2, 2));
        a.add_frame();
        a.add_layer();
        a.add_frame();
        assert_eq!(a.history.labels().0.len(), 3);
        a.jump_history(1);
        assert_eq!(a.doc.frames.len(), 2);
        assert_eq!(a.doc.layers.len(), 1);
        assert_eq!(a.history.labels().1.len(), 2);
        a.jump_history(3);
        assert_eq!((a.doc.frames.len(), a.doc.layers.len()), (3, 2));
        a.jump_history(0);
        assert_eq!((a.doc.frames.len(), a.doc.layers.len()), (1, 1));
        a.jump_history(99);
        assert_eq!(a.doc.frames.len(), 3, "as far as there is");
        let (done, _) = a.history.labels();
        assert_eq!(done, vec!["Add frame", "Add layer “Layer 2”", "Add frame"]);
    }
}
