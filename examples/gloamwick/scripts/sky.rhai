// size 320 180
import "kit";
// Parallax, back layer: the dusk sky, stars and moon (doesn't scroll).
sprite.palette = kit_palette();
sprite.rename_layer(0, "Sky");
sprite.sky(320, 180);
sprite.stars(320, 72, 3);
sprite.moon(250, 18);
