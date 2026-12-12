// Shared by every asset script, which starts with `import "kit";`: the
// kit's palette and drawing helpers. Helpers that use `this` are methods:
// call them as sprite.helper(…).

// The kit's 32 colours, by name.
fn C() {
    #{
        ink: colour("#1a1423"), plum: colour("#3b2a4d"), violet: colour("#6b4c8a"), lilac: colour("#a77fc2"),
        navy: colour("#1f2a4a"), blue: colour("#2f5d9a"), sky: colour("#4f9ad6"), ice: colour("#9fd3f0"),
        mist: colour("#e4f4fb"), pine: colour("#1f4a3a"), green: colour("#2f7d3e"), leaf: colour("#5cb545"),
        lime: colour("#a6dd5a"), bark: colour("#4a2c22"), brown: colour("#7a4a2e"), tan: colour("#b9773f"),
        sand: colour("#e0b070"), wine: colour("#6e1f2a"), red: colour("#c33a3a"), orange: colour("#e8743b"),
        gold: colour("#f4c542"), cream: colour("#fbeaa0"), slate: colour("#3d3a4a"), grey: colour("#6d6a7c"),
        silver: colour("#a8a6b6"), white: colour("#f4f1ea"), skin: colour("#f1b98c"), tanskin: colour("#c9835a"),
        pink: colour("#e86a92"), teal: colour("#2fa59a"), ochre: colour("#b8862b"), deep: colour("#0f0b16"),
    }
}

fn kit_palette() {
    let c = C();
    ["deep", "ink", "plum", "violet", "lilac", "navy", "blue", "sky", "ice", "mist", "pine", "green",
     "leaf", "lime", "bark", "brown", "tan", "sand", "wine", "red", "orange", "ochre", "gold", "cream",
     "slate", "grey", "silver", "white", "tanskin", "skin", "pink", "teal"].map(|n| c[n])
}

// Paint a picture given as rows of characters; `keys` maps a character to
// a colour, anything else is left alone. `flip` mirrors it left to right.
fn art(rows, x, y, keys, flip) {
    let w = rows[0].len();
    let j = 0;
    for row in rows {
        if row.len() != w { throw `row ${j} is ${row.len()} wide, not ${w}: ${row}`; }
        this.art_row(row, x, y + j, w, keys, flip);
        j += 1;
    }
}

fn art_row(row, x, y, w, keys, flip) {
    let i = 0;
    for ch in row {
        let k = ch.to_string();
        let px = x + i;
        if flip { px = x + w - 1 - i; }
        if k in keys { this.set(px, y, keys[k]); }
        i += 1;
    }
}

