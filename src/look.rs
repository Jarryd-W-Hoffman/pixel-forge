//! How the window looks and is arranged: the theme (dark, light or your
//! own colours) and the layout (which side the tools and the panel go,
//! the timeline at the top or bottom, the order of the side panel's
//! sections, and hiding the panels).

use eframe::egui::{self, Color32};
use serde::{Deserialize, Serialize};

use crate::app::App;
use crate::document::Rgba;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    Dark,
    Light,
    Custom,
}

impl Theme {
    pub const ALL: [Theme; 3] = [Theme::Dark, Theme::Light, Theme::Custom];

    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            Theme::Dark => "Dark",
            Theme::Light => "Light",
            Theme::Custom => "Custom",
        })
    }
}

/// Your own theme's colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomTheme {
    /// Start from the light theme (dark text on light panels).
    pub light: bool,
    /// Behind the canvas, and in text boxes and sliders.
    pub background: Rgba,
    /// Panels, menus and windows.
    pub panel: Rgba,
    pub text: Rgba,
    /// Selections, the current tool and frame.
    pub accent: Rgba,
}

impl Default for CustomTheme {
    fn default() -> Self {
        // a deep blue-grey with a warm accent
        Self {
            light: false,
            background: [22, 24, 33, 255],
            panel: [33, 36, 49, 255],
            text: [214, 218, 232, 255],
            accent: [236, 150, 72, 255],
        }
    }
}

fn c32(c: Rgba) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Mix two colours, `t` of the way from `a` to `b`.
fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let ch = |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8;
    [ch(0), ch(1), ch(2), 255]
}

/// The egui look for a theme.
/// The interface sizes Preferences allows.
pub const SCALES: std::ops::RangeInclusive<f32> = 0.5..=3.0;

pub fn clamp_scale(s: f32) -> f32 {
    if s.is_finite() {
        s.clamp(*SCALES.start(), *SCALES.end())
    } else {
        1.0
    }
}

pub fn visuals(theme: Theme, custom: &CustomTheme) -> egui::Visuals {
    match theme {
        Theme::Dark => egui::Visuals::dark(),
        Theme::Light => egui::Visuals::light(),
        Theme::Custom => {
            let c = custom;
            let mut v = if c.light {
                egui::Visuals::light()
            } else {
                egui::Visuals::dark()
            };
            v.panel_fill = c32(c.panel);
            v.window_fill = c32(c.panel);
            v.extreme_bg_color = c32(c.background);
            v.faint_bg_color = c32(mix(c.panel, c.background, 0.5));
            v.override_text_color = Some(c32(c.text));
            v.hyperlink_color = c32(c.accent);
            v.selection.bg_fill = c32(mix(c.panel, c.accent, 0.55));
            v.selection.stroke.color = c32(c.accent);
            let w = &mut v.widgets;
            w.noninteractive.bg_fill = c32(c.panel);
            w.noninteractive.weak_bg_fill = c32(c.panel);
            w.inactive.bg_fill = c32(mix(c.panel, c.text, 0.12));
            w.inactive.weak_bg_fill = c32(mix(c.panel, c.text, 0.12));
            w.hovered.bg_fill = c32(mix(c.panel, c.text, 0.22));
            w.hovered.weak_bg_fill = c32(mix(c.panel, c.text, 0.22));
            w.active.bg_fill = c32(mix(c.panel, c.accent, 0.45));
            w.active.weak_bg_fill = c32(mix(c.panel, c.accent, 0.45));
            w.open.weak_bg_fill = c32(mix(c.panel, c.text, 0.18));
            v
        }
    }
}

/// The colour behind the canvas.
pub fn backdrop(theme: Theme, custom: &CustomTheme) -> Color32 {
    match theme {
        Theme::Dark => Color32::from_gray(28),
        Theme::Light => Color32::from_gray(196),
        Theme::Custom => c32(custom.background),
    }
}

/// A part of the side panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Section {
    Colour,
    Tiles,
    Lighting,
    Tool,
}

impl Section {
    pub const ALL: [Section; 4] = [
        Section::Colour,
        Section::Tiles,
        Section::Lighting,
        Section::Tool,
    ];

    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            Section::Colour => "Colour and palette",
            Section::Tiles => "Tiles (on tilemap layers)",
            Section::Lighting => "Lighting (with normal maps)",
            Section::Tool => "Tool options",
        })
    }
}

/// Where the panels go.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub tools_right: bool,
    pub panel_left: bool,
    pub timeline_top: bool,
    /// The side panel's sections, top to bottom.
    pub sections: Vec<Section>,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            tools_right: false,
            panel_left: false,
            timeline_top: false,
            sections: Section::ALL.to_vec(),
        }
    }
}

