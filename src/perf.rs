//! Speed checks: the editor's frames and its heavy operations, timed on
//! big documents. Not run with the other tests; run it (optimised) with
//!
//! ```text
//! cargo test --release perf -- --ignored --nocapture --test-threads 1
//! ```
//!
//! and compare the table with the one in docs/manual/22-speed.md.

use crate::app::App;
use crate::document::{Document, Rgba};
use crate::tools::Tool;
use eframe::egui;
use std::time::{Duration, Instant};

/// The app, driven frame by frame without a window.
struct Harness {
    ctx: egui::Context,
    app: App,
    frame: eframe::Frame,
    time: f64,
    /// Texture bytes the last frame sent to the GPU.
    uploaded: usize,
}

const SCREEN: egui::Vec2 = egui::vec2(1600.0, 1000.0);

impl Harness {
    fn new(doc: Document) -> Self {
        let mut h = Harness {
            ctx: egui::Context::default(),
            app: App::with_document(doc),
            frame: eframe::Frame::_new_kittest(),
            time: 0.0,
            uploaded: 0,
        };
        h.app.storage = None; // no autosaves to disk from the frames
        for _ in 0..3 {
            h.pass(vec![]);
        }
        h
    }

    /// One frame of the whole UI, laid out and tessellated.
    fn pass(&mut self, events: Vec<egui::Event>) -> Duration {
        self.time += 1.0 / 60.0;
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let start = Instant::now();
        let (app, frame) = (&mut self.app, &mut self.frame);
        let mut out = self.ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, frame));
        let shapes = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        let took = start.elapsed();
        std::hint::black_box(shapes);
        self.uploaded = out
            .textures_delta
            .set
            .values()
            .flatten()
            .map(|d| d.image.width() * d.image.height() * 4)
            .sum();
        out.textures_delta.clear();
        took
    }

    /// The middle of the canvas area, on screen.
    fn centre(&self) -> egui::Pos2 {
        egui::pos2(700.0, 380.0)
    }

    fn moved(p: egui::Pos2) -> egui::Event {
        egui::Event::PointerMoved(p)
    }

    fn button(p: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: p,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        }
    }

    /// Frames with the pointer moving over the canvas, nothing pressed.
    fn hover(&mut self, frames: usize) -> Vec<Duration> {
        let c = self.centre();
        (0..frames)
            .map(|i| {
                let a = i as f32 * 0.2;
                self.pass(vec![Self::moved(c + egui::vec2(a.cos(), a.sin()) * 80.0)])
            })
            .collect()
    }

    /// A stroke in a circle, one pointer move a frame.
    fn stroke(&mut self, frames: usize) -> (Vec<Duration>, usize) {
        let c = self.centre();
        let at = |i: usize| {
            let a = i as f32 * 0.15;
            c + egui::vec2(a.cos(), a.sin()) * (60.0 + i as f32)
        };
        self.pass(vec![Self::moved(at(0)), Self::button(at(0), true)]);
        assert!(
            self.app.gesture.is_some(),
            "the stroke started on the canvas"
        );
        let mut uploaded = 0;
        let times = (1..frames)
            .map(|i| {
                let t = self.pass(vec![Self::moved(at(i))]);
                uploaded = uploaded.max(self.uploaded);
                t
            })
            .collect();
        self.pass(vec![Self::button(at(frames), false)]);
        self.pass(vec![]);
        (times, uploaded)
    }

    /// One click on the canvas with the current tool; how long that frame took.
    fn click(&mut self) -> Duration {
        let c = self.centre();
        self.pass(vec![Self::moved(c)]);
        let t = self.pass(vec![Self::button(c, true)]);
        t + self.pass(vec![Self::button(c, false)])
    }
}

