//! Dev hooks for headless-ish verification and README screenshots.
//!
//! * `PF_DEMO=1` opens a small demo sprite instead of a blank canvas.
//! * `PF_SCENE=name` sets up one of the documentation scenes in [`scene`],
//!   driving the real tools so screenshots show real behaviour.
//! * `PF_SCREENSHOT=out.png` saves the window after a few frames and exits.
//! * `PF_RECORD=out.gif` plays one of the [`RECORDINGS`] scenes a frame at
//!   a time, saves the window at each frame as an animated GIF and exits.
//!
//! `scripts/screenshots.sh` renders every scene into `docs/manual/images/`.

use eframe::egui;

use crate::app::App;
use crate::document::{Direction, Document, Rgba, Tag, TAG_COLOURS};
use crate::files::{Dialog, Pending};
use crate::palette::rgb;
use crate::raster;
use crate::selection::Sel;
use crate::settings::Recovery;
use crate::tools::{Mirror, Tool};

/// Scenes that are also recorded as animated GIFs (`PF_RECORD`).
pub const RECORDINGS: [&str; 8] = [
    "animation",
    "tween",
    "preview",
    "collaborate",
    "brush-dynamics",
    "smear",
    "lip-sync",
    "rig",
];

/// Every documentation scene, in the order the script renders them.
pub const SCENES: [&str; 93] = [
    "hue-shift-dialog",
    "shading-ramps",
    "pose-tool",
    "rig",
    "lip-sync-sound-dialog",
    "lip-sync-sound",
    "smear-dialog",
    "smear",
    "lip-sync-dialog",
    "lip-sync",
    "curve-mirror",
    "brush-dynamics",
    "command-palette",
    "focus-mode",
    "onion-depth",
    "timing-dialog",
    "palette-from-image",
    "palette-check",
    "colour-vision",
    "collaborate",
    "radial",
    "isometric",
    "dither",
    "text",
    "workspace",
    "reduce-dialog",
    "variants-dialog",
    "live-link",
    "german-dialog",
    "interface-size",
    "script-preview",
    "script-complete",
    "script-install",
    "script-editor",
    "script-error",
    "history",
    "light-theme",
    "custom-theme",
    "prefs-look",
    "lighting",
    "normal-map",
    "normal-dialog",
    "script-params",
    "tween",
    "tween-dialog",
    "terrain",
    "drawing-aids",
    "pixel-shape",
    "curves-dialog",
    "ramp-dialog",
    "brush-shapes",
    "more-tools",
    "zoomed-out",
    "brushes",
    "pixel-perfect",
    "fill",
    "shapes",
    "mirror",
    "selection",
    "floating",
    "eyedropper",
    "new-dialog",
    "resize-dialog",
    "unsaved-dialog",
    "recover-dialog",
    "layers",
    "groups",
    "slices",
    "animation",
    "export-dialog",
    "about",
    "tag-dialog",
    "preview",
    "import-sheet",
    "shading",
    "gradient",
    "replace-dialog",
    "edit-colour",
    "lospec-dialog",
    "lasso",
    "magic-wand",
    "rotsprite",
    "transform-dialog",
    "outline",
    "tiled",
    "tabs",
    "preferences",
    "shortcuts",
    "big-canvas",
    "tilemap",
    "tilemap-dialog",
    "script-output",
    "sync",
];

pub fn demo_requested() -> bool {
    std::env::var_os("PF_DEMO").is_some()
        || crate::platform::page_query()
            .split('&')
            .any(|p| p == "demo")
}

/// A 32×32 potion bottle drawn with the raster helpers.
pub fn demo_document() -> Document {
    let mut d = Document::new(32, 32);
    let mut put = |pts: Vec<raster::Point>, hex: u32| {
        for (x, y) in pts {
            if let Some(i) = d.index(x, y) {
                d.buffer_mut(0, 0)[i] = rgb(hex);
            }
        }
    };
    put(raster::ellipse((6, 10), (25, 29), true), 0x1c1c24); // outline
    put(raster::ellipse((7, 11), (24, 28), true), 0x5a2c78); // glass
    put(raster::ellipse((8, 15), (23, 27), true), 0x9a48b0); // liquid
    put(raster::ellipse((10, 18), (19, 26), true), 0xd87ac8); // glow
    put(raster::rect((12, 3), (19, 11), true), 0x1c1c24); // neck outline
    put(raster::rect((13, 4), (18, 11), true), 0x8a8a9c); // neck glass
    put(raster::rect((12, 2), (19, 4), true), 0x7a4a30); // cork
    put(raster::rect((13, 2), (18, 3), true), 0xb07a4a);
    put(raster::line((11, 14), (9, 19)), 0xe2e2ea); // highlight
    put(vec![(10, 21), (12, 13)], 0xffffff);
    d
}

pub fn scene_requested() -> Option<String> {
    let name = std::env::var("PF_SCENE").ok()?;
    if !SCENES.contains(&name.as_str()) {
        eprintln!("unknown scene {name:?}; scenes: {}", SCENES.join(", "));
    }
    Some(name)
}

/// Drag the current tool through `pts` like a user would.
fn gesture(app: &mut App, pts: &[raster::Point]) {
    let m = egui::Modifiers::NONE;
    app.press(pts[0], false, m);
    for p in &pts[1..] {
        app.drag(*p, m);
    }
    app.release();
}

/// A stroke with the right mouse button.
fn gesture_secondary(app: &mut App, pts: &[raster::Point]) {
    let m = egui::Modifiers::NONE;
    app.press(pts[0], true, m);
    for p in &pts[1..] {
        app.drag(*p, m);
    }
    app.release();
}

fn gesture_with(app: &mut App, pts: &[raster::Point], m: egui::Modifiers) {
    app.press(pts[0], false, m);
    for p in &pts[1..] {
        app.drag(*p, m);
    }
    app.release();
}

/// Put a block of pixels on the current cel, centred on (cx, cy).
fn blit_centred(app: &mut App, (px, w, h): crate::transform::Block, cx: i32, cy: i32) {
    let (dw, dh) = (app.doc.width as i32, app.doc.height as i32);
    let (x0, y0) = (cx - w / 2, cy - h / 2);
    for y in 0..h {
        for x in 0..w {
            let (tx, ty) = (x0 + x, y0 + y);
            let p = px[(y * w + x) as usize];
            if p[3] > 0 && tx >= 0 && ty >= 0 && tx < dw && ty < dh {
                app.doc.buffer_mut(0, 0)[(ty * dw + tx) as usize] = p;
            }
        }
    }
}

/// A 64×48 meadow of 8×8 tiles: grass, a dirt path, a pond and a wall.
fn tile_world() -> Document {
    const MAP: [&str; 6] = [
        "########", "gggpgggg", "gggpggww", "ggppgwww", "gpgggwww", "gpgggggg",
    ];
    let (w, h) = (64u32, 48u32);
    let mut doc = Document::new(w, h);
    let speck = |x: u32, y: u32, salt: u32| (x * 7 + y * 13 + salt).is_multiple_of(11);
    let buf = doc.buffer_mut(0, 0);
    for y in 0..h {
        for x in 0..w {
            let kind = MAP[(y / 8) as usize].as_bytes()[(x / 8) as usize];
            let (tx, ty) = (x % 8, y % 8);
            let c = match kind {
                b'g' if speck(tx, ty, 3) => 0x2f8a3a,
                b'g' => 0x5ac54f,
                b'p' if speck(tx, ty, 5) => 0x7a4f30,
                b'p' => 0xa0704a,
                b'w' if (ty == 2 && tx < 4) || (ty == 6 && tx >= 4) => 0x9cd0f8,
                b'w' => 0x3a78d0,
                // stone wall: bricks with offset rows of mortar
                _ if ty % 4 == 3 || (tx + if ty < 4 { 0 } else { 4 }) % 8 == 0 => 0x5a5a66,
                _ => 0x9a9aa6,
            };
            buf[(y * w + x) as usize] = rgb(c);
        }
    }
    doc
}

/// A 1536×1024 canvas covered in potions, for the zoomed-out view.
fn big_document() -> Document {
    let potion = demo_document();
    let (w, h) = (1536u32, 1024u32);
    let mut doc = Document::new(w, h);
    doc.palette = potion.palette.clone();
    let src = potion.buffer(0, 0);
    let buf = doc.buffer_mut(0, 0);
    for y in 0..h {
        for x in 0..w {
            // potions in a brick pattern, every other row shifted
            let shift = if (y / 40) % 2 == 1 { 20 } else { 0 };
            let (cx, cy) = ((x + shift) % 40, y % 40);
            if cx < 32 && cy < 32 {
                buf[(y * w + x) as usize] = src[(cy * 32 + cx) as usize];
            }
        }
    }
    doc
}

fn use_tool(app: &mut App, tool: Tool, colour: Rgba) {
    app.tool = tool;
    app.primary = colour;
}

/// Points along an arc, sampled finely so the stroke steps one pixel at a
/// time (which is what produces L-corners).
fn arc(cx: f32, cy: f32, r: f32, from: f32, to: f32) -> Vec<raster::Point> {
    let mut pts: Vec<raster::Point> = Vec::new();
    let steps = ((to - from).abs() * r * 4.0) as usize;
    for i in 0..=steps {
        let a = from + (to - from) * i as f32 / steps as f32;
        let p = (
            (cx + r * a.cos()).round() as i32,
            (cy + r * a.sin()).round() as i32,
        );
        if pts.last() != Some(&p) {
            pts.push(p);
        }
    }
    pts
}

/// Insert the orthogonal in-between pixel wherever the path steps
/// diagonally, like a mouse passing through neighbouring pixels does.
fn staircase(pts: &[raster::Point]) -> Vec<raster::Point> {
    let mut out = vec![pts[0]];
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        if a.0 != b.0 && a.1 != b.1 {
            out.push((b.0, a.1));
        }
        out.push(b);
    }
    out
}

/// Split the demo potion into a few layers: a locked background, the
/// potion, sparkles at 70% and a hidden sketch.
fn layered(app: &mut App) {
    app.rename_layer(0, "Potion");
    app.add_layer();
    app.rename_layer(1, "Sparkles");
    use_tool(app, Tool::Pencil, rgb(0xfff2a0));
    for (x, y) in [(4, 5), (26, 7), (25, 25), (6, 23)] {
        gesture(app, &[(x - 1, y), (x + 1, y)]);
        gesture(app, &[(x, y - 1), (x, y + 1)]);
    }
    app.set_opacity(1, 178);
    app.add_layer();
    app.rename_layer(2, "Sketch");
    use_tool(app, Tool::Ellipse, rgb(0xe0543a));
    gesture(app, &[(2, 2), (29, 29)]);
    app.toggle_visible(2);
    app.set_layer(0);
    app.add_layer();
    app.move_layer(false);
    app.rename_layer(0, "Background");
    use_tool(app, Tool::Fill, rgb(0x2a2440));
    gesture(app, &[(0, 0)]);
    app.toggle_locked(0);
    app.set_layer(2);
    app.tool = Tool::Pencil;
}

/// Groups and blend modes: a slime in a "Character" group with a Multiply
/// shading layer, a "Lights" group with a Screen glow, and a folded,
/// hidden "Sketches" group.
fn grouped(app: &mut App) {
    use crate::blend::BlendMode;
    app.rename_layer(0, "Background");
    use_tool(app, Tool::Fill, rgb(0x2a3a5a));
    gesture(app, &[(0, 0)]);
    app.add_layer();
    app.rename_layer(1, "Body");
    app.opts.shape_filled = true;
    use_tool(app, Tool::Ellipse, rgb(0x5cbf4a));
    gesture(app, &[(7, 12), (24, 27)]);
    app.group_layer(); // 1 Character, 2 Body
    app.rename_layer(1, "Character");
    app.set_layer(2);
    app.add_layer(); // 3 Shading
    app.rename_layer(3, "Shading");
    use_tool(app, Tool::Ellipse, rgb(0x8070c0));
    gesture(app, &[(14, 19), (22, 26)]);
    app.set_blend(3, BlendMode::Multiply);
    app.set_layer(1);
    app.new_group(); // 4 Lights
    app.rename_layer(4, "Lights");
    app.add_layer(); // 5 Glow
    app.rename_layer(5, "Glow");
    use_tool(app, Tool::Ellipse, rgb(0x806020));
    gesture(app, &[(4, 6), (17, 19)]);
    app.set_blend(5, BlendMode::Screen);
    app.set_opacity(5, 200);
    app.set_layer(4);
    app.new_group(); // 6 Sketches
    app.rename_layer(6, "Sketches");
    app.add_layer(); // 7
    app.rename_layer(7, "Rough");
    app.toggle_visible(6);
    app.toggle_collapsed(6);
    app.set_layer(3);
    app.tool = Tool::Pencil;
}

