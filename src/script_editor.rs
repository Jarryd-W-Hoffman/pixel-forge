//! The script editor: write, check, run and save scripts without leaving
//! Pixel Forge.
//!
//! A window with the code (highlighted, with line numbers), a console for
//! what the script printed, its params as live controls, and a reference
//! of everything a script can call. Running applies the script to the
//! document as one undo step; while you work on a script, each run can
//! replace the last, so you can tweak and run again.

use std::path::PathBuf;

use eframe::egui::{self, text::LayoutJob, Color32, FontId, Key, Modifiers, RichText, Ui};
use serde::{Deserialize, Serialize};

use crate::app::App;
use crate::i18n::tr;
use crate::script::{self, Problem, ScriptInfo, ScriptSource};
use crate::script_params::Value;

/// What the editor holds, open or not.
#[derive(Default)]
pub struct ScriptEditor {
    pub open: bool,
    pub doc: Draft,
    /// The params' values, by name.
    pub values: Vec<(String, Value)>,
    pub console: Vec<(LineKind, String)>,
    /// The line the last error pointed at.
    pub error_line: Option<usize>,
    /// Problems found without running, for `checked`.
    pub problems: Vec<Problem>,
    pub checked: Option<String>,
    /// Undo the last run before running again.
    pub keep_runs: bool,
    /// After our last run: how many undo steps there were, and its name.
    pub last_run: Option<(usize, String)>,
    /// The event to pretend it is, for a plugin.
    pub event: String,
    /// Choosing a name to save under.
    pub naming: Option<String>,
    /// Waiting to discard unsaved changes for this.
    pub confirm: Option<Draft>,
    pub search: String,
    /// Where the text cursor is (in characters), to insert at.
    pub cursor: usize,
    pub move_cursor: Option<usize>,
    /// The draft last written to storage, and when.
    pub draft_saved: Option<(String, f64)>,
    pub loaded_draft: bool,
    pub preview: crate::script_preview::Preview,
    /// Suggestions for the word being typed.
    pub suggest: Option<crate::script_complete::Suggest>,
    /// Take this suggestion (clicked last frame).
    pub accept: Option<usize>,
    /// The script's param names, for suggestions.
    pub param_names: Vec<String>,
    /// The document as it was before our last run.
    pub run_base: Option<crate::document::Document>,
    /// Typing a link to install a script from.
    pub link: Option<String>,
    pub link_job: Option<crate::script_share::Download>,
    pub link_error: Option<String>,
}

/// The script being edited.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Draft {
    /// The file name without `.rhai`.
    pub name: String,
    /// Where it's saved; none until it is.
    pub path: Option<PathBuf>,
    pub text: String,
    /// The text as last saved or opened, to tell whether it's changed.
    pub saved: String,
    /// Where a script being installed came from (a link or a file),
    /// until it's saved.
    #[serde(default)]
    pub origin: Option<String>,
}

impl Draft {
    pub fn changed(&self) -> bool {
        self.text != self.saved
    }

