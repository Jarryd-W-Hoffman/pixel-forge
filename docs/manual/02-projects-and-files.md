# Projects and files

Save your work as a Pixel Forge project (`.pxf`) to keep everything: pixels, layers, animation frames and your palette. Open it again later, start new canvases of any size, resize the canvas, and never lose work to a crash.

![The New canvas dialog, with size presets and width and height fields.](images/new-dialog.png)

## How it works

```mermaid
flowchart LR
    N["New…<br/>Ctrl+N"] --> G{"unsaved<br/>changes?"}
    O["Open…<br/>Ctrl+O, recent,<br/>drag and drop"] --> G
    Q["Quit /<br/>close window"] --> G
    G -- no --> R["do it"]
    G -- yes --> P["Save changes?"]
    P -- Save --> S["save, then do it"]
    P -- "Don't save" --> R
    P -- Cancel --> X["nothing happens"]
```

Anything that would replace or close your canvas goes through the same check. If there are unsaved changes, you're asked first.

![Asking to save changes before quitting.](images/unsaved-dialog.png)

The title bar shows the project's name, with a dot (`potion •`) while there are unsaved changes.

## Start a new canvas

1. Choose **File → New…** or press <kbd>Ctrl</kbd>+<kbd>N</kbd>.
2. Pick a preset (16×16 up to 256×256), or type any width and height from 1 to 1024 pixels.
3. Press **Create** (or <kbd>Enter</kbd>).

Pixel Forge starts with a 32×32 canvas when you open it.

## Save

- **File → Save** (<kbd>Ctrl</kbd>+<kbd>S</kbd>) saves to the project's file. The first time, it asks where.
- **File → Save as…** (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd>) saves a copy under a new name, and carries on with that one.

Saving is **atomic**: the new file is written alongside the old one and only swapped in once it's complete, so a crash or full disk mid-save never leaves you with a broken file.

## Open

- **File → Open…** (<kbd>Ctrl</kbd>+<kbd>O</kbd>) opens a `.pxf` project, a `.png` image, an Aseprite file (`.aseprite` / `.ase`), an animated `.gif` or a sprite sheet's Aseprite-format `.json`. See [Importing from other tools](13-importing.md).
- **File → Import sprite sheet…** cuts a sheet image into frames.
- **File → Open recent** lists the last 10 files you opened or saved. A file that has gone missing drops off the list when you try it. **Clear recent** empties it.
- **Drag and drop** a file onto the window.
- **From a terminal:** `pixel-forge path/to/sprite.pxf`.

**Opening anything but a `.pxf`** imports it the same way as a PNG: an unsaved canvas named after the file. **Opening a PNG** imports it as a new, unsaved canvas the same size as the image (up to 1024×1024), named after the file. **Save** then asks where to save it as a project, so the original PNG is never overwritten. To update the PNG itself, [export](11-exporting.md) over it.

## Change the canvas size

![The Canvas size dialog: growing a 32×32 canvas to 48×40, anchored at the bottom centre.](images/resize-dialog.png)

1. Choose **Image → Canvas size…**.
2. Enter the new width and height.
3. Pick an **anchor**: the edge or corner that stays put. Space is added (or cropped) on the opposite sides.
4. Press **Resize**.

New space is transparent. If the new size is smaller in either direction, the dialog warns that pixels will be cropped. Resizing is one step you can [undo](10-undo.md).

```text
resize(new_w, new_h, anchor):           # anchor.x, anchor.y ∈ {0 left/top, 1 centre, 2 right/bottom}
    dx = (new_w − old_w) × anchor.x / 2
    dy = (new_h − old_h) × anchor.y / 2
    for every frame and layer:
        new = transparent new_w × new_h
        for each old pixel (x, y):
            if (x + dx, y + dy) is inside new: new[x + dx, y + dy] = old[x, y]
```

## Autosave and recovery

![After a crash, Pixel Forge offers to recover the unsaved work.](images/recover-dialog.png)

A minute after your first unsaved change, Pixel Forge quietly saves a copy to its own folder. It does this again a minute after each later change, waiting until you finish any stroke in progress. The copy is deleted when you save, or when you quit normally.

