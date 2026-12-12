//! Document model. A document has layers (shared by every frame) and
//! frames; where a layer meets a frame is a **cel**. Each cel points at an
//! image in the document's image pool and has its own opacity. Two cels
//! that point at the same image are **linked**: editing one edits both.
//! **Tags** name ranges of frames and say how they loop.

pub type Rgba = [u8; 4];

/// One image's pixels. Copies of a document (undo snapshots, autosaves)
/// share them until one side changes them, so copying a big document is
/// cheap and the history only pays for images that changed.
pub type Image = std::sync::Arc<Vec<Rgba>>;
pub const TRANSPARENT: Rgba = [0, 0, 0, 0];

#[derive(Clone, Debug, PartialEq)]
pub struct LayerInfo {
    pub name: String,
    pub visible: bool,
    pub opacity: u8,
    pub locked: bool,
    /// A tilemap layer's tiles (`None` for an ordinary pixel layer).
    pub tileset: Option<crate::tilemap::Tileset>,
    /// How its colours combine with the layers below.
    pub blend: crate::blend::BlendMode,
    /// A group: holds the layers after it that are one level deeper (see
    /// [`crate::groups`]). Its own cels stay blank.
    pub group: bool,
    /// How many groups it's inside.
    pub depth: u8,
    /// A group shown folded up in the timeline.
    pub collapsed: bool,
    /// A reference layer: shown under the art for tracing, but never
    /// exported or drawn on.
    pub reference: bool,
    /// A normal map for the art (see [`crate::normals`]): lights it in the
    /// lighting preview and game engines, but isn't part of the art.
    pub normal: bool,
    /// A bone's joint, in pixels: the layer (or group, and everything in
    /// it) turns around here with the Pose tool.
    pub pivot: Option<(i32, i32)>,
}

impl LayerInfo {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            visible: true,
            opacity: 255,
            locked: false,
            tileset: None,
            blend: Default::default(),
            group: false,
            depth: 0,
            collapsed: false,
            reference: false,
            normal: false,
            pivot: None,
        }
    }
}

/// One layer in one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cel {
    /// Index into `Document::images`.
    pub image: usize,
    pub opacity: u8,
    /// A rigged part's pose here (see [`crate::rig`]): the cel's pixels
    /// are its rest art drawn turned and moved.
    pub pose: Option<Pose>,
}

/// How a bone is posed in one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Pose {
    /// Clockwise, in tenths of a degree.
    pub angle: i16,
    /// Moved by this many pixels.
    pub dx: i16,
    pub dy: i16,
    /// Index into `Document::images`: the art before posing.
    pub rest: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// One cel per layer, index-aligned with `Document::layers`.
    pub cels: Vec<Cel>,
    /// Display time in milliseconds.
    pub delay_ms: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Direction {
    #[default]
    Forward,
    Reverse,
    PingPong,
}

impl Direction {
    pub const ALL: [Direction; 3] = [Direction::Forward, Direction::Reverse, Direction::PingPong];

    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            Direction::Forward => "Forward",
            Direction::Reverse => "Reverse",
            Direction::PingPong => "Ping-pong",
        })
    }

    /// The name Aseprite's JSON (and the `.pxf` format) uses.
    pub fn key(self) -> &'static str {
        match self {
            Direction::Forward => "forward",
            Direction::Reverse => "reverse",
            Direction::PingPong => "pingpong",
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.key() == s)
    }
}

/// A named range of frames, inclusive, such as "walk" or "attack".
#[derive(Clone, Debug, PartialEq)]
pub struct Tag {
    pub name: String,
    pub from: usize,
    pub to: usize,
    pub direction: Direction,
    pub colour: Rgba,
    /// How many times the whole animation plays this tag before going
    /// on; 0: once (and a tag played on its own loops forever).
    pub repeat: u32,
}

