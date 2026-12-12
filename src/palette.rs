//! Colour palettes: the default palette, palette files (`.hex`, `.gpl`,
//! `.pal`, palette images), Lospec palettes, and the colour maths behind
//! indexed mode, shading and dithering.

use std::collections::HashMap;

use crate::document::{Rgba, TRANSPARENT};

/// A general-purpose 32-colour starter palette: a grey ramp, then warm,
/// green, blue and purple ramps that work for sprites and tiles.
pub const DEFAULT: [u32; 32] = [
    0x000000, 0x1c1c24, 0x3a3a48, 0x5e5e70, 0x8a8a9c, 0xb8b8c6, 0xe2e2ea, 0xffffff, //
    0x3b1f1a, 0x6e2c22, 0xa83a2c, 0xe0543a, 0xf08a4b, 0xf6c060, 0xfbe89a, 0xfff6d8, //
    0x14301e, 0x1f5a2e, 0x2e8a3c, 0x5cbf4a, 0xa3e06a, 0x1a2c4e, 0x234a8c, 0x3a78d0, //
    0x6aaef0, 0xa8dcff, 0x2c1a40, 0x5a2c78, 0x9a48b0, 0xd87ac8, 0x7a4a30, 0xb07a4a,
];

pub fn rgb(hex: u32) -> Rgba {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255]
}

pub fn default_palette() -> Vec<Rgba> {
    DEFAULT.iter().copied().map(rgb).collect()
}

/// Parse a `.hex` palette (lines of `RRGGBB`, optional `#`, blank lines and
/// `;` comments ignored).
pub fn parse_hex(text: &str) -> Result<Vec<Rgba>, String> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim().trim_start_matches('#');
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        if line.len() != 6 {
            return Err(format!("line {}: expected RRGGBB", n + 1));
        }
        let v = u32::from_str_radix(line, 16).map_err(|_| format!("line {}: not hex", n + 1))?;
        out.push(rgb(v));
    }
    Ok(out)
}

pub fn to_hex(colours: &[Rgba]) -> String {
    colours
        .iter()
        .map(|c| format!("{:02x}{:02x}{:02x}\n", c[0], c[1], c[2]))
        .collect()
}

/// How different two colours look: a weighted RGB distance ("redmean"),
/// cheap and much closer to perception than plain RGB.
pub fn distance(a: Rgba, b: Rgba) -> u32 {
    let rmean = (a[0] as i32 + b[0] as i32) / 2;
    let (dr, dg, db) = (
        a[0] as i32 - b[0] as i32,
        a[1] as i32 - b[1] as i32,
        a[2] as i32 - b[2] as i32,
    );
    (((512 + rmean) * dr * dr) / 256 + 4 * dg * dg + ((767 - rmean) * db * db) / 256) as u32
}

/// Index of the palette colour closest to `c` (by colour, ignoring alpha).
pub fn nearest(palette: &[Rgba], c: Rgba) -> Option<usize> {
    (0..palette.len()).min_by_key(|&i| distance(palette[i], c))
}

/// `c` as indexed mode stores it: clear if mostly transparent, otherwise
/// the nearest palette colour.
pub fn snap(palette: &[Rgba], c: Rgba) -> Rgba {
    if c[3] < 128 {
        return TRANSPARENT;
    }
    nearest(palette, c).map_or(c, |i| palette[i])
}

/// Recolour pixels after the palette changes from `old` to `new`: a pixel
/// using old colour `i` takes new colour `i` (a palette swap); any other
/// pixel snaps to the nearest new colour.
pub fn remap(pixels: &mut [Rgba], old: &[Rgba], new: &[Rgba]) {
    let mut cache: HashMap<Rgba, Rgba> = HashMap::new();
    for p in pixels.iter_mut() {
        if p[3] == 0 {
            continue;
        }
        *p = *cache
            .entry(*p)
            .or_insert_with(|| match old.iter().position(|c| c == p) {
                Some(i) if i < new.len() => new[i],
                _ => snap(new, *p),
            });
    }
}