If Pixel Forge closes without quitting properly (a crash or a power cut), the copy is still there next time, and you're asked:

- **Recover** opens it. It's still marked unsaved, so save it somewhere safe.
- **Discard** deletes it.
- **Decide later** keeps it, and you'll be asked again next launch.

```mermaid
sequenceDiagram
    participant You
    participant App as Pixel Forge
    participant Disk as autosave.pxf
    You->>App: draw (first unsaved change)
    Note over App: wait 60 s
    App->>Disk: write copy + original file path
    You->>App: Save
    App->>Disk: delete copy
    Note over App,Disk: …or the app crashes, and the copy survives
    App->>Disk: next launch: copy found?
    App->>You: Recover / Discard / Decide later
```

## Where things are kept

| What | Where (Linux) |
| --- | --- |
| Settings (recent files) | `~/.config/pixel-forge/settings.json` |
| Autosave | `~/.local/share/pixel-forge/autosave.pxf` and `autosave.json` |

On Windows these are under `%APPDATA%`, and on macOS under `~/Library/Application Support`.

## The `.pxf` format

A `.pxf` file is gzip-compressed JSON, so it's small on disk and easy for other tools to read:

```json
{
  "format": "pixel-forge",
  "version": 2,
  "width": 32,
  "height": 32,
  "layers": [
    { "name": "Ground", "visible": true, "opacity": 255, "locked": false },
    { "name": "Ball", "visible": true, "opacity": 255, "locked": false }
  ],
  "frames": [
    { "delay_ms": 90, "cels": [{ "image": 0, "opacity": 255 }, { "image": 1, "opacity": 255 }] },
    { "delay_ms": 90, "cels": [{ "image": 0, "opacity": 255 }, { "image": 2, "opacity": 255 }] }
  ],
  "images": ["AAAAAAAAAAA…", "AAAAAAAAAAA…", "AAAAAAAAAAA…"],
  "tags": [
    { "name": "Fall", "from": 0, "to": 2, "direction": "forward", "colour": "#e0543a" }
  ],
  "palette": ["#000000", "#1c1c24", "…"],
  "indexed": false
}
```

- **Images** are base64 of raw RGBA bytes, 4 per pixel, row by row from the top-left, each the size of the canvas.
- **Layers** are listed bottom to top. Every frame has one **cel** per layer, in the same order. A cel names the image it shows and its own opacity.
- **Linked cels** name the same image. In the example, both frames' Ground cels use image 0.
- **Tags** give a frame range (counted from 0, inclusive) and a direction: `forward`, `reverse` or `pingpong`.
- **Palette** is the document's palette, and **indexed** says whether it's in [indexed mode](07-colour.md#indexed-mode). Files without them open with the default palette, in RGB mode.
- Pixel Forge reads **plain (uncompressed) JSON** as well, which is handy for generating or hand-editing files.
- **Version 1 files** (from Pixel Forge 0.1, with each frame's pixels under `"layers"` instead of cels) still open. They're saved as version 2.
- Opening a file checks the format name, the version, sizes from 1 to 1024, that every image has exactly `width × height × 4` bytes, and that every cel points at an image that exists. A damaged file is refused with a message rather than opened half-broken.

```text
load(bytes):
    json = gunzip(bytes) if bytes start with 1f 8b, else bytes
    check format == "pixel-forge" and version ≤ 2
    check 1 ≤ width, height ≤ 1024, at least one layer and one frame
    for each image:
        raw = base64_decode(data)
        check len(raw) == width × height × 4
        pixels = raw in groups of 4 bytes (R, G, B, A)
    for each frame:
        check one cel per layer, each naming an image that exists
    keep tags whose range fits the frames
```

## Tips

- **Save early.** Once a project has a file, <kbd>Ctrl</kbd>+<kbd>S</kbd> is instant.
- **Keep the `.pxf`, export the `.png`.** The project keeps everything editable. The PNG is for sharing and game engines.
- **Grow the canvas from the right edge** for sprite sheets: anchor on the left, and add width.
