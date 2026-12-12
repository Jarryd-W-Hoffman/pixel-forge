// size 320 180
import "kit";
// In-game: a level built from the tileset, with the hero, a slime, a bat
// and coins, and the HUD on its own layer (hide "Level" to export just
// the HUD).
let c = C();
sprite.palette = kit_palette();
sprite.rename_layer(0, "Level");
sprite.mossy_level();
let actors = sprite.add_layer("Characters");
sprite.layer = actors;
sprite.mossy_actors(0);

let hud = sprite.add_layer("HUD");
sprite.layer = hud;
// dark plates, so the HUD reads over anything
sprite.bevel(2, 2, 58, 27, c.ink, c.slate, c.deep, c.deep);
sprite.bevel(254, 2, 64, 27, c.ink, c.slate, c.deep, c.deep);
// hearts: full, full, half, empty
let heart = [".oo.oo.", "orroRro", "orwrrRo", "orrrrRo", ".orrRo.", "..oRo..", "...o..."];
let half = [".oo.oo.", "orroGgo", "orwrggo", "orrrggo", ".orrgo.", "..ogo..", "...o..."];
let empty = [".oo.oo.", "oggoggo", "ogggggo", "ogggggo", ".ogggo.", "..ogo..", "...o..."];
let k = #{ "o": c.ink, "r": c.red, "R": c.wine, "w": c.white, "g": c.slate, "G": c.grey };
let hs = [heart, heart, half, empty];
for i in 0..4 { sprite.art(hs[i], 7 + i * 9, 6, k, false); }
// lantern oil: the lantern and a gold bar
sprite.lantern(5, 15, true);
sprite.bevel(16, 18, 40, 7, c.ink, c.grey, c.slate, c.deep);
sprite.fill_rect(18, 20, 26, 3, c.gold);
sprite.line(18, 20, 43, 20, c.cream);
sprite.line(18, 22, 43, 22, c.ochre);
// coins and gems
sprite.coin(259, 4, 0);
sprite.fancy_text("X 128", 274, 6, c.white, c.ink, c.ink, 1);
sprite.art([".ooo.", "oibBo", "ooooo", ".obo.", "..o.."], 262, 18, #{ "o": c.ink, "i": c.ice, "b": c.sky, "B": c.blue }, false);
sprite.fancy_text("X 3", 274, 18, c.white, c.ink, c.ink, 1);
// the level's name
sprite.fancy_text("1-1 MOSSY STEPS", 160 - sprite.width_of("1-1 MOSSY STEPS", 1) / 2, 7, c.cream, c.ink, c.ink, 1);
