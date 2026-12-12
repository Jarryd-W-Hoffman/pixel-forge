// size 12 12
import "kit";
// A spinning gold coin. Tag: spin.
let c = C();
sprite.palette = kit_palette();
sprite.rename_layer(0, "Coin");
let widths = [10, 6, 2, 6];
for i in 0..4 {
    if i > 0 { sprite.frame = sprite.add_frame(); }
    let w = widths[i];
    let x = 6 - w / 2;
    if w > 2 {
        sprite.fill_ellipse(x, 1, w, 10, c.ink);
        sprite.fill_ellipse(x + 1, 2, w - 2, 8, c.ochre);
        sprite.fill_ellipse(x + 1, 2, w - 3, 7, c.gold);
        sprite.line(x + 2, 3, x + 2, 5, c.cream);
        if w >= 10 { // the stamped mark
            sprite.line(6, 4, 6, 7, c.ochre);
            sprite.set(5, 4, c.ochre);
        }
    } else {
        sprite.fill_rect(5, 1, 2, 10, c.ink);
        sprite.line(5, 2, 5, 9, c.gold);
        sprite.line(6, 2, 6, 9, c.ochre);
    }
    sprite.set_duration(i, 110);
}
sprite.add_tag("spin", 0, 3);
