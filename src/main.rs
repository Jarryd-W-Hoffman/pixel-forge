// No console window behind the app on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// The browser build has no command line, so the CLI goes unused there.
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

mod adjust;
mod aids;
mod anim;
mod anim_helpers;
mod app;
mod appicon;
mod ase;
mod ase_write;
mod audio;
mod blend;
mod brushes;
mod canvas;
mod cels;
mod cli;
mod collab;
mod collab_ui;
mod colour;
mod commands;
mod curve_mirror;
mod devshot;
mod dialogs;
mod dither;
mod document;
mod dynamics;
mod edit;
mod files;
mod groups;
mod guides;
mod history;
mod history_ui;
mod i18n;
mod icons;
mod import;
mod io;
mod keymap;
mod live;
mod live_ui;
mod look;
mod normals;
mod palette;
mod palette_tools;
mod panels;
mod parallel;
mod paths;
#[cfg(test)]
mod perf;
mod platform;
mod play;
mod plugins;
mod prefs;
mod ramp;
mod raster;
mod redraw;
mod references;
mod rig;
mod script;
mod script_api;
mod script_complete;
mod script_editor;
mod script_import;
mod script_params;
mod script_preview;
mod script_share;
mod script_ui;
mod selection;
mod settings;
mod sheet;
mod slices;
mod slices_ui;
mod strokes;
mod sync;
mod sync_ui;
mod tabs;
mod terrain;
mod text;
mod text_ui;
mod tilemap;
mod tilemap_ui;
mod timeline;
mod timing;
mod tools;
mod transform;
mod tween;
mod upscale;
mod variants;
mod variants_ui;
mod web;

const HELP: &str = "\
Pixel Forge: a desktop pixel art editor

Usage: pixel-forge [FILE]

  FILE                 a file to open: a .pxf project, an Aseprite file
                       (.aseprite/.ase), a PNG or animated GIF, or a sprite
                       sheet's Aseprite-format .json

Options:
  -h, --help           show this help
  -V, --version        show the version
  --write-icons DIR    write the app icon as PNGs (16 to 512 px) into DIR
  --export ...         export files without a window (see below)
  --script ...         run a script on a file without a window (see below)
  --sync FILE.pxf ...  export each project to its game-sync targets
  --layout text|packed FILE.pxf ...
                       rewrite projects as text (readable git diffs) or
                       packed (small)

";

/// What the command line asks for.
#[derive(Debug, PartialEq)]
enum Command {
    Run,
    Help,
    Version,
    WriteIcons(std::path::PathBuf),
    Export(cli::Export),
    Script(cli::ScriptJob),
    Layout(io::PxfLayout, Vec<std::path::PathBuf>),
    Sync(Vec<std::path::PathBuf>),
    Error(String),
}

fn parse_args(args: &[std::ffi::OsString]) -> Command {
    match args.first().and_then(|a| a.to_str()) {
        Some("-h" | "--help") => Command::Help,
        Some("-V" | "--version") => Command::Version,
        Some("--write-icons") => match args.get(1) {
            Some(dir) => Command::WriteIcons(dir.into()),
            None => Command::Error("--write-icons needs a folder".into()),
        },
        Some("--export") => match cli::parse(&args[1..]) {
            Ok(e) => Command::Export(e),
            Err(e) => Command::Error(e),
        },
        Some("--script") => match cli::parse_script(&args[1..]) {
            Ok(j) => Command::Script(j),
            Err(e) => Command::Error(e),
        },
        Some("--sync") if args.len() > 1 => {
            Command::Sync(args[1..].iter().map(Into::into).collect())
        }
        Some("--sync") => Command::Error("--sync needs one or more .pxf files".into()),
        Some("--layout") => {
            let layout = match args.get(1).and_then(|a| a.to_str()) {
                Some("text") => io::PxfLayout::Text,
                Some("packed") => io::PxfLayout::Packed,
                _ => return Command::Error("--layout needs text or packed".into()),
            };
            if args.len() < 3 {
                return Command::Error("--layout needs one or more .pxf files".into());
            }
            Command::Layout(layout, args[2..].iter().map(Into::into).collect())
        }
        Some(a) if a.starts_with('-') && a.len() > 1 => {
            Command::Error(format!("unknown option {a} (try --help)"))
        }
        _ => Command::Run,
    }
}

