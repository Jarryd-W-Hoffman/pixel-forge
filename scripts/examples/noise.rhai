// name: Noise
// about: Speckles the current layer: nudges each pixel's brightness up or down at random.
// param: amount int 0..64 = 16 ; Strength
// param: chance int 1..100 = 50 ; Pixels touched (%)
// param: seed int 0..9999 = 1 ; Seed
// param: selection_only bool = true ; Only inside the selection

let s = params.seed * 7919 + 13;
let f = sprite.frame;
let l = sprite.layer;
for y in 0..sprite.height {
    for x in 0..sprite.width {
        // a small random number generator, so the same seed gives the same noise
        s = (s * 1103515245 + 12345) % 2147483648;
        if s % 100 >= params.chance { continue; }
        if params.selection_only && !sprite.selected(x, y) { continue; }
        let c = sprite.get(x, y, f, l);
        if alpha(c) == 0 { continue; }
        s = (s * 1103515245 + 12345) % 2147483648;
        let d = s % (params.amount * 2 + 1) - params.amount;
        sprite.set(x, y, rgba(red(c) + d, green(c) + d, blue(c) + d, alpha(c)), f, l);
    }
}
