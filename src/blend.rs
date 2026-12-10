//! Layer blend modes: how a layer's colours combine with what's below.
//!
//! The same 19 modes as Aseprite, in its numbering (so `.aseprite` files
//! keep theirs). The blend functions are the standard (W3C) ones, in 8-bit
//! integer arithmetic rounded the way Aseprite rounds, so a file looks the
//! same in both: the tests compare against Aseprite's own renders.

use crate::document::Rgba;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlendMode {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColourDodge,
    ColourBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Colour,
    Luminosity,
    Addition,
    Subtract,
    Divide,
}

impl BlendMode {
    /// In Aseprite's order: a mode's index is its number in the file.
    pub const ALL: [BlendMode; 19] = [
        BlendMode::Normal,
        BlendMode::Multiply,
        BlendMode::Screen,
        BlendMode::Overlay,
        BlendMode::Darken,
        BlendMode::Lighten,
        BlendMode::ColourDodge,
        BlendMode::ColourBurn,
        BlendMode::HardLight,
        BlendMode::SoftLight,
        BlendMode::Difference,
        BlendMode::Exclusion,
        BlendMode::Hue,
        BlendMode::Saturation,
        BlendMode::Colour,
        BlendMode::Luminosity,
        BlendMode::Addition,
        BlendMode::Subtract,
        BlendMode::Divide,
    ];

    pub fn from_ase(id: u16) -> Option<Self> {
        Self::ALL.get(id as usize).copied()
    }

    #[cfg_attr(not(test), allow(dead_code))] // .aseprite saving (M14) writes it
    pub fn ase_id(self) -> u16 {
        Self::ALL.iter().position(|m| *m == self).unwrap_or(0) as u16
    }

    /// The name in `.pxf` files.
    pub fn key(self) -> &'static str {
        match self {
            BlendMode::Normal => "normal",
            BlendMode::Multiply => "multiply",
            BlendMode::Screen => "screen",
            BlendMode::Overlay => "overlay",
            BlendMode::Darken => "darken",
            BlendMode::Lighten => "lighten",
            BlendMode::ColourDodge => "colour-dodge",
            BlendMode::ColourBurn => "colour-burn",
            BlendMode::HardLight => "hard-light",
            BlendMode::SoftLight => "soft-light",
            BlendMode::Difference => "difference",
            BlendMode::Exclusion => "exclusion",
            BlendMode::Hue => "hue",
            BlendMode::Saturation => "saturation",
            BlendMode::Colour => "colour",
            BlendMode::Luminosity => "luminosity",
            BlendMode::Addition => "addition",
            BlendMode::Subtract => "subtract",
            BlendMode::Divide => "divide",
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.key() == s)
    }

    /// The name in Aseprite's sprite-sheet JSON.
    pub fn json_key(self) -> &'static str {
        match self {
            BlendMode::ColourDodge => "color_dodge",
            BlendMode::ColourBurn => "color_burn",
            BlendMode::HardLight => "hard_light",
            BlendMode::SoftLight => "soft_light",
            BlendMode::Colour => "color",
            m => m.key(),
        }
    }

    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            BlendMode::Normal => "Normal",
            BlendMode::Multiply => "Multiply",
            BlendMode::Screen => "Screen",
            BlendMode::Overlay => "Overlay",
            BlendMode::Darken => "Darken",
            BlendMode::Lighten => "Lighten",
            BlendMode::ColourDodge => "Colour dodge",
            BlendMode::ColourBurn => "Colour burn",
            BlendMode::HardLight => "Hard light",
            BlendMode::SoftLight => "Soft light",
            BlendMode::Difference => "Difference",
            BlendMode::Exclusion => "Exclusion",
            BlendMode::Hue => "Hue",
            BlendMode::Saturation => "Saturation",
            BlendMode::Colour => "Colour",
            BlendMode::Luminosity => "Luminosity",
            BlendMode::Addition => "Addition",
            BlendMode::Subtract => "Subtract",
            BlendMode::Divide => "Divide",
        })
    }
}

/// 8-bit multiply, rounded: `a × b / 255`.
fn mul8(a: i32, b: i32) -> i32 {
    let t = a * b + 0x80;
    ((t >> 8) + t) >> 8
}

/// 8-bit divide, rounded: `a × 255 / b`.
fn div8(a: i32, b: i32) -> i32 {
    (a * 255 + b / 2) / b
}

/// Source-over in 8-bit integers, rounding the way Aseprite does, so the
/// same layers give the same pixels. A clear backdrop takes the source's
/// colour as it is.
pub fn normal(dst: Rgba, src: Rgba, opacity: u8) -> Rgba {
    if dst[3] == 0 {
        return [
            src[0],
            src[1],
            src[2],
            mul8(src[3] as i32, opacity as i32) as u8,
        ];
    }
    if src[3] == 0 {
        return dst;
    }
    if src[3] == 255 && opacity == 255 {
        return src; // solid paint covers whatever is there
    }
    let sa = mul8(src[3] as i32, opacity as i32);
    let ba = dst[3] as i32;
    let ra = sa + ba - mul8(ba, sa);
    let ch = |k: usize| {
        let (b, s) = (dst[k] as i32, src[k] as i32);
        (b + div_by((s - b) * sa, ra)) as u8
    };
    [ch(0), ch(1), ch(2), ra as u8]
}

