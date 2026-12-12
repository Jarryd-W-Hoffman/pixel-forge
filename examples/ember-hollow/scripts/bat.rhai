// size 16 16
import "kit";
// A bat, wings up and down. Tag: fly.
sprite.palette = kit_palette();
sprite.rename_layer(0, "Bat");
sprite.bat(0, 0, 0);
sprite.set_duration(0, 140);
let f = sprite.add_frame();
sprite.frame = f;
sprite.bat(0, 0, 1);
sprite.set_duration(f, 140);
sprite.add_tag("fly", 0, 1);
