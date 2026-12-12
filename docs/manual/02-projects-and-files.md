# Projects and files

Save your work as a Pixel Forge project (`.pxf`) to keep everything: pixels, layers, animation frames and your palette. Open it again later, work on several files at once in tabs, start new canvases of any size, resize the canvas, and never lose work to a crash.

![The New canvas dialog, with size presets and width and height fields.](images/new-dialog.png)

## How it works

```mermaid
flowchart LR
    N["New…<br/>Ctrl+N"] --> T["a new tab<br/>(or the empty<br/>Untitled one)"]
    O["Open…<br/>Ctrl+O, recent,<br/>drag and drop"] --> T
    C["Close tab<br/>Ctrl+W"] --> G{"unsaved<br/>changes?"}
    Q["Quit /<br/>close window"] --> G
    G -- no --> R["do it"]
    G -- yes --> P["Save changes?"]
    P -- Save --> S["save, then do it"]
    P -- "Don't save" --> R
    P -- Cancel --> X["nothing happens"]
```

New and opened files get their own [tab](#tabs), so nothing you're working on is ever replaced. Closing a tab or quitting checks for unsaved changes first. Quitting asks about each tab that has them, one after another.

![Asking to save changes before quitting.](images/unsaved-dialog.png)

The title bar and the tab show the project's name, with a dot (`potion •`) while there are unsaved changes.

## Tabs

![Three files open in tabs: potion in front, slime with unsaved changes (a dot) and tileset behind.](images/tabs.png)

Every file you open or create gets a tab under the menu bar. Each tab keeps its own canvas, [undo history](10-undo.md), selection, zoom and position, current layer and frame, and tiled preview. Your colours, tool and brush stay the same as you move between tabs, so you can pick a colour in one file and paint with it in another.

| Do | How |
| --- | --- |
| Switch tab | Click it, or <kbd>Ctrl</kbd>+<kbd>Tab</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Tab</kbd> for the next / previous |
| Close a tab | Its **×**, a middle-click on it, **File → Close tab**, or <kbd>Ctrl</kbd>+<kbd>W</kbd> |
| New tab | **+** at the end of the tabs, **File → New…**, or <kbd>Ctrl</kbd>+<kbd>N</kbd> |

- **The empty canvas is reused.** Pixel Forge starts with an untouched, empty *Untitled* canvas. The first file you open takes its place, rather than leaving an empty tab behind.
- **A file opens once.** Opening a file that's already in a tab switches to that tab.
- **Closing the last tab** leaves an empty canvas of the same size, so there's always something to draw on.
- **Several at once:** drop several files on the window, or pass several on the command line (`pixel-forge a.pxf b.png`), and each opens in its own tab.

Behind the scenes, the tab you're working in is the editor's ordinary state. The others are parked:

```text
switch_tab(i):
    finish any stroke; put down a floating selection
    autosave the current tab if it has changes not yet autosaved
    tabs[current] = take the current tab's document, history, view…
    load tabs[i] into the editor
```

## Start a new canvas

1. Choose **File → New…** or press <kbd>Ctrl</kbd>+<kbd>N</kbd>.
2. Pick a preset (16×16 up to 256×256), or type any width and height from 1 to 4096 pixels.
3. Press **Create** (or <kbd>Enter</kbd>).

The new canvas opens in a new tab. Pixel Forge starts with a 32×32 canvas when you open it.

Big canvases (say, a 2048×2048 tileset or a background) work like small ones. Zoom goes [down to 6.25%](03-canvas.md#zoom) so you can see all of one, and painting redraws only the pixels it changes. Keep an eye on memory, though: each layer of each frame of a 4096×4096 canvas is 64 MB.

## Save

- **File → Save** (<kbd>Ctrl</kbd>+<kbd>S</kbd>) saves to the project's file. The first time, it asks where.
- **File → Save as…** (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd>) saves a copy under a new name, and carries on with that one. Choose **Aseprite file** (or type a name ending in `.aseprite`) to save in Aseprite's format; in the browser, **File → Download as .aseprite** does the same.
- An `.aseprite` file you open saves straight back to itself with <kbd>Ctrl</kbd>+<kbd>S</kbd>, so you and someone using Aseprite can pass the same file back and forth. (If something in it couldn't come across, such as a tileset kept in another file, Save asks for a new name instead, so the original isn't changed.)

Everything Pixel Forge has goes into an Aseprite file: layers and groups with their blend modes, frames and durations, linked cels (still linked), cel opacity, tags, slices and the palette. Each cel is cropped to the pixels it uses and compressed, as Aseprite does. The tests save files and check them with a separate Aseprite reader, [asefile](https://crates.io/crates/asefile), as well as Pixel Forge's own.

Saving is **atomic**: the new file is written alongside the old one and only swapped in once it's complete, so a crash or full disk mid-save never leaves you with a broken file.

## Open

- **File → Open…** (<kbd>Ctrl</kbd>+<kbd>O</kbd>) opens a `.pxf` project, a `.png` image, an Aseprite file (`.aseprite` / `.ase`), an animated `.gif` or a sprite sheet's Aseprite-format `.json`. See [Importing from other tools](13-importing.md).
- **File → Import sprite sheet…** cuts a sheet image into frames.
- **File → Open recent** lists the last 10 files you opened or saved. A file that has gone missing drops off the list when you try it. **Clear recent** empties it.
- **Drag and drop** a file onto the window.
- **From a terminal:** `pixel-forge path/to/sprite.pxf` (several files open in several tabs).

**Opening anything but a `.pxf`** imports it the same way as a PNG: an unsaved canvas named after the file. **Opening a PNG** imports it as a new, unsaved canvas the same size as the image (up to 4096×4096), named after the file. **Save** then asks where to save it as a project, so the original PNG is never overwritten. To update the PNG itself, [export](11-exporting.md) over it.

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

As soon as you pause for three seconds after a change, Pixel Forge quietly saves a copy to its own folder. If you keep working without a pause, it saves anyway a minute after your first unsaved change, waiting until you finish any stroke in progress. Each tab has its own copy, and switching away from a tab with fresh changes saves its copy straight away. A copy is deleted when you save that file or close its tab, and they're all deleted when you quit normally. (The minute can be changed, or autosave turned off, in [Preferences](14-preferences.md).)

If no file dialog can be shown at all (on Linux that needs xdg-desktop-portal or zenity), Save and Open say so in the status bar rather than silently doing nothing.

If Pixel Forge closes without quitting properly (a crash or a power cut), the copies are still there next time, and you're asked:

- **Recover** opens each in its own tab. They're still marked unsaved, so save them somewhere safe.
- **Discard** deletes them.
- **Decide later** keeps it, and you'll be asked again next launch.

```mermaid
sequenceDiagram
    participant You
    participant App as Pixel Forge
    participant Disk as autosave-<tab>.pxf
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
| Settings (recent files, [preferences and shortcuts](14-preferences.md)) | `~/.config/pixel-forge/settings.json` |
| Autosaves, one per tab | `~/.local/share/pixel-forge/autosave-<tab>.pxf` and `.json` |

On Windows these are under `%APPDATA%`, and on macOS under `~/Library/Application Support`.

## The `.pxf` format

A `.pxf` file is gzip-compressed JSON, so it's small on disk and easy for other tools to read. (A [text project](17-git-and-game-engines.md#text-projects) is the same JSON uncompressed, with images as rows of characters, for readable diffs in git.)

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
- **Version 3** is the [text layout](17-git-and-game-engines.md#text-projects). It adds a colour `key`, and images become arrays of rows.
- **`exports`**, when present, lists the [sync targets](17-git-and-game-engines.md#sync-to-game).
- A layer can also have a **`blend`** mode (`"multiply"`, `"colour-dodge"`…; Normal when missing), **`group`: true** for a [group](09-layers-and-animation.md#groups), a **`depth`** (how many groups it's inside; 0 when missing) and **`collapsed`** for a folded group. A layer can be at most one level deeper than the one before it. A group's cels are blank.
- **`slices`**, when present, lists the [slices](19-slices.md): `name`, `colour`, `x`, `y`, `w`, `h`, and optionally `centre` and `pivot`.
- Opening a file checks the format name, the version, sizes from 1 to 4096, that every image has exactly `width × height × 4` bytes, and that every cel points at an image that exists. A damaged file is refused with a message rather than opened half-broken.

```text
load(bytes):
    json = gunzip(bytes) if bytes start with 1f 8b, else bytes
    check format == "pixel-forge" and version ≤ 3
    check 1 ≤ width, height ≤ 4096, at least one layer and one frame
    for each image:
        if it's a string:                        # packed
            raw = base64_decode(data)
            check len(raw) == width × height × 4
            pixels = raw in groups of 4 bytes (R, G, B, A)
        else:                                    # text: rows of codes
            check height rows, each width × code width characters
            pixels = key[code] for each code, "." for clear
    for each frame:
        check one cel per layer, each naming an image that exists
    keep tags whose range fits the frames
```

## Tips

- **Save early.** Once a project has a file, <kbd>Ctrl</kbd>+<kbd>S</kbd> is instant.
- **Keep the `.pxf`, export the `.png`.** The project keeps everything editable. The PNG is for sharing and game engines.
- **Grow the canvas from the right edge** for sprite sheets: anchor on the left, and add width.
