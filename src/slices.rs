//! Slices: named rectangles on the canvas that game engines read from the
//! sprite-sheet data. A slice can mark a 9-slice centre (the part that
//! stretches when a UI panel grows) and a pivot (the point the sprite is
//! placed and rotated by). They work like Aseprite's, and come across from
//! `.aseprite` files; unlike Aseprite's they don't change from frame to
//! frame.

use crate::document::{Document, Rgba};
use serde::{Deserialize, Serialize};

/// A rectangle in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    pub fn new(x: i32, y: i32, w: u32, h: u32) -> Self {
        Self { x, y, w, h }
    }

    /// The rectangle from one corner pixel to the other, both included.
    pub fn spanning(a: (i32, i32), b: (i32, i32)) -> Self {
        let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
        let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
        Self::new(x0, y0, (x1 - x0 + 1) as u32, (y1 - y0 + 1) as u32)
    }

    pub fn contains(&self, (x, y): (i32, i32)) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w as i32 && y < self.y + self.h as i32
    }
}

/// A point in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slice {
    pub name: String,
    #[serde(with = "hex_colour")]
    pub colour: Rgba,
    #[serde(flatten)]
    pub bounds: Rect,
    /// The 9-slice centre, relative to the slice's top-left corner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub centre: Option<Rect>,
    /// The pivot, relative to the slice's top-left corner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pivot: Option<Point>,
}

/// Slice colours, in turn (Aseprite's default slice blue first).
const COLOURS: [Rgba; 6] = [
    [0, 0, 255, 255],
    [224, 84, 58, 255],
    [92, 191, 74, 255],
    [246, 192, 96, 255],
    [160, 80, 200, 255],
    [40, 180, 200, 255],
];

impl Slice {
    pub fn new(name: impl Into<String>, bounds: Rect, colour: Rgba) -> Self {
        Self {
            name: name.into(),
            colour,
            bounds,
            centre: None,
            pivot: None,
        }
    }

    /// Keep the centre inside the slice (and at least a pixel in size).
    pub fn clamp(&mut self) {
        let (w, h) = (self.bounds.w.max(1), self.bounds.h.max(1));
        self.bounds.w = w;
        self.bounds.h = h;
        if let Some(c) = &mut self.centre {
            c.x = c.x.clamp(0, w as i32 - 1);
            c.y = c.y.clamp(0, h as i32 - 1);
            c.w = c.w.clamp(1, w - c.x as u32);
            c.h = c.h.clamp(1, h - c.y as u32);
        }
    }

    /// A centre a third of the way in from each side: a starting point.
    pub fn default_centre(&self) -> Rect {
        let (w, h) = (self.bounds.w, self.bounds.h);
        let (bx, by) = ((w / 3).max(u32::from(w > 2)), (h / 3).max(u32::from(h > 2)));
        Rect::new(
            bx as i32,
            by as i32,
            w.saturating_sub(2 * bx).max(1),
            h.saturating_sub(2 * by).max(1),
        )
    }

    /// Aseprite's JSON for a slice (one key, from frame 0).
    pub fn to_json(&self, scale: u32) -> serde_json::Value {
        use serde_json::json;
        let s = scale.max(1);
        let r = |r: Rect| json!({ "x": r.x * s as i32, "y": r.y * s as i32, "w": r.w * s, "h": r.h * s });
        let mut key = json!({ "frame": 0, "bounds": r(self.bounds) });
        if let Some(c) = self.centre {
            key["center"] = r(c);
        }
        if let Some(p) = self.pivot {
            key["pivot"] = json!({ "x": p.x * s as i32, "y": p.y * s as i32 });
        }
        let [cr, cg, cb, ca] = self.colour;
        json!({
            "name": self.name,
            "color": format!("#{cr:02x}{cg:02x}{cb:02x}{ca:02x}"),
            "keys": [key],
        })
    }
}

impl Document {
    /// The topmost slice under a pixel.
    pub fn slice_at(&self, p: (i32, i32)) -> Option<usize> {
        self.slices.iter().rposition(|s| s.bounds.contains(p))
    }

    /// A slice name not taken yet: "Slice 1", "Slice 2"…
    pub fn fresh_slice_name(&self) -> String {
        (1..)
            .map(|n| format!("Slice {n}"))
            .find(|n| self.slices.iter().all(|s| &s.name != n))
            .expect("unbounded")
    }

    /// The colour for the next slice.
    pub fn next_slice_colour(&self) -> Rgba {
        COLOURS[self.slices.len() % COLOURS.len()]
    }

    /// The pixels of one slice in a frame, as seen (every visible layer);
    /// clear where it hangs off the canvas.
    pub fn slice_pixels(&self, frame: usize, s: &Slice) -> Vec<Rgba> {
        let full = self.composite(frame);
        let b = s.bounds;
        let mut out = Vec::with_capacity((b.w * b.h) as usize);
        for y in 0..b.h as i32 {
            for x in 0..b.w as i32 {
                let (px, py) = (b.x + x, b.y + y);
                out.push(
                    if px < 0 || py < 0 || px >= self.width as i32 || py >= self.height as i32 {
                        [0; 4]
                    } else {
                        full[(py as u32 * self.width + px as u32) as usize]
                    },
                );
            }
        }
        out
    }
}

mod hex_colour {
    use crate::document::Rgba;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(c: &Rgba, s: S) -> Result<S::Ok, S::Error> {
        // opaque, like tag colours: #rrggbb
        s.serialize_str(&format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Rgba, D::Error> {
        let s = String::deserialize(d)?;
        crate::io::parse_hex_colour(&s)
            .ok_or_else(|| serde::de::Error::custom(format!("not a colour: {s}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_spans_either_way() {
        assert_eq!(Rect::spanning((5, 1), (2, 3)), Rect::new(2, 1, 4, 3));
        assert!(Rect::new(2, 1, 4, 3).contains((5, 3)));
        assert!(!Rect::new(2, 1, 4, 3).contains((6, 3)));
    }

    #[test]
    fn centre_stays_inside() {
        let mut s = Slice::new("a", Rect::new(0, 0, 9, 6), [0; 4]);
        assert_eq!(s.default_centre(), Rect::new(3, 2, 3, 2));
        s.centre = Some(Rect::new(7, 5, 10, 10));
        s.clamp();
        assert_eq!(s.centre, Some(Rect::new(7, 5, 2, 1)));
    }

    #[test]
    fn json_matches_aseprite() {
        let mut s = Slice::new("button", Rect::new(1, 2, 8, 4), [0, 0, 255, 255]);
        s.centre = Some(Rect::new(2, 1, 4, 2));
        s.pivot = Some(Point { x: 4, y: 4 });
        let j = s.to_json(2);
        assert_eq!(j["color"], "#0000ffff");
        assert_eq!(j["keys"][0]["bounds"]["x"], 2);
        assert_eq!(j["keys"][0]["bounds"]["w"], 16);
        assert_eq!(j["keys"][0]["center"]["w"], 8);
        assert_eq!(j["keys"][0]["pivot"]["y"], 8);
    }

    #[test]
    fn saved_form_is_flat() {
        let s = Slice::new("a", Rect::new(1, 2, 3, 4), [1, 2, 3, 255]);
        let j = serde_json::to_value(&s).unwrap();
        assert_eq!(
            j,
            serde_json::json!({"name":"a","colour":"#010203","x":1,"y":2,"w":3,"h":4})
        );
        assert_eq!(serde_json::from_value::<Slice>(j).unwrap(), s);
    }
}
