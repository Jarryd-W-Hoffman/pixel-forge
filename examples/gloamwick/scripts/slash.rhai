// size 16 16
import "kit";
// The sword's swoosh, drawn in front of the hero as it swings. Tag: slash.
let c = C();
sprite.palette = kit_palette();
sprite.rename_layer(0, "Slash");
let arc = [
    "................",
    "......abb.......",
    "........abb.....",
    "..........abb...",
    "...........abb..",
    "............abb.",
    ".............ab.",
    ".............ab.",
    ".............ab.",
    "............abb.",
    "...........abb..",
    "..........abb...",
    "........abb.....",
    "......abb.......",
    "................",
    "................",
];
// bright, then cooler, then a fading trail
let looks = [
    #{ "a": c.ice, "b": c.white },
    #{ "a": c.sky, "b": c.ice },
    #{ "b": c.lilac },
];
for i in 0..3 {
    if i > 0 { sprite.frame = sprite.add_frame(); }
    sprite.art(arc, 0, 0, looks[i], false);
    sprite.set_duration(i, 60);
}
sprite.add_tag("slash", 0, 2);
