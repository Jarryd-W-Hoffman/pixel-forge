//! Animation helpers: jobs that are tedious frame by frame.
//!
//! * **Outline across frames**: the Outline command on every frame (or the
//!   selected ones) of a layer at once.
//! * **Smear frame**: a frame between two others where the moving art is
//!   stretched along its path (a smear) or drawn several times along it
//!   (multiples), the classic trick that makes fast moves read.
//! * **Lip sync**: type what a character says, and the mouth layer steps
//!   through the mouth shapes you've drawn, in time.

use eframe::egui::{self, RichText};

use crate::app::App;
use crate::dialogs::Choice;
use crate::document::{Rgba, Tag, TAG_COLOURS};
use crate::i18n::{tr, trf};

// --- outline across frames --------------------------------------------------

/// Which frames a command works on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FrameScope {
    #[default]
    This,
    Selected,
    All,
}

impl FrameScope {
    pub fn label(self) -> &'static str {
        tr(match self {
            Self::This => "This frame",
            Self::Selected => "Selected frames",
            Self::All => "All frames",
        })
    }
}

impl App {
    /// The frames `scope` covers, first to last.
    pub fn scope_frames(&self, scope: FrameScope) -> std::ops::RangeInclusive<usize> {
        match scope {
            FrameScope::This => self.frame..=self.frame,
            FrameScope::Selected => {
                let (a, b) = self.selected_frames();
                a..=b
            }
            FrameScope::All => 0..=self.doc.frames.len() - 1,
        }
    }

    /// Outline the current layer on every frame in `scope`, as one undo
    /// step. Linked cels are outlined once.
    pub fn outline_frames(
        &mut self,
        colour: Rgba,
        place: crate::transform::OutlinePlace,
        shape: crate::transform::OutlineShape,
        scope: FrameScope,
    ) {
        if scope == FrameScope::This {
            return self.outline(colour, place, shape);
        }
        if let Some(why) = self.layer_blocked() {
            return self.notify(why);
        }
        let colour = self.paint_colour(colour);
        let frames = self.scope_frames(scope);
        let layer = self.layer;
        let mask = self.selection.clone();
        self.structural_named(Some(tr("Outline frames")), |d| {
            let (w, h) = (d.width, d.height);
            let mut done = Vec::new();
            for f in frames {
                let image = d.cel(f, layer).image;
                if done.contains(&image) {
                    continue;
                }
                done.push(image);
                let before = d.buffer(f, layer).to_vec();
                let out =
                    crate::transform::outline(&before, w as i32, h as i32, colour, place, shape);
                let buf = d.buffer_mut(f, layer);
                for (i, p) in out.into_iter().enumerate() {
                    let q = ((i as u32 % w) as i32, (i as u32 / w) as i32);
                    if mask.as_ref().is_none_or(|s| s.contains(q)) {
                        buf[i] = p;
                    }
                }
            }
        });
    }
}

// --- smear frames ---------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmearStyle {
    /// The art stretched along its path, the leading edge on top.
    Smear,
    /// Copies of the art spaced along its path.
    Multiples,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SmearOptions {
    pub style: SmearStyle,
    /// Multiples: how many copies.
    pub copies: u8,
    /// How far the art moves to the next frame, in pixels.
    pub dx: i32,
    pub dy: i32,
}

/// Where the art on `px` is centred (its opaque pixels' average), if any.
pub fn centre(px: &[Rgba], w: u32) -> Option<(f32, f32)> {
    let (mut sx, mut sy, mut n) = (0.0, 0.0, 0.0);
    for (i, c) in px.iter().enumerate() {
        if c[3] > 0 {
            sx += (i as u32 % w) as f32;
            sy += (i as u32 / w) as f32;
            n += 1.0;
        }
    }
    (n > 0.0).then(|| (sx / n, sy / n))
}

