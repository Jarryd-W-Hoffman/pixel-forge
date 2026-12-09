//! Game-engine sync: exports a project writes every time it's saved (or,
//! live, a moment after each change), straight into a game's folders.
//!
//! The targets travel with the `.pxf`, with paths relative to it, so a
//! whole team's checkout exports to the same places.
//!
//! For Godot, a target writes a sprite sheet and a `SpriteFrames` resource
//! (`.tres`) with one animation per tag, ready for an `AnimatedSprite2D`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::anim;
use crate::document::Document;
use crate::io;

/// What a target writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// The first frame.
    Png,
    /// Every frame on one sheet, with Aseprite-format JSON beside it.
    #[default]
    Sheet,
    /// The whole animation.
    Gif,
    /// A sheet PNG and a Godot `SpriteFrames` `.tres` beside it.
    Godot,
    /// A sheet PNG and its JSON in a Unity project's Assets, with
    /// Pixel Forge's importer installed to slice and animate it.
    Unity,
}

impl Kind {
    pub const ALL: [Kind; 5] = [Kind::Godot, Kind::Unity, Kind::Sheet, Kind::Png, Kind::Gif];

    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            Kind::Png => "PNG (first frame)",
            Kind::Sheet => "Sprite sheet + JSON",
            Kind::Gif => "Animated GIF",
            Kind::Godot => "Godot SpriteFrames",
            Kind::Unity => "Unity sprites + animations",
        })
    }

    pub fn extension(self) -> &'static str {
        match self {
            Kind::Png | Kind::Sheet | Kind::Unity => "png",
            Kind::Gif => "gif",
            Kind::Godot => "tres",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Target {
    pub kind: Kind,
    /// Relative to the project file's folder, with `/` between folders.
    pub path: String,
    #[serde(default = "one")]
    pub scale: u32,
}

fn one() -> u32 {
    1
}

/// A project's sync targets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Exports {
    #[serde(default)]
    pub targets: Vec<Target>,
    /// Also export a moment after each change, without saving.
    #[serde(default)]
    pub live: bool,
}

impl Exports {
    pub fn is_empty(&self) -> bool {
        self.targets.is_empty() && !self.live
    }
}

/// `to` written relative to the folder `base`, with `/` separators (or
/// absolute, if they share no root).
pub fn relative(base: &Path, to: &Path) -> String {
    let (a, b): (Vec<_>, Vec<_>) = (base.components().collect(), to.components().collect());
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if common == 0 {
        return to.to_string_lossy().replace('\\', "/");
    }
    let mut parts: Vec<String> = vec!["..".into(); a.len() - common];
    parts.extend(
        b[common..]
            .iter()
            .map(|c| c.as_os_str().to_string_lossy().into_owned()),
    );
    parts.join("/")
}

/// Where a target writes, for a project saved at `project`.
pub fn resolve(project: &Path, target: &Target) -> PathBuf {
    let base = project.parent().unwrap_or(Path::new("."));
    let mut out = base.to_path_buf();
    for part in target.path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                out.pop();
            }
            p => out.push(p),
        }
    }
    if Path::new(&target.path).is_absolute() {
        return PathBuf::from(&target.path);
    }
    out
}

/// Write every target, and each colour variant beside it
/// (`hero_blue.png`). Returns the files written, or the first error.
pub fn run(doc: &Document, project: &Path) -> Result<Vec<PathBuf>, String> {
    let mut written = run_targets(doc, project)?;
    for i in 0..doc.variants.len() {
        written.extend(run_targets(&crate::variants::variant_doc(doc, i), project)?);
    }
    Ok(written)
}

fn run_targets(doc: &Document, project: &Path) -> Result<Vec<PathBuf>, String> {
    let mut written = Vec::new();
    for t in &doc.exports.targets {
        let path = resolve(project, t);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let scale = t.scale.clamp(1, 16);
        let all: Vec<usize> = (0..doc.frames.len()).collect();
        let grid = crate::sheet::SheetOptions::grid(scale, columns(all.len()));
        let result = match t.kind {
            Kind::Png => png_with_normals(doc, scale, &path),
            Kind::Sheet => crate::sheet::export_sheet(doc, &all, &grid, true, &path),
            Kind::Gif => io::export_gif(doc, &anim::sequence(doc, None), scale, &path)
                .map(|()| vec![path.clone()]),
            Kind::Godot => godot(doc, scale, &path),
            Kind::Unity => unity(doc, &grid, &path),
        };
        written.extend(result.map_err(|e| format!("{}: {e}", path.display()))?);
    }
    Ok(written)
}

