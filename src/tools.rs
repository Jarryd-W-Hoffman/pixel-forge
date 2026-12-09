//! Tool catalogue and per-tool options. Behaviour lives in `canvas.rs`.

use eframe::egui::Key;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Pencil,
    Eraser,
    Fill,
    Gradient,
    Line,
    Rect,
    Ellipse,
    Eyedropper,
    Select,
    Lasso,
    Wand,
    Slice,
    Pan,
}

/// The biggest brush, in pixels.
pub const MAX_BRUSH: u32 = 32;

impl Tool {
    pub const ALL: [Tool; 13] = [
        Tool::Pencil,
        Tool::Eraser,
        Tool::Fill,
        Tool::Gradient,
        Tool::Line,
        Tool::Rect,
        Tool::Ellipse,
        Tool::Eyedropper,
        Tool::Select,
        Tool::Lasso,
        Tool::Wand,
        Tool::Slice,
        Tool::Pan,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tool::Pencil => "Pencil",
            Tool::Eraser => "Eraser",
            Tool::Fill => "Fill",
            Tool::Gradient => "Gradient",
            Tool::Line => "Line",
            Tool::Rect => "Rectangle",
            Tool::Ellipse => "Ellipse",
            Tool::Eyedropper => "Eyedropper",
            Tool::Select => "Select",
            Tool::Lasso => "Lasso",
            Tool::Wand => "Magic wand",
            Tool::Slice => "Slice",
            Tool::Pan => "Pan",
        }
    }

    pub fn key(self) -> Key {
        match self {
            Tool::Pencil => Key::B,
            Tool::Eraser => Key::E,
            Tool::Fill => Key::G,
            Tool::Gradient => Key::D,
            Tool::Line => Key::L,
            Tool::Rect => Key::U,
            Tool::Ellipse => Key::O,
            Tool::Eyedropper => Key::I,
            Tool::Select => Key::M,
            Tool::Lasso => Key::Q,
            Tool::Wand => Key::W,
            Tool::Slice => Key::C,
            Tool::Pan => Key::H,
        }
    }

    /// Tools that make selections (and move them).
    pub fn selects(self) -> bool {
        matches!(self, Tool::Select | Tool::Lasso | Tool::Wand)
    }

    /// Tools that show the square brush outline under the cursor.
    pub fn uses_brush(self) -> bool {
        matches!(
            self,
            Tool::Pencil | Tool::Eraser | Tool::Line | Tool::Rect | Tool::Ellipse
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mirror {
    Off,
    X,
    Y,
    Both,
}

impl Mirror {
    pub const ALL: [Mirror; 4] = [Mirror::Off, Mirror::X, Mirror::Y, Mirror::Both];

    pub fn label(self) -> &'static str {
        match self {
            Mirror::Off => "Off",
            Mirror::X => "X",
            Mirror::Y => "Y",
            Mirror::Both => "Both",
        }
    }

    /// The point plus its mirror images on a `w`×`h` canvas.
    pub fn points(self, (x, y): (i32, i32), w: u32, h: u32) -> Vec<(i32, i32)> {
        let mx = w as i32 - 1 - x;
        let my = h as i32 - 1 - y;
        let mut v = match self {
            Mirror::Off => vec![(x, y)],
            Mirror::X => vec![(x, y), (mx, y)],
            Mirror::Y => vec![(x, y), (x, my)],
            Mirror::Both => vec![(x, y), (mx, y), (x, my), (mx, my)],
        };
        v.dedup();
        v
    }
}

/// How the pencil changes pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Ink {
    /// Paint the colour.
    #[default]
    Simple,
    /// Step each pixel along the palette ramp (left forward, right back).
    Shading,
}

#[derive(Clone, Debug)]
pub struct ToolOptions {
    pub brush: u32,
    pub pixel_perfect: bool,
    pub ink: Ink,
    pub dither: crate::colour::Dither,
    /// Gradients step through the palette ramp, not primary → secondary.
    pub gradient_ramp: bool,
    pub fill_tolerance: u8,
    pub fill_contiguous: bool,
    pub shape_filled: bool,
    pub mirror: Mirror,
    /// On a tilemap layer: draw with whole tiles instead of pixels.
    pub tile_mode: bool,
    /// On a tilemap layer, drawing pixels on a tile changes every copy
    /// (or makes a new tile).
    pub tile_edit: crate::tilemap::TileEdit,
}

impl Default for ToolOptions {
    fn default() -> Self {
        Self {
            brush: 1,
            pixel_perfect: true,
            ink: Ink::Simple,
            dither: crate::colour::Dither::Bayer4,
            gradient_ramp: false,
            fill_tolerance: 0,
            fill_contiguous: true,
            shape_filled: false,
            mirror: Mirror::Off,
            tile_mode: false,
            tile_edit: crate::tilemap::TileEdit::Everywhere,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirror_points() {
        assert_eq!(Mirror::Off.points((1, 2), 8, 8), vec![(1, 2)]);
        assert_eq!(Mirror::X.points((1, 2), 8, 8), vec![(1, 2), (6, 2)]);
        assert_eq!(Mirror::Both.points((0, 0), 4, 4).len(), 4);
        // centre column of an odd canvas mirrors onto itself
        assert_eq!(Mirror::X.points((2, 0), 5, 5), vec![(2, 0)]);
    }

    #[test]
    fn shortcut_keys_are_unique() {
        let mut keys: Vec<_> = Tool::ALL.iter().map(|t| t.key() as u32).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), Tool::ALL.len());
    }
}