/// The smear frame's pixels: the art `a` drawn along the move by
/// (`dx`, `dy`). A smear covers the middle half of the way, one copy every
/// pixel, the copy furthest along on top; multiples are `copies` copies
/// evenly between the two frames.
pub fn smear(a: &[Rgba], w: u32, h: u32, o: &SmearOptions) -> Vec<Rgba> {
    let steps: Vec<f32> = match o.style {
        SmearStyle::Smear => {
            let len = (o.dx.abs().max(o.dy.abs()) as f32 * 0.5).ceil().max(1.0) as usize;
            (0..=len)
                .map(|k| 0.25 + 0.5 * k as f32 / len as f32)
                .collect()
        }
        SmearStyle::Multiples => {
            let n = o.copies.max(1) as usize;
            (1..=n).map(|k| k as f32 / (n + 1) as f32).collect()
        }
    };
    let mut out = vec![[0, 0, 0, 0]; a.len()];
    for t in steps {
        let (ox, oy) = (
            (o.dx as f32 * t).round() as i32,
            (o.dy as f32 * t).round() as i32,
        );
        for (i, c) in a.iter().enumerate() {
            if c[3] == 0 {
                continue;
            }
            let (x, y) = ((i as u32 % w) as i32 + ox, (i as u32 / w) as i32 + oy);
            if x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h {
                out[(y as u32 * w + x as u32) as usize] = *c;
            }
        }
    }
    out
}

impl App {
    /// The smear dialog, with the move worked out from the current layer
    /// on this frame and the next. None when there's no next frame or no
    /// art to move.
    pub fn open_smear(&mut self) {
        let (f, l, w) = (self.frame, self.layer, self.doc.width);
        if f + 1 >= self.doc.frames.len() {
            return self.notify(tr(
                "A smear frame goes between this frame and the next: there's no next frame",
            ));
        }
        let (Some(a), Some(b)) = (
            centre(self.doc.buffer(f, l), w),
            centre(self.doc.buffer(f + 1, l), w),
        ) else {
            return self.notify(tr("Needs art on this layer in this frame and the next"));
        };
        self.dialog = Some(crate::files::Dialog::Smear(SmearOptions {
            style: SmearStyle::Smear,
            copies: 3,
            dx: (b.0 - a.0).round() as i32,
            dy: (b.1 - a.1).round() as i32,
        }));
    }

    /// Put a smear frame after the current one, as one undo step. Other
    /// layers hold their pose (linked to this frame's cels); the new frame
    /// lasts half as long.
    pub fn insert_smear(&mut self, o: SmearOptions) {
        let (f, l) = (self.frame, self.layer);
        let (w, h) = (self.doc.width, self.doc.height);
        let px = smear(self.doc.buffer(f, l), w, h, &o);
        self.structural_named(Some(tr("Smear frame")), |d| {
            d.duplicate_frame_linked(f);
            let mut cel = d.new_image(px);
            cel.opacity = d.cel(f, l).opacity;
            d.frames[f + 1].cels[l] = cel;
            d.frames[f + 1].delay_ms = (d.frames[f].delay_ms / 2).max(10);
        });
        self.set_frame(f + 1);
    }
}

pub fn smear_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    o: &mut SmearOptions,
    enter: bool,
    esc: bool,
) -> Choice {
    ui.heading(tr("Smear frame"));
    ui.weak(tr("A frame between this one and the next, where the art on this layer is drawn along its move: fast moves read better."));
    ui.add_space(6.0);
    egui::Grid::new("smear-fields")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            ui.label(tr("Style"));
            ui.horizontal(|ui| {
                ui.selectable_value(&mut o.style, SmearStyle::Smear, tr("Smear"))
                    .on_hover_text(tr("Stretched along the move, the leading edge on top"));
                ui.selectable_value(&mut o.style, SmearStyle::Multiples, tr("Multiples"))
                    .on_hover_text(tr("Several copies along the move"));
            });
            ui.end_row();
            if o.style == SmearStyle::Multiples {
                ui.label(tr("Copies"));
                ui.add(egui::Slider::new(&mut o.copies, 2..=5));
                ui.end_row();
            }
            ui.label(tr("Move"));
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut o.dx).prefix("x ").suffix(" px"));
                ui.add(egui::DragValue::new(&mut o.dy).prefix("y ").suffix(" px"));
            })
            .response
            .on_hover_text(tr(
                "How far the art moves to the next frame: worked out from where it is in each",
            ));
            ui.end_row();
        });
    // a little picture of the result
    let (f, l) = (app.frame, app.layer);
    let (w, h) = (app.doc.width, app.doc.height);
    let px = smear(app.doc.buffer(f, l), w, h, o);
    let scale = (220.0 / w.max(h) as f32).clamp(1.0, 8.0);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(w as f32, h as f32) * scale, egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 0.0, egui::Color32::from_gray(50));
    for (i, c) in px.iter().enumerate() {
        if c[3] > 0 {
            let at = rect.min + egui::vec2((i as u32 % w) as f32, (i as u32 / w) as f32) * scale;
            p.rect_filled(
                egui::Rect::from_min_size(at, egui::Vec2::splat(scale)),
                0.0,
                egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]),
            );
        }
    }
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui.button(RichText::new(tr("Insert")).strong()).clicked() || enter {
            app.insert_smear(*o);
            choice = Choice::Close;
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            choice = Choice::Close;
        }
    });
    choice
}

