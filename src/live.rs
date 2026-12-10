//! Live preview in a running game: the live link.
//!
//! Pixel Forge listens on `127.0.0.1` (never the network). A game running
//! the Godot add-on (`integrations/godot`) connects, and a moment after
//! each change it's sent the sprite as a sheet with its frames and
//! animations, which it swaps in without restarting.
//!
//! Each message is
//!
//! ```text
//! "PFL1"  u32 json length  json  u32 png length  png      (u32s big-endian)
//! ```
//!
//! The JSON names the sprite, gives every frame's place on the sheet and
//! duration, the animations (one per tag), and the game files the sprite
//! syncs to (`res://` paths), so the game knows which nodes show it.
//!
//! A game that connects later is sent the latest of every sprite.

use std::path::Path;

use serde_json::json;

use crate::document::Document;
use crate::sync::{self, Kind};

/// The port games look for first.
pub const PORT: u16 = 47110;

/// How often a change is sent while it keeps changing (seconds).
pub const INTERVAL: f64 = 0.15;

/// What a running game is sent for one sprite: the message's bytes.
pub fn message(doc: &Document, name: &str, project: Option<&Path>) -> Result<Vec<u8>, String> {
    let all: Vec<usize> = (0..doc.frames.len()).collect();
    let cols = (all.len() as f64).sqrt().ceil().max(1.0) as usize;
    let options = crate::sheet::SheetOptions::grid(1, cols);
    let plan = crate::sheet::plan(doc, &all, &options);
    let (w, h, rgba) = crate::sheet::render(&plan, &options);
    let png = crate::io::encode_png(&rgba, w, h)?;

    let frames: Vec<_> = plan
        .places
        .iter()
        .zip(&doc.frames)
        .map(|(p, f)| json!({"x": p.at.0, "y": p.at.1, "duration": f.delay_ms as f64 / 1000.0}))
        .collect();
    let mut animations = Vec::new();
    for (i, t) in doc.tags.iter().enumerate() {
        let name = if t.name.is_empty() {
            format!("tag {}", i + 1)
        } else {
            t.name.clone()
        };
        animations.push(json!({"name": name, "frames": crate::anim::sequence(doc, Some(i))}));
    }
    if animations.is_empty() {
        animations.push(json!({"name": "default", "frames": crate::anim::sequence(doc, None)}));
    }
    let info = json!({
        "name": name,
        "width": doc.width,
        "height": doc.height,
        "frames": frames,
        "animations": animations,
        "targets": project.map(|p| targets(doc, p)).unwrap_or_default(),
    });
    let info = serde_json::to_vec(&info).map_err(|e| e.to_string())?;

    let mut out = Vec::with_capacity(12 + info.len() + png.len());
    out.extend_from_slice(b"PFL1");
    out.extend_from_slice(&(info.len() as u32).to_be_bytes());
    out.extend_from_slice(&info);
    out.extend_from_slice(&(png.len() as u32).to_be_bytes());
    out.extend_from_slice(&png);
    Ok(out)
}

/// The Godot files the sprite syncs to, as `res://` paths: the nodes
/// showing them are the ones to update.
fn targets(doc: &Document, project: &Path) -> Vec<serde_json::Value> {
    let mut out = Vec::new();
    for t in &doc.exports.targets {
        let at = sync::resolve(project, t);
        let Some(root) = sync::godot_root(&at) else {
            continue;
        };
        let res = |p: &Path| format!("res://{}", sync::relative(root, p));
        let kind = match t.kind {
            Kind::Godot => "godot",
            Kind::Png => "png",
            Kind::Sheet => "sheet",
            Kind::Gif | Kind::Unity => continue,
        };
        let mut v = json!({"kind": kind, "res": res(&at), "scale": t.scale.clamp(1, 16)});
        if t.kind == Kind::Godot {
            v["sheet"] = res(&at.with_extension("png")).into();
        }
        out.push(v);
    }
    out
}

