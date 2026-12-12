//! Tool catalogue and per-tool options. Behaviour lives in `canvas.rs`.

use crate::document::Rgba;
use eframe::egui::Key;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Pencil,
    Spray,
    Eraser,
    Fill,
    Gradient,
    Line,
    Curve,
    Rect,
    Ellipse,
    Polygon,
    Contour,
    Blur,
    Jumble,
    Eyedropper,
    Select,
    Lasso,
    Wand,
    Slice,
    Text,
    Pose,
    Pan,
}

/// The biggest brush, in pixels.
pub const MAX_BRUSH: u32 = 32;

/// The tool strip: one button per group, showing the group's last-used
/// tool; right-click a button for the others.
pub const GROUPS: [&[Tool]; 15] = [
    &[Tool::Pencil, Tool::Spray],
    &[Tool::Eraser],
    &[Tool::Fill],
    &[Tool::Gradient],
    &[Tool::Line, Tool::Curve],
    &[Tool::Rect],
    &[Tool::Ellipse],
    &[Tool::Polygon, Tool::Contour],
    &[Tool::Blur, Tool::Jumble],
    &[Tool::Eyedropper],
    &[Tool::Select, Tool::Lasso, Tool::Wand],
    &[Tool::Slice],
    &[Tool::Text],
    &[Tool::Pose],
    &[Tool::Pan],
];

impl Tool {
    pub const ALL: [Tool; 21] = [
        Tool::Pencil,
        Tool::Spray,
        Tool::Eraser,
        Tool::Fill,
        Tool::Gradient,
        Tool::Line,
        Tool::Curve,
        Tool::Rect,
        Tool::Ellipse,
        Tool::Polygon,
        Tool::Contour,
        Tool::Blur,
        Tool::Jumble,
        Tool::Eyedropper,
        Tool::Select,
        Tool::Lasso,
        Tool::Wand,
        Tool::Slice,
        Tool::Text,
        Tool::Pose,
        Tool::Pan,
    ];

    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            Tool::Pencil => "Pencil",
            Tool::Spray => "Spray",
            Tool::Eraser => "Eraser",
            Tool::Fill => "Fill",
            Tool::Gradient => "Gradient",
            Tool::Line => "Line",
            Tool::Curve => "Curve",
            Tool::Rect => "Rectangle",
            Tool::Ellipse => "Ellipse",
            Tool::Polygon => "Polygon",
            Tool::Contour => "Contour",
            Tool::Blur => "Blur",
            Tool::Jumble => "Jumble",
            Tool::Eyedropper => "Eyedropper",
            Tool::Select => "Select",
            Tool::Lasso => "Lasso",
            Tool::Wand => "Magic wand",
            Tool::Slice => "Slice",
            Tool::Text => "Text",
            Tool::Pose => "Pose",
            Tool::Pan => "Pan",
        })
    }

    /// The tool's key, and whether it takes Shift.
    pub fn key(self) -> (Key, bool) {
        match self {
            Tool::Pencil => (Key::B, false),
            Tool::Spray => (Key::B, true),
            Tool::Eraser => (Key::E, false),
            Tool::Fill => (Key::G, false),
            Tool::Gradient => (Key::D, false),
            Tool::Line => (Key::L, false),
            Tool::Curve => (Key::L, true),
            Tool::Rect => (Key::U, false),
            Tool::Ellipse => (Key::O, false),
            Tool::Polygon => (Key::U, true),
            Tool::Contour => (Key::Q, true),
            Tool::Blur => (Key::R, false),
            Tool::Jumble => (Key::R, true),
            Tool::Eyedropper => (Key::I, false),
            Tool::Select => (Key::M, false),
            Tool::Lasso => (Key::Q, false),
            Tool::Wand => (Key::W, false),
            Tool::Slice => (Key::C, false),
            Tool::Text => (Key::T, false),
            Tool::Pose => (Key::J, false),
            Tool::Pan => (Key::H, false),
        }
    }

    /// Which tool-strip group it's in.
    pub fn group(self) -> usize {
        GROUPS
            .iter()
            .position(|g| g.contains(&self))
            .expect("every tool is in a group")
    }

    /// Tools that make selections (and move them).
    pub fn selects(self) -> bool {
        matches!(self, Tool::Select | Tool::Lasso | Tool::Wand)
    }

    /// Tools that paint with an ink.
    pub fn uses_ink(self) -> bool {
        matches!(
            self,
            Tool::Pencil
                | Tool::Spray
                | Tool::Line
                | Tool::Curve
                | Tool::Rect
                | Tool::Ellipse
                | Tool::Polygon
                | Tool::Contour
                | Tool::Fill
        )
    }

    /// Tools that show the square brush outline under the cursor.
    pub fn uses_brush(self) -> bool {
        matches!(
            self,
            Tool::Pencil
                | Tool::Eraser
                | Tool::Line
                | Tool::Curve
                | Tool::Rect
                | Tool::Ellipse
                | Tool::Polygon
                | Tool::Contour
                | Tool::Blur
                | Tool::Jumble
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mirror {
    Off,
    X,
    Y,
    Both,
    /// Turned copies around the centre (`ToolOptions::spokes` of them).
    Radial,
    /// Reflected across a curve you draw (`ToolOptions::axis`).
    Curve,
}

impl Mirror {
    pub const ALL: [Mirror; 6] = [
        Mirror::Off,
        Mirror::X,
        Mirror::Y,
        Mirror::Both,
        Mirror::Radial,
        Mirror::Curve,
    ];

    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            Mirror::Off => "Off",
            Mirror::X => "X",
            Mirror::Y => "Y",
            Mirror::Both => "Both",
            Mirror::Radial => "Radial",
            Mirror::Curve => "Curve",
        })
    }

    /// The point plus its mirror images on a `w`×`h` canvas (radial:
    /// see [`radial_points`]).
    pub fn points(self, (x, y): (i32, i32), w: u32, h: u32) -> Vec<(i32, i32)> {
        let mx = w as i32 - 1 - x;
        let my = h as i32 - 1 - y;
        let mut v = match self {
            Mirror::Off => vec![(x, y)],
            Mirror::X => vec![(x, y), (mx, y)],
            Mirror::Y => vec![(x, y), (x, my)],
            Mirror::Both => vec![(x, y), (mx, y), (x, my), (mx, my)],
            Mirror::Radial => radial_points((x, y), w, h, 6, false),
            // needs the axis: see ToolOptions::mirror_points
            Mirror::Curve => vec![(x, y)],
        };
        v.dedup();
        v
    }
}