// Width of a line of text in pixels, at a size (Pixel Forge's 5×7 font).
fn width_of(s, size) {
    this.measure(s, #{size: size}).w
}

// Text in the built-in 5×7 font. `fill` is one colour, or [top, bottom]
// for a two-tone gradient (top 4 rows of each letter / the rest).
fn words(s, x, y, fill, size) {
    let o = #{size: size};
    if type_of(fill) != "array" {
        this.text(x, y, s, fill, o);
        return;
    }
    this.text(x, y, s, fill[1], o);
    let w = this.width_of(s, size);
    for yy in y..y + 4 * size {
        for xx in x..x + w {
            if this.get(xx, yy) == fill[1] { this.set(xx, yy, fill[0]); }
        }
    }
}

// Big lettering: a one-pixel outline all round, and a solid extrusion
// below in `shadow`, half the letter size deep (outlined too).
fn fancy_text(s, x, y, fill, outline, shadow, size) {
    let depth = (size + 1) / 2;
    for d in 0..=depth { this.outline_words(s, x, y + d, outline, size); }
    for d in 1..=depth { this.words(s, x, y + d, shadow, size); }
    this.words(s, x, y, fill, size);
}
fn outline_words(s, x, y, col, size) {
    for d in [[-1, 0], [1, 0], [0, -1], [0, 1]] { this.words(s, x + d[0], y + d[1], col, size); }
}

fn centred_text(s, cx, y, fill, size) {
    this.text(cx, y, s, fill, #{size: size, align: "centre"});
}

// A repeatable "random" number 0–999 for a position.
fn hash(x, y, seed) {
    let n = (x * 374761393 + y * 668265263 + seed * 2147483647) % 2147483647;
    n = (n ^ (n >> 13)) * 1274126177;
    ((n ^ (n >> 16)) % 1000 + 1000) % 1000
}

// A raised box: dark outline, light top-left edge, shaded bottom-right.
fn bevel(x, y, w, h, outline, light, base, dark) {
    this.fill_rect(x + 1, y + 1, w - 2, h - 2, base);
    this.line(x + 1, y, x + w - 2, y, outline);
    this.line(x + 1, y + h - 1, x + w - 2, y + h - 1, outline);
    this.line(x, y + 1, x, y + h - 2, outline);
    this.line(x + w - 1, y + 1, x + w - 1, y + h - 2, outline);
    this.line(x + 1, y + 1, x + w - 2, y + 1, light);
    this.line(x + 1, y + 1, x + 1, y + h - 3, light);
    this.line(x + 1, y + h - 2, x + w - 2, y + h - 2, dark);
    this.line(x + w - 2, y + 2, x + w - 2, y + h - 2, dark);
}

// The kit's wooden-framed parchment panel, any size.
fn panel(x, y, w, h) {
    let c = C();
    this.blend_rect(x + 2, y + h, w - 2, 2, rgba(15, 11, 22, 140)); // shadow
    this.blend_rect(x + w, y + 2, 2, h - 2, rgba(15, 11, 22, 140));
    this.bevel(x, y, w, h, c.ink, c.tan, c.brown, c.bark);
    this.bevel(x + 3, y + 3, w - 6, h - 6, c.bark, c.white, c.cream, c.sand);
    for p in [[x + 1, y + 1], [x + w - 2, y + 1], [x + 1, y + h - 2], [x + w - 2, y + h - 2]] {
        this.set(p[0], p[1], c.gold); // brass corner studs
    }
}

// A button in one of three states: "normal", "hover" or "pressed".
fn button(x, y, w, h, label, state) {
    let c = C();
    let d = if state == "pressed" { 1 } else { 0 };
    let face = if state == "hover" { [c.cream, c.gold, c.ochre] } else if state == "pressed" { [c.gold, c.ochre, c.tan] } else { [c.cream, c.sand, c.tan] };
    if d == 0 { this.fill_rect(x + 1, y + h - 1, w - 2, 2, c.bark); } // depth
    this.bevel(x, y + d, w, h - 1, c.ink, face[0], face[1], face[2]);
    let tx = x + w / 2 - this.width_of(label, 1) / 2;
    let ty = y + d + (h - 1) / 2 - 3;
    this.words(label, tx, ty + 1, face[2], 1);
    this.words(label, tx, ty, c.bark, 1);
    if state == "hover" && label != "" { // little pointer arrows
        this.words(">", x - 7, ty, c.gold, 1);
        this.words("<", x + w + 2, ty, c.gold, 1);
    }
}

// --- Scenes -----------------------------------------------------------

// A 4×4 ordered-dither threshold, 0–15.
fn bayer(x, y) {
    [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5][(y % 4) * 4 + x % 4]
}

// A dusk sky: flat colour bands, ordered-dithered into each other across
// the middle of each band.
fn sky(w, h) {
    let c = C();
    let bands = [c.deep, c.navy, c.plum, c.violet, c.pink, c.orange];
    for y in 0..h { this.sky_row(w, y, h, bands); }
}
fn sky_row(w, y, h, bands) {
    let p = y.to_float() / h.to_float() * 5.0;
    let i = min(p.floor().to_int(), 4);
    // 0 for most of the band, ramping to 1 across its last 60%
    let f = ((p - i.to_float() - 0.4) / 0.6).max(0.0).min(1.0);
    let lo = bands[i];
    let hi = bands[i + 1];
    for x in 0..w {
        let col = lo;
        if bayer(x, y).to_float() < f * 16.0 { col = hi; }
        this.set(x, y, col);
    }
}
fn stars(w, h, seed) {
    let c = C();
    for i in 0..60 {
        let x = hash(i, 1, seed) * w / 1000;
        let y = hash(i, 2, seed) * h / 1000;
        let b = if i % 7 == 0 { c.white } else { c.lilac };
        this.set(x, y, b);
        if i % 13 == 0 { this.cross(x, y, c.ice); }
    }
}
fn cross(x, y, col) {
    this.set(x - 1, y, col); this.set(x + 1, y, col); this.set(x, y - 1, col); this.set(x, y + 1, col);
}
// A ridge of hills: height from a few waves, filled down to the bottom.
fn ridge(w, h, base, amp, seed, fill, top) {
    for x in 0..w {
        let f = x.to_float();
        let s = seed.to_float();
        let a = (f / 23.0 + s).sin() * 0.5;
        let b = (f / 9.0 + s * 2.0).sin() * 0.3;
        let d = (f / 4.0 + s * 3.0).sin() * 0.2;
        let y = base + (amp.to_float() * (a + b + d)).to_int();
        this.line(x, y, x, h - 1, fill);
        this.set(x, y, top);
    }
}
fn moon(x, y) {
    let c = C();
    this.fill_ellipse(x, y, 18, 18, c.cream);
    this.fill_ellipse(x + 5, y - 1, 16, 16, c.navy);
}
fn tree(x, y, dark, light) {
    this.fill_rect(x + 3, y + 12, 2, 5, dark);
    this.fill_ellipse(x, y + 4, 8, 10, dark);
    this.fill_ellipse(x + 1, y, 6, 9, dark);
    this.set(x + 2, y + 3, light);
    this.set(x + 1, y + 7, light);
}
// The whole landscape: sky, stars, moon, three ridges, a tree line.
fn landscape(w, h) {
    let c = C();
    this.sky(w, h);
    this.stars(w, h * 2 / 5, 3);
    this.moon(w - 70, 18);
    this.ridge(w, h, h * 3 / 5, 14, 1, c.plum, c.violet);
    this.ridge(w, h, h * 7 / 10, 10, 4, c.navy, c.blue);
    for i in 0..18 { this.tree(i * 19 + hash(i, 9, 1) % 9 - 4, h * 7 / 10 + hash(i, 8, 1) % 8 - 2, c.ink, c.navy); }
    this.ridge(w, h, h * 17 / 20, 5, 7, c.pine, c.green);
}

// The hero's idle pose, for scenes (scripts/hero.rhai has every frame).
fn hero_rows() {
    [
        "................",
        ".....ooooo......",
        "....obbbbbo.....",
        "...obbbbbbbo....",
        "...obbbbbbbbo...",
        "...obBsssssso...",
        "...obBssseseo...",
        "...oBBssssSo....",
        "..orrrrrrrrro...",
        "..oRrrgggggo....",
        ".orRogggggsso...",
        ".oo.oGnyynGo....",
        "....ogggggggo...",
        "....oGGooGGo....",
        "....oddo.oddo...",
        "....oooo.oooo...",
    ]
}
fn hero_keys() {
    let c = C();
    #{ "o": c.ink, "b": c.teal, "B": c.pine, "s": c.skin, "S": c.tanskin, "e": c.ink,
       "r": c.red, "R": c.wine, "g": c.green, "G": c.pine, "n": c.brown, "d": c.bark, "y": c.gold }
}
fn hero(x, y, flip) { this.art(hero_rows(), x, y, hero_keys(), flip); }

// Darken everything already drawn on this layer (for pause screens).
fn dim(w, h) {
    this.blend_rect(0, 0, w, h, rgba(15, 11, 22, 153));
}

// --- Tiles: 16×16, drawn at (tx, ty) ----------------------------------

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
// grass along the top edge: a bright lip, then blades hanging over the
// dirt; `left`/`right` round that corner off and outline the side.
fn grass(tx, ty, left, right) {
    let c = C();
    this.fill_rect(tx, ty, 16, 4, c.leaf);
    this.line(tx, ty, tx + 15, ty, c.lime);
    for x in 0..16 { this.blade(tx + x, ty, 4 + hash(tx + x, 0, 7) % 4); }
    for x in [2, 7, 11, 14] { this.set(tx + x, ty + 1, c.lime); }  // glints
    if left { this.grass_side(tx, ty, 1); }
    if right { this.grass_side(tx + 15, ty, -1); }
}
fn blade(x, ty, d) {
    let c = C();
    this.line(x, ty + 4, x, ty + d, c.leaf);
    this.set(x, ty + d, c.green);
    this.set(x, ty + d + 1, c.pine);
}
fn grass_side(x, ty, dir) {
    let c = C();
    this.line(x, ty + 2, x, ty + 15, c.ink);      // outline down the side
    this.set(x, ty, CLEAR);                        // rounded corner
    this.set(x, ty + 1, c.ink);
    this.set(x + dir, ty, c.ink);
    this.line(x + dir, ty + 1, x + dir, ty + 5, c.green);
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
    // see-through: blended over whatever is behind it
    this.blend_rect(tx, ty, 16, 16, rgba(47, 93, 154, 220));
    if top { this.water_top(tx, ty); }
    for y in [6, 11] { this.blend_rect(tx + (y % 5), ty + y, 4, 1, rgba(159, 211, 240, 200)); }
}
fn water_top(tx, ty) {
    let c = C();
    this.blend_rect(tx, ty, 16, 3, rgba(79, 154, 214, 230));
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


// --- Sprites ------------------------------------------------------------

// The slime, in a 16×16 box at (x, y): w×h, sitting on the box's floor.
fn blob(bx, by, w, h, body, light, dark, outline, eye) {
    let x = bx + 8 - w / 2;
    let y = by + 15 - h;
    this.fill_ellipse(x, y, w, h + 2, outline);       // flat-bottomed: the floor cuts it
    this.fill_ellipse(x + 1, y + 1, w - 2, h, body);
    this.line(x + 2, by + 14, x + w - 3, by + 14, dark);           // shade along the bottom
    this.line(x + w - 2, y + h / 2, x + w - 2, by + 14, dark); // and the far side
    this.fill_rect(x + 2, y + 2, 2, 1, light);        // shine
    this.set(x + 2, y + 3, light);
    this.line(x + 1, by + 15, x + w - 2, by + 15, outline);      // sits on the floor
    let ey = y + h / 2 - 1;
    this.fill_rect(bx + 5, ey, 1, 2, eye);
    this.fill_rect(bx + 10, ey, 1, 2, eye);
}


// Dirt with an outlined side or bottom: the edges of floating ground.
fn dirt_edge(tx, ty, seed, side) {
    let c = C();
    this.dirt(tx, ty, seed);
    if side == "left" { this.line(tx, ty, tx, ty + 15, c.ink); this.line(tx + 1, ty, tx + 1, ty + 15, c.bark); }
    if side == "right" { this.line(tx + 15, ty, tx + 15, ty + 15, c.ink); this.line(tx + 14, ty, tx + 14, ty + 15, c.bark); }
    if side == "bottom" { this.line(tx, ty + 15, tx + 15, ty + 15, c.ink); this.line(tx, ty + 14, tx + 15, ty + 14, c.bark); }
}
fn moss_stone(tx, ty) {
    let c = C();
    this.stone(tx, ty);
    this.fill_rect(tx, ty, 16, 2, c.leaf);
    this.line(tx, ty, tx + 15, ty, c.lime);
    for x in 0..16 { this.line(tx + x, ty + 2, tx + x, ty + 1 + hash(tx + x, 3, 2) % 4, c.green); }
}
fn crate_tile(tx, ty) {
    let c = C();
    this.bevel(tx + 1, ty + 1, 14, 15, c.ink, c.sand, c.tan, c.brown);
    this.rect(tx + 3, ty + 3, 10, 11, c.brown);
    this.line(tx + 3, ty + 3, tx + 12, ty + 13, c.brown);
    this.line(tx + 4, ty + 3, tx + 12, ty + 12, c.sand);
    for p in [[3, 3], [12, 3], [3, 13], [12, 13]] { this.set(tx + p[0], ty + p[1], c.silver); } // nails
}
fn bush(tx, ty) {
    let c = C();
    this.fill_ellipse(tx, ty + 6, 9, 10, c.ink);
    this.fill_ellipse(tx + 6, ty + 4, 10, 12, c.ink);
    this.fill_ellipse(tx + 1, ty + 7, 7, 8, c.green);
    this.fill_ellipse(tx + 7, ty + 5, 8, 10, c.green);
    this.fill_ellipse(tx + 8, ty + 6, 5, 5, c.leaf);
    this.fill_ellipse(tx + 2, ty + 8, 4, 4, c.leaf);
    this.set(tx + 10, ty + 7, c.lime);
    this.set(tx + 3, ty + 9, c.lime);
    this.line(tx + 1, ty + 15, tx + 14, ty + 15, c.pine);
}
fn mushroom(tx, ty) {
    let c = C();
    this.fill_rect(tx + 6, ty + 10, 4, 6, c.ink);
    this.fill_rect(tx + 7, ty + 10, 2, 5, c.cream);
    this.fill_ellipse(tx + 2, ty + 3, 12, 9, c.ink);
    this.fill_ellipse(tx + 3, ty + 4, 10, 7, c.red);
    this.line(tx + 4, ty + 9, tx + 11, ty + 9, c.wine);
    for p in [[5, 5], [9, 6], [7, 4]] { this.set(tx + p[0], ty + p[1], c.white); }
    this.set(tx + 10, ty + 5, c.pink);
}
fn lantern_post(tx, ty) {
    let c = C();
    this.fill_rect(tx + 7, ty + 6, 2, 10, c.brown);
    this.line(tx + 6, ty + 6, tx + 6, ty + 15, c.ink);
    this.line(tx + 9, ty + 6, tx + 9, ty + 15, c.ink);
    this.line(tx + 5, ty + 15, tx + 10, ty + 15, c.ink);
    this.lantern(tx + 3, ty, true);
}
fn sign(tx, ty) {
    let c = C();
    this.fill_rect(tx + 7, ty + 9, 2, 7, c.brown);
    this.line(tx + 6, ty + 9, tx + 6, ty + 15, c.ink);
    this.line(tx + 9, ty + 9, tx + 9, ty + 15, c.ink);
    this.bevel(tx + 1, ty + 2, 13, 8, c.ink, c.sand, c.tan, c.brown);
    this.art(["o.....", "ooooo.", "oooooo", "ooooo.", "o....."], tx + 4, ty + 3, #{"o": c.bark}, false); // →
    this.set(tx + 4, ty + 3, c.tan); this.set(tx + 4, ty + 7, c.tan);
}

// One tile by name, as in tiles.rhai's slices.
fn tile(name, tx, ty) {
    let seed = tx * 7 + ty * 13;
    switch name {
        "grass_left" => { this.dirt(tx, ty, seed); this.grass(tx, ty, true, false); }
        "grass" => { this.dirt(tx, ty, seed); this.grass(tx, ty, false, false); }
        "grass_right" => { this.dirt(tx, ty, seed); this.grass(tx, ty, false, true); }
        "dirt" => this.dirt(tx, ty, seed),
        "dirt_deep" => this.deep_dirt(tx, ty, seed),
        "dirt_left" => this.dirt_edge(tx, ty, seed, "left"),
        "dirt_right" => this.dirt_edge(tx, ty, seed, "right"),
        "dirt_bottom" => this.dirt_edge(tx, ty, seed, "bottom"),
        "stone" => this.stone(tx, ty),
        "moss_stone" => this.moss_stone(tx, ty),
        "brick" => this.brick(tx, ty),
        "plank" => this.plank(tx, ty),
        "spikes" => this.spikes(tx, ty),
        "ladder" => this.ladder(tx, ty),
        "water_top" => this.water(tx, ty, true),
        "water" => this.water(tx, ty, false),
        "flowers" => this.flowers(tx, ty),
        "bush" => this.bush(tx, ty),
        "mushroom" => this.mushroom(tx, ty),
        "crate" => this.crate_tile(tx, ty),
        "chest" => this.chest(tx, ty),
        "torch" => this.torch(tx, ty),
        "lantern_post" => this.lantern_post(tx, ty),
        "sign" => this.sign(tx, ty),
        _ => throw `no tile called ${name}`
    }
}

// The tile names, in the tileset's order (8 to a row).
fn tile_names() {
    ["grass_left", "grass", "grass_right", "dirt", "dirt_deep", "stone", "brick", "plank",
     "dirt_left", "dirt_right", "dirt_bottom", "moss_stone", "spikes", "ladder", "water_top", "water",
     "flowers", "bush", "mushroom", "crate", "chest", "torch", "lantern_post", "sign"]
}

// Paint a level from rows of characters, one tile each; `keys` maps a
// character to a tile name (anything else is left empty).
fn level(rows, x, y, keys) {
    let j = 0;
    for row in rows {
        this.level_row(row, x, y + j * 16, keys);
        j += 1;
    }
}
fn level_row(row, x, y, keys) {
    let i = 0;
    for ch in row {
        let k = ch.to_string();
        if k in keys { this.tile(keys[k], x + i * 16, y); }
        i += 1;
    }
}

// The coin, in a 12×12 box: frame 0 face on, 1 and 3 turning, 2 edge on.
fn coin(x0, y0, frame) {
    let c = C();
    let w = [10, 6, 2, 6][frame % 4];
    let x = x0 + 6 - w / 2;
    if w == 2 {
        this.fill_rect(x0 + 5, y0 + 1, 2, 10, c.ink);
        this.line(x0 + 5, y0 + 2, x0 + 5, y0 + 9, c.gold);
        this.line(x0 + 6, y0 + 2, x0 + 6, y0 + 9, c.ochre);
        return;
    }
    this.fill_ellipse(x, y0 + 1, w, 10, c.ink);
    this.fill_ellipse(x + 1, y0 + 2, w - 2, 8, c.ochre);
    this.fill_ellipse(x + 1, y0 + 2, w - 3, 7, c.gold);
    this.line(x + 2, y0 + 3, x + 2, y0 + 5, c.cream);
    if w >= 10 { // the stamped mark
        this.line(x0 + 6, y0 + 4, x0 + 6, y0 + 7, c.ochre);
        this.set(x0 + 5, y0 + 4, c.ochre);
    }
}

// A soft round glow of `col` (see-through) over what's drawn, centred
// at (cx, cy): three rings, brighter towards the middle.
fn glow(cx, cy, r, col) {
    for k in [r, r * 2 / 3, r / 3] { this.glow_ring(cx, cy, k, col); }
}
fn glow_ring(cx, cy, r, col) {
    for y in -r..=r { this.glow_row(cx, cy + y, (((r * r - y * y).to_float()).sqrt()).to_int(), col); }
}
fn glow_row(cx, y, half, col) {
    for x in -half..=half { this.blend(cx + x, y, col); }
}

// The lantern, 10×12 at (x, y): lit or out. `size` > 1 draws it bigger.
fn lantern(x, y, lit) { this.lantern_at(x, y, lit, 1); }
fn lantern_at(x, y, lit, size) {
    let c = C();
    let glass = if lit { c.gold } else { c.slate };
    let core = if lit { c.cream } else { c.grey };
    let keys = #{ "o": c.ink, "Y": c.ochre, "g": glass, "c": core, "X": c.ochre };
    if !lit { keys["Y"] = c.grey; keys["X"] = c.slate; }
    this.art_big([
        "...oooo...",
        "...o..o...",
        "..oooooo..",
        ".oYYYYYYo.",
        ".ogggggXo.",
        ".oggcgggo.",
        ".ogcccgXo.",
        ".oggcggXo.",
        ".ogggggXo.",
        ".oYYYYYYo.",
        "..oooooo..",
        "..........",
    ], x, y, keys, size);
}

// `art`, each character `size` pixels square.
fn art_big(rows, x, y, keys, size) {
    let j = 0;
    for row in rows {
        this.art_big_row(row, x, y + j * size, keys, size);
        j += 1;
    }
}
fn art_big_row(row, x, y, keys, size) {
    let i = 0;
    for ch in row {
        let k = ch.to_string();
        if k in keys { this.fill_rect(x + i * size, y, size, size, keys[k]); }
        i += 1;
    }
}

// The bat, 16×16 at (x, y): frame 0 wings up, 1 wings down.
fn bat(x, y, frame) {
    let c = C();
    let keys = #{ "o": c.ink, "p": c.violet, "P": c.plum, "l": c.lilac, "e": c.gold, "w": c.white };
    if frame % 2 == 0 { this.art(bat_up(), x, y + 2, keys, false); } else { this.art(bat_down(), x, y + 1, keys, false); }
}
fn bat_up() {
    [
    "................",
    ".oo..........oo.",
    ".oPo........oPo.",
    ".oPPo.o..o.oPPo.",
    "..oPPopppopPPo..",
    "..oPPplepelPPo..",
    "...oPppppppPo...",
    "...oopppppppoo..",
    ".....opwpwpo....",
    "......opppo.....",
    ".......ooo......",
    "................",
    "................",
    "................",
    "................",
    "................",
]
}
fn bat_down() {
    [
    "................",
    "................",
    "................",
    "......o..o......",
    ".....opppop.....",
    ".....plepel.....",
    "..ooopppppppooo.",
    ".oPPPpppppppPPPo",
    "oPPPPopwpwpoPPPo",
    "oPPo..opppo..oPo",
    "oPo....ooo....oo",
    "oo..............",
    "................",
    "................",
    "................",
    "................",
]
}

// A campfire: logs 14 wide at (x, y), flames that change with `frame`
// (0–3), sparks rising, and its glow.
fn campfire(x, y, frame) {
    let c = C();
    let f = frame % 4;
    let tall = [10, 12, 9, 11][f];
    let lean = [0, 1, 0, -1][f];
    this.glow(x + 7, y + 6, 14 + f % 2, rgba(232, 116, 59, 26));
    this.fill_ellipse(x + 2 + lean, y + 10 - tall, 10, tall + 2, c.orange);
    this.fill_ellipse(x + 4 + lean, y + 13 - tall * 2 / 3, 6, tall * 2 / 3, c.gold);
    this.fill_rect(x + 6 + lean, y + 9 - tall / 3, 2, tall / 3, c.cream);
    // sparks
    for i in 0..3 {
        let k = (f + i * 2) % 6;
        this.set(x + 3 + i * 4 + (k % 2), y - 2 - k * 3, if k < 3 { c.gold } else { c.orange });
    }
    // logs, crossed
    this.line(x, y + 13, x + 13, y + 9, c.bark);
    this.line(x, y + 12, x + 13, y + 8, c.brown);
    this.line(x, y + 9, x + 13, y + 13, c.bark);
    this.line(x, y + 8, x + 13, y + 12, c.tan);
}

// "Mossy Steps", the level the in-game screens show: sky, tiles and the
// lantern post's glow…
fn mossy_level() {
    let keys = #{
        "g": "grass", "L": "grass_left", "R": "grass_right", "d": "dirt", "D": "dirt_deep",
        "[": "dirt_left", "]": "dirt_right", "~": "water_top", "w": "water", "p": "plank",
        "f": "flowers", "b": "bush", "m": "mushroom", "x": "chest", "l": "lantern_post",
        "t": "sign", "c": "crate",
    };
    this.landscape(320, 180);
    this.level([
        "....................",
        "....................",
        "....................",
        "....................",
        "....................",
        "........ppp.........",
        "..............b.m.x.",
        ".ft.l.......Lggggggg",
        "ggggggR.....[ddddddd",
        "dddddd]~~~~~[ddddddd",
        "DDDDDD]wwwww[DDDDDDD",
        "DDDDDD]wwwww[DDDDDDD",
    ], 0, -12, keys);
    this.glow(72, 106, 16, rgba(244, 197, 66, 22));
}
// …and who's in it: the hero, a slime, a bat and a coin arc.
fn mossy_actors(frame) {
    let c = C();
    this.hero(92, 100, false);
    this.blob(236, 84, 12, 10, c.leaf, c.lime, c.green, c.ink, c.ink);
    this.bat(262, 30, frame);
    for i in 0..5 { this.coin(122 + i * 15, [62, 52, 48, 52, 62][i], (i + frame) % 4); }
}

// --- For the Godot game ---------------------------------------------------

// A ridge that repeats every `w` pixels (whole waves only), so it tiles.
fn ridge_loop(w, h, base, amp, seed, fill, top) {
    let tau = 6.283185307;
    for x in 0..w {
        let f = x.to_float() / w.to_float() * tau;
        let s = seed.to_float();
        let a = (f * 2.0 + s).sin() * 0.5;
        let b = (f * 5.0 + s * 2.0).sin() * 0.3;
        let d = (f * 11.0 + s * 3.0).sin() * 0.2;
        let y = base + (amp.to_float() * (a + b + d)).to_int();
        this.line(x, y, x, h - 1, fill);
        this.set(x, y, top);
    }
}