    pub(crate) fn new(name: &str, text: &str) -> Self {
        Self {
            name: name.into(),
            path: None,
            text: text.into(),
            saved: text.into(),
            origin: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineKind {
    Printed,
    Note,
    Error,
}

/// Starting points for a new script.
pub const TEMPLATES: [(&str, &str); 5] = [
    (
        "Empty",
        "// name: My script\n// about: What it does\n\nprint(`${sprite.width}×${sprite.height}, ${sprite.layers} layers, ${sprite.frames} frames`);\n",
    ),
    (
        "Change every pixel",
        r#"// name: Lighten
// about: Lightens the current cel, or just the selection
// param: amount number 0..1 = 0.25 ; Amount

for y in 0..sprite.height {
    for x in 0..sprite.width {
        let c = sprite.get(x, y);
        if alpha(c) == 0 || !sprite.selected(x, y) {
            continue;
        }
        sprite.set(x, y, mix(c, rgba(255, 255, 255, alpha(c)), params.amount));
    }
}
"#,
    ),
    (
        "Draw a pattern",
        r#"// name: Stripes
// about: Paints diagonal stripes on a new layer
// param: width int 1..16 = 2 ; Stripe width
// param: ink colour = #3a78d0 ; Colour

sprite.layer = sprite.add_layer("Stripes");
for y in 0..sprite.height {
    for x in 0..sprite.width {
        if ((x + y) / params.width) % 2 == 0 {
            sprite.set(x, y, params.ink);
        }
    }
}
"#,
    ),
    (
        "Make frames",
        r#"// name: Fade out
// about: Adds frames that fade the current cel away
// param: steps int 1..12 = 4 ; Frames

let from = sprite.frame;
let layer = sprite.layer;
for i in 0..params.steps {
    let f = sprite.add_frame();
    let keep = 1.0 - (i + 1).to_float() / (params.steps + 1).to_float();
    for y in 0..sprite.height {
        for x in 0..sprite.width {
            let c = sprite.get(x, y, from, layer);
            if alpha(c) > 0 {
                let a = (alpha(c).to_float() * keep).to_int();
                sprite.set(x, y, rgba(red(c), green(c), blue(c), a), f, layer);
            }
        }
    }
}
"#,
    ),
    (
        "Plugin",
        r#"// name: Palette check
// about: Warns when you save with a big palette
// on: save

let colours = sprite.palette.len();
if colours > 32 {
    print(`The palette has ${colours} colours`);
}
"#,
    ),
];

/// Everything a script can use: (group, how it's written, what to
/// insert, what it does).
pub const API: &[(&str, &str, &str, &str)] = &[
    ("Sprite", "sprite.width, sprite.height", "sprite.width", "The canvas size"),
    ("Sprite", "sprite.frames, sprite.layers", "sprite.frames", "How many frames and layers"),
    ("Sprite", "sprite.frame, sprite.layer", "sprite.frame", "The current frame and layer, from 0; set them to work elsewhere"),
    ("Sprite", "sprite.palette", "sprite.palette", "The palette, an array of colours; set it to change it"),
    ("Sprite", "sprite.has_selection", "sprite.has_selection", "Whether there's a selection"),
    ("Pixels", "sprite.get(x, y)", "sprite.get(x, y)", "A pixel's colour on the current layer and frame"),
    ("Pixels", "sprite.get(x, y, frame, layer)", "sprite.get(x, y, frame, layer)", "A pixel's colour anywhere"),
    ("Pixels", "sprite.set(x, y, colour)", "sprite.set(x, y, colour);", "Paint a pixel on the current layer and frame"),
    ("Pixels", "sprite.set(x, y, colour, frame, layer)", "sprite.set(x, y, colour, frame, layer);", "Paint a pixel anywhere"),
    ("Pixels", "sprite.pixel(x, y)", "sprite.pixel(x, y)", "The colour you see: the visible layers blended"),
    ("Pixels", "sprite.fill(colour)", "sprite.fill(colour);", "Fill the current cel"),
    ("Pixels", "sprite.selected(x, y)", "sprite.selected(x, y)", "Whether a pixel is selected (always, with no selection)"),
    ("Drawing", "sprite.line(x0, y0, x1, y1, colour)", "sprite.line(0, 0, 7, 7, colour);", "A line, on the current layer and frame"),
    ("Drawing", "sprite.rect(x, y, w, h, colour)", "sprite.rect(0, 0, 8, 8, colour);", "A box's outline"),
    ("Drawing", "sprite.fill_rect(x, y, w, h, colour)", "sprite.fill_rect(0, 0, 8, 8, colour);", "A filled box"),
    ("Drawing", "sprite.ellipse(x, y, w, h, colour)", "sprite.ellipse(0, 0, 8, 8, colour);", "An ellipse's outline, in the box"),
    ("Drawing", "sprite.fill_ellipse(x, y, w, h, colour)", "sprite.fill_ellipse(0, 0, 8, 8, colour);", "A filled ellipse"),
    ("Drawing", "sprite.flood(x, y, colour)", "sprite.flood(x, y, colour);", "Fill the area of one colour around a pixel, like the fill tool"),
    ("Drawing", "sprite.blend(x, y, colour)", "sprite.blend(x, y, colour);", "Lay a see-through colour over a pixel, as the pencil does (set replaces it)"),
    ("Drawing", "sprite.blend_rect(x, y, w, h, colour)", "sprite.blend_rect(0, 0, 8, 8, rgba(0, 0, 0, 128));", "Lay a see-through colour over a box"),
    ("Text", "sprite.text(x, y, text, colour)", "sprite.text(0, 0, \"Hello\", colour);", "Text in the built-in 5×7 font, top-left at x, y"),
    ("Text", "sprite.text(x, y, text, colour, #{size, font, align, spacing, line_spacing})", "sprite.text(x, 0, \"Hello\", colour, #{size: 2, align: \"centre\"});", "Text with options: size 1–64, font \"plain\" or \"tiny\", align left, centre or right of x"),
    ("Text", "sprite.measure(text), sprite.measure(text, options)", "sprite.measure(\"Hello\").w", "How big text comes out, #{w, h}"),
    ("Selection", "sprite.selection", "sprite.selection", "The selection's box, #{x, y, w, h}, or () with none"),
    ("Selection", "sprite.select(x, y, w, h)", "sprite.select(0, 0, 8, 8);", "Select a box (it stays selected after the script)"),
    ("Selection", "sprite.select_all(), sprite.deselect()", "sprite.deselect();", "Select everything, or nothing"),
    ("Layers and frames", "sprite.copy_cel(from_frame, from_layer, to_frame, to_layer)", "sprite.copy_cel(0, sprite.layer, 1, sprite.layer);", "Copy a cel's pixels to another"),
    ("Layers and frames", "sprite.delete_frame(frame)", "sprite.delete_frame(frame);", "Delete a frame (not the only one)"),
    ("Layers and frames", "sprite.visible(layer), sprite.set_visible(layer, on)", "sprite.set_visible(layer, true);", "Whether a layer shows"),
    ("Layers and frames", "sprite.opacity(layer), sprite.set_opacity(layer, 0–255)", "sprite.set_opacity(layer, 255);", "A layer's opacity"),
    ("Layers and frames", "sprite.add_layer(name)", "sprite.add_layer(\"Layer\")", "Add a layer on top; gives its number"),
    ("Layers and frames", "sprite.add_frame()", "sprite.add_frame()", "Add an empty frame at the end; gives its number"),
    ("Layers and frames", "sprite.duration(frame)", "sprite.duration(frame)", "How long a frame shows, in ms"),
    ("Layers and frames", "sprite.set_duration(frame, ms)", "sprite.set_duration(frame, 100);", "Set how long a frame shows"),
    ("Layers and frames", "sprite.layer_name(layer)", "sprite.layer_name(layer)", "A layer's name"),
    ("Layers and frames", "sprite.is_group(layer)", "sprite.is_group(layer)", "Whether a layer is a group"),
    ("Layers and frames", "sprite.rename_layer(layer, name)", "sprite.rename_layer(layer, \"Name\");", "Rename a layer"),
    ("Tags and slices", "sprite.tags", "sprite.tags", "The tags, as #{name, from, to}"),
    ("Tags and slices", "sprite.add_tag(name, from, to)", "sprite.add_tag(\"walk\", 0, 3);", "Tag frames from…to; gives its number"),
    ("Tags and slices", "sprite.slices", "sprite.slices", "The slices, as #{name, x, y, w, h}"),
    ("Tags and slices", "sprite.add_slice(name, x, y, w, h)", "sprite.add_slice(\"hitbox\", 0, 0, 8, 8);", "Add a slice; gives its number"),
    ("Tilemaps", "sprite.is_tilemap(layer)", "sprite.is_tilemap(sprite.layer)", "Whether a layer is a tilemap"),
    ("Tilemaps", "sprite.tile_width, sprite.tile_height, sprite.tile_count", "sprite.tile_width", "On a tilemap layer: its tile size, and how many tiles its tileset has (0 is the empty one)"),
    ("Tilemaps", "sprite.tile(col, row)", "sprite.tile(col, row)", "The tile a cell shows, or -1"),
    ("Tilemaps", "sprite.set_tile(col, row, tile)", "sprite.set_tile(col, row, 1);", "Show a tile in a cell"),
    ("Colours", "rgb(r, g, b)", "rgb(255, 255, 255)", "An opaque colour, each 0–255"),
    ("Colours", "rgba(r, g, b, a)", "rgba(255, 255, 255, 255)", "A colour with transparency"),
    ("Colours", "colour(\"#rrggbb\")", "colour(\"#ff8800\")", "A colour from hex"),
    ("Colours", "red(c), green(c), blue(c), alpha(c)", "alpha(c)", "One channel, 0–255"),
    ("Colours", "hex(c)", "hex(c)", "\"#rrggbbaa\", for printing"),
    ("Colours", "mix(a, b, t)", "mix(a, b, 0.5)", "t of the way from a to b (0.0–1.0)"),
    ("Colours", "CLEAR", "CLEAR", "Transparent"),
    ("Script", "params.name", "params.", "A param's value (see // param: lines)"),
    ("Script", "event", "event", "The event a plugin is running for, or \"\""),
    ("Script", "print(value)", "print();", "Show something in the console"),
    ("Rhai", "Every pixel", "for y in 0..sprite.height {\n    for x in 0..sprite.width {\n        let c = sprite.get(x, y);\n    }\n}\n", "Loop over the canvas"),
    ("Rhai", "Every frame", "for f in 0..sprite.frames {\n    sprite.frame = f;\n}\n", "Loop over the frames"),
    ("Rhai", "let name = value;", "let v = 0;", "A variable"),
    ("Rhai", "if test { … } else { … }", "if true {\n} else {\n}\n", "Choose"),
    ("Rhai", "fn name(a) { … }", "fn helper(a) {\n    a\n}\n", "A function (it sees only what you pass it)"),
    ("Header", "// name: …", "// name: ", "The name in the Scripts menu"),
    ("Header", "// about: …", "// about: ", "A line about what it does"),
    ("Header", "// param: name kind = default ; Label", "// param: size int 1..16 = 4 ; Size", "A setting asked for before it runs: int, number, bool, colour, choice or text"),
    ("Header", "// on: event", "// on: save", "Makes it a plugin: open, save, draw, new-frame or new-layer"),
];

/// The kinds of text the highlighter tells apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tok {
    Plain,
    Comment,
    Header,
    Keyword,
    Str,
    Number,
    Api,
}

const KEYWORDS: [&str; 22] = [
    "let", "const", "fn", "if", "else", "while", "loop", "for", "in", "return", "break",
    "continue", "true", "false", "switch", "do", "until", "throw", "try", "catch", "private",
    "this",
];

/// Split `text` into highlighted runs (byte ranges, in order, covering it).
pub fn tokens(text: &str) -> Vec<(std::ops::Range<usize>, Tok)> {
    let b = text.as_bytes();
    let mut out: Vec<(std::ops::Range<usize>, Tok)> = Vec::new();
    let mut push = |r: std::ops::Range<usize>, t: Tok| match out.last_mut() {
        Some((last, lt)) if *lt == t && last.end == r.start => last.end = r.end,
        _ => out.push((r, t)),
    };
    let line_end = |from: usize| text[from..].find('\n').map_or(text.len(), |n| from + n);
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        let start = i;
        if text[i..].starts_with("//") {
            i = line_end(i);
            let line_start = text[..start].rfind('\n').map_or(0, |n| n + 1);
            let at_start = text[line_start..start].trim().is_empty();
            let body = text[start..i].trim_start_matches('/').trim_start();
            let header = at_start
                && ["name:", "about:", "param:", "on:"]
                    .iter()
                    .any(|k| body.starts_with(k));
            push(start..i, if header { Tok::Header } else { Tok::Comment });
        } else if text[i..].starts_with("/*") {
            i = text[i + 2..]
                .find("*/")
                .map_or(text.len(), |n| i + 2 + n + 2);
            push(start..i, Tok::Comment);
        } else if c == b'"' || c == b'`' || c == b'\'' {
            i += 1;
            while i < b.len() && b[i] != c && !(c == b'"' && b[i] == b'\n') {
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            i = (i + 1).min(b.len());
            push(start..i, Tok::Str);
        } else if c.is_ascii_digit() {
            while i < b.len()
                && (b[i].is_ascii_alphanumeric()
                    || b[i] == b'_'
                    || (b[i] == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit)))
            {
                i += 1;
            }
            push(start..i, Tok::Number);
        } else if c.is_ascii_alphabetic() || c == b'_' {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            let word = &text[start..i];
            let t = if KEYWORDS.contains(&word) {
                Tok::Keyword
            } else if ["debug", "len"].contains(&word)
                || crate::script_complete::vocabulary()
                    .iter()
                    .any(|c| c.name == word && c.about != "Rhai")
            {
                Tok::Api
            } else {
                Tok::Plain
            };
            push(start..i, t);
        } else {
            // one character, whole (it may be more than one byte)
            i += text[i..].chars().next().map_or(1, char::len_utf8);
            push(start..i, Tok::Plain);
        }
    }
    out
}

fn colour(t: Tok, dark: bool, plain: Color32) -> Color32 {
    let pick = |d: u32, l: u32| {
        let v = if dark { d } else { l };
        Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
    };
    match t {
        Tok::Plain => plain,
        Tok::Comment => pick(0x7f8794, 0x7a8290),
        Tok::Header => pick(0xd6a85a, 0x9a6510),
        Tok::Keyword => pick(0xc792ea, 0x8a3fc0),
        Tok::Str => pick(0x9ecb7a, 0x3d7a1c),
        Tok::Number => pick(0xf2a65a, 0xb4580f),
        Tok::Api => pick(0x7cc4f0, 0x1d6fae),
    }
}

/// The highlighted text, for the code box.
/// The byte range of line `n` (from 1).
fn line_range(text: &str, n: usize) -> Option<std::ops::Range<usize>> {
    let start = if n == 1 {
        0
    } else {
        text.match_indices('\n').nth(n - 2)?.0 + 1
    };
    let end = text[start..].find('\n').map_or(text.len(), |e| start + e);
    Some(start..end)
}

/// The highlighted text, for the code box, with `marked` (an error's
/// line) tinted.
fn layout(text: &str, dark: bool, plain: Color32, marked: Option<(usize, Color32)>) -> LayoutJob {
    let font = FontId::monospace(13.0);
    let mark = marked.and_then(|(n, c)| Some((line_range(text, n)?, c)));
    let mut job = LayoutJob::default();
    for (r, t) in tokens(text) {
        let mut cuts = vec![r.start, r.end];
        if let Some((m, _)) = &mark {
            cuts.extend([m.start, m.end].into_iter().filter(|c| r.contains(c)));
        }
        cuts.sort_unstable();
        cuts.dedup();
        for w in cuts.windows(2) {
            let mut f = egui::TextFormat::simple(font.clone(), colour(t, dark, plain));
            if let Some((m, c)) = &mark {
                if m.start <= w[0] && w[1] <= m.end {
                    f.background = *c;
                }
            }
            job.append(&text[w[0]..w[1]], 0.0, f);
        }
    }
    job
}

/// A file name from a script's name: lower case, words joined by dashes.
pub fn file_stem(name: &str) -> String {
    let mut s = String::new();
    for c in name.trim().chars() {
        if c.is_alphanumeric() {
            s.extend(c.to_lowercase());
        } else if !s.ends_with('-') && !s.is_empty() {
            s.push('-');
        }
    }
    let s = s.trim_end_matches('-').to_string();
    if s.is_empty() {
        "script".into()
    } else {
        s
    }
}

/// What a click in the editor asks for, done once the window is drawn.
enum Do {
    Run,
    Save,
    SaveAs(String),
    Load(Draft),
    Discard,
    Insert(&'static str),
    OpenFile,
    Link(String),
    Export,
    Copy,
}

impl App {
    pub fn open_script_editor(&mut self, with: Option<Draft>) {
        self.load_script_draft();
        let ed = &mut self.script_editor;
        ed.open = true;
        if let Some(d) = with {
            if ed.doc.changed() && ed.doc != d {
                ed.confirm = Some(d);
            } else {
                self.load_script(d);
            }
        } else if ed.doc == Draft::default() {
            self.load_script(Draft::new("my-script", TEMPLATES[1].1));
        }
    }

