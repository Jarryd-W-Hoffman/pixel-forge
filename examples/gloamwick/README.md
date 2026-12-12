# Ember Hollow: an example game asset kit

A small, matching set of pixel art for a 2D platformer: an animated hero, enemies and pickups, a tileset, a UI kit, and five menu screens at 320×180. Every image is drawn by a [script](../../docs/manual/16-scripting.md) and built with Pixel Forge's command line. Open any `.pxf` in `art/` in Pixel Forge to edit it by hand, or change a script and rebuild.

![The title screen, animated: the campfire flickers, stars twinkle and the hero breathes](export/screens/title.gif)

## What's in it

| | |
| --- | --- |
| **Sprites** | Hero (idle, run, jump, fall, hurt), slime (bounce, hurt), bat (fly), coin (spin): 16×16 (coin 12×12) |
| **Tiles** | 24 tiles at 16×16: grass with rounded edges, dirt and its edges, deep dirt, stone, mossy stone, brick, plank, spikes, ladder, water, flowers, bush, mushroom, crate, chest, torch, lantern post, sign |
| **Items** | Heart (full, half, empty), gem, key, potion, star, sword, lantern |
| **UI kit** | 9-slice panel, buttons (normal, hover, pressed), checkbox, slider, cursor, arrow, dialogue box, health and energy bars |
| **Screens** | Title (also animated, `title.gif`), pause, options, game over, and an in-game HUD mock-up. The in-game screens show one level, *Mossy Steps*, built from the tileset with the real sprites (the HUD is its own layer) |
| **Palette** | 32 colours, `export/palette.hex` |

### Sprites

| Hero run | Hero idle | Slime | Bat | Coin |
| --- | --- | --- | --- | --- |
| ![](export/previews/hero-run.gif) | ![](export/previews/hero-idle.gif) | ![](export/previews/slime-idle.gif) | ![](export/previews/bat-fly.gif) | ![](export/previews/coin-spin.gif) |

![Every hero frame](docs/hero-sheet.png)

### Tiles, items and UI

![Tileset](docs/tiles@4x.png)

![Items](docs/items@4x.png)

![UI kit](docs/ui_kit@3x.png)

### Screens

| | |
| --- | --- |
| ![Pause](export/screens/pause@3x.png) | ![Options](export/screens/options@3x.png) |
| ![Game over](export/screens/gameover@3x.png) | ![HUD](export/screens/hud@3x.png) |

## Folders

```text
art/        the Pixel Forge projects (.pxf): layers, tags, slices, palette
export/
  sprites/  one sheet per sprite + Aseprite-format JSON (frames, durations, tags)
  previews/ animated GIFs, 4×, one per tag
  tiles/    the tileset, and each tile on its own (from its slice)
  ui/       items and UI kit, whole and per slice
  screens/  each screen at 1× (320×180) and 3× (960×540)
  palette.hex
scripts/    kit.rhai (palette, lettering, UI pieces, tiles, sprites, scenery, the level),
            a script per asset, build and export
```

## In a game engine

- **Scale by whole numbers** with nearest-neighbour filtering: 320×180 goes to 1280×720 at 4× and 1920×1080 at 6×. In Godot set *Default Texture Filter* to *Nearest*.
- **Sprite sheets** come with Aseprite-format JSON, which most engines and importers read (frame rectangles, durations and tag ranges). In Godot, Pixel Forge's add-on can also import the `.pxf` files directly.
- **9-slice panel:** `ui_kit-panel_9slice.png` is 24×24 with 6-pixel borders (a `NinePatchRect` in Godot, a 9-sliced `Image` in Unity).
- **Buttons** are blank, so put your own labels on them. The screens use Pixel Forge's built-in *Plain 5×7* font.

## Rebuild

From this folder, with Pixel Forge on your `PATH` (or `PF=/path/to/pixel-forge`):

```sh
./scripts/build.sh          # every scripts/*.rhai → art/*.pxf
./scripts/build.sh hero     # just one
./scripts/export.sh         # art/ → export/ (export also needs Python 3, for palette.hex)
```

Each script starts with its canvas size and imports the kit:

```rhai
// size 16 16
import "kit";              // kit.rhai's functions, as methods on the sprite
let c = C();               // the kit's colours, by name
sprite.palette = kit_palette();
sprite.panel(0, 0, 24, 24);
sprite.words("PLAY", 4, 8, c.bark, 1);
```

Because the tiles and sprites are drawn by the kit, a screen can lay out a level from characters, one tile each, and drop the real sprites in:

```rhai
sprite.level([
    ".ft.l.......Lggggggg",
    "ggggggR.....[ddddddd",
], 0, 100, #{ "g": "grass", "L": "grass_left", "R": "grass_right", "d": "dirt",
             "[": "dirt_left", "f": "flowers", "t": "sign", "l": "lantern_post" });
sprite.hero(92, 84, false);
sprite.coin(140, 60, 0);
```

`build.sh` runs each one on a blank canvas of that size:

```text
for each scripts/NAME.rhai except kit.rhai:
    pixel-forge --script scripts/NAME.rhai --new WxH -o art/NAME.pxf
```

```mermaid
flowchart LR
    kit["kit.rhai<br/>palette, panels, buttons, scenery"] -- "import \"kit\";" --> script
    script["hero.rhai, title.rhai…"] --> run["pixel-forge --script --new WxH"]
    run --> pxf["art/*.pxf"]
    pxf --> export["pixel-forge --export"]
    export --> sheets["sheets + JSON"]
    export --> gifs["GIF previews"]
    export --> slices["sliced UI and tiles"]
    export --> screens["screens 1× / 3×"]
```

## Using it

The art and scripts are under Pixel Forge's [MIT licence](../../LICENSE), so you can use them in your own games, commercial ones included.