/// A UI panel marked as a 9-slice and a little character with a pivot
/// at its feet, the panel's slice picked with the slice tool.
fn sliced(app: &mut App) {
    use crate::slices::{Point, Rect, Slice};
    app.opts.shape_filled = true;
    use_tool(app, Tool::Rect, rgb(0x3a2e5a));
    gesture(app, &[(2, 4), (25, 27)]);
    app.opts.shape_filled = false;
    use_tool(app, Tool::Rect, rgb(0xf6c060));
    gesture(app, &[(2, 4), (25, 27)]);
    use_tool(app, Tool::Rect, rgb(0x8a6a30));
    gesture(app, &[(4, 6), (23, 25)]);
    for (x, y) in [(2, 4), (25, 4), (2, 27), (25, 27)] {
        use_tool(app, Tool::Pencil, rgb(0xfff2a0));
        gesture(app, &[(x, y)]);
    }
    app.opts.shape_filled = true;
    use_tool(app, Tool::Ellipse, rgb(0x5cbf4a));
    gesture(app, &[(32, 14), (43, 26)]);
    use_tool(app, Tool::Pencil, rgb(0x1c1c24));
    gesture(app, &[(35, 18)]);
    gesture(app, &[(40, 18)]);
    let mut panel = Slice::new("panel", Rect::new(2, 4, 24, 24), [0, 0, 255, 255]);
    panel.centre = Some(Rect::new(4, 4, 16, 16));
    let mut hero = Slice::new("slime", Rect::new(31, 12, 14, 16), [224, 84, 58, 255]);
    hero.pivot = Some(Point { x: 6, y: 15 });
    app.doc.slices = vec![panel, hero];
    app.tool = Tool::Slice;
    app.slice = Some(0);
}

/// A ball flying across and back: smear frames between the far poses,
/// a stretched smear going right and multiples coming back. With
/// `finished` false, the smear dialog is open on the first frame.
fn swing(app: &mut App, finished: bool) {
    app.rename_layer(0, "Ground");
    use_tool(app, Tool::Line, rgb(0x5a4a3a));
    gesture(app, &[(0, 19), (47, 19)]);
    app.add_layer();
    app.rename_layer(1, "Ball");
    app.add_frame();
    app.link_cel(1, 0);
    let ball = |app: &mut App, f: usize, x: i32| {
        app.set_frame(f);
        app.set_layer(1);
        app.opts.shape_filled = true;
        use_tool(app, Tool::Ellipse, rgb(0xe0543a));
        gesture(app, &[(x, 8), (x + 6, 14)]);
        use_tool(app, Tool::Pencil, rgb(0xffb0a0));
        gesture(app, &[(x + 2, 10)]);
        app.opts.shape_filled = false;
    };
    ball(app, 0, 3);
    ball(app, 1, 38);
    app.set_delay(400, true);
    app.set_frame(0);
    app.open_smear();
    if !finished {
        app.tool = Tool::Pencil;
        return;
    }
    let Some(Dialog::Smear(o)) = app.dialog.take() else {
        return;
    };
    app.insert_smear(o); // frame 1: the smear; frame 2: the far side
                         // and back again, as multiples
    app.set_frame(2);
    app.duplicate_frame();
    app.set_frame(3);
    app.set_layer(1);
    app.select_all();
    app.delete_selection();
    app.deselect();
    ball(app, 3, 3);
    app.set_frame(2);
    app.open_smear();
    if let Some(Dialog::Smear(mut o)) = app.dialog.take() {
        o.style = crate::anim_helpers::SmearStyle::Multiples;
        o.copies = 3;
        app.insert_smear(o);
    }
    app.set_frame(1);
    app.onion = false; // the smears speak for themselves
    app.tool = Tool::Pencil;
}

/// A made-up voice saying "Hello! Welcome to Pixel Forge.": a buzz for
/// each syllable, louder on the stressed ones, with pauses for the
/// punctuation (16 kHz).
fn voice() -> Vec<f32> {
    let rate = 16000.0;
    // (seconds of sound, loudness, pitch, seconds of pause after)
    let syllables = [
        (0.14, 0.6, 180.0, 0.02),
        (0.22, 0.9, 200.0, 0.30),
        (0.14, 0.7, 190.0, 0.02),
        (0.20, 0.9, 210.0, 0.04),
        (0.10, 0.5, 170.0, 0.10),
        (0.18, 0.8, 200.0, 0.03),
        (0.12, 0.6, 180.0, 0.06),
        (0.24, 0.9, 190.0, 0.35),
    ];
    let mut out = vec![0.0; 1600];
    let mut phase = 0.0f32;
    for (secs, loud, pitch, gap) in syllables {
        let n = (secs * rate) as usize;
        for i in 0..n {
            let t = i as f32 / n as f32;
            let env = (t * std::f32::consts::PI).sin().powf(0.6) * loud;
            phase += pitch / rate;
            let buzz = (phase * std::f32::consts::TAU).sin() * 0.6
                + (phase * 3.0 * std::f32::consts::TAU).sin() * 0.25
                + (phase * 7.0 * std::f32::consts::TAU).sin() * 0.1;
            out.push(buzz * env * 0.8);
        }
        out.extend(std::iter::repeat_n(0.0, (gap * rate) as usize));
    }
    out.extend(std::iter::repeat_n(0.0, 3200));
    out
}

/// One mark of a mouth shape: tool, colour, points, filled.
type MouthMark = (Tool, u32, Vec<raster::Point>, bool);

/// A figure waving: the arm is a group with a shoulder joint, holding the
/// upper arm and a forearm group with an elbow joint. Frames 1 and 5 are
/// posed by hand and the rest tweened. With `tool`, the Pose tool is out
/// on the raised frame, showing the joints.
fn waving(app: &mut App, tool: bool) {
    use crate::tools::Tool::{Ellipse, Rect};
    let fill = |app: &mut App, l: usize, tool: Tool, c: u32, pts: &[raster::Point]| {
        app.set_layer(l);
        app.opts.shape_filled = true;
        use_tool(app, tool, rgb(c));
        gesture(app, pts);
    };
    {
        let d = &mut app.doc;
        d.layers[0].name = "Body".into();
        d.add_group(1, 0, "Arm");
        d.add_layer(2, "Upper arm");
        d.layers[2].depth = 1;
        d.add_group(3, 1, "Forearm");
        d.add_layer(4, "Hand");
        d.layers[4].depth = 2;
        d.layers[1].pivot = Some((23, 16));
        d.layers[3].pivot = Some((23, 23));
    }
    let (skin, shirt, trousers, hair) = (0xf0c098, 0x3a7bd5, 0x3b3b55, 0x5a3a22);
    fill(app, 0, Rect, trousers, &[(16, 26), (18, 35)]);
    fill(app, 0, Rect, trousers, &[(20, 26), (22, 35)]);
    fill(app, 0, Rect, shirt, &[(15, 15), (23, 27)]);
    fill(app, 0, Ellipse, skin, &[(15, 5), (23, 14)]);
    fill(app, 0, Rect, hair, &[(15, 4), (23, 7)]);
    fill(app, 0, Rect, 0x222233, &[(17, 9), (17, 10)]);
    fill(app, 0, Rect, 0x222233, &[(21, 9), (21, 10)]);
    fill(app, 2, Rect, 0x1f4a8a, &[(23, 15), (25, 23)]);
    fill(app, 4, Rect, skin, &[(23, 23), (25, 29)]);
    fill(app, 4, Ellipse, skin, &[(22, 29), (26, 32)]);
    app.opts.shape_filled = false;
    for _ in 0..8 {
        app.duplicate_frame();
    }
    let how = crate::transform::Resample::RotSprite;
    let mut cache = crate::rig::UpCache::new();
    app.doc.set_pose(4, 1, (-1350, 0, 0), how, &mut cache);
    app.doc.set_pose(4, 3, (-450, 0, 0), how, &mut cache);
    app.set_delay(90, true);
    app.range = Some((0, 4));
    app.tween_poses(crate::tween::Easing::EaseInOut);
    app.range = Some((4, 8));
    app.tween_poses(crate::tween::Easing::EaseInOut);
    app.doc.remove_frame(8); // the same as frame 1: loop back to it
    app.range = None;
    app.history.clear();
    app.set_frame(if tool { 4 } else { 0 });
    app.set_layer(4);
    app.onion = false;
    app.tool = Tool::Pose;
    app.name = "waving".into();
}

/// Two balls shaded with flat ramps (lightness only, no hue shift), and
/// the Hue-shift shading dialog open on them.
fn flat_balls(app: &mut App) {
    use crate::ramp::{ramp, RampOptions};
    let green = ramp(&RampOptions {
        hue_shift: 0,
        steps: 5,
        ..RampOptions::new(rgb(0x4caf50))
    });
    let red = ramp(&RampOptions {
        hue_shift: 0,
        steps: 5,
        ..RampOptions::new(rgb(0xd84a3a))
    });
    app.opts.shape_filled = true;
    for (ramp, cx) in [(&green, 10), (&red, 29)] {
        // dark rim to a light spot up and to the left
        for (k, c) in ramp.iter().enumerate() {
            let r = 9 - 2 * k as i32;
            let off = k as i32;
            use_tool(app, Tool::Ellipse, *c);
            gesture(
                app,
                &[(cx - r - off, 12 - r - off), (cx + r - off, 12 + r - off)],
            );
        }
    }
    app.opts.shape_filled = false;
    app.tool = Tool::Pencil;
    app.dialog = Some(Dialog::HueShift(crate::ramp::HueShift {
        strength: 50,
        ..Default::default()
    }));
    app.name = "flat balls".into();
}

/// A face with its mouth shapes, each on its own frame, tagged by name.
/// The lip sync dialog is open with a line typed; with `finished`, the
/// line has been added and the face says it.
fn talking_face(app: &mut App, finished: bool) {
    use crate::tools::Tool::{Ellipse, Pencil, Rect};
    let paint = |app: &mut App, tool: Tool, c: u32, pts: &[raster::Point], filled: bool| {
        app.opts.shape_filled = filled;
        use_tool(app, tool, rgb(c));
        gesture(app, pts);
    };
    app.rename_layer(0, "Face");
    paint(app, Ellipse, 0xf2c29b, &[(6, 5), (25, 29)], true);
    paint(app, Ellipse, 0x6b3e26, &[(6, 3), (25, 12)], true);
    paint(app, Rect, 0xf2c29b, &[(9, 10), (22, 14)], true);
    for x in [11, 19] {
        paint(app, Rect, 0x2b2b3a, &[(x, 14), (x + 1, 15)], true);
    }
    paint(app, Rect, 0xe8a07a, &[(15, 17), (16, 18)], true);
    app.add_layer();
    app.rename_layer(1, "Mouth");
    let (dark, lip, teeth, tongue) = (0x4a1e22, 0xb5525a, 0xfafafa, 0xd8707a);
    let shapes: [(&str, Vec<MouthMark>); 9] = [
        ("Rest", vec![(Pencil, lip, vec![(13, 22), (18, 22)], false)]),
        (
            "A",
            vec![
                (Rect, dark, vec![(13, 21), (18, 25)], true),
                (Rect, tongue, vec![(14, 24), (17, 25)], true),
                (Pencil, teeth, vec![(14, 21), (17, 21)], false),
            ],
        ),
        (
            "E",
            vec![
                (Rect, dark, vec![(12, 21), (19, 23)], true),
                (Pencil, teeth, vec![(13, 21), (18, 21)], false),
            ],
        ),
        (
            "O",
            vec![
                (Ellipse, dark, vec![(13, 20), (18, 25)], true),
                (Ellipse, lip, vec![(13, 20), (18, 25)], false),
            ],
        ),
        (
            "U",
            vec![
                (Ellipse, lip, vec![(14, 21), (17, 24)], true),
                (Rect, dark, vec![(15, 22), (16, 23)], true),
            ],
        ),
        ("MBP", vec![(Rect, lip, vec![(13, 22), (18, 23)], true)]),
        (
            "FV",
            vec![
                (Rect, lip, vec![(13, 22), (18, 23)], true),
                (Pencil, teeth, vec![(14, 22), (17, 22)], false),
            ],
        ),
        (
            "L",
            vec![
                (Rect, dark, vec![(13, 21), (18, 24)], true),
                (Rect, tongue, vec![(14, 21), (17, 22)], true),
            ],
        ),
        ("Etc", vec![(Rect, dark, vec![(13, 22), (18, 23)], true)]),
    ];
    for (k, (name, marks)) in shapes.iter().enumerate() {
        let f = k + 1;
        app.add_frame();
        app.link_cel(f, 0);
        app.set_frame(f);
        app.set_layer(1);
        for (tool, c, pts, filled) in marks {
            paint(app, *tool, *c, pts, *filled);
        }
        app.range = None;
        let i = app.add_tag();
        let mut t = app.doc.tags[i].clone();
        t.name = (*name).into();
        t.colour = TAG_COLOURS[k % TAG_COLOURS.len()];
        app.update_tag(i, t);
    }
    // the face at rest on the first frame
    app.set_frame(0);
    app.set_layer(1);
    paint(app, Pencil, lip, &[(13, 22), (18, 22)], false);
    app.opts.shape_filled = false;
    app.set_tool(Pencil);
    app.open_lip_sync();
    if let Some(Dialog::LipSync(o)) = &mut app.dialog {
        o.text = "Hello! Welcome to Pixel Forge.".into();
        o.speed = 10;
    }
    if finished {
        if let Some(Dialog::LipSync(o)) = app.dialog.take() {
            app.apply_lip_sync(&o);
        }
        app.onion = false;
    }
    app.name = "talking face".into();
}

