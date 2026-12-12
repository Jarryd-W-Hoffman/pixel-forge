//! `pixel-forge --export`: render files without opening a window, for
//! build scripts and game asset pipelines.
//!
//! ```text
//! pixel-forge --export --as sheet --json --scale 2 --split-tags -o build/ art/*.aseprite
//! ```

use std::path::{Path, PathBuf};

use crate::document::Document;
use crate::{anim, import, io};

/// What to write.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Format {
    /// One frame as a PNG.
    #[default]
    Png,
    Gif,
    /// Animated PNG.
    Apng,
    /// Animated WebP (lossless).
    Webp,
    /// All frames in one PNG, optionally with Aseprite-format JSON.
    Sheet,
    /// The whole document as an Aseprite file.
    Aseprite,
}

#[derive(Debug, PartialEq, Default)]
pub struct Export {
    pub inputs: Vec<PathBuf>,
    /// Format; guessed from `out`'s extension when not given.
    pub format: Option<Format>,
    /// A file (one input, no --split-tags) or a folder. Default: beside
    /// each input.
    pub out: Option<PathBuf>,
    pub scale: u32,
    /// Scale up with Scale2x/Scale3x instead of repeating pixels.
    pub smooth: bool,
    /// Only this tag's frames.
    pub tag: Option<String>,
    /// One output per tag.
    pub split_tags: bool,
    /// PNG: one file per slice.
    pub split_slices: bool,
    /// PNG: which frame, counted from 1.
    pub frame: usize,
    /// Sheet: frames per row (0 = one row).
    pub columns: usize,
    pub json: bool,
    /// Sheet: trim, pack, border, spacing and extrude.
    pub trim: bool,
    pub pack: bool,
    pub border: u32,
    pub spacing: u32,
    pub extrude: bool,
    /// A colour variant instead of the original; outputs are named
    /// FILE_VARIANT.
    pub variant: Option<String>,
}

