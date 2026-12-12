//! Layer groups. Layers stay one flat list (bottom to top), as in
//! `.aseprite` files: a group's header comes first, and its layers follow
//! it, one `depth` deeper. A layer and everything inside it make its
//! *block*, always contiguous:
//!
//! ```text
//! index  depth  layer
//!   0      0    Background
//!   1      0    Character  (group)   ┐ block of 1: 1..4
//!   2      1      Body               │
//!   3      1      Face               ┘
//!   4      0    Effects
//! ```
//!
//! Every layer, groups included, has a cel in every frame (a group's stays
//! blank), so frame, cel and undo code doesn't need to know about groups.

use crate::blend::blend_with;
use crate::document::{mul, Cel, Document, LayerInfo, Rgba, TRANSPARENT};

impl Document {
    /// Just past layer `l`'s block: `l` and, for a group, all inside it.
    pub fn block_end(&self, l: usize) -> usize {
        let d = self.layers[l].depth;
        let mut e = l + 1;
        while e < self.layers.len() && self.layers[e].depth > d {
            e += 1;
        }
        e
    }

    /// The group `l` is in.
    pub fn parent(&self, l: usize) -> Option<usize> {
        let d = self.layers[l].depth;
        (0..l).rev().find(|&i| self.layers[i].depth < d)
    }

    /// `l` and the groups around it, innermost first.
    fn with_ancestors(&self, l: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(Some(l), |&i| self.parent(i))
    }

    /// Visible, and so is every group it's in.
    pub fn shown(&self, l: usize) -> bool {
        self.with_ancestors(l).all(|i| self.layers[i].visible)
    }

    /// Locked, or in a locked group.
    pub fn locked(&self, l: usize) -> bool {
        self.with_ancestors(l).any(|i| self.layers[i].locked)
    }

    fn next_sibling(&self, l: usize) -> Option<usize> {
        let e = self.block_end(l);
        (e < self.layers.len() && self.layers[e].depth == self.layers[l].depth).then_some(e)
    }

    fn prev_sibling(&self, l: usize) -> Option<usize> {
        let d = self.layers[l].depth;
        let j = (0..l).rev().find(|&i| self.layers[i].depth <= d)?;
        (self.layers[j].depth == d).then_some(j)
    }

    /// Whether `l` can move up (or down): past a neighbour, into a group,
    /// or out of its group.
    pub fn can_move(&self, l: usize, up: bool) -> bool {
        self.parent(l).is_some()
            || if up {
                self.next_sibling(l).is_some()
            } else {
                self.prev_sibling(l).is_some()
            }
    }

    /// Move `l` (with its block) one step up or down. It swaps with the
    /// neighbour at its level, steps into a group it meets, and steps out
    /// at the edge of its own group. Returns where `l` is now.
    pub fn move_layer(&mut self, l: usize, up: bool) -> usize {
        let e = self.block_end(l);
        let n = self.layers.len();
        if up {
            match self.next_sibling(l) {
                Some(s) if self.layers[s].group => {
                    // into the group above, at its bottom
                    let mut order: Vec<usize> = (0..l).collect();
                    order.push(s);
                    order.extend(l..e);
                    order.extend(s + 1..n);
                    self.reorder(&order);
                    self.shift_depth(l + 1..e + 1, 1);
                    l + 1
                }
                Some(s) => {
                    let se = self.block_end(s);
                    let mut order: Vec<usize> = (0..l).collect();
                    order.extend(s..se);
                    order.extend(l..e);
                    order.extend(se..n);
                    self.reorder(&order);
                    l + (se - s)
                }
                None if self.parent(l).is_some() => {
                    // out of the group, just above it: the block already
                    // ends the group, so only its depth changes
                    self.shift_depth(l..e, -1);
                    l
                }
                None => l,
            }
        } else {
            match self.prev_sibling(l) {
                Some(s) if self.layers[s].group => {
                    // into the group below, at its top (it ends right here)
                    self.shift_depth(l..e, 1);
                    l
                }
                Some(s) => {
                    let mut order: Vec<usize> = (0..s).collect();
                    order.extend(l..e);
                    order.extend(s..l);
                    order.extend(e..n);
                    self.reorder(&order);
                    s
                }
                None => match self.parent(l) {
                    Some(p) => {
                        // out of the group, just below it
                        let mut order: Vec<usize> = (0..p).collect();
                        order.extend(l..e);
                        order.extend(p..l);
                        order.extend(e..n);
                        self.reorder(&order);
                        self.shift_depth(p..p + (e - l), -1);
                        p
                    }
                    None => l,
                },
            }
        }
    }

    fn shift_depth(&mut self, range: std::ops::Range<usize>, by: i8) {
        for l in &mut self.layers[range] {
            l.depth = l.depth.saturating_add_signed(by);
        }
    }

    /// Rearrange layers: `order` lists the old indices in their new order.
    fn reorder(&mut self, order: &[usize]) {
        self.layers = order.iter().map(|&i| self.layers[i].clone()).collect();
        for f in &mut self.frames {
            f.cels = order.iter().map(|&i| f.cels[i]).collect();
        }
    }

