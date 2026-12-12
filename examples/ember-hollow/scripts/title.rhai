// size 320 180
import "kit";
// Title screen: the game's name, the hero at a campfire, and the main menu.
let c = C();
sprite.palette = kit_palette();
sprite.rename_layer(0, "Background");
sprite.landscape(320, 180);

let props = sprite.add_layer("Hero and fire");
sprite.layer = props;
sprite.hero(70, 140, false);
// campfire
sprite.fill_ellipse(88, 150, 10, 10, c.orange);
sprite.fill_ellipse(90, 153, 6, 6, c.gold);
sprite.set(92, 154, c.cream);
sprite.set(93, 148, c.orange);
sprite.line(86, 159, 99, 155, c.bark);
sprite.line(86, 155, 99, 159, c.brown);
// glow on the grass
for x in 76..112 { if x % 2 == 0 { sprite.set(x, 160, c.ochre); } }

let logo = sprite.add_layer("Logo");
sprite.layer = logo;
let name = "EMBER";
let name2 = "HOLLOW";
sprite.fancy_text(name, 160 - sprite.width_of(name, 3) / 2, 18, [c.cream, c.gold], c.ink, c.wine, 3);
sprite.fancy_text(name2, 160 - sprite.width_of(name2, 3) / 2, 44, [c.gold, c.orange], c.ink, c.wine, 3);
sprite.centred_text("A TALE OF THE LAST LANTERN", 160, 72, c.ice, 1);

let menu = sprite.add_layer("Menu");
sprite.layer = menu;
sprite.panel(196, 90, 92, 78);
let items = ["NEW GAME", "CONTINUE", "OPTIONS", "QUIT"];
for i in 0..4 {
    let state = if i == 0 { "hover" } else { "normal" };
    sprite.button(210, 97 + i * 17, 64, 14, items[i], state);
}
sprite.words("V1.0", 4, 171, c.lilac, 1);
sprite.words("PRESS ENTER", 316 - sprite.width_of("PRESS ENTER", 1), 171, c.cream, 1);
sprite.add_slice("menu_panel", 196, 90, 92, 78);
sprite.add_slice("logo", 60, 14, 200, 66);
