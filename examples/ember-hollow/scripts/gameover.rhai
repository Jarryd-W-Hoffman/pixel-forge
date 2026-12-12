// size 320 180
import "kit";
// Game over: the lantern's out.
let c = C();
sprite.palette = kit_palette();
sprite.rename_layer(0, "Background");
sprite.fill(c.deep);
for i in 0..40 { sprite.set(hash(i, 1, 11) * 320 / 1000, hash(i, 2, 11) * 180 / 1000, c.plum); }
let ui = sprite.add_layer("Game over");
sprite.layer = ui;
sprite.fancy_text("GAME OVER", 160 - sprite.width_of("GAME OVER", 3) / 2, 40, [c.red, c.wine], c.ink, c.plum, 3);
sprite.centred_text("THE LANTERN FLICKERS OUT...", 160, 74, c.lilac, 1);
// stats
sprite.panel(100, 88, 120, 46);
sprite.words("COINS", 112, 96, c.bark, 1);
sprite.words("128", 208 - sprite.width_of("128", 1), 96, c.brown, 1);
sprite.words("TIME", 112, 107, c.bark, 1);
sprite.words("12:48", 208 - sprite.width_of("12:48", 1), 107, c.brown, 1);
sprite.words("DEPTH", 112, 118, c.bark, 1);
sprite.words("3-2", 208 - sprite.width_of("3-2", 1), 118, c.brown, 1);
sprite.button(92, 146, 64, 14, "RETRY", "hover");
sprite.button(164, 146, 64, 14, "TITLE", "normal");
