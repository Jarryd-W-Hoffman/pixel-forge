// name: Drop shadow
// about: Adds a "Shadow" layer underneath with a soft copy of the art, one pixel down and right.

let shade = rgba(0, 0, 0, 96);
let art = sprite.layer;
let shadow = sprite.add_layer("Shadow");
for f in 0..sprite.frames {
    for y in 0..sprite.height {
        for x in 0..sprite.width {
            if alpha(sprite.get(x, y, f, art)) > 0 {
                sprite.set(x + 1, y + 1, shade, f, shadow);
            }
        }
    }
}
print(`Shadow added under ${sprite.layer_name(art)}. Drag it below in the timeline if it's on top.`);
