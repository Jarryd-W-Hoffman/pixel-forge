// size 16 16
import "kit";
// The hero: a hooded adventurer with a red scarf. Tags: idle, run, jump, fall, hurt, attack, shoot.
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

let fall = [
    ".soRrrgggggos...",
    ".oo.oggggggoo...",
    "....oGnyynGo....",
    "....ogggggggo...",
    "....oGGo.oGGo...",
    "...oddo...oddo..",
    "...ooo....ooo...",
];
// knocked back: arms flung out, eyes shut, mouth open
let hurt_body = [
    "..oRrrgggggo....",
    "osoRogggggggoso.",
    ".o.ooGnyynGo.o..",
    "....ogggggggo...",
    "...oGGo..oGGo...",
    "..oddo....oddo..",
    "..ooo......ooo..",
];
let hurt_head = heads.map(|r| r);
hurt_head[6] = "...obBsssSsSo...";
hurt_head[7] = "...oBBssosSo....";

fn hero_frame(head, body, dy, keys) {
    this.hero_at(head, body, 0, dy, keys);
}
fn hero_at(head, body, dx, dy, keys) {
    this.art(head, dx, dy, keys, false);
    this.art(body, dx, 9 + dy, keys, false);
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

// fall
let f = sprite.add_frame();
sprite.frame = f;
sprite.hero_frame(heads, fall, 0, keys);
sprite.add_tag("fall", f, f);

// hurt: knocked back a pixel, then the same pose flashed light
let flash = #{
    "o": c.wine, "b": c.ice, "B": c.sky, "s": c.white, "S": c.skin, "e": c.wine,
    "r": c.pink, "R": c.red, "g": c.lime, "G": c.leaf, "n": c.tan, "d": c.brown,
    "y": c.cream, "w": c.white,
};
let first = sprite.frames;
for look in [keys, flash] {
    let f = sprite.add_frame();
    sprite.frame = f;
    sprite.hero_at(hurt_head, hurt_body, -1, 0, look);
    sprite.set_duration(f, 80);
}
sprite.add_tag("hurt", first, first + 1);

// --- Combat ---------------------------------------------------------------
// Drawn over a pose: "." leaves the pose as it is. The sword is silver with a
// gold hilt; the bow is brown with a white string.
let gear = #{
    "w": c.white, "i": c.silver, "y": c.gold, "o": c.ink, "n": c.brown, "N": c.bark,
    "s": c.skin, "g": c.green, "r": c.red,
};
let no_hand = body_idle.map(|r| r);
no_hand[1] = ".orRogggggggo...";

// attack: wind up (sword back), swing (arm out, blade forward), follow through
let windup = [
    "................", "................", "................", "................",
    "................", "................", "................", "................",
    "................", "................", "................", ".s..............",
    "iwwy............", "................", "................", "................",
];
let swing = [
    "................", "................", "................", "................",
    "................", "................", "................", "................",
    "................", "...........o....", "..........ssywww", "...........o....",
    "................", "................", "................", "................",
];
let follow = [
    "................", "................", "................", "................",
    "................", "................", "................", "................",
    "................", "................", "..........sso...", "............y...",
    ".............w..", "..............w.", "...............i", "................",
];
let first = sprite.frames;
let poses = [[no_hand, windup, 70], [no_hand, swing, 70], [body_idle, follow, 140]];
for p in poses {
    let f = sprite.add_frame();
    sprite.frame = f;
    sprite.hero_frame(heads, p[0], 0, keys);
    sprite.art(p[1], 0, 0, gear, false);
    sprite.set_duration(f, p[2]);
}
sprite.add_tag("attack", first, first + 2);

// shoot: bow drawn with an arrow nocked, then loosed
let drawn = [
    "................", "................", "................", "................",
    "................", "................", "................", ".............n..",
    "............w.n.", "...........w..n.", ".........nnssnnw", "...........w..n.",
    "............w.n.", ".............n..", "................", "................",
];
let loosed = [
    "................", "................", "................", "................",
    "................", "................", "................", ".............n..",
    ".............wn.", ".............wn.", "...........sswn.", ".............wn.",
    ".............wn.", ".............n..", "................", "................",
];
let first = sprite.frames;
for p in [[drawn, 120], [loosed, 140]] {
    let f = sprite.add_frame();
    sprite.frame = f;
    sprite.hero_frame(heads, no_hand, 0, keys);
    sprite.art(p[0], 0, 0, gear, false);
    sprite.set_duration(f, p[1]);
}
sprite.add_tag("shoot", first, first + 1);
