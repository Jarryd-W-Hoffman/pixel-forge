//! File input/output: PNG export.

use std::path::Path;

use crate::document::{Document, Rgba};

/// Nearest-neighbour upscale of an RGBA buffer.
pub fn upscale(pixels: &[Rgba], w: u32, h: u32, scale: u32) -> Vec<u8> {
    let s = scale.max(1);
    let mut out = Vec::with_capacity((w * s * h * s * 4) as usize);
    for y in 0..h * s {
        let row = (y / s) * w;
        for x in 0..w * s {
            out.extend_from_slice(&pixels[(row + x / s) as usize]);
        }
    }
    out
}

pub fn export_png(doc: &Document, frame: usize, scale: u32, path: &Path) -> Result<(), String> {
    let px = doc.composite(frame);
    let s = scale.max(1);
    let bytes = upscale(&px, doc.width, doc.height, s);
    image::save_buffer(
        path,
        &bytes,
        doc.width * s,
        doc.height * s,
        image::ExtendedColorType::Rgba8,
    )
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upscale_repeats_pixels() {
        let px = [[1, 0, 0, 255], [2, 0, 0, 255]];
        let out = upscale(&px, 2, 1, 2);
        assert_eq!(out.len(), 4 * 2 * 4);
        let reds: Vec<u8> = out.chunks(4).map(|c| c[0]).collect();
        assert_eq!(reds, vec![1, 1, 2, 2, 1, 1, 2, 2]);
    }

    #[test]
    fn png_export_writes_scaled_image() {
        let mut doc = Document::new(3, 2);
        doc.buffer_mut(0, 0)[0] = [255, 0, 0, 255];
        let path = std::env::temp_dir().join(format!("pf-test-{}.png", std::process::id()));
        export_png(&doc, 0, 4, &path).unwrap();
        let img = image::open(&path).unwrap().to_rgba8();
        std::fs::remove_file(&path).ok();
        assert_eq!(img.dimensions(), (12, 8));
        assert_eq!(img.get_pixel(3, 3).0, [255, 0, 0, 255]);
        assert_eq!(img.get_pixel(4, 0).0[3], 0);
    }
}
