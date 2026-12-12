//! Scripts: small programs in [Rhai](https://rhai.rs) that edit the
//! sprite. A script sees the document through one value, `sprite`, and
//! can read and write pixels, layers, frames and the palette. It can't
//! touch files or the network, and a runaway loop is stopped.
//!
//! Colours are whole numbers `0xRRGGBBAA` (so `0xff0000ff` is opaque red),
//! made and taken apart with `rgba`, `red`, `alpha` and friends.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use rhai::{Array, Dynamic, Engine, EvalAltResult, Scope, INT};

use crate::document::{Document, Rgba};
use crate::selection::Sel;

/// The most steps a script may take before it's stopped.
pub const MAX_OPERATIONS: u64 = 500_000_000;

/// What a script works on.
pub(crate) struct State {
    pub doc: Document,
    pub frame: usize,
    pub layer: usize,
    pub selection: Option<Sel>,
    pub changed: bool,
    /// The script selected something, or deselected.
    pub selection_changed: bool,
}

/// The `sprite` value scripts see.
#[derive(Clone)]
pub(crate) struct Sprite(pub Rc<RefCell<State>>);

pub fn to_int(c: Rgba) -> INT {
    ((c[0] as INT) << 24) | ((c[1] as INT) << 16) | ((c[2] as INT) << 8) | c[3] as INT
}

