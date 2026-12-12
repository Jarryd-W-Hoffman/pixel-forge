// size 128 48
import "kit";
// A 16×16 tileset for a grassy platformer, one slice per tile. The tiles
// themselves are drawn by kit.rhai, so screens can build levels from them.
let c = C();
sprite.palette = kit_palette();
sprite.rename_layer(0, "Tiles");
let names = tile_names();
for i in 0..names.len() {
    let tx = (i % 8) * 16;
    let ty = (i / 8) * 16;
    sprite.tile(names[i], tx, ty);
    sprite.add_slice(names[i], tx, ty, 16, 16);
}
