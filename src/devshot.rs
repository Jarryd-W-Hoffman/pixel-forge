//! Dev hooks for headless-ish verification and README screenshots.
//!
//! * `PF_DEMO=1` opens a small demo sprite instead of a blank canvas.
//! * `PF_SCREENSHOT=out.png` saves the window after a few frames and exits.

use eframe::egui;

use crate::document::Document;
use crate::palette::rgb;
use crate::raster;

pub fn demo_requested() -> bool {
    std::env::var_os("PF_DEMO").is_some()
}

/// A 32×32 potion bottle drawn with the raster helpers.
pub fn demo_document() -> Document {
    let mut d = Document::new(32, 32);
    let mut put = |pts: Vec<raster::Point>, hex: u32| {
        for (x, y) in pts {
            if let Some(i) = d.index(x, y) {
                d.buffer_mut(0, 0)[i] = rgb(hex);
            }
        }
    };
    put(raster::ellipse((6, 10), (25, 29), true), 0x1c1c24); // outline
    put(raster::ellipse((7, 11), (24, 28), true), 0x5a2c78); // glass
    put(raster::ellipse((8, 15), (23, 27), true), 0x9a48b0); // liquid
    put(raster::ellipse((10, 18), (19, 26), true), 0xd87ac8); // glow
    put(raster::rect((12, 3), (19, 11), true), 0x1c1c24); // neck outline
    put(raster::rect((13, 4), (18, 11), true), 0x8a8a9c); // neck glass
    put(raster::rect((12, 2), (19, 4), true), 0x7a4a30); // cork
    put(raster::rect((13, 2), (18, 3), true), 0xb07a4a);
    put(raster::line((11, 14), (9, 19)), 0xe2e2ea); // highlight
    put(vec![(10, 21), (12, 13)], 0xffffff);
    d
}

/// Call once per frame. Requests a screenshot on frame `AT` when
/// `PF_SCREENSHOT` is set; the callback writes the PNG and exits.
pub fn tick(ctx: &egui::Context, frame_no: &mut u32) {
    const AT: u32 = 5;
    let Some(path) = std::env::var_os("PF_SCREENSHOT") else {
        return;
    };
    *frame_no += 1;
    if *frame_no < AT {
        ctx.request_repaint();
    } else if *frame_no == AT {
        ctx.request_screenshot(move |img| {
            let [w, h] = img.resolution();
            let bytes: Vec<u8> = img
                .pixels()
                .iter()
                .flat_map(|c| c.to_srgba_unmultiplied())
                .collect();
            let r = image::save_buffer(
                &path,
                &bytes,
                w as u32,
                h as u32,
                image::ExtendedColorType::Rgba8,
            );
            if let Err(e) = r {
                eprintln!("screenshot failed: {e}");
            }
            std::process::exit(0);
        });
        ctx.request_repaint();
    }
}