// --- lip sync -----------------------------------------------------------

/// A mouth shape, after the classic animators' set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mouth {
    Rest,
    /// A and I: open.
    A,
    E,
    O,
    /// U, W, Q: lips pushed forward.
    U,
    /// M, B, P: lips closed.
    Mbp,
    /// F, V: teeth on the lip.
    Fv,
    /// L: tongue up.
    L,
    /// Every other consonant: slightly open.
    Etc,
}

impl Mouth {
    pub const ALL: [Mouth; 9] = [
        Mouth::Rest,
        Mouth::A,
        Mouth::E,
        Mouth::O,
        Mouth::U,
        Mouth::Mbp,
        Mouth::Fv,
        Mouth::L,
        Mouth::Etc,
    ];

    /// Its name, which is also the tag name it's found by.
    pub fn name(self) -> &'static str {
        match self {
            Mouth::Rest => "Rest",
            Mouth::A => "A",
            Mouth::E => "E",
            Mouth::O => "O",
            Mouth::U => "U",
            Mouth::Mbp => "MBP",
            Mouth::Fv => "FV",
            Mouth::L => "L",
            Mouth::Etc => "Etc",
        }
    }

    pub fn hint(self) -> &'static str {
        tr(match self {
            Mouth::Rest => "Closed and relaxed: pauses",
            Mouth::A => "Wide open: a, i",
            Mouth::E => "Open, teeth showing: e, y",
            Mouth::O => "Round: o",
            Mouth::U => "Small and pushed forward: u, w, q",
            Mouth::Mbp => "Lips pressed together: m, b, p",
            Mouth::Fv => "Top teeth on the lower lip: f, v",
            Mouth::L => "Tongue up behind the teeth: l",
            Mouth::Etc => "Slightly open: other consonants",
        })
    }

    /// The shape to use when this one has no frame.
    fn fallback(self) -> Option<Mouth> {
        match self {
            Mouth::Rest => None,
            Mouth::Etc => Some(Mouth::Rest),
            Mouth::Mbp => Some(Mouth::Rest),
            _ => Some(Mouth::Etc),
        }
    }
}

