//! The Pixel Forge app icon: a 16×16 anvil with sparks, drawn in code so
//! the window icon and the PNG icons for desktop launchers always match.

use std::path::Path;

use crate::document::Rgba;

pub const SIZE: u32 = 16;

/// `.` transparent, `D` background, `L` highlight, `G` metal, `S` shadow,
/// `Y` and `O` sparks.
const ART: [&str; SIZE as usize] = [
    "..DDDDDDDDDDDD..",
    ".DDDDDDDDDDDDDD.",
    "DDDDDDDDDYDDDDDD",
    "DDDDDDDDYOYDDDDD",
    "DDDDDYDDDYDDDODD",
    "DDDDDDDDDDDDDDDD",
    "DDDLLLLLLLLLLLDD",
    "DLLGGGGGGGGGGGDD",
    "DDDSGGGGGGGGGSDD",
    "DDDDDSGGGGGSDDDD",
    "DDDDDDGGGGGDDDDD",
    "DDDDDSGGGGGSDDDD",
    "DDDDGGGGGGGGGDDD",
    "DDDSSSSSSSSSSSDD",
    ".DDDDDDDDDDDDDD.",
    "..DDDDDDDDDDDD..",
];

fn colour(c: u8) -> Rgba {
    match c {
        b'D' => [0x23, 0x1d, 0x36, 255],
        b'L' => [0xe2, 0xe2, 0xee, 255],
        b'G' => [0x8e, 0x8e, 0xa6, 255],
        b'S' => [0x4c, 0x4a, 0x62, 255],
        b'Y' => [0xff, 0xd7, 0x5a, 255],
        b'O' => [0xff, 0x7a, 0x2a, 255],
        _ => [0, 0, 0, 0],
    }
}

/// The icon at 1×, as pixels.
pub fn pixels() -> Vec<Rgba> {
    ART.iter().flat_map(|row| row.bytes().map(colour)).collect()
}

/// The icon scaled up `scale` times with hard edges, as RGBA bytes.
pub fn rgba(scale: u32) -> Vec<u8> {
    crate::io::upscale(&pixels(), SIZE, SIZE, scale)
}

/// The window icon (used on X11, Windows and macOS; Wayland uses the
/// launcher's icon, found through the app id).
pub fn window_icon() -> eframe::egui::IconData {
    eframe::egui::IconData {
        rgba: rgba(16),
        width: SIZE * 16,
        height: SIZE * 16,
    }
}

/// Sizes written for the freedesktop icon theme.
pub const THEME_SIZES: [u32; 7] = [16, 32, 48, 64, 128, 256, 512];

/// Write `pixel-forge-<n>.png` for every theme size into `dir`.
pub fn write_pngs(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    for n in THEME_SIZES {
        let path = dir.join(format!("pixel-forge-{n}.png"));
        image::save_buffer(
            &path,
            &rgba(n / SIZE),
            n,
            n,
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn art_is_square_and_uses_known_colours() {
        for row in ART {
            assert_eq!(row.len(), SIZE as usize);
            assert!(row.bytes().all(|c| b".DLGSYO".contains(&c)), "{row}");
        }
        assert_eq!(pixels().len(), (SIZE * SIZE) as usize);
        assert_eq!(pixels()[0][3], 0, "corners are rounded off");
    }

    #[test]
    fn writes_every_theme_size() {
        let dir = std::env::temp_dir().join(format!("pf-icons-{}", std::process::id()));
        write_pngs(&dir).unwrap();
        for n in THEME_SIZES {
            let img = image::open(dir.join(format!("pixel-forge-{n}.png"))).unwrap();
            assert_eq!((img.width(), img.height()), (n, n));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