/// The Godot add-on: its files, by path inside the Godot project.
pub const GODOT_ADDON: [(&str, &str); 3] = [
    (
        "addons/pixel_forge_live/plugin.cfg",
        include_str!("../integrations/godot/addons/pixel_forge_live/plugin.cfg"),
    ),
    (
        "addons/pixel_forge_live/plugin.gd",
        include_str!("../integrations/godot/addons/pixel_forge_live/plugin.gd"),
    ),
    (
        "addons/pixel_forge_live/pixel_forge_live.gd",
        include_str!("../integrations/godot/addons/pixel_forge_live/pixel_forge_live.gd"),
    ),
];

const AUTOLOAD: &str = "PixelForgeLive=\"*res://addons/pixel_forge_live/pixel_forge_live.gd\"";
const PLUGIN: &str = "res://addons/pixel_forge_live/plugin.cfg";

/// Whether the add-on is installed in the Godot project at `root`, and
/// up to date.
pub fn godot_installed(root: &Path) -> bool {
    GODOT_ADDON
        .iter()
        .all(|(path, text)| std::fs::read_to_string(root.join(path)).ok().as_deref() == Some(*text))
        && std::fs::read_to_string(root.join("project.godot"))
            .is_ok_and(|p| enable_in_project(&p) == p)
}

/// Install (or update) the add-on in the Godot project at `root`, and turn
/// it on: its autoload, and its plugin. Returns the files written.
pub fn install_godot(root: &Path) -> Result<Vec<std::path::PathBuf>, String> {
    let project = root.join("project.godot");
    let text =
        std::fs::read_to_string(&project).map_err(|e| format!("{}: {e}", project.display()))?;
    let mut written = Vec::new();
    for (path, body) in GODOT_ADDON {
        let at = root.join(path);
        if std::fs::read_to_string(&at).ok().as_deref() == Some(body) {
            continue;
        }
        if let Some(dir) = at.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        crate::io::write_atomic(&at, body.as_bytes())?;
        written.push(at);
    }
    let on = enable_in_project(&text);
    if on != text {
        crate::io::write_atomic(&project, on.as_bytes())?;
        written.push(project);
    }
    Ok(written)
}