pub const HELP: &str = "\
Export without opening a window:

  pixel-forge --export [OPTIONS] FILE...

  FILE                 .pxf, .aseprite/.ase, .gif, .png or sheet .json files
  --as png|gif|apng|webp|sheet|aseprite
                       what to write (default: from -o's extension, else png)
  -o, --out PATH       output file (one input) or folder (default: beside
                       each input)
  --scale N            scale each pixel up 1 to 16 times (default 1)
  --smooth             scale up with Scale2x/Scale3x, rounding off diagonal
                       steps (no new colours; uses the 2s and 3s in --scale)
  --tag NAME           only the frames of this tag
  --variant NAME       a colour variant instead of the original, named
                       FILE_VARIANT
  --split-tags         write one file per tag, named FILE-TAG
  --split-slices       png: write each slice on its own, named FILE-SLICE
  --frame N            png: which frame to write, from 1 (default 1)
  --columns N          sheet: frames per row (default: all in one row)
  --json               sheet: also write Aseprite-format JSON beside it
  --trim               sheet: cut each frame to the pixels it uses
  --pack               sheet: pack frames tightly; identical frames once
  --border N           sheet: N clear pixels round the sheet
  --spacing N          sheet: N clear pixels between frames
  --extrude            sheet: repeat frame edges a pixel outwards
";

fn number(
    v: Option<&str>,
    flag: &str,
    range: std::ops::RangeInclusive<usize>,
) -> Result<usize, String> {
    let v = v.ok_or_else(|| format!("{flag} needs a number"))?;
    v.parse::<usize>()
        .ok()
        .filter(|n| range.contains(n))
        .ok_or_else(|| {
            format!(
                "{flag} must be {} to {}, not {v}",
                range.start(),
                range.end()
            )
        })
}

/// Parse the arguments after `--export`.
pub fn parse(args: &[std::ffi::OsString]) -> Result<Export, String> {
    let mut e = Export {
        scale: 1,
        frame: 1,
        ..Default::default()
    };
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let s = arg.to_str().unwrap_or("");
        let mut value = |flag: &str| {
            it.next()
                .and_then(|v| v.to_str())
                .map(str::to_string)
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match s {
            "--as" => {
                e.format = Some(match value("--as")?.as_str() {
                    "png" => Format::Png,
                    "gif" => Format::Gif,
                    "sheet" => Format::Sheet,
                    "apng" => Format::Apng,
                    "webp" => Format::Webp,
                    "aseprite" | "ase" => Format::Aseprite,
                    f => {
                        return Err(format!(
                            "--as must be png, gif, apng, webp, sheet or aseprite, not {f}"
                        ))
                    }
                })
            }
            "-o" | "--out" => e.out = Some(value(s)?.into()),
            "--scale" => e.scale = number(Some(&value(s)?), s, 1..=16)? as u32,
            "--tag" => e.tag = Some(value(s)?),
            "--variant" => e.variant = Some(value(s)?),
            "--split-tags" => e.split_tags = true,
            "--smooth" => e.smooth = true,
            "--split-slices" => e.split_slices = true,
            "--frame" => e.frame = number(Some(&value(s)?), s, 1..=usize::MAX)?,
            "--columns" => e.columns = number(Some(&value(s)?), s, 0..=10_000)?,
            "--json" => e.json = true,
            "--trim" => e.trim = true,
            "--pack" => e.pack = true,
            "--extrude" => e.extrude = true,
            "--border" => e.border = number(Some(&value(s)?), s, 0..=1024)? as u32,
            "--spacing" => e.spacing = number(Some(&value(s)?), s, 0..=1024)? as u32,
            "--" => e.inputs.extend(it.by_ref().map(PathBuf::from)),
            f if f.starts_with('-') && f.len() > 1 => {
                return Err(format!("unknown export option {f} (try --help)"))
            }
            _ => e.inputs.push(arg.into()),
        }
    }
    if e.inputs.is_empty() {
        return Err("--export needs at least one file".into());
    }
    if e.tag.is_some() && e.split_tags {
        return Err("use --tag or --split-tags, not both".into());
    }
    if e.format.is_none() {
        let ext = e
            .out
            .as_deref()
            .and_then(Path::extension)
            .map(|x| x.to_string_lossy().to_lowercase());
        e.format = Some(match ext.as_deref() {
            Some("gif") => Format::Gif,
            Some("webp") => Format::Webp,
            Some("apng") => Format::Apng,
            Some("aseprite" | "ase") => Format::Aseprite,
            Some("png")
                if e.json
                    || e.columns > 0
                    || e.trim
                    || e.pack
                    || e.extrude
                    || e.border > 0
                    || e.spacing > 0 =>
            {
                Format::Sheet
            }
            _ => Format::Png,
        });
    }
    if e.split_slices && (e.format != Some(Format::Png) || e.split_tags) {
        return Err("--split-slices writes PNGs, one frame (it goes with --frame or --tag)".into());
    }
    if e.format == Some(Format::Aseprite) && (e.tag.is_some() || e.split_tags) {
        return Err("an Aseprite file holds every frame: leave out --tag and --split-tags".into());
    }
    let sheet_only = e.trim || e.pack || e.extrude || e.border > 0 || e.spacing > 0;
    if sheet_only && e.format != Some(Format::Sheet) {
        return Err("--trim, --pack, --extrude, --border and --spacing go with --as sheet".into());
    }
    if e.json && e.format != Some(Format::Sheet) {
        return Err("--json only goes with --as sheet".into());
    }
    Ok(e)
}

impl Export {
    fn format(&self) -> Format {
        self.format.unwrap_or_default()
    }

    /// Is `out` one file (rather than a folder to write into)?
    fn out_is_file(&self) -> bool {
        match &self.out {
            Some(p) => !p.is_dir() && p.extension().is_some(),
            None => false,
        }
    }

    /// Where the output for `input` (and `tag`, when splitting) goes.
    fn target(&self, input: &Path, tag: Option<&str>) -> PathBuf {
        if self.out_is_file() {
            return self.out.clone().expect("checked");
        }
        let dir = match &self.out {
            Some(d) => d.clone(),
            None => input.parent().map(Path::to_path_buf).unwrap_or_default(),
        };
        let mut name = import::stem(input);
        if let Some(t) = tag {
            name.push('-');
            name.push_str(&slug(t));
        }
        let ext = match self.format() {
            Format::Gif => "gif",
            Format::Png => "png",
            Format::Apng => {
                name.push_str("-anim");
                "png"
            }
            Format::Webp => "webp",
            Format::Aseprite => "aseprite",
            Format::Sheet => {
                name.push_str("-sheet");
                "png"
            }
        };
        dir.join(format!("{name}.{ext}"))
    }
}

/// A tag name as part of a file name.
pub fn slug(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

/// Write one output: a frame, the GIF of a tag (or everything), or a sheet.
fn write(e: &Export, doc: &Document, tag: Option<usize>, path: &Path) -> Result<(), String> {
    if e.format() == Format::Aseprite && e.smooth {
        return Err("an Aseprite file is saved at 1× (leave out --smooth)".into());
    }
    let (doc, scale) = crate::upscale::prepare(doc, e.scale, e.smooth);
    let doc = doc.as_ref();
    match e.format() {
        Format::Png => {
            let frame = match tag {
                Some(t) => doc.tags[t].from,
                None => e.frame - 1,
            };
            if frame >= doc.frames.len() {
                return Err(format!(
                    "there's no frame {} (it has {})",
                    frame + 1,
                    doc.frames.len()
                ));
            }
            io::export_png(doc, frame, scale, path)
        }
        Format::Gif => io::export_gif(doc, &anim::sequence(doc, tag), scale, path),
        Format::Apng => {
            io::write_atomic(path, &io::to_apng(doc, &anim::sequence(doc, tag), scale)?)
        }
        Format::Webp => {
            io::write_atomic(path, &io::to_webp(doc, &anim::sequence(doc, tag), scale)?)
        }
        Format::Aseprite => {
            if scale != 1 {
                return Err("an Aseprite file is saved at 1× (leave out --scale)".into());
            }
            for n in crate::ase_write::save_ase(path, doc)? {
                eprintln!("pixel-forge: {}: note: {n}", path.display());
            }
            Ok(())
        }
        Format::Sheet => crate::sheet::export_sheet(
            doc,
            &anim::frames_of(doc, tag),
            &crate::sheet::SheetOptions {
                scale,
                columns: e.columns,
                trim: e.trim,
                pack: e.pack,
                border: e.border,
                spacing: e.spacing,
                extrude: e.extrude,
            },
            e.json,
            path,
        )
        .map(|_| ()),
    }
}

/// Export every input. Prints each file written; returns how many inputs
/// failed (each failure is printed and the rest carry on).
pub fn run(e: &Export) -> usize {
    if e.inputs.len() > 1 && e.out_is_file() && !e.split_tags && !e.split_slices {
        eprintln!("pixel-forge: with several files, -o must be a folder");
        return e.inputs.len();
    }
    if let Some(dir) = e.out.as_ref().filter(|_| !e.out_is_file()) {
        if let Err(err) = std::fs::create_dir_all(dir) {
            eprintln!("pixel-forge: can't create {}: {err}", dir.display());
            return e.inputs.len();
        }
    }
    let mut failed = 0;
    for input in &e.inputs {
        match export_one(e, input) {
            Ok(written) => {
                for p in written {
                    println!("{}", p.display());
                }
            }
            Err(err) => {
                eprintln!("pixel-forge: {}: {err}", input.display());
                failed += 1;
            }
        }
    }
    failed
}

fn export_one(e: &Export, input: &Path) -> Result<Vec<PathBuf>, String> {
    let loaded = import::open_any(input)?;
    for w in &loaded.warnings {
        eprintln!("pixel-forge: {}: note: {w}", input.display());
    }
    let mut doc = loaded.doc;
    // a variant: its colours, and outputs named as if the file were FILE_VARIANT
    let renamed;
    let input = match &e.variant {
        Some(name) => {
            let v = doc
                .variants
                .iter()
                .position(|v| v.name.eq_ignore_ascii_case(name) || v.slug() == *name)
                .ok_or_else(|| {
                    let names: Vec<_> = doc.variants.iter().map(|v| v.name.as_str()).collect();
                    format!(
                        "no colour variant called \"{name}\" (it has: {})",
                        if names.is_empty() {
                            "none".into()
                        } else {
                            names.join(", ")
                        }
                    )
                })?;
            let slug = doc.variants[v].slug();
            doc = crate::variants::variant_doc(&doc, v);
            let stem = input.file_stem().unwrap_or_default().to_string_lossy();
            let ext = input
                .extension()
                .map_or(String::new(), |x| format!(".{}", x.to_string_lossy()));
            renamed = input.with_file_name(format!("{stem}_{slug}{ext}"));
            renamed.as_path()
        }
        None => input,
    };
    let mut jobs: Vec<(Option<usize>, PathBuf)> = Vec::new();
    if e.split_slices {
        return export_slices(e, &doc, input);
    }
    if e.split_tags {
        if doc.tags.is_empty() {
            return Err("it has no tags to split by".into());
        }
        if e.out_is_file() {
            return Err("with --split-tags, -o must be a folder".into());
        }
        for (i, t) in doc.tags.iter().enumerate() {
            jobs.push((Some(i), e.target(input, Some(&t.name))));
        }
    } else {
        let tag = match &e.tag {
            Some(name) => Some(
                doc.tags
                    .iter()
                    .position(|t| t.name.eq_ignore_ascii_case(name))
                    .ok_or_else(|| {
                        let names: Vec<_> = doc.tags.iter().map(|t| t.name.as_str()).collect();
                        format!(
                            "no tag called \"{name}\" (it has: {})",
                            if names.is_empty() {
                                "none".into()
                            } else {
                                names.join(", ")
                            }
                        )
                    })?,
            ),
            None => None,
        };
        jobs.push((tag, e.target(input, None)));
    }
    let mut written = Vec::new();
    for (tag, path) in jobs {
        write(e, &doc, tag, &path)?;
        let json = (e.json && e.format() == Format::Sheet).then(|| path.with_extension("json"));
        written.push(path);
        written.extend(json);
    }
    Ok(written)
}

/// `--split-slices`: every slice of one frame, a PNG each.
fn export_slices(e: &Export, doc: &Document, input: &Path) -> Result<Vec<PathBuf>, String> {
    if doc.slices.is_empty() {
        return Err("it has no slices".into());
    }
    if e.out_is_file() {
        return Err("with --split-slices, -o must be a folder".into());
    }
    let frame = match &e.tag {
        Some(name) => doc
            .tags
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case(name))
            .map(|t| t.from)
            .ok_or_else(|| format!("no tag called \"{name}\""))?,
        None => e.frame - 1,
    };
    if frame >= doc.frames.len() {
        return Err(format!(
            "there's no frame {} (it has {})",
            frame + 1,
            doc.frames.len()
        ));
    }
    let mut written = Vec::new();
    let (doc, scale) = crate::upscale::prepare(doc, e.scale, e.smooth);
    for s in &doc.slices {
        let path = e.target(input, Some(&s.name));
        let bytes = io::slice_png_bytes(&doc, frame, s, scale)?;
        std::fs::write(&path, bytes).map_err(|err| format!("{}: {err}", path.display()))?;
        written.push(path);
    }
    Ok(written)
}

/// `pixel-forge --script SCRIPT FILE [-o OUT]`: run a script on a file.
#[derive(Debug, PartialEq)]
pub struct ScriptJob {
    pub script: PathBuf,
    /// The file to run it on, or with `--new`, a blank canvas this size.
    pub input: Input,
    /// Where to write: a `.pxf` project or a `.png` of the first frame.
    /// Default: back over the input, when it's a `.pxf`.
    pub out: Option<PathBuf>,
    /// `--param name=value`, for the script's params.
    pub params: Vec<(String, String)>,
}

/// What a script job runs on.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    File(PathBuf),
    /// `--new WxH`: a blank, transparent canvas.
    New(u32, u32),
}

