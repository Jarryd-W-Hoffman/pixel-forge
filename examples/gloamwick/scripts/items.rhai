// size 176 16
import "kit";
// Item and HUD icons, 16×16 each, one slice per icon.
let c = C();
sprite.palette = kit_palette();
sprite.rename_layer(0, "Items");
let k = #{
    "o": c.ink, "r": c.red, "R": c.wine, "p": c.pink, "w": c.white, "g": c.slate, "G": c.grey,
    "y": c.gold, "Y": c.ochre, "c": c.cream, "b": c.sky, "B": c.blue, "i": c.ice, "t": c.teal,
    "T": c.pine, "s": c.silver, "S": c.grey, "n": c.brown, "l": c.lilac, "v": c.violet, "V": c.plum,
};
let heart = [
    ".oo...oo.",
    "orpo.orro",
    "orwrorrRo",
    "orrrrrrRo",
    ".orrrrRo.",
    "..orrRo..",
    "...oRo...",
    "....o....",
];
let half = [
    ".oo...oo.",
    "orpo.oGGo",
    "orwrogGgo",
    "orrrogggo",
    ".orrogGo.",
    "..orogo..",
    "...ogo...",
    "....o....",
];
let empty = [
    ".oo...oo.",
    "oGgo.oGgo",
    "oGggogggo",
    "ogggggggo",
    ".ogggggo.",
    "..ogggo..",
    "...ogo...",
    "....o....",
];
let gem = [
    "..oooooo..",
    ".oiibbbBo.",
    "oiwibbbbBo",
    "oooooooooo",
    ".obibbbBo.",
    "..obbbBo..",
    "...obBo...",
    "....oo....",
];
let key = [
    ".ooo......",
    "oyccyo....",
    "oyoYyooooo",
    "oyooyyyyyo",
    "oYyyYoYoYo",
    ".oooo.o.o.",
];
let potion = [
    "...ooo...",
    "...ono...",
    "...oso...",
    "..ossso..",
    ".olwllvo.",
    ".olllllvo",
    ".ollllvvo",
    ".oVvvvVo.",
    "..ooooo..",
];
let star = [
    "....o....",
    "...oyo...",
    "...oyo...",
    "ooocyYooo",
    "oyyccyyYo",
    ".oyyyyYo.",
    "..oyyYo..",
    ".oyYoYYo.",
    ".oYo.oYo.",
    ".oo...oo.",
];
let sword = [
    "........oo.",
    ".......osio",
    "......osio.",
    ".....osio..",
    "....osio...",
    "oo.osio....",
    "oyoosio....",
    ".oyoio.....",
    "..oyo......",
    ".onoyo.....",
    "ono.oyo....",
    "oo...oo....",
];
let icons = [
    ["heart", heart], ["heart_half", half], ["heart_empty", empty], ["gem", gem],
    ["key", key], ["potion", potion], ["star", star], ["sword", sword],
];
for i in 0..icons.len() {
    let name = icons[i][0];
    let rows = icons[i][1];
    let w = rows[0].len();
    let x = i * 16 + (16 - w) / 2;
    let y = (16 - rows.len()) / 2;
    sprite.art(rows, x, y, k, false);
    sprite.add_slice(name, i * 16, 0, 16, 16);
}
// the lantern, lit (the kit draws it; screens use it too)
sprite.lantern(131, 2, true);
sprite.add_slice("lantern", 128, 0, 16, 16);
// a bundle of three arrows (a pickup) and the bow (an icon)
sprite.art([
    "rr....y..o..",
    ".rnnnnynnsso",
    "rr....y..o..",
    "..rr..y...o.",
    "...rnnynnnsso",
    "..rr..y...o.",
    "rr....y..o..",
    ".rnnnnynnsso",
    "rr....y..o..",
].map(|r| (r + "..").sub_string(0, 13)), 146, 3, k, false);
sprite.add_slice("arrows", 144, 0, 16, 16);
sprite.art([
    "...onno.",
    "..on.w..",
    ".on..w..",
    "on...w..",
    "on...w..",
    "on...w..",
    ".on..w..",
    "..on.w..",
    "...onno.",
], 164, 3, k, false);
sprite.add_slice("bow", 160, 0, 16, 16);