/// `ceil(2³² / d)` for d in 1..=255: dividing by d becomes a multiply.
static RECIPROCALS: [u64; 256] = {
    let mut t = [0u64; 256];
    let mut d = 1;
    while d < 256 {
        t[d] = (1u64 << 32).div_ceil(d as u64);
        d += 1;
    }
    t
};

/// `n / d` rounded toward zero, as Rust's `/` does, for |n| ≤ 255 × 255
/// and d in 1..=255, by multiplying: the blend's hot path (a test checks
/// every case).
#[inline]
fn div_by(n: i32, d: i32) -> i32 {
    let q = ((n.unsigned_abs() as u64 * RECIPROCALS[d as usize]) >> 32) as i32;
    if n < 0 {
        -q
    } else {
        q
    }
}

/// Mix `src` into `dst` by `amount` (colour and alpha both).
fn merge(dst: Rgba, src: Rgba, amount: i32) -> Rgba {
    let (ba, sa) = (dst[3] as i32, src[3] as i32);
    let mut out = [0u8; 4];
    for k in 0..3 {
        let (b, s) = (dst[k] as i32, src[k] as i32);
        out[k] = if ba == 0 {
            s
        } else if sa == 0 {
            b
        } else {
            b + mul8(s - b, amount)
        } as u8;
    }
    out[3] = (ba + mul8(sa - ba, amount)) as u8;
    if out[3] == 0 {
        out = [0; 4];
    }
    out
}

/// Blend `src` (scaled by `opacity`) onto `dst` with `mode`.
///
/// The mode mixes the two colours, and that colour is laid over the
/// backdrop like Normal. Where the backdrop is see-through, the result
/// leans towards plain Normal, in proportion to how see-through it is.
pub fn blend_with(dst: Rgba, src: Rgba, opacity: u8, mode: BlendMode) -> Rgba {
    if mode == BlendMode::Normal || dst[3] == 0 {
        return normal(dst, src, opacity);
    }
    let [r, g, b] = mix(mode, [dst[0], dst[1], dst[2]], [src[0], src[1], src[2]]);
    let mixed = normal(dst, [r, g, b, src[3]], opacity);
    let plain = normal(dst, src, opacity);
    let ba = dst[3] as i32;
    let first = merge(plain, mixed, ba);
    let both = mul8(ba, mul8(src[3] as i32, opacity as i32));
    merge(first, mixed, both)
}

/// The blend function on 8-bit colours: backdrop `b` and source `s`.
fn mix(mode: BlendMode, b: [u8; 3], s: [u8; 3]) -> [u8; 3] {
    let f = |c: [u8; 3]| c.map(|v| v as f64 / 255.0);
    let back = |c: [f64; 3]| c.map(|v| (255.0 * v) as u8); // truncated, as Aseprite does
    match mode {
        BlendMode::Hue => back(set_lum(set_sat(f(s), sat(f(b))), lum(f(b)))),
        BlendMode::Saturation => back(set_lum(set_sat(f(b), sat(f(s))), lum(f(b)))),
        BlendMode::Colour => back(set_lum(f(s), lum(f(b)))),
        BlendMode::Luminosity => back(set_lum(f(b), lum(f(s)))),
        _ => [0, 1, 2].map(|k| separable(mode, b[k] as i32, s[k] as i32) as u8),
    }
}

fn screen(b: i32, s: i32) -> i32 {
    b + s - mul8(b, s)
}

fn hard_light(b: i32, s: i32) -> i32 {
    if s < 128 {
        mul8(b, s << 1)
    } else {
        screen(b, (s << 1) - 255)
    }
}

