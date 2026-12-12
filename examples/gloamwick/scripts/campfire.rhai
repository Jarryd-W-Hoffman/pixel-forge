// size 32 32
import "kit";
// The title screen's campfire, flickering. Tag: burn.
sprite.palette = kit_palette();
sprite.rename_layer(0, "Campfire");
for f in 0..4 {
    if f > 0 { sprite.frame = sprite.add_frame(); }
    sprite.campfire(9, 16, f);
    sprite.set_duration(f, 140);
}
sprite.add_tag("burn", 0, 3);