/// `project.godot` with the add-on's autoload and plugin turned on, and
/// everything else as it was.
pub fn enable_in_project(text: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    // [autoload]: our line, once
    if !lines.iter().any(|l| l.starts_with("PixelForgeLive=")) {
        add_to_section(&mut lines, "[autoload]", AUTOLOAD.to_string());
    }
    // [editor_plugins] enabled=PackedStringArray("…", …): ours among them
    let at = section_range(&lines, "[editor_plugins]")
        .and_then(|r| r.into_iter().find(|&i| lines[i].starts_with("enabled=")));
    match at {
        Some(i) if lines[i].contains(PLUGIN) => {}
        Some(i) => {
            let l = &lines[i];
            let inner = l
                .strip_prefix("enabled=PackedStringArray(")
                .and_then(|r| r.strip_suffix(')'))
                .unwrap_or("")
                .trim();
            lines[i] = if inner.is_empty() {
                format!("enabled=PackedStringArray(\"{PLUGIN}\")")
            } else {
                format!("enabled=PackedStringArray({inner}, \"{PLUGIN}\")")
            };
        }
        None => add_to_section(
            &mut lines,
            "[editor_plugins]",
            format!("enabled=PackedStringArray(\"{PLUGIN}\")"),
        ),
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// The lines after a `[section]` header, up to the next header.
fn section_range(lines: &[String], header: &str) -> Option<std::ops::Range<usize>> {
    let start = lines.iter().position(|l| l.trim() == header)? + 1;
    let end = lines[start..]
        .iter()
        .position(|l| l.starts_with('['))
        .map_or(lines.len(), |n| start + n);
    Some(start..end)
}

/// Add `line` at the end of a section's settings, making the section if
/// it isn't there.
fn add_to_section(lines: &mut Vec<String>, header: &str, line: String) {
    match section_range(lines, header) {
        Some(r) => {
            // after its last setting, before the blank lines
            let at = r
                .clone()
                .rev()
                .find(|&i| !lines[i].trim().is_empty())
                .map_or(r.start, |i| i + 1);
            lines.insert(at, line);
        }
        None => {
            if lines.last().is_some_and(|l| !l.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.extend([header.to_string(), String::new(), line]);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use server::Link;

#[cfg(not(target_arch = "wasm32"))]
mod server {
    use std::collections::BTreeMap;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
    use std::sync::Arc;
    use std::time::Duration;

    use crate::document::Document;

    enum Msg {
        Update {
            key: String,
            name: String,
            project: Option<PathBuf>,
            doc: Box<Document>,
        },
        Stop,
    }

    /// The listening live link. Dropping it closes it.
    pub struct Link {
        tx: Sender<Msg>,
        games: Arc<AtomicUsize>,
        pub port: u16,
    }

    impl Link {
        /// Listen on `port` (0: any free port).
        pub fn start(port: u16) -> Result<Link, String> {
            let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|e| e.to_string())?;
            listener.set_nonblocking(true).map_err(|e| e.to_string())?;
            let port = listener.local_addr().map_err(|e| e.to_string())?.port();
            let (tx, rx) = mpsc::channel();
            let games = Arc::new(AtomicUsize::new(0));
            let count = games.clone();
            std::thread::Builder::new()
                .name("live-link".into())
                .spawn(move || serve(listener, rx, count))
                .map_err(|e| e.to_string())?;
            Ok(Link { tx, games, port })
        }

        /// Games connected now.
        pub fn games(&self) -> usize {
            self.games.load(Ordering::Relaxed)
        }

        /// Send a sprite to every game (and to any that connect later).
        /// `key` tells sprites apart: a new one replaces the old.
        pub fn send(&self, key: String, name: String, project: Option<PathBuf>, doc: Document) {
            let doc = Box::new(doc);
            self.tx
                .send(Msg::Update {
                    key,
                    name,
                    project,
                    doc,
                })
                .ok();
        }
    }

    impl Drop for Link {
        fn drop(&mut self) {
            self.tx.send(Msg::Stop).ok();
        }
    }

    fn serve(listener: TcpListener, rx: Receiver<Msg>, count: Arc<AtomicUsize>) {
        let mut games: Vec<TcpStream> = Vec::new();
        let mut latest: BTreeMap<String, Arc<Vec<u8>>> = BTreeMap::new();
        loop {
            while let Ok((mut game, _)) = listener.accept() {
                let ready = game.set_nonblocking(false).is_ok()
                    && game.set_write_timeout(Some(Duration::from_secs(2))).is_ok()
                    && game.set_nodelay(true).is_ok()
                    && latest.values().all(|m| game.write_all(m).is_ok());
                if ready {
                    games.push(game);
                }
            }
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(Msg::Update {
                    key,
                    name,
                    project,
                    doc,
                }) => match super::message(&doc, &name, project.as_deref()) {
                    Ok(m) => {
                        games.retain_mut(|g| g.write_all(&m).is_ok());
                        latest.insert(key, Arc::new(m));
                    }
                    Err(e) => eprintln!("live link: {e}"),
                },
                Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {}
            }
            games.retain_mut(still_there);
            count.store(games.len(), Ordering::Relaxed);
        }
        count.store(0, Ordering::Relaxed);
    }

    /// A game that closed its end reads as end-of-file.
    fn still_there(game: &mut TcpStream) -> bool {
        if game.set_nonblocking(true).is_err() {
            return false;
        }
        let mut buf = [0u8; 256];
        let alive = loop {
            match game.read(&mut buf) {
                Ok(0) => break false,
                Ok(_) => continue, // games don't talk; ignore it
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break true,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break false,
            }
        };
        alive && game.set_nonblocking(false).is_ok()
    }
}

/// The browser can't listen for games: the link never starts.
#[cfg(target_arch = "wasm32")]
pub struct Link {
    pub port: u16,
}

#[cfg(target_arch = "wasm32")]
impl Link {
    pub fn start(_port: u16) -> Result<Link, String> {
        Err("the browser version can't link to games".into())
    }
    pub fn games(&self) -> usize {
        0
    }
    pub fn send(
        &self,
        _key: String,
        _name: String,
        _project: Option<std::path::PathBuf>,
        _doc: Document,
    ) {
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Direction, Tag};
    use std::io::Read;

    /// Split a message into its JSON and PNG.
    pub fn parse(m: &[u8]) -> (serde_json::Value, Vec<u8>) {
        assert_eq!(&m[..4], b"PFL1");
        let n = u32::from_be_bytes(m[4..8].try_into().unwrap()) as usize;
        let info = serde_json::from_slice(&m[8..8 + n]).unwrap();
        let p = u32::from_be_bytes(m[8 + n..12 + n].try_into().unwrap()) as usize;
        assert_eq!(m.len(), 12 + n + p, "nothing after the PNG");
        (info, m[12 + n..].to_vec())
    }

    fn walker() -> Document {
        let mut doc = Document::new(4, 2);
        for _ in 0..2 {
            doc.add_frame(doc.frames.len());
        }
        doc.frames[1].delay_ms = 250;
        doc.buffer_mut(2, 0)[0] = [255, 0, 0, 255]; // frame 3
        doc.tags.push(Tag {
            repeat: 0,
            name: "walk".into(),
            from: 0,
            to: 2,
            direction: Direction::PingPong,
            colour: [0; 4],
        });
        doc
    }

    #[test]
    fn a_message_has_the_sheet_frames_and_animations() {
        let (info, png) = parse(&message(&walker(), "hero", None).unwrap());
        assert_eq!(info["name"], "hero");
        assert_eq!(info["frames"].as_array().unwrap().len(), 3);
        // 3 frames: 2 columns, frame 3 starts the second row
        assert_eq!(info["frames"][2], json!({"x": 0, "y": 2, "duration": 0.1}));
        assert_eq!(info["frames"][1]["duration"], 0.25);
        assert_eq!(info["animations"][0]["name"], "walk");
        assert_eq!(info["animations"][0]["frames"], json!([0, 1, 2, 1]));
        let sheet = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(sheet.dimensions(), (8, 4));
        assert_eq!(sheet.get_pixel(0, 2).0, [255, 0, 0, 255]);
    }

    #[test]
    fn targets_are_named_by_their_godot_paths() {
        let dir = std::env::temp_dir().join(format!("pf-live-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("game")).unwrap();
        std::fs::write(dir.join("game/project.godot"), "").unwrap();
        let mut doc = walker();
        for (kind, path) in [
            (Kind::Godot, "game/sprites/hero.tres"),
            (Kind::Png, "game/ui/icon.png"),
            (Kind::Gif, "game/hero.gif"),
            (Kind::Sheet, "elsewhere/hero.png"),
        ] {
            doc.exports.targets.push(sync::Target {
                kind,
                path: path.into(),
                scale: 2,
            });
        }
        let (info, _) = parse(&message(&doc, "hero", Some(&dir.join("hero.pxf"))).unwrap());
        assert_eq!(
            info["targets"],
            json!([
                {"kind": "godot", "res": "res://sprites/hero.tres", "sheet": "res://sprites/hero.png", "scale": 2},
                {"kind": "png", "res": "res://ui/icon.png", "scale": 2},
            ]),
            "a GIF and files outside the game are left out"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn installing_turns_the_add_on_on_once() {
        let plain = "config_version=5\n\n[application]\n\nconfig/name=\"Game\"\n";
        let on = enable_in_project(plain);
        assert!(on.contains(&format!("[autoload]\n\n{AUTOLOAD}")), "{on}");
        assert!(on.contains(&format!(
            "[editor_plugins]\n\nenabled=PackedStringArray(\"{PLUGIN}\")"
        )));
        assert!(on.starts_with(plain), "the rest is untouched");
        assert_eq!(enable_in_project(&on), on, "only once");

        // other autoloads and plugins stay, and ours joins them
        let busy = "[autoload]\n\nGame=\"*res://game.gd\"\n\n[editor_plugins]\n\n\
                    enabled=PackedStringArray(\"res://addons/other/plugin.cfg\")\n\n[rendering]\n\nx=1\n";
        let on = enable_in_project(busy);
        assert!(
            on.contains(&format!(
                "Game=\"*res://game.gd\"\n{AUTOLOAD}\n\n[editor_plugins]"
            )),
            "{on}"
        );
        assert!(on.contains(&format!(
            "enabled=PackedStringArray(\"res://addons/other/plugin.cfg\", \"{PLUGIN}\")"
        )));
        assert!(on.ends_with("[rendering]\n\nx=1\n"));

        let dir = std::env::temp_dir().join(format!("pf-live-install-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("project.godot"), plain).unwrap();
        assert!(!godot_installed(&dir));
        assert_eq!(
            install_godot(&dir).unwrap().len(),
            4,
            "three files and the project"
        );
        assert!(godot_installed(&dir));
        assert!(install_godot(&dir).unwrap().is_empty(), "already there");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The whole way, with a real Godot: sync a sprite into a project,
    /// install the add-on, run the game, change the art, and check the
    /// running game's nodes show it. Needs `PF_GODOT=/path/to/godot`.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    #[ignore = "needs Godot: PF_GODOT=/path/to/godot cargo test -- --ignored"]
    fn a_running_godot_game_gets_the_new_art() {
        let godot = std::env::var("PF_GODOT").expect("PF_GODOT");
        let dir = std::env::temp_dir().join(format!("pf-live-godot-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        let game = dir.join("game");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(
            game.join("project.godot"),
            "config_version=5\n\n[application]\n\nconfig/name=\"Live\"\nrun/main_scene=\"res://main.tscn\"\n",
        )
        .unwrap();
        std::fs::write(game.join("main.tscn"), GODOT_SCENE).unwrap();
        std::fs::write(game.join("check.gd"), GODOT_CHECK).unwrap();

        // the art as synced: red; then changed in Pixel Forge to green
        let mut doc = walker();
        for f in 0..3 {
            doc.buffer_mut(f, 0)[0] = [255, 0, 0, 255];
        }
        doc.exports.targets = vec![
            sync::Target {
                kind: Kind::Godot,
                path: "game/sprites/hero.tres".into(),
                scale: 2,
            },
            sync::Target {
                kind: Kind::Png,
                path: "game/icon.png".into(),
                scale: 1,
            },
        ];
        // a blue variant, synced beside it as hero_blue.tres
        doc.variants.push(crate::variants::Variant {
            name: "Blue".into(),
            swaps: vec![([0, 255, 0, 255], [0, 0, 255, 255])],
        });
        let project = dir.join("hero.pxf");
        sync::run(&doc, &project).unwrap();
        assert!(game.join("sprites/hero_blue.tres").is_file());
        install_godot(&game).unwrap();
        let import = std::process::Command::new(&godot)
            .args(["--headless", "--path"])
            .arg(&game)
            .arg("--import")
            .output()
            .unwrap();
        assert!(
            import.status.success(),
            "{}",
            String::from_utf8_lossy(&import.stderr)
        );

        for f in 0..3 {
            doc.buffer_mut(f, 0)[0] = [0, 255, 0, 255];
        }
        doc.tags[0].name = "walk".into();
        let link = Link::start(0).unwrap();
        link.send(
            "hero#blue".into(),
            "hero_blue".into(),
            Some(project.clone()),
            crate::variants::variant_doc(&doc, 0),
        );
        link.send("hero".into(), "hero".into(), Some(project), doc);

        let run = std::process::Command::new(&godot)
            .args(["--headless", "--path"])
            .arg(&game)
            .env("PIXEL_FORGE_LIVE_PORT", link.port.to_string())
            .output()
            .unwrap();
        let out = String::from_utf8_lossy(&run.stdout);
        eprintln!("{out}");
        assert!(out.contains("PF-LIVE blue ok"), "{out}");
        assert!(
            out.contains("PF-LIVE ok"),
            "{out}\n{}",
            String::from_utf8_lossy(&run.stderr)
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The manual's picture: the bouncing ball synced into a Godot game,
    /// then recoloured in Pixel Forge; the game, before and after, side by
    /// side, and `out.gif`, a clip of it running through the update.
    /// `PF_GODOT=… PF_SHOT=out.png cargo test godot_screenshot -- --ignored`
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    #[ignore = "makes a screenshot with Godot: PF_GODOT and PF_SHOT"]
    fn godot_screenshot() {
        let godot = std::env::var("PF_GODOT").expect("PF_GODOT");
        let shot = std::path::PathBuf::from(std::env::var("PF_SHOT").expect("PF_SHOT"));
        let shot = std::env::current_dir().unwrap().join(shot);
        let dir = std::env::temp_dir().join(format!("pf-live-shot-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        let game = dir.join("game");
        std::fs::create_dir_all(&game).unwrap();
        let clip = dir.join("clip");
        std::fs::create_dir_all(&clip).unwrap();
        std::fs::write(
            game.join("project.godot"),
            "config_version=5\n\n[application]\n\nconfig/name=\"Bounce\"\nrun/main_scene=\"res://main.tscn\"\n\n\
             [display]\n\nwindow/size/viewport_width=480\nwindow/size/viewport_height=360\n",
        )
        .unwrap();
        std::fs::write(game.join("main.tscn"), SHOT_SCENE).unwrap();
        std::fs::write(game.join("shot.gd"), SHOT_SCRIPT).unwrap();

        let mut doc = crate::devshot::scene("animation").doc;
        doc.tags.clear(); // one animation, every frame
        doc.exports.targets = vec![sync::Target {
            kind: Kind::Godot,
            path: "game/ball.tres".into(),
            scale: 1,
        }];
        let project = dir.join("ball.pxf");
        sync::run(&doc, &project).unwrap();
        install_godot(&game).unwrap();
        std::process::Command::new(&godot)
            .args(["--headless", "--path"])
            .arg(&game)
            .arg("--import")
            .output()
            .unwrap();

        // the ball, recoloured in Pixel Forge
        for image in &mut doc.images {
            for p in crate::document::Image::make_mut(image).iter_mut() {
                *p = match *p {
                    [0xe0, 0x54, 0x3a, a] => [0x3a, 0x8c, 0xe0, a],
                    [0xff, 0xb0, 0xa0, a] => [0xb8, 0xe0, 0xff, a],
                    p => p,
                };
            }
        }
        let link = Link::start(0).unwrap();
        let port = link.port.to_string();
        let mut child = std::process::Command::new(&godot)
            .args(["--rendering-driver", "opengl3", "--path"])
            .arg(&game)
            .env("PIXEL_FORGE_LIVE_PORT", &port)
            .env("PF_SHOT", &shot)
            .env("PF_CLIP", &clip)
            .spawn()
            .unwrap();
        // the "before" picture is taken first: send a moment later
        std::thread::sleep(std::time::Duration::from_secs(4));
        link.send("ball".into(), "ball".into(), Some(project), doc);
        assert!(child.wait().unwrap().success());
        assert!(shot.is_file());
        // the clip, as a GIF beside the picture
        let mut frames = Vec::new();
        for i in 0.. {
            let Ok(img) = image::open(clip.join(format!("{i:03}.png"))) else {
                break;
            };
            let img = img.to_rgba8();
            frames.push(crate::devshot::GifFrame {
                width: img.width(),
                height: img.height(),
                pixels: img.pixels().map(|p| p.0).collect(),
                delay_ms: 80,
            });
        }
        assert!(frames.len() > 40, "only {} frames", frames.len());
        crate::devshot::write_gif(&shot.with_extension("gif"), &frames).unwrap();
        std::fs::remove_dir_all(&dir).ok();
    }

    const SHOT_SCENE: &str = r#"[gd_scene load_steps=3 format=3]

[ext_resource type="SpriteFrames" path="res://ball.tres" id="1"]
[ext_resource type="Script" path="res://shot.gd" id="2"]

[node name="Main" type="Node2D"]
script = ExtResource("2")

[node name="Sky" type="ColorRect" parent="."]
offset_right = 480.0
offset_bottom = 360.0
color = Color(0.13, 0.15, 0.2, 1)

[node name="Ball" type="AnimatedSprite2D" parent="."]
texture_filter = 1
position = Vector2(240, 196)
scale = Vector2(9, 9)
sprite_frames = ExtResource("1")
autoplay = "default"

[node name="Caption" type="Label" parent="."]
offset_left = 16.0
offset_top = 12.0
offset_right = 464.0
offset_bottom = 40.0
theme_override_font_sizes/font_size = 18
"#;

    const SHOT_SCRIPT: &str = r#"extends Node2D
## Two pictures of the running game (as synced, then live-updated), and
## a clip of it running through the update (frames into PF_CLIP).

const STEP := 0.08
var before: Image
var clip: Array[Image] = []
var recording := true

func _ready() -> void:
	$Caption.text = "The running game: art as last synced"
	PixelForgeLive.updated.connect(_on_updated)
	_record()
	await get_tree().create_timer(1.5).timeout
	await RenderingServer.frame_post_draw
	before = get_viewport().get_texture().get_image()

func _record() -> void:
	while recording:
		await get_tree().create_timer(STEP).timeout
		await RenderingServer.frame_post_draw
		clip.append(get_viewport().get_texture().get_image())

func _on_updated(_name: String, _frames: SpriteFrames, _sheet: Texture2D) -> void:
	# the clip starts two seconds before the update
	var start := maxi(0, clip.size() - int(2.0 / STEP))
	$Caption.text = "Still running: recoloured in Pixel Forge"
	$Ball.frame = 0
	await get_tree().create_timer(0.05).timeout
	await RenderingServer.frame_post_draw
	var after := get_viewport().get_texture().get_image()
	var gap := 12
	var both := Image.create(before.get_width() * 2 + gap, before.get_height(), false, before.get_format())
	both.fill(Color(0.07, 0.07, 0.08))
	both.blit_rect(before, Rect2i(Vector2i.ZERO, before.get_size()), Vector2i.ZERO)
	both.blit_rect(after, Rect2i(Vector2i.ZERO, after.get_size()), Vector2i(before.get_width() + gap, 0))
	both.save_png(OS.get_environment("PF_SHOT"))
	await get_tree().create_timer(2.5).timeout
	recording = false
	var dir := OS.get_environment("PF_CLIP")
	if dir != "":
		for i in range(start, clip.size()):
			clip[i].save_png(dir.path_join("%03d.png" % (i - start)))
	get_tree().quit()
"#;

    const GODOT_SCENE: &str = r#"[gd_scene load_steps=5 format=3]

[ext_resource type="SpriteFrames" path="res://sprites/hero.tres" id="1"]
[ext_resource type="Texture2D" path="res://icon.png" id="2"]
[ext_resource type="Script" path="res://check.gd" id="3"]
[ext_resource type="SpriteFrames" path="res://sprites/hero_blue.tres" id="4"]

[node name="Main" type="Node2D"]
script = ExtResource("3")

[node name="Hero" type="AnimatedSprite2D" parent="."]
sprite_frames = ExtResource("1")
animation = &"walk"
autoplay = "walk"

[node name="Icon" type="Sprite2D" parent="."]
texture = ExtResource("2")

[node name="Blue" type="AnimatedSprite2D" parent="."]
sprite_frames = ExtResource("4")
animation = &"walk"
"#;

    const GODOT_CHECK: &str = r#"extends Node2D

func _ready() -> void:
	PixelForgeLive.updated.connect(_on_updated)
	get_tree().create_timer(20.0).timeout.connect(func():
		print("PF-LIVE timed out")
		get_tree().quit(1))
	print("PF-LIVE before: ", $Hero.sprite_frames.resource_path, " ", $Icon.texture.resource_path)

func _on_updated(sprite_name: String, _frames: SpriteFrames, _sheet: Texture2D) -> void:
	if sprite_name == "hero_blue":
		var blue: Image = PixelForgeLive._latest[sprite_name].image
		var ok: bool = $Blue.sprite_frames.get_meta("pixel_forge", "") == "hero_blue" \
			and blue.get_pixel(0, 0) == Color(0, 0, 1, 1)
		print("PF-LIVE blue ", "ok" if ok else "failed")
		_done(ok)
		return
	var hero: AnimatedSprite2D = $Hero
	var frames := hero.sprite_frames
	var first: AtlasTexture = frames.get_frame_texture(&"walk", 0)
	var image: Image = PixelForgeLive._latest[sprite_name].image
	var checks := {
		"name": sprite_name == "hero",
		"swapped": frames.get_meta("pixel_forge", "") == "hero",
		"playing": hero.is_playing() and hero.animation == &"walk",
		"ping-pong": frames.get_frame_count(&"walk") == 4,
		"scale 2": first.region == Rect2(0, 0, 8, 4) and first.atlas.get_width() == 16,
		"duration": is_equal_approx(frames.get_frame_duration(&"walk", 1), 0.25),
		"green": image.get_pixel(0, 0) == Color(0, 1, 0, 1),
		"icon": $Icon.texture.get_meta("pixel_forge_kind", "") == "png" and $Icon.texture.get_width() == 4,
	}
	var failed := checks.keys().filter(func(k): return not checks[k])
	if failed.is_empty():
		print("PF-LIVE ok")
	else:
		print("PF-LIVE failed: ", failed)
	_done(failed.is_empty())

## Quit once both sprites have arrived (or at the first failure).
var _arrived := 0
func _done(ok: bool) -> void:
	_arrived += 1
	if not ok:
		get_tree().quit(1)
	elif _arrived == 2:
		get_tree().quit(0)
"#;

    /// Read one whole message from a game's end.
    fn receive(s: &mut std::net::TcpStream) -> (serde_json::Value, Vec<u8>) {
        let mut head = [0u8; 8];
        s.read_exact(&mut head).unwrap();
        let n = u32::from_be_bytes(head[4..8].try_into().unwrap()) as usize;
        let mut rest = vec![0u8; n + 4];
        s.read_exact(&mut rest).unwrap();
        let p = u32::from_be_bytes(rest[n..].try_into().unwrap()) as usize;
        let mut png = vec![0u8; p];
        s.read_exact(&mut png).unwrap();
        let mut m = head.to_vec();
        m.extend(rest);
        m.extend(png);
        parse(&m)
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn games_get_updates_and_the_latest_when_they_connect() {
        use std::time::{Duration, Instant};
        let link = Link::start(0).unwrap();
        let wait_for = |n: usize| {
            let t = Instant::now();
            while link.games() != n {
                assert!(
                    t.elapsed() < Duration::from_secs(5),
                    "{} games",
                    link.games()
                );
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        // sent before any game is there: kept for the first one
        link.send("a".into(), "hero".into(), None, walker());
        let mut game = std::net::TcpStream::connect(("127.0.0.1", link.port)).unwrap();
        game.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        wait_for(1);
        assert_eq!(receive(&mut game).0["name"], "hero");

        let mut slime = walker();
        slime.tags.clear();
        link.send("b".into(), "slime".into(), None, slime);
        let (info, _) = receive(&mut game);
        assert_eq!(info["name"], "slime");
        assert_eq!(info["animations"][0]["name"], "default");

        // a second game gets the latest of both
        let mut other = std::net::TcpStream::connect(("127.0.0.1", link.port)).unwrap();
        other
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        wait_for(2);
        let names: Vec<_> = (0..2)
            .map(|_| receive(&mut other).0["name"].clone())
            .collect();
        assert_eq!(names, [json!("hero"), json!("slime")]);

        drop(game);
        wait_for(1);
        drop(link);
    }
}
