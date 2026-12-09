# The canvas

The canvas shows your image as big, crisp squares, one per pixel. It has a checkerboard behind it to show transparency, and a grid once the squares are big enough to need one.

![The potion sprite zoomed out to 4×, small enough that the grid is hidden.](images/zoomed-out.png)

## How it works

Pixel Forge keeps the image as one texture on the graphics card and draws it with **nearest-neighbour** filtering, so pixels stay sharp squares at any zoom. The image is only re-uploaded when its pixels change. Zooming and panning just move and stretch the same texture.

```mermaid
flowchart LR
    D["Document<br/>(layers)"] -->|"composite()<br/>only when dirty"| T["Texture<br/>W×H pixels"]
    T -->|"nearest filtering<br/>× zoom"| S["Screen"]
    G["Grid, marquee,<br/>mirror guides,<br/>brush outline"] -->|vector overlay| S
```

The view is two numbers: the **zoom** (screen points per pixel) and the **pan** (how far the canvas centre is from the window centre). Turning a pointer position into a pixel is a single division:

```text
canvas_rect = rectangle of size (width × zoom, height × zoom),
              centred on viewport.centre + pan

pixel_under(pointer):
    v = (pointer − canvas_rect.top_left) / zoom
    return (floor(v.x), floor(v.y))
```

## Zoom

Zoom steps through fixed levels. From 1× up, pixels always land on whole screen points. Below 1× (6.25%, 12.5%, 25%, 50%), each screen point shows several pixels, for seeing all of a big canvas at once:

`1/16× 1/8× 1/4× 1/2× 1× 2× 3× 4× 6× 8× 12× 16× 24× 32× 48× 64× 96× 128×`

Zoomed in, pixels are drawn with hard edges. Zoomed out below 100%, they're smoothed together, so a big canvas looks like a small picture instead of shimmering as you pan.

![A 1536×1024 canvas covered in potions, shown whole at 25%.](images/big-canvas.png)

- **Scroll the wheel** over the canvas to zoom in or out one level. (If you've set the [mouse wheel](14-preferences.md#general) to scroll, it pans instead, and <kbd>Ctrl</kbd>+wheel zooms.) The pixel under the pointer stays put, so you zoom *into* what you're looking at.
- On a **touchpad**, small scroll movements add up until they make one full notch, so two-finger scrolling doesn't race through the levels.

Keeping the pointer fixed works like this:

```text
zoom_step(anchor, direction):
    local = (anchor − canvas_centre) / zoom        # where the anchor is, in pixels
    zoom  = next level in direction
    pan   = anchor − local × zoom − viewport_centre # put that pixel back under the anchor
```

The status bar shows the current zoom as a percentage: 1600% is 16×, and 12.5% is 1/8×.

### Painting on big canvases

Redrawing a whole 4096×4096 canvas for every brush dab would be slow, so painting redraws only what changed:

```text
plot(pixel):
    layer[pixel] = colour
    damage = damage ∪ pixel                  # grow a box around everything changed

each frame:
    if the whole canvas changed (undo, new layer, …): rebuild it all
    else if damage: recomposite just the damage box and upload only that part
```

## Pan

| How | When it's handy |
| --- | --- |
| Drag with the **middle mouse button** | Any time, with any tool |
| Hold <kbd>Space</kbd> and drag | When you don't have a middle button |
| The **pan tool** (<kbd>H</kbd>), then drag | Touchpads, or browsing a big canvas |

## Fit to window

Press <kbd>0</kbd>, or choose **View → Fit to window**. Pixel Forge picks the largest zoom level at which the whole canvas fills no more than 85% of the window, and centres it. That's also how a canvas first opens.

## The pixel grid

Thin lines between pixels appear from **6×** upward (you can change this in [Preferences](14-preferences.md)), when they help you count pixels rather than cluttering the view. Press <kbd>#</kbd>, or use **View → Pixel grid**, to turn them off and on. Only the lines inside the visible part of the canvas are drawn, so the grid stays cheap even on big canvases.

For bigger cells (tiles, frames, 8×8 blocks), with snapping, plus rulers, guides, reference images and non-square pixels, see [Drawing aids](20-drawing-aids.md).

## Tiled preview

For seamless textures and tiles, **View → Tiled preview** repeats the canvas around itself, **Horizontal**ly, **Vertical**ly or **Both** ways. The copies are drawn a little dimmer so you can see where the real canvas is.

![A 16×16 brick tile in tiled preview: the copies around it show the pattern repeating without seams.](images/tiled.png)

In tiled preview, **drawing wraps**: paint on a copy, or off one edge of the canvas, and the pixels land on the canvas where they'd appear in the repeat. A line drawn off the right edge carries on from the left, and a big brush at a corner paints all four corners. Fill, gradients and the eyedropper wrap too. So you can draw across the seam as if it weren't there.

```text
wrap(x, y):                           // for each tiled axis
    x = x mod width                   // always 0 … width − 1, even for negative x
    y = y mod height
plot(p) = plot each brush pixel at wrap(pixel)
```

Gestures keep the real positions while you drag and only wrap each pixel as it's drawn, so a line that crosses the edge stays one continuous line.

## Transparency

Transparent pixels show a grey checkerboard. Its squares are always 8 screen points, whatever the zoom, so you can tell a transparent area from a grey one at a glance. Exported PNGs keep the transparency.

## The status bar

| Shows | Example | Meaning |
| --- | --- | --- |
| Pixel | `12, 7` | Column and row under the pointer, counted from the top-left at 0 |
| Colour | `#9a48b0ff` | The visible colour of that pixel as RGBA hex |
| Size | `32×32` | Canvas width × height |
| Zoom | `1600%` | 16 screen points per pixel |
| Tool | `Pencil` | The current tool |
| Selection | `sel 10×4 @ 20,1` | Selection size and top-left corner, when there is one |
| Message | `Exported sprite.png` | Short-lived notes, shown for a few seconds |

## Tips

- **Check your work small.** Zoom out to 1× or 2× now and then. Pixel art is made big but seen small.
- **Hide the grid** (<kbd>#</kbd>) to judge shapes and colours without the lines in the way.
- The pointer turns into a **crosshair** over the canvas, a **hand** while panning, and a **move** cursor over a selection with the select or lasso tool.
- **Making a tile?** Turn on tiled preview first and zoom out a step: seams and repeating blobs are easy to spot in the copies.