/// What the mouth does for `text`: each shape and how many letters'
/// time it's held. A space is a short rest; punctuation a longer one.
pub fn mouths(text: &str) -> Vec<(Mouth, u32)> {
    let mut out: Vec<(Mouth, u32)> = Vec::new();
    let mut push = |m: Mouth, n: u32| match out.last_mut() {
        Some((last, k)) if *last == m => *k += n,
        _ => out.push((m, n)),
    };
    let lower = text.to_lowercase();
    let chars: Vec<char> = lower.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        // a few pairs that sound like one shape
        let (m, used) = match (c, next) {
            ('o', Some('o')) => (Some(Mouth::U), 2),
            ('e', Some('e')) => (Some(Mouth::E), 2),
            ('t' | 's' | 'c', Some('h')) => (Some(Mouth::Etc), 2),
            ('p', Some('h')) => (Some(Mouth::Fv), 2),
            _ => (
                match c {
                    'a' | 'i' => Some(Mouth::A),
                    'e' | 'y' => Some(Mouth::E),
                    'o' => Some(Mouth::O),
                    'u' | 'w' | 'q' => Some(Mouth::U),
                    'm' | 'b' | 'p' => Some(Mouth::Mbp),
                    'f' | 'v' => Some(Mouth::Fv),
                    'l' => Some(Mouth::L),
                    c if c.is_alphabetic() => Some(Mouth::Etc),
                    ' ' | '\n' | '\t' | '-' => Some(Mouth::Rest),
                    '.' | ',' | '!' | '?' | ';' | ':' => {
                        push(Mouth::Rest, 3);
                        None
                    }
                    _ => None,
                },
                1,
            ),
        };
        if let Some(m) = m {
            push(m, used);
        }
        i += used as usize;
    }
    // end with the mouth closed
    if out.last().is_none_or(|(m, _)| *m != Mouth::Rest) {
        out.push((Mouth::Rest, 2));
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct LipSync {
    pub text: String,
    /// Letters a second: about 12 is ordinary speech.
    pub speed: u32,
    /// The layer with the mouth on it.
    pub layer: usize,
    /// The frame each mouth shape is drawn on (by `Mouth::ALL` order).
    pub frames: [Option<usize>; 9],
    /// The frame whose other layers (the body, the face) are held.
    pub base: usize,
    /// Time the mouth to the sound track's loudness instead of the speed.
    pub use_audio: bool,
    /// With the sound: how often the mouth can change, frames a second.
    pub fps: u32,
}

/// How much a shape matters when several letters share one frame: closed
/// lips and open vowels are what the eye catches.
fn weight(m: Mouth) -> u8 {
    match m {
        Mouth::Mbp => 8,
        Mouth::A => 7,
        Mouth::O => 6,
        Mouth::E => 5,
        Mouth::U => 4,
        Mouth::Fv => 3,
        Mouth::L => 2,
        Mouth::Etc => 1,
        Mouth::Rest => 0,
    }
}

/// Below this level (against the loud parts) the voice is silent.
const QUIET: f32 = 0.15;

/// A mouth shape for each step of a sound's `envelope` (level, zero
/// crossings). With `text`, its shapes are spread over the steps where
/// there's sound, so the words move only while the voice does. Without,
/// the shape follows the loudness: louder is wider, and hissy (many
/// crossings) is teeth.
///
/// ```text
/// letters = one shape per letter of the text (no rests: the sound has them)
/// for each step k:
///     quiet → Rest
///     text  → the strongest shape of the letters this step covers
///             (voiced steps so far / all voiced steps × letters)
///     none  → level < 0.35: Etc, < 0.6: E if hissy else O, louder: A
/// ```
pub fn mouths_from_sound(env: &[(f32, f32)], text: &str) -> Vec<Mouth> {
    let letters: Vec<Mouth> = mouths(text)
        .into_iter()
        .filter(|(m, _)| *m != Mouth::Rest) // the sound's own pauses are the gaps
        .flat_map(|(m, n)| std::iter::repeat_n(m, n as usize))
        .collect();
    let voiced = env.iter().filter(|e| e.0 >= QUIET).count();
    let mut k = 0;
    env.iter()
        .map(|&(level, crossings)| {
            if level < QUIET {
                return Mouth::Rest;
            }
            k += 1;
            if letters.is_empty() {
                return if level < 0.35 {
                    Mouth::Etc
                } else if level < 0.6 {
                    if crossings > 0.12 {
                        Mouth::E
                    } else {
                        Mouth::O
                    }
                } else {
                    Mouth::A
                };
            }
            let n = letters.len();
            let a = (k - 1) * n / voiced;
            let b = (k * n / voiced).max(a + 1).min(n);
            letters[a..b]
                .iter()
                .copied()
                .max_by_key(|m| weight(*m))
                .unwrap_or(Mouth::Etc)
        })
        .collect()
}

impl LipSync {
    /// Mouth frames found from tags named after the shapes ("A", "MBP",
    /// "Rest"…), on the current layer.
    pub fn guess(app: &App) -> LipSync {
        let mut frames = [None; 9];
        for (k, m) in Mouth::ALL.iter().enumerate() {
            frames[k] = app
                .doc
                .tags
                .iter()
                .find(|t| t.name.trim().eq_ignore_ascii_case(m.name()))
                .map(|t| t.from);
        }
        LipSync {
            text: String::new(),
            speed: 12,
            layer: app.layer,
            frames,
            base: app.frame,
            use_audio: app.audio.is_some(),
            fps: 12,
        }
    }

    /// The frame to show for `m`, falling back to similar shapes.
    fn frame_for(&self, m: Mouth) -> Option<usize> {
        let mut m = Some(m);
        while let Some(s) = m {
            let k = Mouth::ALL.iter().position(|x| *x == s).expect("in ALL");
            if let Some(f) = self.frames[k] {
                return Some(f);
            }
            m = s.fallback();
        }
        None
    }

    /// The frames to add: (mouth frame, duration in ms), shapes that come
    /// out the same merged.
    pub fn plan(&self, audio: Option<&crate::audio::Audio>) -> Vec<(Mouth, Option<usize>, u32)> {
        let mut out: Vec<(Mouth, Option<usize>, u32)> = Vec::new();
        if let Some(a) = audio.filter(|_| self.use_audio) {
            let step = 1000 / self.fps.clamp(4, 30);
            let env = a.envelope(step);
            for m in mouths_from_sound(&env, &self.text) {
                let f = self.frame_for(m);
                match out.last_mut() {
                    Some((_, last, ms)) if *last == f => *ms += step,
                    _ => out.push((m, f, step)),
                }
            }
            let rest = self.frame_for(Mouth::Rest);
            if out.last().is_none_or(|p| p.1 != rest) {
                out.push((Mouth::Rest, self.frame_for(Mouth::Rest), step * 2));
            }
            return out;
        }
        let per = 1000 / self.speed.clamp(2, 40);
        for (m, n) in mouths(&self.text) {
            let f = self.frame_for(m);
            match out.last_mut() {
                Some((_, last, ms)) if *last == f => *ms += per * n,
                _ => out.push((m, f, per * n)),
            }
        }
        out
    }
}

impl App {
    pub fn open_lip_sync(&mut self) {
        self.dialog = Some(crate::files::Dialog::LipSync(Box::new(LipSync::guess(
            self,
        ))));
    }

    /// Add the lip sync frames after the last frame, tagged "Lip sync", as
    /// one undo step. Each holds the base frame's cels, except the mouth
    /// layer, which shares the mouth shape's cel: redraw a mouth and every
    /// frame using it changes too.
    pub fn apply_lip_sync(&mut self, o: &LipSync) {
        let sound = o.use_audio && self.audio.is_some();
        let plan = o.plan(self.audio.as_ref());
        if plan.is_empty() || (o.text.trim().is_empty() && !sound) {
            return self.notify(tr("Type what the character says first"));
        }
        let o = o.clone();
        let start = self.doc.frames.len();
        self.structural_named(Some(tr("Lip sync")), |d| {
            let base = d.frames[o.base.min(d.frames.len() - 1)].clone();
            for (_, f, ms) in &plan {
                let mut frame = base.clone();
                if let Some(f) = f {
                    frame.cels[o.layer] = d.frames[*f].cels[o.layer];
                }
                frame.delay_ms = (*ms).clamp(10, 10_000);
                d.frames.push(frame);
            }
            let n = d.tags.len();
            d.tags.push(Tag {
                repeat: 0,
                name: tr("Lip sync").into(),
                from: start,
                to: d.frames.len() - 1,
                direction: Default::default(),
                colour: TAG_COLOURS[n % TAG_COLOURS.len()],
            });
        });
        if let Some(a) = self.audio.as_mut().filter(|_| sound) {
            a.start_frame = start; // the sound plays from the first new frame
        }
        self.set_frame(start);
    }
}

pub fn lip_sync_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    o: &mut LipSync,
    enter: bool,
    esc: bool,
) -> Choice {
    let n = app.doc.frames.len();
    ui.heading(tr("Lip sync"));
    ui.weak(tr("Draw each mouth shape on its own frame (tag them A, E, O, U, MBP, FV, L, Etc and Rest to have them found), then type the line."));
    ui.add_space(6.0);
    ui.label(tr("What they say"));
    ui.add(
        egui::TextEdit::multiline(&mut o.text)
            .desired_rows(2)
            .desired_width(f32::INFINITY)
            .hint_text(tr("Hello there!")),
    );
    egui::Grid::new("lip-fields")
        .num_columns(2)
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            if let Some(a) = &app.audio {
                ui.label(tr("Timing"));
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut o.use_audio, true, tr("From the sound"))
                        .on_hover_text(trf(
                            "The mouth moves while {name} is loud, and rests when it's quiet",
                            &[("name", &a.name)],
                        ));
                    ui.selectable_value(&mut o.use_audio, false, tr("From the speed"))
                        .on_hover_text(tr("Each letter gets the same time"));
                });
                ui.end_row();
            }
            if o.use_audio && app.audio.is_some() {
                ui.label(tr("Frames a second"));
                ui.add(egui::Slider::new(&mut o.fps, 6..=24))
                    .on_hover_text(tr(
                        "How often the mouth can change: 12 looks natural, 24 is busy",
                    ));
            } else {
                ui.label(tr("Speed"));
                ui.add(
                    egui::Slider::new(&mut o.speed, 4..=24).suffix(format!(" {}", tr("letters/s"))),
                );
            }
            ui.end_row();
            ui.label(tr("Mouth layer"));
            egui::ComboBox::from_id_salt("lip-layer")
                .selected_text(
                    app.doc.layers[o.layer.min(app.doc.layers.len() - 1)]
                        .name
                        .clone(),
                )
                .show_ui(ui, |ui| {
                    for (i, l) in app.doc.layers.iter().enumerate() {
                        if !l.group {
                            ui.selectable_value(&mut o.layer, i, &l.name);
                        }
                    }
                });
            ui.end_row();
            ui.label(tr("Body from frame"));
            let mut b = o.base + 1;
            if ui.add(egui::DragValue::new(&mut b).range(1..=n)).changed() {
                o.base = b - 1;
            }
            ui.end_row();
        });
    ui.add_space(4.0);
    ui.label(RichText::new(tr("Mouth shapes")).strong());
    egui::Grid::new("lip-mouths")
        .num_columns(3)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            for (k, m) in Mouth::ALL.iter().enumerate() {
                ui.label(m.name());
                let text = match o.frames[k] {
                    Some(f) => trf("Frame {n}", &[("n", &(f + 1))]),
                    None => tr("None").to_string(),
                };
                egui::ComboBox::from_id_salt(("mouth", k))
                    .selected_text(text)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut o.frames[k], None, tr("None"));
                        for f in 0..n {
                            ui.selectable_value(
                                &mut o.frames[k],
                                Some(f),
                                trf("Frame {n}", &[("n", &(f + 1))]),
                            );
                        }
                    });
                ui.weak(m.hint());
                ui.end_row();
            }
        });
    let sound = o.use_audio && app.audio.is_some();
    let plan = o.plan(app.audio.as_ref());
    if let Some(a) = app.audio.as_ref().filter(|_| sound) {
        ui.add_space(6.0);
        sound_strip(ui, a, &plan);
    }
    if !o.text.trim().is_empty() || sound {
        let names: Vec<&str> = plan.iter().map(|(m, _, _)| m.name()).collect();
        let ms: u32 = plan.iter().map(|(_, _, ms)| ms).sum();
        ui.add_space(4.0);
        ui.label(trf(
            "{n} frames, {s} s: {shapes}",
            &[
                ("n", &plan.len()),
                ("s", &format!("{:.1}", ms as f32 / 1000.0)),
                ("shapes", &names.join(" ")),
            ],
        ));
    }
    if o.frames.iter().all(|f| f.is_none()) {
        ui.colored_label(
            egui::Color32::from_rgb(240, 200, 120),
            tr("Choose a frame for at least the Rest shape"),
        );
    }
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        let ready = (!o.text.trim().is_empty() || sound) && o.frames.iter().any(|f| f.is_some());
        if ui
            .add_enabled(
                ready,
                egui::Button::new(RichText::new(tr("Add frames")).strong()),
            )
            .clicked()
            || (enter && ready && !ui.ctx().egui_wants_keyboard_input())
        {
            app.apply_lip_sync(o);
            choice = Choice::Close;
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            choice = Choice::Close;
        }
    });
    choice
}

