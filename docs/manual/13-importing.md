# Importing from other tools

Bring existing work into Pixel Forge: **Aseprite files**, **animated GIFs** and **sprite sheets**, whether they come with JSON data or are just an image cut into a grid. GIFs and sprite sheets open as an unsaved canvas, so the file you started from is never overwritten. An Aseprite file that comes across whole saves back to itself.

| File | What comes across |
| --- | --- |
| `.aseprite` / `.ase` | Layers (names, visibility, opacity, lock, **blend mode**) and **layer groups**, every frame with its duration, cels with their opacity and position, **linked cels (still linked)**, tags with their direction and colour, **slices**, **tilemap layers with their tilesets**, and the palette |
| `.gif` | Every frame and its timing |
| Sprite sheet + `.json` | Frames (trimmed frames go back in place), durations and tags, from JSON in Aseprite's format, "array" or "hash" layout |
| Sprite sheet image alone | Frames cut by a grid you choose |
| `.png` | One frame, as before |

## Open an Aseprite file

**File → Open…** (<kbd>Ctrl</kbd>+<kbd>O</kbd>), drag and drop, or `pixel-forge hero.aseprite` all work the same way as for a project. The timeline shows the layers, frames and tags just as Aseprite had them. **Save** writes it back as an `.aseprite`; **Save as…** can keep it as a `.pxf` instead.

RGB, grayscale and indexed files all open, as full-colour (RGBA) canvases. Indexed files bring their palette with them, and it replaces the palette panel.

A few things in Aseprite have no equivalent in Pixel Forge yet. The file still opens, and the message at the bottom of the window says what changed:

| In Aseprite | In Pixel Forge |
| --- | --- |
| A slice that changes from frame to frame | Kept with its first shape |
| A tileset kept in another file | Its tiles are left clear |
| A tilemap moved so its grid doesn't start at the top left | Its cells become tiles of their own |
| User data, colour profiles | Ignored |

### Tilemaps

An Aseprite tilemap layer opens as a Pixel Forge [tilemap layer](15-tilemaps.md), with Aseprite's tileset (its tiles in the same order) and every cell showing the same tile, flipped the same way. Saving as `.aseprite` writes it back as a tilemap layer that Aseprite opens as one, with its own tileset.

The two keep tilemaps differently. Aseprite stores a tilemap as tile numbers and draws the pixels from them. Pixel Forge stores the pixels and looks the tile numbers up. So on the way in the tiles are drawn into the layer, and on the way out each cell is looked up again:

```mermaid
flowchart LR
    subgraph aseprite[".aseprite"]
        ts["tileset chunk<br/>tiles stacked in a column"]
        tc["tilemap cel<br/>tile number + flip bits per cell"]
    end
    subgraph pf["Pixel Forge"]
        px["layer pixels<br/>(the truth)"]
        set["Tileset<br/>tile 0 = empty"]
    end
    ts -- "same order" --> set
    tc -- "draw each tile, flipped" --> px
    px -- "look each cell up" --> tc2["tilemap cel"]
    set --> ts2["tileset chunk"]
```

```
open:
    for each tile number t in the tilemap cel (row by row):
        tile = tileset[t & id_mask], flipped by its x/y/diagonal bits
        draw tile at (cel.x + column × tile_w, cel.y + row × tile_h)
save:
    tileset = layer tileset + any cell drawn outside tile mode
    for each cell: (tile, flips) = look up the cell's pixels in tileset
    write tileset chunk, then a tilemap cel of those numbers
```