/// A curled leaf drawn with the curve mirror: the midrib is the axis,
/// and half the outline and veins, drawn along one side, make the other
/// half as well.
fn curled_leaf(app: &mut App) {
    // the midrib: a curve from the stalk up to the tip
    let (p0, p1, p2) = ((8.0, 36.0), (10.0, 6.0), (44.0, 6.0));
    let at = |t: f32| {
        let u = 1.0 - t;
        (
            u * u * p0.0 + 2.0 * u * t * p1.0 + t * t * p2.0,
            u * u * p0.1 + 2.0 * u * t * p1.1 + t * t * p2.1,
        )
    };
    let normal = |t: f32| {
        let (a, b) = (at((t - 0.01).max(0.0)), at((t + 0.01).min(1.0)));
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = (dx * dx + dy * dy).sqrt();
        (dy / l, -dx / l) // the outer side of the curl
    };
    let px = |(x, y): (f32, f32)| (x.round() as i32, y.round() as i32);
    let width = |t: f32| 7.0 * (std::f32::consts::PI * t.powf(0.8)).sin();
    let side = |t: f32, k: f32| {
        let (b, n) = (at(t), normal(t));
        px((b.0 + n.0 * width(t) * k, b.1 + n.1 * width(t) * k))
    };
    let ts: Vec<f32> = (0..=80).map(|k| k as f32 / 80.0).collect();
    let midrib: Vec<raster::Point> = ts.iter().map(|&t| px(at(t))).collect();
    app.opts.shape_filled = true;
    use_tool(app, Tool::Rect, rgb(0xf3ead2));
    gesture(app, &[(0, 0), (47, 39)]);
    app.opts.shape_filled = false;
    app.opts.pixel_perfect = true;
    // the stalk and midrib, drawn once
    use_tool(app, Tool::Pencil, rgb(0x2d5a2e));
    gesture(app, &[(6, 39), (8, 36)]);
    gesture(app, &midrib);
    // the midrib is the mirror
    app.draw_axis();
    gesture(app, &midrib);
    // half the outline: both halves appear
    let outline: Vec<raster::Point> = ts.iter().map(|&t| side(t, 1.0)).collect();
    gesture(app, &outline);
    // veins, from the midrib out towards the tip
    use_tool(app, Tool::Pencil, rgb(0x9bd06a));
    for k in 1..7 {
        let t = k as f32 / 8.0;
        let vein: Vec<raster::Point> = (0..=8)
            .map(|s| {
                let f = s as f32 / 8.0;
                let tt = t + 0.07 * f;
                let (b, n) = (at(tt), normal(tt));
                px((
                    b.0 + n.0 * width(tt) * 0.75 * f,
                    b.1 + n.1 * width(tt) * 0.75 * f,
                ))
            })
            .collect();
        gesture(app, &vein);
    }
    use_tool(app, Tool::Pencil, rgb(0x2d5a2e));
    app.toast = None;
    app.name = "curled leaf".into();
}

/// One stroke of the night garden: the preset and brush it's drawn with,
/// and the path.
struct GardenStroke {
    preset: &'static str,
    colour: u32,
    brush: u32,
    /// The palette range used as the ramp.
    ramp: (usize, usize),
    /// Drawn with the chain-link custom brush.
    chain: bool,
    path: Vec<raster::Point>,
}

/// Every pixel along a path of corner points.
fn along(corners: &[raster::Point]) -> Vec<raster::Point> {
    let mut out = vec![corners[0]];
    for w in corners.windows(2) {
        out.extend(raster::line(w[0], w[1]).into_iter().skip(1));
    }
    out
}

/// The night garden's strokes, in the order they're painted.
fn garden_strokes() -> Vec<GardenStroke> {
    let mut v = vec![GardenStroke {
        preset: "Stars",
        colour: 0xd8c070,
        brush: 3,
        ramp: (2, 5),
        chain: false,
        path: along(&[(4, 4), (60, 6), (8, 12), (58, 13)]),
    }];
    for (x0, x1, top) in [(2, 22, 23), (38, 61, 22), (25, 33, 27)] {
        // zigzag over each bush, top to bottom
        let mut pts = Vec::new();
        for (k, y) in (top..=30).step_by(2).enumerate() {
            let (a, b) = if k % 2 == 0 { (x0, x1) } else { (x1, x0) };
            pts.push((a, y));
            pts.push((b, y));
        }
        v.push(GardenStroke {
            preset: "Foliage",
            colour: 0x3f7f3a,
            brush: 4,
            ramp: (6, 10),
            chain: false,
            path: along(&pts),
        });
    }
    v.push(GardenStroke {
        preset: "Dotted",
        colour: 0xc8b8a0,
        brush: 1,
        ramp: (6, 10),
        chain: false,
        path: along(&[(2, 36), (30, 34), (62, 37)]),
    });
    let curve: Vec<raster::Point> = (0..=48)
        .map(|k| {
            let t = (k as f32 / 48.0) * std::f32::consts::PI;
            (8 + k, 15 + (t.sin() * 6.0) as i32)
        })
        .collect();
    v.push(GardenStroke {
        preset: "Along the stroke",
        colour: 0xa07850,
        brush: 1,
        ramp: (6, 10),
        chain: true,
        path: along(&curve),
    });
    v
}

/// Pick a stroke's brush, preset and colours, as you would in the panel.
fn garden_brush(app: &mut App, s: &GardenStroke) {
    app.opts.dynamics = crate::dynamics::Dynamics::presets()
        .into_iter()
        .find(|(n, _)| *n == s.preset)
        .unwrap()
        .1;
    app.palette_range = Some(s.ramp);
    app.opts.brush = s.brush;
    app.opts.brush_shape = crate::tools::BrushShape::Circle;
    app.opts.custom_brush = s.chain.then(|| {
        let link = [0xa07850u32, 0xc8b8a0, 0xa07850, 0x6b4a2e, 0, 0x6b4a2e];
        crate::tools::CustomBrush {
            w: 3,
            h: 2,
            pixels: link
                .iter()
                .map(|&c| if c == 0 { [0, 0, 0, 0] } else { rgb(c) })
                .collect(),
        }
    });
    use_tool(app, Tool::Pencil, rgb(s.colour));
}

/// The night garden's sky, grass and palette, before any stroke.
fn garden_ground(app: &mut App) {
    app.doc.palette = [
        0x141a33, 0x1f2a4d, // sky
        0x8a7a4a, 0xd8c070, 0xfff0b0, 0xffffff, // stars, dim to bright
        0x1d3b24, 0x2d5a2e, 0x3f7f3a, 0x62a648, 0x9bd06a, // leaves, dark to light
        0x6b4a2e, 0xa07850, 0xc8b8a0, // path and chain
    ]
    .into_iter()
    .map(rgb)
    .collect();
    app.rng = 7;
    app.opts.shape_filled = true;
    for (c, a, b) in [
        (0x141a33, (0, 0), (63, 39)),
        (0x1f2a4d, (0, 16), (63, 39)),
        (0x1d3b24, (0, 30), (63, 39)),
    ] {
        use_tool(app, Tool::Rect, rgb(c));
        gesture(app, &[a, b]);
    }
    app.opts.shape_filled = false;
    app.name = "night garden".into();
}

/// A night garden drawn with brush dynamics: stars scattered across the
/// sky, foliage bushes, a dotted path and a chain hung along a curve. When
/// recording, only the ground: the strokes are painted as it plays.
fn night_garden(app: &mut App) {
    garden_ground(app);
    if std::env::var_os("PF_RECORD").is_some() {
        garden_brush(app, &garden_strokes()[0]);
        return;
    }
    let strokes = garden_strokes();
    for s in &strokes {
        garden_brush(app, s);
        gesture(app, &s.path);
    }
    // the panel shows the foliage brush, ready to paint
    garden_brush(app, &strokes[1]);
}

/// The recording, a picture at a time: (stroke, how far along it, how
/// long the picture shows). A stroke's pictures move a few pixels each;
/// its last one is held a moment.
fn garden_frames() -> Vec<(usize, usize, u32)> {
    const STEP: usize = 4;
    let strokes = garden_strokes();
    let mut out = Vec::new();
    for (i, s) in strokes.iter().enumerate() {
        let n = s.path.len();
        let mut at = 0;
        loop {
            let last = at + 1 >= n;
            let hold = match (last, i + 1 == strokes.len()) {
                (true, true) => 3000,
                (true, false) => 500,
                _ => 50,
            };
            out.push((i, at, hold));
            if last {
                break;
            }
            at = (at + STEP).min(n - 1);
        }
    }
    out
}

thread_local! {
    /// The stroke being painted, kept here between pictures: with no
    /// button really held, the canvas would end it.
    static STROKE: std::cell::RefCell<Option<crate::edit::Gesture>> = const { std::cell::RefCell::new(None) };
    /// Where the recording shows the pointer, as there's no real one.
    static POINTER: std::cell::Cell<Option<raster::Point>> = const { std::cell::Cell::new(None) };
}

/// The pointer a recording has placed on the canvas, if any.
pub fn pointer() -> Option<raster::Point> {
    POINTER.with(|p| p.get())
}

/// Paint the night garden up to picture `k` of the recording.
fn garden_step(app: &mut App, k: usize) {
    let frames = garden_frames();
    let strokes = garden_strokes();
    let (i, at, _) = frames[k];
    let s = &strokes[i];
    let m = egui::Modifiers::NONE;
    let from = if k > 0 && frames[k - 1].0 == i {
        app.gesture = STROKE.with_borrow_mut(|g| g.take());
        frames[k - 1].1 + 1
    } else {
        garden_brush(app, s);
        app.press(s.path[0], false, m);
        1
    };
    for &p in &s.path[from..=at] {
        app.drag(p, m);
    }
    POINTER.with(|c| c.set(Some(s.path[at])));
    if at + 1 == s.path.len() {
        app.release();
    } else {
        STROKE.with_borrow_mut(|g| *g = app.gesture.take());
    }
}

/// An apple tree: red apples among green leaves, the classic pair that
/// people with red-green colour blindness can't tell apart. Its palette
/// is just the colours it uses.
fn apple_tree(app: &mut App) {
    let shapes = |a: &mut App, tool, c: u32, pts: &[raster::Point]| {
        use_tool(a, tool, rgb(c));
        a.opts.shape_filled = true;
        gesture(a, pts);
    };
    shapes(app, Tool::Rect, 0x9fd3ff, &[(0, 0), (31, 23)]);
    shapes(app, Tool::Rect, 0x5c8a3a, &[(0, 20), (31, 23)]);
    shapes(app, Tool::Rect, 0x6b4a2e, &[(14, 13), (17, 20)]);
    shapes(app, Tool::Ellipse, 0x3f8f3a, &[(5, 1), (26, 15)]);
    shapes(app, Tool::Ellipse, 0x5cb04a, &[(8, 2), (20, 10)]);
    for (x, y) in [(9, 9), (14, 5), (20, 8), (17, 12), (23, 11), (11, 12)] {
        shapes(app, Tool::Rect, 0xd8402e, &[(x, y), (x + 1, y + 1)]);
        use_tool(app, Tool::Pencil, rgb(0xff8a70));
        gesture(app, &[(x, y)]);
    }
    app.opts.shape_filled = false;
    app.doc.palette = [
        0x9fd3ff, 0x5c8a3a, 0x6b4a2e, 0x3f8f3a, 0x5cb04a, 0xd8402e, 0xff8a70, 0x2b3a67, 0xf0c070,
        0x1c1c24, 0x22222c,
    ]
    .into_iter()
    .map(rgb)
    .collect();
    app.set_tool(Tool::Pencil);
    app.name = "apple tree".into();
}