    /// Insert an empty group at `at`, `depth` deep.
    pub fn add_group(&mut self, at: usize, depth: u8, name: impl Into<String>) {
        self.add_layer(at, name);
        self.layers[at].group = true;
        self.layers[at].depth = depth;
    }

    /// Put `l`'s block in a new group; returns the group.
    pub fn group_block(&mut self, l: usize, name: impl Into<String>) -> usize {
        let (e, d) = (self.block_end(l), self.layers[l].depth);
        self.add_group(l, d, name);
        self.shift_depth(l + 1..e + 1, 1);
        l
    }

    /// Remove group `g`, keeping its layers where they are.
    pub fn ungroup(&mut self, g: usize) {
        self.shift_depth(g + 1..self.block_end(g), -1);
        self.remove_layer(g);
    }

    /// Delete `l` and everything in it.
    pub fn remove_block(&mut self, l: usize) {
        for i in (l..self.block_end(l)).rev() {
            self.layers.remove(i);
            for f in &mut self.frames {
                f.cels.remove(i);
            }
        }
        self.compact();
    }

    /// Copy `l`'s block to just above it, with its own pixels. Cels linked
    /// to each other stay linked to each other in the copy.
    pub fn duplicate_block(&mut self, l: usize) {
        let e = self.block_end(l);
        let mut copies: Vec<(usize, usize)> = Vec::new(); // (original, copy)
        for (k, i) in (l..e).enumerate() {
            let mut info = self.layers[i].clone();
            if k == 0 {
                info.name = format!("{} copy", info.name);
            }
            self.layers.insert(e + k, info);
            for f in 0..self.frames.len() {
                let cel = self.frames[f].cels[i];
                let image = match copies.iter().find(|(o, _)| *o == cel.image) {
                    Some((_, c)) => *c,
                    None => {
                        let c = self.new_image(self.images[cel.image].to_vec()).image;
                        copies.push((cel.image, c));
                        c
                    }
                };
                self.frames[f].cels.insert(e + k, Cel { image, ..cel });
            }
        }
    }

    /// Turn group `g` into one pixel layer that looks the same.
    pub fn flatten_group(&mut self, g: usize) {
        let e = self.block_end(g);
        let ends = self.ends();
        let len = self.len();
        let mut made: Vec<(Vec<usize>, usize)> = Vec::new(); // child images -> image
        for f in 0..self.frames.len() {
            let key: Vec<usize> = (g + 1..e).map(|i| self.frames[f].cels[i].image).collect();
            let image = match made.iter().find(|(k, _)| *k == key) {
                Some((_, i)) => *i,
                None => {
                    let px = (0..len)
                        .map(|i| self.pixel(f, i, g + 1, e, &ends))
                        .collect();
                    let i = self.new_image(px).image;
                    made.push((key, i));
                    i
                }
            };
            self.frames[f].cels[g] = Cel {
                image,
                opacity: 255,
                pose: None,
            };
        }
        for i in (g + 1..e).rev() {
            self.layers.remove(i);
            for f in &mut self.frames {
                f.cels.remove(i);
            }
        }
        self.layers[g].group = false;
        self.layers[g].collapsed = false;
        self.compact();
    }

    /// Rows for the timeline, top to bottom, leaving out the insides of
    /// collapsed groups.
    pub fn display_order(&self) -> Vec<usize> {
        let mut rows = Vec::new();
        self.rows_into(0, self.layers.len(), &mut rows);
        rows
    }

    fn rows_into(&self, lo: usize, hi: usize, rows: &mut Vec<usize>) {
        // the blocks at this level, then each from the top down
        let mut starts = Vec::new();
        let mut l = lo;
        while l < hi {
            starts.push(l);
            l = self.block_end(l);
        }
        for &s in starts.iter().rev() {
            rows.push(s);
            if self.layers[s].group && !self.layers[s].collapsed {
                self.rows_into(s + 1, self.block_end(s), rows);
            }
        }
    }

    /// Whether there's anything beyond plain, normal layers (which composite
    /// on a faster path).
    pub fn plain_layers(&self) -> bool {
        self.layers
            .iter()
            .all(|l| !l.group && l.depth == 0 && l.blend == crate::blend::BlendMode::Normal)
    }

    /// Each layer's block end, for compositing.
    pub fn ends(&self) -> Vec<usize> {
        (0..self.layers.len()).map(|l| self.block_end(l)).collect()
    }

