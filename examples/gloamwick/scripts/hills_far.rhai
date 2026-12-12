// size 320 180
import "kit";
// Parallax, middle layer: far purple hills. Tiles left to right.
let c = C();
sprite.palette = kit_palette();
sprite.rename_layer(0, "Far hills");
sprite.ridge_loop(320, 180, 108, 14, 1, c.plum, c.violet);