A cell cut off by the right or bottom edge of the canvas (when the canvas isn't a whole number of tiles) still counts as its tile: only the part on the canvas is compared.

### Tested against real files

Pixel Forge's tests open 39 real Aseprite files from four open-source projects: the asefile and aseprite-loader Rust crates, the Godot Aseprite Wizard plugin and the peachy LÖVE library. They cover RGB, grayscale and indexed files, groups, linked cels, tags, slices, user data and tilemaps. Each one must open, and wherever Aseprite's own render of a file is available, every pixel must match it. Files with tilemaps and some of the others are also saved as `.aseprite`, opened again and checked against the first opening.

### How it works

An Aseprite file is a header followed by one block per frame. Each frame is a list of chunks: layers, cels, tags, palettes and others. Pixel Forge reads it directly from the [published format spec](https://github.com/aseprite/aseprite/blob/main/docs/ase-file-specs.md), with every read bounds-checked, so a damaged file is refused with a message rather than crashing.

```mermaid
flowchart LR
    file[".aseprite"] --> header["header<br/>size, colour depth,<br/>frame count"]
    file --> frames["frame 1 … n"]
    frames --> chunks["chunks"]
    chunks --> layer["layer<br/>name, flags,<br/>opacity, group level"]
    chunks --> cel["cel<br/>x, y, opacity,<br/>pixels or a link"]
    chunks --> tags["tags + their colours"]
    chunks --> slices["slices<br/>bounds, centre, pivot"]
    chunks --> tilesets["tilesets"]
    chunks --> pal["palette"]
    layer & cel & tags & slices & tilesets & pal --> doc["Document<br/>layers × frames,<br/>image pool, tags"]
```

A cel in Aseprite only covers the pixels it uses, at an offset. Pixel Forge cels cover the whole canvas, so each one is placed on a clear image, clipping anything that hangs off the edge. A linked cel points at an earlier frame, and becomes a cel sharing that frame's image, just as when you [link cels](09-layers-and-animation.md) yourself:

```
for each frame f, each image layer l:
    chunk = cel chunk for (f, l)
    if chunk is a link to frame g:
        cel = Cel { image: cel(g, l).image, opacity }      // shared, not copied
    else if chunk has pixels:
        image = clear canvas
        for each pixel (x, y) in the chunk:
            put chunk pixel at (chunk.x + x, chunk.y + y), if inside the canvas
            // grayscale → (v, v, v, alpha); indexed → palette colour,
            // with the transparent index clear except on the background layer
        cel = Cel { image, opacity }
    else:
        cel = a clear image
```

Groups keep their place and nesting: Aseprite stores each layer's depth ("child level"), and so does Pixel Forge. Files from before Aseprite 1.3 didn't apply a group's opacity or blend mode; a flag in the header says which kind a file is, and older ones open with their groups at full opacity and Normal, so they look as they did.

Every test file comes with Aseprite's own render of it, and the tests check that Pixel Forge draws each frame the same.

## Import an animated GIF

Open a `.gif` the same way. Each GIF frame becomes a frame on one layer, with its delay. A delay of 0 (which browsers play at about 100 ms) becomes 100 ms.

## Import a sprite sheet

**File → Import sprite sheet…** asks for the sheet image, then how to cut it:

![The Import sprite sheet dialog for a 192×64 image: 32×32 frames, which makes 6 × 2 = up to 12 frames.](images/import-sheet.png)

1. Choose the image.
2. If there's a `.json` beside it with the same name (`hero.png` → `hero.json`) in Aseprite's format, you can **use its JSON data**, which brings the exact frames, durations and tags. Otherwise pick **Cut it into a grid**.
3. For a grid, set the **frame size**. Pixel Forge guesses square frames for a one-row sheet. The dialog shows how many columns and rows that makes, and warns if the image isn't a whole number of frames.
4. **Skip empty frames at the end** drops clear cells after the last drawn one: sheets often have a few spare cells on the last row.
5. Press **Import**.

Frames are read left to right, then top to bottom. You can also open the `.json` itself with **File → Open…**, which finds its image through the JSON's `meta.image`.

### How it works

```
grid:
    columns = image width ÷ frame width, rows = image height ÷ frame height   (leftovers ignored)
    n = columns × rows
    if skip empty: while n > 1 and cell n is fully clear: n -= 1
    frame i = the cell at (i mod columns, i div columns)

JSON:
    canvas = first frame's sourceSize
    for each entry in "frames" (in file order):
        copy entry.frame from the image to (spriteSourceSize.x, spriteSourceSize.y)
        delay = entry.duration
    tags = meta.frameTags whose range fits
```

The order of a "hash" layout is the order in the file, not sorted by name, which matches how Aseprite writes it. Rotated frames (from packers that rotate sprites to save space) are refused with a message.

## Tips

- **Round trip with Aseprite:** export a sheet with JSON from either editor and import it in the other. Frames, timing and tags survive.
- **Converting a folder of Aseprite files?** Use [batch export](11-exporting.md#batch-export-from-the-command-line) instead of opening each one: `pixel-forge --export --as sheet --json -o build/ art/*.aseprite`.
- **Save a `.pxf` after importing** to keep your edits. Importing never writes to the original.
