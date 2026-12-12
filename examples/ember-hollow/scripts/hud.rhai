// size 320 180
import "kit";
// An in-game mock-up: a level built from the tileset's look, the HUD on
// its own layer (hide "Level" to export just the HUD).
let c = C();
sprite.palette = kit_palette();
sprite.rename_layer(0, "Level");
sprite.landscape(320, 180);
// ground: grass over dirt
fn ground(x0, x1, top) {
    let c = C();
    this.fill_rect(x0, top, x1 - x0, 180 - top, c.brown);
    for x in x0..x1 { this.ground_col(x, top); }
    this.fill_rect(x0, top, x1 - x0, 4, c.leaf);
    this.line(x0, top, x1 - 1, top, c.lime);
    this.line(x0, top, x0, 179, c.ink);
    this.line(x1 - 1, top, x1 - 1, 179, c.ink);
}
fn ground_col(x, top) {
    let c = C();
    for y in top..180 {
        let n = hash(x, y, 5);
        if n < 60 { this.set(x, y, c.bark); }
    }
    this.line(x, top + 4, x, top + 4 + hash(x, 0, 7) % 3, c.green);
}
sprite.ground(0, 140, 148);
sprite.ground(180, 320, 132);
// a plank bridge, spikes in the gap, a coin trail
sprite.bevel(196, 100, 48, 6, c.ink, c.sand, c.tan, c.brown);
for i in 0..10 {
    let x = 140 + i * 4;
    sprite.line(x, 179, x + 1, 172, c.ink);
    sprite.line(x + 2, 172, x + 3, 179, c.ink);
    sprite.line(x + 1, 173, x + 1, 178, c.silver);
}
for i in 0..4 {
    let x = 150 + i * 14;
    let y = 112 - (if i == 1 || i == 2 { 8 } else { 0 });
    sprite.fill_ellipse(x, y, 8, 10, c.ink);
    sprite.fill_ellipse(x + 1, y + 1, 6, 8, c.gold);
    sprite.line(x + 2, y + 2, x + 2, y + 5, c.cream);
}
sprite.hero(60, 132, false);
// a slime on the right
sprite.fill_ellipse(260, 124, 14, 10, c.ink);
sprite.fill_ellipse(261, 125, 12, 8, c.leaf);
sprite.line(262, 131, 271, 131, c.green);
sprite.fill_rect(263, 126, 2, 1, c.lime);
sprite.fill_rect(264, 128, 1, 2, c.ink);
sprite.fill_rect(269, 128, 1, 2, c.ink);

let hud = sprite.add_layer("HUD");
sprite.layer = hud;
// dark plates behind each corner, so the HUD reads over any background
sprite.bevel(2, 2, 54, 25, c.ink, c.slate, c.deep, c.deep);
sprite.bevel(256, 2, 60, 25, c.ink, c.slate, c.deep, c.deep);
// hearts (full, full, half, empty)
let heart = [".oo.oo.", "orroRro", "orwrrRo", "orrrrRo", ".orrRo.", "..oRo..", "...o..."];
let half = [".oo.oo.", "orroGgo", "orwrggo", "orrrggo", ".orrgo.", "..ogo..", "...o..."];
let empty = [".oo.oo.", "oggoggo", "ogggggo", "ogggggo", ".ogggo.", "..ogo..", "...o..."];
let k = #{ "o": c.ink, "r": c.red, "R": c.wine, "w": c.white, "g": c.slate, "G": c.grey };
let hs = [heart, heart, half, empty];
for i in 0..4 { sprite.art(hs[i], 6 + i * 9, 6, k, false); }
// energy bar
sprite.bevel(6, 16, 46, 7, c.ink, c.grey, c.slate, c.deep);
sprite.fill_rect(8, 18, 28, 3, c.sky);
sprite.line(8, 18, 35, 18, c.ice);
// coins and gems, top right
sprite.fill_ellipse(262, 6, 7, 8, c.ink);
sprite.fill_ellipse(263, 7, 5, 6, c.gold);
sprite.fancy_text("X 128", 272, 7, c.white, c.ink, c.ink, 1);
sprite.art([".ooo.", "oibBo", "ooooo", ".obo.", "..o.."], 262, 18, #{ "o": c.ink, "i": c.ice, "b": c.sky, "B": c.blue }, false);
sprite.fancy_text("X 3", 272, 18, c.white, c.ink, c.ink, 1);
// level name, centred
sprite.fancy_text("1-1 MOSSY STEPS", 160 - sprite.width_of("1-1 MOSSY STEPS", 1) / 2, 7, c.cream, c.ink, c.ink, 1);