pub const SCRIPT_HELP: &str = "\
Run a script without opening a window:

  pixel-forge --script SCRIPT.rhai FILE [-o OUT]
  pixel-forge --script SCRIPT.rhai --new WxH -o OUT

  FILE                 any file Pixel Forge opens
  --new WxH            start from a blank canvas this size (up to 4096x4096)
  -o, --out PATH       write a .pxf project or a .png of the first frame
                       (default: save back over FILE, if it's a .pxf)
  --param NAME=VALUE   set one of the script's params (repeatable); the
                       rest take their defaults
";

/// Parse the arguments after `--script`.
pub fn parse_script(args: &[std::ffi::OsString]) -> Result<ScriptJob, String> {
    let mut plain = Vec::new();
    let mut out = None;
    let mut params = Vec::new();
    let mut new = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.to_str() {
            Some("--new") => {
                let size = it
                    .next()
                    .and_then(|s| s.to_str())
                    .ok_or("--new needs a size, like 320x180")?;
                new = Some(parse_size(size)?);
            }
            Some("-o" | "--out") => {
                out = Some(PathBuf::from(it.next().ok_or("-o needs a path")?));
            }
            Some("--param") => {
                let p = it
                    .next()
                    .and_then(|p| p.to_str())
                    .ok_or("--param needs NAME=VALUE")?;
                let (k, v) = p.split_once('=').ok_or("--param needs NAME=VALUE")?;
                params.push((k.to_string(), v.to_string()));
            }
            Some(s) if s.starts_with('-') && s.len() > 1 => {
                return Err(format!("unknown option {s} for --script"));
            }
            _ => plain.push(PathBuf::from(a)),
        }
    }
    match (plain.as_slice(), new) {
        ([script, input], None) => Ok(ScriptJob {
            script: script.clone(),
            input: Input::File(input.clone()),
            out,
            params,
        }),
        ([script], Some((w, h))) => {
            if out.is_none() {
                return Err("--new needs -o OUT: where to write the result".into());
            }
            Ok(ScriptJob {
                script: script.clone(),
                input: Input::New(w, h),
                out,
                params,
            })
        }
        (_, Some(_)) => {
            Err("--new goes instead of a file: --script SCRIPT.rhai --new WxH -o OUT".into())
        }
        _ => Err("--script needs a script and one file: --script SCRIPT.rhai FILE".into()),
    }
}