    /// Pixel `i` of frame `frame`, composited from layers `lo..hi` (one
    /// level's blocks): each group composites its own layers first, then
    /// blends that in with its opacity and blend mode.
    pub fn pixel(&self, frame: usize, i: usize, lo: usize, hi: usize, ends: &[usize]) -> Rgba {
        let mut out = TRANSPARENT;
        let mut l = lo;
        while l < hi {
            let info: &LayerInfo = &self.layers[l];
            if info.visible && !info.reference && !info.normal {
                if info.group {
                    if info.opacity > 0 {
                        let inside = self.pixel(frame, i, l + 1, ends[l], ends);
                        out = blend_with(out, inside, info.opacity, info.blend);
                    }
                } else {
                    let cel = self.frames[frame].cels[l];
                    let a = mul(info.opacity, cel.opacity);
                    if a > 0 {
                        out = blend_with(out, self.images[cel.image][i], a, info.blend);
                    }
                }
            }
            l = ends[l];
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blend::BlendMode;

    /// Background, Character group (Body, Face), Effects: as in the module docs.
    fn sample() -> Document {
        let mut d = Document::new(1, 1);
        d.layers[0].name = "Background".into();
        d.add_group(1, 0, "Character");
        d.add_layer(2, "Body");
        d.add_layer(3, "Face");
        d.layers[2].depth = 1;
        d.layers[3].depth = 1;
        d.add_layer(4, "Effects");
        d
    }

    fn names(d: &Document) -> Vec<(String, u8)> {
        d.layers.iter().map(|l| (l.name.clone(), l.depth)).collect()
    }

    #[test]
    fn blocks_parents_and_rows() {
        let d = sample();
        assert_eq!(d.block_end(1), 4);
        assert_eq!(d.block_end(2), 3);
        assert_eq!(d.parent(3), Some(1));
        assert_eq!(d.parent(4), None);
        assert_eq!(d.display_order(), [4, 1, 3, 2, 0]);
        let mut c = d.clone();
        c.layers[1].collapsed = true;
        assert_eq!(c.display_order(), [4, 1, 0]);
    }

    #[test]
    fn moving_steps_into_and_out_of_groups() {
        let mut d = sample();
        // Background up: into Character, at its bottom
        let at = d.move_layer(0, true);
        assert_eq!(at, 1);
        assert_eq!(d.layers[0].name, "Character");
        assert_eq!(d.parent(1), Some(0));
        // back down: out of the group, below it
        let at = d.move_layer(1, false);
        assert_eq!(names(&d), names(&sample()));
        assert_eq!(at, 0);
        // Face up: out of the group, above it
        let mut d = sample();
        assert_eq!(d.move_layer(3, true), 3);
        assert_eq!(d.parent(3), None);
        // Effects down: into Character, at its top
        let mut d = sample();
        assert_eq!(d.move_layer(4, false), 4);
        assert_eq!(d.parent(4), Some(1));
        // a whole group swaps past a layer, its layers with it
        let mut d = sample();
        let at = d.move_layer(1, false);
        assert_eq!(at, 0);
        assert_eq!(d.layers[3].name, "Background");
        assert_eq!(d.block_end(0), 3);
        assert!(!d.can_move(4, true) && d.can_move(4, false));
    }

    #[test]
    fn moving_keeps_cels_with_their_layers() {
        let mut d = sample();
        d.buffer_mut(0, 3)[0] = [1, 2, 3, 255];
        let at = d.move_layer(3, false); // Face below Body
        assert_eq!(at, 2);
        assert_eq!(d.layers[2].name, "Face");
        assert_eq!(d.buffer(0, 2)[0], [1, 2, 3, 255]);
    }

    #[test]
    fn grouping_ungrouping_and_deleting() {
        let mut d = sample();
        let g = d.group_block(4, "FX");
        assert_eq!(g, 4);
        assert!(d.layers[4].group && d.layers[5].depth == 1);
        d.ungroup(4);
        assert_eq!(names(&d), names(&sample()));
        d.duplicate_block(1);
        assert_eq!(d.layers.len(), 8);
        assert_eq!(d.layers[4].name, "Character copy");
        assert_eq!(d.block_end(4), 7);
        d.remove_block(1);
        assert_eq!(d.layers.len(), 5);
        assert_eq!(d.layers[1].name, "Character copy");
    }

    #[test]
    fn groups_composite_as_one_and_hide_together() {
        let mut d = sample();
        d.buffer_mut(0, 0)[0] = [255, 255, 255, 255];
        d.buffer_mut(0, 2)[0] = [255, 0, 0, 255];
        d.buffer_mut(0, 3)[0] = [0, 0, 255, 128];
        // multiplying the group: its own composite multiplies the white below
        d.layers[1].blend = BlendMode::Multiply;
        let inside = d.pixel(0, 0, 2, 4, &d.ends());
        assert_eq!(
            d.composite(0)[0],
            blend_with([255; 4], inside, 255, BlendMode::Multiply)
        );
        assert_eq!(d.composite_at(0, 0), d.composite(0)[0]);
        // hiding the group hides what's in it
        d.layers[1].visible = false;
        assert_eq!(d.composite(0)[0], [255; 4]);
        assert!(!d.shown(2) && d.shown(0));
        d.layers[1].locked = true;
        assert!(d.locked(3) && !d.locked(4));
    }

    #[test]
    fn flattening_a_group_keeps_its_look() {
        let mut d = sample();
        d.buffer_mut(0, 2)[0] = [255, 0, 0, 255];
        d.buffer_mut(0, 3)[0] = [0, 0, 255, 128];
        d.layers[1].opacity = 128;
        let before = d.composite(0);
        d.flatten_group(1);
        assert_eq!(d.layers.len(), 3);
        assert!(!d.layers[1].group);
        assert_eq!(d.composite(0), before);
    }
}
