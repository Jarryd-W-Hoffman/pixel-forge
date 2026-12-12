// size 12 3
import "kit";
// An arrow in flight, pointing right. Tag: fly.
let c = C();
sprite.palette = kit_palette();
sprite.rename_layer(0, "Arrow");
sprite.art([
    "rr.......o..",
    ".rnnnnnnnsso",
    "rr.......o..",
], 0, 0, #{ "r": c.red, "n": c.brown, "s": c.silver, "o": c.ink }, false);
sprite.add_tag("fly", 0, 0);