    pub(crate) fn load_script(&mut self, d: Draft) {
        let ed = &mut self.script_editor;
        ed.doc = d;
        ed.console.clear();
        ed.error_line = None;
        ed.last_run = None;
        ed.run_base = None;
        ed.naming = None;
        ed.confirm = None;
        ed.cursor = 0;
    }

    fn draft_path(&self) -> Option<PathBuf> {
        self.storage
            .as_ref()
            .map(|s| s.config.join("script-editor.json"))
    }

    /// Bring back what was in the editor last time.
    fn load_script_draft(&mut self) {
        if self.script_editor.loaded_draft {
            return;
        }
        self.script_editor.loaded_draft = true;
        let saved = self
            .draft_path()
            .and_then(|p| crate::platform::read(&p))
            .and_then(|b| serde_json::from_slice::<Draft>(&b).ok());
        if let Some(d) = saved {
            self.script_editor.doc = d;
        }
    }

    /// Keep the script being edited, so quitting doesn't lose it.
    fn keep_script_draft(&mut self, now: f64) {
        let ed = &self.script_editor;
        let due = match &ed.draft_saved {
            Some((text, when)) => *text != ed.doc.text && now - when > 1.0,
            None => ed.doc.changed(),
        };
        if !due {
            return;
        }
        if let (Some(p), Ok(json)) = (self.draft_path(), serde_json::to_vec(&ed.doc)) {
            crate::platform::write(&p, &json).ok();
        }
        self.script_editor.draft_saved = Some((self.script_editor.doc.text.clone(), now));
    }