/// A six-frame bouncing ball, with a squash where it lands: the ball on
/// its own layer, the ground drawn once and linked through every frame,
/// and tags for the fall, the landing and the rise.
fn bouncing(app: &mut App) {
    app.rename_layer(0, "Ground");
    use_tool(app, Tool::Line, rgb(0x5a4a3a));
    gesture(app, &[(2, 29), (29, 29)]);
    app.add_layer();
    app.rename_layer(1, "Ball");
    let heights = [4, 9, 16, 21, 16, 9];
    for (i, y) in heights.into_iter().enumerate() {
        if i > 0 {
            app.add_frame();
            app.link_cel(i, 0);
        }
        app.set_frame(i);
        app.set_layer(1);
        app.opts.shape_filled = true;
        use_tool(app, Tool::Ellipse, rgb(0xe0543a));
        if y == 21 {
            gesture(app, &[(10, 22), (21, 28)]); // squashed
        } else {
            gesture(app, &[(12, y), (19, y + 7)]);
        }
        use_tool(app, Tool::Pencil, rgb(0xffb0a0));
        gesture(app, &[(14, y.min(23) + 2), (15, y.min(23) + 2)]);
    }
    app.opts.shape_filled = false;
    app.set_delay(90, true);
    app.set_delay(160, false); // hold the landing
    for (name, from, to, colour) in [
        ("Fall", 0, 2, TAG_COLOURS[0]),
        ("Land", 3, 3, TAG_COLOURS[3]),
        ("Rise", 4, 5, TAG_COLOURS[1]),
    ] {
        app.doc.tags.push(Tag {
            repeat: 0,
            name: name.into(),
            from,
            to,
            direction: Direction::Forward,
            colour,
        });
    }
    app.set_frame(2);
    app.tool = Tool::Pencil;
}

/// Two key frames for tweening: a kite low on the left, then high on the
/// right, with its shadow on the ground under it.
fn kites(app: &mut App) {
    let (w, h) = (64u32, 32u32);
    {
        let sky = app.doc.buffer_mut(0, 0);
        for y in 0..h {
            for x in 0..w {
                sky[(y * w + x) as usize] = rgb(if y >= 27 {
                    if (x + y) % 5 == 0 {
                        0x2f8a3a
                    } else {
                        0x5ac54f
                    }
                } else {
                    0x9cd0f8
                });
            }
        }
    }
    app.doc.layers[0].name = "Sky".into();
    app.doc.add_layer(1, "Shadow");
    app.doc.add_layer(2, "Kite");
    app.doc.add_frame(1);
    app.doc.link_to_previous(1, 0);
    let kite = |app: &mut App, f: usize, cx: i32, cy: i32| {
        // a diamond, two-tone, with a tail
        for dy in -4i32..=4 {
            let r = 4 - dy.abs();
            for dx in -r..=r {
                let c = if dx < 0 { 0xe0543a } else { 0xf6c060 };
                let i = app.doc.index(cx + dx, cy + dy).unwrap();
                app.doc.buffer_mut(f, 2)[i] = rgb(c);
            }
        }
        for k in 1..6 {
            if let Some(i) = app.doc.index(cx - k / 2, cy + 4 + k) {
                app.doc.buffer_mut(f, 2)[i] = rgb(if k % 2 == 0 { 0x9a48b0 } else { 0x3a78d0 });
            }
        }
        for dx in -3..=3 {
            let i = app.doc.index(cx + dx, 29).unwrap();
            app.doc.buffer_mut(f, 1)[i] = [0x1c, 0x3c, 0x28, 140];
        }
    };
    kite(app, 0, 8, 15);
    kite(app, 1, 54, 6);
    app.set_delay(80, true);
    app.layer = 2;
    app.name = "kite".into();
}

