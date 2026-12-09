// name: Grayscale
// about: Turns every layer of the current frame grey, keeping how light each colour looks.

let f = sprite.frame;
for l in 0..sprite.layers {
    for y in 0..sprite.height {
        for x in 0..sprite.width {
            let c = sprite.get(x, y, f, l);
            if alpha(c) == 0 { continue; }
            // perceived lightness: green counts most, blue least
            let v = (red(c) * 299 + green(c) * 587 + blue(c) * 114) / 1000;
            sprite.set(x, y, rgba(v, v, v, alpha(c)), f, l);
        }
    }
}