/// `p` turned around the centre of a `w`×`h` canvas `spokes` times
/// (and, as a kaleidoscope, also reflected in each spoke). Quarter turns
/// land exactly on pixels; other angles round to the nearest.
pub fn radial_points(
    p: (i32, i32),
    w: u32,
    h: u32,
    spokes: u8,
    kaleidoscope: bool,
) -> Vec<(i32, i32)> {
    let n = spokes.max(1) as usize;
    let (cx, cy) = ((w as f64 - 1.0) / 2.0, (h as f64 - 1.0) / 2.0);
    let (dx, dy) = (p.0 as f64 - cx, p.1 as f64 - cy);
    let mut out = Vec::with_capacity(n * 2);
    for k in 0..n {
        let a = std::f64::consts::TAU * k as f64 / n as f64;
        let (s, c) = a.sin_cos();
        let mut turn = |dx: f64, dy: f64| {
            let q = (
                (cx + dx * c - dy * s).round() as i32,
                (cy + dx * s + dy * c).round() as i32,
            );
            if !out.contains(&q) {
                out.push(q);
            }
        };
        turn(dx, dy);
        if kaleidoscope {
            turn(dx, -dy);
        }
    }
    out
}

/// How painting changes the pixels it touches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Ink {
    /// Replace the pixel with the colour, alpha and all.
    #[default]
    Simple,
    /// Lay the colour over the pixel: a see-through colour mixes in.
    Blend,
    /// Recolour only pixels that are already there, keeping their alpha.
    LockAlpha,
    /// Paint behind what's there: only clear and see-through pixels change.
    Behind,
    /// Step each pixel along the palette ramp (left forward, right back).
    Shading,
    /// A pattern: the colour where it's on, the other colour where it's
    /// off (or what's there, when the other colour is clear).
    Dither,
}

