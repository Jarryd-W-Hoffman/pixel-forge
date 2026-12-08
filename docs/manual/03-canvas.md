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

Zoom steps through fixed levels so pixels always land on whole screen points:

`1× 2× 3× 4× 6× 8× 12× 16× 24× 32× 48× 64× 96× 128×`

- **Scroll the wheel** over the canvas to zoom in or out one level. The pixel under the pointer stays put, so you zoom *into* what you're looking at.
- On a **touchpad**, small scroll movements add up until they make one full notch, so two-finger scrolling doesn't race through the levels.

Keeping the pointer fixed works like this:

```text
zoom_step(anchor, direction):
    local = (anchor − canvas_centre) / zoom        # where the anchor is, in pixels
    zoom  = next level in direction
    pan   = anchor − local × zoom − viewport_centre # put that pixel back under the anchor
```

The status bar shows the current zoom as a percentage: 1600% is 16×.

## Pan

| How | When it's handy |
| --- | --- |
| Drag with the **middle mouse button** | Any time, with any tool |
| Hold <kbd>Space</kbd> and drag | When you don't have a middle button |
| The **pan tool** (<kbd>H</kbd>), then drag | Touchpads, or browsing a big canvas |

## Fit to window

Press <kbd>0</kbd>, or choose **View → Fit to window**. Pixel Forge picks the largest zoom level at which the whole canvas fills no more than 85% of the window, and centres it. That's also how a canvas first opens.

## The pixel grid

Thin lines between pixels appear from **6×** upward, when they help you count pixels rather than cluttering the view. Press <kbd>#</kbd>, or use **View → Pixel grid**, to turn them off and on. Only the lines inside the visible part of the canvas are drawn, so the grid stays cheap even on big canvases.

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
- The pointer turns into a **crosshair** over the canvas, a **hand** while panning, and a **move** cursor over a selection with the select tool.
