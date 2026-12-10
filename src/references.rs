//! Reference layers: an image to trace or match, shown under the art at
//! reduced opacity. They're never exported, and can't be drawn on.

use crate::app::App;
use crate::document::{blend, mul, Document, LayerInfo, Rgba, TRANSPARENT};
use crate::i18n::tr;

impl Document {
    /// The visible reference layers of `frame`, combined; `None` when
    /// there are none to show.
    pub fn reference_image(&self, frame: usize) -> Option<Vec<Rgba>> {
        let shown: Vec<usize> = (0..self.layers.len())
            .filter(|&l| self.layers[l].reference && self.shown(l))
            .collect();
        if shown.is_empty() {
            return None;
        }
        let mut out = vec![TRANSPARENT; self.len()];
        for l in shown {
            let cel = self.cel(frame, l);
            let a = mul(self.layers[l].opacity, cel.opacity);
            for (dst, src) in out.iter_mut().zip(self.images[cel.image].iter()) {
                *dst = blend(*dst, *src, a);
            }
        }
        Some(out)
    }
}

/// Fit `img` (`iw`×`ih`) inside a `w`×`h` canvas, keeping its shape,
/// centred: smooth scaling, as a photo or sketch wants.
pub fn fit_reference(img: &image::RgbaImage, w: u32, h: u32) -> Vec<Rgba> {
    let (iw, ih) = img.dimensions();
    let k = (w as f32 / iw as f32).min(h as f32 / ih as f32);
    let (nw, nh) = (
        ((iw as f32 * k).round() as u32).clamp(1, w),
        ((ih as f32 * k).round() as u32).clamp(1, h),
    );
    let scaled = if (nw, nh) == (iw, ih) {
        img.clone()
    } else {
        let filter = if k < 1.0 {
            image::imageops::FilterType::Triangle
        } else {
            image::imageops::FilterType::Nearest
        };
        image::imageops::resize(img, nw, nh, filter)
    };
    let (ox, oy) = ((w - nw) / 2, (h - nh) / 2);
    let mut out = vec![TRANSPARENT; (w * h) as usize];
    for (x, y, p) in scaled.enumerate_pixels() {
        out[((y + oy) * w + x + ox) as usize] = p.0;
    }
    out
}

impl App {
    /// Add `pixels` as a reference layer at the bottom, the same in every
    /// frame (one undo step).
    pub fn add_reference(&mut self, name: &str, pixels: Vec<Rgba>) {
        let name = format!("Reference: {name}");
        self.structural(|d| {
            d.layers.insert(
                0,
                LayerInfo {
                    reference: true,
                    opacity: 128,
                    locked: true,
                    ..LayerInfo::new(name)
                },
            );
            let cel = d.new_image(pixels);
            for f in &mut d.frames {
                f.cels.insert(0, cel);
            }
        });
        self.layer += 1;
        self.notify(tr(
            "Added a reference layer: it shows under your art, and isn't exported",
        ));
    }

    /// Load an image file as a reference layer.
    pub fn import_reference_bytes(&mut self, name: &str, bytes: &[u8]) {
        match image::load_from_memory(bytes) {
            Ok(img) => {
                let px = fit_reference(&img.to_rgba8(), self.doc.width, self.doc.height);
                self.add_reference(name, px);
            }
            Err(e) => self.notify(crate::i18n::trf(
                "Couldn't read {name}: {error}",
                &[("name", &name), ("error", &e)],
            )),
        }
    }

    pub fn import_reference(&mut self) {
        const EXTS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "bmp"];
        if crate::platform::WEB {
            return crate::platform::pick(crate::platform::Purpose::Reference, "Image", &EXTS);
        }
        let Some(path) = crate::platform::FileDialog::new()
            .add_filter("Image", &EXTS)
            .pick_file()
        else {
            return;
        };
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        match std::fs::read(&path) {
            Ok(bytes) => self.import_reference_bytes(&name, &bytes),
            Err(e) => self.notify(crate::i18n::trf(
                "Couldn't read {name}: {error}",
                &[("name", &name), ("error", &e)],
            )),
        }
    }

    /// Make the current layer a reference layer, or an ordinary one.
    pub fn toggle_reference(&mut self) {
        let l = self.layer;
        if self.doc.layers[l].group {
            return self.notify(tr("A group can't be a reference layer"));
        }
        let on = !self.doc.layers[l].reference;
        self.structural(|d| {
            d.layers[l].reference = on;
            d.layers[l].locked = on;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_show_but_never_export() {
        let mut app = App::with_document(Document::new(2, 2));
        app.add_reference("sketch", vec![[200, 0, 0, 255]; 4]);
        assert_eq!(app.doc.layers.len(), 2);
        assert!(app.doc.layers[0].reference);
        assert_eq!(app.layer, 1, "still on the art layer");
        assert_eq!(app.doc.composite(0), vec![TRANSPARENT; 4], "not exported");
        let shown = app.doc.reference_image(0).expect("shown");
        assert_eq!(shown[0][3], 128);
        assert!(app.layer_blocked().is_none(), "the art layer still draws");
        app.layer = 0;
        assert!(app.layer_blocked().is_some(), "the reference doesn't");
        app.undo();
        assert_eq!(app.doc.layers.len(), 1);
    }

    #[test]
    fn references_round_trip_pxf_and_aseprite() {
        let mut app = App::with_document(Document::new(4, 4));
        app.add_reference("r", vec![[1, 2, 3, 255]; 16]);
        app.doc.aids.grid = crate::aids::Grid {
            x: 1,
            y: 2,
            w: 3,
            h: 5,
        };
        app.doc.aids.pixel_ratio = (2, 1);
        app.doc.aids.guides.push(crate::aids::Guide {
            vertical: false,
            at: 3,
        });
        let bytes = crate::io::to_pxf_as(&app.doc, crate::io::PxfLayout::Packed).unwrap();
        let pxf = crate::io::from_pxf(&bytes).unwrap();
        assert!(pxf.layers[0].reference);
        assert_eq!(pxf.aids, app.doc.aids);
        let (bytes, _) = crate::ase_write::to_ase(&app.doc).unwrap();
        let ase = crate::ase::from_ase(&bytes).unwrap().doc;
        assert!(ase.layers[0].reference);
        assert_eq!(ase.aids.grid, app.doc.aids.grid);
        assert_eq!(ase.aids.pixel_ratio, (2, 1));
    }

    #[test]
    fn fitting_keeps_the_shape() {
        let img = image::RgbaImage::from_pixel(8, 4, image::Rgba([9, 9, 9, 255]));
        let px = fit_reference(&img, 4, 4);
        // 8×4 → 4×2, centred: rows 1 and 2
        let opaque: Vec<usize> = (0..16).filter(|&i| px[i][3] != 0).collect();
        assert_eq!(opaque, (4..12).collect::<Vec<_>>());
    }
}