/// One step along a ramp for the shading brush: the colour `step`
/// places after `c` in `ramp`, clamped to its ends. `None` when `c`
/// isn't in the ramp (shading leaves those pixels alone).
pub fn shade(ramp: &[Rgba], c: Rgba, step: i32) -> Option<Rgba> {
    let i = ramp.iter().position(|r| *r == c)? as i32;
    let j = (i + step).clamp(0, ramp.len() as i32 - 1);
    Some(ramp[j as usize])
}

/// Shading across several ramps: the step along whichever ramp holds
/// `c` (the first, if several do).
pub fn shade_any(ramps: &[Vec<Rgba>], c: Rgba, step: i32) -> Option<Rgba> {
    ramps.iter().find_map(|r| shade(r, c, step))
}

/// Ordered-dither threshold for (x, y) from an n×n Bayer matrix (n = 2, 4
/// or 8), in 0..1. A pixel at gradient position t takes the second colour
/// when t > threshold, which spreads the change into a regular pattern.
pub fn bayer(n: u32, x: i32, y: i32) -> f32 {
    // M(2n)[y][x] = 4·M(2)[y mod 2][x mod 2] + M(n)[y/2][x/2], with
    // M(2) = [0 2; 3 1]: the lowest bits pick the coarsest pattern
    let (mut x, mut y) = (x.rem_euclid(n as i32) as u32, y.rem_euclid(n as i32) as u32);
    let (mut v, mut size) = (0u32, 1u32);
    while size < n {
        let q = [[0, 2], [3, 1]][(y & 1) as usize][(x & 1) as usize];
        v = v * 4 + q;
        x >>= 1;
        y >>= 1;
        size *= 2;
    }
    (v as f32 + 0.5) / (n * n) as f32
}

/// A GIMP palette (`.gpl`): Lospec, GIMP, Krita and Inkscape all use it.
pub fn parse_gpl(text: &str) -> Result<Vec<Rgba>, String> {
    let mut lines = text.lines();
    if !lines.next().is_some_and(|l| l.trim() == "GIMP Palette") {
        return Err("not a GIMP palette (no \"GIMP Palette\" header)".into());
    }
    let mut out = Vec::new();
    for (n, line) in lines.enumerate() {
        let line = line.trim();
        if line.is_empty()
            || line.starts_with('#')
            || line.contains(':') && !line.starts_with(|c: char| c.is_ascii_digit())
        {
            continue; // comments, Name: and Columns: headers
        }
        let v: Vec<u8> = line
            .split_whitespace()
            .take(3)
            .map(|p| p.parse::<u8>())
            .collect::<Result<_, _>>()
            .map_err(|_| format!("line {}: expected R G B", n + 2))?;
        if v.len() < 3 {
            return Err(format!("line {}: expected R G B", n + 2));
        }
        out.push([v[0], v[1], v[2], 255]);
    }
    Ok(out)
}

pub fn to_gpl(colours: &[Rgba], name: &str) -> String {
    let mut s = format!("GIMP Palette\nName: {name}\nColumns: 8\n#\n");
    for c in colours {
        s.push_str(&format!(
            "{:3} {:3} {:3}\t{:02x}{:02x}{:02x}\n",
            c[0], c[1], c[2], c[0], c[1], c[2]
        ));
    }
    s
}

/// A JASC palette (`.pal`, from Paint Shop Pro; many tools write it).
pub fn parse_jasc(text: &str) -> Result<Vec<Rgba>, String> {
    let mut lines = text.lines().map(str::trim);
    if lines.next() != Some("JASC-PAL") {
        return Err("not a JASC palette".into());
    }
    lines.next(); // version
    let n: usize = lines
        .next()
        .and_then(|l| l.parse().ok())
        .ok_or("the palette has no colour count")?;
    let mut out = Vec::with_capacity(n.min(256));
    for line in lines.filter(|l| !l.is_empty()).take(n) {
        let v: Vec<u8> = line
            .split_whitespace()
            .map(|p| p.parse::<u8>())
            .collect::<Result<_, _>>()
            .map_err(|_| format!("bad colour \"{line}\""))?;
        if v.len() < 3 {
            return Err(format!("bad colour \"{line}\""));
        }
        out.push([v[0], v[1], v[2], 255]);
    }
    Ok(out)
}