    /// The param values the editor will run with, in the params' order.
    pub(crate) fn editor_values(&self, info: &ScriptInfo) -> Vec<Value> {
        info.params
            .iter()
            .map(|p| {
                self.script_editor
                    .values
                    .iter()
                    .find(|(n, v)| {
                        *n == p.name
                            && std::mem::discriminant(v) == std::mem::discriminant(&p.default)
                    })
                    .map_or_else(|| p.default.clone(), |(_, v)| v.clone())
            })
            .collect()
    }

    pub(crate) fn editor_info(&self) -> ScriptInfo {
        let d = &self.script_editor.doc;
        ScriptInfo::parse(&d.text, &d.name, ScriptSource::Text(d.text.clone()))
    }

    /// Run what's in the editor on the document.
    pub fn run_editor_script(&mut self) {
        let info = self.editor_info();
        let label = format!("Script: {}", info.name);
        if self.rerun_base().is_some() {
            self.undo();
        }
        self.script_editor.last_run = None;
        let base = self.doc.clone();
        let values = self.editor_values(&info);
        let event = self.script_editor.event.clone();
        let result = self.execute_script(&info, values, &event);
        self.script_editor.run_base = Some(base);
        let ed = &mut self.script_editor;
        ed.console.clear();
        ed.error_line = None;
        match result {
            Ok((changed, log)) => {
                ed.console
                    .extend(log.into_iter().map(|l| (LineKind::Printed, l)));
                let note = if changed {
                    "Changed the sprite: one undo step"
                } else {
                    "Ran, and didn't change anything"
                };
                ed.console.push((LineKind::Note, note.into()));
            }
            Err((error, log)) => {
                ed.console
                    .extend(log.into_iter().map(|l| (LineKind::Printed, l)));
                ed.error_line = script::error_line(&error);
                let unknown = error.starts_with("Function not found");
                ed.console.push((LineKind::Error, error));
                if unknown {
                    ed.console.push((
                        LineKind::Note,
                        "Check the spelling and the arguments, or find it in the Reference".into(),
                    ));
                }
            }
        }
        let (done, _) = self.history.labels();
        let ran = done.last() == Some(&label.as_str());
        let depth = done.len();
        self.script_editor.last_run = ran.then_some((depth, label));
    }

    /// What running again starts from, when it isn't the document as it
    /// is: with Keep each run off and our last run the latest step, the
    /// document from before that run (which running again undoes).
    pub fn rerun_base(&self) -> Option<&crate::document::Document> {
        let ed = &self.script_editor;
        if ed.keep_runs {
            return None;
        }
        let (depth, label) = ed.last_run.as_ref()?;
        let (done, _) = self.history.labels();
        (done.len() == *depth && done.last() == Some(&label.as_str()))
            .then_some(ed.run_base.as_ref())
            .flatten()
    }

    /// Save to the script's file, or ask for a name if it has none.
    pub(crate) fn save_editor_script(&mut self) {
        match self.script_editor.doc.path.clone() {
            Some(p) => self.write_editor_script(p),
            None => {
                let name = self.editor_info().name;
                self.script_editor.naming = Some(file_stem(&name));
            }
        }
    }

    pub(crate) fn save_editor_script_as(&mut self, stem: &str) {
        let Some(dir) = self.scripts_dir() else {
            return;
        };
        let stem = file_stem(stem);
        let path = dir.join(format!("{stem}.rhai"));
        let ed = &mut self.script_editor;
        if ed.doc.path.as_ref() != Some(&path) && crate::platform::read(&path).is_some() {
            ed.console.push((
                LineKind::Error,
                format!("There's already a script called {stem}: choose another name"),
            ));
            return;
        }
        ed.naming = None;
        ed.doc.name = stem;
        self.write_editor_script(path);
    }

