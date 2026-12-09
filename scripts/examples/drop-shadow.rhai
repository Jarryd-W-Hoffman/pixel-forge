// name: Drop shadow
// about: Adds a "Shadow" layer with a copy of the art, moved and tinted.
// param: dx int -8..8 = 1 ; Across
// param: dy int -8..8 = 1 ; Down
// param: shade colour = #00000060 ; Colour
// param: frames choice this|all = all ; Frames

let art = sprite.layer;
let shadow = sprite.add_layer("Shadow");
let range = if params.frames == "all" { 0..sprite.frames } else { sprite.frame..sprite.frame + 1 };
for f in range {
    for y in 0..sprite.height {
        for x in 0..sprite.width {
            if alpha(sprite.get(x, y, f, art)) > 0 {
                sprite.set(x + params.dx, y + params.dy, params.shade, f, shadow);
            }
        }
    }
}
print(`Shadow added under ${sprite.layer_name(art)}. Drag it below in the timeline if it's on top.`);
