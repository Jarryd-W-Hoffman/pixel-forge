// size 16 16
import "kit";
// The hero: a hooded adventurer with a red scarf. Tags: idle, run, jump, hurt.
let c = C();
sprite.palette = kit_palette();
sprite.rename_layer(0, "Hero");

let keys = #{
    "o": c.ink, "b": c.teal, "B": c.pine, "s": c.skin, "S": c.tanskin, "e": c.ink,
    "r": c.red, "R": c.wine, "g": c.green, "G": c.pine, "n": c.brown, "d": c.bark,
    "y": c.gold, "w": c.white,
};
let heads = [
    // hood and face, rows 0–8, shared by every frame
    "................",
    ".....ooooo......",
    "....obbbbbo.....",
    "...obbbbbbbo....",
    "...obbbbbbbbo...",
    "...obBsssssso...",
    "...obBssseseo...",
    "...oBBssssSo....",
    "..orrrrrrrrro...",
];
let body_idle = [
    "..oRrrgggggo....",
    ".orRogggggsso...",
    ".oo.oGnyynGo....",
    "....ogggggggo...",
    "....oGGooGGo....",
    "....oddo.oddo...",
    "....oooo.oooo...",
];
let body_idle2 = [
    "..oRrrgggggo....",
    "..orRgggggsso...",
    "...ooGnyynGo....",
    "....ogggggggo...",
    "....oGGooGGo....",
    "....oddo.oddo...",
    "....oooo.oooo...",
];
let run = [
    [ // contact
        ".oRrrrgggggoss..",
        "oRo..oggggggoo..",
        "....oGnyynGo....",
        "...oggggggggo...",
        "..oGGo...oGGo...",
        ".oddo.....oddo..",
        ".ooo......oooo..",
    ],
    [ // pass, low
        ".oRrrrggggsso...",
        "oRo.oggggggo....",
        "....oGnyynGo....",
        "....ogggggggo...",
        ".....oGGGGo.....",
        ".....oddoddo....",
        ".....ooooooo....",
    ],
    [ // contact, other leg
        "..oRrrgggggoss..",
        ".oRo.oggggggoo..",
        "....oGnyynGo....",
        "...oggggggggo...",
        "...oGGo..oGGo...",
        "..oddo....oddo..",
        "..oooo....ooo...",
    ],
    [ // pass, high
        ".oRrrrggggsso...",
        "oR..oggggggo....",
        "....oGnyynGo....",
        "....ogggggggo...",
        "....oGGooGGo....",
        "....oddo.odo....",
        "....ooo..ooo....",
    ],
];
let jump = [
    "oRrrrrgggggoss..",
    ".o..ogggggggoo..",
    "....oGnyynGo....",
    "...ogggggggo....",
    "..oGGo..oGGGo...",
    "..odo....oddo...",
    "..oo......ooo...",
];

fn hero_frame(head, body, dy, keys) {
    this.art(head, 0, dy, keys, false);
    this.art(body, 0, 9 + dy, keys, false);
}

// idle: 2 frames, a breath
sprite.hero_frame(heads, body_idle, 0, keys);
sprite.set_duration(0, 500);
let f = sprite.add_frame();
sprite.frame = f;
sprite.hero_frame(heads, body_idle2, 0, keys);
sprite.set(5, 4, c.pine); // hood settles
sprite.set_duration(f, 500);
sprite.add_tag("idle", 0, 1);

// run: 4 frames, bobbing on the passing poses
let first = sprite.frames;
for i in 0..4 {
    let f = sprite.add_frame();
    sprite.frame = f;
    let bob = if i % 2 == 1 { -1 } else { 0 };
    sprite.hero_frame(heads, run[i], bob + 1, keys);
    sprite.set_duration(f, 100);
}
sprite.add_tag("run", first, first + 3);

// jump
let f = sprite.add_frame();
sprite.frame = f;
sprite.hero_frame(heads, jump, 0, keys);
sprite.add_tag("jump", f, f);

// hurt: the idle pose flashed white
let f = sprite.add_frame();
sprite.frame = f;
let flash = #{};
for k in keys.keys() { flash[k] = c.white; }
flash["o"] = c.red;
sprite.hero_frame(heads, body_idle, 0, flash);
sprite.set_duration(f, 120);
sprite.add_tag("hurt", f, f);
