# Drawing aids

Things that help you draw without being part of the art: a **reference image** to trace or match, a **custom grid** with **snapping**, **rulers and guides**, and **non-square pixels** for art made for old screens. They're all saved with the file (`.pxf` and `.aseprite`), and none of them is ever exported.

![A 48×48 canvas over a sunset reference image, with an 8×8 custom grid, rulers along the top and left, a horizontal guide at the horizon and a vertical one through the sun. A dark ground and the sun's outline are traced over the reference.](images/drawing-aids.png)

## Reference layers

A **reference layer** holds an image you want to look at while you work: a photo, a sketch, concept art, or a sprite you're matching. It shows **under your art**, faded, and it is:

- **never exported**: not in PNGs, GIFs, sheets, sync exports or the composite a script sees;
- **never drawn on**: picking it and painting says why;
- **saved** with the file, so the reference is there next time.

To add one, choose **File → Import reference image…** and pick a PNG, JPEG, GIF, WebP or BMP. It's scaled to fit the canvas (keeping its shape) and centred, on a new layer at the bottom, at half opacity. Change its opacity, hide it or move it like any layer.

Any ordinary layer can become a reference, and back again: right-click it in the timeline and choose **Make a reference layer**. That's handy for keeping a rough sketch around once the clean art is done.

```text
canvas image = reference layers (blended, in order)
             then the art composited over them
export image = the art only
```

Reference layers carry Aseprite's reference flag, so they stay reference layers in Aseprite and come back as reference layers from it.

## Custom grid

The pixel grid shows every pixel. The **custom grid** shows bigger cells, every 8 or 16 pixels say: tiles, characters on a sheet, or the 8×8 blocks an old console works in.

- **View → Custom grid** shows or hides it.
- **View → Grid settings…** sets the **cell size** (width and height can differ) and the **offset** of the first line. There are quick buttons for 8×8, 16×16 and 32×32, and on a tilemap layer for the tile size.

The grid is saved with the document, and Aseprite files keep it too.

### Isometric grid

Tick **Isometric** in **Grid settings…** and the grid is drawn as diamonds instead, each as wide and tall as a cell. The usual isometric tile is twice as wide as it is tall, such as 32×16 (ticking Isometric on a square cell halves its height for you).

![A 64×48 canvas with an isometric grid of 16×8 diamonds and a box drawn on it: the top face light, the left face mid and the right face dark brown. Its edges were drawn with the Line tool, Shift held, Isometric lines on.](images/isometric.png)

Pair it with **Isometric lines** on the Line, Curve, Polygon or Gradient tool: holding <kbd>Shift</kbd> then snaps to the 2:1 slopes as well as horizontal, vertical and 45°, and a 2:1 line is drawn in even steps of two pixels, the way isometric pixel art is drawn (see [Line](05-fills-and-shapes.md#line)).

```text
diamond lines, for a cell w × h with its corner at (ox, oy):
    for every k:
        the line through (ox + k·w, oy) going down-right at slope h/w
        the line through (ox + k·w, oy) going up-right at slope −h/w
```

The isometric choice is saved with the `.pxf` (Aseprite files keep the cell size, but not the diamonds).

## Snapping

Turn on **View → Snap to grid and guides** to line things up with the custom grid's lines and the guides:

| Tool | Snaps |
| --- | --- |
| **Select** (rectangle) | Its first corner to the nearest line crossing, and it takes in the whole cell the pointer is in |
| **Rectangle**, **ellipse** | The same: whole cells |
| **Line** | Both ends to the nearest line crossings |

```text
snap a box from a to the pointer p:
    a′ = nearest grid or guide crossing to a
    on each axis:
        p ≥ a′ :  end = (first line after p) − 1     # the cell p is in, included
        p < a′ :  end = last line at or before p
```

Snapping works whether or not the grid is showing.

## Rulers and guides

**View → Rulers and guides** shows rulers along the top and left of the canvas, numbered in canvas pixels. A mark on each follows the pointer.

- **Drag down from the top ruler** for a horizontal guide, or **right from the left ruler** for a vertical one. Guides sit between pixels.
- **Move a guide** by dragging its little triangle on the ruler.
- **Remove a guide** by dragging it back onto a ruler or off the canvas. **View → Clear guides** removes them all.

Guides show across the whole view, saved with the `.pxf` file, and snapping treats them as grid lines. Adding, moving and removing guides can be undone.

## Pixel shape

Some old computers and consoles showed pixels that weren't square: wider than tall in some screen modes, taller in others. **View → Pixel shape** shows each pixel **2:1** (wide) or **1:2** (tall), so the art looks as it will on that screen.

![The potion drawn with wide (2:1) pixels: the canvas is twice as wide as it is tall.](images/pixel-shape.png)

Only how the canvas shows the pixels changes: the image itself is the same size, and drawing works as usual. The setting is saved with the file, and with Aseprite files, whose pixel ratio it is.

## Tips

- **Trace at low opacity:** set the reference layer to 30–50% so your lines stand out over it.
- **Sprite sheets on a grid:** set the custom grid to the frame size and snap a selection to copy a whole frame at once.
- **Guides for a baseline:** put a horizontal guide where feet touch the ground, and every frame of a walk cycle lines up.