    fn write_editor_script(&mut self, path: PathBuf) {
        let text = self.script_editor.doc.text.clone();
        let ed = &mut self.script_editor;
        match crate::platform::write(&path, text.as_bytes()) {
            Ok(()) => {
                ed.doc.saved = text;
                ed.doc.origin = None;
                ed.console
                    .push((LineKind::Note, format!("Saved {}", path.display())));
                ed.doc.path = Some(path);
                // the Scripts menu and plugins see it now
                self.plugins = None;
            }
            Err(e) => ed
                .console
                .push((LineKind::Error, format!("Couldn't save: {e}"))),
        }
    }

    /// Pick a `.rhai` file to open in the editor.
    fn open_script_file(&mut self) {
        if crate::platform::WEB {
            return crate::platform::pick(
                crate::platform::Purpose::ScriptEdit,
                "Rhai script",
                &["rhai"],
            );
        }
        let mut pick = crate::platform::FileDialog::new().add_filter("Rhai script", &["rhai"]);
        if let Some(dir) = self.scripts_dir().filter(|d| d.exists()) {
            pick = pick.set_directory(dir);
        }
        if let Some(path) = pick.pick_file() {
            self.open_script_path(&path);
        }
    }

    /// The editor's window, when it's open.
    pub fn script_editor_window(&mut self, ctx: &egui::Context) {
        self.tick_script_preview(ctx);
        if !self.script_editor.open {
            return;
        }
        self.poll_script_download(ctx);
        self.keep_script_draft(ctx.input(|i| i.time));
        self.script_editor.param_names = self
            .editor_info()
            .params
            .into_iter()
            .map(|p| p.name)
            .collect();
        let code_id = egui::Id::unique("script-code");
        let mut todo = Vec::new();
        if ctx.memory(|m| m.has_focus(code_id)) {
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter)) {
                todo.push(Do::Run);
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S)) {
                todo.push(Do::Save);
            }
        }
        let info = self.editor_info();
        let mut values = self.editor_values(&info);
        if self.script_editor.checked.as_deref() != Some(self.script_editor.doc.text.as_str()) {
            self.script_editor.problems = script::check(&self.script_editor.doc.text);
            self.script_editor.checked = Some(self.script_editor.doc.text.clone());
        }
        let mut yours = Vec::new();
        if let Some(dir) = self.scripts_dir() {
            yours = script::scan(&dir);
        }
        let mut open = true;
        let ed = &mut self.script_editor;
        let title = format!(
            "{}: {}{}",
            tr("Script editor"),
            ed.doc.name,
            if ed.doc.changed() { " •" } else { "" }
        );
        egui::Window::new(title)
            .id(egui::Id::unique("script-editor"))
            .open(&mut open)
            .default_size([780.0, 560.0])
            .pivot(egui::Align2::RIGHT_TOP)
            .default_pos(ctx.content_rect().right_top() + egui::vec2(-12.0, 64.0))
            .min_size([560.0, 320.0])
            .resizable(true)
            .show(ctx, |ui| {
                toolbar(ui, ed, &info, &yours, &mut todo);
                egui::Panel::bottom("script-console")
                    .resizable(true)
                    .default_size(130.0)
                    .min_size(60.0)
                    .show(ui, |ui| console(ui, ed));
                egui::Panel::right("script-side")
                    .resizable(true)
                    .default_size(280.0)
                    .min_size(200.0)
                    .show(ui, |ui| side(ui, ed, &info, &mut values, &mut todo));
                egui::CentralPanel::default().show(ui, |ui| code(ui, ed, code_id));
            });
        self.script_editor.open = open;
        self.script_editor.values = info
            .params
            .iter()
            .map(|p| p.name.clone())
            .zip(values)
            .collect();
        for d in todo {
            match d {
                Do::Run => self.run_editor_script(),
                Do::Save => self.save_editor_script(),
                Do::SaveAs(stem) => self.save_editor_script_as(&stem),
                Do::Load(d) => self.open_script_editor(Some(d)),
                Do::Discard => {
                    if let Some(d) = self.script_editor.confirm.take() {
                        self.load_script(d);
                    }
                }
                Do::Insert(snippet) => {
                    let ed = &mut self.script_editor;
                    let at = ed
                        .doc
                        .text
                        .char_indices()
                        .nth(ed.cursor)
                        .map_or(ed.doc.text.len(), |(i, _)| i);
                    ed.doc.text.insert_str(at, snippet);
                    ed.move_cursor = Some(ed.cursor + snippet.chars().count());
                }
                Do::OpenFile => self.open_script_file(),
                Do::Link(link) => self.install_from_link(&link),
                Do::Export => self.export_editor_script(),
                Do::Copy => {
                    ctx.copy_text(self.script_editor.doc.text.clone());
                    self.notify(tr("Copied the script: paste it anywhere to share it"));
                }
            }
        }
    }
}

