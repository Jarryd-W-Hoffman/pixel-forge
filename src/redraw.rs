//! Drawing the canvas no more than needed.
//!
//! * **What's on screen** ([`Drawn`]): the canvas remembers which images it
//!   was last drawn from. After a structural step (add a layer, rename,
//!   undo) or a frame change, it compares: nothing visible changed means
//!   no redraw at all, and changed images whose old pixels are still around
//!   (undo keeps them) redraw only the rectangle that differs.
//! * **Each layer's bounds** ([`bounds`]): compositing blends a layer only
//!   inside the box around its solid pixels, so sparse layers on a big
//!   canvas cost little.
//! * **Texture images** ([`texture_image`]): pixels go straight to the
//!   graphics card's format, on every core.
//!
//! Every change to an image goes through `Arc::make_mut`, which moves it
//! to a new allocation while anything here still watches the old one, so
//! "the same allocation, still alive" always means "the same pixels".

use std::collections::HashMap;
use std::sync::{Mutex, Weak};

use eframe::egui::{Color32, ColorImage};

use crate::anim::ghosts;
use crate::document::{Document, Image, Rgba};

/// The layer settings that change how the canvas looks.
#[derive(Clone, Debug, PartialEq)]
struct Look {
    visible: bool,
    opacity: u8,
    blend: crate::blend::BlendMode,
    reference: bool,
    normal: bool,
    group: bool,
    depth: u8,
}

/// One layer that adds to the picture in one frame.
struct Entry {
    look: Look,
    image: Weak<Vec<Rgba>>,
    opacity: u8,
}

/// What the canvas texture was drawn from.
pub struct Drawn {
    size: (u32, u32),
    ghosts: Vec<(usize, Rgba, u8)>,
    vision: crate::palette_tools::Vision,
    /// For the frame and each ghost: the groups, and the layers with any
    /// pixels (an empty layer adds nothing, wherever it is).
    frames: Vec<Vec<Entry>>,
}

impl Drawn {
    pub fn of(
        doc: &Document,
        frame: usize,
        onion: (u8, u8),
        vision: crate::palette_tools::Vision,
    ) -> Drawn {
        let ghosts = if onion != (0, 0) && doc.frames.len() > 1 {
            ghosts(doc.frames.len(), frame, onion, true)
        } else {
            Vec::new()
        };
        let frames = std::iter::once(frame).chain(ghosts.iter().map(|g| g.0));
        Drawn {
            size: (doc.width, doc.height),
            vision,
            frames: frames
                .map(|f| {
                    doc.layers
                        .iter()
                        .zip(&doc.frames[f].cels)
                        .filter_map(|(l, c)| {
                            let img = &doc.images[c.image];
                            (l.group || bounds(img, doc.width).is_some()).then(|| Entry {
                                look: Look {
                                    visible: l.visible,
                                    opacity: l.opacity,
                                    blend: l.blend,
                                    reference: l.reference,
                                    normal: l.normal,
                                    group: l.group,
                                    depth: l.depth,
                                },
                                image: Image::downgrade(img),
                                opacity: c.opacity,
                            })
                        })
                        .collect()
                })
                .collect(),
            ghosts,
        }
    }

    /// What to redraw to show `now` instead: `Some(None)` nothing,
    /// `Some(Some(rect))` that rectangle (x0, y0, x1, y1, inclusive), `None`
    /// everything (it can't tell, or the reference layers changed).
    pub fn changes(&self, now: &Drawn) -> Option<Option<[u32; 4]>> {
        if self.size != now.size
            || self.ghosts != now.ghosts
            || self.vision != now.vision
            || self.frames.len() != now.frames.len()
        {
            return None;
        }
        let w = self.size.0;
        let mut damage: Option<[u32; 4]> = None;
        for (old, new) in self.frames.iter().zip(&now.frames) {
            if old.len() != new.len() {
                return None;
            }
            for (a, b) in old.iter().zip(new) {
                if a.look != b.look {
                    return None;
                }
                if Weak::ptr_eq(&a.image, &b.image) && a.opacity == b.opacity {
                    continue;
                }
                let (Some(x), Some(y)) = (a.image.upgrade(), b.image.upgrade()) else {
                    return None;
                };
                let found = if a.opacity != b.opacity {
                    bounds(&x, w).max(bounds(&y, w))
                } else {
                    diff(&x, &y, w)
                };
                if let Some(r) = found {
                    if a.look.reference {
                        return None; // drawn in its own texture
                    }
                    if a.look.visible {
                        damage = Some(union(damage, r));
                    }
                }
            }
        }
        Some(damage)
    }
}

