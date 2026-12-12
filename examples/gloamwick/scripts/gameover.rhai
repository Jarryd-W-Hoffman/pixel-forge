// size 320 180
import "kit";
// Game over: the lantern gutters out. A big unlit lantern trailing smoke,
// a vignette, the run's stats and two buttons.
let c = C();
sprite.palette = kit_palette();
sprite.rename_layer(0, "Background");
sprite.fill(c.deep);
for i in 0..40 { sprite.set(hash(i, 1, 11) * 320 / 1000, hash(i, 2, 11) * 180 / 1000, c.plum); }
// vignette: darker towards the edges
for k in 0..6 {
    let a = 30 + k * 6;
    sprite.blend_rect(0, 0, 320, 6 - k, rgba(0, 0, 0, a));
    sprite.blend_rect(0, 174 + k, 320, 6 - k, rgba(0, 0, 0, a));
}

let art = sprite.add_layer("Lantern");
sprite.layer = art;
// a last ember of light under the lantern, then the lantern itself, out
sprite.glow(160, 66, 20, rgba(110, 31, 42, 30));
sprite.lantern_at(145, 34, false, 3);
// smoke curling up from the wick
let smoke = [[160, 30], [161, 27], [159, 24], [157, 21], [158, 18], [160, 15], [162, 12], [161, 9]];
for i in 0..smoke.len() {
    let p = smoke[i];
    let col = if i < 3 { c.grey } else if i < 6 { c.slate } else { c.plum };
    sprite.fill_rect(p[0], p[1], 2, 2, col);
}

let ui = sprite.add_layer("Game over");
sprite.layer = ui;
sprite.fancy_text("GAME OVER", 160 - sprite.width_of("GAME OVER", 3) / 2, 76, [c.red, c.wine], c.ink, c.plum, 3);
sprite.centred_text("THE LANTERN FLICKERS OUT...", 160, 106, c.lilac, 1);
sprite.panel(100, 116, 120, 34);
sprite.words("COINS", 110, 122, c.bark, 1);
sprite.words("128", 210 - sprite.width_of("128", 1), 122, c.brown, 1);
sprite.words("DEPTH", 110, 133, c.bark, 1);
sprite.words("1-1", 210 - sprite.width_of("1-1", 1), 133, c.brown, 1);
sprite.button(92, 158, 64, 14, "RETRY", "hover");
sprite.button(164, 158, 64, 14, "TITLE", "normal");
