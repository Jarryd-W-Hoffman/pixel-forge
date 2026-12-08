# Exporting

Export your image as a PNG, at its real size or scaled up with hard pixel edges for sharing. Export an animation as a looping GIF or a sprite sheet.

## Export a PNG

1. Choose **File → Export PNG (this frame)**, then a scale: **1×**, **2×**, **4×**, **8×** or **16×**.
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

## Export an animation

![The Export animation dialog set to a sprite sheet: six frames in a 3×2 grid at 4×.](images/export-dialog.png)

1. Choose **File → Export animation…** or press <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd>.
2. Pick **Animated GIF** or **Sprite sheet (PNG)**, and a scale.
3. For a sprite sheet, set **Columns**: how many frames go in each row. **0** puts them all in one row. The dialog shows the size of the image you'll get.
4. Press **Export…** and choose where to save.

### Animated GIF

The GIF loops forever and keeps each frame's duration. GIF has two limits worth knowing:

- **Transparency is all or nothing.** Pixels at least half opaque become solid, and the rest become clear. Soft, semi-transparent edges turn hard.
- **Durations are in hundredths of a second**, so 95 ms is stored as 90 ms. Most browsers also slow any frame under 20 ms down to about 100 ms.

```text
to_gif(doc, scale):
    for each frame:
        image = upscale(composite(frame), scale)
        alpha = 255 if alpha ≥ 128 else 0                 # 1-bit transparency
        palette = the image's colours, or 256 quantised   # if there are more
        write frame with delay = duration_ms / 10, loop forever
```

### Sprite sheet

A sprite sheet is one PNG with every frame laid out in a grid, left to right, then top to bottom. Game engines slice it back into frames. Full transparency is kept.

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

frame i goes at (i mod cols, i div cols) × (frame width, frame height)
```

## Tips

- **Export at 1× for game engines**, and set the engine's texture filtering to "nearest" (or "point") so it stays crisp.
- **Share at 8× or more:** websites and chat apps often blur small images when they enlarge them, and pre-scaling avoids that.
- **Exporting doesn't save your project.** Keep a [`.pxf`](02-projects-and-files.md) to carry on editing later, and export PNGs from it.
- **For game engines, prefer the sprite sheet** at 1×: it keeps soft transparency, and you choose the timing in the engine.