impl Layout {
    /// Every section once, in your order (any missing at the end).
    pub fn order(&self) -> Vec<Section> {
        let mut out: Vec<Section> = Vec::new();
        for s in self.sections.iter().chain(&Section::ALL) {
            if !out.contains(s) {
                out.push(*s);
            }
        }
        out
    }

    /// Move section `i` up (`-1`) or down (`1`).
    pub fn shift(&mut self, i: usize, by: isize) {
        let mut order = self.order();
        let j = i as isize + by;
        if j >= 0 && (j as usize) < order.len() {
            order.swap(i, j as usize);
        }
        self.sections = order;
    }
}

impl App {
    /// Put the theme into effect if it changed.
    pub fn apply_look(&mut self, ctx: &egui::Context) {
        self.apply_scale(ctx);
        let p = &self.settings.prefs;
        let want = (p.theme, p.custom_theme);
        if self.applied_look == Some(want) {
            return;
        }
        let light = match p.theme {
            Theme::Dark => false,
            Theme::Light => true,
            Theme::Custom => p.custom_theme.light,
        };
        let v = visuals(p.theme, &p.custom_theme);
        let which = if light {
            egui::Theme::Light
        } else {
            egui::Theme::Dark
        };
        ctx.set_theme(which);
        ctx.set_visuals_of(which, v);
        self.applied_look = Some(want);
    }

    /// Keep the interface size and the preference in step, both ways:
    /// Preferences sets it, and Ctrl+Plus/Minus/0 change it.
    fn apply_scale(&mut self, ctx: &egui::Context) {
        let now = ctx.zoom_factor();
        let want = clamp_scale(self.settings.prefs.ui_scale);
        if (now - self.applied_scale).abs() > 1e-3 {
            // the keyboard zoomed the interface: remember it
            self.applied_scale = now;
            self.settings.prefs.ui_scale = now;
            self.save_settings();
        } else if (want - now).abs() > 1e-3 {
            ctx.set_zoom_factor(want);
            self.applied_scale = want;
            self.settings.prefs.ui_scale = want;
        }
    }

    /// The side panel, in the layout's order.
    pub fn side_sections(&mut self, ui: &mut egui::Ui) {
        for (i, s) in self.settings.prefs.layout.order().into_iter().enumerate() {
            if i > 0 && s == Section::Tool {
                ui.add_space(10.0);
            }
            match s {
                Section::Colour => self.colour_section(ui),
                Section::Tiles => self.tileset_panel(ui),
                Section::Lighting => self.normals_panel(ui),
                Section::Tool => {
                    ui.heading(self.tool.label());
                    self.tool_options(ui);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interface_size_follows_preferences_and_the_keyboard() {
        let ctx = egui::Context::default();
        let mut a = App::with_document(crate::document::Document::new(4, 4));
        let pass = |a: &mut App, events: Vec<egui::Event>| {
            ctx.begin_pass(egui::RawInput {
                events,
                ..Default::default()
            });
            a.apply_look(&ctx);
            ctx.end_pass().textures_delta.clear();
        };
        a.settings.prefs.ui_scale = 1.5;
        pass(&mut a, vec![]);
        pass(&mut a, vec![]);
        assert_eq!(ctx.zoom_factor(), 1.5, "Preferences set it");

        // Ctrl+Minus zooms the interface out: the preference follows
        pass(
            &mut a,
            vec![egui::Event::Key {
                key: egui::Key::Minus,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            }],
        );
        pass(&mut a, vec![]);
        pass(&mut a, vec![]);
        let z = ctx.zoom_factor();
        assert!(z < 1.5, "the keyboard zoomed out");
        assert_eq!(a.settings.prefs.ui_scale, z, "and Preferences shows it");

        a.settings.prefs.ui_scale = 99.0;
        pass(&mut a, vec![]);
        pass(&mut a, vec![]);
        assert_eq!(ctx.zoom_factor(), *SCALES.end(), "kept in range");
    }

    #[test]
    fn section_order_keeps_every_section_once() {
        let mut l = Layout {
            sections: vec![Section::Tool, Section::Tool],
            ..Default::default()
        };
        assert_eq!(
            l.order(),
            vec![
                Section::Tool,
                Section::Colour,
                Section::Tiles,
                Section::Lighting
            ]
        );
        l.shift(0, 1);
        assert_eq!(l.order()[..2], [Section::Colour, Section::Tool]);
        l.shift(0, -1); // already at the top
        assert_eq!(l.order()[0], Section::Colour);
    }

    #[test]
    fn custom_themes_use_their_colours() {
        let c = CustomTheme::default();
        let v = visuals(Theme::Custom, &c);
        assert_eq!(v.panel_fill, c32(c.panel));
        assert_eq!(v.selection.stroke.color, c32(c.accent));
        assert!(v.dark_mode);
        assert!(!visuals(Theme::Light, &c).dark_mode);
        assert_eq!(backdrop(Theme::Custom, &c), c32(c.background));
    }
}
