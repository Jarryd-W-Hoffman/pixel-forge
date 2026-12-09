// name: Checkerboard
// about: Fills the empty pixels of the current layer with an 8×8 checkerboard of your first two palette colours.

let p = sprite.palette;
let a = p[0];
let b = if p.len() > 1 { p[1] } else { rgb(255, 255, 255) };
let size = 8;
for y in 0..sprite.height {
    for x in 0..sprite.width {
        if !sprite.selected(x, y) || alpha(sprite.get(x, y)) > 0 { continue; }
        let even = ((x / size) + (y / size)) % 2 == 0;
        sprite.set(x, y, if even { a } else { b });
    }
}