/// The first frame, and its normal map beside it if it has one.
fn png_with_normals(doc: &Document, scale: u32, path: &Path) -> Result<Vec<PathBuf>, String> {
    io::export_png(doc, 0, scale, path)?;
    let mut written = vec![path.to_path_buf()];
    if doc.has_normals() {
        let n = crate::sheet::normal_path(path);
        io::export_png(&doc.normals_as_art(), 0, scale, &n)?;
        written.push(n);
    }
    Ok(written)
}

/// The Unity project above `path`: the folder holding `Assets` and
/// `ProjectSettings`, when `path` is inside its `Assets`.
pub fn unity_root(path: &Path) -> Option<&Path> {
    path.ancestors().skip(1).find(|dir| {
        dir.join("ProjectSettings").is_dir()
            && dir.join("Assets").is_dir()
            && path.starts_with(dir.join("Assets"))
    })
}

/// The importer that slices and animates the sheets in Unity.
pub const UNITY_IMPORTER: &str = include_str!("../integrations/unity/PixelForgeImporter.cs");

/// Where it's installed in a Unity project.
pub fn unity_importer_path(root: &Path) -> PathBuf {
    root.join("Assets/Editor/PixelForge/PixelForgeImporter.cs")
}

/// Write the sheet and its JSON, and install (or update) the importer.
fn unity(
    doc: &Document,
    grid: &crate::sheet::SheetOptions,
    path: &Path,
) -> Result<Vec<PathBuf>, String> {
    let root = unity_root(path).ok_or(
        "isn't inside a Unity project's Assets folder (there's no Assets and ProjectSettings above it)",
    )?;
    let all: Vec<usize> = (0..doc.frames.len()).collect();
    let mut written = crate::sheet::export_sheet(doc, &all, grid, true, path)?;
    let importer = unity_importer_path(root);
    if std::fs::read_to_string(&importer).ok().as_deref() != Some(UNITY_IMPORTER) {
        if let Some(dir) = importer.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        io::write_atomic(&importer, UNITY_IMPORTER.as_bytes())?;
        written.push(importer);
    }
    Ok(written)
}

/// A squarish sheet: about as many columns as rows.
fn columns(n: usize) -> usize {
    (n as f64).sqrt().ceil().max(1.0) as usize
}

/// The folder above `path` that holds `project.godot`.
pub fn godot_root(path: &Path) -> Option<&Path> {
    path.ancestors()
        .skip(1)
        .find(|dir| dir.join("project.godot").is_file())
}

/// Write `stem.png` (every frame) and the `SpriteFrames` at `path`.
fn godot(doc: &Document, scale: u32, path: &Path) -> Result<Vec<PathBuf>, String> {
    let root = godot_root(path)
        .ok_or("isn't inside a Godot project (there's no project.godot in a folder above it)")?;
    let sheet = path.with_extension("png");
    let all: Vec<usize> = (0..doc.frames.len()).collect();
    let cols = columns(all.len());
    let mut written = crate::sheet::export_sheet(
        doc,
        &all,
        &crate::sheet::SheetOptions::grid(scale, cols),
        false,
        &sheet,
    )?;
    let res = format!("res://{}", relative(root, &sheet));
    io::write_atomic(path, sprite_frames(doc, scale, cols, &res).as_bytes())?;
    written.push(path.to_path_buf());
    Ok(written)
}

