// size 320 180
import "kit";
// Pause menu over a dimmed level.
let c = C();
sprite.palette = kit_palette();
sprite.rename_layer(0, "Level (dimmed)");
sprite.mossy_level();
sprite.mossy_actors(0);
sprite.dim(320, 180);

let ui = sprite.add_layer("Pause menu");
sprite.layer = ui;
sprite.panel(98, 34, 124, 112);
sprite.fancy_text("PAUSED", 160 - sprite.width_of("PAUSED", 2) / 2, 44, [c.gold, c.orange], c.ink, c.wine, 2);
let items = ["RESUME", "OPTIONS", "CONTROLS", "QUIT TO TITLE"];
let w = 84;
for i in 0..4 {
    let state = if i == 0 { "hover" } else { "normal" };
    sprite.button(118, 66 + i * 18, w, 14, items[i], state);
}
sprite.add_slice("pause_panel", 98, 34, 124, 112);