fn toolbar(
    ui: &mut Ui,
    ed: &mut ScriptEditor,
    info: &ScriptInfo,
    yours: &[ScriptInfo],
    todo: &mut Vec<Do>,
) {
    ui.horizontal(|ui| {
        ui.menu_button(tr("New"), |ui| {
            for (name, text) in TEMPLATES {
                if ui.button(tr(name)).clicked() {
                    let parsed = ScriptInfo::parse(text, "", ScriptSource::Text(String::new()));
                    todo.push(Do::Load(Draft::new(&file_stem(&parsed.name), text)));
                    ui.close();
                }
            }
        });
        ui.menu_button(tr("Open"), |ui| {
            if yours.is_empty() {
                ui.weak(tr("Scripts you save appear here"));
            }
            for s in yours {
                if ui.button(&s.name).on_hover_text(&s.about).clicked() {
                    if let (ScriptSource::File(p), Ok(text)) = (&s.source, s.text()) {
                        todo.push(Do::Load(Draft {
                            name: p
                                .file_stem()
                                .map_or(s.name.clone(), |n| n.to_string_lossy().into_owned()),
                            path: Some(p.clone()),
                            saved: text.clone(),
                            text,
                            origin: None,
                        }));
                    }
                    ui.close();
                }
            }
            ui.separator();
            ui.menu_button(tr("Examples"), |ui| {
                for s in script::examples() {
                    if ui.button(&s.name).on_hover_text(&s.about).clicked() {
                        if let Ok(text) = s.text() {
                            todo.push(Do::Load(Draft::new(&file_stem(&s.name), &text)));
                        }
                        ui.close();
                    }
                }
            });
            if ui
                .button(tr("Open file…"))
                .on_hover_text(tr("One of yours opens where it is; any other opens as a copy to install"))
                .clicked()
            {
                todo.push(Do::OpenFile);
                ui.close();
            }
            if !crate::platform::WEB
                && ui
                    .button(tr("Install from a link…"))
                    .on_hover_text(tr("A raw link, a GitHub file or a gist"))
                    .clicked()
            {
                ed.link = Some(String::new());
                ed.link_error = None;
                ui.close();
            }
        });
        ui.menu_button(tr("Share"), |ui| {
            if ui
                .button(tr("Copy script"))
                .on_hover_text(tr("Paste it in a chat, an issue or a gist"))
                .clicked()
            {
                todo.push(Do::Copy);
                ui.close();
            }
            if ui.button(tr("Export…")).clicked() {
                todo.push(Do::Export);
                ui.close();
            }
        });
        let save = ui
            .add_enabled(
                ed.doc.changed() || ed.doc.path.is_none(),
                egui::Button::new(tr("Save")),
            )
            .on_hover_text(tr("Ctrl+S"));
        if save.clicked() {
            todo.push(Do::Save);
        }
        if ui.button(tr("Save as…")).clicked() {
            ed.naming = Some(file_stem(&info.name));
        }
        ui.separator();
        let run = ui
            .add(egui::Button::new(RichText::new(tr("Run")).strong()))
            .on_hover_text(tr("Ctrl+Enter: run on the sprite, as one undo step"));
        if run.clicked() {
            todo.push(Do::Run);
        }
        let mut preview = !ed.preview.off;
        let tip = "Show what the script would do on the canvas as you edit it.\nNothing changes until you press Run";
        if ui.checkbox(&mut preview, tr("Preview")).on_hover_text(tip).changed() {
            ed.preview.off = !preview;
        }
        if ed.preview.running() {
            ui.spinner();
        }
        ui.checkbox(&mut ed.keep_runs, tr("Keep each run"))
            .on_hover_text(
                tr("Off: running again undoes the last run first, so you can tweak and rerun.\nOn: each run adds to the last"),
            );
        if !info.events.is_empty() {
            ui.separator();
            ui.label(tr("As if"));
            egui::ComboBox::from_id_salt("script-event")
                .selected_text(if ed.event.is_empty() {
                    "run by hand".to_string()
                } else {
                    ed.event.clone()
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut ed.event, String::new(), tr("run by hand"));
                    for (e, _) in crate::plugins::EVENTS {
                        ui.selectable_value(&mut ed.event, e.to_string(), e);
                    }
                })
                .response
                .on_hover_text(tr("The value of `event` when you run it here"));
        }
    });
    if let Some(name) = &mut ed.naming {
        let mut done = None;
        ui.horizontal(|ui| {
            ui.label(tr("Save as"));
            let r = ui.add(egui::TextEdit::singleline(name).desired_width(200.0));
            ui.label(tr(".rhai"));
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if ui.button(tr("Save")).clicked() || enter {
                done = Some(true);
            }
            if ui.button(tr("Cancel")).clicked() {
                done = Some(false);
            }
            ui.weak(tr("in your scripts folder"));
        });
        match done {
            Some(true) => todo.push(Do::SaveAs(name.clone())),
            Some(false) => ed.naming = None,
            None => {}
        }
    }
    if let Some(link) = &mut ed.link {
        let busy = ed.link_job.is_some();
        let mut done = None;
        ui.horizontal(|ui| {
            ui.label(tr("Link"));
            let r = ui.add_enabled(
                !busy,
                egui::TextEdit::singleline(link)
                    .hint_text(tr("https://gist.github.com/…"))
                    .desired_width(360.0),
            );
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if busy {
                ui.spinner();
            } else if ui.button(tr("Get")).clicked() || (enter && !link.trim().is_empty()) {
                done = Some(true);
            }
            if ui.button(tr("Cancel")).clicked() {
                done = Some(false);
            }
        });
        if let Some(e) = &ed.link_error {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        match done {
            Some(true) => todo.push(Do::Link(link.clone())),
            Some(false) => {
                ed.link = None;
                ed.link_job = None;
                ed.link_error = None;
            }
            None => {}
        }
    }
    if let Some(from) = &ed.doc.origin {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            format!(
                "From {from}. Read it through first: it only runs when you press Run (or Preview). \
                 Save installs it, and a plugin then runs by itself."
            ),
        );
    }
    if let Some(d) = &ed.confirm {
        let name = d.name.clone();
        ui.horizontal(|ui| {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!("{} has unsaved changes. Open {name} anyway?", ed.doc.name),
            );
            if ui.button(tr("Discard changes")).clicked() {
                todo.push(Do::Discard);
            }
            if ui.button(tr("Cancel")).clicked() {
                ed.confirm = None;
            }
        });
    }
    ui.add_space(2.0);
}

fn console(ui: &mut Ui, ed: &ScriptEditor) {
    ui.horizontal(|ui| {
        ui.strong(tr("Console"));
        if ed.problems.is_empty() {
            ui.weak(tr("No problems found"));
        }
    });
    egui::ScrollArea::vertical()
        .id_salt("script-console")
        .stick_to_bottom(true)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let warn = ui.visuals().warn_fg_color;
            let error = ui.visuals().error_fg_color;
            for p in &ed.problems {
                let at = p.line.map_or(String::new(), |l| format!("line {l}: "));
                ui.colored_label(
                    warn,
                    RichText::new(format!("⚠ {at}{}", p.message)).monospace(),
                );
            }
            if let Some(e) = &ed.preview.error {
                ui.colored_label(warn, RichText::new(format!("Preview: {e}")).monospace());
            }
            if ed.console.is_empty() && ed.problems.is_empty() && ed.preview.error.is_none() {
                ui.weak(tr("Run the script to see what it prints here."));
            }
            for (kind, line) in &ed.console {
                let text = RichText::new(line).monospace();
                match kind {
                    LineKind::Printed => ui.label(text),
                    LineKind::Note => ui.weak(text),
                    LineKind::Error => ui.colored_label(error, text),
                };
            }
        });
}

