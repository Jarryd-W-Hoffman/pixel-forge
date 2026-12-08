# Exporting

Export your image as a PNG, at its real size or scaled up with hard pixel edges for sharing.

## Export a PNG

1. Choose **File → Export PNG**, then a scale: **1×**, **2×**, **4×**, **8×** or **16×**.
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

## Tips

- **Export at 1× for game engines**, and set the engine's texture filtering to "nearest" (or "point") so it stays crisp.
- **Share at 8× or more:** websites and chat apps often blur small images when they enlarge them, and pre-scaling avoids that.
- **Exporting doesn't save your project.** Keep a [`.pxf`](02-projects-and-files.md) to carry on editing later, and export PNGs from it.
- Coming in a later milestone: exporting animations as GIFs and sprite sheets.