/// The sound's waveform with the planned mouth shapes laid along it.
fn sound_strip(ui: &mut egui::Ui, a: &crate::audio::Audio, plan: &[(Mouth, Option<usize>, u32)]) {
    let total: u32 = plan.iter().map(|p| p.2).sum::<u32>().max(1);
    let secs = (total as f32 / 1000.0).max(a.seconds());
    let w = ui.available_width().min(520.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 54.0), egui::Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 3.0, egui::Color32::from_gray(28));
    let wave = egui::Rect::from_min_max(rect.min, egui::pos2(rect.max.x, rect.max.y - 16.0));
    let n = (w / 2.0) as usize;
    for (k, v) in a.peaks(0.0, secs, n).into_iter().enumerate() {
        let x = wave.left() + k as f32 * 2.0 + 1.0;
        let h = v * wave.height() * 0.48;
        p.line_segment(
            [
                egui::pos2(x, wave.center().y - h),
                egui::pos2(x, wave.center().y + h),
            ],
            egui::Stroke::new(1.5, egui::Color32::from_rgb(110, 170, 230)),
        );
    }
    let mut t = 0u32;
    for (m, _, ms) in plan {
        let x0 = rect.left() + t as f32 / 1000.0 / secs * w;
        t += ms;
        let x1 = rect.left() + t as f32 / 1000.0 / secs * w;
        let lane = egui::Rect::from_min_max(
            egui::pos2(x0, rect.max.y - 15.0),
            egui::pos2(x1 - 1.0, rect.max.y - 1.0),
        );
        let tint = if *m == Mouth::Rest {
            55
        } else {
            80 + 14 * weight(*m)
        };
        p.rect_filled(lane, 2.0, egui::Color32::from_rgb(tint, tint / 2 + 40, 60));
        if lane.width() > 14.0 {
            p.text(
                lane.center(),
                egui::Align2::CENTER_CENTER,
                m.name(),
                egui::FontId::proportional(10.0),
                egui::Color32::WHITE,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Document;
    use crate::tools::Tool;
    use crate::transform::{OutlinePlace, OutlineShape};
    use eframe::egui::Modifiers;

    fn dot(a: &mut App, frame: usize, p: (i32, i32), c: Rgba) {
        a.set_frame(frame);
        a.tool = Tool::Pencil;
        a.primary = c;
        a.press(p, false, Modifiers::NONE);
        a.release();
    }

    fn count(a: &App, f: usize, l: usize) -> usize {
        a.doc.buffer(f, l).iter().filter(|c| c[3] > 0).count()
    }

    #[test]
    fn outline_every_frame_is_one_step_and_links_are_done_once() {
        let mut a = App::with_document(Document::new(12, 12));
        a.add_frame();
        a.add_frame();
        a.link_cel(2, 0); // frame 3 shares frame 2's pixels
        dot(&mut a, 0, (3, 3), [255, 0, 0, 255]);
        dot(&mut a, 1, (8, 8), [255, 0, 0, 255]);
        let steps = a.history.labels().0.len();
        a.outline_frames(
            [0, 0, 0, 255],
            OutlinePlace::Outside,
            OutlineShape::Round,
            FrameScope::All,
        );
        assert_eq!(count(&a, 0, 0), 5);
        assert_eq!(count(&a, 1, 0), 5);
        assert_eq!(count(&a, 2, 0), 5, "linked, outlined once (not twice)");
        assert_eq!(a.history.labels().0.len(), steps + 1);
        a.undo();
        assert_eq!(count(&a, 0, 0), 1);
    }

    #[test]
    fn smears_cover_the_move_and_multiples_space_out() {
        let (w, h) = (20, 5);
        let mut a = vec![[0, 0, 0, 0]; (w * h) as usize];
        a[(2 * w + 2) as usize] = [9, 9, 9, 255]; // one pixel at (2, 2)
        let o = SmearOptions {
            style: SmearStyle::Smear,
            copies: 3,
            dx: 16,
            dy: 0,
        };
        let s = smear(&a, w, h, &o);
        let xs: Vec<u32> = (0..w).filter(|&x| s[(2 * w + x) as usize][3] > 0).collect();
        // the middle half of the way: x 6 to 14, unbroken
        assert_eq!(xs, (6..=14).collect::<Vec<_>>());
        let m = smear(
            &a,
            w,
            h,
            &SmearOptions {
                style: SmearStyle::Multiples,
                ..o
            },
        );
        let xs: Vec<u32> = (0..w).filter(|&x| m[(2 * w + x) as usize][3] > 0).collect();
        assert_eq!(xs, vec![6, 10, 14]);
    }

    #[test]
    fn a_smear_frame_goes_between_with_the_rest_held() {
        let mut a = App::with_document(Document::new(24, 8));
        a.add_layer(); // layer 1: the moving ball; layer 0: the ground
        a.add_frame();
        a.set_layer(0);
        dot(&mut a, 0, (0, 7), [0, 255, 0, 255]);
        a.link_cel(1, 0);
        a.set_layer(1);
        dot(&mut a, 0, (2, 3), [255, 0, 0, 255]);
        dot(&mut a, 1, (20, 3), [255, 0, 0, 255]);
        a.set_frame(0);
        a.open_smear();
        let Some(crate::files::Dialog::Smear(o)) = a.dialog.take() else {
            panic!("no dialog")
        };
        assert_eq!((o.dx, o.dy), (18, 0));
        a.insert_smear(o);
        assert_eq!(a.doc.frames.len(), 3);
        assert_eq!(a.frame, 1);
        assert!(count(&a, 1, 1) > 5, "the smear");
        assert!(a.doc.linked_to_previous(1, 0), "the ground holds");
        assert_eq!(a.doc.frames[1].delay_ms, a.doc.frames[0].delay_ms / 2);
        a.undo();
        assert_eq!(a.doc.frames.len(), 2);
    }

    #[test]
    fn text_becomes_mouth_shapes() {
        use Mouth::*;
        let shapes: Vec<Mouth> = mouths("Hi, Bob!").into_iter().map(|(m, _)| m).collect();
        assert_eq!(shapes, vec![Etc, A, Rest, Mbp, O, Mbp, Rest]);
        // pairs, and repeats merge with their time added
        assert_eq!(mouths("moo"), vec![(Mbp, 1), (U, 2), (Rest, 2)]);
        assert_eq!(mouths("phew")[0], (Fv, 2));
        assert_eq!(mouths("").last(), Some(&(Rest, 2)));
    }

    #[test]
    fn lip_sync_adds_tagged_frames_sharing_the_mouths() {
        let mut a = App::with_document(Document::new(8, 8));
        a.add_layer(); // layer 1: the mouth
        for _ in 0..3 {
            a.add_frame();
        }
        // frame 1 the body; mouths on frames 2 (Rest), 3 (A), 4 (MBP)
        for (f, name) in [(1, "Rest"), (2, "A"), (3, "MBP")] {
            a.set_frame(f);
            let i = a.add_tag();
            let mut t = a.doc.tags[i].clone();
            t.name = name.into();
            a.update_tag(i, t);
        }
        a.set_frame(0);
        a.set_layer(1);
        let mut o = LipSync::guess(&a);
        assert_eq!(o.frames[0], Some(1));
        assert_eq!(o.frames[1], Some(2));
        assert_eq!(o.frames[5], Some(3));
        o.text = "Mama".into();
        let plan = o.plan(None);
        // M A M A, then closed: E/Etc fall back to Rest
        let frames: Vec<Option<usize>> = plan.iter().map(|p| p.1).collect();
        assert_eq!(frames, vec![Some(3), Some(2), Some(3), Some(2), Some(1)]);
        a.apply_lip_sync(&o);
        assert_eq!(a.doc.frames.len(), 4 + 5);
        let tag = a.doc.tags.last().unwrap();
        assert_eq!((tag.from, tag.to), (4, 8));
        // the mouth cels are shared with the shapes; the body held from frame 1
        assert_eq!(a.doc.cel(5, 1).image, a.doc.cel(2, 1).image);
        assert_eq!(a.doc.cel(5, 0).image, a.doc.cel(0, 0).image);
        assert_eq!(a.doc.frames[4].delay_ms, 1000 / 12);
    }

    #[test]
    fn the_mouth_moves_only_while_the_voice_does() {
        use Mouth::*;
        let loud = (0.9, 0.05);
        let quiet = (0.0, 0.0);
        // two words, with a pause between
        let env = [loud, loud, quiet, quiet, loud, loud];
        assert_eq!(
            mouths_from_sound(&env, "ma pa"),
            vec![Mbp, A, Rest, Rest, Mbp, A]
        );
        // without words: louder is wider, hissy is teeth
        let env = [(0.2, 0.0), (0.5, 0.3), (0.5, 0.02), (0.9, 0.0), quiet];
        assert_eq!(mouths_from_sound(&env, ""), vec![Etc, E, O, A, Rest]);
    }

    #[test]
    fn lip_sync_to_a_sound_starts_the_sound_on_the_new_frames() {
        let mut a = App::with_document(Document::new(8, 8));
        a.add_frame();
        a.import_audio_bytes(
            "hi.wav",
            &crate::audio::encode_wav(&crate::audio::tests::bursts(8000, 0.25, 0.25, 2), 8000),
        );
        let mut o = LipSync::guess(&a);
        assert!(o.use_audio);
        o.frames[0] = Some(0); // Rest
        o.frames[1] = Some(1); // A: everything else falls back to Rest, Etc → Rest
        o.fps = 12;
        let plan = o.plan(a.audio.as_ref());
        // sound, silence, sound, silence: open, rest, open, rest
        let frames: Vec<Option<usize>> = plan.iter().map(|p| p.1).collect();
        assert_eq!(frames, vec![Some(1), Some(0), Some(1), Some(0)], "{plan:?}");
        a.apply_lip_sync(&o);
        assert_eq!(a.audio.as_ref().unwrap().start_frame, 2);
        let total: u32 = a.doc.frames[2..].iter().map(|f| f.delay_ms).sum();
        assert!((900..=1200).contains(&total), "{total} ms for 1 s of sound");
    }
}
