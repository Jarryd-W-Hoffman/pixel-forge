# Getting started

Pixel Forge is a desktop editor for pixel art: small images where every pixel is placed on purpose. This page gets it running, shows you around the window, and walks through drawing and exporting your first sprite.

![Pixel Forge with a potion sprite open.](images/workspace.png)

## Install

### From a release

Each [release](https://github.com/Jarryd-W-Hoffman/pixel-forge/releases) has ready-built downloads:

| Platform | Download | Then |
| --- | --- | --- |
| Linux (x86-64) | `pixel-forge-<version>-linux-x86_64.tar.gz` | Extract it and run `./scripts/install.sh` |
| Windows (x86-64) | `pixel-forge-<version>-windows-x86_64.zip` | Extract it and run `pixel-forge.exe` |
| macOS (Apple silicon) | `pixel-forge-<version>-macos-arm64.tar.gz` | Extract it and run `pixel-forge` |
| Web browser | `pixel-forge-<version>-web.zip` | Serve the folder from a web server ([In the browser](18-in-the-browser.md)) |

On Linux, the install script puts Pixel Forge in your app launcher with its icon, and makes `.pxf` files open in it. Everything goes under `~/.local`, so it doesn't need `sudo`. `./scripts/install.sh --uninstall` removes it again.

The Windows and macOS builds aren't signed, so the first launch shows a warning. On macOS, right-click the file and choose **Open**. On Windows, choose **More info → Run anyway**.

### From source

1. Install Rust from [rustup.rs](https://rustup.rs). You need version 1.95 or newer.
2. Clone and install:

   ```bash
   git clone https://github.com/Jarryd-W-Hoffman/pixel-forge.git
   cd pixel-forge
   ./scripts/install.sh      # Linux: build, then add to your launcher
   cargo run --release       # or just run it
   ```

```mermaid
flowchart LR
    I["install.sh"] --> B{"binary next<br/>to the script?"}
    B -- "yes (release)" --> C["copy it"]
    B -- "no (source)" --> R["cargo build --release"] --> C
    C --> D["~/.local/bin/pixel-forge"]
    C --> E["launcher entry<br/>+ .pxf file type"]
    C --> F["icons 16–512 px<br/>(pixel-forge --write-icons)"]
```

### From a terminal

```text
pixel-forge [FILE]           open a .pxf, .aseprite/.ase, .png, .gif or sheet .json
pixel-forge --export ...     export without a window (see Exporting)
pixel-forge --script ...     run a script on a file (see Scripting)
pixel-forge --sync FILE...   export projects to their game-sync targets
pixel-forge --layout text|packed FILE...
                             rewrite projects as text (for git) or packed
pixel-forge --help           usage
pixel-forge --version        the version
```

On Linux, if the build complains about Wayland or xkbcommon, install the development packages: `sudo apt install libwayland-dev libxkbcommon-dev`.

## A tour of the window

```mermaid
flowchart LR
    subgraph Window
        direction LR
        T["Tool strip<br/>12 tools, one key each"]
        C["Canvas<br/>zoom, pan, grid"]
        S["Side panel<br/>colours, palette,<br/>tool options"]
    end
    M["Menu bar: File · Edit · Image · View"] --- Tabs["Tabs: one per open file"]
    Tabs --- Window
    Window --- F["Timeline: layers × frames, tags, playback, onion skin"]
    F --- B["Status bar: pixel · colour · size · zoom · tool · layer · frame · messages"]
```

| Area | What it's for |
| --- | --- |
| **Menu bar** | **File** (new, open, save, close tab, export PNG or animation, preferences, quit), **Edit** (undo, clipboard, selection, replace colour), **Image** (flip, rotate, outline, canvas size, colour mode, palette), **View** (grid, fit, tiled preview, preview window), **Help** (about, the main shortcuts). |
| **Tabs** | One for each open file, with a dot (`slime •`) on any that has unsaved changes. See [Tabs](02-projects-and-files.md#tabs). |
| **Tool strip** | The thirteen tools, top to bottom: pencil, eraser, fill, gradient, line, rectangle, ellipse, eyedropper, select, lasso, magic wand, slice, pan. Rest the pointer on one to see its name and key. |
| **Canvas** | Your image, with a checkerboard showing transparent pixels and a grid when you're zoomed in. |
| **Side panel** | Your two colours, the palette, and options for the current tool (brush size, fill tolerance, mirroring…). |
| **Timeline** | Your [layers and frames](09-layers-and-animation.md#the-timeline) as a grid, with tags above, and playback, durations, onion skin and the preview window on top. |
| **Status bar** | The pixel under the pointer and its exact colour, the canvas size, the zoom level, the current tool, the current layer and frame, the selection, and short messages such as "Exported …". |

**Help → About Pixel Forge** shows the version and the shortcuts you'll use most:

![The About dialog: the anvil icon, the version, and the essential shortcuts.](images/about.png)

## Draw your first sprite

Pixel Forge opens with a blank, transparent 32×32 canvas. (If it closed unexpectedly last time, it first offers to [recover your unsaved work](02-projects-and-files.md#autosave-and-recovery).)

1. **Pick a colour.** Click a swatch in the palette. Your primary colour (the left-hand box under **Colour**) changes to match.
2. **Draw an outline.** Press <kbd>O</kbd> for the ellipse tool, then drag across the canvas. The shape follows the pointer until you let go.
3. **Fill it.** Pick another colour, press <kbd>G</kbd> for fill, and click inside the outline.
4. **Add details.** Press <kbd>B</kbd> for the pencil and draw. Right-click paints the secondary colour, and <kbd>E</kbd> switches to the eraser.
5. **Made a mistake?** <kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes the last stroke, shape or fill.
6. **Save it.** Press <kbd>Ctrl</kbd>+<kbd>S</kbd> and choose a name. Pixel Forge saves a `.pxf` project that keeps everything editable.
7. **Export it.** Choose **File → Export PNG → 8×**, pick a file name, and save. You get a 256×256 PNG with sharp pixel edges and the transparency kept.

Want a different size? **File → New…** (<kbd>Ctrl</kbd>+<kbd>N</kbd>) offers presets from 16×16 to 256×256, or any size up to 4096×4096. More in [Projects and files](02-projects-and-files.md).

## Getting around

- **Zoom:** scroll the mouse wheel over the canvas. It zooms toward the pointer.
- **Pan:** drag with the middle mouse button, or hold <kbd>Space</kbd> and drag.
- **Start over on the view:** press <kbd>0</kbd> to fit the canvas to the window.

More in [The canvas](03-canvas.md).

## Tips

- **Every tool has a key**, shown when you rest the pointer on its button. Learning <kbd>B</kbd>, <kbd>E</kbd>, <kbd>G</kbd> and <kbd>I</kbd> covers most drawing.
- **Hold Alt and click** with any drawing tool to pick up a colour from the canvas without switching tools.
- The full list of keys is in [Keyboard shortcuts](12-shortcuts.md).
