// size 320 180
import "kit";
// Title screen: the game's name, the hero at a campfire, and the main
// menu. Four frames: the fire flickers, stars twinkle, the hero breathes.
let c = C();
sprite.palette = kit_palette();
sprite.rename_layer(0, "Background");
sprite.landscape(320, 180);

let logo = sprite.add_layer("Logo");
sprite.layer = logo;
let name = "GLOAMWICK";
sprite.fancy_text(name, 160 - sprite.width_of(name, 4) / 2, 22, [c.cream, c.gold], c.ink, c.wine, 4);
sprite.centred_text("A TALE OF THE LAST LANTERN", 160, 64, c.ice, 1);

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

// the animated parts, on their own layer, frame by frame
let still = sprite.layers;             // background, logo and menu
let live = sprite.add_layer("Hero, fire and stars");
let twinkle = [];
for i in 0..60 {
    let x = hash(i, 1, 3) * 320 / 1000;
    let y = hash(i, 2, 3) * 72 / 1000;
    let on_logo = x > 48 && x < 272 && y > 14;   // keep clear of the lettering
    if i % 13 != 0 && i % 7 != 0 && !on_logo && twinkle.len() < 8 { twinkle.push([x, y]); }
}
for f in 0..4 {
    if f > 0 {
        sprite.add_frame();
        for l in 0..still { sprite.copy_cel(0, l, f, l); }
    }
    sprite.frame = f;
    sprite.layer = live;
    sprite.campfire(86, 146, f);
    // the hero sits a pixel lower on the out-breath
    sprite.hero(66, 140 + f / 2, false);
    for i in 0..twinkle.len() {
        if (i + f) % 4 == 0 { sprite.cross(twinkle[i][0], twinkle[i][1], c.ice); }
    }
    sprite.set_duration(f, 160);
}
sprite.add_tag("loop", 0, 3);