/// Colours offered for new tags, in turn.
pub const TAG_COLOURS: [Rgba; 6] = [
    [0xe0, 0x54, 0x3a, 255],
    [0x3a, 0x78, 0xd0, 255],
    [0x5c, 0xbf, 0x4a, 255],
    [0xf6, 0xc0, 0x60, 255],
    [0x9a, 0x48, 0xb0, 255],
    [0x4a, 0xc0, 0xc0, 255],
];

#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub width: u32,
    pub height: u32,
    pub layers: Vec<LayerInfo>,
    pub frames: Vec<Frame>,
    /// Pixel images that cels point at; several cels may share one.
    pub images: Vec<Image>,
    pub tags: Vec<Tag>,
    /// The document's palette (saved with it; palette changes undo).
    pub palette: Vec<Rgba>,
    /// Indexed colour mode: every pixel is a palette colour, and changing
    /// a palette colour recolours the pixels that use it.
    pub indexed: bool,
    /// Where saving also exports (game-engine sync).
    pub exports: crate::sync::Exports,
    /// Named rectangles for game engines (see [`crate::slices`]).
    pub slices: Vec<crate::slices::Slice>,
    /// The custom grid, guides and pixel ratio.
    pub aids: crate::aids::Aids,
    /// Named colour swaps, exported beside the art.
    pub variants: Vec<crate::variants::Variant>,
}

impl Document {
    pub fn new(width: u32, height: u32) -> Self {
        let mut doc = Self {
            width,
            height,
            layers: Vec::new(),
            frames: vec![Frame {
                cels: Vec::new(),
                delay_ms: 100,
            }],
            images: Vec::new(),
            tags: Vec::new(),
            palette: crate::palette::default_palette(),
            indexed: false,
            exports: Default::default(),
            slices: Vec::new(),
            aids: Default::default(),
            variants: Vec::new(),
        };
        doc.add_layer(0, "Layer 1");
        doc
    }

    pub fn len(&self) -> usize {
        (self.width * self.height) as usize
    }

