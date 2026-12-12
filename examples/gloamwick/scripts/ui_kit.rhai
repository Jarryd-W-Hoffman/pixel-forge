// size 208 84
import "kit";
// Reusable UI pieces, each a slice: a 9-slice panel (corners 6 px), blank
// buttons in three states, a checkbox, a slider, a cursor, a dialogue box.
let c = C();
sprite.palette = kit_palette();
sprite.rename_layer(0, "UI");
// 9-slice panel: 24×24, stretch the middle 12×12
sprite.panel(0, 0, 24, 24);
sprite.add_slice("panel_9slice", 0, 0, 24, 24);
// blank buttons (put the label on in the game), 48×14
let states = ["normal", "hover", "pressed"];
for i in 0..3 {
    sprite.button(32, i * 16, 48, 14, "", states[i]);
    sprite.add_slice(`button_${states[i]}`, 32, i * 16, 48, 15);
}
// checkbox off / on
sprite.bevel(88, 0, 9, 9, c.ink, c.white, c.cream, c.sand);
sprite.bevel(100, 0, 9, 9, c.ink, c.white, c.cream, c.sand);
sprite.line(102, 4, 103, 6, c.green);
sprite.line(103, 6, 106, 2, c.green);
sprite.line(102, 5, 103, 7, c.pine);
sprite.line(104, 6, 106, 3, c.pine);
sprite.add_slice("checkbox_off", 88, 0, 9, 9);
sprite.add_slice("checkbox_on", 100, 0, 9, 9);
// slider track (empty, full) and knob
sprite.fill_rect(88, 14, 32, 4, c.ink);
sprite.fill_rect(89, 15, 30, 2, c.sand);
sprite.fill_rect(88, 20, 32, 4, c.ink);
sprite.fill_rect(89, 21, 30, 2, c.orange);
sprite.line(89, 21, 118, 21, c.gold);
sprite.bevel(124, 14, 6, 8, c.ink, c.white, c.silver, c.grey);
sprite.add_slice("slider_empty", 88, 14, 32, 4);
sprite.add_slice("slider_full", 88, 20, 32, 4);
sprite.add_slice("slider_knob", 124, 14, 6, 8);
// mouse cursor (hot spot: top-left) and a selection arrow
let k = #{ "o": c.ink, "w": c.white, "s": c.silver, "y": c.gold, "Y": c.ochre };
sprite.art([
    "o.......",
    "oo......",
    "owo.....",
    "owwo....",
    "owwwo...",
    "owwwwo..",
    "owwwwwo.",
    "owwwsooo",
    "owsoso..",
    "oso.oso.",
    "oo..oso.",
    "......o.",
], 136, 0, k, false);
sprite.add_slice("cursor", 136, 0, 8, 12);
sprite.art([
    "oo....",
    "oyo...",
    "oyyo..",
    "oyyYo.",
    "oyyo..",
    "oyo...",
    "oo....",
], 148, 0, k, false);
sprite.add_slice("arrow", 148, 0, 6, 7);
// dialogue box with a portrait frame and a "more" marker
sprite.panel(0, 50, 150, 32);
sprite.bevel(4, 54, 24, 24, c.ink, c.violet, c.plum, c.deep);
sprite.hero(8, 58, false);
sprite.words("HELLO, TRAVELLER!", 34, 57, c.bark, 1);
sprite.words("THE LANTERN WAITS.", 34, 67, c.brown, 1);
sprite.art(["ooooo", ".oyo.", "..o.."], 140, 74, k, false);
sprite.add_slice("dialogue_box", 0, 50, 150, 32);
// HUD bars: 46×10 health/energy
sprite.bevel(160, 50, 46, 10, c.ink, c.grey, c.slate, c.deep);
sprite.fill_rect(162, 52, 30, 6, c.red);
sprite.line(162, 52, 191, 52, c.pink);
sprite.line(162, 57, 191, 57, c.wine);
sprite.add_slice("bar_health", 160, 50, 46, 10);
sprite.bevel(160, 66, 46, 10, c.ink, c.grey, c.slate, c.deep);
sprite.fill_rect(162, 68, 20, 6, c.sky);
sprite.line(162, 68, 181, 68, c.ice);
sprite.line(162, 73, 181, 73, c.blue);
sprite.add_slice("bar_energy", 160, 66, 46, 10);
