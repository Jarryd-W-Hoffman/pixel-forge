// size 16 16
import "kit";
// A slime that squashes and stretches as it hops. Tags: idle (bounce), hurt.
let c = C();
sprite.palette = kit_palette();
sprite.rename_layer(0, "Slime");

let shapes = [[14, 8, 160], [12, 10, 110], [10, 12, 140], [12, 10, 110]];
for i in 0..4 {
    if i > 0 { sprite.frame = sprite.add_frame(); }
    sprite.layer = 0;
    let s = shapes[i];
    sprite.blob(0, 0, s[0], s[1], c.leaf, c.lime, c.green, c.ink, c.ink);
    sprite.set_duration(i, s[2]);
}
sprite.add_tag("idle", 0, 3);
let f = sprite.add_frame();
sprite.frame = f;
sprite.layer = 0;
sprite.blob(0, 0, 14, 8, c.white, c.white, c.pink, c.red, c.red);
sprite.set_duration(f, 120);
sprite.add_tag("hurt", f, f);