fn side(
    ui: &mut Ui,
    ed: &mut ScriptEditor,
    info: &ScriptInfo,
    values: &mut [Value],
    todo: &mut Vec<Do>,
) {
    egui::ScrollArea::vertical()
        .id_salt("script-side")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.strong(&info.name);
            if !info.about.is_empty() {
                ui.weak(&info.about);
            }
            if !info.events.is_empty() {
                ui.weak(crate::i18n::trf(
                    "Plugin: runs on {events} once saved",
                    &[("events", &(info.events.join(", ")))],
                ));
            }
            ui.add_space(6.0);
            if info.params.is_empty() {
                ui.weak(tr("No params: add a // param: line to ask for settings"));
            } else {
                ui.label(RichText::new(tr("Params")).strong());
                crate::script_params::param_grid(ui, &info.params, values);
                if ui.small_button(tr("Defaults")).clicked() {
                    for (v, p) in values.iter_mut().zip(&info.params) {
                        *v = p.default.clone();
                    }
                }
            }
            ui.add_space(10.0);
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("Reference")).strong());
                ui.add(
                    egui::TextEdit::singleline(&mut ed.search)
                        .hint_text(tr("Find"))
                        .desired_width(f32::INFINITY),
                );
            });
            ui.weak(tr("Click one to insert it"));
            let find = ed.search.to_lowercase();
            let mut group = "";
            for (g, sig, insert, about) in API {
                if !find.is_empty()
                    && !sig.to_lowercase().contains(&find)
                    && !about.to_lowercase().contains(&find)
                {
                    continue;
                }
                if *g != group {
                    group = g;
                    ui.add_space(4.0);
                    ui.label(RichText::new(tr(g)).small().strong());
                }
                let r = ui
                    .add(
                        egui::Button::new(RichText::new(*sig).monospace().size(12.0))
                            .frame(false)
                            .wrap(),
                    )
                    .on_hover_text(*about);
                if r.clicked() {
                    todo.push(Do::Insert(insert));
                }
            }
        });
}

fn code(ui: &mut Ui, ed: &mut ScriptEditor, id: egui::Id) {
    // the suggestion list takes the keys it uses
    if ed.suggest.is_some() && ui.memory(|m| m.has_focus(id)) {
        let take = |k| ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        let s = ed.suggest.as_mut().unwrap();
        if take(Key::ArrowDown) {
            s.selected = (s.selected + 1) % s.items.len();
        }
        if take(Key::ArrowUp) {
            s.selected = (s.selected + s.items.len() - 1) % s.items.len();
        }
        if take(Key::Enter) || take(Key::Tab) {
            ed.accept = Some(s.selected);
        }
        if take(Key::Escape) {
            ed.suggest = None;
        }
    }
    if let Some(i) = ed.accept.take() {
        if let Some(s) = ed.suggest.take() {
            let (text, at) = crate::script_complete::accept(&ed.doc.text, ed.cursor, &s, i);
            ed.doc.text = text;
            ed.cursor = at;
            ed.move_cursor = Some(at);
        }
    }
    // focus asked for this frame arrives next frame: count it as had
    // put the cursor where it's wanted, once the box exists, and keep
    // asking for focus until it's had (a new window's first frame is
    // only for measuring)
    let focusing = ed.move_cursor.is_some();
    if let Some(at) = ed.move_cursor {
        if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id) {
            let c = egui::text::CCursor::new(at);
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::one(c)));
            state.store(ui.ctx(), id);
            if ui.memory(|m| m.has_focus(id)) {
                ed.move_cursor = None;
            }
        }
        ui.memory_mut(|m| m.request_focus(id));
        ui.ctx().request_repaint();
    }
    let dark = ui.visuals().dark_mode;
    let plain = ui.visuals().text_color();
    let lines = ed.doc.text.split('\n').count().max(1);
    let error = ui.visuals().error_fg_color;
    let weak = ui.visuals().weak_text_color();
    let marked = ed.error_line.or_else(|| {
        ed.preview
            .error
            .as_deref()
            .and_then(crate::script::error_line)
    });
    let mark = marked.map(|n| (n, error.gamma_multiply(0.25)));
    // no wrapping: the numbers stay beside their lines, and it scrolls
    let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, _wrap: f32| {
        let mut job = layout(text.as_str(), dark, plain, mark);
        job.wrap.max_width = f32::INFINITY;
        ui.fonts_mut(|f| f.layout_job(job))
    };
    egui::ScrollArea::both()
        .id_salt("script-code")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                // line numbers, the error's in red
                let mut job = LayoutJob::default();
                for n in 1..=lines {
                    let c = if marked == Some(n) { error } else { weak };
                    let end = if n < lines { "\n" } else { "" };
                    job.append(
                        &format!("{n:>3}{end}"),
                        0.0,
                        egui::TextFormat::simple(FontId::monospace(13.0), c),
                    );
                }
                ui.add_space(2.0);
                ui.vertical(|ui| {
                    ui.add_space(2.0);
                    ui.label(job);
                });
                let out = egui::TextEdit::multiline(&mut ed.doc.text)
                    .id(id)
                    .code_editor()
                    .lock_focus(true)
                    .desired_width(f32::INFINITY)
                    .desired_rows(24)
                    .frame(egui::Frame::NONE)
                    .layouter(&mut layouter)
                    .show(ui);
                let before = ed.cursor;
                if let Some(r) = out.cursor_range {
                    ed.cursor = r.primary.index.into();
                }
                if out.response.changed() {
                    ed.error_line = None;
                    ed.suggest =
                        crate::script_complete::suggest(&ed.doc.text, ed.cursor, &ed.param_names);
                } else if ed.cursor != before || !(ui.memory(|m| m.has_focus(id)) || focusing) {
                    ed.suggest = None;
                }
                if let Some(s) = &ed.suggest {
                    let at = egui::text::CCursor::new(ed.cursor);
                    let pos =
                        out.galley_pos + out.galley.pos_from_cursor(at).left_bottom().to_vec2();
                    if let Some(i) = suggestions(ui.ctx(), pos, s) {
                        ed.accept = Some(i);
                        ui.memory_mut(|m| m.request_focus(id));
                    }
                }
            });
        });
}

