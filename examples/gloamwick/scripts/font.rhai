// size 96 60
import "kit";
// The game's font: Pixel Forge's Plain 5×7, characters 32–126 in a grid of
// 6×10 cells, white (the game tints it). export.sh writes font.fnt for it.
sprite.palette = kit_palette();
sprite.rename_layer(0, "Font");
let all = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~";
let i = 0;
for ch in all {
    sprite.text((i % 16) * 6, (i / 16) * 10, ch.to_string(), colour("#ffffff"));
    i += 1;
}