/// A document of `layers` layers and `frames` frames, every cel covered in
/// a pattern with some see-through pixels (so nothing is skipped as clear).
pub fn big(w: u32, h: u32, layers: usize, frames: usize) -> Document {
    let mut d = Document::new(w, h);
    for l in 1..layers {
        d.add_layer(l, format!("Layer {}", l + 1));
    }
    for f in 1..frames {
        d.add_frame(f);
    }
    for f in 0..frames {
        for l in 0..layers {
            let px = d.buffer_mut(f, l);
            for (i, p) in px.iter_mut().enumerate() {
                let (x, y) = (i as u32 % w, i as u32 / w);
                let v = (x * 7 + y * 13 + l as u32 * 31 + f as u32 * 5) as u8;
                *p = if (x / 8 + y / 8 + l as u32).is_multiple_of(3) {
                    [0, 0, 0, 0]
                } else {
                    [
                        v,
                        v.wrapping_mul(3),
                        255 - v,
                        if l == 0 { 255 } else { 200 },
                    ]
                };
            }
        }
    }
    d
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// Median and worst of some frame times, in ms.
fn summary(times: &[Duration]) -> (f64, f64) {
    let mut v: Vec<f64> = times.iter().map(|d| ms(*d)).collect();
    v.sort_by(|a, b| a.total_cmp(b));
    (v[v.len() / 2], *v.last().unwrap())
}

fn time<T>(f: impl FnOnce() -> T) -> (Duration, T) {
    let start = Instant::now();
    let out = f();
    (start.elapsed(), out)
}

struct Report(Vec<(String, String)>);

impl Report {
    fn frames(&mut self, what: &str, times: &[Duration]) {
        let (median, worst) = summary(times);
        self.line(what, format!("{median:.1} ms a frame (worst {worst:.1})"));
    }
    fn once(&mut self, what: &str, d: Duration) {
        self.line(what, format!("{:.1} ms", ms(d)));
    }
    fn line(&mut self, what: &str, result: String) {
        eprintln!("{what:<48} {result}");
        self.0.push((what.to_string(), result));
    }
}

#[test]
#[ignore = "slow; run optimised, see the module docs"]
fn speed_report() {
    let mut r = Report(Vec::new());
    let dir = std::env::temp_dir().join(format!("pf-perf-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();

    // --- a sprite: the everyday case ----------------------------------
    let mut h = Harness::new(big(64, 64, 4, 8));
    r.frames("64×64, 4 layers: idle (pointer moving)", &h.hover(60));
    r.frames("64×64, 4 layers: drawing", &h.stroke(60).0);

    // --- a big canvas ---------------------------------------------------
    let doc = big(2048, 2048, 8, 1);
    let (open, mut h) = time(|| Harness::new(doc));
    r.once("2048×2048, 8 layers: first frame", open);
    r.frames("2048×2048, 8 layers: idle", &h.hover(30));
    let (times, uploaded) = h.stroke(60);
    r.frames("2048×2048, 8 layers: drawing", &times);
    r.line(
        "2048×2048, 8 layers: most uploaded in a frame",
        format!("{} KB", uploaded / 1024),
    );
    r.once(
        "2048×2048, 8 layers: undo a stroke",
        time(|| {
            h.app.undo();
            h.pass(vec![])
        })
        .0,
    );
    h.app.redo();
    h.pass(vec![]);
    h.app.set_tool(Tool::Fill);
    h.app.layer = 0;
    r.once("2048×2048, 8 layers: fill (bucket, global)", {
        h.app.opts.fill_contiguous = false;
        h.click()
    });
    r.once(
        "2048×2048, 8 layers: undo the fill",
        time(|| {
            h.app.undo();
            h.pass(vec![])
        })
        .0,
    );
    r.once(
        "2048×2048, 8 layers: redo",
        time(|| {
            h.app.redo();
            h.pass(vec![])
        })
        .0,
    );
    r.once(
        "2048×2048, 8 layers: add a layer",
        time(|| {
            h.app.add_layer();
            h.pass(vec![])
        })
        .0,
    );
    r.once(
        "2048×2048, 8 layers: flip a layer",
        time(|| {
            h.app.flip(true);
            h.pass(vec![])
        })
        .0,
    );
    h.app.undo();
    h.app.undo();
    h.pass(vec![]);
    let doc = h.app.doc.clone();
    let (t, px) = time(|| doc.composite(0));
    r.once("2048×2048, 8 layers: composite one frame", t);
    r.once(
        "2048×2048, 8 layers: composite → texture image",
        time(|| {
            let bytes: Vec<u8> = px.iter().flatten().copied().collect();
            egui::ColorImage::from_rgba_unmultiplied([2048, 2048], &bytes)
        })
        .0,
    );
    r.once(
        "2048×2048, 8 layers: history undo alone",
        time(|| {
            let mut d = h.app.doc.clone();
            h.app.history.undo(&mut d)
        })
        .0,
    );
    h.app.dirty = true;
    r.once("2048×2048, 8 layers: full redraw frame", h.pass(vec![]));
    let p = dir.join("big.pxf");
    r.once(
        "2048×2048, 8 layers: save .pxf",
        time(|| crate::io::save_pxf(&p, &doc).unwrap()).0,
    );
    r.once(
        "2048×2048, 8 layers: open .pxf",
        time(|| crate::io::load_pxf(&p).unwrap()).0,
    );
    let st = crate::settings::Storage {
        config: dir.join("config"),
        data: dir.join("data"),
    };
    r.once(
        "2048×2048, 8 layers: autosave, written in full",
        time(|| crate::settings::write_autosave(&st, "slot", &doc, None).unwrap()).0,
    );
    let mut saver = crate::settings::Autosaver::default();
    r.once(
        "2048×2048, 8 layers: autosave, the wait while drawing",
        time(|| saver.write(&st, "slot".into(), doc.clone(), None)).0,
    );
    saver.flush();
    drop(h);

    // --- sparse layers, linked frames, rigging (M40) --------------------
    let mut doc = Document::new(2048, 2048);
    for l in 1..8 {
        doc.add_layer(l, format!("Layer {}", l + 1));
    }
    for l in 0..8 {
        // a 400×400 patch per layer, each somewhere else
        let (ox, oy) = (100 + l as u32 * 200, 300 + l as u32 * 150);
        let px = doc.buffer_mut(0, l);
        for y in oy..oy + 400 {
            for x in ox..ox + 400 {
                px[(y * 2048 + x) as usize] = [x as u8, y as u8, l as u8 * 30, 220];
            }
        }
    }
    for f in 1..8 {
        doc.duplicate_frame_linked(f - 1); // every layer linked…
    }
    let mut h = Harness::new(doc);
    h.app.onion = false;
    h.app.dirty = true;
    r.once(
        "2048×2048, 8 sparse layers: full redraw frame",
        h.pass(vec![]),
    );
    for f in 1..8 {
        // …except the top one, which moves a little each frame
        h.app.doc.unlink(f, 7);
        let px = h.app.doc.buffer_mut(f, 7);
        px.rotate_right(f * 9);
    }
    h.app.set_frame(0);
    h.app.dirty = true;
    h.pass(vec![]);
    let steps: Vec<Duration> = (1..8)
        .map(|f| {
            h.app.set_frame(f);
            h.pass(vec![])
        })
        .collect();
    r.frames(
        "2048×2048, 8 sparse layers, linked frames: next frame",
        &steps,
    );
    r.once(
        "2048×2048, 8 sparse layers: add a layer",
        time(|| {
            h.app.add_layer();
            h.pass(vec![])
        })
        .0,
    );
    h.app.doc.layers[0].pivot = Some((300, 500));
    r.once(
        "2048×2048, 8 sparse layers: pose a part (RotSprite)",
        time(|| {
            let how = crate::transform::Resample::RotSprite;
            let mut cache = crate::rig::UpCache::new();
            h.app.doc.set_pose(0, 0, (300, 0, 0), how, &mut cache);
        })
        .0,
    );
    drop(h);

    // --- a long animation -----------------------------------------------
    let mut h = Harness::new(big(256, 256, 12, 120));
    r.frames("256×256, 12 layers, 120 frames: idle", &h.hover(30));
    h.app.onion = true;
    h.app.dirty = true;
    r.frames(
        "256×256, 12 layers, 120 frames: drawing, onion skin",
        &h.stroke(40).0,
    );
    h.app.onion = false;
    let now = h.time;
    h.app.toggle_playback(now);
    let playing: Vec<Duration> = (0..60).map(|_| h.pass(vec![])).collect();
    h.app.stop_playback();
    r.frames("256×256, 12 layers, 120 frames: playing", &playing);
    let doc = h.app.doc.clone();
    let frames: Vec<usize> = (0..doc.frames.len()).collect();
    r.once(
        "256×256, 12 layers, 120 frames: export packed sheet",
        time(|| {
            let o = crate::sheet::SheetOptions {
                pack: true,
                trim: true,
                ..Default::default()
            };
            crate::sheet::sheet_files(&doc, &frames, &o, true, "a", "a.png").unwrap()
        })
        .0,
    );
    r.once(
        "256×256, 12 layers, 120 frames: export GIF",
        time(|| {
            crate::io::ExportKind::Gif
                .encode(&doc, &crate::anim::sequence(&doc, None), 1)
                .unwrap()
        })
        .0,
    );
    for kind in [crate::io::ExportKind::Apng, crate::io::ExportKind::Webp] {
        r.once(
            &format!("256×256, 12 layers, 120 frames: export {}", kind.ext()),
            time(|| {
                kind.encode(&doc, &crate::anim::sequence(&doc, None), 1)
                    .unwrap()
            })
            .0,
        );
    }
    drop(h);

    // --- the biggest canvas ---------------------------------------------
    let doc = big(4096, 4096, 2, 1);
    let (open, mut h) = time(|| Harness::new(doc));
    r.once("4096×4096, 2 layers: first frame", open);
    r.frames("4096×4096, 2 layers: idle", &h.hover(20));
    r.frames("4096×4096, 2 layers: drawing", &h.stroke(30).0);

    std::fs::remove_dir_all(&dir).ok();
    let table: String =
        r.0.iter()
            .map(|(a, b)| format!("| {a} | {b} |\n"))
            .collect();
    if let Ok(out) = std::env::var("PF_PERF_OUT") {
        std::fs::write(out, table).unwrap();
    }
}

/// The harness itself works (so the report can't silently time nothing).
#[test]
fn the_harness_draws_on_the_canvas() {
    let mut h = Harness::new(Document::new(32, 32));
    let before = h.app.doc.composite(0);
    h.stroke(10);
    assert_ne!(h.app.doc.composite(0), before, "the stroke drew");
    assert!(h.app.gesture.is_none(), "and finished");
    let _: &[Rgba] = &before;
}

/// Undoing a small stroke on a big canvas redraws the stroke's area, not
/// the whole canvas; anything structural still redraws everything.
#[test]
fn undoing_a_stroke_redraws_only_its_area() {
    let mut h = Harness::new(Document::new(1024, 1024));
    let before = h.app.doc.composite(0);
    h.stroke(6);
    let drawn = h.app.doc.composite(0);
    assert_ne!(drawn, before);

    h.app.undo();
    assert!(
        !h.app.dirty && h.app.damage.is_some(),
        "a patch: just its area"
    );
    h.pass(vec![]);
    let full = 1024 * 1024 * 4;
    assert!(
        h.uploaded > 0 && h.uploaded < full / 4,
        "sent {} bytes",
        h.uploaded
    );
    assert_eq!(h.app.doc.composite(0), before);

    h.app.redo();
    h.pass(vec![]);
    assert!(h.uploaded < full / 4);
    assert_eq!(h.app.doc.composite(0), drawn);

    // a structural step that changes nothing on screen sends nothing
    h.app.add_layer();
    assert!(h.app.recheck && !h.app.dirty);
    h.pass(vec![]);
    // (a glyph or two of the new layer's name may go to the font texture)
    assert!(
        h.uploaded < 4096,
        "a blank new layer: no redraw ({} bytes)",
        h.uploaded
    );
    h.app.undo();
    h.pass(vec![]);
    assert!(
        h.uploaded < 4096,
        "and undoing it: none either ({} bytes)",
        h.uploaded
    );
    assert_eq!(h.app.doc.composite(0), drawn);
}

#[test]
fn another_frame_redraws_only_what_differs() {
    // two frames, the background linked, a small sprite moved
    let mut doc = big(512, 512, 2, 1);
    doc.add_frame(1);
    doc.frames[1].cels[0] = doc.frames[0].cels[0];
    let mut px = vec![[0, 0, 0, 0]; 512 * 512];
    px[100 * 512 + 100] = [255, 0, 0, 255];
    doc.images[doc.frames[1].cels[1].image] = std::sync::Arc::new(px);
    let blank = doc.frames[1].cels[1].image;
    let mut px = vec![[0, 0, 0, 0]; 512 * 512];
    px[100 * 512 + 120] = [255, 0, 0, 255];
    doc.images[doc.frames[0].cels[1].image] = std::sync::Arc::new(px);
    assert_ne!(blank, doc.frames[0].cels[1].image);
    let mut h = Harness::new(doc);
    h.app.onion = false;
    h.app.dirty = true;
    h.pass(vec![]);
    h.app.set_frame(1);
    assert!(!h.app.dirty);
    h.pass(vec![]);
    assert!(
        h.uploaded > 0 && h.uploaded <= 21 * 4 * 2,
        "sent {} bytes",
        h.uploaded
    );
    assert_eq!(h.app.frame, 1);
}
