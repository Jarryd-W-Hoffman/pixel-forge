// size 320 180
import "kit";
// Options menu: volume sliders, toggles and two buttons.
let c = C();
sprite.palette = kit_palette();
sprite.rename_layer(0, "Background");
sprite.mossy_level();
sprite.mossy_actors(0);
sprite.dim(320, 180);

fn slider(x, y, w, value, label) {
    let c = C();
    this.words(label, x, y, c.bark, 1);
    let bx = x + 52;
    this.fill_rect(bx, y + 2, w, 4, c.ink);
    this.fill_rect(bx + 1, y + 3, w - 2, 2, c.sand);
    let fill = (w - 2) * value / 100;
    this.fill_rect(bx + 1, y + 3, fill, 2, c.orange);
    this.line(bx + 1, y + 3, bx + fill, y + 3, c.gold);
    let kx = bx + fill - 2;
    this.bevel(kx, y, 6, 8, c.ink, c.white, c.silver, c.grey); // knob
    let t = `${value}%`;
    this.words(t, bx + w + 6, y, c.brown, 1);
}
fn toggle(x, y, on, label) {
    let c = C();
    this.words(label, x, y, c.bark, 1);
    let bx = x + 100;
    this.bevel(bx, y - 1, 9, 9, c.ink, c.white, c.cream, c.sand);
    if on {
        this.line(bx + 2, y + 3, bx + 3, y + 5, c.green);
        this.line(bx + 3, y + 5, bx + 6, y + 1, c.green);
        this.line(bx + 2, y + 4, bx + 3, y + 6, c.pine);
        this.line(bx + 4, y + 5, bx + 6, y + 2, c.pine);
    }
}

let ui = sprite.add_layer("Options");
sprite.layer = ui;
sprite.panel(56, 16, 208, 150);
sprite.fancy_text("OPTIONS", 160 - sprite.width_of("OPTIONS", 2) / 2, 26, [c.gold, c.orange], c.ink, c.wine, 2);
// tabs
let tabs = ["AUDIO", "VIDEO", "CONTROLS"];
for i in 0..3 {
    let x = 74 + i * 58;
    let on = i == 0;
    if on { sprite.bevel(x, 46, 54, 13, c.ink, c.white, c.gold, c.ochre); } else { sprite.bevel(x, 47, 54, 12, c.ink, c.cream, c.sand, c.tan); }
    sprite.centred_text(tabs[i], x + 27, 49, c.bark, 1);
}
sprite.line(64, 59, 255, 59, c.ink);
sprite.slider(72, 68, 104, 80, "MUSIC");
sprite.slider(72, 82, 104, 65, "SOUND");
sprite.slider(72, 96, 104, 100, "VOICES");
sprite.toggle(72, 114, true, "SUBTITLES");
sprite.toggle(72, 127, false, "MONO AUDIO");
sprite.button(80, 144, 64, 14, "BACK", "normal");
sprite.button(176, 144, 64, 14, "APPLY", "hover");
