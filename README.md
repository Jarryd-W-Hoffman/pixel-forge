<p align="center">
    <img src="assets/icon.png" alt="The Pixel Forge icon: a pixel-art anvil with sparks." width="96">
</p>

<h1 align="center">Pixel Forge</h1>

<p align="center">
    <strong>A fast, focused desktop editor for pixel art.</strong><br>
    One small native binary, written in Rust. Draw with pixel-perfect pencils, shapes, fills and mirroring,<br>
    move things around with selections, stack layers, animate frames,<br>
    save projects, and export crisp PNGs, GIFs and sprite sheets.
</p>

<p align="center">
    <a href="https://github.com/Jarryd-W-Hoffman/pixel-forge/actions/workflows/ci.yml"><img src="https://github.com/Jarryd-W-Hoffman/pixel-forge/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
    <img src="https://img.shields.io/badge/platform-Linux%20·%20Windows%20·%20macOS-6366f1" alt="Linux, Windows and macOS">
    <img src="https://img.shields.io/badge/Rust-stable-dea584" alt="Rust stable">
    <img src="https://img.shields.io/badge/license-MIT-22c55e" alt="MIT license">
</p>

<p align="center">
    <img src="docs/manual/images/workspace.png" alt="Pixel Forge with a 32×32 potion sprite open: the tool strip on the left, the canvas with its pixel grid in the middle, and the palette and tool options on the right." width="900">
</p>

<p align="center">
    <a href="#why-pixel-forge">Why Pixel Forge?</a> ·
    <a href="#features">Features</a> ·
    <a href="#user-manual">User manual</a> ·
    <a href="#keyboard-shortcuts">Keyboard shortcuts</a> ·
    <a href="#getting-started">Getting started</a> ·
    <a href="#how-its-built">How it's built</a> ·
    <a href="#roadmap">Roadmap</a> ·
    <a href="#development">Development</a> ·
    <a href="#license">License</a>
</p>

---

## Why Pixel Forge?

- **Made for pixels.** Every tool works on whole pixels. There's no anti-aliasing to fight and no blurry zoom, and the pencil can clean up its own corners as you draw.
- **Instant.** It's a native app that starts in a blink, redraws only when something changes, and runs comfortably on modest hardware.
- **Keyboard-friendly.** One key per tool, brackets for brush size, and the usual undo, clipboard and selection shortcuts.
- **Plays well with others.** Copied pixels go to the system clipboard as an image, and images pasted from other apps land as a selection you can move.

## Features

> 📖 **New to Pixel Forge?** The [user manual](docs/manual/README.md) covers every feature step by step, with diagrams and pseudocode showing how each one works.

### ✏️ Drawing

- **Pencil and eraser** with square, round and angled (calligraphy) brushes from 1 to 32 pixels, or a **custom brush** cut from your art (Ctrl+B). Fast strokes never leave gaps, because each one is joined up with a Bresenham line.
- **Brush dynamics:** space stamps out, scatter them, vary their size and colour along a palette ramp, flip them at random, or turn a custom brush to follow the stroke. Presets for dotted lines, scatter, foliage, stars and chains along a path.

<p align="center">
    <img src="docs/manual/images/brush-dynamics.gif" alt="A night garden painted stroke by stroke with brush dynamics: scattered stars in several sizes and colours, foliage clumps in five greens, a dotted path and a chain of links along a curve, with the side panel switching preset for each stroke." width="700">
</p>

- **Inks:** Simple, Blend, Lock alpha (paint only inside the art) and Behind (paint only behind it), for the pencil, shapes and fill.
- **Spray, blur and jumble** tools, and the **contour** tool, which fills the loop you draw.
- **Pixel perfect:** at 1 px, the pencil removes the doubled "L" corners that make hand-drawn curves look jagged.
- **Two colours:** left click paints the primary colour, right click the secondary. Press <kbd>X</kbd> to swap them.
- **Eyedropper:** pick a colour from the canvas, or hold <kbd>Alt</kbd> and click with any drawing tool.
- **Text:** click and type, and the text appears as you type. Two pixel fonts are built in, or load any `.ttf`, `.otf` or `.bdf` font; every font is drawn with hard pixel edges. Size, letter and line spacing and alignment; the text floats until you put it down, as one undo step.

<p align="center">
    <img src="docs/manual/images/text.png" alt="The Text tool: the words Pixel Forge typed on a wooden sign in the built-in Plain 5×7 font, centred, with the Text box open beside the canvas." width="700">
</p>

<p align="center">
    <img src="docs/manual/images/pixel-perfect.png" alt="Two pencil curves: the top one drawn with pixel perfect off has doubled corner pixels; the bottom one drawn with it on is a clean staircase." width="700">
</p>

### 🔷 Fills and shapes

- **Curves and polygons:** a Bézier curve bent in two clicks, and polygons clicked corner by corner, outline or filled.
- **Fill:** fills the connected area, or every matching pixel on the layer, with a tolerance for near-matches.
- **Dither ink:** paint, fill and draw shapes in a pattern of your two colours: ordered dither at any density from 1/16 to 15/16, stripes, hatching or dots. A clear secondary dithers one colour over existing art, and patterns line up across strokes.
- **Dithered gradients:** drag across a region or selection for an ordered-dither blend (2×2, 4×4 or 8×8 Bayer) between two colours or through a whole palette ramp.
- **Line, rectangle and ellipse:** previewed live as you drag. Hold <kbd>Shift</kbd> to snap lines to 45° or make perfect squares and circles. Rectangles and ellipses can be outlined or filled.
- **Isometric:** a diamond grid (32×16 and the like), and Shift-snapping to 2:1 lines drawn in even two-pixel steps.

<p align="center">
    <img src="docs/manual/images/shapes.png" alt="A little house scene built from filled rectangles, an ellipse sun and two thick lines for the roof." width="700">
</p>

### 🦋 Symmetry

- **Mirror drawing** on the X axis, the Y axis or both. Dashed guides show the mirror lines, and the pencil, eraser and shapes all follow them.
- **Mirror across a curve:** draw the mirror line yourself, straight or bent, and strokes and shapes are reflected across it, following the bend: curled leaves, bent wings, a creature turning its head.
- **Radial symmetry:** 2 to 16 copies round the centre, and **Kaleidoscope** reflects each one too, for snowflakes, mandalas and round emblems.