pub fn from_int(v: INT) -> Rgba {
    [(v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8, v as u8]
}

fn byte(v: INT) -> INT {
    v.clamp(0, 255)
}

impl Sprite {
    fn index(&self, x: INT, y: INT) -> Option<usize> {
        let s = self.0.borrow();
        (x >= 0 && y >= 0 && (x as u32) < s.doc.width && (y as u32) < s.doc.height)
            .then(|| (y as u32 * s.doc.width + x as u32) as usize)
    }

    pub(crate) fn cel(&self, frame: INT, layer: INT) -> Result<(usize, usize), Box<EvalAltResult>> {
        let s = self.0.borrow();
        let (nf, nl) = (s.doc.frames.len() as INT, s.doc.layers.len() as INT);
        if !(0..nf).contains(&frame) {
            return Err(format!("there's no frame {frame} (frames are 0 to {})", nf - 1).into());
        }
        if !(0..nl).contains(&layer) {
            return Err(format!("there's no layer {layer} (layers are 0 to {})", nl - 1).into());
        }
        Ok((frame as usize, layer as usize))
    }

    /// [`Self::cel`], for a layer that has pixels (not a group).
    pub(crate) fn pixels(
        &self,
        frame: INT,
        layer: INT,
    ) -> Result<(usize, usize), Box<EvalAltResult>> {
        let (f, l) = self.cel(frame, layer)?;
        if self.0.borrow().doc.layers[l].group {
            return Err(format!("layer {l} is a group: it has no pixels of its own").into());
        }
        Ok((f, l))
    }

    fn get_at(
        &mut self,
        x: INT,
        y: INT,
        frame: INT,
        layer: INT,
    ) -> Result<INT, Box<EvalAltResult>> {
        let (f, l) = self.pixels(frame, layer)?;
        Ok(match self.index(x, y) {
            Some(i) => to_int(self.0.borrow().doc.buffer(f, l)[i]),
            None => 0,
        })
    }

    fn set_at(
        &mut self,
        x: INT,
        y: INT,
        c: INT,
        frame: INT,
        layer: INT,
    ) -> Result<(), Box<EvalAltResult>> {
        let (f, l) = self.pixels(frame, layer)?;
        if let Some(i) = self.index(x, y) {
            let mut s = self.0.borrow_mut();
            let c = from_int(c);
            let buf = s.doc.buffer_mut(f, l);
            if buf[i] != c {
                buf[i] = c;
                s.changed = true;
            }
        }
        Ok(())
    }

    pub(crate) fn here(&self) -> (INT, INT) {
        let s = self.0.borrow();
        (s.frame as INT, s.layer as INT)
    }
}

fn engine(
    log: Rc<RefCell<Vec<String>>>,
    max_operations: u64,
    folder: Option<std::path::PathBuf>,
) -> Engine {
    let mut e = Engine::new();
    e.set_max_operations(max_operations);
    // Rhai's defaults (16 levels inside a function in debug builds) stop
    // ordinary helper functions with “exceeds maximum complexity”
    e.set_max_expr_depths(256, 128);
    // `import` reads only scripts in the script's own folder (Rhai's own
    // resolver would read any file)
    e.set_module_resolver(crate::script_import::Folder(folder));
    e.set_max_call_levels(64);
    e.set_max_array_size(64 * 1024 * 1024);
    e.set_max_string_size(1024 * 1024);
    let out = log.clone();
    e.on_print(move |s| out.borrow_mut().push(s.to_string()));
    e.on_debug(move |s, _, _| log.borrow_mut().push(s.to_string()));

    e.register_type_with_name::<Sprite>("Sprite");
    crate::script_api::register(&mut e);
    e.register_get("width", |s: &mut Sprite| s.0.borrow().doc.width as INT);
    e.register_get("height", |s: &mut Sprite| s.0.borrow().doc.height as INT);
    e.register_get("frames", |s: &mut Sprite| {
        s.0.borrow().doc.frames.len() as INT
    });
    e.register_get("layers", |s: &mut Sprite| {
        s.0.borrow().doc.layers.len() as INT
    });
    e.register_get("frame", |s: &mut Sprite| s.0.borrow().frame as INT);
    e.register_get("layer", |s: &mut Sprite| s.0.borrow().layer as INT);
    e.register_set(
        "frame",
        |s: &mut Sprite, f: INT| -> Result<(), Box<EvalAltResult>> {
            let (f, _) = s.cel(f, 0)?;
            s.0.borrow_mut().frame = f;
            Ok(())
        },
    );
    e.register_set(
        "layer",
        |s: &mut Sprite, l: INT| -> Result<(), Box<EvalAltResult>> {
            let (_, l) = s.cel(0, l)?;
            s.0.borrow_mut().layer = l;
            Ok(())
        },
    );
    e.register_get("has_selection", |s: &mut Sprite| {
        s.0.borrow().selection.is_some()
    });
    e.register_fn("selected", |s: &mut Sprite, x: INT, y: INT| {
        let st = s.0.borrow();
        st.selection
            .as_ref()
            .is_none_or(|sel| sel.contains((x as i32, y as i32)))
    });

    e.register_fn("get", |s: &mut Sprite, x: INT, y: INT| {
        let (f, l) = s.here();
        s.get_at(x, y, f, l)
    });
    e.register_fn("get", Sprite::get_at);
    e.register_fn("set", |s: &mut Sprite, x: INT, y: INT, c: INT| {
        let (f, l) = s.here();
        s.set_at(x, y, c, f, l)
    });
    e.register_fn("set", Sprite::set_at);
    e.register_fn("pixel", |s: &mut Sprite, x: INT, y: INT| {
        match s.index(x, y) {
            Some(i) => {
                let st = s.0.borrow();
                to_int(st.doc.composite_at(st.frame, i))
            }
            None => 0,
        }
    });
    e.register_fn(
        "fill",
        |s: &mut Sprite, c: INT| -> Result<(), Box<EvalAltResult>> {
            let (f, l) = {
                let st = s.0.borrow();
                (st.frame as INT, st.layer as INT)
            };
            let (f, l) = s.pixels(f, l)?;
            let mut st = s.0.borrow_mut();
            st.doc.buffer_mut(f, l).fill(from_int(c));
            st.changed = true;
            Ok(())
        },
    );

    e.register_get("palette", |s: &mut Sprite| -> Array {
        s.0.borrow()
            .doc
            .palette
            .iter()
            .map(|c| Dynamic::from(to_int(*c)))
            .collect()
    });
    e.register_set(
        "palette",
        |s: &mut Sprite, colours: Array| -> Result<(), Box<EvalAltResult>> {
            let mut pal = Vec::new();
            for c in colours {
                let v = c
                    .as_int()
                    .map_err(|t| format!("a palette colour must be a number, not {t}"))?;
                pal.push(from_int(v));
            }
            if pal.is_empty() || pal.len() > 256 {
                return Err("a palette has 1 to 256 colours".into());
            }
            let mut st = s.0.borrow_mut();
            st.doc.palette = pal;
            st.changed = true;
            Ok(())
        },
    );

    e.register_fn("add_layer", |s: &mut Sprite, name: &str| -> INT {
        let mut st = s.0.borrow_mut();
        let at = st.doc.layers.len();
        st.doc.add_layer(at, name);
        st.changed = true;
        at as INT
    });
    e.register_fn("add_frame", |s: &mut Sprite| -> INT {
        let mut st = s.0.borrow_mut();
        let at = st.doc.frames.len();
        st.doc.add_frame(at);
        st.changed = true;
        at as INT
    });
    e.register_fn(
        "duration",
        |s: &mut Sprite, f: INT| -> Result<INT, Box<EvalAltResult>> {
            let (f, _) = s.cel(f, 0)?;
            Ok(s.0.borrow().doc.frames[f].delay_ms as INT)
        },
    );
    e.register_fn(
        "set_duration",
        |s: &mut Sprite, f: INT, ms: INT| -> Result<(), Box<EvalAltResult>> {
            let (f, _) = s.cel(f, 0)?;
            let mut st = s.0.borrow_mut();
            let ms = ms.clamp(10, 10_000) as u32;
            if st.doc.frames[f].delay_ms != ms {
                st.doc.frames[f].delay_ms = ms;
                st.changed = true;
            }
            Ok(())
        },
    );
    e.register_fn(
        "layer_name",
        |s: &mut Sprite, l: INT| -> Result<String, Box<EvalAltResult>> {
            let (_, l) = s.cel(0, l)?;
            Ok(s.0.borrow().doc.layers[l].name.clone())
        },
    );
    e.register_fn(
        "is_group",
        |s: &mut Sprite, l: INT| -> Result<bool, Box<EvalAltResult>> {
            let (_, l) = s.cel(0, l)?;
            Ok(s.0.borrow().doc.layers[l].group)
        },
    );
    e.register_fn(
        "rename_layer",
        |s: &mut Sprite, l: INT, name: &str| -> Result<(), Box<EvalAltResult>> {
            let (_, l) = s.cel(0, l)?;
            let mut st = s.0.borrow_mut();
            st.doc.layers[l].name = name.to_string();
            st.changed = true;
            Ok(())
        },
    );

    e.register_fn("rgba", |r: INT, g: INT, b: INT, a: INT| {
        (byte(r) << 24) | (byte(g) << 16) | (byte(b) << 8) | byte(a)
    });
    e.register_fn("rgb", |r: INT, g: INT, b: INT| {
        (byte(r) << 24) | (byte(g) << 16) | (byte(b) << 8) | 255
    });
    e.register_fn("red", |c: INT| (c >> 24) & 255);
    e.register_fn("green", |c: INT| (c >> 16) & 255);
    e.register_fn("blue", |c: INT| (c >> 8) & 255);
    e.register_fn("alpha", |c: INT| c & 255);
    e.register_fn("hex", |c: INT| {
        let [r, g, b, a] = from_int(c);
        format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
    });
    e.register_fn("colour", |s: &str| -> Result<INT, Box<EvalAltResult>> {
        let h = s.trim_start_matches('#');
        let v = INT::from_str_radix(h, 16).map_err(|_| format!("\"{s}\" isn't a colour"))?;
        match h.len() {
            6 => Ok((v << 8) | 255),
            8 => Ok(v),
            _ => Err(format!("\"{s}\" isn't a colour: use #rrggbb or #rrggbbaa").into()),
        }
    });
    e.register_fn("mix", |a: INT, b: INT, t: rhai::FLOAT| {
        let t = t.clamp(0.0, 1.0);
        let (a, b) = (from_int(a), from_int(b));
        let ch = |i: usize| {
            (a[i] as rhai::FLOAT + (b[i] as rhai::FLOAT - a[i] as rhai::FLOAT) * t).round() as u8
        };
        to_int([ch(0), ch(1), ch(2), ch(3)])
    });
    e
}

/// What running a script did.
pub struct Outcome {
    /// The edited document, if the script changed anything.
    pub doc: Option<Document>,
    /// What it printed.
    pub log: Vec<String>,
    /// The selection it left, if it selected or deselected.
    pub selection: Option<Option<Sel>>,
}

/// What a script is given besides the sprite: its params (any it doesn't
/// get take their defaults) and the event a plugin runs for.
#[derive(Clone, Debug, Default)]
pub struct Vars {
    pub params: Vec<(String, crate::script_params::Value)>,
    pub event: String,
    /// The folder `import "name"` looks in: the script's own (see
    /// [`crate::script_import`]).
    pub folder: Option<std::path::PathBuf>,
}

/// Run `source` on a copy of `doc`. `frame`, `layer` and `selection` are
/// what the script starts with as `sprite.frame` and so on.
#[cfg(test)]
pub fn run(
    source: &str,
    doc: &Document,
    frame: usize,
    layer: usize,
    selection: Option<Sel>,
) -> Result<Outcome, (String, Vec<String>)> {
    run_with(source, doc, (frame, layer), selection, &Vars::default())
}

/// [`run`], with params and an event.
pub fn run_with(
    source: &str,
    doc: &Document,
    here: (usize, usize),
    selection: Option<Sel>,
    vars: &Vars,
) -> Result<Outcome, (String, Vec<String>)> {
    run_limited(source, doc, here, selection, vars, MAX_OPERATIONS)
}

/// [`run_with`], stopping after `max_operations` steps.
pub fn run_limited(
    source: &str,
    doc: &Document,
    (frame, layer): (usize, usize),
    selection: Option<Sel>,
    vars: &Vars,
    max_operations: u64,
) -> Result<Outcome, (String, Vec<String>)> {
    let mut params = rhai::Map::new();
    for p in ScriptInfo::parse(source, "", ScriptSource::Text(String::new())).params {
        params.insert(p.name.as_str().into(), p.default.to_dynamic());
    }
    for (name, v) in &vars.params {
        params.insert(name.as_str().into(), v.to_dynamic());
    }
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut engine = engine(log.clone(), max_operations, vars.folder.clone());
    // the scope's constants don't reach inside functions: answer for
    // them everywhere (read-only, like constants)
    let (p, ev) = (params.clone(), vars.event.clone());
    // Rhai flags on_var with #[deprecated] to say it's "volatile" (may
    // change in a later Rhai), not that it's going away
    #[allow(deprecated)]
    engine.on_var(move |name, _, _| {
        Ok(match name {
            "CLEAR" => Some(Dynamic::from(0 as INT)),
            "params" => Some(Dynamic::from_map(p.clone())),
            "event" => Some(Dynamic::from(ev.clone())),
            _ => None,
        })
    });
    let ast = crate::script_import::compile(&engine, source, vars.folder.as_deref())
        .map_err(|e| (e, Vec::new()))?;
    let state = Rc::new(RefCell::new(State {
        doc: doc.clone(),
        frame,
        layer,
        selection,
        changed: false,
        selection_changed: false,
    }));
    let mut scope = Scope::new();
    scope.push("sprite", Sprite(state.clone()));
    scope.push_constant("CLEAR", 0 as INT);
    scope.push_constant("params", params);
    scope.push_constant("event", vars.event.clone());
    let result = engine.run_ast_with_scope(&mut scope, &ast);
    drop(scope);
    let log = log.take();
    if let Err(e) = result {
        return Err((describe(&e), log));
    }
    let state = Rc::try_unwrap(state)
        .map(RefCell::into_inner)
        .map_err(|_| ("the script kept hold of the sprite".to_string(), Vec::new()))?;
    Ok(Outcome {
        selection: state.selection_changed.then_some(state.selection),
        doc: state.changed.then_some(state.doc),
        log,
    })
}

/// Something wrong with a script before it runs: a header line it can't
/// read, or a syntax error, with the line (from 1) when known.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub line: Option<usize>,
    pub message: String,
}

