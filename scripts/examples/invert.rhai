// name: Invert colours
// about: Swaps each colour for its opposite on the current layer (inside the selection, if any).

for y in 0..sprite.height {
    for x in 0..sprite.width {
        if !sprite.selected(x, y) { continue; }
        let c = sprite.get(x, y);
        if alpha(c) == 0 { continue; }
        sprite.set(x, y, rgba(255 - red(c), 255 - green(c), 255 - blue(c), alpha(c)));
    }
}
