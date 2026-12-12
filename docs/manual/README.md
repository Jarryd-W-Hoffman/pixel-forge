# Pixel Forge user manual

Everything Pixel Forge does, one feature at a time: what it's for, how it works (with a diagram and the algorithm in pseudocode), and how to use it, step by step. New to Pixel Forge? Start with **Getting started**, then dip into whatever you need.

![Pixel Forge with a 32×32 potion sprite open: the tool strip on the left, the canvas in the middle, and the palette and tool options on the right.](images/workspace.png)

## Contents

| | Page | What's in it |
| --- | --- | --- |
| 🎨 | [Getting started](01-getting-started.md) | Installing, a tour of the window, your first sprite |
| 💾 | [Projects and files](02-projects-and-files.md) | Tabs, new canvases, saving and opening, importing PNGs, resizing, autosave and recovery, the `.pxf` format |
| 🔍 | [The canvas](03-canvas.md) | Zooming, panning, fitting, the pixel grid, tiled preview, transparency, the status bar |
| ✏️ | [Drawing](04-drawing.md) | Pencil and eraser, brush shapes and custom brushes, brush dynamics (spacing, scatter, jitter, turning with the stroke), inks, spray, blur and jumble, pixel-perfect strokes, the eyedropper |
| 🔷 | [Fills and shapes](05-fills-and-shapes.md) | Fill with tolerance, dithered gradients, lines, curves, rectangles, ellipses, polygons and contours, Shift to constrain |
| 🦋 | [Mirror drawing](06-mirror.md) | Drawing symmetrically on the X axis, the Y axis or both, radially round the centre with an optional kaleidoscope, and across a curve you draw |
| 🌈 | [Colour](07-colour.md) | Primary and secondary colours, the palette, palette files and Lospec, shading ramps, the ramp generator, hue/saturation, brightness/contrast and curves, replace colour, indexed mode, reducing colours, palettes from images, colour-vision preview and palette checks, colour variants |
| ⬚ | [Selections, transforms and the clipboard](08-selections.md) | Rectangle, lasso and magic wand, add and subtract, moving, RotSprite rotate and scale, outline, cut/copy/paste |
| 🎞️ | [Layers and animation](09-layers-and-animation.md) | The timeline, layers, groups, blend modes, frames, timing curves, cels and links, moving cels, tweening, tags and repeats, playback (and looping selected frames), the preview window, onion skin, smear frames and lip sync |
| ↩️ | [Undo and redo](10-undo.md) | What counts as a step, the history panel, and how history stores changes |
| 📤 | [Exporting](11-exporting.md) | PNGs at 1× to 16× (optionally smoothed with Scale2x/3x), animated GIF, PNG and WebP, sprite sheets (trimmed, padded, packed), batch export from the command line |
| ⌨️ | [Keyboard shortcuts](12-shortcuts.md) | Every key, on one page |
| 🔁 | [Importing from other tools](13-importing.md) | Aseprite files, animated GIFs, sprite sheets by grid or JSON |
| ⚙️ | [Preferences, shortcuts and pen pressure](14-preferences.md) | Autosave, undo memory, grid, checkerboard, mouse wheel, themes, language, layout, rebinding any shortcut, pen pressure |
| 🧱 | [Tilemaps](15-tilemaps.md) | Tilemap layers, editing every copy of a tile, tile mode, flipped and turned tiles, auto-tiling terrains, Tiled export |
| 🧩 | [Scripting](16-scripting.md) | The script editor, Rhai scripts, script dialogs (params), plugins that run on events, the `sprite` API, the examples, running scripts from the command line |
| 🔀 | [Git and game engines](17-git-and-game-engines.md) | Text projects with readable diffs, syncing art into Godot and other engines on save, live preview in a running game |
| 🌐 | [In the browser](18-in-the-browser.md) | The WebAssembly build: opening, saving and autosave in a browser, what's desktop only, building it |
| ✂️ | [Slices](19-slices.md) | Named regions, 9-slice centres and pivots, in the sheet JSON and as their own PNGs |
| 📐 | [Drawing aids](20-drawing-aids.md) | Reference layers, a custom grid with snapping, an isometric grid, rulers and guides, non-square pixels |
| 💡 | [Normal maps and lighting](21-normal-maps-and-lighting.md) | Normal layers, generating and painting normal maps, the lighting preview, exporting `_n.png` |
| ⚡ | [Speed on big canvases](22-speed.md) | What to expect on big canvases, partial redraws, using every core, undo that shares pixels, background autosave, measuring it yourself |
| 🔤 | [Text](23-text.md) | The Text tool, the built-in pixel fonts, loading `.ttf`, `.otf` and `.bdf` fonts, size, spacing and alignment |
| 🤝 | [Live collaboration](24-collaboration.md) | Two or more people drawing on one document over the local network: live strokes, pointers, follow and chat |
| ⌨️ | [Command palette, quick bar and focus mode](25-commands-and-focus.md) | Find and run any command by typing, pin favourites to a quick bar, and draw full screen with only the canvas |
| 🦴 | [Rigging and posing](26-rigging.md) | Give parts pivots, turn them with the Pose tool, and tween the frames between poses |

## Conventions

- `Ctrl` means <kbd>Ctrl</kbd> on Linux and Windows, and <kbd>⌘</kbd> on macOS.
- **Bold** names a menu item, button or option as it appears in Pixel Forge, e.g. **File → Export PNG → 8×**.
- **Primary** and **secondary** are your two current colours: left click paints the primary, right click the secondary.
- Pseudocode in "How it works" sections is a readable version of the real code in [`src/`](../../src), with the same names where it helps.

## About the screenshots

The screenshots are rendered by Pixel Forge itself, from scenes that drive the real tools with simulated presses and drags (see [`src/devshot.rs`](../../src/devshot.rs)). So they can be brought up to date whenever the app changes:

```bash
./scripts/screenshots.sh
```

That writes every image into [`images/`](images). Scenes where something moves are also **recorded as animated GIFs**: the scene's animation is stepped one frame at a time, the window is saved at each step, and each GIF frame keeps only the rectangle that changed, so the files stay small.

```mermaid
flowchart LR
    scene["scene<br/>(real tools)"] --> step["show step k<br/>(frame of the animation)"]
    step --> shot["save the window"]
    shot -- "next step" --> step
    shot --> gif["GIF: first picture whole,<br/>then only what changed"]
```

With `PF_GODOT=/path/to/godot` set, the script also runs a small Godot game, live-updates it from Pixel Forge, and records the game itself for the running-game clip.