/// Build the app state for a named documentation scene.
pub fn scene(name: &str) -> App {
    let mut app = match name {
        "shapes" => App::with_document(Document::new(48, 32)),
        "rotsprite" => App::with_document(Document::new(64, 32)),
        "tiled" => App::with_document(Document::new(16, 16)),
        "slices" | "brush-shapes" | "more-tools" => App::with_document(Document::new(48, 32)),
        "drawing-aids" => App::with_document(Document::new(48, 48)),
        "terrain" => App::with_document(Document::new(80, 56)),
        "tween" | "tween-dialog" => App::with_document(Document::new(64, 32)),
        "text" => App::with_document(Document::new(64, 40)),
        "dither" => App::with_document(Document::new(48, 32)),
        "radial" => App::with_document(Document::new(33, 33)),
        "collaborate" => App::with_document(Document::new(40, 28)),
        "brush-dynamics" => App::with_document(Document::new(64, 40)),
        "curve-mirror" => App::with_document(Document::new(48, 40)),
        "smear" | "smear-dialog" => App::with_document(Document::new(48, 20)),
        "rig" | "pose-tool" => App::with_document(Document::new(40, 40)),
        "hue-shift-dialog" => App::with_document(Document::new(40, 24)),
        "lip-sync" | "lip-sync-dialog" | "lip-sync-sound" | "lip-sync-sound-dialog" => {
            App::with_document(Document::new(32, 32))
        }
        "palette-check" | "colour-vision" | "palette-from-image" | "command-palette"
        | "focus-mode" => App::with_document(Document::new(32, 24)),
        "isometric" => App::with_document(Document::new(64, 48)),
        "new-dialog" => App::with_document(Document::new(32, 32)),
        "workspace" | "zoomed-out" | "selection" | "floating" | "eyedropper" | "resize-dialog"
        | "unsaved-dialog" | "recover-dialog" | "layers" | "shading" | "shading-ramps"
        | "gradient" | "replace-dialog" | "edit-colour" | "lospec-dialog" | "lasso"
        | "magic-wand" | "transform-dialog" | "outline" | "tabs" | "curves-dialog"
        | "ramp-dialog" | "pixel-shape" | "variants-dialog" => App::with_document(demo_document()),
        "big-canvas" => App::with_document(big_document()),
        "tilemap" => App::with_document(tile_world()),
        "history" | "light-theme" | "custom-theme" | "prefs-look" | "interface-size"
        | "script-editor" | "script-error" | "script-preview" | "script-complete"
        | "script-install" => App::with_document(demo_document()),
        "tilemap-dialog" | "script-output" | "script-params" | "sync" | "live-link"
        | "lighting" | "normal-map" | "normal-dialog" => App::with_document(demo_document()),
        _ => App::with_document(Document::new(32, 32)),
    };
    match name {
        "layers" => layered(&mut app),
        "groups" => grouped(&mut app),
        "slices" => sliced(&mut app),
        "animation" | "export-dialog" | "german-dialog" | "tag-dialog" | "preview"
        | "import-sheet" | "onion-depth" | "timing-dialog" => bouncing(&mut app),
        "palette-check" | "colour-vision" | "palette-from-image" | "command-palette"
        | "focus-mode" => apple_tree(&mut app),
        "tween" | "tween-dialog" => kites(&mut app),
        "brush-dynamics" => night_garden(&mut app),
        "curve-mirror" => curled_leaf(&mut app),
        "smear" | "smear-dialog" => swing(&mut app, name == "smear"),
        "rig" | "pose-tool" => waving(&mut app, name == "pose-tool"),
        "hue-shift-dialog" => flat_balls(&mut app),
        "lip-sync" | "lip-sync-dialog" => talking_face(&mut app, name == "lip-sync"),
        "lip-sync-sound" | "lip-sync-sound-dialog" => {
            app.import_audio_bytes("hello.wav", &crate::audio::encode_wav(&voice(), 16000));
            app.toast = None;
            talking_face(&mut app, name == "lip-sync-sound");
        }
        _ => {}
    }
    match name {
        "onion-depth" => {
            // three frames of ghosts either side of the landing
            app.set_frame(3);
            app.onion_depth = (3, 0);
            app.dirty = true;
        }
        "timing-dialog" => {
            // the fall speeds up: long frames at the top, short near the ground
            app.set_frame(0);
            app.dialog = Some(Dialog::Timing(crate::timing::TimingOptions {
                from: 0,
                to: 3,
                start_ms: 180,
                end_ms: 50,
                easing: crate::tween::Easing::EaseIn,
            }));
        }
        "palette-from-image" => {
            // a sunset picture made here: sky bands, a sun, the sea
            let (w, h) = (320u32, 200u32);
            let mut rgba = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                for x in 0..w {
                    let t = y as f32 / h as f32;
                    let sun =
                        ((x as f32 - 200.0).powi(2) + (y as f32 - 110.0).powi(2)).sqrt() < 34.0;
                    let px = if sun {
                        [255, 214, 120]
                    } else if y > 120 {
                        let d = (y - 120) as f32 / 80.0;
                        [
                            (40.0 - 20.0 * d) as u8,
                            (60.0 - 20.0 * d) as u8,
                            (120.0 - 40.0 * d) as u8,
                        ]
                    } else {
                        [
                            (250.0 - 120.0 * t) as u8,
                            (120.0 - 60.0 * t) as u8,
                            (90.0 + 80.0 * t) as u8,
                        ]
                    };
                    rgba.extend([px[0], px[1], px[2], 255]);
                }
            }
            let counts = crate::palette_tools::colour_counts(&rgba, w, h);
            let mut d = crate::palette_tools::FromImage::new("sunset".into(), counts);
            d.n = 12;
            d.colours = crate::variants::best_colours(&d.counts, 12);
            app.dialog = Some(Dialog::PaletteFromImage(Box::new(d)));
        }
        "palette-check" => {
            app.dialog = Some(Dialog::PaletteCheck(0.05));
        }
        "command-palette" => {
            // a few pinned commands, and "pal" typed
            app.settings.quick_bar = [
                "action.tool.pencil",
                "menu.outline",
                "menu.palette-check",
                "vision.greyscale",
                "action.focus-mode",
            ]
            .map(String::from)
            .to_vec();
            app.settings.recent_commands = vec!["menu.palette-check".into()];
            app.palette = Some(crate::commands::Palette {
                query: "pal".into(),
                at: 0,
                focus: true,
            });
        }
        "focus-mode" => {
            app.focus = true;
            app.view.fit_pending = true;
        }
        "colour-vision" => {
            app.vision = crate::palette_tools::Vision::Deuteranopia;
            app.dirty = true;
        }
        "collaborate" => {
            // a real session over localhost: Alex hosts; Sam, Jo and Priya join and paint
            let shapes = |a: &mut App, tool, c, pts: &[raster::Point]| {
                use_tool(a, tool, rgb(c));
                a.opts.shape_filled = true;
                gesture(a, pts);
            };
            shapes(&mut app, Tool::Rect, 0x2b3a67, &[(0, 0), (39, 27)]);
            shapes(&mut app, Tool::Rect, 0x3f7d3a, &[(0, 21), (39, 27)]);
            shapes(&mut app, Tool::Rect, 0xd9a066, &[(6, 12), (19, 21)]);
            app.settings.collab_name = "Alex".into();
            // any free port (tests build scenes side by side); 47120 is shown
            app.collab.port = 0;
            app.host_session_with("K7PX4M".into());
            app.collab.lan = Some("192.168.1.20".into());
            app.collab.port = crate::collab::PORT;
            let port = app.collab.net.as_ref().unwrap().port;
            // one at a time, so they're always listed (and coloured) in this order
            for name in ["Sam", "Jo", "Priya"] {
                let mut g = App::with_document(Document::new(1, 1));
                g.settings.collab_name = name.into();
                g.collab.address = format!("127.0.0.1:{port}");
                g.collab.code = "K7PX4M".into();
                g.join_session();
                GUESTS.with_borrow_mut(|gs| gs.push(g));
                collab_settle(&mut app);
            }
            app.set_tool(Tool::Pencil);
            app.collab.open = true;
            app.name = "village".into();
            if std::env::var_os("PF_RECORD").is_none() {
                // the screenshot: the whole script, played out, then a
                // word or two and Priya selecting the door
                for k in 0..collab_frames().len() {
                    collab_step(&mut app, k);
                }
                GUESTS.with_borrow_mut(|gs| {
                    gs[0].send_chat("moon's up");
                    gs[2].send_chat("door + window done, shall I add a path?");
                    gs[2].set_tool(Tool::Select);
                    gs[2].selection = Some(crate::selection::Sel::rect(10, 15, 5, 7));
                });
                collab_settle(&mut app);
                app.send_chat("yes please!");
                collab_settle(&mut app);
                app.toast = None;
            }
        }
        "radial" => {
            // a snowflake: a few strokes, copied round eight kaleidoscope spokes
            use_tool(&mut app, Tool::Pencil, rgb(0x9fd3ff));
            app.opts.mirror = Mirror::Radial;
            app.opts.spokes = 8;
            app.opts.kaleidoscope = true;
            gesture(&mut app, &[(16, 15), (16, 3)]);
            gesture(&mut app, &[(16, 8), (13, 5)]);
            gesture(&mut app, &[(16, 11), (19, 8)]);
            app.primary = rgb(0xffffff);
            gesture(&mut app, &[(16, 2), (16, 1)]);
            gesture(&mut app, &[(14, 12), (12, 13)]);
            app.primary = rgb(0x3a78d0);
            gesture(&mut app, &[(16, 16), (16, 16)]);
            app.primary = rgb(0x9fd3ff);
            app.name = "snowflake".into();
        }
        "isometric" => {
            // an isometric grid and a cube drawn with Shift-snapped 2:1 lines
            app.show_custom_grid = true;
            app.doc.aids.grid = crate::aids::Grid {
                x: 0,
                y: 0,
                w: 16,
                h: 8,
            };
            app.doc.aids.iso = true;
            app.opts.iso_lines = true;
            app.set_tool(Tool::Line);
            let shift = egui::Modifiers::SHIFT;
            let top = rgb(0xf0c070);
            let left = rgb(0xb07a48);
            let right = rgb(0x6b4a2e);
            app.primary = top;
            // top face: a diamond 32 wide, 16 tall, centred at (32, 16)
            for (a, b) in [
                ((16, 16), (32, 8)),
                ((32, 8), (48, 16)),
                ((48, 16), (32, 24)),
                ((32, 24), (16, 16)),
            ] {
                gesture_with(&mut app, &[a, b], shift);
            }
            app.primary = left;
            gesture_with(&mut app, &[(16, 16), (16, 32)], shift);
            gesture_with(&mut app, &[(16, 32), (32, 40)], shift);
            gesture_with(&mut app, &[(32, 24), (32, 40)], shift);
            app.primary = right;
            gesture_with(&mut app, &[(48, 16), (48, 32)], shift);
            gesture_with(&mut app, &[(48, 32), (32, 40)], shift);
            // fill the faces
            app.set_tool(Tool::Fill);
            for (p, c) in [((32, 16), top), ((24, 28), left), ((40, 28), right)] {
                app.primary = c;
                gesture(&mut app, &[p]);
            }
            app.set_tool(Tool::Line);
            app.primary = top;
            app.name = "crate".into();
        }
        "dither" => {
            // three bands, each a filled rectangle with the Dither ink
            use crate::dither::{Dither, Pattern};
            app.opts.ink = crate::tools::Ink::Dither;
            app.opts.shape_filled = true;
            app.set_tool(Tool::Rect);
            for (y0, y1, pattern, level, a, b) in [
                (0, 11, Pattern::Ordered, 4, 0x9fd3ff, 0x3a78d0),
                (12, 21, Pattern::Ordered, 8, 0x5fb04a, 0x2e6b2e),
                (22, 31, Pattern::Diagonal, 3, 0x6b4a2e, 0xb07a48),
            ] {
                app.opts.pattern = Dither { pattern, level };
                app.primary = rgb(a);
                app.secondary = rgb(b);
                gesture(&mut app, &[(0, y0), (47, y1)]);
            }
            // a cloud of dots over the sky, keeping the sky between
            app.opts.pattern = Dither {
                pattern: Pattern::Ordered,
                level: 12,
            };
            app.primary = rgb(0xffffff);
            app.secondary = [0, 0, 0, 0];
            app.opts.shape_filled = true;
            app.set_tool(Tool::Ellipse);
            gesture(&mut app, &[(8, 2), (24, 8)]);
            app.set_tool(Tool::Pencil);
            app.opts.pattern = Dither::default();
            app.primary = rgb(0x9fd3ff);
            app.secondary = rgb(0x3a78d0);
            app.name = "hills".into();
        }
        "text" => {
            // a sign: a wooden board, then text typed on it
            let w = app.doc.width as i32;
            let px = app.doc.buffer_mut(0, 0);
            for y in 6..30 {
                for x in 4..60 {
                    let edge = y == 6 || y == 29 || x == 4 || x == 59;
                    px[(y * w + x) as usize] = if edge { rgb(0x5a3a22) } else { rgb(0xb07a48) };
                }
            }
            for y in 30..40 {
                for x in [20, 21, 42, 43] {
                    px[(y * w + x) as usize] = rgb(0x5a3a22);
                }
            }
            app.add_layer();
            app.doc.layers[1].name = "Text".into();
            app.set_tool(Tool::Text);
            app.name = "sign".into();
            app.text.opts.align = crate::text::Align::Centre;
            app.primary = rgb(0xfff4d6);
            app.press_text((10, 9));
            if let Some(d) = &mut app.text_draft {
                d.text = "Pixel\nForge".into();
                d.screen = Some(egui::pos2(812.0, 160.0));
            }
            app.reset_text();
        }
        "zoomed-out" => {
            app.view.zoom = 4.0;
            app.view.fit_pending = false;
        }
        "brushes" => {
            use_tool(&mut app, Tool::Pencil, rgb(0x3a78d0));
            for (size, y) in [(1u32, 4), (2, 10), (3, 17), (4, 25)] {
                app.opts.brush = size;
                gesture(&mut app, &[(4, y), (11, y + 2), (19, y - 1), (27, y + 1)]);
            }
            app.opts.brush = 3;
        }
        "brush-shapes" => {
            use crate::tools::{BrushShape, Ink};
            // circle and calligraphy strokes
            app.set_tool(Tool::Pencil);
            app.primary = rgb(0x3a78d0);
            app.opts.brush = 5;
            app.opts.brush_shape = BrushShape::Circle;
            gesture(&mut app, &[(5, 6), (14, 9), (22, 5)]);
            app.primary = rgb(0xe0543a);
            app.opts.brush = 5;
            app.opts.brush_shape = BrushShape::Line;
            app.opts.brush_angle = 45;
            app.opts.pixel_perfect = false;
            gesture(&mut app, &[(4, 29), (10, 19), (16, 29), (22, 19)]);
            app.opts.pixel_perfect = true;
            // a little heart, made into a brush and stamped along a row
            let heart = [".#.#.", "#####", "#####", ".###.", "..#.."];
            for (y, row) in heart.iter().enumerate() {
                for (x, ch) in row.chars().enumerate() {
                    if ch == '#' {
                        let i = app.doc.index(40 + x as i32, 2 + y as i32).unwrap();
                        app.doc.buffer_mut(0, 0)[i] = if y == 0 || x == 0 {
                            rgb(0xff8aa0)
                        } else {
                            rgb(0xd0304a)
                        };
                    }
                }
            }
            app.selection = Some(crate::selection::Sel::rect(40, 2, 5, 5));
            app.brush_from_selection();
            for x in [29, 35, 41] {
                gesture(&mut app, &[(x, 14)]);
            }
            // lock alpha: recolour the blue stroke's top half only
            app.opts.custom_brush = None;
            app.opts.brush_shape = BrushShape::Square;
            app.opts.brush = 4;
            app.opts.ink = Ink::LockAlpha;
            app.primary = rgb(0x5cbf4a);
            gesture(&mut app, &[(2, 4), (24, 4)]);
            app.opts.ink = Ink::Simple;
            app.opts.brush = 5;
            app.opts.brush_shape = BrushShape::Circle;
            app.hover_px = Some((38, 25));
        }
        "more-tools" => {
            app.rng = 7;
            app.set_tool(Tool::Spray);
            app.primary = rgb(0x5cbf4a);
            app.opts.spray_radius = 5;
            app.opts.spray_speed = 6;
            gesture(
                &mut app,
                &[(7, 8), (9, 9), (11, 8), (12, 10), (12, 10), (10, 9)],
            );
            app.set_tool(Tool::Contour);
            app.primary = rgb(0xf0c040);
            gesture(&mut app, &[(20, 3), (28, 2), (30, 9), (25, 13), (19, 10)]);
            app.set_tool(Tool::Curve);
            app.primary = rgb(0x3a78d0);
            app.opts.brush = 2;
            gesture(&mut app, &[(3, 28), (20, 28)]);
            gesture(&mut app, &[(6, 14)]);
            gesture(&mut app, &[(18, 16)]);
            app.opts.brush = 1;
            app.set_tool(Tool::Polygon);
            app.primary = rgb(0xe0543a);
            for p in [(36, 4), (45, 10), (42, 22), (31, 18)] {
                gesture(&mut app, &[p]);
            }
            app.hover_px = Some((33, 8));
        }
        "pixel-perfect" => {
            use_tool(&mut app, Tool::Pencil, rgb(0xe0543a));
            app.opts.pixel_perfect = false;
            gesture(&mut app, &staircase(&arc(4.0, 15.0, 12.0, -1.5, 0.0)));
            app.primary = rgb(0x5cbf4a);
            app.opts.pixel_perfect = true;
            gesture(&mut app, &staircase(&arc(4.0, 30.0, 12.0, -1.5, 0.0)));
        }
        "fill" => {
            use_tool(&mut app, Tool::Ellipse, rgb(0x1c1c24));
            gesture(&mut app, &[(3, 3), (28, 28)]);
            use_tool(&mut app, Tool::Line, rgb(0x1c1c24));
            gesture(&mut app, &[(3, 16), (28, 16)]);
            use_tool(&mut app, Tool::Fill, rgb(0xf6c060));
            gesture(&mut app, &[(16, 10)]);
            app.primary = rgb(0x3a78d0);
            app.opts.fill_tolerance = 12;
        }
        "shapes" => {
            use_tool(&mut app, Tool::Fill, rgb(0xa8dcff));
            gesture(&mut app, &[(0, 0)]);
            app.opts.shape_filled = true;
            use_tool(&mut app, Tool::Ellipse, rgb(0xf6c060));
            gesture(&mut app, &[(35, 3), (42, 10)]);
            use_tool(&mut app, Tool::Rect, rgb(0x2e8a3c));
            gesture(&mut app, &[(0, 24), (47, 31)]);
            app.primary = rgb(0xe2e2ea);
            gesture(&mut app, &[(8, 15), (21, 24)]);
            app.primary = rgb(0x7a4a30);
            gesture(&mut app, &[(13, 18), (16, 24)]);
            app.opts.shape_filled = false;
            app.primary = rgb(0x3a3a48);
            gesture(&mut app, &[(8, 15), (21, 24)]);
            use_tool(&mut app, Tool::Line, rgb(0xa83a2c));
            app.opts.brush = 2;
            gesture(&mut app, &[(6, 15), (14, 8)]);
            gesture(&mut app, &[(15, 8), (23, 15)]);
            app.opts.brush = 1;
            app.tool = Tool::Rect;
            app.opts.shape_filled = true;
        }
        "mirror" => {
            use_tool(&mut app, Tool::Pencil, rgb(0x5a2c78));
            app.opts.mirror = Mirror::X;
            app.opts.brush = 2;
            gesture(&mut app, &[(15, 8), (15, 24)]);
            app.opts.brush = 1;
            gesture(&mut app, &arc(15.0, 15.0, 9.0, -2.6, -0.4));
            app.primary = rgb(0x9a48b0);
            gesture(&mut app, &arc(9.0, 11.0, 4.0, 0.0, 6.3));
            app.primary = rgb(0xd87ac8);
            gesture(&mut app, &arc(9.0, 20.0, 3.0, 0.0, 6.3));
            use_tool(&mut app, Tool::Fill, rgb(0xd87ac8));
            app.opts.mirror = Mirror::Off;
            gesture(&mut app, &[(9, 11)]);
            gesture(&mut app, &[(22, 11)]);
            app.primary = rgb(0xf6c060);
            gesture(&mut app, &[(9, 20)]);
            gesture(&mut app, &[(22, 20)]);
            app.tool = Tool::Pencil;
            app.opts.mirror = Mirror::X;
        }
        "selection" => {
            app.tool = Tool::Select;
            gesture(&mut app, &[(11, 1), (20, 11)]);
        }
        "floating" => {
            app.tool = Tool::Select;
            app.selection = Sel::from_corners((11, 1), (20, 4), 32, 32);
            gesture(&mut app, &[(14, 2), (19, 2), (23, 2)]);
        }
        "eyedropper" => {
            app.tool = Tool::Eyedropper;
            gesture(&mut app, &[(16, 22)]);
        }
        "new-dialog" => {
            app.dialog = Some(Dialog::NewDocument {
                width: 64,
                height: 64,
            });
        }
        "resize-dialog" => {
            app.dialog = Some(Dialog::Resize {
                width: 48,
                height: 40,
                anchor: (1, 2),
            });
        }
        "unsaved-dialog" => {
            app.name = "potion".into();
            app.dialog = Some(Dialog::Unsaved(Pending::Quit));
        }
        "recover-dialog" => {
            app.dialog = Some(Dialog::Recover(vec![Recovery {
                doc: demo_document(),
                path: None,
                slot: String::new(),
            }]));
        }
        "about" => app.dialog = Some(Dialog::About),
        "lasso" => {
            // loop around the bottle's body, then Alt-loop the highlight out
            app.tool = Tool::Lasso;
            gesture(&mut app, &arc(15.5, 19.5, 10.0, 0.0, std::f32::consts::TAU));
            let m = egui::Modifiers::ALT;
            gesture_with(&mut app, &[(9, 12), (13, 12), (11, 22), (8, 22)], m);
        }
        "magic-wand" => {
            // the glow and, with Shift, the cork
            app.tool = Tool::Wand;
            gesture(&mut app, &[(15, 22)]);
            gesture_with(&mut app, &[(15, 2)], egui::Modifiers::SHIFT);
        }
        "rotsprite" => {
            // the potion turned 30°: nearest neighbour left, RotSprite right
            use crate::transform::{rotate_scale, Resample};
            let potion = demo_document();
            let px = potion.buffer(0, 0).to_vec();
            for (cx, how) in [(16, Resample::Nearest), (48, Resample::RotSprite)] {
                let b = rotate_scale(&px, 32, 32, 30.0, 1.0, how);
                blit_centred(&mut app, b, cx, 16);
            }
            app.show_grid = true;
        }
        "transform-dialog" => {
            app.dialog = Some(Dialog::Transform {
                degrees: 30.0,
                percent: 100.0,
                how: crate::transform::Resample::RotSprite,
            });
        }
        "outline" => {
            use crate::transform::{OutlinePlace, OutlineShape};
            app.outline(rgb(0xf6c060), OutlinePlace::Outside, OutlineShape::Round);
        }
        "tabs" => {
            // three files open; the potion's tab in front
            app.path = Some("potion.pxf".into());
            app.name = "potion".into();
            let mut slime = Document::new(32, 32);
            slime.palette = app.doc.palette.clone();
            app.open_tab(slime, Some("slime.pxf".into()), "slime".into());
            use_tool(&mut app, Tool::Pencil, rgb(0x5ac54f));
            gesture(&mut app, &[(4, 4), (20, 20)]);
            app.open_tab(
                Document::new(16, 16),
                Some("tileset.pxf".into()),
                "tileset".into(),
            );
            app.switch_tab(0);
            app.tool = Tool::Pencil;
        }
        "preferences" => app.open_preferences(),
        "history" => {
            use_tool(&mut app, Tool::Pencil, rgb(0xffe08a));
            gesture(&mut app, &[(12, 14), (12, 16)]);
            app.add_layer();
            app.doc.layers[1].name = "Sparkles".into();
            use_tool(&mut app, Tool::Pencil, rgb(0xffffff));
            gesture(&mut app, &[(22, 12), (22, 12)]);
            gesture(&mut app, &[(9, 20), (9, 20)]);
            app.duplicate_frame();
            app.set_delay(150, true);
            app.open_tween();
            if let Some(Dialog::Tween(o)) = app.dialog.take() {
                app.tween(o);
            }
            app.undo();
            app.undo();
            app.show_history = true;
            app.toast = None;
        }
        "script-editor" => {
            app.view.zoom = 8.0;
            app.view.pan = eframe::egui::vec2(-330.0, -60.0);
            app.view.fit_pending = false;
            let text = crate::script_editor::TEMPLATES[2]
                .1
                .replace(
                    "// param: ink colour = #3a78d0 ; Colour",
                    "// param: ink colour = #ffe08a80 ; Colour",
                )
                .replace(
                    "sprite.layer = sprite",
                    "print(`Striping ${sprite.width}×${sprite.height}`);\nsprite.layer = sprite",
                );
            app.script_editor.doc = crate::script_editor::Draft {
                name: "stripes".into(),
                path: None,
                saved: text.clone(),
                text,
                origin: None,
            };
            app.script_editor.open = true;
            app.script_editor.loaded_draft = true;
            app.run_editor_script();
            app.script_editor.last_run = None;
            app.script_editor.preview.hold = true;
        }
        "script-preview" => {
            app.view.zoom = 8.0;
            app.view.pan = eframe::egui::vec2(-330.0, -60.0);
            app.view.fit_pending = false;
            let text = crate::script_editor::TEMPLATES[2]
                .1
                .replace("width int 1..16 = 2", "width int 1..16 = 3")
                .replace("ink colour = #3a78d0", "ink colour = #7cc4f0a0");
            app.script_editor.doc = crate::script_editor::Draft::new("stripes", &text);
            app.script_editor.open = true;
            app.script_editor.loaded_draft = true;
        }
        "script-complete" => {
            app.view.zoom = 8.0;
            app.view.pan = eframe::egui::vec2(-330.0, -60.0);
            app.view.fit_pending = false;
            let text = "// name: Frame it\n// about: A border round the canvas\n// param: ink colour = #1c1c24 ; Colour\n\nsprite.layer = sprite.add_layer(\"Border\");\nsprite.fi";
            let ed = &mut app.script_editor;
            ed.doc = crate::script_editor::Draft::new("frame-it", text);
            ed.open = true;
            ed.loaded_draft = true;
            ed.preview.off = true;
            let end = text.chars().count();
            ed.cursor = end;
            ed.move_cursor = Some(end);
            ed.suggest = crate::script_complete::suggest(text, end, &["ink".into()]);
        }
        "script-install" => {
            app.view.zoom = 8.0;
            app.view.pan = eframe::egui::vec2(-330.0, -60.0);
            app.view.fit_pending = false;
            let text = crate::script_editor::TEMPLATES[4].1.to_string();
            app.script_editor.doc = crate::script_share::incoming(
                text,
                "palette-check",
                "https://gist.github.com/someone/4f1c9e".into(),
            );
            app.script_editor.open = true;
            app.script_editor.loaded_draft = true;
            app.script_editor.preview.hold = true;
        }
        "script-error" => {
            app.view.zoom = 8.0;
            app.view.pan = eframe::egui::vec2(-330.0, -60.0);
            app.view.fit_pending = false;
            let text = "// name: Outline\n// about: Rings the art in a colour\n// param: ink colour = #1c1c24 ; Colour\n\nfor y in 0..sprite.height {\n    for x in 0..sprite.width {\n        if alpha(sprite.get(x, y)) == 0 && touches(x, y) {\n            sprite.set(x, y, params.ink);\n        }\n    }\n}\n";
            app.script_editor.doc = crate::script_editor::Draft {
                name: "outline".into(),
                path: None,
                saved: String::new(),
                text: text.into(),
                origin: None,
            };
            app.script_editor.open = true;
            app.script_editor.loaded_draft = true;
            app.run_editor_script();
            app.script_editor.preview.hold = true;
        }
        "light-theme" => {
            app.settings.prefs.theme = crate::look::Theme::Light;
            app.settings.prefs.checker = crate::settings::Checker::Light;
        }
        "custom-theme" => {
            app.settings.prefs.theme = crate::look::Theme::Custom;
            let l = &mut app.settings.prefs.layout;
            l.tools_right = true;
            l.panel_left = true;
            l.timeline_top = true;
            l.sections = vec![crate::look::Section::Tool, crate::look::Section::Colour];
            app.settings.prefs.language = "de".into();
            #[cfg(not(test))] // tests share the language: keep them in English
            crate::i18n::set_language("de");
        }
        "prefs-look" | "interface-size" => {
            if name == "interface-size" {
                app.settings.prefs.ui_scale = 1.25;
            }
            app.dialog = Some(Dialog::Preferences {
                page: crate::files::PrefsPage::Look,
                recording: None,
                filter: String::new(),
            });
        }
        "shortcuts" => {
            app.dialog = Some(Dialog::Preferences {
                page: crate::files::PrefsPage::Shortcuts,
                recording: Some(crate::keymap::Action::ExportPng),
                filter: String::new(),
            });
        }
        "tilemap" => {
            app.doc.make_tilemap(0, 8, 8);
            app.doc.layers[0].name = "Ground".into();
            app.opts.tile_mode = true;
            app.tile = 3;
            app.name = "meadow".into();
        }
        "sync" | "live-link" => {
            app.settings.prefs.live_link = name == "live-link";
            // a game folder beside the art, so the Godot target checks out
            let root = std::env::temp_dir().join("pixel-forge-sync-scene");
            std::fs::create_dir_all(root.join("game")).ok();
            std::fs::write(root.join("game/project.godot"), "").ok();
            app.path = Some(root.join("art/potion.pxf"));
            app.name = "potion".into();
            use crate::sync::{Kind, Target};
            app.doc.exports.live = true;
            app.doc.exports.targets = vec![
                Target {
                    kind: Kind::Godot,
                    path: "../game/sprites/potion.tres".into(),
                    scale: 1,
                },
                Target {
                    kind: Kind::Sheet,
                    path: "../build/potion-sheet.png".into(),
                    scale: 4,
                },
            ];
            app.open_sync();
        }
        "tilemap-dialog" => {
            app.dialog = Some(Dialog::Tilemap {
                convert: true,
                tile_w: 16,
                tile_h: 16,
            });
        }
        "lighting" | "normal-map" => {
            app.generate_normals(&crate::normals::NormalOptions::default());
            app.light.height = 10.0;
            app.light.reach = 90.0;
            app.light.ambient = 20;
            if name == "lighting" {
                app.layer = 0;
                app.hover_px = Some((7, 9));
            } else {
                app.light.on = false;
                app.primary = crate::normals::encode([-0.5, 0.5, 0.707]);
            }
            app.toast = None;
        }
        "normal-dialog" => {
            app.dialog = Some(Dialog::Normals(Default::default()));
        }
        "script-params" => {
            let shadow = crate::script::examples()
                .into_iter()
                .find(|s| s.name == "Drop shadow")
                .expect("built in");
            app.run_script(&shadow);
        }
        "script-output" => {
            let report = crate::script::examples()
                .into_iter()
                .find(|s| s.name == "Palette report")
                .expect("built in");
            app.run_script(&report);
        }
        "big-canvas" => {
            app.name = "big".into();
        }
        "tiled" => {
            // a brick tile drawn across its own edges, repeated around itself
            use_tool(&mut app, Tool::Fill, rgb(0xa83a2c));
            gesture(&mut app, &[(0, 0)]);
            app.tiled = crate::canvas::Tiled::Both;
            use_tool(&mut app, Tool::Line, rgb(0x6e2c22));
            for y in [3, 11] {
                gesture(&mut app, &[(0, y), (15, y)]);
            }
            for (x, y0) in [(2, 4), (10, 12), (6, 0), (14, 8)] {
                gesture(&mut app, &[(x, y0), (x, y0 + 2)]);
            }
            app.primary = rgb(0xe0543a);
            for (x, y) in [(4, 1), (12, 5), (8, 9), (0, 13)] {
                gesture(&mut app, &[(x, y), (x + 2, y)]);
            }
            app.view.zoom = 12.0;
            app.view.fit_pending = false;
            app.tool = Tool::Pencil;
        }
        "shading" | "shading-ramps" => {
            // the purple ramp of the default palette: dark to light (or,
            // for shading-ramps, every ramp the palette has)
            app.palette_range = (name == "shading").then_some((26, 29));
            app.tool = Tool::Pencil;
            app.opts.ink = crate::tools::Ink::Shading;
            app.opts.brush = 3;
            gesture_secondary(&mut app, &arc(15.5, 19.5, 6.0, -0.6, 2.4));
            app.opts.brush = 1;
            gesture(&mut app, &arc(15.5, 19.5, 5.0, 3.5, 4.3));
            app.primary = rgb(0x9a48b0);
        }
        "gradient" => {
            // a dithered sky through the blue ramp, around the potion
            app.palette_range = Some((21, 25));
            app.tool = Tool::Gradient;
            app.opts.gradient_ramp = true;
            gesture(&mut app, &[(16, 0), (16, 31)]);
        }
        "drawing-aids" => {
            // a soft "photo" to trace: a sunset disc over a gradient sky
            let (w, h) = (48, 48);
            let mut px = vec![[0u8; 4]; w * h];
            for y in 0..h {
                for x in 0..w {
                    let t = y as f32 / h as f32;
                    let mut c = [
                        (60.0 + 180.0 * t) as u8,
                        (90.0 + 60.0 * t) as u8,
                        (200.0 - 120.0 * t) as u8,
                        255,
                    ];
                    let d = ((x as f32 - 30.0).powi(2) + (y as f32 - 26.0).powi(2)).sqrt();
                    if d < 12.0 {
                        let k = (1.0 - d / 12.0).min(1.0);
                        c = [255, (200.0 + 40.0 * k) as u8, (90.0 + 80.0 * k) as u8, 255];
                    }
                    px[y * w + x] = c;
                }
            }
            app.add_reference("sunset", px);
            app.show_rulers = true;
            app.show_custom_grid = true;
            app.snap = true;
            app.doc.aids.grid = crate::aids::Grid {
                x: 0,
                y: 0,
                w: 8,
                h: 8,
            };
            app.doc.aids.guides = vec![
                crate::aids::Guide {
                    vertical: false,
                    at: 36,
                },
                crate::aids::Guide {
                    vertical: true,
                    at: 30,
                },
            ];
            // trace the horizon and the sun over the reference
            use_tool(&mut app, Tool::Rect, rgb(0x1c1c24));
            app.opts.shape_filled = true;
            gesture(&mut app, &[(0, 37), (47, 47)]);
            app.opts.shape_filled = false;
            app.snap = false;
            use_tool(&mut app, Tool::Ellipse, rgb(0xffd060));
            app.opts.brush = 2;
            gesture(&mut app, &[(18, 14), (42, 38)]);
            app.opts.brush = 1;
            app.snap = true;
            app.set_tool(Tool::Select);
            app.hover_px = Some((12, 20));
        }
        "terrain" => {
            // grass underneath, a tilemap of water on top
            let (w, h) = (80u32, 56u32);
            for y in 0..h {
                for x in 0..w {
                    let speck = (x * 7 + y * 13) % 11 == 0;
                    app.doc.buffer_mut(0, 0)[(y * w + x) as usize] =
                        rgb(if speck { 0x2f8a3a } else { 0x5ac54f });
                }
            }
            app.doc.layers[0].name = "Grass".into();
            app.doc.add_layer(1, "Water");
            app.layer = 1;
            for y in 0..8u32 {
                for x in 0..8u32 {
                    let shine = (y == 2 && (1..4).contains(&x)) || (y == 5 && (4..7).contains(&x));
                    app.doc.buffer_mut(0, 1)[(y * w + x) as usize] =
                        rgb(if shine { 0x9cd0f8 } else { 0x3a78d0 });
                }
            }
            app.doc.make_tilemap(1, 8, 8);
            app.tile = 1;
            app.secondary = rgb(0x1c3c78);
            app.generate_terrain();
            app.doc.layers[1].tileset.as_mut().unwrap().terrains[0].name = "Water".into();
            app.set_tool(Tool::Pencil);
            app.opts.tile_mode = true;
            // clear the base tile, then paint a lake and a river
            app.set_tool(Tool::Eraser);
            gesture(&mut app, &[(0, 0)]);
            app.set_tool(Tool::Pencil);
            gesture(
                &mut app,
                &[(12, 12), (36, 12), (36, 28), (12, 28), (12, 12)],
            );
            gesture(&mut app, &[(20, 20), (28, 20)]);
            gesture(&mut app, &[(36, 20), (60, 20), (60, 44)]);
            gesture(&mut app, &[(4, 44), (60, 44)]);
            app.name = "lake".into();
            app.hover_px = Some((68, 36));
        }
        "pixel-shape" => {
            app.doc.aids.pixel_ratio = (2, 1);
        }
        "curves-dialog" => {
            app.open_adjust(crate::adjust::Adjustment::Curves {
                channel: crate::adjust::Channel::Rgb,
                points: vec![(0, 0), (70, 40), (180, 220), (255, 255)],
            });
            if let Some(Dialog::Adjust { target, .. }) = &mut app.dialog {
                *target = crate::adjust::Target::Pixels(crate::colour::Scope::All);
            }
        }
        "ramp-dialog" => {
            app.dialog = Some(Dialog::Ramp(crate::ramp::RampOptions::new(rgb(0x4a9e5c))));
        }
        "replace-dialog" => {
            app.dialog = Some(Dialog::ReplaceColour {
                from: rgb(0x9a48b0),
                to: rgb(0x2e8a3c),
                tolerance: 0,
                scope: crate::colour::Scope::All,
            });
        }
        "edit-colour" => {
            app.set_indexed(true, crate::colour::Dither::None);
            app.edit_palette_colour(28, rgb(0x2e8a3c)); // liquid → green
            app.dialog = Some(Dialog::EditColour {
                index: 29,
                colour: rgb(0x8ad86a),
                hex: "8ad86a".into(),
            });
        }
        "lospec-dialog" => {
            app.dialog = Some(Dialog::Lospec {
                input: "endesga-32".into(),
                error: None,
            });
        }
        "import-sheet" => {
            app.dialog = Some(Dialog::ImportSheet {
                path: "hero-run.png".into(),
                size: (192, 64),
                grid: crate::import::Grid {
                    frame_w: 32,
                    frame_h: 32,
                    skip_empty_tail: true,
                },
                use_json: false,
                has_json: false,
            });
        }
        "tween" => {
            app.layer_range = Some((1, 2));
            app.range = Some((0, 1));
            let mut o = crate::tween::TweenOptions::new(0, 1);
            o.insert = 5;
            o.easing = crate::tween::Easing::EaseInOut;
            app.tween(o);
            app.doc.tags.push(Tag {
                repeat: 2,
                name: "Glide".into(),
                from: 0,
                to: 6,
                direction: Direction::PingPong,
                colour: TAG_COLOURS[1],
            });
            app.set_frame(3);
            app.set_layer(2);
            // sky hidden so the onion skins show the path
            app.doc.layers[0].visible = false;
        }
        "tween-dialog" => {
            app.layer_range = Some((1, 2));
            app.range = Some((0, 1));
            app.open_tween();
            if let Some(Dialog::Tween(o)) = &mut app.dialog {
                o.insert = 5;
                o.easing = crate::tween::Easing::EaseInOut;
            }
        }
        "tag-dialog" => {
            let mut tag = app.doc.tags[2].clone();
            tag.direction = Direction::PingPong;
            app.dialog = Some(Dialog::EditTag { index: 2, tag });
        }
        "preview" => {
            app.play_tag = Some(0);
            app.preview = Some(crate::panels::Preview::new(&app, 0.0));
            if let Some(p) = &mut app.preview {
                p.playback.playing = false; // hold still for the screenshot
            }
        }
        "reduce-dialog" => {
            // a smoothly shaded ball: well over a hundred colours
            let w = app.doc.width as i32;
            let px = app.doc.buffer_mut(0, 0);
            for y in 0..w {
                for x in 0..w {
                    let (dx, dy) = ((x - 15) as f32 / 13.0, (y - 16) as f32 / 13.0);
                    let r2 = dx * dx + dy * dy;
                    if r2 > 1.0 {
                        continue;
                    }
                    let dz = (1.0 - r2).sqrt();
                    let light = (-0.5 * dx - 0.6 * dy + 0.62 * dz).max(0.0);
                    let shine = light.powf(24.0);
                    let mix = |a: f32, b: f32| (a + (b - a) * light + (255.0 - b) * shine) as u8;
                    px[(y * w + x) as usize] =
                        [mix(30.0, 90.0), mix(60.0, 200.0), mix(110.0, 170.0), 255];
                }
            }
            app.open_reduce();
            if let Some(Dialog::Reduce { colours, .. }) = &mut app.dialog {
                *colours = 6;
            }
        }
        "variants-dialog" => {
            use crate::variants::Variant;
            let green = |c: u32, g: u32| (rgb(c), rgb(g));
            app.doc.variants = vec![
                Variant {
                    name: "Health".into(),
                    swaps: vec![
                        green(0x5a2c78, 0x7a1c2c),
                        green(0x9a48b0, 0xc8343a),
                        green(0xd87ac8, 0xf08a7a),
                    ],
                },
                Variant {
                    name: "Poison".into(),
                    swaps: vec![
                        green(0x5a2c78, 0x2c5a30),
                        green(0x9a48b0, 0x48a040),
                        green(0xd87ac8, 0xa8e070),
                        green(0x7a4a30, 0x3a3a44),
                        green(0xb07a4a, 0x5c5c6a),
                    ],
                },
            ];
            app.open_variants();
            if let Some(Dialog::Variants { selected, .. }) = &mut app.dialog {
                *selected = Some(1);
            }
        }
        "german-dialog" | "export-dialog" => {
            if name == "german-dialog" {
                app.settings.prefs.language = "de".into();
                #[cfg(not(test))]
                crate::i18n::set_language("de");
            }
            app.dialog = Some(Dialog::ExportAnimation {
                kind: crate::io::ExportKind::Sheet,
                sheet: crate::sheet::SheetOptions {
                    scale: 4,
                    trim: true,
                    pack: true,
                    spacing: 1,
                    ..Default::default()
                },
                tag: None,
                json: true,
                variant: None,
            });
        }
        _ => {}
    }
    if name != "history" {
        app.history.clear();
    }
    app.modified = false;
    app
}

