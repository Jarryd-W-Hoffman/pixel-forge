# Slices

A **slice** is a named rectangle on the canvas that a game engine reads from the exported data: a UI panel that stretches without blurring its corners, a hitbox, the point a sprite stands on, or one icon cut out of a sheet of them. Slices work like Aseprite's, so the engines and importers that read Aseprite's JSON read Pixel Forge's too.

![The slice tool with two slices: a "panel" UI frame with its 9-slice centre shown as dashed lines, and a "slime" with a pivot at its feet. The panel's details are in the side panel.](images/slices.png)

A slice can carry two extras:

| Extra | What it marks | Used for |
| --- | --- | --- |
| **9-slice centre** | The middle part of the slice. The corners keep their size and the edges and centre stretch | UI panels, buttons, speech bubbles that resize |
| **Pivot** | One point, from the slice's top-left corner | Where a sprite stands, or what it turns around |

## Make and change slices

1. Pick the **slice tool** (the ⌗ under the magic wand, or <kbd>C</kbd>).
2. Drag across the canvas. The slice gets a name ("Slice 1", "Slice 2"…) and a colour of its own.
3. Drag a slice to move it. Drag its **bottom-right pixel** (the small square) to resize it.
4. Click a slice to pick it, or pick it in the list in the side panel. Click empty canvas to pick none.
5. In the side panel, change the picked slice's **name**, **colour**, position and size. Tick **9-slice centre** or **Pivot** to add one and set it.
6. <kbd>Delete</kbd> or **Delete slice** removes the picked slice.

Each drag is one undo step. Changes in the side panel to one slice join into a single step, so one <kbd>Ctrl</kbd>+<kbd>Z</kbd> puts the slice back as it was before you started typing.

Slices don't belong to a layer or a frame: they mark the same place on every frame. They show over the canvas with the slice tool. With other tools they show as thin outlines (labelled when you're zoomed in), and **View → Slices** hides them.

## Export them

| Where | What you get |
| --- | --- |
| [Sprite sheet + JSON](11-exporting.md#export-an-animation) | Every slice in `meta.slices`, scaled with the sheet, in Aseprite's format |
| **File → Export slices (this frame)** | Each slice of the current frame as its own PNG, at 1× to 16×, into a folder you pick, named `DOCUMENT-SLICE.png` |
| `pixel-forge --export --split-slices` | The same from the command line (see below) |
| [Engine sync](17-git-and-game-engines.md) | The JSON targets include them, as above |
| `.pxf` projects | Saved with the project |
| `.aseprite` files | Opened with their slices |

```sh
# every slice of frame 1, at 4×, into build/ui/
pixel-forge --export --split-slices --scale 4 -o build/ui/ ui.pxf
```

A slice's entry in the JSON:

```json
{
  "name": "panel",
  "color": "#0000ffff",
  "keys": [
    {
      "frame": 0,
      "bounds": { "x": 2, "y": 4, "w": 24, "h": 24 },
      "center": { "x": 4, "y": 4, "w": 16, "h": 16 }
    }
  ]
}
```

`center` is relative to the slice, like `pivot`. Aseprite lets a slice change shape from frame to frame, so each slice has a list of `keys`; Pixel Forge's slices are the same on every frame, so there's one key, from frame 0. Opening an Aseprite file whose slice does change keeps its first shape, and says so.

## How it works

A slice is stored in the project as one line of JSON:

```json
{ "name": "panel", "colour": "#0000ff", "x": 2, "y": 4, "w": 24, "h": 24,
  "centre": { "x": 4, "y": 4, "w": 16, "h": 16 } }
```

The tool decides what a press means from where it lands:

```text
press(p):
    hit = the picked slice if p is in it, else the topmost slice under p
    if hit is none:            start drawing a new slice from p
    elif p is hit's bottom-right pixel:  start resizing hit
    else:                      start moving hit

release:
    drawing and moved at all: add Slice(spanning start..end), pick it
    record (slices before, slices after) as one undo step
```

Exporting a slice cuts it from the frame as you see it (every visible layer, blended). Any part of a slice that hangs off the canvas comes out clear.

```text
slice_pixels(frame, slice):
    full = composite(frame)
    for each (x, y) in slice.bounds:
        out += full[x, y] if (x, y) is on the canvas, else clear
```
