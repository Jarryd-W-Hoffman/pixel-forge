// size 320 180
import "kit";
// Parallax, front layer: near hills and a tree line. Tiles left to right.
let c = C();
sprite.palette = kit_palette();
sprite.rename_layer(0, "Near hills");
sprite.ridge_loop(320, 180, 126, 10, 4, c.navy, c.blue);
for i in 0..16 {
    let x = i * 20 + hash(i, 9, 1) % 9 - 4;
    let y = 122 + hash(i, 8, 1) % 8;
    for dx in [-320, 0, 320] { sprite.tree(x + dx, y, c.ink, c.navy); }
}
