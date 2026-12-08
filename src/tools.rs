//! Tool definitions. Behaviour lives in `canvas.rs`; this file is the
//! catalogue the UI and shortcuts read from.

use eframe::egui::Key;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Pencil,
    Eraser,
    Pan,
}

impl Tool {
    pub const ALL: [Tool; 3] = [Tool::Pencil, Tool::Eraser, Tool::Pan];

    pub fn label(self) -> &'static str {
        match self {
            Tool::Pencil => "Pencil",
            Tool::Eraser => "Eraser",
            Tool::Pan => "Pan",
        }
    }

    pub fn key(self) -> Key {
        match self {
            Tool::Pencil => Key::B,
            Tool::Eraser => Key::E,
            Tool::Pan => Key::H,
        }
    }

    pub fn uses_brush(self) -> bool {
        matches!(self, Tool::Pencil | Tool::Eraser)
    }
}