/// The distinct opaque colours of an image, in reading order: Lospec's
/// "PNG image (1x)" download is one pixel per colour.
pub fn from_pixels(pixels: &[Rgba]) -> Result<Vec<Rgba>, String> {
    let mut out: Vec<Rgba> = Vec::new();
    for p in pixels.iter().filter(|p| p[3] > 0) {
        let c = [p[0], p[1], p[2], 255];
        if !out.contains(&c) {
            if out.len() == 256 {
                return Err("the image has more than 256 colours".into());
            }
            out.push(c);
        }
    }
    Ok(out)
}

/// Read a palette file by its extension: `.hex`, `.gpl`, `.pal`, or an
/// image (`.png`, `.gif`).
pub fn load(path: &std::path::Path) -> Result<Vec<Rgba>, String> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_default();
    load_bytes(&name, &std::fs::read(path).map_err(|e| e.to_string())?)
}

/// [`load`] for a file's contents, by its name's extension.
pub fn load_bytes(name: &str, bytes: &[u8]) -> Result<Vec<Rgba>, String> {
    let ext = std::path::Path::new(name)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let colours = match ext.as_str() {
        "png" | "gif" => {
            let img = image::load_from_memory(bytes)
                .map_err(|e| e.to_string())?
                .to_rgba8();
            from_pixels(&img.pixels().map(|p| p.0).collect::<Vec<_>>())?
        }
        _ => {
            let text =
                String::from_utf8(bytes.to_vec()).map_err(|_| "not a text palette".to_string())?;
            match ext.as_str() {
                "gpl" => parse_gpl(&text)?,
                "pal" => parse_jasc(&text)?,
                _ => parse_hex(&text)?,
            }
        }
    };
    if colours.is_empty() {
        return Err("that palette has no colours".into());
    }
    Ok(colours)
}

/// Write a palette as `.gpl` or `.hex`, by extension.
pub fn save(path: &std::path::Path, colours: &[Rgba]) -> Result<(), String> {
    let is_gpl = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("gpl"));
    let text = if is_gpl {
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        to_gpl(colours, &name)
    } else {
        to_hex(colours)
    };
    crate::io::write_atomic(path, text.as_bytes())
}

/// The Lospec palette name in whatever was typed: a palette page URL, a
/// slug (`endesga-32`) or its title (`Endesga 32`).
pub fn lospec_slug(input: &str) -> Option<String> {
    let s = input.trim().trim_end_matches('/');
    let s = s.rsplit("/palette-list/").next().unwrap_or(s);
    let s = s.trim_end_matches(".json").trim_end_matches(".hex");
    let slug: String = s
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_whitespace() || c == '_' {
                '-'
            } else {
                c
            }
        })
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    let slug = slug.trim_matches('-').to_string();
    (!slug.is_empty()).then_some(slug)
}

pub fn lospec_url(slug: &str) -> String {
    format!("https://lospec.com/palette-list/{slug}.json")
}