fn union(a: Option<[u32; 4]>, b: [u32; 4]) -> [u32; 4] {
    match a {
        Some([x0, y0, x1, y1]) => [x0.min(b[0]), y0.min(b[1]), x1.max(b[2]), y1.max(b[3])],
        None => b,
    }
}

/// The box around the pixels that differ between `a` and `b`.
pub fn diff(a: &[Rgba], b: &[Rgba], w: u32) -> Option<[u32; 4]> {
    let w = w as usize;
    let rows = a.len() / w;
    let row_differs = |y: usize| a[y * w..(y + 1) * w] != b[y * w..(y + 1) * w];
    let y0 = (0..rows).find(|&y| row_differs(y))?;
    let y1 = (y0..rows).rev().find(|&y| row_differs(y))?;
    let col_differs = |x: usize| (y0..=y1).any(|y| a[y * w + x] != b[y * w + x]);
    let x0 = (0..w).find(|&x| col_differs(x))?;
    let x1 = (x0..w).rev().find(|&x| col_differs(x))?;
    Some([x0 as u32, y0 as u32, x1 as u32, y1 as u32])
}

/// The box around the solid pixels of `px` (`None`: all clear). It looks
/// in from each edge and stops at the first solid pixel, so a full layer
/// costs next to nothing and an empty area is read at most once.
pub fn scan_bounds(px: &[Rgba], w: u32) -> Option<[u32; 4]> {
    let w = w as usize;
    let rows = px.len() / w;
    let row_solid = |y: usize| px[y * w..(y + 1) * w].iter().any(|c| c[3] > 0);
    let y0 = (0..rows).find(|&y| row_solid(y))?;
    let y1 = (y0..rows).rev().find(|&y| row_solid(y))?;
    let col_solid = |x: usize| (y0..=y1).any(|y| px[y * w + x][3] > 0);
    let x0 = (0..w).find(|&x| col_solid(x))?;
    let x1 = (x0..w).rev().find(|&x| col_solid(x))?;
    Some([x0 as u32, y0 as u32, x1 as u32, y1 as u32])
}

type BoundsCache = HashMap<usize, (Weak<Vec<Rgba>>, Option<[u32; 4]>)>;

static BOUNDS: Mutex<Option<BoundsCache>> = Mutex::new(None);

/// An image's solid bounds, worked out once per image (remembered until
/// it changes or is dropped).
pub fn bounds(img: &Image, w: u32) -> Option<[u32; 4]> {
    let key = Image::as_ptr(img) as usize;
    if let Ok(mut cache) = BOUNDS.lock() {
        let cache = cache.get_or_insert_with(HashMap::new);
        if let Some((weak, b)) = cache.get(&key) {
            if weak.upgrade().is_some_and(|i| Image::ptr_eq(&i, img)) {
                return *b;
            }
        }
        let b = scan_bounds(img, w);
        if cache.len() > 4096 {
            cache.retain(|_, (weak, _)| weak.strong_count() > 0);
        }
        cache.insert(key, (Image::downgrade(img), b));
        return b;
    }
    scan_bounds(img, w)
}