/// The browser build: run in the page's canvas (see `index.html`).
#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast;
    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window()
            .and_then(|w| w.document())
            .expect("a web page");
        let canvas = document
            .get_element_by_id("pixel-forge")
            .and_then(|c| c.dyn_into::<web_sys::HtmlCanvasElement>().ok())
            .expect("a <canvas id=\"pixel-forge\"> on the page");
        let started = eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
            )
            .await;
        if let Some(loading) = document.get_element_by_id("loading") {
            match started {
                Ok(()) => loading.remove(),
                Err(e) => loading.set_inner_html(&format!(
                    "<p>Pixel Forge couldn't start in this browser.</p><pre>{e:?}</pre>"
                )),
            }
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match parse_args(&args) {
        Command::Run => {}
        Command::Help => {
            print!("{HELP}{}\n{}", cli::HELP, cli::SCRIPT_HELP);
            return Ok(());
        }
        Command::Version => {
            println!("pixel-forge {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Command::WriteIcons(dir) => {
            if let Err(e) = appicon::write_pngs(&dir) {
                eprintln!("pixel-forge: {e}");
                std::process::exit(1);
            }
            return Ok(());
        }
        Command::Export(e) => {
            let failed = cli::run(&e);
            std::process::exit(if failed > 0 { 1 } else { 0 });
        }
        Command::Script(job) => {
            if let Err(e) = cli::run_script(&job) {
                eprintln!("pixel-forge: {e}");
                std::process::exit(1);
            }
            return Ok(());
        }
        Command::Sync(files) => {
            let mut failed = false;
            for f in files {
                let result = io::load_pxf(&f).and_then(|d| {
                    if d.exports.targets.is_empty() {
                        return Err("has no sync targets (File → Sync to game)".into());
                    }
                    sync::run(&d, &f)
                });
                match result {
                    Ok(written) => written.iter().for_each(|p| println!("{}", p.display())),
                    Err(e) => {
                        eprintln!("pixel-forge: {}: {e}", f.display());
                        failed = true;
                    }
                }
            }
            std::process::exit(i32::from(failed));
        }
        Command::Layout(layout, files) => {
            let mut failed = false;
            for f in files {
                if let Err(e) = io::load_pxf(&f).and_then(|d| io::save_pxf_as(&f, &d, layout)) {
                    eprintln!("pixel-forge: {}: {e}", f.display());
                    failed = true;
                } else {
                    println!("{}", f.display());
                }
            }
            std::process::exit(i32::from(failed));
        }
        Command::Error(e) => {
            eprintln!("pixel-forge: {e}");
            std::process::exit(2);
        }
    }
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Pixel Forge")
            .with_app_id("pixel-forge")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([800.0, 500.0])
            .with_icon(appicon::window_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "Pixel Forge",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Command {
        let args: Vec<_> = args.iter().map(std::ffi::OsString::from).collect();
        parse_args(&args)
    }

    #[test]
    fn command_line() {
        assert_eq!(parse(&[]), Command::Run);
        assert_eq!(parse(&["sprite.pxf"]), Command::Run);
        assert_eq!(parse(&["-"]), Command::Run);
        assert_eq!(parse(&["--help"]), Command::Help);
        assert_eq!(parse(&["-V"]), Command::Version);
        assert_eq!(
            parse(&["--write-icons", "out"]),
            Command::WriteIcons("out".into())
        );
        assert!(matches!(parse(&["--write-icons"]), Command::Error(_)));
        assert!(matches!(parse(&["--frobnicate"]), Command::Error(_)));
        assert!(matches!(parse(&["--export", "a.pxf"]), Command::Export(_)));
        assert!(matches!(parse(&["--export"]), Command::Error(_)));
        assert_eq!(
            parse(&["--layout", "text", "a.pxf", "b.pxf"]),
            Command::Layout(io::PxfLayout::Text, vec!["a.pxf".into(), "b.pxf".into()])
        );
        assert!(matches!(
            parse(&["--layout", "zip", "a.pxf"]),
            Command::Error(_)
        ));
        assert!(matches!(parse(&["--layout", "packed"]), Command::Error(_)));
        assert_eq!(
            parse(&["--sync", "a.pxf"]),
            Command::Sync(vec!["a.pxf".into()])
        );
        assert!(matches!(parse(&["--sync"]), Command::Error(_)));
    }
}