/// A palette from Lospec's JSON: (name, author, colours).
pub fn parse_lospec(json: &serde_json::Value) -> Result<(String, String, Vec<Rgba>), String> {
    let colours: Vec<Rgba> = json["colors"]
        .as_array()
        .ok_or("Lospec sent no colours")?
        .iter()
        .filter_map(|c| c.as_str())
        .filter_map(|h| u32::from_str_radix(h.trim_start_matches('#'), 16).ok())
        .map(rgb)
        .collect();
    if colours.is_empty() {
        return Err("Lospec sent no colours".into());
    }
    let name = json["name"]
        .as_str()
        .unwrap_or("Lospec palette")
        .to_string();
    let author = json["author"].as_str().unwrap_or("").to_string();
    Ok((name, author, colours))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip() {
        let p = default_palette();
        assert_eq!(parse_hex(&to_hex(&p)).unwrap(), p);
    }

    #[test]
    fn hex_parse_tolerates_hash_comments_and_blanks() {
        let p = parse_hex("; my palette\n#ff0000\n\n00ff00\n").unwrap();
        assert_eq!(p, vec![[255, 0, 0, 255], [0, 255, 0, 255]]);
        assert!(parse_hex("fff").is_err());
        assert!(parse_hex("zzzzzz").is_err());
    }

    #[test]
    fn nearest_snap_and_remap() {
        let pal = vec![[0, 0, 0, 255], [250, 250, 250, 255], [200, 30, 30, 255]];
        assert_eq!(nearest(&pal, [210, 40, 20, 255]), Some(2));
        assert_eq!(snap(&pal, [240, 240, 255, 200]), [250, 250, 250, 255]);
        assert_eq!(snap(&pal, [240, 240, 255, 100]), TRANSPARENT);
        // a palette swap: by index for palette colours, nearest for others
        let new = vec![[0, 0, 40, 255], [255, 255, 200, 255], [30, 200, 30, 255]];
        let mut px = vec![pal[2], pal[0], TRANSPARENT, [245, 245, 245, 255]];
        remap(&mut px, &pal, &new);
        assert_eq!(px, vec![new[2], new[0], TRANSPARENT, new[1]]);
    }

    #[test]
    fn shading_walks_the_ramp_and_stops_at_the_ends() {
        let ramp = [[1, 1, 1, 255], [2, 2, 2, 255], [3, 3, 3, 255]];
        assert_eq!(shade(&ramp, ramp[1], 1), Some(ramp[2]));
        assert_eq!(shade(&ramp, ramp[2], 1), Some(ramp[2]));
        assert_eq!(shade(&ramp, ramp[0], -1), Some(ramp[0]));
        assert_eq!(shade(&ramp, [9, 9, 9, 255], 1), None);
    }

    #[test]
    fn bayer_matrices_use_every_level_once() {
        for n in [2u32, 4, 8] {
            let mut v: Vec<u32> = (0..n as i32)
                .flat_map(|y| (0..n as i32).map(move |x| (bayer(n, x, y) * (n * n) as f32) as u32))
                .collect();
            v.sort();
            assert_eq!(v, (0..n * n).collect::<Vec<_>>(), "{n}×{n}");
        }
        // the classic 2×2: 0 2 / 3 1
        let m: Vec<u32> = [(0, 0), (1, 0), (0, 1), (1, 1)]
            .iter()
            .map(|&(x, y)| (bayer(2, x, y) * 4.0) as u32)
            .collect();
        assert_eq!(m, [0, 2, 3, 1]);
        assert_eq!(bayer(4, -1, 5), bayer(4, 3, 1), "wraps, even below 0");
    }

    #[test]
    fn palette_file_formats() {
        let p = vec![[255, 0, 0, 255], [0, 128, 255, 255]];
        assert_eq!(parse_gpl(&to_gpl(&p, "x")).unwrap(), p);
        let gimp =
            "GIMP Palette\nName: Test\nColumns: 4\n# comment\n255   0   0\tRed\n  0 128 255\n";
        assert_eq!(parse_gpl(gimp).unwrap(), p);
        assert!(parse_gpl("hello").is_err());
        let jasc = "JASC-PAL\r\n0100\r\n2\r\n255 0 0\r\n0 128 255\r\n";
        assert_eq!(parse_jasc(jasc).unwrap(), p);
        let px = [p[0], p[0], TRANSPARENT, p[1]];
        assert_eq!(from_pixels(&px).unwrap(), p);
    }

    #[test]
    fn palette_files_load_and_save_by_extension() {
        let dir = std::env::temp_dir().join(format!("pf-pal-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = default_palette();
        for name in ["a.gpl", "a.hex"] {
            save(&dir.join(name), &p).unwrap();
            assert_eq!(load(&dir.join(name)).unwrap(), p, "{name}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn lospec_names_and_json() {
        for input in [
            "endesga-32",
            "Endesga 32",
            "https://lospec.com/palette-list/endesga-32",
            "https://lospec.com/palette-list/endesga-32.json/",
        ] {
            assert_eq!(lospec_slug(input).as_deref(), Some("endesga-32"), "{input}");
        }
        assert_eq!(lospec_slug("  / "), None);
        assert_eq!(
            lospec_url("pico-8"),
            "https://lospec.com/palette-list/pico-8.json"
        );
        let json =
            serde_json::json!({"name": "Two", "author": "Me", "colors": ["ff0000", "0080ff"]});
        let (name, author, colours) = parse_lospec(&json).unwrap();
        assert_eq!((name.as_str(), author.as_str()), ("Two", "Me"));
        assert_eq!(colours, vec![[255, 0, 0, 255], [0, 128, 255, 255]]);
        assert!(parse_lospec(&serde_json::json!({"error": "not found"})).is_err());
    }
}