/// Call once per frame. When `PF_SCREENSHOT` is set, waits for
/// animations (dialog fade-in) to settle, then requests a screenshot;
/// the callback writes the PNG and exits.
pub fn tick(ctx: &egui::Context, frame_no: &mut u32) {
    const SETTLE_SECS: f64 = 1.0;
    let Some(path) = std::env::var_os("PF_SCREENSHOT") else {
        return;
    };
    if *frame_no > 0 {
        return; // already requested
    }
    if ctx.input(|i| i.time) < SETTLE_SECS {
        ctx.request_repaint();
    } else {
        *frame_no = 1;
        ctx.request_screenshot(move |img| {
            let [w, h] = img.resolution();
            let bytes: Vec<u8> = img
                .pixels()
                .iter()
                .flat_map(|c| c.to_srgba_unmultiplied())
                .collect();
            let r = image::save_buffer(
                &path,
                &bytes,
                w as u32,
                h as u32,
                image::ExtendedColorType::Rgba8,
            );
            if let Err(e) = r {
                eprintln!("screenshot failed: {e}");
            }
            std::process::exit(0);
        });
        ctx.request_repaint();
    }
}

/// The frames a recording steps through, and how long each shows (ms).
fn recording_steps(name: &str, app: &App) -> Vec<(usize, u32)> {
    if name == "brush-dynamics" {
        return garden_frames()
            .into_iter()
            .enumerate()
            .map(|(k, (_, _, ms))| (k, ms))
            .collect();
    }
    if name == "collaborate" {
        let n = collab_frames().len();
        return (0..n)
            .map(|k| (k, if k + 1 == n { 3000 } else { 110 }))
            .collect();
    }
    let seq = match name {
        "preview" => app
            .preview
            .as_ref()
            .map(|p| p.playback.sequence.clone())
            .unwrap_or_default(),
        "tween" => crate::anim::sequence(
            &app.doc,
            app.doc.tags.iter().position(|t| t.name == "Glide"),
        ),
        "lip-sync" => crate::anim::sequence(
            &app.doc,
            app.doc.tags.iter().position(|t| t.name == "Lip sync"),
        ),
        _ => crate::anim::sequence(&app.doc, None),
    };
    seq.into_iter()
        .map(|f| (f, app.doc.frames[f].delay_ms))
        .collect()
}

