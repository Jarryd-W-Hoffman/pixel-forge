// name: Hold new frames
// about: Gives each new frame the duration of the one before it, doubled, for a quick hold.
// on: new-frame

let f = sprite.frame;
if f > 0 {
    sprite.set_duration(f, sprite.duration(f - 1) * 2);
}
