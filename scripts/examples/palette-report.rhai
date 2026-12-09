// name: Palette report
// about: Lists the colours the current frame uses and how many pixels of each, most used first.

let counts = #{};
for y in 0..sprite.height {
    for x in 0..sprite.width {
        let c = sprite.pixel(x, y);
        if alpha(c) == 0 { continue; }
        let key = hex(c);
        counts[key] = (counts[key] ?? 0) + 1;
    }
}
let rows = [];
for key in counts.keys() { rows.push([counts[key], key]); }
rows.sort(|a, b| b[0] - a[0]);
print(`${rows.len()} colours in frame ${sprite.frame + 1}:`);
for r in rows { print(`  ${r[1]}  ${r[0]} px`); }