/// `320x180` (or `320×180`) as a canvas size.
fn parse_size(s: &str) -> Result<(u32, u32), String> {
    let bad = || format!("--new {s}: give a size like 320x180, each side 1 to 4096");
    let (w, h) = s.split_once(['x', 'X', '×']).ok_or_else(bad)?;
    let side = |v: &str| {
        v.trim()
            .parse::<u32>()
            .ok()
            .filter(|n| (1..=4096).contains(n))
    };
    Ok((side(w).ok_or_else(bad)?, side(h).ok_or_else(bad)?))
}

/// Run a script job, printing what the script prints. Returns an error
/// to show (nothing is written then).
pub fn run_script(job: &ScriptJob) -> Result<(), String> {
    let source = std::fs::read_to_string(&job.script)
        .map_err(|e| format!("{}: {e}", job.script.display()))?;
    let (doc, out) = match &job.input {
        Input::File(input) => {
            let loaded =
                import::open_any(input).map_err(|e| format!("{}: {e}", input.display()))?;
            let out = match &job.out {
                Some(o) => o.clone(),
                None if loaded.project => input.clone(),
                None => return Err("give -o OUT: only .pxf files are saved back in place".into()),
            };
            (loaded.doc, out)
        }
        Input::New(w, h) => (
            Document::new(*w, *h),
            job.out.clone().ok_or("--new needs -o OUT")?,
        ),
    };
    let info = crate::script::ScriptInfo::parse(
        &source,
        "",
        crate::script::ScriptSource::File(job.script.clone()),
    );
    let mut vars = crate::script::Vars {
        folder: Some(match job.script.parent() {
            Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
            _ => PathBuf::from("."),
        }),
        ..Default::default()
    };
    for (k, v) in &job.params {
        let p = info
            .params
            .iter()
            .find(|p| p.name == *k)
            .ok_or(format!("the script has no param “{k}”"))?;
        let value = crate::script_params::Value::parse(&p.kind, v)
            .map_err(|e| format!("--param {k}: {e}"))?;
        vars.params.push((k.clone(), value));
    }
    let result = crate::script::run_with(&source, &doc, (0, 0), None, &vars);
    let (outcome, log) = match result {
        Ok(o) => {
            let log = o.log.clone();
            (o, log)
        }
        Err((e, log)) => {
            for l in log {
                println!("{l}");
            }
            return Err(format!("{}: {e}", job.script.display()));
        }
    };
    for l in log {
        println!("{l}");
    }
    let mut doc = outcome.doc.unwrap_or(doc);
    for l in 0..doc.layers.len() {
        doc.absorb_tiles(l);
    }
    let ext = out
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    match ext.as_str() {
        "png" => io::export_png(&doc, 0, 1, &out),
        "pxf" => io::save_pxf(&out, &doc),
        _ => Err(format!("{}: write a .pxf or a .png", out.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Direction, Tag};

    fn parse_str(args: &[&str]) -> Result<Export, String> {
        let args: Vec<_> = args.iter().map(std::ffi::OsString::from).collect();
        parse(&args)
    }

    #[test]
    fn options_parse_and_check() {
        let e = parse_str(&[
            "--as",
            "sheet",
            "--json",
            "--scale",
            "4",
            "--columns",
            "3",
            "-o",
            "out",
            "a.ase",
            "b.pxf",
        ])
        .unwrap();
        assert_eq!(e.format, Some(Format::Sheet));
        assert_eq!((e.scale, e.columns, e.json), (4, 3, true));
        assert_eq!(e.inputs.len(), 2);
        assert_eq!(
            parse_str(&["-o", "x.gif", "a.pxf"]).unwrap().format,
            Some(Format::Gif)
        );
        assert_eq!(parse_str(&["a.pxf"]).unwrap().format, Some(Format::Png));
        assert_eq!(
            parse_str(&["--", "-odd.pxf"]).unwrap().inputs,
            [PathBuf::from("-odd.pxf")]
        );
        for bad in [
            vec![],
            vec!["--scale", "40", "a.pxf"],
            vec!["--scale"],
            vec!["--as", "bmp", "a.pxf"],
            vec!["--json", "a.pxf"],
            vec!["--tag", "x", "--split-tags", "a.pxf"],
            vec!["--frame", "0", "a.pxf"],
            vec!["--bogus", "a.pxf"],
        ] {
            assert!(parse_str(&bad).is_err(), "{bad:?} should fail");
        }
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pf-cli-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn walker() -> Document {
        let mut d = Document::new(2, 2);
        for f in 1..4 {
            d.add_frame(f);
        }
        for (name, from, to) in [("Idle", 0, 1), ("Run Fast", 2, 3)] {
            d.tags.push(Tag {
                repeat: 0,
                name: name.into(),
                from,
                to,
                direction: Direction::Forward,
                colour: [1, 2, 3, 255],
            });
        }
        d
    }

    #[test]
    fn animated_formats_and_sheet_options() {
        let d = dir("anim");
        let input = d.join("walker.pxf");
        io::save_pxf(&input, &walker()).unwrap();
        let i = input.to_str().unwrap();
        assert_eq!(run(&parse_str(&["--as", "apng", i]).unwrap()), 0);
        assert_eq!(
            run(&parse_str(&["-o", d.join("w.webp").to_str().unwrap(), i]).unwrap()),
            0
        );
        assert!(d.join("walker-anim.png").exists());
        assert_eq!(&std::fs::read(d.join("w.webp")).unwrap()[8..12], b"WEBP");
        let e = parse_str(&[
            "--trim",
            "--pack",
            "--spacing",
            "1",
            "--json",
            "-o",
            d.join("s.png").to_str().unwrap(),
            i,
        ])
        .unwrap();
        assert_eq!(e.format, Some(Format::Sheet), "sheet options mean a sheet");
        assert_eq!(run(&e), 0);
        assert!(d.join("s.json").exists());
        assert!(parse_str(&["--as", "gif", "--trim", i]).is_err());
    }

    #[test]
    fn converts_to_aseprite() {
        let d = dir("to-ase");
        let input = d.join("walker.pxf");
        io::save_pxf(&input, &walker()).unwrap();
        let e = parse_str(&[
            "-o",
            d.join("out").to_str().unwrap(),
            "--as",
            "aseprite",
            input.to_str().unwrap(),
        ])
        .unwrap();
        assert_eq!(run(&e), 0);
        let back =
            crate::ase::from_ase(&std::fs::read(d.join("out/walker.aseprite")).unwrap()).unwrap();
        assert_eq!(back.doc.tags, walker().tags);
        let guessed = parse_str(&["-o", "x.ase", "a.pxf"]).unwrap();
        assert_eq!(guessed.format, Some(Format::Aseprite));
        assert!(parse_str(&["--as", "aseprite", "--tag", "Idle", "a.pxf"]).is_err());
    }

    #[test]
    fn smooth_exports_round_off_diagonals() {
        let d = dir("smooth");
        let input = d.join("line.pxf");
        let mut doc = Document::new(4, 4);
        for i in 0..4 {
            doc.buffer_mut(0, 0)[i * 4 + i] = [255, 0, 0, 255];
        }
        io::save_pxf(&input, &doc).unwrap();
        let out = |name: &str, args: &[&str]| {
            let o = d.join(name);
            let mut a = args.to_vec();
            a.extend(["-o", o.to_str().unwrap(), input.to_str().unwrap()]);
            assert_eq!(run(&parse_str(&a).unwrap()), 0);
            image::open(o).unwrap().to_rgba8()
        };
        let plain = out("plain.png", &["--scale", "6"]);
        let smooth = out("smooth.png", &["--scale", "6", "--smooth"]);
        assert_eq!(smooth.dimensions(), (24, 24));
        assert_ne!(plain, smooth);
        // still only the colours it started with
        assert!(smooth
            .pixels()
            .all(|p| p.0 == [255, 0, 0, 255] || p.0 == [0, 0, 0, 0]));
        // a scale with no 2 or 3 in it is plain
        assert_eq!(
            out("five.png", &["--scale", "5", "--smooth"]),
            out("five-plain.png", &["--scale", "5"])
        );
        // a sheet: frames smoothed one by one
        let sheet = out("sheet.png", &["--as", "sheet", "--scale", "2", "--smooth"]);
        assert_eq!(sheet.dimensions(), (8, 8));
        assert!(
            parse_str(&["--as", "aseprite", "--smooth", input.to_str().unwrap()])
                .map(|e| run(&e))
                .unwrap()
                > 0
        );
    }

    #[test]
    fn slices_export_one_png_each() {
        use crate::slices::{Rect, Slice};
        let d = dir("slices");
        let input = d.join("ui.pxf");
        let mut doc = walker();
        doc.buffer_mut(0, 0)[1] = [9, 9, 9, 255];
        doc.slices
            .push(Slice::new("Close Button", Rect::new(1, 0, 1, 2), [0; 4]));
        doc.slices
            .push(Slice::new("edge", Rect::new(-1, -1, 2, 2), [0; 4]));
        io::save_pxf(&input, &doc).unwrap();
        let e = parse_str(&["--split-slices", "--scale", "2", input.to_str().unwrap()]).unwrap();
        assert_eq!(run(&e), 0);
        let img = image::open(d.join("ui-close-button.png"))
            .unwrap()
            .to_rgba8();
        assert_eq!(img.dimensions(), (2, 4));
        assert_eq!(img.get_pixel(0, 0).0, [9, 9, 9, 255]);
        let edge = image::open(d.join("ui-edge.png")).unwrap().to_rgba8();
        assert_eq!(edge.get_pixel(0, 0).0[3], 0, "off the canvas: clear");
        assert!(parse_str(&["--split-slices", "--as", "gif", "a.pxf"]).is_err());
    }

    #[test]
    fn exports_a_colour_variant() {
        let d = dir("variant");
        let input = d.join("hero.pxf");
        let mut doc = walker();
        doc.buffer_mut(0, 0)[0] = [255, 0, 0, 255];
        doc.variants.push(crate::variants::Variant {
            name: "Blue Team".into(),
            swaps: vec![([255, 0, 0, 255], [0, 0, 255, 255])],
        });
        io::save_pxf(&input, &doc).unwrap();
        for name in ["blue team", "blue-team"] {
            let e = parse_str(&["--variant", name, input.to_str().unwrap()]).unwrap();
            assert_eq!(run(&e), 0);
            let img = image::open(d.join("hero_blue-team.png"))
                .unwrap()
                .to_rgba8();
            assert_eq!(img.get_pixel(0, 0).0, [0, 0, 255, 255]);
        }
        let e = parse_str(&["--variant", "nope", input.to_str().unwrap()]).unwrap();
        assert_eq!(run(&e), 1, "an unknown variant is an error");
    }

    #[test]
    fn batch_export_writes_every_file() {
        let d = dir("batch");
        let input = d.join("hero.pxf");
        io::save_pxf(&input, &walker()).unwrap();
        let ase = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/aseprite/basic-16x16.aseprite");
        let out = d.join("build");
        let e = parse_str(&[
            "--as",
            "sheet",
            "--json",
            "--scale",
            "2",
            "--split-tags",
            "-o",
            out.to_str().unwrap(),
            input.to_str().unwrap(),
        ])
        .unwrap();
        assert_eq!(run(&e), 0);
        for f in [
            "hero-idle-sheet.png",
            "hero-idle-sheet.json",
            "hero-run-fast-sheet.png",
            "hero-run-fast-sheet.json",
        ] {
            assert!(out.join(f).exists(), "{f}");
        }
        let (w, h) = image::image_dimensions(out.join("hero-idle-sheet.png")).unwrap();
        assert_eq!((w, h), (8, 4), "two 2×2 frames at 2×");

        // several inputs into a folder, one of them broken
        let e = parse_str(&[
            "--as",
            "gif",
            "-o",
            out.to_str().unwrap(),
            input.to_str().unwrap(),
            ase.to_str().unwrap(),
            "missing.pxf",
        ])
        .unwrap();
        assert_eq!(run(&e), 1, "only the missing file fails");
        assert!(out.join("hero.gif").exists() && out.join("basic-16x16.gif").exists());

        // one input, one named file; a tag that isn't there
        let single = d.join("frame.png");
        let e = parse_str(&[
            "--frame",
            "4",
            "-o",
            single.to_str().unwrap(),
            input.to_str().unwrap(),
        ])
        .unwrap();
        assert_eq!(run(&e), 0);
        assert!(single.exists());
        let e = parse_str(&["--tag", "jump", input.to_str().unwrap()]).unwrap();
        assert_eq!(run(&e), 1);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn script_jobs() {
        let args = |v: &[&str]| v.iter().map(std::ffi::OsString::from).collect::<Vec<_>>();
        let job = parse_script(&args(&["s.rhai", "a.pxf", "-o", "b.png"])).unwrap();
        assert_eq!(job.out, Some(PathBuf::from("b.png")));
        assert!(parse_script(&args(&["s.rhai"])).is_err());
        assert!(parse_script(&args(&["s.rhai", "a.pxf", "--frame", "2"])).is_err());
        let job = parse_script(&args(&["s.rhai", "--param", "n=3", "a.pxf"])).unwrap();
        assert_eq!(job.params, vec![("n".to_string(), "3".to_string())]);
        assert!(parse_script(&args(&["s.rhai", "a.pxf", "--param", "n"])).is_err());

        let dir = std::env::temp_dir().join(format!("pf-cli-script-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (art, script) = (dir.join("art.pxf"), dir.join("fill.rhai"));
        io::save_pxf(&art, &Document::new(2, 2)).unwrap();
        std::fs::write(&script, "sprite.fill(rgb(255, 0, 0));").unwrap();
        let job = ScriptJob {
            script: script.clone(),
            input: Input::File(art.clone()),
            out: None,
            params: Vec::new(),
        };
        run_script(&job).unwrap();
        assert_eq!(
            io::load_pxf(&art).unwrap().buffer(0, 0)[3],
            [255, 0, 0, 255]
        );
        // a PNG input needs -o; a failing script writes nothing
        std::fs::write(&script, "sprite.layer = 5;").unwrap();
        let err = run_script(&job).unwrap_err();
        assert!(err.contains("no layer 5"), "{err}");
        // params from the command line, checked against the script's
        std::fs::write(
            &script,
            "// param: g int 0..255 = 0\nsprite.fill(rgb(0, params.g, 0));",
        )
        .unwrap();
        let mut job = job;
        job.params = vec![("g".into(), "300".into())];
        run_script(&job).unwrap();
        assert_eq!(
            io::load_pxf(&art).unwrap().buffer(0, 0)[0],
            [0, 255, 0, 255]
        );
        job.params = vec![("nope".into(), "1".into())];
        assert!(run_script(&job).unwrap_err().contains("no param"));
        job.params = vec![("g".into(), "lots".into())];
        assert!(run_script(&job).unwrap_err().contains("whole number"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn scripts_on_a_new_canvas_import_from_their_folder() {
        let args = |v: &[&str]| v.iter().map(std::ffi::OsString::from).collect::<Vec<_>>();
        let job = parse_script(&args(&["s.rhai", "--new", "320x180", "-o", "t.pxf"])).unwrap();
        assert_eq!(job.input, Input::New(320, 180));
        assert_eq!(parse_size("8×4"), Ok((8, 4)));
        for bad in [
            vec!["s.rhai", "--new", "320x180"],                     // no -o
            vec!["s.rhai", "a.pxf", "--new", "8x8", "-o", "b.pxf"], // both
            vec!["s.rhai", "--new", "0x8", "-o", "b.pxf"],
            vec!["s.rhai", "--new", "5000x8", "-o", "b.pxf"],
            vec!["s.rhai", "--new", "big", "-o", "b.pxf"],
        ] {
            assert!(parse_script(&args(&bad)).is_err(), "{bad:?}");
        }

        let dir = std::env::temp_dir().join(format!("pf-cli-new-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("kit.rhai"),
            "fn dot(x, y) { this.set(x, y, rgb(9, 8, 7)); }",
        )
        .unwrap();
        std::fs::write(dir.join("draw.rhai"), "import \"kit\";\nsprite.dot(3, 1);").unwrap();
        let out = dir.join("out.pxf");
        run_script(&ScriptJob {
            script: dir.join("draw.rhai"),
            input: Input::New(6, 4),
            out: Some(out.clone()),
            params: Vec::new(),
        })
        .unwrap();
        let doc = io::load_pxf(&out).unwrap();
        assert_eq!((doc.width, doc.height), (6, 4));
        assert_eq!(doc.buffer(0, 0)[6 + 3], [9, 8, 7, 255]);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