impl Ink {
    pub const ALL: [Ink; 6] = [
        Ink::Simple,
        Ink::Blend,
        Ink::LockAlpha,
        Ink::Behind,
        Ink::Shading,
        Ink::Dither,
    ];

    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            Ink::Simple => "Simple",
            Ink::Blend => "Blend",
            Ink::LockAlpha => "Lock alpha",
            Ink::Behind => "Behind",
            Ink::Shading => "Shading",
            Ink::Dither => "Dither",
        })
    }

    pub fn help(self) -> &'static str {
        match self {
            Ink::Simple => "Replaces pixels with the colour, transparency and all",
            Ink::Blend => "Lays the colour over the pixels: a see-through colour mixes in",
            Ink::LockAlpha => {
                "Recolours only pixels that are already there, keeping their transparency"
            }
            Ink::Behind => "Paints behind the art: only clear and see-through pixels change",
            Ink::Shading => {
                "Steps each pixel along the palette ramp: left click forward, right click back"
            }
            Ink::Dither => {
                "Paints a pattern: the primary colour where it's on, the secondary where it's off (a clear secondary leaves the art showing)"
            }
        }
    }

    /// The new colour of a pixel that was `dst`, painted with `src`.
    pub fn apply(self, dst: Rgba, src: Rgba) -> Rgba {
        match self {
            Ink::Simple | Ink::Shading | Ink::Dither => src,
            Ink::Blend => crate::blend::normal(dst, src, 255),
            Ink::LockAlpha if dst[3] == 0 => dst,
            Ink::LockAlpha => {
                let c = crate::blend::normal([dst[0], dst[1], dst[2], 255], src, 255);
                [c[0], c[1], c[2], dst[3]]
            }
            Ink::Behind => crate::blend::normal(src, dst, 255),
        }
    }
}

/// The shape of the brush.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BrushShape {
    #[default]
    Square,
    Circle,
    /// A line `size` long at the brush angle: a calligraphy nib.
    Line,
}

impl BrushShape {
    pub const ALL: [BrushShape; 3] = [BrushShape::Square, BrushShape::Circle, BrushShape::Line];

    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            BrushShape::Square => "Square",
            BrushShape::Circle => "Circle",
            BrushShape::Line => "Line",
        })
    }
}

/// A brush cut from the canvas: its pixels, painted as they are.
#[derive(Clone, Debug, PartialEq)]
pub struct CustomBrush {
    pub w: u32,
    pub h: u32,
    pub pixels: Vec<Rgba>,
}

impl CustomBrush {
    /// Each pixel that isn't clear, as an offset from the brush's centre.
    pub fn offsets(&self) -> Vec<((i32, i32), Rgba)> {
        let (ox, oy) = ((self.w as i32 - 1) / 2, (self.h as i32 - 1) / 2);
        let mut out = Vec::new();
        for y in 0..self.h {
            for x in 0..self.w {
                let c = self.pixels[(y * self.w + x) as usize];
                if c[3] != 0 {
                    out.push(((x as i32 - ox, y as i32 - oy), c));
                }
            }
        }
        out
    }
}