<p align="center">
    <img src="docs/manual/images/mirror.png" alt="A butterfly drawn with X mirroring: one half is drawn, the other appears automatically, with a dashed guide down the middle." width="340">
    <img src="docs/manual/images/radial.png" alt="A snowflake drawn with radial symmetry, 8 spokes with kaleidoscope: five short strokes became the whole flake." width="340">
</p>

### ⬚ Selections

- **Rectangle, lasso and magic wand**, combined freely: <kbd>Shift</kbd> adds, <kbd>Alt</kbd> subtracts.
- **Move and nudge:** drag inside a selection to pick the pixels up. Arrow keys move them a pixel at a time, or 8 with <kbd>Shift</kbd>.
- **RotSprite rotate and scale:** turn art by any angle and keep lines clean and one pixel wide, plus exact quarter turns.
- **Outline** sprites inside or out, with round or square corners.
- **Cut, copy, paste, delete and flip**, with the system clipboard as well as Pixel Forge's own.
- **Paint inside the lines:** while there's a selection, drawing tools only touch the pixels inside it.

<p align="center">
    <img src="docs/manual/images/rotsprite.png" alt="The potion sprite rotated 30 degrees two ways: nearest neighbour on the left with ragged edges, RotSprite on the right with clean one-pixel outlines." width="700">
</p>

### 🔍 Canvas

- **Tiled preview** for seamless textures: the canvas repeats around itself, and painting wraps across the edges.
- **Crisp zoom** from 6.25% to 128×, centred on the pointer. You can pan with the middle button, <kbd>Space</kbd>+drag or the hand tool.
- **A pixel grid** that appears once pixels are big enough to need it, plus a checkerboard that shows transparency.
- **Drawing aids:** reference layers (shown under the art, never exported), a custom grid with snapping, rulers and draggable guides, and 2:1 or 1:2 pixels.
- **A status bar** with the pixel under the pointer, its exact colour, the canvas size, the zoom and the selection.

### 💾 Projects

- **Save and open projects** (`.pxf`): a small, documented format that keeps pixels, layers, frames and your palette. Saves are atomic, so a crash mid-save can't corrupt a file.
- **Tabs:** work on several files at once, each with its own undo history and view.
- **Any canvas size** up to 4096×4096, with presets, and **resize** later with an anchor for which edge stays put. Drawing takes about 1 ms a frame even on a 4096×4096 canvas: painting, undo, structural steps and frame changes redraw only what changed, sparse layers cost only their own area, big redraws and exports use every core, undo snapshots share unchanged pixels, and autosave runs in the background ([speed on big canvases](docs/manual/22-speed.md)).
- **Open PNGs** to edit them. You can drag and drop files onto the window or pass them on the command line, and **Open recent** remembers your last 10 files.
- **Never lose work:** you're asked before unsaved changes are discarded, and an autosave for every tab brings your work back after a crash.
- **Command palette** (<kbd>Ctrl</kbd>+<kbd>K</kbd>): find and run any of over a hundred commands by typing a few letters of its name, with recent commands first. Star the ones you use most to pin them to a **quick bar**, and press <kbd>F11</kbd> for **focus mode**: just the canvas, full screen.

<p align="center">
    <img src="docs/manual/images/command-palette.png" alt="The command palette with &quot;pal&quot; typed, listing the Image › Palette commands, and a quick bar of pinned commands above the tabs." width="700">
</p>

- **Preferences:** rebind any shortcut, set autosave, undo memory, the grid, the checkerboard and the mouse wheel, and use **pen pressure** for brush size.
- **Undo history panel:** every step by name (the tool, the script, or what changed); click one to jump back or forward to it.
- **Make it yours:** dark, light or custom themes; tools, side panel and timeline on whichever side you like, with the side panel's sections in your order; <kbd>Tab</kbd> hides the panels; an **interface size** from 50% to 300%. Every menu, tooltip, dialog and message is also in German, Spanish and French, and dialogs work from the keyboard (<kbd>Tab</kbd>, <kbd>Enter</kbd>, <kbd>Esc</kbd>).

<p align="center">
    <img src="docs/manual/images/custom-theme.png" alt="A custom theme in German, rearranged: the timeline at the top, the tools on the right, and the side panel on the left." width="700">
</p>

<p align="center">
    <img src="docs/manual/images/tabs.png" alt="Three files open in tabs: potion in front, slime with unsaved changes, and tileset." width="700">
</p>

### 🌈 Colour and palettes

- **Adjustments:** hue/saturation, brightness/contrast, curves (per channel) and invert, previewed live, on a cel, a layer, everything or just the palette.
- **Ramp generator:** a dark-to-light ramp from any colour, with hue shifting (cool shadows, warm highlights), added to the palette as your shading ramp.
- **Every ramp at once:** the Shading ink finds the ramps in your palette and steps each pixel along its own. **Hue-shift shading** turns flat-shaded art's shadows cooler and highlights warmer.
- **Shading brush:** Shift+click a ramp of swatches, then paint to step pixels one colour lighter or darker along it, never leaving your palette.
- **Indexed mode:** every pixel is a palette colour. Edit a swatch and the art follows; load another palette for an instant **palette swap**.
- **Replace colour** across a cel, a layer's frames or the whole document, with tolerance.
- **Reduce colours:** bring a painting, photo or messy sprite down to the best N colours (median cut refined by k-means), optionally dithered; they become the palette.
- **Palette from an image:** the best 2 to 64 colours of any photo, painting or screenshot, with a live slider.
- **Colour-blindness checks:** see the canvas as with protanopia, deuteranopia or tritanopia, or in greyscale, and **Check palette** lists colours that are hard to tell apart, for anyone or for colour-blind players.

<p align="center">
    <img src="docs/manual/images/colour-vision.png" alt="An apple tree seen with deuteranopia: the red apples and green leaves become near-identical olive tones." width="700">
</p>

- **Colour variants:** the same sprite in other colours (red team and blue team, health and poison potions) as named swaps saved with it. Redraw the sprite and every variant follows; sync, live preview, Export animation and `--export --variant` all write them beside the original.

<p align="center">
    <img src="docs/manual/images/variants-dialog.png" alt="The Colour variants dialog: the poison variant of the potion, each colour and what it becomes." width="700">
