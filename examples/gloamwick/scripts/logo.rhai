// size 240 56
import "kit";
// The logo on its own, for the game's title screen.
let c = C();
sprite.palette = kit_palette();
sprite.rename_layer(0, "Logo");
let name = "GLOAMWICK";
sprite.fancy_text(name, 120 - sprite.width_of(name, 4) / 2, 4, [c.cream, c.gold], c.ink, c.wine, 4);
sprite.centred_text("A TALE OF THE LAST LANTERN", 120, 46, c.ice, 1);