fn separable(mode: BlendMode, b: i32, s: i32) -> i32 {
    match mode {
        BlendMode::Multiply => mul8(b, s),
        BlendMode::Screen => screen(b, s),
        BlendMode::Overlay => hard_light(s, b),
        BlendMode::Darken => b.min(s),
        BlendMode::Lighten => b.max(s),
        BlendMode::ColourDodge => {
            if b == 0 {
                0
            } else if b >= 255 - s {
                255
            } else {
                div8(b, 255 - s)
            }
        }
        BlendMode::ColourBurn => {
            if b == 255 {
                255
            } else if 255 - b >= s {
                0
            } else {
                255 - div8(255 - b, s)
            }
        }
        BlendMode::HardLight => hard_light(b, s),
        BlendMode::SoftLight => {
            let (b, s) = (b as f64 / 255.0, s as f64 / 255.0);
            let d = if b <= 0.25 {
                ((16.0 * b - 12.0) * b + 4.0) * b
            } else {
                b.sqrt()
            };
            let r = if s <= 0.5 {
                b - (1.0 - 2.0 * s) * b * (1.0 - b)
            } else {
                b + (2.0 * s - 1.0) * (d - b)
            };
            (r * 255.0 + 0.5) as i32
        }
        BlendMode::Difference => (b - s).abs(),
        BlendMode::Exclusion => b + s - 2 * mul8(b, s),
        BlendMode::Addition => (b + s).min(255),
        BlendMode::Subtract => (b - s).max(0),
        BlendMode::Divide => {
            if b == 0 {
                0
            } else if b >= s {
                255
            } else {
                div8(b, s)
            }
        }
        _ => s,
    }
}

fn lum(c: [f64; 3]) -> f64 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}

fn clip_colour(c: [f64; 3]) -> [f64; 3] {
    let l = lum(c);
    let n = c[0].min(c[1]).min(c[2]);
    let x = c[0].max(c[1]).max(c[2]);
    let mut c = c;
    if n < 0.0 {
        c = c.map(|v| l + (v - l) * l / (l - n));
    }
    if x > 1.0 {
        c = c.map(|v| l + (v - l) * (1.0 - l) / (x - l));
    }
    c
}

fn set_lum(c: [f64; 3], l: f64) -> [f64; 3] {
    let d = l - lum(c);
    clip_colour(c.map(|v| v + d))
}

fn sat(c: [f64; 3]) -> f64 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}

fn set_sat(c: [f64; 3], s: f64) -> [f64; 3] {
    let (lo, hi) = (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
    if hi <= lo {
        return [0.0; 3];
    }
    c.map(|v| (v - lo) * s / (hi - lo))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dividing_by_multiplying_is_exact() {
        for d in 1..=255 {
            for n in -65025..=65025 {
                assert_eq!(div_by(n, d), n / d, "{n} / {d}");
            }
        }
    }
    use BlendMode::*;

    const RED: Rgba = [200, 40, 40, 255];

    #[test]
    fn familiar_modes_on_opaque_colours() {
        let white = [255; 4];
        let black = [0, 0, 0, 255];
        assert_eq!(
            blend_with(white, RED, 255, Multiply),
            RED,
            "multiply by white"
        );
        assert_eq!(
            blend_with(black, RED, 255, Screen),
            RED,
            "screen over black"
        );
        assert_eq!(blend_with(RED, RED, 255, Difference), black);
        assert_eq!(
            blend_with([100, 100, 100, 255], [100, 200, 0, 255], 255, Darken),
            [100, 100, 0, 255]
        );
        assert_eq!(
            blend_with([100, 100, 100, 255], [100, 200, 0, 255], 255, Addition),
            [200, 255, 100, 255]
        );
        assert_eq!(
            blend_with([100, 100, 100, 255], [100, 200, 0, 255], 255, Subtract),
            [0, 0, 100, 255]
        );
    }

    #[test]
    fn opacity_and_clear_backdrops() {
        // on a clear backdrop the source shows as it is, whatever the mode
        for m in BlendMode::ALL {
            assert_eq!(blend_with([0; 4], RED, 255, m), RED, "{m:?}");
        }
        // half opacity: halfway between backdrop and blended result
        let half = blend_with([255; 4], [0, 0, 0, 255], 128, Multiply);
        assert!((126..=129).contains(&half[0]), "{half:?}");
        // a clear source changes nothing
        assert_eq!(blend_with(RED, [9, 9, 9, 0], 255, Screen), RED);
    }

    #[test]
    fn colour_modes_keep_the_backdrops_lightness() {
        let grey = [128, 128, 128, 255];
        let c = blend_with(grey, [255, 0, 0, 255], 255, Colour);
        assert!(c[0] > c[1] && c[1] == c[2], "tinted red: {c:?}");
        let l = |c: Rgba| 0.3 * c[0] as f32 + 0.59 * c[1] as f32 + 0.11 * c[2] as f32;
        assert!((l(c) - 128.0).abs() < 2.0, "same lightness: {c:?}");
        // luminosity of grey onto red: red's hue at grey's lightness
        let lu = blend_with([255, 0, 0, 255], grey, 255, Luminosity);
        assert!(lu[0] > lu[1] && (l(lu) - 128.0).abs() < 2.0, "{lu:?}");
    }

    #[test]
    fn modes_round_trip_their_names_and_numbers() {
        for (i, m) in BlendMode::ALL.into_iter().enumerate() {
            assert_eq!(BlendMode::from_key(m.key()), Some(m));
            assert_eq!(BlendMode::from_ase(i as u16), Some(m));
            assert_eq!(m.ase_id(), i as u16);
        }
        assert_eq!(BlendMode::from_ase(19), None);
    }
}