    #[allow(dead_code)] // clippy wants is_empty beside a public len
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as u32) < self.width && (y as u32) < self.height
    }

    pub fn index(&self, x: i32, y: i32) -> Option<usize> {
        self.in_bounds(x, y)
            .then(|| (y as u32 * self.width + x as u32) as usize)
    }

    pub fn cel(&self, frame: usize, layer: usize) -> Cel {
        self.frames[frame].cels[layer]
    }

    pub fn buffer(&self, frame: usize, layer: usize) -> &[Rgba] {
        &self.images[self.cel(frame, layer).image]
    }

    /// The cel's pixels. Writing here changes every cel linked to it.
    /// A cel's pixels to change (copied first if a snapshot shares them).
    pub fn buffer_mut(&mut self, frame: usize, layer: usize) -> &mut Vec<Rgba> {
        let i = self.cel(frame, layer).image;
        Image::make_mut(&mut self.images[i])
    }

    pub(crate) fn new_image(&mut self, pixels: Vec<Rgba>) -> Cel {
        self.images.push(Image::new(pixels));
        Cel {
            image: self.images.len() - 1,
            opacity: 255,
            pose: None,
        }
    }

    pub(crate) fn blank_cel(&mut self) -> Cel {
        let len = self.len();
        self.new_image(vec![TRANSPARENT; len])
    }

    /// `n` blank cels, each its own (unlinked), sharing one clear image
    /// until something is drawn on them (copy on write): a new layer on a
    /// long animation doesn't allocate a canvas for every frame.
    fn blank_cels(&mut self, n: usize) -> Vec<Cel> {
        let blank = Image::new(vec![TRANSPARENT; self.len()]);
        (0..n)
            .map(|_| {
                self.images.push(blank.clone());
                Cel {
                    image: self.images.len() - 1,
                    opacity: 255,
                    pose: None,
                }
            })
            .collect()
    }

    /// Is this cel linked to the same cel in the previous frame?
    pub fn linked_to_previous(&self, frame: usize, layer: usize) -> bool {
        frame > 0 && self.cel(frame - 1, layer).image == self.cel(frame, layer).image
    }

    /// How many cels share this cel's image (1 = not linked).
    pub fn link_count(&self, frame: usize, layer: usize) -> usize {
        let image = self.cel(frame, layer).image;
        self.frames
            .iter()
            .flat_map(|f| &f.cels)
            .filter(|c| c.image == image)
            .count()
    }

    /// Give this cel its own copy of its pixels.
    pub fn unlink(&mut self, frame: usize, layer: usize) {
        if self.link_count(frame, layer) > 1 {
            let copy = self.buffer(frame, layer).to_vec();
            let old = self.cel(frame, layer);
            let mut cel = self.new_image(copy);
            cel.opacity = old.opacity;
            cel.pose = old.pose;
            self.frames[frame].cels[layer] = cel;
        }
    }

    /// Link the cel to the same layer's cel in the previous frame, so they
    /// share its pixels. This cel's own pixels are discarded.
    pub fn link_to_previous(&mut self, frame: usize, layer: usize) {
        if frame > 0 {
            self.frames[frame].cels[layer].image = self.cel(frame - 1, layer).image;
            self.compact();
        }
    }

    /// Drop images no cel points at, and renumber the rest in order of use.
    pub fn compact(&mut self) {
        let mut remap = vec![usize::MAX; self.images.len()];
        let mut images = Vec::new();
        for f in &mut self.frames {
            for c in &mut f.cels {
                for i in std::iter::once(&mut c.image).chain(c.pose.as_mut().map(|p| &mut p.rest)) {
                    if remap[*i] == usize::MAX {
                        remap[*i] = images.len();
                        images.push(std::mem::take(&mut self.images[*i]));
                    }
                    *i = remap[*i];
                }
            }
        }
        self.images = images;
    }

    /// Insert a blank layer at `at` in every frame.
    pub fn add_layer(&mut self, at: usize, name: impl Into<String>) {
        self.layers.insert(at, LayerInfo::new(name));
        let cels = self.blank_cels(self.frames.len());
        for (f, cel) in cels.into_iter().enumerate() {
            self.frames[f].cels.insert(at, cel);
        }
    }

    pub fn remove_layer(&mut self, at: usize) -> LayerInfo {
        let info = self.layers.remove(at);
        for f in &mut self.frames {
            f.cels.remove(at);
        }
        self.compact();
        info
    }

    /// Blend layer `at` (with its layer and cel opacity) onto the layer
    /// below and remove it. The lower layer keeps its own properties.
    pub fn merge_down(&mut self, at: usize) {
        assert!(at > 0, "no layer below");
        let opacity = self.layers[at].opacity;
        // lower cels that were linked stay linked when their upper cels were too
        let mut merged: Vec<((usize, usize, u8), usize)> = Vec::new();
        for f in 0..self.frames.len() {
            let (lo, up) = (self.cel(f, at - 1), self.cel(f, at));
            let key = (lo.image, up.image, up.opacity);
            let image = match merged.iter().find(|(k, _)| *k == key) {
                Some((_, i)) => *i,
                None => {
                    let a = mul(opacity, up.opacity);
                    let mode = self.layers[at].blend;
                    let mut out = self.images[lo.image].to_vec();
                    for (dst, src) in out.iter_mut().zip(self.images[up.image].iter()) {
                        *dst = crate::blend::blend_with(*dst, *src, a, mode);
                    }
                    let i = self.new_image(out).image;
                    merged.push((key, i));
                    i
                }
            };
            self.frames[f].cels[at - 1].image = image;
        }
        self.remove_layer(at);
        self.absorb_tiles(at - 1);
    }

    /// Shift tags for a frame inserted at `at`.
    fn tags_insert(&mut self, at: usize) {
        for t in &mut self.tags {
            if t.from >= at {
                t.from += 1;
            }
            if t.to >= at {
                t.to += 1;
            }
        }
    }

    /// Insert a blank frame at `at`, timed like the frame before it.
    pub fn add_frame(&mut self, at: usize) {
        let delay_ms = self.frames[at.saturating_sub(1).min(self.frames.len() - 1)].delay_ms;
        let cels = self.blank_cels(self.layers.len());
        self.frames.insert(at, Frame { cels, delay_ms });
        self.tags_insert(at);
    }

    /// Copy frame `at` to just after it, with its own pixels.
    pub fn duplicate_frame(&mut self, at: usize) {
        let mut f = self.frames[at].clone();
        for c in &mut f.cels {
            // the same pixels, shared until one of them changes
            self.images.push(self.images[c.image].clone());
            c.image = self.images.len() - 1;
        }
        self.frames.insert(at + 1, f);
        self.tags_insert(at + 1);
        // a copy of a tag's last frame extends the tag
        for t in &mut self.tags {
            if t.to == at && t.from <= at {
                t.to += 1;
            }
        }
    }

    /// Copy frame `at` to just after it, with every cel linked to the
    /// original: drawing on either changes both.
    pub fn duplicate_frame_linked(&mut self, at: usize) {
        self.duplicate_frame(at);
        self.frames[at + 1].cels = self.frames[at].cels.clone();
        self.compact();
    }

    pub fn remove_frame(&mut self, at: usize) {
        assert!(self.frames.len() > 1, "a document always has a frame");
        self.frames.remove(at);
        self.tags.retain(|t| !(t.from == at && t.to == at));
        for t in &mut self.tags {
            if t.from > at {
                t.from -= 1;
            }
            if t.to >= at {
                t.to -= 1;
            }
        }
        self.compact();
    }

    /// Swap two frames. Tags stay on the same frame numbers.
    pub fn swap_frames(&mut self, a: usize, b: usize) {
        self.frames.swap(a, b);
    }

    /// The tag covering `frame`, if any. Where tags overlap, the last one
    /// (drawn on top in the timeline) wins.
    pub fn tag_at(&self, frame: usize) -> Option<usize> {
        self.tags
            .iter()
            .rposition(|t| t.from <= frame && frame <= t.to)
    }

    /// Change the canvas size, keeping pixels in place relative to
    /// `anchor` (0 = left/top, 1 = centre, 2 = right/bottom). Growing adds
    /// transparency; shrinking crops.
    pub fn resize(&mut self, width: u32, height: u32, anchor: (u8, u8)) {
        let dx = (width as i32 - self.width as i32) * anchor.0 as i32 / 2;
        let dy = (height as i32 - self.height as i32) * anchor.1 as i32 / 2;
        let (ow, oh) = (self.width as i32, self.height as i32);
        for buf in &mut self.images {
            let mut out = vec![TRANSPARENT; (width * height) as usize];
            for y in 0..oh {
                let ny = y + dy;
                if ny < 0 || ny >= height as i32 {
                    continue;
                }
                for x in 0..ow {
                    let nx = x + dx;
                    if nx >= 0 && nx < width as i32 {
                        out[(ny as u32 * width + nx as u32) as usize] = buf[(y * ow + x) as usize];
                    }
                }
            }
            *buf = out.into();
        }
        self.width = width;
        self.height = height;
        // cells that moved off the tile grid become tiles of their own
        for l in 0..self.layers.len() {
            self.absorb_tiles(l);
        }
    }

    /// The composite colour of one pixel (index `i`) of `frame`: the same
    /// as `composite(frame)[i]`, without building the whole image.
    pub fn composite_at(&self, frame: usize, i: usize) -> Rgba {
        self.compositor()(frame, i)
    }

    /// [`Self::composite_at`] for many pixels: the layer structure is
    /// worked out once, not for every pixel.
    pub fn compositor(&self) -> impl Fn(usize, usize) -> Rgba + Sync + '_ {
        let ends = (!self.plain_layers()).then(|| self.ends());
        move |frame, i| {
            if let Some(ends) = &ends {
                return self.pixel(frame, i, 0, self.layers.len(), ends);
            }
            let mut out = TRANSPARENT;
            for (info, cel) in self.layers.iter().zip(&self.frames[frame].cels) {
                let a = mul(info.opacity, cel.opacity);
                if info.visible && !info.reference && !info.normal && a > 0 {
                    out = blend(out, self.images[cel.image][i], a);
                }
            }
            out
        }
    }

    /// Composite visible layers of `frame` bottom-to-top (layer 0 is bottom),
    /// each at its layer opacity times its cel opacity.
    pub fn composite(&self, frame: usize) -> Vec<Rgba> {
        if !self.plain_layers() {
            let ends = self.ends();
            let n = self.layers.len();
            let mut out = vec![TRANSPARENT; self.len()];
            crate::parallel::fill(&mut out, |start, piece| {
                for (k, p) in piece.iter_mut().enumerate() {
                    *p = self.pixel(frame, start + k, 0, n, &ends);
                }
            });
            return out;
        }
        // each layer only where it has pixels (see crate::redraw::bounds)
        let w = self.width as usize;
        let shown: Vec<(&[Rgba], u8, [usize; 4])> = self
            .layers
            .iter()
            .zip(&self.frames[frame].cels)
            .map(|(info, cel)| (info, cel, mul(info.opacity, cel.opacity)))
            .filter(|(info, _, a)| info.visible && !info.reference && !info.normal && *a > 0)
            .filter_map(|(_, cel, a)| {
                let img = &self.images[cel.image];
                let b = crate::redraw::bounds(img, self.width)?;
                Some((img.as_slice(), a, b.map(|v| v as usize)))
            })
            .collect();
        let mut out = vec![TRANSPARENT; self.len()];
        crate::parallel::fill(&mut out, |start, piece| {
            let end = start + piece.len();
            for &(img, a, [x0, y0, x1, y1]) in &shown {
                let rows = (start / w).max(y0)..=((end - 1) / w).min(y1);
                for y in rows {
                    let lo = (y * w + x0).max(start);
                    let hi = (y * w + x1 + 1).min(end);
                    if lo >= hi {
                        continue;
                    }
                    for (dst, src) in piece[lo - start..hi - start].iter_mut().zip(&img[lo..hi]) {
                        *dst = blend(*dst, *src, a);
                    }
                }
            }
        });
        out
    }
}