/// The suggestion list under the cursor; the one clicked, if any.
fn suggestions(
    ctx: &egui::Context,
    pos: egui::Pos2,
    s: &crate::script_complete::Suggest,
) -> Option<usize> {
    let mut picked = None;
    egui::Area::new(egui::Id::unique("script-suggest"))
        .fixed_pos(pos + egui::vec2(0.0, 2.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_max_width(420.0);
                egui::ScrollArea::vertical()
                    .max_height(240.0)
                    .show(ui, |ui| {
                        for (i, c) in s.items.iter().enumerate() {
                            let r = ui
                                .horizontal(|ui| {
                                    let r = ui.selectable_label(
                                        i == s.selected,
                                        RichText::new(&c.label).monospace().size(12.5),
                                    );
                                    ui.weak(RichText::new(&c.about).small());
                                    r
                                })
                                .inner;
                            if i == s.selected {
                                r.scroll_to_me(None);
                            }
                            if r.clicked() {
                                picked = Some(i);
                            }
                        }
                    });
                ui.weak(
                    RichText::new(tr(
                        "Up and Down to choose, Enter or Tab to take, Esc to close",
                    ))
                    .small(),
                );
            });
        });
    ctx.request_repaint();
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<(&str, Tok)> {
        tokens(text)
            .into_iter()
            .map(|(r, t)| (&text[r], t))
            .filter(|(s, _)| !s.trim().is_empty())
            .collect()
    }

    #[test]
    fn highlighting_tells_code_apart() {
        let t = "// name: Hi\nlet c = sprite.get(1, 2); // ok\nprint(\"a // b\");";
        let k = kinds(t);
        assert_eq!(k[0], ("// name: Hi", Tok::Header));
        assert!(k.contains(&("let", Tok::Keyword)));
        assert!(k.contains(&("sprite", Tok::Api)));
        assert!(k.contains(&("get", Tok::Api)));
        assert!(k.contains(&("1", Tok::Number)));
        assert!(k.contains(&("// ok", Tok::Comment)), "{k:?}");
        assert!(
            k.contains(&("\"a // b\"", Tok::Str)),
            "a comment inside a string is string"
        );
        // the runs cover the text exactly, even with wide characters
        let t = "let s = `×${1.5}`; /* é */ x..y";
        let runs = tokens(t);
        assert_eq!(runs.first().unwrap().0.start, 0);
        assert_eq!(runs.last().unwrap().0.end, t.len());
        assert!(runs.windows(2).all(|w| w[0].0.end == w[1].0.start));
        assert!(
            kinds("0..10").contains(&("0", Tok::Number)),
            "ranges aren't decimals"
        );
    }

    #[test]
    fn file_names_from_script_names() {
        assert_eq!(file_stem("Drop shadow!"), "drop-shadow");
        assert_eq!(file_stem("  "), "script");
        assert_eq!(file_stem("Fade out (v2)"), "fade-out-v2");
    }

    #[test]
    fn checking_finds_the_line() {
        let p = script::check("let a = 1;\nlet b = ;\n");
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].line, Some(2));
        assert!(script::check(TEMPLATES[1].1).is_empty());
        let p = script::check("// param: x float\nlet a = 1;");
        assert_eq!(p.len(), 1, "header problems too");
        assert_eq!(
            script::error_line("Function not found: foo (line 7, position 3)"),
            Some(7)
        );
        assert_eq!(script::error_line("no line here"), None);
    }

    #[test]
    fn templates_run() {
        let doc = crate::document::Document::new(8, 8);
        for (name, text) in TEMPLATES {
            assert!(script::check(text).is_empty(), "{name}");
            let vars = script::Vars {
                event: "save".into(),
                ..Default::default()
            };
            if let Err((e, _)) = script::run_with(text, &doc, (0, 0), None, &vars) {
                panic!("{name}: {e}");
            }
        }
    }

    /// Every function and property scripts can use is in the reference.
    #[test]
    fn reference_covers_the_api() {
        let src = [include_str!("script.rs"), include_str!("script_api.rs")].concat();
        let mut names = Vec::new();
        for call in ["register_fn(", "register_get(", "register_set("] {
            for part in src.split(call).skip(1) {
                let part = part.trim_start();
                if let Some(rest) = part.strip_prefix('"') {
                    names.push(rest.split('"').next().unwrap().to_string());
                }
            }
        }
        assert!(names.len() > 20, "{names:?}");
        for n in names {
            assert!(
                API.iter().any(|(_, sig, _, _)| sig.contains(n.as_str())),
                "{n} isn't in the reference"
            );
        }
    }

    #[test]
    fn running_twice_replaces_the_last_run() {
        let mut a = App::with_document(crate::document::Document::new(4, 4));
        a.script_editor.doc = Draft::new("fill", "sprite.fill(rgb(255, 0, 0));");
        a.run_editor_script();
        assert_eq!(a.doc.buffer(0, 0)[0], [255, 0, 0, 255]);
        a.script_editor.doc.text = "sprite.fill(rgb(0, 0, 255));".into();
        a.run_editor_script();
        assert_eq!(
            a.history.labels().0,
            vec!["Script: fill"],
            "one step, not two"
        );
        a.undo();
        assert_eq!(a.doc.buffer(0, 0)[0], [0, 0, 0, 0], "undoes to before both");
        a.script_editor.keep_runs = true;
        a.run_editor_script();
        a.run_editor_script();
        assert_eq!(a.history.labels().0.len(), 2);
    }

    #[test]
    fn errors_show_in_the_console_with_their_line() {
        let mut a = App::with_document(crate::document::Document::new(4, 4));
        a.script_editor.doc = Draft::new("bad", "print(\"hi\");\n\nnope(1);");
        a.run_editor_script();
        let c = &a.script_editor.console;
        assert_eq!(c[0], (LineKind::Printed, "hi".into()));
        assert!(c
            .iter()
            .any(|(k, l)| *k == LineKind::Error && l.contains("nope")));
        assert!(
            c.last().unwrap().1.contains("Reference"),
            "a hint for unknown functions"
        );
        assert_eq!(a.script_editor.error_line, Some(3));
        assert!(!a.history.can_undo());
    }

    #[test]
    fn saving_names_the_file_and_refuses_to_overwrite() {
        let mut a = App::with_document(crate::document::Document::new(4, 4));
        a.storage = Some(crate::settings::temp_storage("script-editor"));
        a.open_script_editor(None);
        assert!(a.script_editor.doc.path.is_none());
        a.save_editor_script();
        assert_eq!(a.script_editor.naming.as_deref(), Some("lighten"));
        a.save_editor_script_as("Lighten");
        let path = a.script_editor.doc.path.clone().expect("saved");
        assert!(path.ends_with("scripts/lighten.rhai"));
        assert!(!a.script_editor.doc.changed());
        assert_eq!(crate::script::scan(path.parent().unwrap()).len(), 1);
        // a new script can't take the same name
        a.load_script(Draft::new("other", "print(1);"));
        a.save_editor_script_as("lighten");
        assert!(a.script_editor.doc.path.is_none());
        assert_eq!(a.script_editor.console.last().unwrap().0, LineKind::Error);
        // unsaved changes are asked about before opening something else
        a.script_editor.doc.text.push_str("\n// edited");
        a.open_script_editor(Some(Draft::new("x", "")));
        assert!(a.script_editor.confirm.is_some());
        assert_eq!(a.script_editor.doc.name, "other");
    }
}
