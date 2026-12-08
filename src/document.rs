//! Document model: a canvas of frames, each frame holding one pixel buffer
//! per layer. Layer metadata (name, visibility, opacity, lock) is shared
//! across frames, like most pixel editors.

pub type Rgba = [u8; 4];
pub const TRANSPARENT: Rgba = [0, 0, 0, 0];

#[derive(Clone, Debug, PartialEq)]
pub struct LayerInfo {
    pub name: String,
    pub visible: bool,
    pub opacity: u8,
    pub locked: bool,
}

impl LayerInfo {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            visible: true,
            opacity: 255,
            locked: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// One buffer per layer, index-aligned with `Document::layers`.
    pub layers: Vec<Vec<Rgba>>,
    /// Display time in milliseconds.
    pub delay_ms: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub width: u32,
    pub height: u32,
    pub layers: Vec<LayerInfo>,
    pub frames: Vec<Frame>,
}

impl Document {
    pub fn new(width: u32, height: u32) -> Self {
        let mut doc = Self {
            width,
            height,
            layers: Vec::new(),
            frames: vec![Frame {
                layers: Vec::new(),
                delay_ms: 100,
            }],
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

    pub fn buffer(&self, frame: usize, layer: usize) -> &[Rgba] {
        &self.frames[frame].layers[layer]
    }

    pub fn buffer_mut(&mut self, frame: usize, layer: usize) -> &mut Vec<Rgba> {
        &mut self.frames[frame].layers[layer]
    }

    /// Insert a blank layer at `at` in every frame.
    pub fn add_layer(&mut self, at: usize, name: impl Into<String>) {
        let len = self.len();
        self.layers.insert(at, LayerInfo::new(name));
        for f in &mut self.frames {
            f.layers.insert(at, vec![TRANSPARENT; len]);
        }
    }

    pub fn remove_layer(&mut self, at: usize) -> (LayerInfo, Vec<Vec<Rgba>>) {
        let info = self.layers.remove(at);
        let bufs = self
            .frames
            .iter_mut()
            .map(|f| f.layers.remove(at))
            .collect();
        (info, bufs)
    }

    pub fn insert_layer(&mut self, at: usize, info: LayerInfo, bufs: Vec<Vec<Rgba>>) {
        self.layers.insert(at, info);
        for (f, b) in self.frames.iter_mut().zip(bufs) {
            f.layers.insert(at, b);
        }
    }

    pub fn swap_layers(&mut self, a: usize, b: usize) {
        self.layers.swap(a, b);
        for f in &mut self.frames {
            f.layers.swap(a, b);
        }
    }

    /// Copy layer `at` (in every frame) to just above it.
    pub fn duplicate_layer(&mut self, at: usize) {
        let mut info = self.layers[at].clone();
        info.name = format!("{} copy", info.name);
        let bufs = self.frames.iter().map(|f| f.layers[at].clone()).collect();
        self.insert_layer(at + 1, info, bufs);
    }

    /// Blend layer `at` (with its opacity) onto the layer below and remove
    /// it. The lower layer keeps its own name, opacity and visibility.
    pub fn merge_down(&mut self, at: usize) {
        assert!(at > 0, "no layer below");
        let opacity = self.layers[at].opacity;
        let (_, upper) = self.remove_layer(at);
        for (frame, top) in self.frames.iter_mut().zip(upper) {
            for (dst, src) in frame.layers[at - 1].iter_mut().zip(top) {
                *dst = blend(*dst, src, opacity);
            }
        }
    }

    /// Insert a blank frame at `at`, timed like the frame before it.
    pub fn add_frame(&mut self, at: usize) {
        let delay_ms = self.frames[at.saturating_sub(1).min(self.frames.len() - 1)].delay_ms;
        let len = self.len();
        let layers = vec![vec![TRANSPARENT; len]; self.layers.len()];
        self.frames.insert(at, Frame { layers, delay_ms });
    }

    pub fn duplicate_frame(&mut self, at: usize) {
        let f = self.frames[at].clone();
        self.frames.insert(at + 1, f);
    }

    pub fn remove_frame(&mut self, at: usize) {
        assert!(self.frames.len() > 1, "a document always has a frame");
        self.frames.remove(at);
    }

    /// Approximate memory used by the pixel data, in bytes.
    pub fn byte_size(&self) -> usize {
        self.len() * 4 * self.layers.len() * self.frames.len()
    }

    /// Change the canvas size, keeping pixels in place relative to
    /// `anchor` (0 = left/top, 1 = centre, 2 = right/bottom). Growing adds
    /// transparency; shrinking crops.
    pub fn resize(&mut self, width: u32, height: u32, anchor: (u8, u8)) {
        let dx = (width as i32 - self.width as i32) * anchor.0 as i32 / 2;
        let dy = (height as i32 - self.height as i32) * anchor.1 as i32 / 2;
        let (ow, oh) = (self.width as i32, self.height as i32);
        for frame in &mut self.frames {
            for buf in &mut frame.layers {
                let mut out = vec![TRANSPARENT; (width * height) as usize];
                for y in 0..oh {
                    let ny = y + dy;
                    if ny < 0 || ny >= height as i32 {
                        continue;
                    }
                    for x in 0..ow {
                        let nx = x + dx;
                        if nx >= 0 && nx < width as i32 {
                            out[(ny as u32 * width + nx as u32) as usize] =
                                buf[(y * ow + x) as usize];
                        }
                    }
                }
                *buf = out;
            }
        }
        self.width = width;
        self.height = height;
    }

    /// Composite visible layers of `frame` bottom-to-top (layer 0 is bottom).
    pub fn composite(&self, frame: usize) -> Vec<Rgba> {
        let mut out = vec![TRANSPARENT; self.len()];
        for (info, buf) in self.layers.iter().zip(&self.frames[frame].layers) {
            if !info.visible || info.opacity == 0 {
                continue;
            }
            for (dst, src) in out.iter_mut().zip(buf) {
                *dst = blend(*dst, *src, info.opacity);
            }
        }
        out
    }
}

/// Source-over blend of `src` (scaled by layer `opacity`) onto `dst`,
/// non-premultiplied 8-bit RGBA.
pub fn blend(dst: Rgba, src: Rgba, opacity: u8) -> Rgba {
    let sa = src[3] as u32 * opacity as u32 / 255;
    if sa == 0 {
        return dst;
    }
    if sa == 255 {
        return [src[0], src[1], src[2], 255];
    }
    let da = dst[3] as u32;
    let out_a = sa + da * (255 - sa) / 255;
    let ch =
        |s: u8, d: u8| ((s as u32 * sa + d as u32 * da * (255 - sa) / 255) / out_a.max(1)) as u8;
    [
        ch(src[0], dst[0]),
        ch(src[1], dst[1]),
        ch(src[2], dst[2]),
        out_a as u8,
    ]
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
        d.duplicate_layer(0);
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
        d.add_frame(2);
        assert_eq!(d.frames[2].delay_ms, 80, "timed like the previous frame");
        assert!(d.buffer(2, 0).iter().all(|p| *p == TRANSPARENT));
        assert_eq!(d.frames[2].layers.len(), d.layers.len());
        d.remove_frame(0);
        assert_eq!(d.frames.len(), 2);
        assert_eq!(d.byte_size(), 2 * 2 * 4 * 2);
    }

    #[test]
    fn layer_remove_insert_round_trip() {
        let mut d = Document::new(2, 2);
        d.add_layer(1, "b");
        d.buffer_mut(0, 1)[3] = [1, 2, 3, 255];
        let before = d.clone();
        let (info, bufs) = d.remove_layer(1);
        assert_eq!(d.layers.len(), 1);
        d.insert_layer(1, info, bufs);
        assert_eq!(d, before);
    }
}
