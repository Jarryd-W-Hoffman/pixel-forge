# Exporting

Export your image as a PNG, at its real size or scaled up with hard pixel edges for sharing. Export an animation, or one tag of it, as a looping GIF, animated PNG or animated WebP, or as a sprite sheet (trimmed, padded or packed) with data for game engines. To hand a file to someone using Aseprite, [save it as `.aseprite`](02-projects-and-files.md#save).

## Export a PNG

1. Choose **File → Export PNG (this frame)**, then a scale: **1×**, **2×**, **3×**, **4×**, **6×**, **8×** or **16×**. Tick **Smooth** at the top of the menu first to [round off the steps](#smooth-upscaling).
2. Pick a folder and file name in the save dialog (it suggests the project's name).
3. The status bar confirms where the file went, or says what went wrong.

<kbd>Ctrl</kbd>+<kbd>E</kbd> exports again at the last scale you used (8× to begin with), opening the save dialog.

| Scale | A 32×32 sprite becomes | Use it for |
| --- | --- | --- |
| 1× | 32×32 | Game engines and anything that scales pixels itself |
| 4× | 128×128 | Previews, icons |
| 8× | 256×256 | Sharing online, where small images get blurred when scaled up |
| 16× | 512×512 | Printing, presentations |

## How it works

The export is what you see: the visible layers combined, with transparency kept, scaled by repeating each pixel into a solid `scale × scale` block. There's no smoothing, so edges stay sharp at any scale.

```mermaid
flowchart LR
    L["layers"] -->|"composite"| C["W×H image"]
    C -->|"nearest-neighbour<br/>× scale"| U["(W·s)×(H·s) image"]
    U -->|"encode"| F["file.png<br/>RGBA, 8-bit"]
```

```text
upscale(pixels, w, h, s):
    for each output row y in 0 ..< h·s:
        for each output column x in 0 ..< w·s:
            emit pixels[(y / s) · w + (x / s)]      # integer division
```

If there's a floating selection, it's committed before the export so the file matches the canvas.

## Smooth upscaling

Repeating pixels keeps every staircase: a circle scaled 8× is still a blocky circle, just bigger. Tick **Smooth (Scale2x/3x)** (in the Export PNG and Export slices menus and the Export animation dialog, or `--smooth` on the command line) and the scale-up rounds off diagonal steps instead, the way emulators smooth old games.

![The same 16×16 gem exported at 6×: on the left by repeating pixels, blocky; on the right with Smooth, the outline is round and the diagonal facet runs cleanly.](images/upscale.png)

It uses **Scale2x** and **Scale3x** (EPX / AdvMAME), which have two things going for pixel art:

- **No new colours.** Every pixel of the result is a colour from the original, so the palette and the hard edges stay exactly as drawn. (hqx and xBR blend colours, which turns crisp art soft and breaks a limited palette.)
- **It's predictable.** Each pixel looks only at its neighbours, so the same art always comes out the same.

Scale2x doubles and Scale3x triples, so the scale is split into its 2s and 3s: 6× is Scale3x then Scale2x, 8× is Scale2x three times. Anything else in the scale is done by repeating pixels afterwards: 10× is Scale2x, then 5× repeated. 5× and 7× have no 2 or 3 in them, so they aren't smoothed at all.

```text
scale3x, for each pixel E with neighbours      A B C
                                               D E F
                                               G H I
    if B ≠ H and D ≠ F:                       # E isn't on a straight edge
        top-left     = D if D = B else E
        top          = B if (D = B and E ≠ C) or (B = F and E ≠ A) else E
        top-right    = F if B = F else E
        left         = D if (D = B and E ≠ G) or (D = H and E ≠ A) else E
        right        = F if (B = F and E ≠ I) or (H = F and E ≠ C) else E
        bottom-left  = D if D = H else E
        bottom       = H if (D = H and E ≠ I) or (H = F and E ≠ G) else E
        bottom-right = F if H = F else E
    else: all nine are E
    off the canvas, a neighbour counts as E itself (edges are left alone)
```

```mermaid
flowchart LR
    D["document"] -->|"each frame,<br/>layers combined"| C["W×H"]
    C -->|"Scale3x for each 3,<br/>Scale2x for each 2"| S["smoothed"]
    S -->|"repeat pixels by<br/>what's left"| F["export as usual:<br/>PNG, GIF, sheet, slices"]
```

Each frame is smoothed on its own, and slices, tags and timing are kept (slices scale with it). Smoothing works best on clean outlines and flat colours; dithering and anti-aliased edges have fewer clean diagonals to find. A sheet's normal map isn't smoothed, so it's left out when Smooth is on.

## Export an animation

![The Export animation dialog set to a sprite sheet of all six frames at 4×, packed tightly and trimmed with 1 px spacing, with Aseprite-format JSON.](images/export-dialog.png)

1. Choose **File → Export animation…** or press <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd>.
2. Pick **GIF**, **Animated PNG**, **Animated WebP** or **Sprite sheet**.
3. Under **Frames**, choose **All frames** or one [tag](09-layers-and-animation.md#tags). It starts on the loop chosen in the timeline.
4. Pick a scale.
5. For a sprite sheet, choose its [layout](#sheet-layout): a grid with **Columns** (**0** puts them all in one row), or **Pack tightly**, plus **Trim**, **Extrude edges**, **Border** and **Spacing**. The dialog shows the size of the image you'll get. Leave **Also write JSON data** on for game engines.
6. Press **Export…** and choose where to save. The suggested name includes the tag, such as `hero-walk-sheet.png`. The dialog remembers your choices for next time.

Which animation format?

| Format | Colours | Transparency | Plays in | Good for |
| --- | --- | --- | --- | --- |
| **GIF** | Up to 256 a frame | On or off | Everything | Chat apps, forums, anywhere |
| **Animated PNG** | Full | Soft edges kept | Every current browser; shows its first frame elsewhere | Sharing on the web without GIF's limits |
| **Animated WebP** | Full, lossless | Soft edges kept | Browsers, Discord, Telegram and most chat apps | The smallest full-quality files |

### Animated GIF

The GIF loops forever, keeps each frame's duration, and plays in the tag's direction: a ping-pong tag is written there and back, so it loops correctly in any viewer. GIF has two limits worth knowing:

- **Transparency is all or nothing.** Pixels at least half opaque become solid, and the rest become clear. Soft, semi-transparent edges turn hard.
- **Durations are in hundredths of a second**, so 95 ms is stored as 90 ms. Most browsers also slow any frame under 20 ms down to about 100 ms.

```text
to_gif(doc, tag, scale):
    for each frame in sequence(tag):                     # ping-pong: 1 2 3 4 3 2
        image = upscale(composite(frame), scale)
        alpha = 255 if alpha ≥ 128 else 0                 # 1-bit transparency
        palette = the image's colours, or 256 quantised   # if there are more
        write frame with delay = duration_ms / 10, loop forever
```

### Animated PNG and WebP

Both loop forever, keep full colour and soft transparency, and keep each frame's exact duration in milliseconds. Like the GIF, they play in the tag's direction.

- An **animated PNG** (APNG) is an ordinary PNG with extra frames: anything that doesn't know about animation shows the first frame. Its suggested name ends in `-anim.png`.
- An **animated WebP** stores each frame losslessly, so not one pixel changes, and is usually several times smaller than the APNG.

```text
to_webp(doc, tag, scale):
    RIFF "WEBP"
      VP8X  canvas size, flags: animation + alpha
      ANIM  clear background, loop forever
      for each frame in sequence(tag):
        ANMF  at (0, 0), full size, duration_ms, replace (don't blend)
              VP8L  lossless image of upscale(composite(frame), scale)
```

### Sprite sheet

A sprite sheet is one PNG with every frame (or every frame of the tag), each frame once. Full transparency is kept. By default the frames sit in a grid, left to right, then top to bottom.

```mermaid
flowchart LR
    subgraph sheet["3 columns → 3×2 grid"]
        direction TB
        r1["1 · 2 · 3"]
        r2["4 · 5 · 6"]
    end
```

```text
sheet_layout(n, columns):
    cols = n if columns == 0 else min(columns, n)
    rows = ceil(n / cols)

frame i goes at (i mod cols, i div cols) × (cell width + spacing, cell height + spacing)
```

### Sheet layout

| Option | Does | Why |
| --- | --- | --- |
| **Trim** | Cuts each frame down to the pixels it uses. The JSON records where the trimmed part sat in the frame (`spriteSourceSize`), so engines put it back in place | Smaller sheets when sprites have a lot of empty space |
| **Pack tightly** | Fits frames together in rows, tallest first, instead of a grid. Identical frames are stored once and share a place in the JSON | The smallest sheet, especially with Trim, held poses or repeated frames |
| **Border** | Clear pixels round the whole sheet | Some engines and tools expect a margin |
| **Spacing** | Clear pixels between frames | Stops neighbours touching |
| **Extrude edges** | Repeats each frame's outermost pixels one pixel further out, outside its rectangle | With filtering or mipmaps on, the GPU never samples a clear gap or a neighbour's colour, so no seams or halos |

```text
plan(frames, options):
    for each frame: pixels = upscale(composite(frame), scale)
                    keep = trim ? bounds of non-clear pixels : whole frame
                    box  = keep size + 2 if extrude
    if pack:
        same pixels as an earlier frame? → share its place
        row width = max(widest box, √(total area))
        place boxes tallest first, left to right, starting a row when full
    else:
        grid of cells the size of the biggest box
    sheet size = boxes' extent + 2 × border
```

A trimmed, packed sheet with its JSON [imports back](13-importing.md#import-a-sprite-sheet) to exactly the frames you started with.

### JSON data for game engines

With **Also write JSON data** on, a `.json` file is written beside the sheet (`hero-sheet.png` → `hero-sheet.json`). It tells a game engine where each frame is, how long it shows, and which frames make up each tag.

It uses **Aseprite's JSON format** (the "array" layout), so the importers and plugins already written for Aseprite read it: Godot, Unity, GameMaker, Phaser, LÖVE and others.

```json
{
  "frames": [
    {
      "filename": "hero-sheet 0.pxf",
      "frame": { "x": 0, "y": 0, "w": 32, "h": 32 },
      "rotated": false,
      "trimmed": false,
      "spriteSourceSize": { "x": 0, "y": 0, "w": 32, "h": 32 },
      "sourceSize": { "w": 32, "h": 32 },
      "duration": 90
    }
  ],
  "meta": {
    "app": "https://github.com/Jarryd-W-Hoffman/pixel-forge",
    "image": "hero-sheet.png",
    "format": "RGBA8888",
    "size": { "w": 96, "h": 64 },
    "scale": "1",
    "frameTags": [
      { "name": "Fall", "from": 0, "to": 2, "direction": "forward", "color": "#e0543aff" }
    ],
    "layers": [ { "name": "Ball", "opacity": 255, "blendMode": "normal" } ],
    "slices": [
      { "name": "hitbox", "color": "#0000ffff",
        "keys": [ { "frame": 0, "bounds": { "x": 8, "y": 4, "w": 16, "h": 24 },
                    "pivot": { "x": 8, "y": 23 } } ] }
    ]
  }
}
```

Reading it yourself takes only a few lines. This is how the [Gloamwick](../../examples/gloamwick) game turns each tag into a Godot animation (`game/sheet.gd`):

```text
for each tag in meta.frameTags:
    add an animation named tag.name
    for i from tag.from to tag.to:
        add frames[i].frame (x, y, w, h) of the sheet, shown for frames[i].duration ms
```


- `frame` is where the frame sits in the PNG, in pixels, after scaling (just the trimmed part, when trimmed).
- `trimmed`, `spriteSourceSize` and `sourceSize` say where a trimmed frame goes in the full frame.
- `duration` is in milliseconds.
- `layers` lists groups too; a layer in a group names it as `"group"`.
- `slices` are your [slices](19-slices.md), scaled with the sheet, with `center` for a 9-slice and `pivot` when set.
- `frameTags` count frames from 0 within the sheet. Exporting one tag renumbers the tags that overlap it to match, and drops the rest.

```text
sheet_json(frames, tags):
    first, last = frames[0], frames[-1]
    for tag overlapping first..=last:
        from = max(tag.from, first) − first
        to   = min(tag.to, last) − first
```

## Batch export from the command line

Export without opening a window, from a terminal, a build script or CI. Any file Pixel Forge opens can be exported: `.pxf`, `.aseprite`/`.ase`, `.gif`, `.png` and sheet `.json`.

```sh
# every Aseprite file into sprite sheets with JSON, one per tag, at 2×
pixel-forge --export --as sheet --json --scale 2 --split-tags -o build/ art/*.aseprite

# one GIF of the "walk" tag
pixel-forge --export --tag walk -o walk.gif hero.pxf

# frame 3 as an 8× PNG, written beside the project as hero.png
pixel-forge --export --frame 3 --scale 8 hero.pxf
```

| Option | Meaning |
| --- | --- |
| `--as png\|gif\|apng\|webp\|sheet\|aseprite` | What to write. Without it, it follows `-o`'s extension (`.gif`, `.webp`, `.apng`, `.aseprite`), else a PNG of one frame; any sheet option makes it a sheet. `aseprite` converts the whole file |
| `-o`, `--out PATH` | A file name (one input) or a folder (created if needed). Without it, output goes beside each input |
| `--scale N` | 1 to 16 |
| `--smooth` | Scale up with Scale2x/Scale3x, [rounding off diagonals](#smooth-upscaling) |
| `--tag NAME` | Only that tag's frames (the name is matched ignoring case) |
| `--variant NAME` | A [colour variant](07-colour.md#colour-variants) instead of the original (its name ignoring case, or as in file names); files are named `FILE_VARIANT` |
| `--split-tags` | One file per tag, named `FILE-TAG`, e.g. `hero-run-fast-sheet.png` |
| `--trim`, `--pack`, `--extrude` | For a sheet: the [layout options](#sheet-layout) |
| `--border N`, `--spacing N` | For a sheet: clear pixels round the sheet and between frames |
| `--split-slices` | For a PNG: each [slice](19-slices.md) on its own, named `FILE-SLICE`, e.g. `ui-close-button.png` |
| `--frame N` | For a PNG: which frame, from 1 |
| `--columns N` | For a sheet: frames per row (default: one row) |
| `--json` | For a sheet: Aseprite-format JSON beside the PNG |

Each file written is printed on its own line, so the output can feed other tools. A file that can't be read is reported and skipped and the rest carry on. The exit code is 0 when every input worked, 1 when any failed and 2 for bad options. Anything that didn't come across exactly (such as a slice that changes between frames) is printed as a note.

### How it works

```
for each input:
    doc = open_any(input)                  // same readers as File → Open
    jobs = split tags ? one per tag : [the --tag, or everything]
    for each job:
        png   → the tag's first frame, or --frame
        gif   → the tag's frames in playing order (reverse, ping-pong)
        sheet → the tag's frames left to right, + JSON
        write to -o, or the folder, or beside the input
```

It uses exactly the same export code as the menus, so a sheet exported from the command line is identical to one from **File → Export animation…**.

## Tips

- **Export at 1× for game engines**, and set the engine's texture filtering to "nearest" (or "point") so it stays crisp.
- **Share at 8× or more:** websites and chat apps often blur small images when they enlarge them, and pre-scaling avoids that.
- **Exporting doesn't save your project.** Keep a [`.pxf`](02-projects-and-files.md) to carry on editing later, and export PNGs from it.
- **For game engines, export a sprite sheet with JSON** at 1×. It keeps soft transparency, and the engine gets the timing and tags from the JSON. Turn on **Extrude edges** if the engine filters or mipmaps the texture.
- **Sharing a loop?** Animated WebP gives the best quality for the size; GIF goes everywhere.
- **Automate it:** run [batch export](#batch-export-from-the-command-line) in your game's build so art is re-exported whenever a `.pxf` or `.aseprite` changes.
- **One sheet or one per tag?** One sheet of all frames with JSON suits most engines, which read every tag from it. Export a tag on its own when an engine or a teammate wants one animation per file.
