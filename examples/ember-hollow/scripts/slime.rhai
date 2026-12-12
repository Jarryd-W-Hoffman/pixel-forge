// size 16 16
import "kit";
// A slime that squashes and stretches as it hops. Tags: idle (bounce), hurt.
let c = C();
sprite.palette = kit_palette();
sprite.rename_layer(0, "Slime");

fn blob(w, h, body, light, dark, outline, eye) {
    let x = 8 - w / 2;
    let y = 15 - h;
    this.fill_ellipse(x, y, w, h + 2, outline);       // flat-bottomed: the floor cuts it
    this.fill_ellipse(x + 1, y + 1, w - 2, h, body);
    this.line(x + 2, 14, x + w - 3, 14, dark);           // shade along the bottom
    this.line(x + w - 2, y + h / 2, x + w - 2, 14, dark); // and the far side
    this.fill_rect(x + 2, y + 2, 2, 1, light);        // shine
    this.set(x + 2, y + 3, light);
    this.line(x + 1, 15, x + w - 2, 15, outline);      // sits on the floor
    let ey = y + h / 2 - 1;
    this.fill_rect(8 - 3, ey, 1, 2, eye);
    this.fill_rect(8 + 2, ey, 1, 2, eye);
}

let shapes = [[14, 8, 160], [12, 10, 110], [10, 12, 140], [12, 10, 110]];
for i in 0..4 {
    if i > 0 { sprite.frame = sprite.add_frame(); }
    sprite.layer = 0;
    let s = shapes[i];
    sprite.blob(s[0], s[1], c.leaf, c.lime, c.green, c.ink, c.ink);
    sprite.set_duration(i, s[2]);
}
sprite.add_tag("idle", 0, 3);
let f = sprite.add_frame();
sprite.frame = f;
sprite.layer = 0;
sprite.blob(14, 8, c.white, c.white, c.pink, c.red, c.red);
sprite.set_duration(f, 120);
sprite.add_tag("hurt", f, f);
