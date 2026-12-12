// size 12 12
import "kit";
// A spinning gold coin. Tag: spin.
sprite.palette = kit_palette();
sprite.rename_layer(0, "Coin");
for i in 0..4 {
    if i > 0 { sprite.frame = sprite.add_frame(); }
    sprite.coin(0, 0, i);
    sprite.set_duration(i, 110);
}
sprite.add_tag("spin", 0, 3);