/// Look a script over without running it.
pub fn check(source: &str) -> Vec<Problem> {
    let info = ScriptInfo::parse(source, "", ScriptSource::Text(String::new()));
    let mut found: Vec<Problem> = info
        .problems
        .into_iter()
        .map(|message| Problem {
            line: None,
            message,
        })
        .collect();
    let engine = engine(Rc::new(RefCell::new(Vec::new())), MAX_OPERATIONS, None);
    if let Err(e) = engine.compile(source) {
        found.push(Problem {
            line: e.1.line(),
            message: e.0.to_string(),
        });
    }
    found
}

/// The line an error message points at (Rhai ends them “(line 3,
/// position 5)”).
pub fn error_line(message: &str) -> Option<usize> {
    let at = message.rfind("line ")? + 5;
    let digits: String = message[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

fn describe(e: &EvalAltResult) -> String {
    match e {
        EvalAltResult::ErrorTooManyOperations(_) => {
            "the script ran too long and was stopped (an endless loop?)".into()
        }
        e => e.to_string(),
    }
}

/// A script file: its name and description come from comment lines at the
/// top, `// name: …` and `// about: …`, as do its params (`// param: …`,
/// see [`crate::script_params`]) and, for a plugin, its events (`// on: …`).
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptInfo {
    pub name: String,
    pub about: String,
    pub source: ScriptSource,
    pub params: Vec<crate::script_params::Param>,
    /// The events it runs on by itself (see [`crate::plugins`]).
    pub events: Vec<String>,
    /// Header lines it couldn't read, and why.
    pub problems: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ScriptSource {
    File(PathBuf),
    /// One of the examples built into Pixel Forge.
    Builtin(&'static str),
    /// A script's text, as the browser hands it over.
    Text(String),
}

impl ScriptInfo {
    pub fn parse(text: &str, fallback: &str, source: ScriptSource) -> Self {
        let mut name = fallback.to_string();
        let mut about = String::new();
        let (mut params, mut events, mut problems) = (Vec::new(), Vec::new(), Vec::new());
        for line in text
            .lines()
            .take_while(|l| l.trim_start().starts_with("//"))
        {
            let l = line.trim_start().trim_start_matches('/').trim();
            if let Some(v) = l.strip_prefix("name:") {
                name = v.trim().to_string();
            } else if let Some(v) = l.strip_prefix("about:") {
                about = v.trim().to_string();
            } else if let Some(v) = l.strip_prefix("param:") {
                match crate::script_params::parse_param(v) {
                    Ok(p) => params.push(p),
                    Err(e) => problems.push(format!("param “{}”: {e}", v.trim())),
                }
            } else if let Some(v) = l.strip_prefix("on:") {
                for e in v.split(',').map(str::trim).filter(|e| !e.is_empty()) {
                    if crate::plugins::EVENTS.iter().any(|(n, _)| *n == e) {
                        events.push(e.to_string());
                    } else {
                        problems.push(format!("“{e}” isn't an event"));
                    }
                }
            }
        }
        Self {
            name,
            about,
            source,
            params,
            events,
            problems,
        }
    }

    /// The folder a file script's imports come from.
    pub fn folder(&self) -> Option<std::path::PathBuf> {
        match &self.source {
            ScriptSource::File(p) => p.parent().map(|d| d.to_path_buf()),
            _ => None,
        }
    }

    pub fn text(&self) -> Result<String, String> {
        match &self.source {
            ScriptSource::Builtin(s) => Ok((*s).to_string()),
            ScriptSource::Text(s) => Ok(s.clone()),
            ScriptSource::File(p) => crate::platform::read(p)
                .ok_or_else(|| format!("{} can't be read", p.display()))
                .and_then(|b| String::from_utf8(b).map_err(|_| "it isn't text".to_string())),
        }
    }
}

/// The examples that come with Pixel Forge.
pub fn examples() -> Vec<ScriptInfo> {
    [
        ("invert", include_str!("../scripts/examples/invert.rhai")),
        (
            "drop-shadow",
            include_str!("../scripts/examples/drop-shadow.rhai"),
        ),
        (
            "grayscale",
            include_str!("../scripts/examples/grayscale.rhai"),
        ),
        (
            "checkerboard",
            include_str!("../scripts/examples/checkerboard.rhai"),
        ),
        (
            "palette-report",
            include_str!("../scripts/examples/palette-report.rhai"),
        ),
        ("noise", include_str!("../scripts/examples/noise.rhai")),
    ]
    .into_iter()
    .map(|(n, t)| ScriptInfo::parse(t, n, ScriptSource::Builtin(t)))
    .collect()
}

/// The `.rhai` files in `dir`, by name (in the browser, the ones saved
/// in its storage).
pub fn scan(dir: &Path) -> Vec<ScriptInfo> {
    let mut found: Vec<ScriptInfo> = crate::platform::list(dir)
        .into_iter()
        .map(|n| dir.join(n))
        .filter(|p| p.extension().is_some_and(|x| x == "rhai"))
        .filter_map(|p| {
            let text = String::from_utf8(crate::platform::read(&p)?).ok()?;
            let stem = p.file_stem()?.to_string_lossy().into_owned();
            Some(ScriptInfo::parse(&text, &stem, ScriptSource::File(p)))
        })
        .collect();
    found.sort_by_key(|s| s.name.to_lowercase());
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgba = [255, 0, 0, 255];

    fn doc() -> Document {
        let mut d = Document::new(3, 2);
        d.buffer_mut(0, 0)[0] = RED;
        d
    }

    fn ok(src: &str, d: &Document) -> Outcome {
        run(src, d, 0, 0, None).unwrap_or_else(|(e, _)| panic!("{e}"))
    }

    #[test]
    fn colours_are_rrggbbaa_numbers() {
        assert_eq!(to_int(RED), 0xff0000ff);
        assert_eq!(from_int(0x11223344), [0x11, 0x22, 0x33, 0x44]);
        let out = ok(
            r##"print(hex(rgba(1, 2, 300, -5)));
               print(red(colour("#102030")));
               print(alpha(colour("#10203040")));
               print(hex(mix(rgb(0, 0, 0), rgb(255, 255, 255), 0.5)));"##,
            &doc(),
        );
        assert_eq!(out.log, ["#0102ff00", "16", "64", "#808080ff"]);
        assert!(out.doc.is_none(), "nothing changed");
    }

    #[test]
    fn reads_and_writes_pixels() {
        let out = ok(
            r##"
            for y in 0..sprite.height {
                for x in 0..sprite.width {
                    let c = sprite.get(x, y);
                    if alpha(c) == 0 { sprite.set(x, y, rgb(0, 0, 255)); }
                }
            }
            sprite.set(99, 99, rgb(1, 1, 1)); // off the canvas: ignored
            print(sprite.width * sprite.height);
            "##,
            &doc(),
        );
        let d = out.doc.unwrap();
        assert_eq!(d.buffer(0, 0)[0], RED);
        assert_eq!(d.buffer(0, 0)[5], [0, 0, 255, 255]);
        assert_eq!(out.log, ["6"]);
    }

    #[test]
    fn layers_frames_and_palette() {
        let out = ok(
            r##"
            let l = sprite.add_layer("Shadow");
            let f = sprite.add_frame();
            sprite.set(1, 1, rgb(9, 9, 9), f, l);
            sprite.layer = l;
            sprite.frame = f;
            print(sprite.get(1, 1) == rgb(9, 9, 9));
            print(sprite.layer_name(l));
            sprite.palette = [rgb(1, 2, 3), colour("#ffffff")];
            print(sprite.palette.len());
            "##,
            &doc(),
        );
        assert_eq!(out.log, ["true", "Shadow", "2"]);
        let d = out.doc.unwrap();
        assert_eq!((d.layers.len(), d.frames.len()), (2, 2));
        assert_eq!(d.palette, vec![[1, 2, 3, 255], [255, 255, 255, 255]]);
    }

    #[test]
    fn selection_and_composite() {
        let sel = Sel::rect(1, 0, 1, 1);
        let out = run(
            "print(sprite.has_selection); print(sprite.selected(0, 0)); \
             print(sprite.selected(1, 0)); print(hex(sprite.pixel(0, 0)));",
            &doc(),
            0,
            0,
            Some(sel),
        )
        .unwrap_or_else(|(e, _)| panic!("{e}"));
        assert_eq!(out.log, ["true", "false", "true", "#ff0000ff"]);
    }

    #[test]
    fn params_and_events_reach_the_script() {
        let src = "// param: n int 0..9 = 4\n// param: c colour = #ff0000\nprint(`${params.n} ${hex(params.c)} [${event}]`);";
        let out = ok(src, &doc());
        assert_eq!(out.log, vec!["4 #ff0000ff []"], "defaults");
        let vars = Vars {
            params: vec![("n".into(), crate::script_params::Value::Int(7))],
            event: "save".into(),
            folder: None,
        };
        let out = run_with(src, &doc(), (0, 0), None, &vars).unwrap();
        assert_eq!(out.log, vec!["7 #ff0000ff [save]"]);
        let info = ScriptInfo::parse(
            "// on: save, draw, lunch\n// param: x bogus",
            "s",
            ScriptSource::Text(String::new()),
        );
        assert_eq!(info.events, vec!["save", "draw"]);
        assert_eq!(info.problems.len(), 2);
    }

    #[test]
    fn frame_durations() {
        let out = ok("sprite.set_duration(0, sprite.duration(0) * 3);", &doc());
        assert_eq!(out.doc.unwrap().frames[0].delay_ms, 300);
    }

    #[test]
    fn plugin_examples_parse_and_run() {
        for (name, text) in [
            (
                "count",
                include_str!("../scripts/examples/plugins/count-colours-on-save.rhai"),
            ),
            (
                "hold",
                include_str!("../scripts/examples/plugins/hold-new-frames.rhai"),
            ),
        ] {
            let info = ScriptInfo::parse(text, name, ScriptSource::Text(String::new()));
            assert!(
                !info.events.is_empty() && info.problems.is_empty(),
                "{name}"
            );
            run(text, &doc(), 0, 0, None).unwrap_or_else(|e| panic!("{name}: {}", e.0));
        }
    }

    #[test]
    fn errors_say_where_and_loops_stop() {
        let (e, log) = run("print(\"hi\");\nsprite.layer = 7;", &doc(), 0, 0, None)
            .err()
            .unwrap();
        assert!(e.contains("no layer 7") && e.contains("line 2"), "{e}");
        assert_eq!(log, ["hi"], "output before the error is kept");
        let (e, _) = run_limited(
            "let x = 0; loop { x += 1; }",
            &doc(),
            (0, 0),
            None,
            &Vars::default(),
            10_000,
        )
        .err()
        .unwrap();
        assert!(e.contains("ran too long"), "{e}");
        let (e, _) = run("let = ;", &doc(), 0, 0, None).err().unwrap();
        assert!(e.contains("line 1"), "{e}");
    }

    #[test]
    fn examples_parse_and_run() {
        let ex = examples();
        assert_eq!(ex.len(), 6);
        for s in &ex {
            assert!(!s.about.is_empty(), "{} needs an about line", s.name);
            let text = s.text().unwrap();
            if let Err((e, _)) = run(&text, &crate::devshot::demo_document(), 0, 0, None) {
                panic!("{}: {e}", s.name);
            }
        }
        assert_eq!(ex[0].name, "Invert colours");
    }

    #[test]
    fn script_files_are_listed_by_name() {
        let dir = std::env::temp_dir().join(format!("pf-scripts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("b.rhai"), "// name: Zebra\n// about: stripes\n").unwrap();
        std::fs::write(dir.join("a.rhai"), "print(1);").unwrap();
        std::fs::write(dir.join("notes.txt"), "").unwrap();
        let found = scan(&dir);
        let names: Vec<&str> = found.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["a", "Zebra"]);
        assert_eq!(found[1].about, "stripes");
    }

    #[test]
    fn helpers_can_nest_as_deep_as_ordinary_code() {
        // failed with “exceeds maximum complexity” at Rhai's debug defaults
        let src = "fn f(n) { for i in 0..2 { if n > 0 { for j in 0..1 { if i == 0 { \
                   let x = if n > 1 { if j == 0 { n } else { 0 } } else { 1 }; return x; } } } } 0 }
                   print(f(3));";
        let out = run(src, &Document::new(1, 1), 0, 0, None).unwrap();
        assert_eq!(out.log, ["3"]);
    }

    #[test]
    fn imports_come_from_the_scripts_folder_only() {
        let dir = std::env::temp_dir().join(format!("pf-import-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("kit.rhai"),
            "import \"base\";\nfn dot(x) { this.set(x, 0, red_ish()); }",
        )
        .unwrap();
        std::fs::write(dir.join("base.rhai"), "fn red_ish() { rgb(200, 0, 0) }").unwrap();
        std::fs::write(dir.join("loop.rhai"), "import \"loop\";").unwrap();
        let vars = Vars {
            folder: Some(dir.clone()),
            ..Default::default()
        };
        let doc = Document::new(3, 1);
        // merged: methods with `this`, and what kit imports too
        let out = run_with("import \"kit\";\nsprite.dot(1);", &doc, (0, 0), None, &vars).unwrap();
        assert_eq!(out.doc.unwrap().buffer(0, 0)[1], [200, 0, 0, 255]);
        // Rhai's namespaced form
        let out = run_with(
            "import \"base\" as b;\nsprite.set(2, 0, b::red_ish());",
            &doc,
            (0, 0),
            None,
            &vars,
        )
        .unwrap();
        assert_eq!(out.doc.unwrap().buffer(0, 0)[2], [200, 0, 0, 255]);
        // nothing outside the folder, no folder, no loops
        for src in [
            "import \"../kit\" as k;",
            "import \"/etc/kit\";",
            "import \"missing\";",
            "import \"loop\";",
        ] {
            assert!(run_with(src, &doc, (0, 0), None, &vars).is_err(), "{src}");
        }
        assert!(run_with("import \"kit\";", &doc, (0, 0), None, &Vars::default()).is_err());
        assert!(run_with("import \"kit\" as k;", &doc, (0, 0), None, &Vars::default()).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The Ember Hollow example's scripts all compile with their kit, and
    /// the small ones run (the big screens are built by its build.sh).
    #[test]
    fn the_example_kit_builds() {
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/ember-hollow/scripts");
        let vars = Vars {
            folder: Some(dir.clone()),
            ..Default::default()
        };
        let engine = engine(
            Rc::new(RefCell::new(Vec::new())),
            MAX_OPERATIONS,
            Some(dir.clone()),
        );
        let mut seen = 0;
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "rhai") || path.file_stem().unwrap() == "kit" {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            crate::script_import::compile(&engine, &text, Some(&dir))
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let size: Vec<u32> = text
                .lines()
                .next()
                .unwrap()
                .split_whitespace()
                .skip(2)
                .map(|n| n.parse().unwrap())
                .collect();
            if size[0] * size[1] <= 16 * 16 {
                let out = run_with(&text, &Document::new(size[0], size[1]), (0, 0), None, &vars)
                    .unwrap_or_else(|(e, _)| panic!("{}: {e}", path.display()));
                assert!(out.doc.is_some(), "{} drew nothing", path.display());
            }
            seen += 1;
        }
        assert!(seen >= 12, "{seen}");
    }

    #[test]
    fn functions_see_clear_params_and_event() {
        let src =
            "// param: n int 0..9 = 4\nfn f() { `${CLEAR} ${params.n} ${event}` }\nprint(f());";
        let vars = Vars {
            event: "save".into(),
            ..Default::default()
        };
        let out = run_with(src, &Document::new(1, 1), (0, 0), None, &vars).unwrap();
        assert_eq!(out.log, ["0 4 save"]);
        // still constants
        assert!(run("CLEAR = 1;", &Document::new(1, 1), 0, 0, None).is_err());
    }
}