/// A Godot 4 `SpriteFrames` resource for a sheet of every frame, `cols`
/// across, at `sheet` (a `res://` path). One animation per tag (in its
/// direction), or one called `default` with every frame.
pub fn sprite_frames(doc: &Document, scale: u32, cols: usize, sheet: &str) -> String {
    let (w, h) = (doc.width * scale, doc.height * scale);
    let mut anims: Vec<(String, Vec<usize>)> = Vec::new();
    for (i, t) in doc.tags.iter().enumerate() {
        let mut name = t.name.replace(['"', '\\'], "");
        if name.is_empty() {
            name = format!("tag {}", i + 1);
        }
        let base = name.clone();
        let mut n = 2;
        while anims.iter().any(|(a, _)| *a == name) {
            name = format!("{base} {n}");
            n += 1;
        }
        anims.push((name, anim::sequence(doc, Some(i))));
    }
    if anims.is_empty() {
        anims.push(("default".into(), anim::sequence(doc, None)));
    }
    let mut used: Vec<usize> = anims.iter().flat_map(|(_, f)| f.iter().copied()).collect();
    used.sort_unstable();
    used.dedup();

    let mut out = format!(
        "[gd_resource type=\"SpriteFrames\" load_steps={} format=3]\n\n\
         [ext_resource type=\"Texture2D\" path=\"{sheet}\" id=\"1_sheet\"]\n",
        used.len() + 2
    );
    for &f in &used {
        let (x, y) = ((f % cols) as u32 * w, (f / cols) as u32 * h);
        out += &format!(
            "\n[sub_resource type=\"AtlasTexture\" id=\"frame_{f}\"]\n\
             atlas = ExtResource(\"1_sheet\")\n\
             region = Rect2({x}, {y}, {w}, {h})\n"
        );
    }
    // speed 10 fps: a frame's duration is its delay in tenths of a second
    let list: Vec<String> = anims
        .iter()
        .map(|(name, frames)| {
            let frames: Vec<String> = frames
                .iter()
                .map(|&f| {
                    format!(
                        "{{\n\"duration\": {:?},\n\"texture\": SubResource(\"frame_{f}\")\n}}",
                        doc.frames[f].delay_ms as f64 / 100.0
                    )
                })
                .collect();
            format!(
                "{{\n\"frames\": [{}],\n\"loop\": true,\n\"name\": &\"{name}\",\n\"speed\": 10.0\n}}",
                frames.join(", ")
            )
        })
        .collect();
    out += &format!("\n[resource]\nanimations = [{}]\n", list.join(", "));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Direction, Tag};

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pf-sync-{}-{name}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn paths_are_relative_to_the_project() {
        let base = Path::new("/game/art");
        assert_eq!(
            relative(base, Path::new("/game/sprites/hero.tres")),
            "../sprites/hero.tres"
        );
        assert_eq!(relative(base, Path::new("/game/art/x.png")), "x.png");
        let t = Target {
            kind: Kind::Godot,
            path: "../sprites/hero.tres".into(),
            scale: 1,
        };
        assert_eq!(
            resolve(Path::new("/game/art/hero.pxf"), &t),
            PathBuf::from("/game/sprites/hero.tres")
        );
    }

    #[test]
    fn sprite_frames_has_an_animation_per_tag() {
        let mut doc = Document::new(16, 8);
        for _ in 0..3 {
            doc.add_frame(doc.frames.len());
        }
        doc.frames[1].delay_ms = 250;
        let tag = |from, to, direction| Tag {
            repeat: 0,
            name: "walk".into(),
            from,
            to,
            direction,
            colour: [0; 4],
        };
        doc.tags = vec![
            tag(0, 1, Direction::Forward),
            tag(1, 3, Direction::PingPong),
        ];
        let tres = sprite_frames(&doc, 2, 2, "res://hero.png");
        assert!(tres.starts_with("[gd_resource type=\"SpriteFrames\" load_steps=6 format=3]"));
        assert!(tres.contains("path=\"res://hero.png\""));
        // frame 3 is in column 1, row 1 of a 2-wide sheet at 2×
        assert!(tres.contains("region = Rect2(32, 16, 32, 16)"), "{tres}");
        assert!(tres.contains("\"name\": &\"walk\""));
        assert!(tres.contains("\"name\": &\"walk 2\""), "names are unique");
        assert!(tres.contains("\"duration\": 2.5"));
        // ping-pong 1,2,3 plays 1 2 3 2
        let pong = &tres[tres.find("walk 2").unwrap() - 200..];
        assert_eq!(pong.matches("SubResource(\"frame_2\")").count(), 2);
    }

    #[test]
    fn godot_targets_need_a_godot_project() {
        let dir = temp("godot");
        let mut doc = Document::new(4, 4);
        doc.exports.targets.push(Target {
            kind: Kind::Godot,
            path: "game/sprites/hero.tres".into(),
            scale: 1,
        });
        let project = dir.join("hero.pxf");
        let err = run(&doc, &project).unwrap_err();
        assert!(err.contains("project.godot"), "{err}");

        std::fs::create_dir_all(dir.join("game")).unwrap();
        std::fs::write(dir.join("game/project.godot"), "").unwrap();
        let written = run(&doc, &project).unwrap();
        assert_eq!(written.len(), 2);
        let tres = std::fs::read_to_string(dir.join("game/sprites/hero.tres")).unwrap();
        assert!(tres.contains("path=\"res://sprites/hero.png\""), "{tres}");
        assert!(dir.join("game/sprites/hero.png").is_file());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn other_targets_write_their_files() {
        let dir = temp("kinds");
        let mut doc = Document::new(4, 4);
        doc.add_frame(1);
        for (kind, path) in [
            (Kind::Png, "out/a.png"),
            (Kind::Sheet, "out/b.png"),
            (Kind::Gif, "out/c.gif"),
        ] {
            doc.exports.targets.push(Target {
                kind,
                path: path.into(),
                scale: 2,
            });
        }
        let written = run(&doc, &dir.join("art.pxf")).unwrap();
        assert_eq!(written.len(), 4, "the sheet brings its JSON");
        for p in written {
            assert!(p.is_file(), "{}", p.display());
        }
        let sheet = image::open(dir.join("out/b.png")).unwrap();
        assert_eq!((sheet.width(), sheet.height()), (16, 8));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn variants_sync_beside_the_art() {
        let dir = temp("variants");
        let mut doc = Document::new(2, 1);
        doc.buffer_mut(0, 0)[0] = [255, 0, 0, 255];
        doc.exports.targets.push(Target {
            kind: Kind::Png,
            path: "out/hero.png".into(),
            scale: 1,
        });
        doc.variants.push(crate::variants::Variant {
            name: "Blue".into(),
            swaps: vec![([255, 0, 0, 255], [0, 0, 255, 255])],
        });
        let written = run(&doc, &dir.join("hero.pxf")).unwrap();
        assert_eq!(
            written,
            vec![dir.join("out/hero.png"), dir.join("out/hero_blue.png")]
        );
        let blue = image::open(dir.join("out/hero_blue.png"))
            .unwrap()
            .to_rgba8();
        assert_eq!(blue.get_pixel(0, 0).0, [0, 0, 255, 255]);
        let red = image::open(dir.join("out/hero.png")).unwrap().to_rgba8();
        assert_eq!(red.get_pixel(0, 0).0, [255, 0, 0, 255]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn unity_targets_install_the_importer_once() {
        let dir = temp("unity");
        let mut doc = Document::new(4, 4);
        doc.exports.targets.push(Target {
            kind: Kind::Unity,
            path: "game/Assets/Sprites/hero.png".into(),
            scale: 1,
        });
        let project = dir.join("art/hero.pxf");
        let err = run(&doc, &project).unwrap_err();
        assert!(err.contains("Unity project"), "{err}");
        std::fs::create_dir_all(dir.join("art/game/ProjectSettings")).unwrap();
        std::fs::create_dir_all(dir.join("art/game/Assets")).unwrap();
        let written = run(&doc, &project).unwrap();
        let importer = dir.join("art/game/Assets/Editor/PixelForge/PixelForgeImporter.cs");
        assert_eq!(written.len(), 3, "sheet, JSON and the importer");
        assert!(importer.is_file());
        assert!(dir.join("art/game/Assets/Sprites/hero.json").is_file());
        let again = run(&doc, &project).unwrap();
        assert_eq!(again.len(), 2, "the importer is already there");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn normal_maps_sync_beside_the_art() {
        let dir = temp("normals");
        let mut doc = Document::new(3, 3);
        doc.add_frame(1);
        doc.buffer_mut(1, 0)[4] = [9, 9, 9, 255];
        doc.add_layer(1, "Normals");
        doc.layers[1].normal = true;
        doc.buffer_mut(1, 1)[4] = crate::normals::FLAT;
        doc.exports.targets.push(Target {
            kind: Kind::Sheet,
            path: "out/hero.png".into(),
            scale: 1,
        });
        let written = run(&doc, &dir.join("hero.pxf")).unwrap();
        let normal = dir.join("out/hero_n.png");
        assert!(written.contains(&normal));
        let (art, n) = (
            image::open(dir.join("out/hero.png")).unwrap().to_rgba8(),
            image::open(&normal).unwrap().to_rgba8(),
        );
        assert_eq!(art.dimensions(), n.dimensions(), "the same layout");
        // frame 2 sits beside frame 1: its middle pixel, in each sheet
        assert_eq!(
            art.get_pixel(4, 1).0,
            [9, 9, 9, 255],
            "the art has no normals in it"
        );
        assert_eq!(n.get_pixel(4, 1).0, crate::normals::FLAT);
        assert_eq!(n.get_pixel(1, 1).0[3], 0);
        std::fs::remove_dir_all(&dir).ok();
    }
}