// --- the collaborate scene: three real guests over localhost -----------

thread_local! {
    /// The scene's guests, each its own Pixel Forge, connected to the host.
    static GUESTS: std::cell::RefCell<Vec<App>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What one guest does in one frame of the script.
#[derive(Clone, Copy)]
enum Beat {
    Point(raster::Point),
    /// Press with a tool and colour: a stroke or shape begins.
    Press(Tool, u32, raster::Point),
    Drag(raster::Point),
    /// Let go: the stroke is finished (and sent as a real change).
    Release,
}

/// One thing a guest draws: a tool, a colour and the path dragged.
type Mark = (Tool, u32, &'static [raster::Point]);

/// A guest's part: where they start, what they draw, where they end up.
type Plan = (raster::Point, &'static [Mark], raster::Point);

/// The script, a frame at a time: for each frame, each guest's beat.
fn collab_frames() -> Vec<[Beat; 3]> {
    use Beat::{Drag, Point as At, Press, Release};
    let plans: [Plan; 3] = [
        // Sam: the roof, then the moon
        (
            (36, 3),
            &[
                (Tool::Rect, 0xac3232, &[(5, 9), (20, 11)]),
                (Tool::Ellipse, 0xfbf236, &[(28, 3), (34, 9)]),
            ],
            (31, 10),
        ),
        // Jo: a fence along the grass, freehand, then a tree
        (
            (37, 25),
            &[
                (
                    Tool::Pencil,
                    0xeec39a,
                    &[(22, 23), (26, 22), (30, 23), (34, 22), (38, 23)],
                ),
                (Tool::Rect, 0x663931, &[(29, 16), (30, 21)]),
                (Tool::Ellipse, 0x6abe30, &[(25, 9), (34, 17)]),
            ],
            (34, 15),
        ),
        // Priya: a door and a window
        (
            (2, 25),
            &[
                (Tool::Rect, 0x45283c, &[(11, 16), (13, 20)]),
                (Tool::Rect, 0x9badb7, &[(15, 14), (17, 16)]),
            ],
            (14, 18),
        ),
    ];
    let line = |from: raster::Point, to: raster::Point, n: i32| -> Vec<raster::Point> {
        (1..=n)
            .map(|i| {
                (
                    from.0 + (to.0 - from.0) * i / n,
                    from.1 + (to.1 - from.1) * i / n,
                )
            })
            .collect()
    };
    let tracks: Vec<Vec<Beat>> = plans
        .iter()
        .enumerate()
        .map(|(g, (start, marks, end))| {
            // a little out of step with each other, as people are
            let mut t = vec![At(*start); g * 2 + 1];
            let mut at = *start;
            for &(tool, c, path) in marks.iter() {
                t.extend(line(at, path[0], 4).into_iter().map(At));
                t.push(Press(tool, c, path[0]));
                // shapes are dragged slowly; a freehand stroke a bit quicker
                let steps = if tool == Tool::Pencil { 2 } else { 4 };
                for pair in path.windows(2) {
                    t.extend(line(pair[0], pair[1], steps).into_iter().map(Drag));
                }
                t.push(Release);
                at = path[path.len() - 1];
            }
            t.extend(line(at, *end, 4).into_iter().map(At));
            t
        })
        .collect();
    let n = tracks.iter().map(Vec::len).max().unwrap_or(0) + 4;
    (0..n)
        .map(|k| std::array::from_fn(|g| tracks[g].get(k).copied().unwrap_or(At(plans[g].2))))
        .collect()
}

/// Play frame `k` of the script, and let the changes travel.
fn collab_step(host: &mut App, k: usize) {
    let frames = collab_frames();
    let Some(beats) = frames.get(k) else {
        return;
    };
    let m = egui::Modifiers::NONE;
    GUESTS.with_borrow_mut(|gs| {
        for (g, beat) in gs.iter_mut().zip(beats) {
            match *beat {
                Beat::Point(p) => g.hover_px = Some(p),
                Beat::Press(tool, c, p) => {
                    use_tool(g, tool, rgb(c));
                    g.opts.shape_filled = true;
                    g.press(p, false, m);
                    g.hover_px = Some(p);
                }
                Beat::Drag(p) => {
                    g.drag(p, m);
                    g.hover_px = Some(p);
                }
                Beat::Release => g.release(),
            }
        }
    });
    collab_settle(host);
}

/// Tick the host and every guest for a moment, so messages arrive.
fn collab_settle(host: &mut App) {
    use std::sync::atomic::{AtomicU64, Ordering};
    // a clock for the pointer's rate limit: each tick a second apart
    static NOW: AtomicU64 = AtomicU64::new(0);
    for _ in 0..12 {
        let now = NOW.fetch_add(1, Ordering::Relaxed) as f64;
        GUESTS.with_borrow_mut(|gs| {
            for g in gs.iter_mut() {
                g.tick_collab(now);
            }
        });
        host.tick_collab(now);
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
    host.hover_px = None;
}

/// A recording in progress.
struct Recording {
    steps: Vec<(usize, u32)>,
    next: usize,
    /// Each step's picture, as the screenshots come back.
    shots: std::sync::Arc<std::sync::Mutex<Vec<std::sync::Arc<egui::ColorImage>>>>,
}

thread_local! {
    static RECORDING: std::cell::RefCell<Option<Recording>> = const { std::cell::RefCell::new(None) };
}

/// Call once per frame, before drawing. When `PF_RECORD` is set, waits
/// for the window to settle, then shows each step of the scene's
/// animation in turn and saves a picture of it; at the end writes the GIF
/// and exits.
pub fn record(ctx: &egui::Context, app: &mut App) {
    const SETTLE_SECS: f64 = 1.0;
    let Some(path) = std::env::var_os("PF_RECORD") else {
        return;
    };
    ctx.request_repaint();
    if ctx.input(|i| i.time) < SETTLE_SECS {
        return;
    }
    let name = std::env::var("PF_SCENE").unwrap_or_default();
    if !RECORDINGS.contains(&name.as_str()) {
        eprintln!(
            "{name:?} isn't a recording; recordings: {}",
            RECORDINGS.join(", ")
        );
        std::process::exit(2);
    }
    RECORDING.with_borrow_mut(|rec| {
        let rec = rec.get_or_insert_with(|| Recording {
            steps: recording_steps(&name, app),
            next: 0,
            shots: Default::default(),
        });
        let have = rec.shots.lock().expect("not poisoned").len();
        if have < rec.next {
            return; // waiting for the last picture
        }
        if rec.next == rec.steps.len() {
            let shots = rec.shots.lock().expect("not poisoned");
            let frames: Vec<GifFrame> = shots
                .iter()
                .zip(&rec.steps)
                .map(|(img, &(_, delay))| {
                    let [w, h] = img.resolution();
                    let px = img
                        .pixels()
                        .iter()
                        .map(|c| c.to_srgba_unmultiplied())
                        .collect();
                    GifFrame {
                        pixels: px,
                        width: w as u32,
                        height: h as u32,
                        delay_ms: delay,
                    }
                })
                .collect();
            if let Err(e) = write_gif(std::path::Path::new(&path), &frames) {
                eprintln!("recording failed: {e}");
            }
            std::process::exit(0);
        }
        let (frame, _) = rec.steps[rec.next];
        match &mut app.preview {
            _ if name == "collaborate" => collab_step(app, frame),
            _ if name == "brush-dynamics" => garden_step(app, frame),
            Some(p) if name == "preview" => {
                // shown playing, but each step is held until it's saved
                p.playback.playing = true;
                p.playback.step = rec.next;
                p.playback.step_started = ctx.input(|i| i.time);
            }
            _ => app.set_frame(frame),
        }
        rec.next += 1;
        let shots = rec.shots.clone();
        ctx.request_screenshot(move |img| shots.lock().expect("not poisoned").push(img));
    });
}

/// One picture of an animated GIF.
pub struct GifFrame {
    pub pixels: Vec<Rgba>,
    pub width: u32,
    pub height: u32,
    pub delay_ms: u32,
}

/// Write `frames` (all the same size) as a looping GIF. After the first,
/// each frame only holds the rectangle that changed, and a frame that
/// changes nothing lengthens the one before.
pub fn write_gif(path: &std::path::Path, frames: &[GifFrame]) -> Result<(), String> {
    let Some(first) = frames.first() else {
        return Err("nothing to record".into());
    };
    let (w, h) = (first.width, first.height);
    // (left, top, width, height, delay) of each frame to write
    let mut parts: Vec<(u32, u32, u32, u32, u32, usize)> = vec![(0, 0, w, h, first.delay_ms, 0)];
    for (i, pair) in frames.windows(2).enumerate() {
        let (a, b) = (&pair[0].pixels, &pair[1].pixels);
        if b.len() != a.len() {
            return Err("the window changed size while recording".into());
        }
        let changed = (0..h as usize).flat_map(|y| (0..w as usize).map(move |x| (x, y)));
        let mut bounds: Option<(usize, usize, usize, usize)> = None;
        for (x, y) in changed.filter(|&(x, y)| a[y * w as usize + x] != b[y * w as usize + x]) {
            bounds = Some(match bounds {
                None => (x, y, x, y),
                Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
            });
        }
        match bounds {
            Some((x0, y0, x1, y1)) => parts.push((
                x0 as u32,
                y0 as u32,
                (x1 - x0 + 1) as u32,
                (y1 - y0 + 1) as u32,
                pair[1].delay_ms,
                i + 1,
            )),
            None => parts.last_mut().expect("never empty").4 += pair[1].delay_ms,
        }
    }
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = gif::Encoder::new(file, w as u16, h as u16, &[]).map_err(|e| e.to_string())?;
    enc.set_repeat(gif::Repeat::Infinite)
        .map_err(|e| e.to_string())?;
    for (left, top, pw, ph, delay, i) in parts {
        let src = &frames[i].pixels;
        let mut rgba: Vec<u8> = (top..top + ph)
            .flat_map(|y| {
                let start = (y * w + left) as usize;
                src[start..start + pw as usize].iter().flatten().copied()
            })
            .collect();
        let mut f = gif::Frame::from_rgba_speed(pw as u16, ph as u16, &mut rgba, 10);
        f.left = left as u16;
        f.top = top as u16;
        f.delay = (delay / 10).max(2) as u16;
        f.dispose = gif::DisposalMethod::Keep;
        enc.write_frame(&f).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recordings_only_hold_what_changed() {
        let frame = |px: Vec<Rgba>, delay_ms| GifFrame {
            pixels: px,
            width: 4,
            height: 4,
            delay_ms,
        };
        let a = vec![[10, 20, 30, 255]; 16];
        let mut b = a.clone();
        b[5] = [200, 0, 0, 255];
        b[10] = [200, 0, 0, 255];
        let path = std::env::temp_dir().join(format!("pf-rec-{}.gif", std::process::id()));
        write_gif(
            &path,
            &[frame(a.clone(), 100), frame(b.clone(), 100), frame(b, 100)],
        )
        .unwrap();
        let mut opts = gif::DecodeOptions::new();
        opts.set_color_output(gif::ColorOutput::RGBA);
        let mut dec = opts.read_info(std::fs::File::open(&path).unwrap()).unwrap();
        let mut got = Vec::new();
        while let Some(f) = dec.read_next_frame().unwrap() {
            got.push((f.left, f.top, f.width, f.height, f.delay));
        }
        std::fs::remove_file(&path).ok();
        // the unchanged last frame lengthened the second
        assert_eq!(got, vec![(0, 0, 4, 4, 10), (1, 1, 2, 2, 20)]);
    }

    #[test]
    fn recordings_have_steps() {
        for name in RECORDINGS {
            let app = scene(name);
            assert!(recording_steps(name, &app).len() > 2, "{name}");
        }
    }

    #[test]
    fn every_scene_builds_with_clean_history() {
        for name in SCENES {
            let app = scene(name);
            // the history scene shows its steps on purpose
            assert!(name == "history" || !app.history.can_undo(), "{name}");
            assert!(app.gesture.is_none(), "{name}");
        }
    }

    #[test]
    fn staircase_only_moves_orthogonally() {
        let s = staircase(&[(0, 0), (1, 1), (2, 1)]);
        assert_eq!(s, vec![(0, 0), (1, 0), (1, 1), (2, 1)]);
    }
}
