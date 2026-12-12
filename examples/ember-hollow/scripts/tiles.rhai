// size 128 32
import "kit";
// A 16×16 tileset for a grassy cave platformer, one slice per tile.
let c = C();
sprite.palette = kit_palette();
sprite.rename_layer(0, "Tiles");

// dirt with speckles, as every ground tile's base
fn dirt(tx, ty, seed) {
    let c = C();
    this.fill_rect(tx, ty, 16, 16, c.brown);
    for y in 0..16 { this.dirt_row(tx, ty, y, seed); }
}
fn dirt_row(tx, ty, y, seed) {
    let c = C();
    for x in 0..16 {
        let n = hash(x, y, seed);
        if n < 70 { this.set(tx + x, ty + y, c.bark); }
        if n > 960 { this.set(tx + x, ty + y, c.tan); }
    }
}
fn deep_dirt(tx, ty, seed) {
    let c = C();
    this.fill_rect(tx, ty, 16, 16, c.bark);
    for y in 0..16 { this.deep_row(tx, ty, y, seed); }
}
fn deep_row(tx, ty, y, seed) {
    let c = C();
    for x in 0..16 {
        let n = hash(x, y, seed);
        if n < 60 { this.set(tx + x, ty + y, c.ink); }
        if n > 950 { this.set(tx + x, ty + y, c.brown); }
    }
}
// grass along the top edge, with tufts hanging down
fn grass(tx, ty, left, right) {
    let c = C();
    this.fill_rect(tx, ty, 16, 4, c.leaf);
    this.line(tx, ty, tx + 15, ty, c.lime);
    for x in 0..16 {
        let d = 4 + hash(x, 0, 7) % 3;
        this.line(tx + x, ty + 3, tx + x, ty + d, c.green);
        this.set(tx + x, ty + d, c.pine);
    }
    if left { this.line(tx, ty, tx, ty + 15, c.ink); this.set(tx, ty, c.deep); }
    if right { this.line(tx + 15, ty, tx + 15, ty + 15, c.ink); }
}
fn stone(tx, ty) {
    let c = C();
    this.fill_rect(tx, ty, 16, 16, c.slate);
    let blocks = [[0, 0, 9, 7], [9, 0, 7, 7], [0, 7, 5, 9], [5, 7, 11, 9]];
    for b in blocks { this.bevel(tx + b[0], ty + b[1], b[2], b[3], c.ink, c.silver, c.grey, c.slate); }
}
fn brick(tx, ty) {
    let c = C();
    this.fill_rect(tx, ty, 16, 16, c.ink);
    for row in 0..4 {
        let off = if row % 2 == 0 { 0 } else { -4 };
        for b in 0..3 { this.brick_one(tx, ty, off + b * 8, row * 4); }
    }
}
fn brick_one(tx, ty, x, y) {
    let c = C();
    let x0 = max(x, 0);
    let x1 = min(x + 7, 16);
    if x1 - x0 >= 2 {
        this.fill_rect(tx + x0, ty + y, x1 - x0, 3, c.red);
        this.line(tx + x0, ty + y, tx + x1 - 1, ty + y, c.orange);
        this.line(tx + x0, ty + y + 2, tx + x1 - 1, ty + y + 2, c.wine);
    }
}
fn plank(tx, ty) {
    let c = C();
    this.bevel(tx, ty, 16, 6, c.ink, c.sand, c.tan, c.brown);
    this.set(tx + 3, ty + 2, c.bark);
    this.set(tx + 12, ty + 2, c.bark);
    this.line(tx + 2, ty + 6, tx + 2, ty + 9, c.bark);   // brackets
    this.line(tx + 13, ty + 6, tx + 13, ty + 9, c.bark);
}
fn spikes(tx, ty) {
    let c = C();
    for i in 0..4 {
        let x = tx + i * 4;
        this.line(x, ty + 15, x + 1, ty + 9, c.ink);
        this.line(x + 2, ty + 9, x + 3, ty + 15, c.ink);
        this.line(x + 1, ty + 10, x + 1, ty + 14, c.silver);
        this.line(x + 2, ty + 10, x + 2, ty + 14, c.grey);
        this.set(x + 1, ty + 9, c.white);
    }
    this.line(tx, ty + 15, tx + 15, ty + 15, c.slate);
}
fn ladder(tx, ty) {
    let c = C();
    this.fill_rect(tx + 2, ty, 2, 16, c.tan);
    this.fill_rect(tx + 12, ty, 2, 16, c.tan);
    this.line(tx + 1, ty, tx + 1, ty + 15, c.ink);
    this.line(tx + 14, ty, tx + 14, ty + 15, c.ink);
    for y in [2, 7, 12] {
        this.fill_rect(tx + 4, ty + y, 8, 2, c.sand);
        this.line(tx + 4, ty + y + 2, tx + 11, ty + y + 2, c.bark);
    }
}
fn water(tx, ty, top) {
    let c = C();
    this.fill_rect(tx, ty, 16, 16, rgba(47, 93, 154, 220));
    if top { this.water_top(tx, ty); }
    for y in [6, 11] { this.line(tx + (y % 5), ty + y, tx + (y % 5) + 3, ty + y, rgba(159, 211, 240, 200)); }
}
fn water_top(tx, ty) {
    let c = C();
    this.fill_rect(tx, ty, 16, 3, rgba(79, 154, 214, 230));
    for x in [0, 6, 7, 8, 14, 15] { this.set(tx + x, ty, c.mist); }
}
fn flowers(tx, ty) {
    let c = C();
    let spots = [[2, 11, "pink"], [7, 9, "gold"], [12, 12, "white"], [10, 8, "pink"]];
    for s in spots {
        this.line(tx + s[0], ty + s[1] + 1, tx + s[0], ty + 15, c.green);
        this.set(tx + s[0], ty + s[1], c[s[2]]);
        this.set(tx + s[0] - 1, ty + s[1], c.ink);
        this.set(tx + s[0] + 1, ty + s[1], c.ink);
    }
    for x in [1, 4, 5, 9, 13, 14] { this.line(tx + x, ty + 13, tx + x, ty + 15, c.leaf); }
}
fn chest(tx, ty) {
    let c = C();
    this.bevel(tx + 1, ty + 4, 14, 12, c.ink, c.tan, c.brown, c.bark);
    this.line(tx + 2, ty + 9, tx + 13, ty + 9, c.ink);
    this.fill_rect(tx + 7, ty + 8, 2, 3, c.gold);
    this.set(tx + 7, ty + 10, c.ochre);
    this.line(tx + 4, ty + 5, tx + 4, ty + 14, c.ochre);
    this.line(tx + 11, ty + 5, tx + 11, ty + 14, c.ochre);
}
fn torch(tx, ty) {
    let c = C();
    this.fill_rect(tx + 7, ty + 7, 2, 8, c.brown);
    this.line(tx + 6, ty + 7, tx + 6, ty + 14, c.ink);
    this.line(tx + 9, ty + 7, tx + 9, ty + 14, c.ink);
    this.fill_ellipse(tx + 5, ty + 1, 6, 7, c.orange);
    this.fill_ellipse(tx + 6, ty + 3, 4, 4, c.gold);
    this.set(tx + 7, ty + 4, c.cream);
    this.set(tx + 8, ty + 0, c.orange);
}

