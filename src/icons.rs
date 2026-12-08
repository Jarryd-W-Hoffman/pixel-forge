//! Tiny pixel-art tool icons, painted as rects so no icon font is needed.
//! Each icon is 12×12; `#` is the foreground colour, `+` a dimmer accent.

use eframe::egui::{Color32, Painter, Pos2, Rect, Vec2};

use crate::tools::Tool;

const SIZE: usize = 12;

fn bitmap(tool: Tool) -> [&'static str; SIZE] {
    match tool {
        Tool::Pencil => [
            "........##..",
            ".......#++#.",
            "......#++++#",
            ".....#+++++#",
            "....#####+#.",
            "...#####.#..",
            "..#####.#...",
            ".#####.#....",
            ".####.#.....",
            "#+###.......",
            "##+#........",
            "###.........",
        ],
        Tool::Eraser => [
            "............",
            "......####..",
            ".....#++++#.",
            "....#++++++#",
            "...##+++++#.",
            "..####+++#..",
            ".######+#...",
            "#######.#...",
            ".#####.#....",
            "..###.#.....",
            "...##.......",
            "............",
        ],
        Tool::Pan => [
            ".....##.....",
            "...##.###...",
            "..#.#.#.#...",
            "..#.#.#.#.#.",
            "..#.#.#.##.#",
            "#.#.......#.",
            "##........#.",
            ".#........#.",
            "..#......#..",
            "...#.....#..",
            "....#....#..",
            "....######..",
        ],
    }
}

/// Paint `tool`'s icon centred in `rect`, scaled to whole pixels.
pub fn paint(painter: &Painter, rect: Rect, tool: Tool, fg: Color32) {
    let px = (rect.width().min(rect.height()) / SIZE as f32)
        .floor()
        .max(1.0);
    let origin = rect.center() - Vec2::splat(px * SIZE as f32 / 2.0);
    let origin = Pos2::new(origin.x.round(), origin.y.round());
    let accent = fg.gamma_multiply(0.45);
    for (y, row) in bitmap(tool).iter().enumerate() {
        for (x, ch) in row.bytes().enumerate() {
            let c = match ch {
                b'#' => fg,
                b'+' => accent,
                _ => continue,
            };
            let min = origin + Vec2::new(x as f32, y as f32) * px;
            painter.rect_filled(Rect::from_min_size(min, Vec2::splat(px)), 0.0, c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bitmaps_are_square() {
        for t in Tool::ALL {
            for row in bitmap(t) {
                assert_eq!(row.len(), SIZE, "{t:?}");
            }
        }
    }
}