</p>
- **Palettes from anywhere:** download any of [Lospec](https://lospec.com/palette-list)'s thousands of palettes by name, or load `.gpl`, `.pal`, `.hex` and palette images. The palette is saved with the document, and palette changes undo.

<p align="center">
    <img src="docs/manual/images/gradient.png" alt="A dithered sky gradient through a five-colour blue ramp behind the potion sprite." width="700">
</p>

### 🔁 Coming from Aseprite

- **Open and save `.aseprite` and `.ase` files** directly: layers and groups with their blend modes, frames, timing, cel opacity, linked cels, tags, slices, tilemaps with their tilesets and palette all come across, and every blend mode gives the same pixels as Aseprite. Tested against 39 real Aseprite files from open-source projects. Anything without an equivalent is reported, not refused.
- **Import animated GIFs** frame by frame with their timing, and **sprite sheets** by a grid or by their Aseprite JSON.
- **Batch export from the command line**: `pixel-forge --export --as sheet --json --split-tags -o build/ art/*.aseprite` turns a folder of art into sheets for your game, in a build script or CI.

<p align="center">
    <img src="docs/manual/images/import-sheet.png" alt="The Import sprite sheet dialog cutting a 192×64 image into 32×32 frames." width="700">
</p>

### 🧱 Tilemaps

- **Tilemap layers:** draw each tile once and place it anywhere. Edit one copy and every copy changes, in every frame, or make a variation as a new tile.
- **Convert any layer** into tiles: identical cells are stored once, so an existing tileset or level becomes a tilemap in one step.
- **Flipped and turned tiles:** place a tile mirrored or rotated; mirrored cells are the same tile, and editing it changes them all.
- **Auto-tiling terrains:** paint a lake, path or wall and each cell picks the edge tile that joins its neighbours. One click makes a 16-tile starter set from any tile.
- **Export to Tiled** (`.tmj` plus tileset PNGs), which loads in Tiled, Godot, Unity, Defold, GameMaker and Phaser.

<p align="center">
    <img src="docs/manual/images/tilemap.png" alt="A meadow built from 8 by 8 tiles: a stone wall, grass, a dirt path and a pond, with the tiles panel showing the four tiles." width="700">
</p>

### 🧩 Scripting

- **Scripts in [Rhai](https://rhai.rs)** read and paint pixels, draw lines, boxes and ellipses, flood fill, blend see-through colours, write text in the built-in pixel fonts, copy cels, select, add tags and slices, place tilemap tiles, add layers and frames, and change the palette, as one undo step.
- **Share helpers between scripts:** `import "kit";` brings in `kit.rhai` from the same folder, so a palette, a font or how your buttons look lives in one place.
- **A script editor** inside the app: highlighted code with line numbers, templates to start from, the script's params as live controls, a searchable reference you click to insert, and a console. <kbd>Ctrl</kbd>+<kbd>Enter</kbd> runs it, and each run can replace the last, so you can tweak and rerun.
- **Live preview:** the canvas shows what a script would do as you type and move its params, before anything is applied.
- **Suggestions as you type:** after `sprite.` and `params.`, and for the colour functions and keywords.
- **Share and install scripts:** copy or export one; install from a link (raw, GitHub file or gist) or a file, or drop it on the window. It opens in the editor to read first, and nothing runs until you say so.

<p align="center">
    <img src="docs/manual/images/script-editor.png" alt="The script editor beside the canvas: highlighted code, params, the reference and the console, with the stripes it drew on the potion." width="700">
</p>

- **A Scripts menu** of your own scripts and six examples (invert, drop shadow, grayscale, checkerboard, palette report, noise), plus <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>R</kbd> to repeat the last one.
- **Script dialogs:** a script lists its settings in `// param:` lines (numbers, colours, choices, checkboxes, text) and Pixel Forge asks for them before it runs.
- **Plugins:** a script with `// on: save` (or open, draw, new-frame, new-layer) runs by itself when that happens. Switch each one on or off in Scripts → Plugins.
- **Sandboxed:** scripts can't write files or use the network, read nothing but the scripts they import from their own folder, and runaway loops are stopped.
- **From the command line:** `pixel-forge --script shadow.rhai hero.pxf --param dx=2 -o hero.png` in a build pipeline, or `--new 320x180` to start from a blank canvas.

### 🔀 Git and game engines

- **Text projects** keep each image as rows of characters with a colour key, so `git diff` and pull requests show the pixels that changed, and git can merge edits to different frames.
- **Sync to game:** saving also exports into your game's folders. **Godot** gets a sheet plus a `SpriteFrames` resource with an animation per tag, ready for an `AnimatedSprite2D`. **Unity** gets a sheet plus an importer that slices it into sprites and makes an animation clip per tag and an animator controller. Other engines get a sheet with Aseprite-format JSON.
- **Normal maps:** generate one from the art or paint it with a normal picker, preview 2D lighting on the canvas with a light that follows the pointer, and export `_n.png` beside every sheet.

<p align="center">
    <img src="docs/manual/images/lighting.png" alt="The potion lit from its upper left by the lighting preview, shaded round by its generated normal map." width="700">
</p>

- **Live mode** exports a moment after each change, and `pixel-forge --sync art/*.pxf` runs every project's sync in CI.
- **Live preview in a running game:** with the Godot add-on (one button installs it), the game you're running swaps in your art a moment after each stroke: no saving, no restart, the animation keeps playing.

<p align="center">
    <img src="docs/manual/images/live-game.gif" alt="A Godot game running: the red ball bounces, then turns blue mid-bounce when it's recoloured in Pixel Forge, and the game keeps running." width="480">
</p>

```diff
       "..jjjjjjjj..",
-      "..jj0jj0jj..",
-      "..jjjjjjjj..",
+      "..jjjjj0jj..",
+      "..jj0jjjjj..",
       "..jjbbbbjj..",
```

<p align="center">
    <img src="docs/manual/images/sync.png" alt="The Sync to game dialog: a Godot SpriteFrames target and a 4× sprite sheet, with live export on." width="700">
</p>

### 🤝 Live collaboration

- **Draw together** on the local network: host a document from **File → Collaborate…**, and others join with your address and a six-character code. Follow someone's view, chat, and see each other's selections and layers. You see each other's strokes grow as they're drawn, every layer, frame, tag or palette change reaches everyone at once, and everyone's pointer shows with their name. The host's order settles any clash, so everyone always ends up with the same picture.

<p align="center">
    <img src="docs/manual/images/collaborate.gif" alt="A shared session seen from the host's screen: Sam, Jo and Priya's pointers move over the canvas with name tags while the roof, moon, fence, tree, door and window grow stroke by stroke as they're drawn; the Collaborate window lists all four people with the session code." width="700">
</p>

### 🌐 In the browser

- **The same editor, compiled to WebAssembly**, with nothing to install. Open files with the browser's picker, and Save or Export downloads them.
- **Preferences, shortcuts and autosave recovery** are kept in the browser, and it asks before you leave with unsaved work.
- **Every release includes the web build** as a zip of static files to host anywhere. Add `?demo` to the address to start with the demo sprite.

### 🎞️ Layers and animation

- **A timeline grid** with layers as rows and frames as columns. Layers have visibility, lock, opacity and names, and can be duplicated, reordered and merged.
- **Layer groups** that nest and fold, and hide, lock, fade, move or flatten their layers together.
- **19 blend modes** (multiply, screen, overlay, colour dodge, hue and the rest), the same as Aseprite's to the pixel, for shading and lighting on their own layers.

<p align="center">
    <img src="docs/manual/images/groups.png" alt="A slime in a Character group with a Multiply shading layer, a Lights group with a Screen glow, and a folded, hidden Sketches group." width="700">
</p>

- **Linked cels:** draw a background once and link it through every frame. Each cel also has its own opacity.
- **Tags** name parts of an animation (walk, jump, attack) and loop forward, in reverse or ping-pong, with repeat counts.
- **Move blocks of cels** in time by dragging them along the timeline.
- **Tweening:** fill the frames between two keys with the art moving and fading, with linear or eased timing.

<p align="center">
    <img src="docs/manual/images/tween.gif" alt="A kite tweened across seven frames with ease in-out, played back and forth with onion skin: it speeds up and slows down, its shadow sliding along the ground." width="700">
</p>

- **Playback** of any tag (or just the selected frames) at real speed, a floating **preview window** that plays while you draw, and **onion skin** of up to three frames each way, fading with distance.
- **Rigging:** give parts pivots and turn them with the **Pose** tool. Bones nest by layer group, and **Tween poses** fills in the frames between two poses (RotSprite keeps turned lines clean).

<p align="center">
    <img src="docs/manual/images/rig.gif" alt="A pixel-art figure waving: the arm is drawn once, rigged at the shoulder and elbow, and posed and tweened." width="400">
</p>

- **Animation helpers:** add a **smear frame** (stretched or multiples) between two poses, work out **lip sync** from a typed line of dialogue (timed to a WAV voice track, shown as a waveform under the timeline and played along) using your mouth shapes, and **outline** a layer on every frame at once.

<p align="center">
    <img src="docs/manual/images/lip-sync.gif" alt="A pixel-art face saying &quot;Hello! Welcome to Pixel Forge.&quot;, its mouth shapes worked out from the typed line." width="400">
</p>

- **Timing curves:** set a run of frame durations along an ease-in, ease-out or ease-in-out curve, for falls that speed up and landings that settle.

<p align="center">
    <img src="docs/manual/images/animation.gif" alt="A bouncing ball played through its six frames: the canvas shows each frame with onion skin, and the timeline highlights the frame under the Fall, Land and Rise tags." width="700">
</p>

### ↩️ Undo and export

- **Undo everything:** every stroke, shape, fill, move, flip, resize, and layer, frame, cel or tag change is one step. The last 200 steps are kept, up to 256 MB.
- **PNG export** at 1× to 16×, scaled with hard pixel edges and keeping transparency.
- **Smooth upscaling** with Scale2x/Scale3x for any export (and `--smooth`): diagonal steps rounded off, using only the colours already in the art.

<p align="center">
    <img src="docs/manual/images/upscale.png" alt="The same gem exported at 6×: blocky on the left, rounded with Smooth on the right." width="528">
</p>
- **Animated GIF, PNG and WebP** export of any tag, in its loop direction, with each frame's timing. APNG and WebP keep full colour and soft transparency.
- **Sprite sheets** in a grid or packed tightly, trimmed, padded and extruded, with **JSON in Aseprite's format**, so existing importers for Godot, Unity, GameMaker and Phaser read the frames, durations, tags and slices.
- **Slices:** named regions with 9-slice centres for stretchy UI and pivots for placing sprites, in the JSON and exported as their own PNGs.

## Example: a game made with Pixel Forge

[**Gloamwick**](examples/gloamwick) is a short, complete Godot 4 platformer whose art was all made with Pixel Forge's scripting. Your lantern is your only light, and its oil is running out. Fight your way through with a sword and a bow, but mind your arrows. It has two levels, a title screen, options, pause, game over and an ending. Open `examples/gloamwick/project.godot` in Godot 4.4+ and press Play.

<p align="center">
    <img src="examples/gloamwick/docs/gameplay.gif" alt="Gloamwick being played: the hooded hero runs and jumps across grassy ledges over water at dusk, cuts down slimes, shoots a bat, collects coins, a gem and arrows, lights a lantern post and opens the chest at the end of the level." width="640">
</p>

The game loads Pixel Forge's exports directly: sprite sheets with Aseprite-format JSON become animations, the tileset becomes a Godot `TileSet`, the UI kit becomes a theme, and an exported bitmap font labels the menus. The art also stands alone as an asset kit you can use in your own games:
- an animated hero (with sword and bow attacks), a slime, a bat, a coin, a campfire, a sword slash and an arrow;
- a 24-tile tileset and item icons;
- a UI kit of panels, buttons, checkboxes, sliders, a dialogue box and bars;
- parallax backgrounds, a logo, banners and a bitmap font;
- title, pause, options, game-over and HUD mock-up screens.

It comes as `.pxf` projects to open and edit, game-ready exports, and the scripts that drew it all, sharing one `kit.rhai`.

<p align="center">
    <img src="examples/gloamwick/export/screens/title.gif" alt="Gloamwick's title mock-up, animated: a hooded hero by a flickering campfire under a twinkling dusk sky, the logo, and a wooden menu panel with New Game highlighted." width="640">
</p>

<p align="center">
    <img src="examples/gloamwick/export/screens/hud@3x.png" alt="A Gloamwick level built from the kit's tiles: grassy ledges over water, a lantern post, a slime, a bat, a coin arc and the HUD with hearts, lantern oil and counters." width="640">
</p>

| Hero | Slime | Bat | Coin |
| --- | --- | --- | --- |
| ![The hero running](examples/gloamwick/export/previews/hero-run.gif) | ![The slime bouncing](examples/gloamwick/export/previews/slime-idle.gif) | ![The bat flapping](examples/gloamwick/export/previews/bat-fly.gif) | ![The coin spinning](examples/gloamwick/export/previews/coin-spin.gif) |

## User manual

The features above are the short version. The **[user manual](docs/manual/README.md)** takes each one in turn: what it's for, a diagram of how it works, the algorithm in pseudocode, screenshots, and step-by-step instructions, with tips at the end.

| | | |
| --- | --- | --- |
| [Getting started](docs/manual/01-getting-started.md) | [Projects and files](docs/manual/02-projects-and-files.md) | [The canvas](docs/manual/03-canvas.md) |
| [Drawing](docs/manual/04-drawing.md) | [Fills and shapes](docs/manual/05-fills-and-shapes.md) | [Mirror drawing](docs/manual/06-mirror.md) |
| [Colour](docs/manual/07-colour.md) | [Selections and the clipboard](docs/manual/08-selections.md) | [Layers and animation](docs/manual/09-layers-and-animation.md) |
| [Undo and redo](docs/manual/10-undo.md) | [Exporting](docs/manual/11-exporting.md) | [Keyboard shortcuts](docs/manual/12-shortcuts.md) |
| [Importing](docs/manual/13-importing.md) | [Preferences and shortcuts](docs/manual/14-preferences.md) | [Tilemaps](docs/manual/15-tilemaps.md) |
| [Scripting](docs/manual/16-scripting.md) | [Git and game engines](docs/manual/17-git-and-game-engines.md) | [In the browser](docs/manual/18-in-the-browser.md) |
| [Slices](docs/manual/19-slices.md) | [Drawing aids](docs/manual/20-drawing-aids.md) | [Normal maps and lighting](docs/manual/21-normal-maps-and-lighting.md) |
| [Speed](docs/manual/22-speed.md) | [Text](docs/manual/23-text.md) | [Live collaboration](docs/manual/24-collaboration.md) |
| [Command palette and focus mode](docs/manual/25-commands-and-focus.md) | [Rigging and posing](docs/manual/26-rigging.md) | |

## Keyboard shortcuts

`Ctrl` is <kbd>⌘</kbd> on macOS. The [full list](docs/manual/12-shortcuts.md) is in the manual.

| Key | Tool | | Shortcut | Action |
| --- | --- | --- | --- | --- |
| <kbd>B</kbd> | Pencil | | <kbd>Ctrl</kbd>+<kbd>Z</kbd> | Undo |
| <kbd>E</kbd> | Eraser | | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Y</kbd> | Redo |
| <kbd>G</kbd> | Fill | | <kbd>Ctrl</kbd>+<kbd>X</kbd> / <kbd>C</kbd> / <kbd>V</kbd> | Cut, copy, paste |
| <kbd>L</kbd> | Line | | <kbd>Ctrl</kbd>+<kbd>A</kbd> / <kbd>Ctrl</kbd>+<kbd>D</kbd> | Select all, deselect |
| <kbd>U</kbd> | Rectangle | | <kbd>Ctrl</kbd>+<kbd>S</kbd> / <kbd>Ctrl</kbd>+<kbd>O</kbd> / <kbd>Ctrl</kbd>+<kbd>N</kbd> | Save, open, new |
| <kbd>O</kbd> | Ellipse | | <kbd>Ctrl</kbd>+<kbd>E</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd> | Export PNG again, export animation |
| <kbd>I</kbd> | Eyedropper | | <kbd>[</kbd> <kbd>]</kbd> | Brush size |
| <kbd>M</kbd> / <kbd>Q</kbd> / <kbd>W</kbd> | Select, lasso, magic wand | | <kbd>X</kbd> | Swap colours |
| <kbd>H</kbd> | Pan | | <kbd>0</kbd> / <kbd>#</kbd> | Fit to window, toggle grid |
| <kbd>D</kbd> | Gradient | | <kbd>P</kbd> / <kbd>,</kbd> <kbd>.</kbd> | Play, previous / next frame |
| <kbd>C</kbd> | Slice | | <kbd>Ctrl</kbd>+<kbd>K</kbd> / <kbd>F11</kbd> | Command palette, focus mode |
| <kbd>J</kbd> | Pose | | | |

## Getting started

### Download

Each [release](https://github.com/Jarryd-W-Hoffman/pixel-forge/releases) has builds for **Linux** (x86-64), **Windows** (x86-64), **macOS** (Apple silicon) and the **web** ([in the browser](docs/manual/18-in-the-browser.md)). On Linux, extract the archive and run `./scripts/install.sh`: it adds Pixel Forge to your app launcher with its icon, and makes `.pxf` files open in it. The [getting started guide](docs/manual/01-getting-started.md#install) has the details for every platform.

### Build from source

#### Requirements

- **[Rust](https://rustup.rs)**, stable toolchain, 1.95 or newer (egui needs it).
- **Linux:** a Wayland or X11 desktop. Building on a fresh Debian or Ubuntu install may need `sudo apt install libwayland-dev libxkbcommon-dev`.
- **Windows and macOS:** nothing extra. Pixel Forge is developed on Linux; CI builds and smoke-tests it on Windows and macOS too.

#### Install and run

```bash
git clone https://github.com/Jarryd-W-Hoffman/pixel-forge.git
cd pixel-forge
./scripts/install.sh       # Linux: build, add to the launcher (~/.local, no sudo)
cargo run --release        # or just run it
```

The first build downloads and compiles the dependencies, which takes a few minutes. After that, it starts in well under a second. The release binary is about 12 MB, self-contained, and can be copied anywhere on your `PATH`. `./scripts/install.sh --uninstall` removes everything the script installed.

## How it's built

| Layer | Technology |
| --- | --- |
| Language | [Rust](https://www.rust-lang.org), stable, 2021 edition |
| Window and UI | [eframe / egui](https://github.com/emilk/egui) 0.38, the OpenGL (glow) renderer, native Wayland and X11 |
| Images | [`image`](https://crates.io/crates/image) for PNG and GIF reading, [`gif`](https://crates.io/crates/gif) for writing animated GIFs |
| Aseprite files | Read directly from the [published spec](https://github.com/aseprite/aseprite/blob/main/docs/ase-file-specs.md), no extra dependency |
| File dialogs | [`rfd`](https://crates.io/crates/rfd) through the XDG desktop portal (no GTK needed) |
| Lospec downloads | [`ureq`](https://crates.io/crates/ureq) with [`rustls`](https://crates.io/crates/rustls) on `ring`, so no OpenSSL or cmake |
| Projects | [`serde`](https://serde.rs) JSON, gzipped with [`flate2`](https://crates.io/crates/flate2), pixels as base64 |

```mermaid
flowchart TD
    main["main.rs<br/>command line, window,<br/>event loop"] --> app["app.rs<br/>state, panels, menus, shortcuts"]
    app --> canvas["canvas.rs<br/>view transform, rendering,<br/>pointer routing"]
    app --> panels["panels.rs<br/>timeline grid, preview window"]
    panels --> timeline["timeline.rs<br/>layer, frame, cel + tag ops"]
    timeline --> cels["cels.rs + tween.rs<br/>moving cels, tweening"]
    timeline --> anim["anim.rs<br/>onion skin, tag loops, playback"]
    canvas --> anim
    anim --> document
    app --> files["files.rs + dialogs.rs<br/>new, open, save, resize,<br/>autosave, unsaved prompt"]
    files --> import["import.rs<br/>open any file: GIF,<br/>sheets by grid or JSON"]
    import --> ase["ase.rs<br/>Aseprite reader"]
    import --> io["io.rs<br/>.pxf, PNG import/export,<br/>GIF, APNG, WebP"]
    files --> asewrite["ase_write.rs<br/>Aseprite writer"]
    io --> sheet["sheet.rs<br/>sheet layout: trim, pack,<br/>padding, Aseprite JSON"]
    io --> upscale["upscale.rs<br/>Scale2x/Scale3x<br/>smooth export"]
    main --> cli["cli.rs<br/>--export batch export,<br/>--script, --sync, --layout"]
    files --> sync["sync.rs + sync_ui.rs<br/>export on save, Godot SpriteFrames,<br/>Unity importer"]
    sync --> live["live.rs + live_ui.rs<br/>live link to running games<br/>(Godot add-on)"]
    app --> collab["collab.rs + collab_ui.rs<br/>live collaboration: host/join,<br/>pixel runs, snapshots, pointers"]
    app --> variants["variants.rs + variants_ui.rs<br/>reduce colours, colour variants"]
    document --> parallel["parallel.rs<br/>compositing and exports<br/>on every core"]
    sync --> variants
    canvas --> normals["normals.rs<br/>normal maps, lighting preview"]
    app --> tilemap["tilemap.rs + tilemap_ui.rs<br/>tilesets, flips, tile mode,<br/>Tiled export"]
    tilemap --> terrain["terrain.rs<br/>auto-tiling terrains"]
    app --> script["script.rs + script_ui.rs<br/>Rhai engine, sprite API,<br/>Scripts menu"]
    script --> params["script_params.rs<br/>param: lines, dialog"]
    script --> plugins["plugins.rs<br/>on: events, queue"]
    cli --> import
    files --> settings["settings.rs<br/>recent files, prefs,<br/>autosaves"]
    app --> tabs["tabs.rs<br/>open files, switching"]
    app --> platform["platform.rs + web.rs<br/>desktop or browser:<br/>files, storage, downloads"]
    app --> keymap["keymap.rs + prefs.rs<br/>shortcuts, Preferences"]
    app --> look["look.rs + i18n.rs<br/>themes, layout, translations"]
    app --> historyui["history_ui.rs<br/>undo history panel"]
    app --> scripted["script_editor.rs<br/>script editor: highlighting,<br/>templates, reference, console"]
    scripted --> scriptmore["script_preview.rs, script_complete.rs,<br/>script_share.rs: live preview,<br/>suggestions, install and share"]
    script --> scriptapi["script_api.rs<br/>drawing, selection, tags,<br/>slices, tilemaps"]
    canvas --> edit["edit.rs<br/>tool gestures, selection,<br/>clipboard, flips"]
    edit --> raster["raster.rs<br/>lines, shapes, stamps,<br/>flood fill"]
    edit --> selection["selection.rs<br/>masks, lasso, wand,<br/>floating pixels"]
    edit --> transform["transform.rs<br/>RotSprite, Scale2x,<br/>quarter turns, outline"]
    edit --> history["history.rs<br/>undo patches"]
    edit --> document["document.rs<br/>layers, frames, cels,<br/>image pool, tags"]
    document --> groups["groups.rs + blend.rs<br/>nesting, moves, isolated<br/>compositing, 19 blend modes"]
    edit --> slices["slices.rs + slices_ui.rs<br/>slices, 9-slice, pivots,<br/>slice tool"]
    selection --> document
    history --> document
    app --> tools["tools.rs<br/>tool catalogue + options"]
    edit --> textui["text_ui.rs + text.rs<br/>Text tool, pixel fonts,<br/>.bdf/.ttf/.otf, layout"]
    app --> colour["colour.rs<br/>palette edits, indexed mode,<br/>replace colour, gradients"]
    colour --> palette["palette.rs<br/>palette files, Lospec,<br/>nearest colour, Bayer"]
    edit --> colour
    app --> icons["icons.rs<br/>painted pixel icons"]
    main --> appicon["appicon.rs<br/>app icon, --write-icons"]
```

The design keeps **pure logic apart from the UI**. `raster`, `document`, `groups`, `blend`, `slices`, `sheet`, `ase_write`, `brushes`, `strokes`, `paths`, `adjust`, `ramp`, `aids`, `text`, `guides`, `references`, `history`, `selection`, `palette`, `anim`, `io`, `ase`, `import`, `cli`, `colour`, `transform` and `settings` know nothing about egui, and they carry most of the unit tests. `edit` turns pointer gestures into document changes, and it's tested by driving the real tools with simulated presses and drags. The UI modules only route input and paint.

Each frame works like this:

```mermaid
sequenceDiagram
    participant OS as Window system
    participant App as app.rs
    participant Canvas as canvas.rs
    participant Edit as edit.rs
    participant Doc as Document
    participant GPU as Texture
    OS->>App: input events
    App->>App: shortcuts, menus, side panels
    App->>Canvas: show(ui)
    Canvas->>Canvas: zoom / pan
    Canvas->>Edit: press / drag / release (pixel coords)
    Edit->>Doc: write pixels, set dirty
    Canvas->>Doc: composite() if dirty (+ onion skin)
    Canvas->>GPU: upload once, draw with nearest filtering
```

The canvas is a single texture, re-uploaded only when pixels change and drawn with nearest-neighbour filtering. That keeps zooming crisp and cheap. The grid, marquee, mirror guides and brush outline are drawn as vector shapes on top.

### Why Rust and egui?

For a small creative tool, startup time and responsiveness *are* the user experience. A native binary built with egui starts instantly, uses little memory, and has no runtime or browser to ship. Rust's ownership rules also make it hard to get undo wrong, which matters in an editor: an edit can't quietly alias a buffer it's meant to have copied.

egui is **immediate-mode**: the whole interface is redrawn from the app's state each frame. A tool-heavy UI ends up as plain code with no widget tree to keep in sync. The trade-offs are honest ones:

- **It doesn't look native.** egui draws its own widgets, so menus and buttons look the same on every platform rather than matching the OS.
- **Accessibility is limited** compared with native toolkits. Pixel Forge is built without egui's accessibility feature for now, to keep the build small.
- **It's still pre-1.0.** egui changes its API between releases (0.38 replaced `App::update` with `App::ui`), so upgrades take some work.

For a focused pixel editor, those are good trades.

## Roadmap

Pixel Forge is built in milestones, each a pull request:

| Milestone | What it adds | Status |
| --- | --- | --- |
| M0 | Window, canvas, zoom and pan, pencil and eraser, PNG export | ✅ Done |
| M1 | Fill, shapes, eyedropper, selections, clipboard, mirroring, pixel-perfect pencil | ✅ Done |
| M2 | Saving and opening projects (`.pxf`), new canvas sizes, resize, autosave and recovery, recent files, palette files | ✅ Done |
| M3 | Layers (visibility, opacity, lock, reorder, merge), animation frames, onion skin, playback, GIF and sprite-sheet export | ✅ Done |
| M4 | App icon, About dialog, command-line options, release builds for Linux, Windows and macOS, desktop launcher and `.pxf` file type | ✅ Done |
| M5 | Animation workflow: a layers × frames timeline, per-cel opacity, linked cels, tags with forward, reverse and ping-pong loops, a preview window, and sprite sheet + JSON export in Aseprite's format | ✅ Done |
| M6 | Switching made painless: open `.aseprite` / `.ase` files, import GIFs and sprite sheets, batch export from the command line | ✅ Done |
| M7 | Colour: indexed (palette) mode, a shading brush that walks palette ramps, replace colour, dithered gradients, Lospec palettes | ✅ Done |
| M8 | Selection and transform: lasso, magic wand, RotSprite rotate and scale, outline, tiled preview for seamless textures | ✅ Done |
| M9 | Comfort: tabs for several files, preferences and rebindable shortcuts, pen pressure, canvases beyond 1024 px | ✅ Done |
| M10 | Tilemap layers, and a scripting and plugin API | ✅ Done |
| M11 | Git and game engines: text projects with readable diffs, sync to Godot and other engines on save or live | ✅ Done |
| M12 | Runs in the browser: a WebAssembly build with files through the browser, published with each release | ✅ Done |
| M13 | Layer groups and blend modes (kept when opening `.aseprite`), and slices: named regions with 9-slice centres and pivots, in the JSON export | ✅ Done |
| M14 | Working alongside Aseprite: save `.aseprite` files, sprite sheet trim, padding and packing, APNG and WebP export | ✅ Done |
| M15 | Brushes and tools: custom brushes from a selection, square and angled brush shapes, spray, contour, polygon, curve, blur and jumble; lock-alpha, behind and copy inks | ✅ Done |
| M16 | Colour: hue/saturation, brightness/contrast and curves adjustments, and a palette ramp generator with hue shifting | ✅ Done |
| M17 | Drawing aids: reference layers, a custom grid with snapping, rulers and guides, non-square pixels | ✅ Done |
| M18 | Tilemaps 2: flipped and rotated tiles, and auto-tiling with terrain rules | ✅ Done |
| M19 | Animation 2: moving several cels at once, tag repeat counts, and tweening cels with easing | ✅ Done |
| M20 | Scripting 2: dialogs for scripts, and plugins that react to events | ✅ Done |
| M21 | Game engines 2: a Unity importer, and normal maps with a lighting preview | ✅ Done |
| M22 | Comfort 2: an undo history panel, light and custom themes, rearrangeable panels, translations | ✅ Done |
| M23 | Script editor: write, check, run and save scripts inside the app, with templates, live params, a reference and a console | ✅ Done |
| M24 | Scripting 3: live preview, more API (drawing, selections, tags, slices, tilemaps, cels), suggestions as you type, sharing and installing scripts | ✅ Done |
| M25 | Finishing touches: every tooltip, dialog and message translated (German, Spanish, French), interface size, Enter and Tab in dialogs | ✅ Done |
| M26 | Live preview in a running game: a live link and a Godot add-on that swaps in the art as you draw | ✅ Done |
| M27 | Reduce colours (median cut + k-means) and colour variants: named swaps saved with the sprite and exported beside it | ✅ Done |
| M28 | Speed pass: a frame-by-frame speed report, parallel compositing and exports, copy-on-write undo snapshots, background autosave, partial redraw on undo | ✅ Done |
| M29 | Real Aseprite files: 39 files from open-source projects in the tests, checked against Aseprite's renders; Aseprite tilemap layers open and save as tilemaps; animated GIFs in the manual | ✅ Done |
| v1.0 | Release: every test runs on Linux, Windows and macOS before publishing; version 1.0.0 | ✅ Done |
| M30 | Drawing extras: Text tool (pixel fonts, .bdf/.ttf/.otf), Dither ink, radial and kaleidoscope symmetry, isometric grid and 2:1 lines, smooth Scale2x/3x export | ✅ Done |
| M31 | Live collaboration: host or join a session on the local network with a code; strokes, layers and pointers shared live | ✅ Done |
| M32 | Collaboration follow, chat and presence; deeper onion skin, timing curves, loop selected frames; palette from image, colour-vision preview, palette check | ✅ Done |
| v1.1 | Release: text, dither, symmetry and isometric aids, live collaboration, timing curves and palette tools; version 1.1.0 | ✅ Done |
| M33 | Usability: a command palette for every command, a quick bar of pinned commands, and full-screen focus mode | ✅ Done |
| M34 | Brush dynamics: spacing, scatter, size and colour jitter, random flips, and custom brushes that turn with the stroke; presets for dotted lines, foliage, stars and chains | ✅ Done |
| M35 | Mirror across a curve you draw: strokes reflected as strokes of their own, shapes sampled backwards so they have no holes | ✅ Done |
| M36 | Animation helpers: smear frames (stretched or multiples), lip sync from typed dialogue, and outlining a layer on many frames at once | ✅ Done |
| M37 | Sound for lip sync: WAV import, a waveform row in the timeline, playback with the animation, and mouth timing from the voice's loudness | ✅ Done |
| M38 | Rigging: pivots on layers and groups, the Pose tool, poses saved per cel, Tween poses with easing | ✅ Done |
| M39 | Ramps: shading along every ramp found in the palette, and hue-shift shading for art already drawn | ✅ Done |
| M40 | Speed on big canvases: redraw only what a structural step or frame change altered, blend each layer only inside its bounds, shared blank cels, parallel texture conversion, rigged parts posed at their own size | ✅ Done |
| v1.2 | Release: command palette and quick bar, brush dynamics, curve mirror, animation helpers, sound for lip sync, rigging, palette ramps and hue-shift shading, faster big canvases; version 1.2.0 | ✅ Done |
| M41 | Scripting fixes from making a real asset kit: `import` other scripts from the script's folder (and Rhai's own file access closed off), text in the built-in fonts, blending, `--new WxH` from the command line, deeper nesting; the Gloamwick example kit | ✅ Done |
| M42 | Gloamwick polish: dithered skies and solid lettering, an animated title, a level built from the tileset, more tiles, hero fall and hurt frames, the lantern theme; `CLEAR`, `params` and `event` inside script functions | ✅ Done |
| M43 | Gloamwick becomes a playable Godot 4 game: two levels, sword and bow combat with ammo, menus, options, saving, sounds made in code, a headless self-test; game art (attack frames, slash, arrows, parallax layers, logo, banners, bitmap font) | ✅ Done |
| M44 | Dogfooding: play mode (`PF_PLAY`) drives the real app from a script; fixes from using it: Esc puts a moved selection back, layer rename finishes on Enter, the canvas no longer jumps when tools change, autosave after a 3 s pause, a message when no file dialog can open, Outline previews and opens beside the canvas with a dark default, undo restores the selection, a visible grid on dark canvas, a steady timeline, clearer Shading help | 🚧 In progress |
| Later | Publish the browser version on GitHub Pages: needs the repository public (free) or a paid plan for a private one. Turn on with Pages → GitHub Actions and the `PUBLISH_WEB` variable. Also run the four-platform release builds only for version tags, to save Actions minutes | 📋 Planned |

### Where Pixel Forge aims to be different

Matching established editors feature for feature is only half the goal. These are the places Pixel Forge means to be better, and they shape the milestones above:

- **Free and open source**, under the MIT license, for everyone to use, change and build on.
- **Runs in the browser too** ✅ M12. The [same editor](docs/manual/18-in-the-browser.md), compiled to WebAssembly, runs on the web with nothing to install.
- **Friendly to version control** ✅ M11. [Text projects](docs/manual/17-git-and-game-engines.md#text-projects) keep art readable in git diffs, so teams can review art changes like code.
- **Live game-engine sync** ✅ M11. [Sync to game](docs/manual/17-git-and-game-engines.md#sync-to-game) re-exports into a Godot (or any) project as you save, or live as you draw, so you see the sprite in the game straight away.

## Development

```bash
cargo test                                         # unit tests
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

CI runs all three on every push and pull request. The release workflow builds Linux, Windows and macOS binaries, runs every test on each of them, and smoke-tests the result before anything is published.

| Command | What it does |
| --- | --- |
| `cargo run` | Run a development build. Dependencies are optimised even in dev builds, so it stays responsive. |
| `trunk serve` | Run the [browser build](docs/manual/18-in-the-browser.md#build-it-yourself) at http://localhost:8094 (needs `rustup target add wasm32-unknown-unknown` and [trunk](https://trunkrs.dev)) |
| `PF_DEMO=1 cargo run` | Open the demo potion sprite instead of a blank canvas |
| `PF_SCENE=mirror cargo run` | Open one of the manual's screenshot scenes ([list](src/devshot.rs)) |
| `PF_PLAY=dir cargo run` | **Play mode**: drive the real app from a script, for dogfooding and bug reports. Append lines to `dir/commands.txt` (`click X Y`, `drag X1 Y1 X2 Y2`, `key Ctrl+S`, `type text`, `scroll X Y DY`, `answer PATH` for the next file dialog, `wait N`, `shot NAME`, `quit`); results go to `dir/log.txt`, screenshots to `dir/NAME.png` ([commands](src/play.rs)) |
| `./scripts/screenshots.sh` | Re-render every screenshot in [`docs/manual/images`](docs/manual/images), and record the animated GIFs (scenes listed in `RECORDINGS` in `src/devshot.rs`; with `PF_GODOT=/path/to/godot`, the running-game clip too). With `xvfb` installed it renders into a virtual display, so it works with the screen locked. |
| `pixel-forge --export --as sheet --json -o build/ art/*.aseprite` | Batch export without a window ([options](docs/manual/11-exporting.md#batch-export-from-the-command-line)) |
| `pixel-forge --sync art/*.pxf` | Export each project to its [game-sync targets](docs/manual/17-git-and-game-engines.md#sync-to-game) |
| `pixel-forge --layout text art/*.pxf` | Rewrite projects as [text](docs/manual/17-git-and-game-engines.md#text-projects) (or `packed`) |
| `pixel-forge --write-icons DIR` | Write the app icon as PNGs from 16 to 512 px (the art is in [`src/appicon.rs`](src/appicon.rs)) |
| `git tag v0.2.0 && git push --tags` | Build every platform and publish a GitHub release ([workflow](.github/workflows/release.yml)) |

The screenshots in this README and the manual are **rendered by the app itself**. Each scene drives the real tools with simulated presses and drags, then saves the window with egui's screenshot command. Whenever the interface changes, re-run the script and every image is up to date. A unit test checks that every scene still builds.

### Contributing

Pull requests are welcome.

- Work on a feature branch, and keep commits small.
- Sign off every commit (`git commit -s`): the repository checks the [Developer Certificate of Origin](https://developercertificate.org).
- Every change comes with tests, and `cargo test`, `cargo clippy` and `cargo fmt --check` should pass before you open a PR.
- If you change the interface, update the screenshots with `./scripts/screenshots.sh`.

## License

Pixel Forge is open-source software licensed under the [MIT license](LICENSE).

The Aseprite test files in [`tests/fixtures/aseprite`](tests/fixtures/aseprite) come from [asefile](https://github.com/alpine-alpaca/asefile), also MIT licensed ([notice](tests/fixtures/aseprite/LICENSE-asefile)).
