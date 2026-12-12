// size 16 16
import "kit";
// A bat, wings up and down. Tag: fly.
let c = C();
sprite.palette = kit_palette();
sprite.rename_layer(0, "Bat");
let keys = #{ "o": c.ink, "p": c.violet, "P": c.plum, "l": c.lilac, "e": c.gold, "w": c.white };
let up = [
    "................",
    ".oo..........oo.",
    ".oPo........oPo.",
    ".oPPo.o..o.oPPo.",
    "..oPPopppopPPo..",
    "..oPPplepelPPo..",
    "...oPppppppPo...",
    "...oopppppppoo..",
    ".....opwpwpo....",
    "......opppo.....",
    ".......ooo......",
    "................",
    "................",
    "................",
    "................",
    "................",
];
let down = [
    "................",
    "................",
    "................",
    "......o..o......",
    ".....opppop.....",
    ".....plepel.....",
    "..ooopppppppooo.",
    ".oPPPpppppppPPPo",
    "oPPPPopwpwpoPPPo",
    "oPPo..opppo..oPo",
    "oPo....ooo....oo",
    "oo..............",
    "................",
    "................",
    "................",
    "................",
];
sprite.art(up, 0, 2, keys, false);
sprite.set_duration(0, 140);
let f = sprite.add_frame();
sprite.frame = f;
sprite.art(down, 0, 1, keys, false);
sprite.set_duration(f, 140);
sprite.add_tag("fly", 0, 1);
