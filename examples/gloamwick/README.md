# Gloamwick: a small platformer made with Pixel Forge

*A tale of the last lantern.* Gloamwick is a short, complete Godot 4 game: two levels, a sword and a bow, a title screen, options, pause, game over and an ending. Every picture in it was drawn by a [Pixel Forge script](../../docs/manual/16-scripting.md) and exported with Pixel Forge's command line. The sounds and music are made in code, so the game has no audio files.

![Gloamwick being played: the hero runs and jumps across Mossy Steps, cuts down slimes, shoots a bat, collects coins, a gem and arrows, lights a lantern post and opens the chest](docs/gameplay.gif)

![Lantern Caves: the hero cuts two slimes with one swing, shoots arrows along the stone ledges, refills the quiver from bundles and reaches the chest](docs/gameplay-caves.gif)

## Play it

1. Install [Godot 4.4 or later](https://godotengine.org/download) (the standard build; C# isn't needed).
2. In Godot's Project Manager choose **Import**, pick `examples/gloamwick/project.godot`, then press **Run** (F5).

Or from a terminal: `godot --path examples/gloamwick`.

| | Keyboard | Gamepad |
| --- | --- | --- |
| Move | ← → or A D | D-pad, left stick |
| Jump (hold for higher) | Space, Z, W or ↑ | A |
| Sword | X or J | X |
| Bow | C or K | Y |
| Pause | Esc or P | Start |
| Menus | arrow keys, Enter | D-pad, A |

### How it plays

Your lantern is the only light, and it burns oil. Watch the bar under your hearts. **Lantern posts** refill it, and once lit they're where you come back to. **Flasks** top it up. If the oil runs out, the light goes and so does the run.

- **Slimes** patrol the ground and **bats** loop through the air. Touching them costs half a heart, unless you land on top of them.
- **The sword** cuts down anything right in front of you in one swing. **The bow** reaches further: a bat falls to one arrow, while a slime takes two (the first knocks it back). You start with 3 arrows and can carry 9. Bundles on the map give 3 more. An arrow that hits a wall sticks there, and you can walk over and pull it out. Arrows carry over to the next level, and a retry gives back what you started the level with.
- **Spikes** cost half a heart. **Water** costs a whole one and sends you back to the last post.
- Coins and gems are for the score. Four gems are hidden across the levels, and the ending counts how many you found.
- Reach the **chest** to clear a level. Progress is saved between levels, so **Continue** on the title picks up there.

| | |
| --- | --- |
| ![Title screen: the hero by a campfire under the logo, with New Game, Continue, Options and Quit](docs/game-title.png) | ![Level 1-1, Mossy Steps: hearts, oil, coins, gems and arrows in the HUD](docs/game-level1.png) |
| ![Combat: the hero's sword swing knocks a slime back while an arrow flies toward a bat](docs/game-combat.png) | ![Level 1-2, Lantern Caves: stone, a torch and a slime](docs/game-level2.png) |
| ![The pause menu on its parchment panel](docs/game-pause.png) | ![Game over: the lantern has gone out](docs/game-game_over.png) |
| ![The end, with coins, gems found and time](docs/game-end.png) | |

## How the game is made

This folder is the Godot project: `project.godot` sits next to the art, so the game loads Pixel Forge's exports straight from `export/`. Nothing is copied or converted by hand. The scenes are almost empty. Each script builds its screen in code from the exported pictures, which keeps the whole game readable as plain text.

```mermaid
flowchart LR
    rhai["scripts/*.rhai"] -- "build.sh<br/>pixel-forge --script" --> pxf["art/*.pxf"]
    pxf -- "export.sh<br/>pixel-forge --export" --> export["export/"]
    export --> sheets["sprites/*.png + .json"] --> anims["sheet.gd → SpriteFrames<br/>(one animation per tag)"]
    export --> tiles["tiles/tiles.png"] --> tileset["tiles.gd → TileSet<br/>(collision per tile)"]
    export --> ui["ui/ kit + items"] --> theme["ui.gd → Theme<br/>(buttons, sliders, 9-slice panels)"]
    export --> game["game/ sky, hills, logo,<br/>banners, font.fnt"] --> screens["title, HUD, menus"]
    maps["game/levels/*.txt"] --> level["level.gd"]
    anims & tileset & theme & screens --> level
```

| File | What it does |
| --- | --- |
| `game/game.gd` | The `Game` autoload: the run (level, hearts, oil, coins), saving, settings, input map, and the sounds and music, made at start-up |
| `game/sheet.gd` | Reads a Pixel Forge sheet's Aseprite-format JSON into `SpriteFrames`, one animation per tag, using each frame's own duration |
| `game/tiles.gd` | Builds the `TileSet` from `tiles.png`. Solid tiles get a full collision box; planks are one-way |
| `game/ui.gd` | The `Theme` from the UI kit (button states, checkbox, slider) and helpers for panels and text in the exported bitmap font |
| `game/level.gd` | Builds a level from its map: tiles, hazards, enemies, pickups, lantern posts and the chest. Also the darkness, camera, pause menu and level-clear panel |
| `game/player.gd` | Running, jumping (with coyote time, a jump buffer and a lower jump when you let go early), stomping, the sword and bow, getting hurt, and the lantern's light |
| `game/arrow.gd` | An arrow in flight: it drops a little, hits the first enemy, or sticks in a wall to be picked up |
| `game/slime.gd`, `bat.gd`, `pickup.gd`, `post.gd`, `goal.gd` | The things in a level |
| `game/hud.gd`, `options.gd`, `title.gd`, `game_over.gd`, `end.gd` | The screens |
| `game/levels/` | The maps as text, one character per tile, made by `make_levels.py` |

A level is a text map, using the same idea as the kit's `level()` function. Each character becomes a tile or a thing:

```text
..@.t...l.f......f...S.^^^.[dddddddddddd]......l..S..Su...........b.u.f..X..
gggggggggggR...LggggggggggR[dddddddddddd]....LgggggggggR.......Lgggggggggggg
ddddddddddd]~~~[dddddddddd][DDDDDDDDDDDD]~~~~[ddddddddd]~~~~~~~[dddddddddddd
```

`@` start · `l` lantern post · `S` slime · `V` bat · `o` coin · `$` gem · `*` oil · `a` arrows · `X` chest · `^` spikes · `~` water · `g L R d [ ]` grass and dirt

```text
for each row y, each character x of the map:
    if it names a tile:  put the tile at (x, y); spikes and water also get a hazard area
    else if it names a thing:  make it at (x·16 + 8, y·16 + 8)
```

A sword swing is a box in front of the hero, checked only while the blade is moving, and each swing hits each enemy once:

```text
on attack:  swing = 0.28 s, struck = {}, show the slash
each frame of a swing:
    if 0.04 s < time into the swing < 0.18 s:
        for each enemy overlapping the box in front:
            if it isn't in struck:  add it, hit it for 2, freeze the game for 0.06 s
```

The short freeze ("hit-stop") is what makes a blow feel like it landed.

The light is a `CanvasModulate` that darkens the whole level, plus `PointLight2D`s: one on the hero, whose size follows the oil left, and one on each lit post and the chest.

### Check it

`game/check.tscn` is a self-test that runs without a window. It checks the maps, opens every screen and plays each level briefly: it runs, jumps, stomps a slime, walks into one, falls in water and picks up a coin. Then it fights: a sword swing on a slime, two arrows for another, an arrow at a bat, shooting with an empty quiver, an arrow stuck in a wall and pulled back out, a bundle that tops up the quiver, and a retry that gives arrows back.

```sh
godot --headless --path examples/gloamwick res://game/check.tscn   # prints CHECK OK, exits 1 on a failure
GLOAMWICK_DEMO=1 godot --path examples/gloamwick                   # it plays itself (the clip above)
```

## The asset kit

The game's art is a matching set of pixel art for a 2D platformer, and you can use it in your own games: an animated hero, enemies and pickups, a tileset, a UI kit, a bitmap font, parallax backgrounds and menu screens at 320×180. Every image is drawn by a script. Open any `.pxf` in `art/` in Pixel Forge to edit it by hand, or change a script and rebuild.

![The title screen as a still mock-up, animated: the campfire flickers, stars twinkle and the hero breathes](export/screens/title.gif)

### What's in it

| | |
| --- | --- |
| **Sprites** | Hero (idle, run, jump, fall, hurt, sword attack, bow shot), slime (bounce, hurt), bat (fly), coin (spin), sword slash, arrow: 16×16 (coin 12×12, arrow 12×3) |
| **Tiles** | 24 tiles at 16×16: grass with rounded edges, dirt and its edges, deep dirt, stone, mossy stone, brick, plank, spikes, ladder, water, flowers, bush, mushroom, crate, chest, torch, lantern post, sign |
| **Items** | Heart (full, half, empty), gem, key, potion, star, sword, lantern, arrow bundle, bow |
| **UI kit** | 9-slice panel, buttons (normal, hover, pressed), checkbox, slider, cursor, arrow, dialogue box, health and energy bars |
| **Screens** | Title (also animated, `title.gif`), pause, options, game over, and an in-game HUD mock-up. The in-game screens show one level, *Mossy Steps*, built from the tileset with the real sprites (the HUD is its own layer) |
| **For the game** | A campfire (burn), the logo, three parallax layers that tile sideways (sky, far hills, near hills), banners (paused, options, game over, level clear, the end) and a 6×10 bitmap font with a BMFont `.fnt` file for Godot |
| **Palette** | 32 colours, `export/palette.hex` |

#### Sprites

| Hero run | Hero idle | Sword | Bow | Slash | Slime | Bat | Coin |
| --- | --- | --- | --- | --- | --- | --- | --- |
| ![](export/previews/hero-run.gif) | ![](export/previews/hero-idle.gif) | ![](export/previews/hero-attack.gif) | ![](export/previews/hero-shoot.gif) | ![](export/previews/slash-slash.gif) | ![](export/previews/slime-idle.gif) | ![](export/previews/bat-fly.gif) | ![](export/previews/coin-spin.gif) |

![Every hero frame](docs/hero-sheet.png)

#### Tiles, items and UI

![Tileset](docs/tiles@4x.png)

![Items](docs/items@4x.png)

![UI kit](docs/ui_kit@3x.png)

#### Mock-up screens

| | |
| --- | --- |
| ![Pause](export/screens/pause@3x.png) | ![Options](export/screens/options@3x.png) |
| ![Game over](export/screens/gameover@3x.png) | ![HUD](export/screens/hud@3x.png) |

### Folders

```text
art/        the Pixel Forge projects (.pxf): layers, tags, slices, palette
export/
  sprites/  one sheet per sprite + Aseprite-format JSON (frames, durations, tags)
  previews/ animated GIFs, 4×, one per tag
  tiles/    the tileset, and each tile on its own (from its slice)
  ui/       items and UI kit, whole and per slice
  screens/  each screen at 1× (320×180) and 3× (960×540)
  game/     what only the game uses: backgrounds, logo, banners, font.png + font.fnt
  palette.hex
game/       the Godot game: scripts, scenes and level maps
project.godot
scripts/    kit.rhai (palette, lettering, UI pieces, tiles, sprites, scenery, the level),
            a script per asset, build and export
```

### In a game engine

- **Scale by whole numbers** with nearest-neighbour filtering: 320×180 goes to 1280×720 at 4× and 1920×1080 at 6×. In Godot set *Default Texture Filter* to *Nearest*.
- **Sprite sheets** come with Aseprite-format JSON, which most engines and importers read (frame rectangles, durations and tag ranges). In Godot, Pixel Forge's add-on can also import the `.pxf` files directly.
- **9-slice panel:** `ui_kit-panel_9slice.png` is 24×24 with 6-pixel borders (a `NinePatchRect` in Godot, a 9-sliced `Image` in Unity).
- **Buttons** are blank, so put your own labels on them. The mock-up screens use Pixel Forge's built-in *Plain 5×7* font. The game uses `export/game/font.fnt`, which Godot loads as a font.
- **Gloamwick's `game/` folder** shows all of this working: see [How the game is made](#how-the-game-is-made).

### Rebuild

From this folder, with Pixel Forge on your `PATH` (or `PF=/path/to/pixel-forge`):

```sh
./scripts/build.sh          # every scripts/*.rhai → art/*.pxf
./scripts/build.sh hero     # just one
./scripts/export.sh         # art/ → export/ (export also needs Python 3, for palette.hex and font.fnt)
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

The game, art and scripts are under Pixel Forge's [MIT licence](../../LICENSE), so you can use them in your own games, commercial ones included.
