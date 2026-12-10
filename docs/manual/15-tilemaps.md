# Tilemaps

A tilemap layer is drawn with **tiles**: small squares of art (8×8, 16×16…) repeated across the layer, like the ground, walls and water of a game level. Draw each tile once, place it as often as you like, and change every copy at once by editing one. Then export the level as a [Tiled](https://www.mapeditor.org) map that game engines can load.

![A 64×48 meadow made of 8×8 tiles: a stone wall, grass, a dirt path and a pond. The Tiles panel on the right shows the four tiles, and tile mode is on.](images/tilemap.png)

## How it works

A tilemap layer is a normal layer whose pixels are cut into a grid of **cells**, one tile big. Its **tileset** stores every *different* tile once. Tile 0 is always the empty tile.

```mermaid
flowchart LR
    P["the layer's pixels"] --> C["cut into cells"]
    C --> L{"cell already<br/>in the tileset?"}
    L -- yes --> I["that tile's number"]
    L -- no --> N["add it as a new tile"]
```

The pixels stay the truth: which tile a cell shows is found by looking its pixels up in the tileset. That's why tilemap layers work everywhere ordinary layers do: undo, animation frames, linked cels, onion skin, export, saving.

## Make a tilemap layer

- **Image → Tilemap → New tilemap layer…** adds an empty one above the current layer.
- **Image → Tilemap → Convert layer to tilemap…** cuts the current layer into tiles. Identical cells become one tile, so a tileset you've already drawn (or imported from a PNG) turns straight into a tilemap.

![The Convert to tilemap dialog: tile size presets from 8 to 64, width and height fields, and how big the grid will be.](images/tilemap-dialog.png)

Pick the tile size, from 1 to 256 pixels, and not necessarily square. If the canvas isn't a whole number of tiles, the cells at the right and bottom are cut short.

**Image → Tilemap → Convert to pixel layer** turns it back into an ordinary layer. The pixels don't change.

On a tilemap layer, faint blue lines show the cells, and the **Tiles** panel appears on the right with every tile in the tileset.

## Draw tiles: pixel mode

With **Draw: Pixels** chosen in the Tiles panel, every tool works as usual: pencil, fill, shapes, gradients, selections, scripts. What happens to the tiles when you change their pixels depends on **Edits**:

- **Change every copy** (the default): drawing on a tile changes the tile itself, so every cell showing it changes too, in every frame. Draw grass once; fix it once.
- **Make a new tile**: the cells you draw on become new tiles, and the other copies stay as they were. Use this to make a variation, such as a flower in one patch of grass.

Drawing on an empty cell always makes a new tile.

```text
after each stroke on a tilemap layer:
    for each cell the stroke changed:
        old = the tile it showed before
        if Change every copy and old isn't empty:
            tileset[old] = the cell's new pixels
            repaint every cell that showed old, in every frame
    add any cell that isn't in the tileset as a new tile
    record it all as one undo step
```

If two copies of one tile are changed in different ways in the same stroke, the last one wins.

## Place tiles: tile mode

Choose **Draw: Tiles** in the panel (or click a tile, which switches to it). Now:

| Tool | In tile mode |
| --- | --- |
| Pencil | Places the chosen tile in each cell you drag over |
| Eraser | Clears cells (puts tile 0) |
| Eyedropper, or <kbd>Alt</kbd>+click | Picks the tile under the pointer |

A yellow box shows the cell under the pointer. The other drawing tools are for pixel mode. Tile mode places tiles on the whole grid and ignores the selection.

## Flipped and turned tiles

A wall's left end is often its right end mirrored, and a corner is another corner turned. One tile can do for all of them.

- Under the tiles, **Place: Flip H**, **Flip V** and **Turn** (or <kbd>Shift</kbd>+<kbd>H</kbd>, <kbd>Shift</kbd>+<kbd>V</kbd>, <kbd>Shift</kbd>+<kbd>T</kbd>) set how tile mode places the chosen tile. **reset** puts it back as drawn. Only square tiles can turn a quarter.
- The eyedropper picks a cell's tile *and* how it's turned, so you can carry on with it.
- With **Match flipped tiles** on (the default for new tilemap layers), a cell that shows a tile flipped or turned *is* that tile: it isn't stored again, and drawing on the tile in pixel mode changes those cells too, flipped to match.

There are 8 ways to show a square tile. They're stored as Tiled's three flags, applied in this order:

```text
orient(tile, flags):
    if D: swap x and y           # a diagonal flip
    if H: mirror left-right
    if V: mirror top-bottom
turn a quarter clockwise = D then H
which tile a cell shows:   for each tile, for each orientation o:
                               if orient(tile, o) == cell: that tile, shown as o
                           (the lowest tile, then the plainest orientation, wins)
```

## Terrains: auto-tiling

Drawing a lake, a path or a wall tile by tile means picking the right edge or corner tile for every cell. A **terrain** picks them for you.

![A grass layer with a water tilemap over it. A lake and a river are painted with the Water terrain, and each cell has its border only on the sides that meet grass. The Tiles panel shows the 16 terrain tiles.](images/terrain.png)

A terrain is 16 tiles, one for each way a cell can join its four neighbours. The side panel shows them as a 4×4 grid of slots, each with little arms toward the sides it joins.

1. Under **Terrain**, press **+** for a new one, or pick a tile and press **Make terrain from tile**. That makes 16 copies of the tile, with a border in the secondary colour on the sides that don't join, and fills the slots: a starting point to draw over in pixel mode.
2. To use your own tiles, pick a tile, then click a slot to give it that tile. Right-click a slot to clear it.
3. Choose the terrain in the **Terrain** list and switch to tile mode. Now the **pencil paints the terrain**: each cell you paint, and its neighbours, take the tile that fits. The **eraser** clears cells and fixes up the edges around them.

Choose **None** to place single tiles again.

```text
paint terrain at cell c:
    mark c as the terrain (or clear it, with the eraser)
    for c and its 4 neighbours, if they're the terrain:
        mask = above·1 + right·2 + below·4 + left·8     # neighbours that are the terrain
        tile = terrain.tiles[mask], or if that slot is empty,
               the filled slot agreeing with mask on the most sides
```

A cell is "the terrain" when it shows one of the terrain's tiles, so terrain cells can be painted, erased and repainted in any order. Each stroke is one undo step.

Terrain tiles are kept by **Remove unused tiles**, even before any cell uses them.

## Tidy up

**Image → Tilemap → Remove unused tiles** drops tiles that no cell (in any frame) shows. Unused tiles can pile up when you edit tiles in "make a new tile" mode, recolour a palette, or erase every copy of a tile.

## Export to game engines

**File → Export tilemap (Tiled)…** writes the current frame as:

- `level.tmj`: a [Tiled](https://www.mapeditor.org) JSON map, with one tile layer for each tilemap layer, and
- `level-<layer>.png`: each layer's tileset as an image, 16 tiles across.

Tiled maps load in Tiled itself, and in Godot, Unity, Defold, GameMaker, Phaser and most other engines, directly or through a well-known importer. Tiled numbers tiles from 1, with 0 for "no tile" (like Pixel Forge's empty tile). Each tileset's numbers start after the previous one's. A flipped or turned cell has Tiled's flip bits set in its number (`0x80000000` H, `0x40000000` V, `0x20000000` D), and each terrain becomes an edge **Wang set** on its tileset, so Tiled's terrain brush works with it too:

```json
{
  "width": 8, "height": 6, "tilewidth": 8, "tileheight": 8,
  "layers": [
    { "type": "tilelayer", "name": "Ground", "width": 8, "height": 6,
      "data": [1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 3, …] }
  ],
  "tilesets": [
    { "firstgid": 1, "name": "Ground", "image": "level-ground.png",
      "tilewidth": 8, "tileheight": 8, "tilecount": 4, "columns": 4 }
  ]
}
```

The map's grid uses the first tilemap layer's tile size. Layers with a different tile size are still written, with their own grid.

To export the art itself, use the usual [PNG, GIF and sprite sheet exports](11-exporting.md): a tilemap layer is just pixels there.

## Aseprite tilemaps

Open an `.aseprite` file with tilemap layers and they come across as tilemap layers, with the same tiles in the same order and flipped cells still flipped. Saving as `.aseprite` writes them back as tilemaps for Aseprite. See [Importing: tilemaps](13-importing.md#tilemaps).

## In the `.pxf` file

A tilemap layer stores its tileset with the layer, and tile 0 isn't stored:

```json
{ "name": "Ground", "visible": true, "opacity": 255, "locked": false,
  "tileset": { "tile_w": 8, "tile_h": 8, "tiles": ["<base64 RGBA>", "…"],
               "flips": true,
               "terrains": [{ "name": "Water", "tiles": [3, 4, 5, …] }] } }
```

A terrain's `tiles` are 16 tile numbers, by neighbour mask (0 for an empty slot).

Older versions of Pixel Forge open these files as ordinary layers, with the pixels unchanged.

## Tips

- **Start from a tileset image.** Open a PNG of tiles, then draw your level by copying and pasting, and convert it at the end. Or convert first, then place tiles in tile mode.
- **One tileset per layer, shared by every frame.** Editing a tile changes it in every frame. For a variation in one frame only, switch Edits to **Make a new tile** first.
- **Seamless tiles:** turn on [tiled preview](03-canvas.md#tiled-preview) on a canvas the size of one tile to draw it, then copy it into your tilemap.