let names = [];
// row 0: grass left / middle / right, dirt, deep dirt, stone, brick, plank
sprite.dirt(0, 0, 1);   sprite.grass(0, 0, true, false);
sprite.dirt(16, 0, 2);  sprite.grass(16, 0, false, false);
sprite.dirt(32, 0, 3);  sprite.grass(32, 0, false, true);
sprite.dirt(48, 0, 4);
sprite.deep_dirt(64, 0, 5);
sprite.stone(80, 0);
sprite.brick(96, 0);
sprite.plank(112, 0);
// row 1: spikes, ladder, water top, water, flowers, chest, torch, sign
sprite.spikes(0, 16);
sprite.ladder(16, 16);
sprite.water(32, 16, true);
sprite.water(48, 16, false);
sprite.flowers(64, 16);
sprite.chest(80, 16);
sprite.torch(96, 16);
sprite.bevel(114, 18, 12, 8, c.ink, c.sand, c.tan, c.brown);  // sign
sprite.line(117, 21, 122, 21, c.bark);
sprite.line(117, 23, 121, 23, c.bark);
sprite.fill_rect(119, 26, 2, 6, c.brown);
sprite.line(118, 26, 118, 31, c.ink);
sprite.line(121, 26, 121, 31, c.ink);
let tile_names = [
    "grass_left", "grass", "grass_right", "dirt", "dirt_deep", "stone", "brick", "plank",
    "spikes", "ladder", "water_top", "water", "flowers", "chest", "torch", "sign",
];
for i in 0..16 { sprite.add_slice(tile_names[i], (i % 8) * 16, (i / 8) * 16, 16, 16); }
