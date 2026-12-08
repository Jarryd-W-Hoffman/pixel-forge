//! Colour palette: defaults plus `.hex` palette file parsing (one RRGGBB per line).

use crate::document::Rgba;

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
}