/// Canvas pixels as a texture image, converted on every core.
pub fn texture_image(px: &[Rgba], w: usize, h: usize) -> ColorImage {
    let mut out = vec![Color32::TRANSPARENT; px.len()];
    crate::parallel::fill(&mut out, |start, piece| {
        for (o, c) in piece.iter_mut().zip(&px[start..]) {
            *o = Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]);
        }
    });
    ColorImage::new([w, h], out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette_tools::Vision;

    #[test]
    fn new_layers_share_one_blank_but_stay_unlinked() {
        let mut d = Document::new(8, 8);
        for f in 1..4 {
            d.add_frame(f);
        }
        d.add_layer(1, "New");
        let imgs: Vec<&Image> = (0..4).map(|f| &d.images[d.cel(f, 1).image]).collect();
        assert!(
            imgs.windows(2).all(|p| Image::ptr_eq(p[0], p[1])),
            "one allocation"
        );
        assert_eq!(d.link_count(0, 1), 1, "but not linked");
        d.buffer_mut(2, 1)[0] = [5, 5, 5, 255];
        assert_eq!(d.buffer(1, 1)[0][3], 0, "drawing on one leaves the others");
        assert_eq!(d.buffer(2, 1)[0], [5, 5, 5, 255]);
    }

    #[test]
    fn bounds_and_differences() {
        let mut a = vec![[0, 0, 0, 0]; 100];
        assert_eq!(scan_bounds(&a, 10), None);
        a[3 * 10 + 2] = [1, 1, 1, 255];
        a[5 * 10 + 7] = [1, 1, 1, 255];
        assert_eq!(scan_bounds(&a, 10), Some([2, 3, 7, 5]));
        let mut b = a.clone();
        assert_eq!(diff(&a, &b, 10), None);
        b[9 * 10 + 9] = [2, 2, 2, 255];
        b[10 + 4] = [2, 2, 2, 255];
        assert_eq!(diff(&a, &b, 10), Some([4, 1, 9, 9]));
    }

    #[test]
    fn nothing_visible_changed_means_no_redraw() {
        let mut d = Document::new(16, 16);
        d.buffer_mut(0, 0)[0] = [1, 1, 1, 255];
        let before = Drawn::of(&d, 0, (0, 0), Vision::default());
        d.layers[0].name = "Renamed".into();
        d.layers[0].locked = true;
        assert_eq!(
            before.changes(&Drawn::of(&d, 0, (0, 0), Vision::default())),
            Some(None)
        );
        // a blank new layer adds nothing
        d.add_layer(1, "Blank");
        assert_eq!(
            before.changes(&Drawn::of(&d, 0, (0, 0), Vision::default())),
            Some(None)
        );
        // hiding a layer with pixels does matter
        d.layers[0].visible = false;
        assert_eq!(
            before.changes(&Drawn::of(&d, 0, (0, 0), Vision::default())),
            None
        );
    }

    #[test]
    fn a_changed_image_redraws_only_what_differs() {
        let mut d = Document::new(64, 64);
        d.buffer_mut(0, 0)[0] = [1, 1, 1, 255];
        let old = d.images[0].clone(); // what undo would keep
        let before = Drawn::of(&d, 0, (0, 0), Vision::default());
        let i = d.index(40, 9).unwrap();
        d.buffer_mut(0, 0)[i] = [9, 9, 9, 255];
        let now = Drawn::of(&d, 0, (0, 0), Vision::default());
        assert_eq!(before.changes(&now), Some(Some([40, 9, 40, 9])));
        // the old pixels gone: it can't tell
        drop(old);
        let before = Drawn::of(&d, 0, (0, 0), Vision::default());
        let i = d.index(1, 1).unwrap();
        d.buffer_mut(0, 0)[i] = [9, 9, 9, 255];
        assert_eq!(
            before.changes(&Drawn::of(&d, 0, (0, 0), Vision::default())),
            None
        );
    }

    #[test]
    fn bounds_are_remembered_until_the_image_changes() {
        let mut d = Document::new(32, 32);
        assert_eq!(bounds(&d.images[0], 32), None);
        let watch = Drawn::of(&d, 0, (0, 0), Vision::default()); // a weak watcher
        let i = d.index(5, 6).unwrap();
        d.buffer_mut(0, 0)[i] = [1, 2, 3, 255];
        assert_eq!(bounds(&d.images[0], 32), Some([5, 6, 5, 6]));
        drop(watch);
    }
}
