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

// Text with a 1-pixel outline all round and a drop shadow below.
fn fancy_text(s, x, y, fill, outline, shadow, scale) {
    this.words(s, x, y + scale, shadow, scale);
    this.words(s, x + 1, y + scale + 1, shadow, scale);
    for d in [[-1, 0], [1, 0], [0, -1], [0, 1], [-1, -1], [1, -1], [-1, 1], [1, 1]] {
        this.words(s, x + d[0], y + d[1], outline, scale);
    }
    this.words(s, x, y, fill, scale);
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

// A dusk sky: colour bands blended with a 2×2 checker where they meet.
fn sky(w, h) {
    let c = C();
    let bands = [c.deep, c.navy, c.plum, c.violet, c.pink, c.orange];
    let band = h / 5;
    for y in 0..h { this.sky_row(w, y, band, bands); }
}
fn sky_row(w, y, band, bands) {
    let i = min(y / band, bands.len() - 2);
    let t = y - i * band;
    let lo = bands[i];
    let hi = bands[i + 1];
    for x in 0..w {
        let c = lo;
        if t > band - 4 && (x + y) % 2 == 0 { c = hi; }
        if t > band - 2 { c = hi; }
        if t > band - 2 && (x + y) % 2 == 0 { c = lo; }
        this.set(x, y, c);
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