#[derive(Clone, Debug)]
pub struct ToolOptions {
    pub brush: u32,
    pub brush_shape: BrushShape,
    /// Degrees, for the line brush (0: flat, 90: upright).
    pub brush_angle: i32,
    /// A brush cut from the canvas, used instead of the shape.
    pub custom_brush: Option<CustomBrush>,
    pub pixel_perfect: bool,
    /// Spray: how far the dots go, and how many each moment.
    pub spray_radius: u32,
    pub spray_speed: u32,
    pub ink: Ink,
    pub dither: crate::colour::Dither,
    /// The Dither ink's pattern.
    pub pattern: crate::dither::Dither,
    /// Gradients step through the palette ramp, not primary → secondary.
    pub gradient_ramp: bool,
    pub fill_tolerance: u8,
    pub fill_contiguous: bool,
    pub shape_filled: bool,
    pub mirror: Mirror,
    /// Radial mirror: how many copies around the centre.
    pub spokes: u8,
    /// Radial mirror: reflect in each spoke too.
    pub kaleidoscope: bool,
    /// Shift snaps lines to the 2:1 isometric angles too.
    pub iso_lines: bool,
    /// On a tilemap layer: draw with whole tiles instead of pixels.
    pub tile_mode: bool,
    /// How the pencil and eraser lay their brush along a stroke.
    pub dynamics: crate::dynamics::Dynamics,
    /// The curve mirror's axis, once drawn.
    pub axis: Option<std::sync::Arc<crate::curve_mirror::Axis>>,
    /// On a tilemap layer, drawing pixels on a tile changes every copy
    /// (or makes a new tile).
    pub tile_edit: crate::tilemap::TileEdit,
    /// How the Pose tool redraws turned parts.
    pub pose_resample: crate::transform::Resample,
}

impl ToolOptions {
    /// `p` and its mirror images, by the mirror setting.
    pub fn mirror_points(&self, p: (i32, i32), w: u32, h: u32) -> Vec<(i32, i32)> {
        match self.mirror {
            Mirror::Radial => radial_points(p, w, h, self.spokes, self.kaleidoscope),
            Mirror::Curve => match &self.axis {
                Some(a) => {
                    let m = a.reflect_px(p);
                    if m == p {
                        vec![p]
                    } else {
                        vec![p, m]
                    }
                }
                None => vec![p],
            },
            m => m.points(p, w, h),
        }
    }
}

impl Default for ToolOptions {
    fn default() -> Self {
        Self {
            brush: 1,
            brush_shape: BrushShape::Square,
            brush_angle: 45,
            custom_brush: None,
            pixel_perfect: true,
            spray_radius: 6,
            spray_speed: 4,
            ink: Ink::Simple,
            dither: crate::colour::Dither::Bayer4,
            pattern: Default::default(),
            gradient_ramp: false,
            fill_tolerance: 0,
            fill_contiguous: true,
            shape_filled: false,
            mirror: Mirror::Off,
            spokes: 6,
            kaleidoscope: false,
            iso_lines: false,
            tile_mode: false,
            dynamics: Default::default(),
            axis: None,
            tile_edit: crate::tilemap::TileEdit::Everywhere,
            pose_resample: Default::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radial_copies_turn_around_the_centre() {
        // quarter turns on an 8×8 canvas land exactly
        let pts = radial_points((1, 0), 8, 8, 4, false);
        assert_eq!(pts, vec![(1, 0), (7, 1), (6, 7), (0, 6)]);
        // a kaleidoscope reflects each copy too
        assert_eq!(radial_points((1, 0), 8, 8, 4, true).len(), 8);
        // the centre pixel of an odd canvas is one point
        assert_eq!(radial_points((4, 4), 9, 9, 6, true), vec![(4, 4)]);
        // six spokes: six copies, all the same distance out
        let six = radial_points((4, 0), 9, 9, 6, false);
        assert_eq!(six.len(), 6);
        for (x, y) in six {
            let r = (((x - 4).pow(2) + (y - 4).pow(2)) as f64).sqrt();
            assert!((r - 4.0).abs() < 0.8, "{x},{y}");
        }
    }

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
        let mut keys: Vec<_> = Tool::ALL
            .iter()
            .map(|t| (t.key().0 as u32, t.key().1))
            .collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), Tool::ALL.len());
    }

    #[test]
    fn every_tool_is_in_one_group() {
        let n: usize = GROUPS.iter().map(|g| g.len()).sum();
        assert_eq!(n, Tool::ALL.len());
        for t in Tool::ALL {
            assert!(GROUPS[t.group()].contains(&t));
        }
    }
}
