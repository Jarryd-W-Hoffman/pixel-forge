// name: Count colours on save
// about: Before each save, says how many colours the sprite uses, and warns past a limit.
// on: save
// param: limit int 2..256 = 16 ; Most colours

let seen = #{};
let here = sprite.frame;
for f in 0..sprite.frames {
    sprite.frame = f;
    for y in 0..sprite.height {
        for x in 0..sprite.width {
            let c = sprite.pixel(x, y);
            if alpha(c) > 0 { seen[`${c}`] = true; }
        }
    }
}
sprite.frame = here;
let n = seen.len();
if n > params.limit {
    print(`${n} colours: over your limit of ${params.limit}`);
} else {
    print(`${n} colours`);
}
