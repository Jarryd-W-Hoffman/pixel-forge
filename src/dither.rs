//! Dither patterns for the Dither ink: which pixels of the canvas take
//! the primary colour and which the secondary. Patterns are fixed to the
//! canvas (not the stroke), so strokes and fills that meet join up
//! seamlessly.

/// The shape of the pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Pattern {
    /// Ordered (4×4 Bayer) dither: any density from 1/16 to 15/16, with
    /// the pixels spread as evenly as possible. 8/16 is a checkerboard.
    #[default]
    Ordered,
    /// A row in every `level`.
    Rows,
    /// A column in every `level`.
    Columns,
    /// Diagonal lines, `level` apart, rising to the right.
    Diagonal,
    /// Diagonal lines, `level` apart, falling to the right.
    BackDiagonal,
    /// A dot every `level` pixels across and down.
    Dots,
}

impl Pattern {
    pub const ALL: [Pattern; 6] = [
        Pattern::Ordered,
        Pattern::Rows,
        Pattern::Columns,
        Pattern::Diagonal,
        Pattern::BackDiagonal,
        Pattern::Dots,
    ];

    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            Pattern::Ordered => "Ordered",
            Pattern::Rows => "Rows",
            Pattern::Columns => "Columns",
            Pattern::Diagonal => "Diagonal /",
            Pattern::BackDiagonal => "Diagonal \\",
            Pattern::Dots => "Dots",
        })
    }

    /// The range of `level`, and what it means.
    pub fn levels(self) -> std::ops::RangeInclusive<u8> {
        match self {
            Pattern::Ordered => 1..=15,
            _ => 2..=8,
        }
    }
}

/// A pattern and how dense it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dither {
    pub pattern: Pattern,
    /// Ordered: how many sixteenths are on. Lines and dots: one in every
    /// `level` pixels.
    pub level: u8,
}

impl Default for Dither {
    fn default() -> Self {
        Self {
            pattern: Pattern::Ordered,
            level: 8,
        }
    }
}

impl Dither {
    /// Whether canvas pixel (x, y) takes the primary colour.
    pub fn on(&self, x: i32, y: i32) -> bool {
        let r = self.pattern.levels();
        let level = self.level.clamp(*r.start(), *r.end()) as i32;
        match self.pattern {
            // bayer() is (rank + 0.5) / 16: rank < level
            Pattern::Ordered => ((crate::palette::bayer(4, x, y) * 16.0) as i32) < level,
            Pattern::Rows => y.rem_euclid(level) == 0,
            Pattern::Columns => x.rem_euclid(level) == 0,
            Pattern::Diagonal => (x + y).rem_euclid(level) == 0,
            Pattern::BackDiagonal => (x - y).rem_euclid(level) == 0,
            Pattern::Dots => x.rem_euclid(level) == 0 && y.rem_euclid(level) == 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile(d: Dither) -> Vec<String> {
        (0..4)
            .map(|y| (0..4).map(|x| if d.on(x, y) { '#' } else { '.' }).collect())
            .collect()
    }

    #[test]
    fn half_ordered_is_a_checkerboard() {
        let d = Dither::default();
        assert_eq!(tile(d), vec!["#.#.", ".#.#", "#.#.", ".#.#"]);
    }

    #[test]
    fn ordered_levels_cover_that_many_sixteenths() {
        for level in 1..=15u8 {
            let d = Dither {
                pattern: Pattern::Ordered,
                level,
            };
            let on = (0..4)
                .flat_map(|y| (0..4).map(move |x| (x, y)))
                .filter(|&(x, y)| d.on(x, y));
            assert_eq!(on.count(), level as usize);
        }
    }

    fn app() -> crate::app::App {
        let mut a = crate::app::App::with_document(crate::document::Document::new(8, 8));
        a.primary = [255, 0, 0, 255];
        a.secondary = [0, 0, 255, 255];
        a.opts.ink = crate::tools::Ink::Dither;
        a
    }

    #[test]
    fn the_fill_lays_the_pattern_in_both_colours() {
        use eframe::egui::Modifiers;
        let mut a = app();
        a.set_tool(crate::tools::Tool::Fill);
        a.press((3, 3), false, Modifiers::NONE);
        a.release();
        let px = a.doc.buffer(0, 0);
        assert_eq!(px[0], [255, 0, 0, 255], "on: primary");
        assert_eq!(px[1], [0, 0, 255, 255], "off: secondary");
        assert_eq!(px[9], [255, 0, 0, 255]);
        // a right click swaps them
        a.undo();
        a.press((3, 3), true, Modifiers::NONE);
        a.release();
        assert_eq!(a.doc.buffer(0, 0)[0], [0, 0, 255, 255]);
    }

    #[test]
    fn a_clear_secondary_leaves_the_art_showing() {
        use eframe::egui::Modifiers;
        let mut a = app();
        a.secondary = [0, 0, 0, 0];
        a.doc.buffer_mut(0, 0).fill([0, 255, 0, 255]);
        a.opts.brush = 2;
        a.opts.pattern = Dither {
            pattern: Pattern::Rows,
            level: 2,
        };
        a.set_tool(crate::tools::Tool::Pencil);
        a.press((0, 0), false, Modifiers::NONE);
        a.release();
        let px = a.doc.buffer(0, 0);
        assert_eq!(px[0], [255, 0, 0, 255], "row 0 is on");
        assert_eq!(px[8], [0, 255, 0, 255], "row 1 keeps the green");
    }

    #[test]
    fn lines_and_dots() {
        let d = |pattern, level| Dither { pattern, level };
        assert_eq!(
            tile(d(Pattern::Rows, 2)),
            vec!["####", "....", "####", "...."]
        );
        assert_eq!(tile(d(Pattern::Columns, 3))[0], "#..#");
        assert_eq!(
            tile(d(Pattern::Diagonal, 2)),
            vec!["#.#.", ".#.#", "#.#.", ".#.#"]
        );
        assert_eq!(tile(d(Pattern::BackDiagonal, 4))[1], ".#..");
        assert_eq!(
            tile(d(Pattern::Dots, 2)),
            vec!["#.#.", "....", "#.#.", "...."]
        );
        // fixed to the canvas, below zero too
        assert_eq!(d(Pattern::Rows, 3).on(0, -3), d(Pattern::Rows, 3).on(5, 0));
    }
}