/// Multiply two 0–255 opacities.
pub fn mul(a: u8, b: u8) -> u8 {
    (a as u32 * b as u32 / 255) as u8
}

/// Source-over blend of `src` (scaled by layer `opacity`) onto `dst`,
/// non-premultiplied 8-bit RGBA (see [`crate::blend::normal`]).
pub fn blend(dst: Rgba, src: Rgba, opacity: u8) -> Rgba {
    crate::blend::normal(dst, src, opacity)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_document_has_one_transparent_layer() {
        let d = Document::new(4, 3);
        assert_eq!(d.layers.len(), 1);
        assert_eq!(d.buffer(0, 0).len(), 12);
        assert!(d.composite(0).iter().all(|p| *p == TRANSPARENT));
    }

    #[test]
    fn index_bounds() {
        let d = Document::new(4, 3);
        assert_eq!(d.index(3, 2), Some(11));
        assert_eq!(d.index(4, 0), None);
        assert_eq!(d.index(-1, 0), None);
    }

    #[test]
    fn composite_respects_order_visibility_and_opacity() {
        let mut d = Document::new(1, 1);
        d.add_layer(1, "top");
        d.buffer_mut(0, 0)[0] = [255, 0, 0, 255];
        d.buffer_mut(0, 1)[0] = [0, 0, 255, 255];
        assert_eq!(d.composite(0)[0], [0, 0, 255, 255]);
        d.layers[1].visible = false;
        assert_eq!(d.composite(0)[0], [255, 0, 0, 255]);
        d.layers[1].visible = true;
        d.layers[1].opacity = 128;
        let c = d.composite(0)[0];
        assert_eq!(c[3], 255);
        assert!(c[0] > 100 && c[2] > 100);
    }

    #[test]
    fn blend_onto_transparent_keeps_colour() {
        assert_eq!(
            blend(TRANSPARENT, [10, 20, 30, 128], 255),
            [10, 20, 30, 128]
        );
        assert_eq!(blend([1, 2, 3, 4], [9, 9, 9, 0], 255), [1, 2, 3, 4]);
    }

    #[test]
    fn resize_grows_and_crops_around_anchor() {
        let mut d = Document::new(2, 2);
        d.buffer_mut(0, 0)[0] = [9, 9, 9, 255]; // (0,0)
        let mut grown = d.clone();
        grown.resize(4, 4, (1, 1)); // centred: shifts by (1,1)
        assert_eq!(grown.buffer(0, 0).len(), 16);
        assert_eq!(grown.buffer(0, 0)[5], [9, 9, 9, 255]);
        let mut br = d.clone();
        br.resize(4, 4, (2, 2)); // anchored bottom-right: shifts by (2,2)
        assert_eq!(br.buffer(0, 0)[10], [9, 9, 9, 255]);
        let mut cropped = d.clone();
        cropped.resize(1, 1, (2, 2)); // keep bottom-right pixel only
        assert_eq!(cropped.buffer(0, 0), &[TRANSPARENT]);
        let mut tl = d;
        tl.resize(1, 1, (0, 0));
        assert_eq!(tl.buffer(0, 0), &[[9, 9, 9, 255]]);
    }

    #[test]
    fn duplicate_and_merge_layers() {
        let mut d = Document::new(1, 1);
        d.buffer_mut(0, 0)[0] = [255, 0, 0, 255];
        d.duplicate_block(0);
        assert_eq!(d.layers.len(), 2);
        assert_eq!(d.layers[1].name, "Layer 1 copy");
        d.buffer_mut(0, 1)[0] = [0, 0, 255, 255];
        d.layers[1].opacity = 0;
        d.merge_down(1);
        assert_eq!(d.layers.len(), 1);
        assert_eq!(
            d.buffer(0, 0)[0],
            [255, 0, 0, 255],
            "0% opacity merges nothing"
        );
        d.add_layer(1, "top");
        d.buffer_mut(0, 1)[0] = [0, 0, 255, 255];
        d.merge_down(1);
        assert_eq!(d.buffer(0, 0)[0], [0, 0, 255, 255]);
    }

    #[test]
    fn frames_add_duplicate_remove() {
        let mut d = Document::new(2, 2);
        d.frames[0].delay_ms = 80;
        d.buffer_mut(0, 0)[0] = [1, 1, 1, 255];
        d.duplicate_frame(0);
        assert_eq!(d.frames.len(), 2);
        assert_eq!(d.buffer(1, 0)[0], [1, 1, 1, 255]);
        // the copy shares its pixels until one of them is painted
        d.buffer_mut(1, 0)[0] = [2, 2, 2, 255];
        assert_eq!(
            d.buffer(0, 0)[0],
            [1, 1, 1, 255],
            "the original is untouched"
        );
        d.add_frame(2);
        assert_eq!(d.frames[2].delay_ms, 80, "timed like the previous frame");
        assert!(d.buffer(2, 0).iter().all(|p| *p == TRANSPARENT));
        assert_eq!(d.frames[2].cels.len(), d.layers.len());
        d.remove_frame(0);
        assert_eq!(d.frames.len(), 2);
        assert_eq!(d.images.len(), 2);
    }

    #[test]
    fn remove_layer_drops_its_images() {
        let mut d = Document::new(2, 2);
        d.add_layer(1, "b");
        d.add_frame(1);
        assert_eq!(d.images.len(), 4);
        assert_eq!(d.remove_layer(1).name, "b");
        assert_eq!(d.images.len(), 2);
        assert!(d.frames.iter().all(|f| f.cels.len() == 1));
    }

    #[test]
    fn linked_cels_share_pixels_until_unlinked() {
        let mut d = Document::new(2, 1);
        d.duplicate_frame_linked(0);
        assert_eq!(d.images.len(), 1);
        assert!(d.linked_to_previous(1, 0));
        d.buffer_mut(1, 0)[0] = [9, 9, 9, 255];
        assert_eq!(d.buffer(0, 0)[0], [9, 9, 9, 255], "edits show in both");
        d.unlink(1, 0);
        d.buffer_mut(1, 0)[0] = [1, 1, 1, 255];
        assert_eq!(d.buffer(0, 0)[0], [9, 9, 9, 255]);
        assert_eq!(d.link_count(0, 0), 1);
        d.link_to_previous(1, 0);
        assert_eq!(d.buffer(1, 0)[0], [9, 9, 9, 255]);
        assert_eq!(d.images.len(), 1, "the discarded image is dropped");
        d.duplicate_block(0);
        assert!(d.linked_to_previous(1, 1), "copies keep their links");
        assert_ne!(d.cel(0, 0).image, d.cel(0, 1).image);
    }

    #[test]
    fn cel_opacity_multiplies_layer_opacity() {
        let mut d = Document::new(1, 1);
        d.buffer_mut(0, 0)[0] = [200, 0, 0, 255];
        d.layers[0].opacity = 255;
        d.frames[0].cels[0].opacity = 0;
        assert_eq!(d.composite(0)[0], TRANSPARENT);
        d.frames[0].cels[0].opacity = 128;
        assert_eq!(d.composite(0)[0][3], 128);
        d.layers[0].opacity = 128;
        assert_eq!(d.composite(0)[0][3], 64);
    }

    #[test]
    fn merge_down_keeps_links_and_uses_cel_opacity() {
        let mut d = Document::new(1, 1);
        d.add_layer(1, "top");
        d.buffer_mut(0, 1)[0] = [0, 0, 255, 255];
        d.duplicate_frame_linked(0);
        d.merge_down(1);
        assert_eq!(d.buffer(1, 0)[0], [0, 0, 255, 255]);
        assert!(d.linked_to_previous(1, 0));
        assert_eq!(d.images.len(), 1);
    }

    fn tag(from: usize, to: usize) -> Tag {
        Tag {
            repeat: 0,
            name: "t".into(),
            from,
            to,
            direction: Direction::Forward,
            colour: TAG_COLOURS[0],
        }
    }

    #[test]
    fn tags_follow_frame_changes() {
        let mut d = Document::new(1, 1);
        for i in 1..4 {
            d.add_frame(i);
        }
        d.tags = vec![tag(1, 2), tag(3, 3)];
        d.add_frame(0); // before both
        assert_eq!((d.tags[0].from, d.tags[0].to), (2, 3));
        d.add_frame(3); // inside the first
        assert_eq!((d.tags[0].from, d.tags[0].to), (2, 4));
        d.duplicate_frame(4); // copy of its last frame extends it
        assert_eq!(d.tags[0].to, 5);
        assert_eq!(d.tags[1].from, 6);
        d.remove_frame(6); // the second tag's only frame
        assert_eq!(d.tags.len(), 1);
        d.remove_frame(2);
        assert_eq!((d.tags[0].from, d.tags[0].to), (2, 4));
        assert_eq!(d.tag_at(3), Some(0));
        assert_eq!(d.tag_at(0), None);
    }
}
