// size 240 96
import "kit";
// Big lettering for the game's screens, one slice each.
let c = C();
sprite.palette = kit_palette();
sprite.rename_layer(0, "Banners");
let rows = [
    ["paused", "PAUSED", [c.gold, c.orange], c.wine],
    ["options", "OPTIONS", [c.gold, c.orange], c.wine],
    ["game_over", "GAME OVER", [c.red, c.wine], c.plum],
    ["level_clear", "LEVEL CLEAR!", [c.cream, c.gold], c.wine],
    ["the_end", "THE END", [c.cream, c.gold], c.wine],
];
for i in 0..rows.len() {
    let r = rows[i];
    let size = 2;
    let w = sprite.width_of(r[1], size) + 4;
    let y = i * 19;
    sprite.fancy_text(r[1], 2, y + 2, r[2], c.ink, r[3], size);
    sprite.add_slice(r[0], 0, y, w, 19);
}
