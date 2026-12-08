# Colour

You always have two colours to hand, a **primary** and a **secondary**, plus a palette to pick them from.

![The eyedropper tool: the primary colour has just been picked from the potion's glowing liquid.](images/eyedropper.png)

## How it works

```mermaid
flowchart LR
    Pal["Palette swatch"] -- "left click" --> Pri["Primary"]
    Pal -- "right click" --> Sec["Secondary"]
    Can["Canvas pixel"] -- "eyedropper / Alt+click" --> Pri
    Can -- "eyedropper right click" --> Sec
    Pri <-- "X / swap" --> Sec
    Pri -- "left button" --> Draw["Pencil, fill, shapes"]
    Sec -- "right button" --> Draw
```

Colours are stored as **RGBA**, 8 bits per channel and not premultiplied. A colour with alpha below 255 is partly transparent. Drawing tools *replace* pixels with it, so you get exactly that colour in the file.

## Primary and secondary

- The two boxes under **Colour** are the primary (left) and secondary (right). Click either to open a colour picker, with an alpha slider for transparency.
- **Swap** them with the **swap** button or <kbd>X</kbd>.
- The secondary starts out **transparent**, so right-dragging with the pencil works as a quick eraser until you choose another secondary.

## The palette

The palette has 32 starter colours: a grey ramp, then ramps of warm, green, blue and purple tones that suit sprites and tiles.

- **Left-click** a swatch to make it the primary colour (it gets a white outline).
- **Right-click** a swatch to make it the secondary colour.

Loading and saving `.hex` palette files (one `RRGGBB` per line, as used by most pixel art tools) is already built and tested, and arrives in the menus with saving and opening projects in the next milestone.

## The eyedropper

See [Drawing → Eyedropper](03-drawing.md#eyedropper). In short: <kbd>I</kbd> and click, or hold <kbd>Alt</kbd> and click with any drawing tool.

## Checking a colour

Rest the pointer on any pixel: the status bar shows its visible colour as `#rrggbbaa`.

## Tips

- **Limit your palette.** A handful of colours per sprite reads better than dozens. Pick the ramp you need and stick to it.
- **Shade with ramps:** each ramp in the palette runs dark to light, left to right, so stepping one swatch left or right is a natural shadow or highlight.
